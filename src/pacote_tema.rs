//! A intro e os sons de fora, por tema.
//!
//! O Tungsten não traz vídeo nem som de console nenhum. As aberturas do Series X, do PS5 e
//! dos dois 360 são baixadas de onde alguém as publicou, na primeira vez que o tema é usado.
//! Quem tem os arquivos aponta para eles
//! (no disco, ou por um link copiado) e o tema passa a usá-los: a intro em tela cheia ao abrir,
//! e os sons de andar, confirmar, voltar e abrir um jogo. Vale um vídeo, sons soltos, um `.zip`
//! ou um pacote do Playnite (`.pext` e `.pthm`, que são zips).
//!
//! Tudo fica em `%LOCALAPPDATA%\Vitrine\temas\<tema>`, com nomes fixos. O arquivo `desligado`
//! na pasta guarda a escolha de não usar, sem apagar nada.
//!
//! OS DOIS TEMAS DO XBOX 360 LEVAM MAIS: usam o pacote do DashX360 (ver `dashx.rs`), com os
//! ícones, os fundos, os sons e a abertura das dashes. Um vídeo ou um som solto da pessoa
//! continua valendo por cima dele. A música de fundo de um pacote nunca vira o som de voltar
//! (o "back" de "background").

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::sound::Cue;
use crate::temas::Tema;

/// Um pacote com isto tudo já seria um engano: ninguém tem uma intro de meio giga.
const MAXIMO: u64 = 300 * 1024 * 1024;
const VIDEOS: [&str; 4] = ["mp4", "m4v", "mov", "wmv"];
const SONS: [&str; 5] = ["wav", "mp3", "m4a", "wma", "flac"];
const PACOTES: [&str; 3] = ["zip", "pext", "pthm"];
const CUES: [(Cue, &str); 4] = [(Cue::Move, "mover"), (Cue::Accept, "aceitar"), (Cue::Back, "voltar"), (Cue::Launch, "abrir")];

/// O que a tela precisa saber do pacote do tema.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resumo {
    pub intro: bool,
    pub sons: usize,
    /// O pacote do DashX360 está no disco (nos temas do Xbox 360).
    pub dashx: bool,
    /// Muda quando as imagens do pacote em uso mudam (outro pacote, outro fundo, ligado ou
    /// desligado): a folha do tema é refeita.
    pub imagens: u64,
    pub ligado: bool,
    pub ocupado: bool,
    pub recado: String,
    /// O que o tema tem, para a tela.
    pub frase: String,
}

impl Resumo {
    pub fn tem_algo(&self) -> bool {
        self.intro || self.sons > 0 || self.dashx
    }
}

/// O que o pacote tem, numa frase: "Este tema tem intro e sons próprios."
fn frase(intro: bool, sons: usize, dashx: bool) -> String {
    match (dashx, intro, sons > 0) {
        (true, _, _) => "O pacote do DashX360: ícones, fundos, sons e abertura.",
        (_, true, true) => "Este tema tem intro e sons próprios.",
        (_, true, false) => "Este tema tem intro própria.",
        (_, false, true) => "Este tema tem sons próprios.",
        _ => "Este tema ainda não tem nenhum.",
    }.into()
}

pub fn pasta(tema: Tema) -> PathBuf {
    crate::settings::path().with_file_name("temas").join(tema.chave())
}

fn achar(pasta: &Path, nome: &str, tipos: &[&str]) -> Option<PathBuf> {
    tipos.iter().map(|t| pasta.join(format!("{nome}.{t}"))).find(|p| p.is_file())
}

pub fn resumo(tema: Tema) -> Resumo {
    let p = pasta(tema);
    let ligado = !p.join("desligado").is_file();
    let (intro, sons) = (achar(&p, "intro", &VIDEOS).or_else(|| original_no_disco(tema)).is_some(), CUES.iter().filter(|(_, n)| achar(&p, n, &SONS).is_some()).count());
    let dashx = crate::dashx::usa(tema) && crate::dashx::tem();
    // Nos do 360, os sons e a abertura vêm sozinhos; o pacote traz o resto.
    let soltos = crate::dashx::usa(tema) && crate::dashx::so_os_sons();
    let frase = if soltos { "Já tem os sons e a abertura do 360. O pacote do DashX360 traz também os ícones e os fundos.".into() } else { frase(intro, sons, dashx) };
    Resumo { intro: intro || soltos, sons, dashx, frase, imagens: crate::dashx::carimbo(tema), ligado, ..Default::default() }
}

