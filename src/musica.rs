//! A MÚSICA DE FUNDO DO PS5ISH: o `background.mp3` do tema, em laço, como o Playnite a toca
//! (`Mix_PlayMusic(música, -1)`), no volume de fábrica dele (`BackgroundVolume` 0,3, ao
//! quadrado: 12/128, ver `sound::volume_do_playnite`).
//!
//! O MP3 VAI EMBUTIDO E É DECODIFICADO AOS POUCOS: o Media Foundation do Windows o lê direto da
//! memória, em PCM de ponto flutuante, e uma linha própria empurra num anel que o `cpal`
//! (WASAPI) puxa, como o som dos vídeos (`midia_som.rs`). Os quase cinco minutos dele
//! decodificados de uma vez seriam 50 MB.
//!
//! PAUSA DE VERDADE: com a janela fora de foco (um jogo aberto), a música para onde estava e
//! volta dali, como no Playnite (`MuteInBackground`), e o aparelho para junto: pausada, ela não
//! custa nada. Soltar a `Musica` (outro tema, som desligado) encerra a linha.
//!
//! O XBOX 360 toca a música do pacote do tema (ver `pacote_tema.rs`), um arquivo do disco, do
//! mesmo jeito: o Tungsten não traz a dele.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};
use ringbuf::traits::{Consumer as _, Producer as _, Split as _};
use ringbuf::HeapRb;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;
use windows::core::{Interface, GUID, PROPVARIANT};
use windows::Win32::Media::MediaFoundation::*;

const MP3: &[u8] = include_bytes!("../assets/temas/ps5ish/sons/background.mp3");

enum Ordem {
    Tocar,
    Pausar,
}

/// De onde vem a música.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fonte {
    /// O `background.mp3` do PS5ish, que vem dentro do programa.
    Embutida,
    /// Um arquivo do disco (a música do pacote do tema).
    Arquivo(std::path::PathBuf),
}

pub struct Musica {
    tx: Sender<Ordem>,
    tocando: bool,
    fonte: Fonte,
}

impl Musica {
    /// A linha nasce parada: nada abre até o primeiro `querer(true)`.
    #[allow(dead_code)]
    pub fn nova() -> Self {
        Self::de(Fonte::Embutida)
    }

    pub fn de(fonte: Fonte) -> Self {
        let (tx, rx) = mpsc::channel();
        let dela = fonte.clone();
        let _ = std::thread::Builder::new().name("vitrine-musica".into()).spawn(move || {
            if let Err(e) = linha(rx, &dela) {
                eprintln!("musica do tema: {e}");
            }
        });
        Self { tx, tocando: false, fonte }
    }

    pub fn fonte(&self) -> &Fonte {
        &self.fonte
    }

    /// Toca (de onde parou) ou pausa. Só manda alguma coisa à linha quando muda.
    pub fn querer(&mut self, tocar: bool) {
        if tocar != self.tocando {
            self.tocando = tocar;
            let _ = self.tx.send(if tocar { Ordem::Tocar } else { Ordem::Pausar });
        }
    }
}

/// Espera até chegar `Tocar`. `false`: a `Musica` foi solta.
fn esperar_tocar(rx: &Receiver<Ordem>) -> bool {
    loop {
        match rx.recv() {
            Ok(Ordem::Tocar) => return true,
            Ok(Ordem::Pausar) => {}
            Err(_) => return false,
        }
    }
}

fn linha(rx: Receiver<Ordem>, fonte: &Fonte) -> Result<(), String> {
    if !esperar_tocar(&rx) {
        return Ok(());
    }
    let mf = |e: windows::core::Error| format!("{e}");
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(mf)?;
    }
    let r = tocar(&rx, fonte);
    unsafe {
        let _ = MFShutdown();
    }
    r
}

