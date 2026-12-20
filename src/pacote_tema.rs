//! A intro e os sons de fora, por tema.
//!
//! O Tungsten não traz vídeo nem som de console nenhum. Quem tem os arquivos aponta para eles
//! (no disco, ou por um link copiado) e o tema passa a usá-los: a intro em tela cheia ao abrir,
//! e os sons de andar, confirmar, voltar e abrir um jogo. Vale um vídeo, sons soltos, um `.zip`
//! ou um pacote do Playnite (`.pext` e `.pthm`, que são zips).
//!
//! Tudo fica em `%LOCALAPPDATA%\Vitrine\temas\<tema>`, com nomes fixos. O arquivo `desligado`
//! na pasta guarda a escolha de não usar, sem apagar nada.
//!
//! O XBOX 360 LEVA MAIS: o pacote do tema do Playnite traz o papel de parede da NXE, o
//! logotipo do Xbox e a música de fundo, que o Tungsten não pode trazer (são da Microsoft).
//! Esses três só valem para ele: nos outros temas uma imagem do pacote é ignorada, e a música
//! de fundo nunca vira o som de voltar (o "back" de "background").

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::sound::Cue;
use crate::temas::Tema;

/// Um pacote com isto tudo já seria um engano: ninguém tem uma intro de meio giga.
const MAXIMO: u64 = 300 * 1024 * 1024;
const VIDEOS: [&str; 4] = ["mp4", "m4v", "mov", "wmv"];
const SONS: [&str; 5] = ["wav", "mp3", "m4a", "wma", "flac"];
const PACOTES: [&str; 3] = ["zip", "pext", "pthm"];
const IMAGENS: [&str; 3] = ["png", "jpg", "jpeg"];
const CUES: [(Cue, &str); 4] = [(Cue::Move, "mover"), (Cue::Accept, "aceitar"), (Cue::Back, "voltar"), (Cue::Launch, "abrir")];

/// O que a tela precisa saber do pacote do tema.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resumo {
    pub intro: bool,
    pub sons: usize,
    /// Só no Xbox 360: o fundo, o logotipo e a música (o arquivo, ligado ou não).
    pub fundo: bool,
    pub logo: bool,
    pub musica: Option<PathBuf>,
    /// Muda quando o fundo ou o logotipo em uso muda (outro arquivo, ligado ou desligado):
    /// as imagens do tema são refeitas.
    pub imagens: u64,
    pub ligado: bool,
    pub ocupado: bool,
    pub recado: String,
    /// O que o tema tem, para a tela.
    pub frase: String,
}

impl Resumo {
    pub fn tem_algo(&self) -> bool {
        self.intro || self.sons > 0 || self.fundo || self.logo || self.musica.is_some()
    }
}

/// "a, b e c".
fn juntar(partes: &[String]) -> String {
    match partes {
        [] => String::new(),
        [um] => um.clone(),
        [resto @ .., ultimo] => format!("{} e {ultimo}", resto.join(", ")),
    }
}

/// O que o pacote tem, numa frase: "Este tema tem intro e 4 sons próprios."
fn frase(intro: bool, sons: usize, fundo: bool, logo: bool, musica: bool) -> String {
    let mut partes = Vec::new();
    if intro { partes.push("intro".to_string()); }
    if sons > 0 { partes.push(if fundo || logo || musica { format!("{sons} sons") } else { "sons".into() }); }
    if fundo { partes.push("fundo".into()); }
    if logo { partes.push("logotipo".into()); }
    if musica { partes.push("música".into()); }
    match partes.len() {
        0 => "Este tema ainda não tem nenhum.".into(),
        1 if intro => "Este tema tem intro própria.".into(),
        1 if musica => "Este tema tem música própria.".into(),
        // O fundo ou o logotipo, sozinho.
        1 if sons == 0 => format!("Este tema tem {} próprio.", partes[0]),
        _ => format!("Este tema tem {} próprios.", juntar(&partes)),
    }
}

/// Um número que muda quando um dos arquivos muda (outro tamanho ou outra data).
fn carimbo(arquivos: &[Option<PathBuf>]) -> u64 {
    arquivos.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, a| {
        let m = a.as_ref().and_then(|a| a.metadata().ok());
        let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
        [m.map_or(u64::MAX, |m| m.len()), t].iter().fold(h, |h, v| (h ^ v).wrapping_mul(0x100_0000_01b3))
    })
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
    let (intro, sons) = (achar(&p, "intro", &VIDEOS).is_some(), CUES.iter().filter(|(_, n)| achar(&p, n, &SONS).is_some()).count());
    let o_360 = tema == Tema::Xbox360;
    let (f, l) = if o_360 { (achar(&p, "fundo", &IMAGENS), achar(&p, "logo", &IMAGENS)) } else { (None, None) };
    let musica = if o_360 { achar(&p, "musica", &SONS) } else { None };
    Resumo {
        intro,
        sons,
        fundo: f.is_some(),
        logo: l.is_some(),
        frase: frase(intro, sons, f.is_some(), l.is_some(), musica.is_some()),
        musica,
        imagens: if ligado { carimbo(&[f, l]) } else { 0 },
        ligado,
        ..Default::default()
    }
}