/// A abertura de um console, onde alguém a publicou. O vídeo é da Microsoft ou da Sony: fica no
/// disco da pessoa e não vai com o Tungsten.
pub(crate) struct Original {
    pub url: &'static str,
    pub sha256: &'static str,
    /// Até onde ela toca, em segundos, quando não é inteira.
    pub ate: Option<f32>,
}

/// Do tema de snrgarb para o Playnite, parado numa versão conhecida.
pub(crate) const DO_SERIES: Original = Original {
    url: "https://raw.githubusercontent.com/snrgarb/xbox-series-theme/e6bf7cb82f4f8adb5ff3a0fdfa6b9863ac84b806/extension/XboxSeries.Extension/Videos/XboxSeriesX.mp4",
    sha256: "d06be990e1dabc9d54f65291462c4505a0075b7ca3ee14d3d34dcceeaf689042",
    ate: None,
};
/// Do Internet Archive. Depois dos 10 s ela só espera o botão PS.
pub(crate) const DO_PS5: Original = Original {
    url: "https://archive.org/download/play-station-5-ps-5-startup-sound-1080p/PlayStation%205%20%23PS5%20Startup%20Sound%20%281080p%29.mp4",
    sha256: "d94853cf4bdc8d219d16e754dd0b72d947d97e17d28bf1bfeab189a9820c3baa",
    ate: Some(10.0),
};

fn original(tema: Tema) -> Option<(&'static Original, PathBuf)> {
    let o = match tema { Tema::Xbox => &DO_SERIES, Tema::Ps5ish => &DO_PS5, _ => return None };
    Some((o, pasta(tema).join("original.mp4")))
}

fn original_no_disco(tema: Tema) -> Option<PathBuf> {
    original(tema).map(|o| o.1).filter(|p| p.is_file())
}

/// Até onde o vídeo da intro toca, quando não é até o fim.
pub fn corte(tema: Tema, video: Option<&Path>) -> Option<f32> {
    original(tema).filter(|(_, p)| video == Some(p.as_path()))?.0.ate
}

/// Baixa a abertura do console quando o tema dele está em uso e não tem nenhuma: uma tentativa a
/// cada vez que o programa abre, ao lado do laço. Ela toca da próxima vez.
pub fn buscar_original(tema: Tema) {
    use std::sync::atomic::{AtomicU8, Ordering};
    static BUSCOU: AtomicU8 = AtomicU8::new(0);
    let vez = 1 << tema as u8;
    if BUSCOU.fetch_or(vez, Ordering::Relaxed) & vez != 0 { return; }
    let Some((o, alvo)) = original(tema) else { return };
    if pasta(tema).join("desligado").is_file() || intro(tema).is_some() { return; }
    let _ = std::thread::Builder::new().name("abertura-original".into()).spawn(move || {
        if let Err(e) = crate::dashx::buscar(o.url, &alvo, Some(o.sha256)) { eprintln!("abertura do console: {e}"); }
    });
}

/// O vídeo da intro, se há um e está ligado.
pub fn intro(tema: Tema) -> Option<PathBuf> {
    let p = pasta(tema);
    if p.join("desligado").is_file() { return None; }
    achar(&p, "intro", &VIDEOS).or_else(|| original_no_disco(tema)).or_else(|| crate::dashx::intro(tema))
}