/// O leitor da música, em ponto flutuante: na taxa `taxa` se o Windows converter, senão na do
/// arquivo. Devolve o leitor, a taxa e os canais que ele entrega.
fn abrir_leitor(fonte: &Fonte, taxa: Option<u32>) -> Result<(IMFSourceReader, u32, usize), String> {
    let mf = |e: windows::core::Error| format!("{e}");
    unsafe {
        let leitor = match fonte {
            Fonte::Embutida => {
                let memoria = windows::Win32::UI::Shell::SHCreateMemStream(Some(MP3)).ok_or("sem memória para o MP3")?;
                let fluxo = MFCreateMFByteStreamOnStream(&memoria).map_err(mf)?;
                // Sem nome de arquivo, o tipo diz ao Windows qual leitor usar.
                if let Ok(atributos) = fluxo.cast::<IMFAttributes>() {
                    let _ = atributos.SetString(&MF_BYTESTREAM_CONTENT_TYPE, windows::core::w!("audio/mpeg"));
                }
                MFCreateSourceReaderFromByteStream(&fluxo, None).map_err(mf)?
            }
            Fonte::Arquivo(p) => MFCreateSourceReaderFromURL(&windows::core::HSTRING::from(p.as_os_str()), None).map_err(mf)?,
        };
        let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        leitor.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(mf)?;
        leitor.SetStreamSelection(audio, true).map_err(mf)?;
        let pedir = |taxa: Option<u32>| -> windows::core::Result<()> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 32)?;
            if let Some(taxa) = taxa {
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, taxa)?;
                t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 8)?;
                t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, taxa * 8)?;
            }
            leitor.SetCurrentMediaType(audio, None, &t)
        };
        if taxa.is_none() || pedir(taxa).is_err() {
            pedir(None).map_err(mf)?;
        }
        let atual = leitor.GetCurrentMediaType(audio).map_err(mf)?;
        let ar = atual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(mf)?;
        // Taxa zero daria passo zero na conversão, e ela não sairia nunca do laço.
        if ar == 0 {
            return Err("música sem taxa".into());
        }
        let ac = atual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(mf)?.max(1) as usize;
        Ok((leitor, ar, ac))
    }
}

/// O próximo pedaço decodificado, em `saida` (intercalado, `ac` canais). No fim do arquivo
/// volta ao começo (a música não acaba) e devolve `true`.
fn ler(leitor: &IMFSourceReader, saida: &mut Vec<f32>) -> Result<bool, String> {
    let mf = |e: windows::core::Error| format!("{e}");
    let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    saida.clear();
    let mut flags = 0u32;
    let mut sample: Option<IMFSample> = None;
    unsafe { leitor.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut sample)) }.map_err(mf)?;
    // Com erro o leitor não traz amostra nem fim: seguir lendo seria um laço sem fim.
    if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
        return Err("o leitor de mídia parou com erro".into());
    }
    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
        let zero = PROPVARIANT::from(0i64);
        unsafe { leitor.SetCurrentPosition(&GUID::zeroed(), &zero) }.map_err(mf)?;
        return Ok(true);
    }
    let Some(sample) = sample else { return Ok(false) };
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().map_err(mf)?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(mf)?;
        saida.extend_from_slice(std::slice::from_raw_parts(ptr as *const f32, len as usize / 4));
        let _ = buffer.Unlock();
    }
    Ok(false)
}

