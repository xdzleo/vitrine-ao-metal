//! O que os painéis do centro de controle do tema PS5ish leem e mandam no PC: as saídas de
//! som, o microfone, a música que está tocando (em qualquer app: Spotify, navegador, o que
//! aparece no cartão de mídia do Windows) e a última captura feita pelo Tungsten.
//!
//! SÓ TRABALHA COM O MENU ABERTO: a tela pede uma leitura por segundo enquanto ele está na
//! frente, e a thread dorme o resto do tempo. Nada disso roda na thread da tela, porque
//! enumerar o áudio e falar com o app da música espera por outros processos.
use crate::console_model::DoGuia;
use std::{path::{Path, PathBuf}, sync::mpsc::{self, Receiver, Sender}, time::{Duration, SystemTime}};
use windows::{
    core::HRESULT,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Sessao, GlobalSystemMediaTransportControlsSessionManager as Gerente,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Faixa, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Estado,
    },
    Storage::Streams::DataReader,
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{eCapture, eConsole, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ},
    },
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saida { pub id: String, pub nome: String, pub atual: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mic { pub nome: String, pub mudo: bool, pub nivel: u8, pub tem: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Musica {
    pub titulo: String,
    pub artista: String,
    pub tocando: bool,
    /// A chave da capa do disco no cache de ícones, ou vazia.
    pub arte: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foto {
    pub caminho: String,
    /// A chave da miniatura no cache de capas (a imagem inteira, apertada em 512×768).
    pub chave: String,
    pub quando: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Retrato {
    pub saidas: Vec<Saida>,
    pub mic: Mic,
    pub musica: Option<Musica>,
    pub foto: Option<Foto>,
    /// Quantos controles o PC está vendo.
    pub controles: usize,
    /// O que o Windows respondeu ao último pedido, quando não deu.
    pub recado: String,
}

enum Pedido { Ler, Fazer(DoGuia, String) }

pub struct Servico { tx: Sender<Pedido>, rx: Receiver<Retrato> }

impl Servico {
    pub fn iniciar() -> Servico {
        let (tx, pedidos) = mpsc::channel::<Pedido>();
        let (saida, rx) = mpsc::channel::<Retrato>();
        let _ = std::thread::Builder::new().name("vitrine-guia-pc".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let mut arte = (String::new(), String::new());
            while let Ok(primeiro) = pedidos.recv() {
                let mut recado = String::new();
                // Os pedidos de leitura que se juntaram valem um só.
                let resto: Vec<Pedido> = pedidos.try_iter().collect();
                for pedido in std::iter::once(primeiro).chain(resto) {
                    if let Pedido::Fazer(o_que, id) = pedido {
                        if let Err(e) = fazer(o_que, &id) { recado = e; }
                    }
                }
                if saida.send(Retrato { saidas: saidas(), mic: mic(), musica: musica(&mut arte), foto: ultima_foto(), controles: crate::input::controles().len(), recado }).is_err() { return; }
                crate::wake::notify();
            }
        });
        Servico { tx, rx }
    }
    pub fn ler(&self) { let _ = self.tx.send(Pedido::Ler); }
    /// `id`: a saída de som escolhida, quando o pedido é esse.
    pub fn fazer(&self, o_que: DoGuia, id: String) { let _ = self.tx.send(Pedido::Fazer(o_que, id)); }
    /// O retrato mais novo, se chegou algum. O recado de um que ficou para trás vai junto.
    pub fn chegou(&self) -> Option<Retrato> {
        self.rx.try_iter().reduce(|velho, mut novo| { if novo.recado.is_empty() { novo.recado = velho.recado; } novo })
    }
}

fn fazer(o_que: DoGuia, id: &str) -> Result<(), String> {
    let erro = |e: windows::core::Error| format!("O Windows não deixou ({})", e.code());
    match o_que {
        DoGuia::Saida(_) if !id.is_empty() => crate::audio_outputs::select(id).map(|_| ()),
        DoGuia::MicMudo => unsafe {
            let v = volume_do_mic().map_err(erro)?.1;
            v.SetMute(!v.GetMute().map_err(erro)?.as_bool(), std::ptr::null()).map_err(erro)
        },
        DoGuia::MicNivel(delta) => unsafe {
            let v = volume_do_mic().map_err(erro)?.1;
            let agora = v.GetMasterVolumeLevelScalar().map_err(erro)?;
            v.SetMasterVolumeLevelScalar((agora + delta as f32 / 100.0).clamp(0.0, 1.0), std::ptr::null()).map_err(erro)
        },
        DoGuia::Musica(qual) => {
            let s = sessao().ok_or("Nada tocando no PC agora")?;
            let r = match qual { 0 => s.TryTogglePlayPauseAsync(), 1 => s.TrySkipNextAsync(), _ => s.TrySkipPreviousAsync() };
            let aceitou = r.and_then(|r| r.get()).map_err(erro)?;
            // O app leva um instante para contar a faixa nova.
            std::thread::sleep(Duration::from_millis(250));
            if aceitou { Ok(()) } else { Err("O app da música não aceitou o pedido".into()) }
        }
        _ => Ok(()),
    }
}

fn saidas() -> Vec<Saida> {
    crate::audio_outputs::list().map(|(v, _)| v.into_iter().map(|o| Saida { atual: o.console, id: o.id, nome: o.name }).collect()).unwrap_or_default()
}

unsafe fn volume_do_mic() -> windows::core::Result<(String, IAudioEndpointVolume)> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let d = e.GetDefaultAudioEndpoint(eCapture, eConsole)?;
    let nome = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_else(|_| "Microfone".into());
    Ok((nome, d.Activate(CLSCTX_ALL, None)?))
}
fn mic() -> Mic {
    let ler = || -> windows::core::Result<Mic> {
        unsafe {
            let (nome, v) = volume_do_mic()?;
            Ok(Mic { nome, mudo: v.GetMute()?.as_bool(), nivel: (v.GetMasterVolumeLevelScalar()?.clamp(0.0, 1.0) * 100.0).round() as u8, tem: true })
        }
    };
    ler().unwrap_or_default()
}

fn sessao() -> Option<Sessao> {
    Gerente::RequestAsync().and_then(|r| r.get()).ok()?.GetCurrentSession().ok()
}
/// `arte`: a última faixa vista e a chave da capa dela, para não ler a imagem a cada segundo.
fn musica(arte: &mut (String, String)) -> Option<Musica> {
    let s = sessao()?;
    let p = s.TryGetMediaPropertiesAsync().and_then(|r| r.get()).ok()?;
    let titulo = p.Title().map(|t| t.to_string()).unwrap_or_default();
    if titulo.is_empty() { return None; }
    let artista = p.Artist().map(|t| t.to_string()).unwrap_or_default();
    let tocando = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == Estado::Playing);
    let faixa = format!("{titulo}\n{artista}");
    // A capa costuma chegar depois do nome: sem ela, a próxima leitura tenta de novo.
    if arte.0 != faixa || arte.1.is_empty() { *arte = (faixa, capa_do_disco(&p).unwrap_or_default()); }
    Some(Musica { titulo, artista, tocando, arte: arte.1.clone() })
}
fn capa_do_disco(p: &Faixa) -> Option<String> {
    let ler = || -> windows::core::Result<Vec<u8>> {
        let s = p.Thumbnail()?.OpenReadAsync()?.get()?;
        let n = s.Size()?.min(16 << 20) as u32;
        if n == 0 { return Err(HRESULT(0x8000_4005u32 as i32).into()); }
        let r = DataReader::CreateDataReader(&s)?;
        let n = r.LoadAsync(n)?.get()?;
        let mut b = vec![0u8; n as usize];
        r.ReadBytes(&mut b)?;
        Ok(b)
    };
    let bytes = ler().ok()?;
    let chave = format!("musica:{:016x}", bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)));
    let cache = crate::covers::Cache::icons();
    if !cache.has(&chave) {
        let lado = crate::covers::ICON_SIDE;
        let px = crate::covers::decode_to_rgba(&bytes, lado, lado).ok()?;
        cache.put(&chave, &crate::bc7::encode(&px, lado as usize, lado as usize)).ok()?;
    }
    Some(chave)
}