/// Os sons do pacote, na ordem de `Cue::index`. O que falta usa o de confirmar, para não
/// misturar sons de dois lugares; sem som nenhum, nada muda.
pub fn sons(tema: Tema) -> [Option<Vec<i16>>; 4] {
    let p = pasta(tema);
    if p.join("desligado").is_file() { return Default::default(); }
    let mut lidos = CUES.map(|(_, n)| achar(&p, n, &SONS).and_then(|c| ler_som(&c).map_err(|e| eprintln!("som do tema: {}: {e}", c.display())).ok()));
    let reserva = lidos[1].clone().or_else(|| lidos[0].clone());
    for l in &mut lidos { if l.is_none() { l.clone_from(&reserva); } }
    lidos
}

pub fn ligar(tema: Tema, sim: bool) {
    let marca = pasta(tema).join("desligado");
    let feito = if sim { std::fs::remove_file(&marca) } else { std::fs::create_dir_all(pasta(tema)).and_then(|()| std::fs::write(&marca, b"")) };
    if let Err(e) = feito { eprintln!("pacote do tema: {e}"); }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Peca { Intro, Som(usize) }

impl Peca {
    /// O nome com que fica na pasta, e os tipos que ele pode ter.
    fn arquivo(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Peca::Intro => ("intro", &VIDEOS),
            Peca::Som(k) => (CUES[k].1, &SONS),
        }
    }
}

fn tipo(nome: &str) -> String {
    Path::new(nome).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Que peça um arquivo é, pelo nome, e o quanto o nome combina com o tema.
fn classificar(tema: Tema, caminho: &str) -> Option<(Peca, u32)> {
    let nome: String = caminho.rsplit(['/', '\\']).next()?.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '.').collect();
    let ext = tipo(&nome);
    let tem = |p: &[&str]| p.iter().any(|p| nome.contains(p));
    if VIDEOS.contains(&ext.as_str()) {
        let do_tema = match tema {
            Tema::Xbox if tem(&["seriesx"]) => 40,
            Tema::Xbox if tem(&["series"]) => 30,
            Tema::Ps5ish if tem(&["ps5", "playstation5"]) => 40,
            _ => 0,
        };
        return Some((Peca::Intro, 1 + do_tema + if tem(&["intro", "boot", "startup"]) { 10 } else { 0 }));
    }
    if !SONS.contains(&ext.as_str()) { return None; }
    // A música de fundo nunca é um clique (e "background" tem "back").
    if tem(&["background", "music", "musica", "bgm", "soundtrack"]) { return None; }
    const NOMES: [(usize, &[&str]); 4] = [
        (2, &["promptclose", "back", "voltar", "cancel", "return"]),
        (0, &["navigat", "mover", "move", "focus", "hover", "scroll"]),
        (3, &["launch", "abrir", "gamestart"]),
        (1, &["enter", "activation", "select", "accept", "confirm", "aceitar"]),
    ];
    let (k, _) = NOMES.into_iter().find(|(_, n)| tem(n))?;
    // De uma série numerada, o primeiro.
    Some((Peca::Som(k), if nome.contains('1') { 3 } else { 2 }))
}

/// Guarda o que servir dos arquivos dados. Devolve o recado para a tela.
pub fn instalar(tema: Tema, arquivos: &[PathBuf]) -> Result<String, String> {
    if let Some(z) = arquivos.iter().find(|a| tema.do_360() && crate::dashx::e_o_pacote(a)) {
        let n = crate::dashx::instalar(z)?;
        let _ = std::fs::remove_file(pasta(tema).join("desligado"));
        return Ok(format!("Pacote do DashX360 pronto: {n} arquivos. A abertura toca na próxima vez."));
    }
    instalar_em(tema, &pasta(tema), arquivos)
}