fn tocar(rx: &Receiver<Ordem>, fonte: &Fonte) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("nenhum alto-falante")?;
    let suportado = device.default_output_config().map_err(|e| e.to_string())?;
    let formato = suportado.sample_format();
    let config: cpal::StreamConfig = suportado.into();
    let (taxa, canais) = (config.sample_rate, config.channels as usize);
    let (leitor, ar, ac) = abrir_leitor(fonte, Some(taxa))?;
    let ganho = crate::sound::volume_do_playnite(crate::sound::VOLUME_DA_MUSICA);

    // Um quarto de segundo no anel: a pausa e a volta respondem logo.
    let anel = HeapRb::<f32>::new((taxa as usize * canais / 4).max(4096));
    let (mut prod, mut cons) = anel.split();
    macro_rules! abrir {
        ($t:ty) => {{
            device
                .build_output_stream(
                    config.clone(),
                    move |dados: &mut [$t], _| {
                        for s in dados.iter_mut() {
                            *s = <$t>::from_sample(cons.try_pop().unwrap_or(0.0) * ganho);
                        }
                    },
                    |e| eprintln!("musica do tema: alto-falante: {e}"),
                    None,
                )
                .map_err(|e| e.to_string())
        }};
    }
    let stream = match formato {
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        outro => Err(format!("formato sem suporte: {outro:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;

    let (mut lido, mut saida) = (Vec::with_capacity(16_384), Vec::with_capacity(16_384));
    let (mut pos, mut ultimo) = (1.0f64, vec![0.0f32; ac]);
    let passo = ar as f64 / taxa as f64;
    /* UMA VOLTA INTEIRA SEM SOM É ARQUIVO VAZIO (a música vem do pacote do tema, de fora):
     * sem esta conta, fim, começo e fim de novo giravam sem parar, um núcleo inteiro. */
    let mut tocou_nesta_volta = false;
    // Uma ordem que chegou: a pausa para o aparelho e espera; `false` encerra.
    let atender = |ordem: Ordem| -> Result<bool, String> {
        if let Ordem::Pausar = ordem {
            stream.pause().map_err(|e| e.to_string())?;
            if !esperar_tocar(rx) {
                return Ok(false);
            }
            stream.play().map_err(|e| e.to_string())?;
        }
        Ok(true)
    };
    loop {
        match rx.try_recv() {
            Ok(ordem) => {
                if !atender(ordem)? {
                    return Ok(());
                }
            }
            Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => {}
        }
        if ler(&leitor, &mut lido)? {
            if !tocou_nesta_volta {
                return Err("a música não tem som".into());
            }
            tocou_nesta_volta = false;
        }
        tocou_nesta_volta |= !lido.is_empty();
        saida.clear();
        crate::midia_som::converter(&lido, ac, canais, passo, &mut pos, &mut ultimo, &mut saida);
        let mut feito = 0;
        while feito < saida.len() {
            feito += prod.push_slice(&saida[feito..]);
            if feito < saida.len() {
                // Anel cheio: espera o alto-falante, ouvindo as ordens enquanto isso.
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(ordem) => {
                        if !atender(ordem)? {
                            return Ok(());
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O MP3 do tema decodifica direto da memória, no formato do arquivo, e volta ao começo
    /// no fim (o laço), sem tocar nada.
    #[test]
    fn a_musica_do_tema_decodifica_e_da_a_volta() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
        }
        let (leitor, ar, ac) = abrir_leitor(&Fonte::Embutida, None).expect("o MP3 abre");
        assert_eq!((ar, ac), (44_100, 2));
        let mut lido = Vec::new();
        let mut quadros = 0;
        while quadros < 44_100 {
            ler(&leitor, &mut lido).unwrap();
            quadros += lido.len() / ac;
        }
        assert!(lido.iter().all(|v| v.is_finite()));
        // Do fim volta ao começo e continua dando som.
        unsafe { leitor.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(290_000_000i64)) }.unwrap();
        let mut voltas = 0;
        let mut depois = 0;
        for _ in 0..2000 {
            ler(&leitor, &mut lido).unwrap();
            if lido.is_empty() { voltas += 1; } else if voltas > 0 { depois += lido.len(); }
            if depois > 10_000 { break; }
        }
        assert!(voltas >= 1 && depois > 10_000, "voltas {voltas}, depois {depois}");
        // A música de um arquivo do disco (a do pacote do 360) abre e dá som do mesmo jeito.
        let dir = std::env::temp_dir().join(format!("tungsten-musica-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let arquivo = dir.join("musica.mp3");
        std::fs::write(&arquivo, MP3).unwrap();
        let (leitor, ar, _) = abrir_leitor(&Fonte::Arquivo(arquivo), None).expect("o arquivo abre");
        assert_eq!(ar, 44_100);
        ler(&leitor, &mut lido).unwrap();
        assert!(!lido.is_empty());
        drop(leitor);
        let _ = std::fs::remove_dir_all(&dir);
        unsafe {
            let _ = MFShutdown();
        }
    }

    /// Toca dois segundos de verdade (sai no alto-falante), pausa e volta.
    #[test]
    #[ignore]
    fn musica_de_verdade() {
        let mut m = Musica::nova();
        m.querer(true);
        std::thread::sleep(Duration::from_secs(2));
        m.querer(false);
        std::thread::sleep(Duration::from_millis(500));
        m.querer(true);
        std::thread::sleep(Duration::from_secs(1));
    }
}