/// As peças do 360, se há e estão ligadas: o papel de parede, o logotipo e a música.
pub fn fundo(tema: Tema) -> Option<PathBuf> {
    so_do_360(tema, "fundo", &IMAGENS)
}

pub fn logo(tema: Tema) -> Option<PathBuf> {
    so_do_360(tema, "logo", &IMAGENS)
}

pub fn musica(tema: Tema) -> Option<PathBuf> {
    so_do_360(tema, "musica", &SONS)
}

/// Muda quando a música que o tema toca muda: outro arquivo, outro tamanho ou outra data.
pub fn carimbo_da_musica(tema: Tema) -> u64 {
    carimbo(&[musica(tema)])
}

fn so_do_360(tema: Tema, nome: &str, tipos: &[&str]) -> Option<PathBuf> {
    let p = pasta(tema);
    if tema != Tema::Xbox360 || p.join("desligado").is_file() { return None; }
    achar(&p, nome, tipos)
}

/// O vídeo da intro, se há um e está ligado.
pub fn intro(tema: Tema) -> Option<PathBuf> {
    let p = pasta(tema);
    if p.join("desligado").is_file() { return None; }
    achar(&p, "intro", &VIDEOS)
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
    let feito = if sim { std::fs::remove_file(&marca) } else { std::fs::write(&marca, b"") };
    if let Err(e) = feito { eprintln!("pacote do tema: {e}"); }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Peca { Intro, Som(usize), Fundo, Logo, Musica }

impl Peca {
    /// O nome com que fica na pasta, e os tipos que ele pode ter.
    fn arquivo(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Peca::Intro => ("intro", &VIDEOS),
            Peca::Som(k) => (CUES[k].1, &SONS),
            Peca::Fundo => ("fundo", &IMAGENS),
            Peca::Logo => ("logo", &IMAGENS),
            Peca::Musica => ("musica", &SONS),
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
    let o_360 = tema == Tema::Xbox360;
    if IMAGENS.contains(&ext.as_str()) {
        // O papel de parede e o logotipo que o tema da NXE traz ("Standard NXE.png" e
        // "Xbox Logo.png"); as outras imagens do pacote são ícones do próprio tema.
        if !o_360 { return None; }
        if tem(&["standardnxe"]) { return Some((Peca::Fundo, 3)); }
        if tem(&["wallpaper", "papeldeparede"]) || (tem(&["nxe"]) && tem(&["background", "fundo"])) { return Some((Peca::Fundo, 2)); }
        if tem(&["xboxlogo"]) { return Some((Peca::Logo, 2)); }
        return None;
    }
    if !SONS.contains(&ext.as_str()) { return None; }
    // A música de fundo nunca é um clique (e "background" tem "back").
    if tem(&["background", "music", "musica", "bgm", "soundtrack"]) {
        return o_360.then_some((Peca::Musica, if tem(&["background", "bgm"]) { 2 } else { 1 }));
    }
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
        return Err(if tema == Tema::Xbox360 { "Não achei intro, sons, fundo nem música nesse arquivo." } else { "Não achei intro nem sons de navegação nesse arquivo." }.into());
    }
    std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    let (mut intro, mut sons) = (false, 0);
    let mut extras: Vec<String> = Vec::new();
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
        // Um som (ou uma imagem) que o Windows não lê não substitui o que funcionava.
        let serve = copiado.and_then(|()| match peca {
            Peca::Som(_) | Peca::Musica => ler_som(&novo).map(|_| ()),
            Peca::Fundo | Peca::Logo => std::fs::read(&novo).map_err(|e| e.to_string())
                .and_then(|b| crate::covers::image_size(&b).map(|_| ()).map_err(|_| "não é uma imagem".to_string())),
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
            Peca::Fundo => extras.push("fundo".into()),
            Peca::Logo => extras.push("logotipo".into()),
            Peca::Musica => extras.push("música".into()),
        }
    }
    let _ = std::fs::remove_file(destino.join("desligado"));
    if !extras.is_empty() {
        // Na ordem em que a tela os mostra: o fundo, o logotipo, a música.
        let ordem = |e: &String| ["fundo", "logotipo", "música"].iter().position(|o| o == e);
        extras.sort_by_key(ordem);
        let mut partes = Vec::new();
        if intro { partes.push("intro".to_string()); }
        if sons > 0 { partes.push(format!("{sons} sons")); }
        partes.extend(extras);
        // Sozinha, a peça manda na palavra: "Fundo pronto.", "Música pronta.".
        let pronto = match partes.as_slice() {
            [so] if so == "música" => "pronta",
            [_] => "pronto",
            _ => "prontos",
        };
        let mut t = juntar(&partes);
        if let Some(c) = t.get(..1) { t.replace_range(..1, &c.to_uppercase()); }
        return Ok(format!("{t} {pronto}.{}", if intro { " A intro toca na próxima abertura." } else { "" }));
    }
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
pub fn baixar(tema: Tema, link: &str) -> Result<String, String> {
    baixar_em(tema, &pasta(tema), link)
}

fn baixar_em(tema: Tema, destino: &Path, link: &str) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let temp = std::env::temp_dir().join(format!("tungsten-tema-{}-{}", tema.chave(), std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let r = rt.block_on(async {
        let cliente = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(20)).timeout(std::time::Duration::from_secs(600))
            .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().map_err(|e| e.to_string())?;
        let mut resp = cliente.get(link).send().await.and_then(|r| r.error_for_status()).map_err(|_| "O link não respondeu.".to_string())?;
        // O nome vem do endereço final: um link curto leva ao arquivo.
        let nome = resp.url().path_segments().and_then(|mut s| s.next_back()).unwrap_or("").to_string();
        let do_link = link.split(['?', '#']).next().and_then(|l| l.rsplit('/').next()).unwrap_or("").to_string();
        let conhecido = |n: &str| { let t = tipo(n); VIDEOS.contains(&t.as_str()) || SONS.contains(&t.as_str()) || PACOTES.contains(&t.as_str()) || IMAGENS.contains(&t.as_str()) };
        let nome = [nome, do_link].into_iter().find(|n| conhecido(n)).ok_or("O link tem que ser direto para um vídeo, um som ou um pacote (.zip, .pext, .pthm).")?;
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
    let r = r.and_then(|alvo| instalar_em(tema, destino, &[alvo]));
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
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Vídeo, sons, imagens ou pacote"), pszSpec: w!("*.mp4;*.m4v;*.mov;*.wmv;*.wav;*.mp3;*.m4a;*.wma;*.flac;*.png;*.jpg;*.jpeg;*.zip;*.pext;*.pthm") }]).ok()?;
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
pub fn ler_som(p: &Path) -> Result<Vec<i16>, String> {
    use windows::Win32::Media::MediaFoundation::*;
    const TAXA: u32 = 48_000;
    let mf = |e: windows::core::Error| e.to_string();
    let mut mono: Vec<f32> = Vec::new();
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
            while mono.len() < taxa as usize * 5 {
                let (mut flags, mut amostra) = (0u32, None);
                reader.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut amostra)).map_err(mf)?;
                if let Some(a) = amostra {
                    let b = a.ConvertToContiguousBuffer().map_err(mf)?;
                    let (mut dados, mut n) = (std::ptr::null_mut(), 0u32);
                    b.Lock(&mut dados, None, Some(&mut n)).map_err(mf)?;
                    let bytes = std::slice::from_raw_parts(dados as *const u8, n as usize);
                    mono.extend(bytes.chunks_exact(4 * canais).map(|q| q.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).sum::<f32>() / canais as f32));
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
    mono.truncate(taxa as usize * 5);
    if mono.is_empty() { return Err("sem som".into()); }
    let passo = taxa as f64 / TAXA as f64;
    let total = (mono.len() as f64 / passo) as usize;
    let mut out: Vec<i16> = (0..total).map(|n| {
        let x = n as f64 * passo;
        let (i, f) = (x as usize, (x - x.floor()) as f32);
        let a = mono[i.min(mono.len() - 1)];
        let b = mono[(i + 1).min(mono.len() - 1)];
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

    /// Um PNG 2×2 de verdade (blocos "stored" do deflate).
    fn png() -> Vec<u8> {
        fn crc(d: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in d {
                c ^= b as u32;
                for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
            }
            !c
        }
        fn pedaco(out: &mut Vec<u8>, tipo: &[u8], d: &[u8]) {
            out.extend((d.len() as u32).to_be_bytes());
            let mut t = tipo.to_vec();
            t.extend(d);
            out.extend(&t);
            out.extend(crc(&t).to_be_bytes());
        }
        let cru: Vec<u8> = (0..2).flat_map(|_| [0u8, 9, 200, 9, 255, 9, 200, 9, 255]).collect();
        let mut z = vec![0x78, 0x01, 1];
        z.extend((cru.len() as u16).to_le_bytes());
        z.extend((!(cru.len() as u16)).to_le_bytes());
        z.extend(&cru);
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &cru { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
        z.extend(((b << 16) | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend(2u32.to_be_bytes());
        ihdr.extend(2u32.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        pedaco(&mut out, b"IHDR", &ihdr);
        pedaco(&mut out, b"IDAT", &z);
        pedaco(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn a_musica_de_fundo_nunca_vira_o_som_de_voltar() {
        for tema in Tema::TODOS {
            assert_ne!(classificar(tema, "Audio/background.mp3").map(|c| c.0), Some(Peca::Som(2)), "{tema:?}");
            assert_eq!(classificar(tema, "Sounds/Back.wav").map(|c| c.0), Some(Peca::Som(2)));
        }
        assert_eq!(classificar(Tema::Xbox360, "Audio/background.mp3").map(|c| c.0), Some(Peca::Musica));
        assert_eq!(classificar(Tema::Ps5ish, "Audio/background.mp3"), None, "o PS5ish já traz a música dele");
        // As imagens só valem no 360, e só o fundo e o logotipo.
        assert_eq!(classificar(Tema::Xbox360, "Images/Standard NXE.png").map(|c| c.0), Some(Peca::Fundo));
        assert_eq!(classificar(Tema::Xbox360, "Images/Xbox Logo.png").map(|c| c.0), Some(Peca::Logo));
        assert_eq!(classificar(Tema::Xbox360, "Images/Icons/Settings.png"), None);
        assert_eq!(classificar(Tema::Xbox, "Images/Standard NXE.png"), None);
    }

    #[test]
    fn o_pacote_do_360_traz_o_fundo_o_logotipo_e_a_musica() {
        let dir = std::env::temp_dir().join(format!("tungsten-pacote-360-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pacote = dir.join("Xbox360NXE.pthm");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&pacote).unwrap());
        let op = zip::write::SimpleFileOptions::default();
        let (som, foto) = (wav(330.0, 44_100, 2), png());
        for (nome, dados) in [("Images/Standard NXE.png", foto.as_slice()), ("Images/Xbox Logo.png", &foto), ("Images/Icons/Gear.png", &foto),
            ("Audio/background.wav", &som), ("Audio/Navigate.wav", &som), ("Audio/Back.wav", &som), ("theme.yaml", b"Name: NXE")] {
            z.start_file(nome, op).unwrap();
            z.write_all(dados).unwrap();
        }
        z.finish().unwrap();
        let alvo = dir.join("saida");
        let recado = instalar_em(Tema::Xbox360, &alvo, std::slice::from_ref(&pacote)).unwrap();
        assert_eq!(recado, "2 sons, fundo, logotipo e música prontos.");
        let mut nomes: Vec<_> = std::fs::read_dir(&alvo).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        nomes.sort();
        assert_eq!(nomes, ["fundo.png", "logo.png", "mover.wav", "musica.wav", "voltar.wav"]);
        // Nos outros temas o mesmo pacote só dá os sons, e a música não vira o voltar.
        let outro = dir.join("outro");
        assert_eq!(instalar_em(Tema::Ps5ish, &outro, &[pacote]).unwrap(), "2 sons prontos.");
        let voltar = std::fs::read(outro.join("voltar.wav")).unwrap();
        assert_eq!(voltar, som, "o voltar é o Back.wav");
        // Uma imagem estragada não substitui a que funcionava.
        let ruim = dir.join("Standard NXE.png");
        std::fs::write(&ruim, b"isto nao e imagem").unwrap();
        assert!(instalar_em(Tema::Xbox360, &alvo, &[ruim]).is_err());
        assert_eq!(std::fs::read(alvo.join("fundo.png")).unwrap(), foto);
        // Uma peça sozinha concorda com ela.
        let boa = dir.join("Wallpaper.png");
        std::fs::write(&boa, &foto).unwrap();
        assert_eq!(instalar_em(Tema::Xbox360, &alvo, &[boa]).unwrap(), "Fundo pronto.");
        let fundo_so = dir.join("background music.wav");
        std::fs::write(&fundo_so, &som).unwrap();
        assert_eq!(instalar_em(Tema::Xbox360, &alvo, &[fundo_so]).unwrap(), "Música pronta.");
        assert_eq!(frase(false, 0, true, false, false), "Este tema tem fundo próprio.");
        assert_eq!(frase(false, 0, false, true, false), "Este tema tem logotipo próprio.");
        assert_eq!(frase(false, 0, false, false, true), "Este tema tem música própria.");
        assert_eq!(frase(false, 2, true, true, true), "Este tema tem 2 sons, fundo, logotipo e música próprios.");
        assert_eq!(frase(true, 4, false, false, false), "Este tema tem intro e sons próprios.");
        let _ = std::fs::remove_dir_all(&dir);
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