fn instalar_em(tema: Tema, destino: &Path, arquivos: &[PathBuf]) -> Result<String, String> {
    // Primeiro a lista do que há, para escolher o melhor de cada peça; só então copiar.
    enum De { Disco(PathBuf), Pacote(PathBuf, usize) }
    let mut melhores: Vec<(Peca, u32, String, De)> = Vec::new();
    let mut por = |nome: &str, de: De| {
        let Some((peca, nota)) = classificar(tema, nome) else { return };
        match melhores.iter_mut().find(|m| m.0 == peca) {
            Some(m) if m.1 >= nota => {}
            Some(m) => *m = (peca, nota, tipo(nome), de),
            None => melhores.push((peca, nota, tipo(nome), de)),
        }
    };
    for a in arquivos {
        let nome = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if PACOTES.contains(&tipo(nome).as_str()) {
            let mut zip = abrir_zip(a)?;
            for i in 0..zip.len() {
                let Ok(e) = zip.by_index(i) else { continue };
                if e.is_file() && e.size() <= MAXIMO { let n = e.name().to_string(); drop(e); por(&n, De::Pacote(a.clone(), i)); }
            }
        } else {
            por(nome, De::Disco(a.clone()));
        }
    }
    if melhores.is_empty() {
        return Err("Não achei intro nem sons de navegação nesse arquivo.".into());
    }
    std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    let (mut intro, mut sons) = (false, 0);
    for (peca, _, ext, de) in melhores {
        let (nome, tipos) = peca.arquivo();
        let novo = destino.join(format!("novo-{nome}.{ext}"));
        let copiado = match de {
            De::Disco(p) => std::fs::copy(p, &novo).map(|_| ()).map_err(|e| e.to_string()),
            De::Pacote(p, i) => abrir_zip(&p).and_then(|mut z| {
                let e = z.by_index(i).map_err(|e| e.to_string())?;
                let mut f = std::fs::File::create(&novo).map_err(|e| e.to_string())?;
                std::io::copy(&mut e.take(MAXIMO), &mut f).map(|_| ()).map_err(|e| e.to_string())
            }),
        };
        // Um som que o Windows não lê não substitui o que funcionava.
        let serve = copiado.and_then(|()| match peca {
            Peca::Som(_) => ler_som(&novo).map(|_| ()),
            Peca::Intro => Ok(()),
        });
        if let Err(e) = serve {
            let _ = std::fs::remove_file(&novo);
            eprintln!("pacote do tema: {nome}: {e}");
            continue;
        }
        for t in tipos { let _ = std::fs::remove_file(destino.join(format!("{nome}.{t}"))); }
        std::fs::rename(&novo, destino.join(format!("{nome}.{ext}"))).map_err(|e| e.to_string())?;
        match peca {
            Peca::Intro => intro = true,
            Peca::Som(_) => sons += 1,
        }
    }
    let _ = std::fs::remove_file(destino.join("desligado"));
    match (intro, sons) {
        (false, 0) => Err("O Windows não conseguiu ler os arquivos.".into()),
        (true, 0) => Ok("Intro pronta. Ela toca na próxima vez que o Tungsten abrir.".into()),
        (false, n) => Ok(format!("{n} sons prontos.")),
        (true, n) => Ok(format!("Intro e {n} sons prontos. A intro toca na próxima abertura.")),
    }
}

fn abrir_zip(p: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(f).map_err(|_| "Esse pacote não abriu: não é um zip.".to_string())
}

/// Baixa o link que a pessoa copiou e guarda o que servir dele. Numa thread, nunca no laço.
/// Nos temas do Xbox 360 o link é sempre o do pacote do DashX360 (`dashx::LINK`).
pub fn baixar(tema: Tema, link: &str) -> Result<String, String> {
    if link == crate::dashx::LINK {
        return trazer(tema, link, Some("dashx360.zip"), |alvo| instalar(tema, &[alvo.to_path_buf()]));
    }
    baixar_em(tema, &pasta(tema), link)
}

fn baixar_em(tema: Tema, destino: &Path, link: &str) -> Result<String, String> {
    trazer(tema, link, None, |alvo| instalar_em(tema, destino, &[alvo.to_path_buf()]))
}