/// Uma captura deixa de ser novidade depois disto, como no console.
const RECENTE: Duration = Duration::from_secs(7 * 24 * 3600);

fn mais_nova(pasta: &Path, agora: SystemTime) -> Option<(PathBuf, Duration)> {
    std::fs::read_dir(pasta).ok()?.flatten()
        .filter(|a| a.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter_map(|a| Some((a.path(), agora.duration_since(a.metadata().ok()?.modified().ok()?).unwrap_or_default())))
        .filter(|a| a.1 < RECENTE)
        .min_by_key(|a| a.1)
}
fn ha_quanto(d: Duration) -> String {
    match d.as_secs() / 60 {
        0 => "Agora mesmo".into(),
        m @ 1..=59 => format!("Há {m} min"),
        m if m < 24 * 60 => format!("Há {} h", m / 60),
        m if m < 48 * 60 => "Há 1 dia".into(),
        m => format!("Há {} dias", m / (24 * 60)),
    }
}
fn ultima_foto() -> Option<Foto> {
    let (caminho, idade) = mais_nova(&crate::game_capture::pasta_das_fotos()?, SystemTime::now())?;
    let nome = caminho.to_string_lossy().into_owned();
    let chave = format!("captura:{nome}");
    let cache = crate::covers::Cache::open();
    if !cache.has(&chave) {
        let (w, h) = (crate::covers::COVER_WIDTH, crate::covers::COVER_HEIGHT);
        // Ainda sendo gravada pelo ffmpeg: a próxima leitura acha.
        let px = crate::covers::decode_to_rgba(&std::fs::read(&caminho).ok()?, w, h).ok()?;
        cache.put(&chave, &crate::bc7::encode(&px, w as usize, h as usize)).ok()?;
    }
    Some(Foto { caminho: nome, chave, quando: ha_quanto(idade) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_captura_do_cartao_e_a_mais_nova_e_so_imagem() {
        let pasta = std::env::temp_dir().join(format!("tungsten-guia-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for n in ["a.png", "b.mkv"] { std::fs::write(pasta.join(n), b"x").unwrap(); }
        let agora = SystemTime::now();
        assert_eq!(mais_nova(&pasta, agora).unwrap().0.file_name().unwrap(), "a.png");
        assert!(mais_nova(&pasta, agora + RECENTE + Duration::from_secs(60)).is_none(), "velha deixa de aparecer");
        std::fs::remove_dir_all(&pasta).unwrap();
        assert!(mais_nova(&pasta, agora).is_none());
        for (s, texto) in [(5, "Agora mesmo"), (120, "Há 2 min"), (7200, "Há 2 h"), (90_000, "Há 1 dia"), (400_000, "Há 4 dias")] {
            assert_eq!(ha_quanto(Duration::from_secs(s)), texto);
        }
    }
}