/// Baixa `link` para uma pasta temporária, entrega o arquivo a `usar` e limpa tudo. `como`: o
/// nome do arquivo, para um link que não o diz.
fn trazer(tema: Tema, link: &str, como: Option<&str>, usar: impl FnOnce(&Path) -> Result<String, String>) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let temp = std::env::temp_dir().join(format!("tungsten-tema-{}-{}", tema.chave(), std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let r = rt.block_on(async {
        let cliente = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(20)).timeout(std::time::Duration::from_secs(1200))
            .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().map_err(|e| e.to_string())?;
        let mut resp = cliente.get(link).send().await.and_then(|r| r.error_for_status()).map_err(|_| "O link não respondeu.".to_string())?;
        // O nome vem do endereço final: um link curto leva ao arquivo.
        let nome = resp.url().path_segments().and_then(|mut s| s.next_back()).unwrap_or("").to_string();
        let do_link = link.split(['?', '#']).next().and_then(|l| l.rsplit('/').next()).unwrap_or("").to_string();
        let conhecido = |n: &str| { let t = tipo(n); VIDEOS.contains(&t.as_str()) || SONS.contains(&t.as_str()) || PACOTES.contains(&t.as_str()) };
        let nome = como.map(str::to_string).or_else(|| [nome, do_link].into_iter().find(|n| conhecido(n)))
            .ok_or("O link tem que ser direto para um vídeo, um som ou um pacote (.zip, .pext, .pthm).")?;
        let limpo: String = nome.chars().map(|c| if c.is_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
        let alvo = temp.join(limpo);
        let mut f = std::fs::File::create(&alvo).map_err(|e| e.to_string())?;
        let mut total = 0u64;
        while let Some(parte) = resp.chunk().await.map_err(|_| "O download caiu no meio. Tente de novo.".to_string())? {
            total += parte.len() as u64;
            if total > MAXIMO { return Err("Esse arquivo é grande demais para uma intro.".to_string()); }
            f.write_all(&parte).map_err(|e| e.to_string())?;
        }
        Ok(alvo)
    });
    let r = r.and_then(|alvo| usar(&alvo));
    let _ = std::fs::remove_dir_all(&temp);
    r
}

/// A janela do Windows de escolher arquivos. `None`: a pessoa desistiu.
pub fn escolher(dona: isize) -> Option<Vec<PathBuf>> {
    use windows::core::w;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST).ok()?;
        d.SetTitle(w!("Intro e sons do tema")).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Vídeo, sons ou pacote"), pszSpec: w!("*.mp4;*.m4v;*.mov;*.wmv;*.wav;*.mp3;*.m4a;*.wma;*.flac;*.zip;*.pext;*.pthm") }]).ok()?;
        d.Show(HWND(dona as *mut _)).ok()?;
        let itens = d.GetResults().ok()?;
        let mut v = Vec::new();
        for i in 0..itens.GetCount().ok()? {
            let nome = itens.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            if let Ok(t) = nome.to_string() { v.push(PathBuf::from(t)); }
            CoTaskMemFree(Some(nome.0 as *const _));
        }
        Some(v)
    }
}

/// Um som do disco como o motor da interface toca: 16 bits, um canal, 48 kHz. Cinco segundos
/// no máximo, e só os primeiros: é um clique, e não uma música.
pub fn ler_som(p: &Path) -> Result<Vec<i16>, String> { decodificar(p, 5, 1) }

/// O mesmo, nos dois canais (intercalados), até `segundos`.
pub fn ler_som_estereo(p: &Path, segundos: usize) -> Result<Vec<i16>, String> { decodificar(p, segundos, 2) }

/// `saem`: 1 (tudo somado num canal) ou 2 (os dois primeiros; o de um canal só se repete).
fn decodificar(p: &Path, segundos: usize, saem: usize) -> Result<Vec<i16>, String> {
    use windows::Win32::Media::MediaFoundation::*;
    const TAXA: u32 = 48_000;
    let mf = |e: windows::core::Error| e.to_string();
    let mut lidos: Vec<f32> = Vec::new();
    let taxa;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(mf)?;
        let lido = (|| -> Result<u32, String> {
            let reader = MFCreateSourceReaderFromURL(&windows::core::HSTRING::from(p.as_os_str()), None).map_err(mf)?;
            let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(mf)?;
            reader.SetStreamSelection(audio, true).map_err(mf)?;
            let t = MFCreateMediaType().map_err(mf)?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(mf)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(mf)?;
            reader.SetCurrentMediaType(audio, None, &t).map_err(mf)?;
            let atual = reader.GetCurrentMediaType(audio).map_err(mf)?;
            let taxa = atual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(mf)?.max(1);
            let canais = atual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(mf)?.max(1) as usize;
            while lidos.len() < taxa as usize * segundos * saem {
                let (mut flags, mut amostra) = (0u32, None);
                reader.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut amostra)).map_err(mf)?;
                if let Some(a) = amostra {
                    let b = a.ConvertToContiguousBuffer().map_err(mf)?;
                    let (mut dados, mut n) = (std::ptr::null_mut(), 0u32);
                    b.Lock(&mut dados, None, Some(&mut n)).map_err(mf)?;
                    let bytes = std::slice::from_raw_parts(dados as *const u8, n as usize);
                    let valor = |c: &[u8]| f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                    for q in bytes.chunks_exact(4 * canais) {
                        if saem == 1 { lidos.push(q.chunks_exact(4).map(valor).sum::<f32>() / canais as f32); }
                        else { lidos.extend([valor(&q[..4]), valor(&q[4 * (canais - 1).min(1)..][..4])]); }
                    }
                    let _ = b.Unlock();
                }
                // Com erro o leitor não traz amostra nem fim: seguir lendo seria um laço sem fim.
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 { break; }
            }
            Ok(taxa)
        })();
        let _ = MFShutdown();
        taxa = lido?;
    }
    lidos.truncate(taxa as usize * segundos * saem);
    let quadros = lidos.len() / saem;
    if quadros == 0 { return Err("sem som".into()); }
    let passo = taxa as f64 / TAXA as f64;
    let total = (quadros as f64 / passo) as usize;
    let mut out: Vec<i16> = (0..total * saem).map(|k| {
        let (n, canal) = (k / saem, k % saem);
        let x = n as f64 * passo;
        let (i, f) = (x as usize, (x - x.floor()) as f32);
        let a = lidos[i.min(quadros - 1) * saem + canal];
        let b = lidos[(i + 1).min(quadros - 1) * saem + canal];
        ((a + (b - a) * f).clamp(-1.0, 1.0) * i16::MAX as f32) as i16
    }).collect();
    // As pontas em zero: degrau é estalo.
    let n = out.len();
    let borda = 96.min(n / 4);
    for k in 0..borda {
        out[n - 1 - k] = (out[n - 1 - k] as i32 * k as i32 / borda as i32) as i16;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(hz: f32, taxa: u32, canais: u16) -> Vec<u8> {
        let n = taxa / 5;
        let mut dados = Vec::new();
        for k in 0..n {
            let v = ((k as f32 / taxa as f32 * hz * std::f32::consts::TAU).sin() * 12_000.0) as i16;
            for _ in 0..canais { dados.extend(v.to_le_bytes()); }
        }
        let bloco = canais * 2;
        let mut w = b"RIFF".to_vec();
        w.extend((36 + dados.len() as u32).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(canais.to_le_bytes());
        w.extend(taxa.to_le_bytes());
        w.extend((taxa * bloco as u32).to_le_bytes());
        w.extend(bloco.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend((dados.len() as u32).to_le_bytes());
        w.extend(dados);
        w
    }

    #[test]
    fn um_pacote_do_playnite_vira_intro_e_sons() {
        let dir = std::env::temp_dir().join(format!("tungsten-pacote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pacote = dir.join("tema.pext");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&pacote).unwrap());
        let op = zip::write::SimpleFileOptions::default();
        let som = wav(440.0, 44_100, 2);
        for (nome, dados) in [("Videos/Xbox360.mp4", b"velho".as_slice()), ("Videos/XboxSeriesX.mp4", b"certo"), ("Videos/XboxSeriesS.mp4", b"irmao"),
            ("Sounds/Navigate2.wav", &som), ("Sounds/Navigate1.wav", &som), ("Sounds/Enter.wav", &som), ("Sounds/PromptClose.wav", &som), ("Sounds/PowerOff.wav", &som), ("../../fora.dll", b"x")] {
            z.start_file(nome, op).unwrap();
            z.write_all(dados).unwrap();
        }
        z.finish().unwrap();
        let alvo = dir.join("saida");
        let recado = instalar_em(Tema::Xbox, &alvo, &[pacote]).unwrap();
        assert!(recado.contains("Intro e 3 sons"), "{recado}");
        assert_eq!(std::fs::read(alvo.join("intro.mp4")).unwrap(), b"certo");
        let mut nomes: Vec<_> = std::fs::read_dir(&alvo).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        nomes.sort();
        assert_eq!(nomes, ["aceitar.wav", "intro.mp4", "mover.wav", "voltar.wav"], "só as peças, com os nomes daqui");
        let s = ler_som(&alvo.join("mover.wav")).unwrap();
        assert!((s.len() as i32 - 9600).abs() < 200, "um quinto de segundo a 48 kHz: {}", s.len());
        assert!(s.iter().map(|v| v.unsigned_abs()).max().unwrap() > 10_000 && s[s.len() - 1] == 0);
        // O que não é som não substitui o que funcionava.
        let ruim = dir.join("navigation.wav");
        std::fs::write(&ruim, b"isto nao e som").unwrap();
        assert!(instalar_em(Tema::Xbox, &alvo, &[ruim]).is_err());
        assert!(ler_som(&alvo.join("mover.wav")).is_ok());
        let nada = dir.join("foto.zip");
        std::fs::write(&nada, b"nada").unwrap();
        assert!(instalar_em(Tema::Xbox, &alvo, &[nada]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_musica_de_fundo_nunca_vira_o_som_de_voltar() {
        for tema in Tema::TODOS {
            assert_ne!(classificar(tema, "Audio/background.mp3").map(|c| c.0), Some(Peca::Som(2)), "{tema:?}");
            assert_eq!(classificar(tema, "Sounds/Back.wav").map(|c| c.0), Some(Peca::Som(2)));
        }
        assert_eq!(classificar(Tema::Xbox360, "Images/Icons/Settings.png"), None);
    }

    #[test]
    fn a_frase_diz_o_que_o_tema_tem() {
        assert_eq!(frase(true, 4, false), "Este tema tem intro e sons próprios.");
        assert_eq!(frase(false, 0, false), "Este tema ainda não tem nenhum.");
        assert!(frase(true, 4, true).contains("DashX360"));
    }

    /// O botão de baixar, contra um servidor daqui: o pacote certo, o link morto e o link que
    /// não é de arquivo.
    #[test]
    fn o_link_copiado_baixa_e_instala() {
        let mut corpo = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut corpo);
        for (nome, dados) in [("a/boot.mp4", b"video".to_vec()), ("a/navigation.wav", wav(300.0, 48_000, 1))] {
            z.start_file(nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&dados).unwrap();
        }
        z.finish().unwrap();
        let corpo = corpo.into_inner();
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", porta.local_addr().unwrap());
        std::thread::spawn(move || for c in porta.incoming().flatten() {
            let mut c = c;
            let mut pedido = [0u8; 2048];
            let n = c.read(&mut pedido).unwrap_or(0);
            let ok = pedido[..n].starts_with(b"GET /tema.pthm");
            let _ = write!(c, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if ok { "200 OK" } else { "404 Not Found" }, if ok { corpo.len() } else { 0 });
            if ok { let _ = c.write_all(&corpo); }
        });
        let dir = std::env::temp_dir().join(format!("tungsten-baixa-{}", std::process::id()));
        let recado = baixar_em(Tema::Ps5ish, &dir, &format!("{base}/tema.pthm?x=1")).unwrap();
        assert!(recado.contains("Intro e 1 sons"), "{recado}");
        assert!(dir.join("intro.mp4").is_file() && dir.join("mover.wav").is_file());
        assert!(baixar_em(Tema::Ps5ish, &dir, &format!("{base}/outro.zip")).unwrap_err().contains("não respondeu"));
        assert!(baixar_em(Tema::Ps5ish, &dir, &base).is_err());
        assert!(dir.join("intro.mp4").is_file(), "a falha não apaga o que havia");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
