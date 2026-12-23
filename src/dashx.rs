//! O PACOTE DO DASHX360, de zivvoz: as imagens, os sons, os fundos e as aberturas que os temas
//! Xbox 360 (Metro) e Xbox 360 (Blades) usam.
//!
//! Projeto original: zivvoz / DashX360 (https://github.com/ZivvoZ/dashx360), inspirado nas
//! dashes do Xbox 360, da Microsoft. O desenho, as medidas e os tempos dos dois temas são os
//! dele, passados para cá em Rust (`x360.rs` e `blades.rs`).
//!
//! NADA DISTO VEM COM O TUNGSTEN. Os arquivos são da Microsoft (os sons, os ícones, os vídeos)
//! ou do autor (os fundos): quem quer os baixa do repositório dele, por uma linha das
//! Configurações, e eles são lidos do disco da pessoa. Sem o pacote, os dois temas funcionam
//! com fundos calculados e os ícones do Windows. Os sons e as duas aberturas (uns 12 MB) vêm de
//! lá sozinhos na primeira vez que um dos dois temas é usado; sem internet, valem os da casa.
//!
//! Um pacote só serve aos dois: fica em `%LOCALAPPDATA%\Vitrine\temas\dashx360`, com os caminhos
//! que ele tem dentro de `Assets/`. Só entram as pastas de `PASTAS` e os tipos de `TIPOS`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::sons_xbox::Som;
use crate::temas::Tema;

/// O repositório inteiro num zip, como o GitHub o entrega.
pub const LINK: &str = "https://codeload.github.com/ZivvoZ/dashx360/zip/refs/heads/main";

/// O que o tema usa, dentro de `Assets/`. O resto do repositório (capas, referências) fica fora.
const PASTAS: [&str; 7] = ["Audio/Sounds/", "Boot/", "Custom Files/Themes/", "Misc/", "Tiles/Social/", "Tiles/Marketplace/", "Blades/"];
const TIPOS: [&str; 6] = ["png", "jpg", "wav", "mp3", "mp4", "json"];
/// Nenhum arquivo do pacote passa disto.
const MAIOR: u64 = 60 * 1024 * 1024;

pub fn pasta() -> PathBuf {
    // Só nos testes de captura: um pacote de fora da pasta da pessoa.
    if let Some(p) = std::env::var_os("VITRINE_DASHX") { return PathBuf::from(p); }
    crate::settings::path().with_file_name("temas").join("dashx360")
}

/// O tema usa este pacote.
pub fn usa(tema: Tema) -> bool {
    tema.do_360()
}

fn desligado(tema: Tema) -> bool {
    crate::pacote_tema::pasta(tema).join("desligado").is_file()
}

/// O pacote está no disco.
pub fn tem() -> bool {
    pasta().join("pronto").is_file()
}

/// O pacote está no disco, e o tema o usa.
pub fn ligado(tema: Tema) -> bool {
    usa(tema) && tem() && !desligado(tema)
}

/// Os sons (e as aberturas) vieram sozinhos, sem o resto do pacote.
pub fn so_os_sons() -> bool {
    !tem() && pasta().join("sons").is_file()
}

/// Os sons estão no disco (com o pacote, ou só eles), e o tema os usa.
pub fn com_sons(tema: Tema) -> bool {
    usa(tema) && (tem() || so_os_sons()) && !desligado(tema)
}

/// Um arquivo do pacote, se ele existe e o tema o usa.
pub fn arquivo(tema: Tema, rel: &str) -> Option<PathBuf> {
    if !ligado(tema) { return None; }
    Some(pasta().join(rel)).filter(|p| p.is_file())
}

/// O caminho de uma entrada do zip dentro do pacote, ou nada quando ela não interessa.
/// O nome vem de fora: nada de subir de pasta, de unidade nem de barra invertida.
fn caminho(nome: &str) -> Option<String> {
    let nome = nome.replace('\\', "/");
    let rel = nome.split_once("Assets/").filter(|(antes, _)| antes.is_empty() || antes.ends_with('/')).map(|(_, d)| d.to_string())?;
    let ruim = |p: &str| p.is_empty() || p == "." || p == ".." || p.ends_with('.') || p.ends_with(' ') || p.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c));
    if rel.split('/').any(ruim) || !PASTAS.iter().any(|p| rel.starts_with(p)) { return None; }
    let tipo = rel.rsplit('.').next()?.to_ascii_lowercase();
    TIPOS.contains(&tipo.as_str()).then_some(rel)
}

/// O zip tem o pacote do DashX360 dentro.
pub fn e_o_pacote(zip: &Path) -> bool {
    let Ok(f) = std::fs::File::open(zip) else { return false };
    zip::ZipArchive::new(f).is_ok_and(|z| z.file_names().filter_map(caminho).any(|n| n.starts_with("Audio/Sounds/")))
}

/// Copia do zip o que os temas usam. Devolve quantos arquivos entraram.
pub fn instalar(zip: &Path) -> Result<usize, String> {
    instalar_em(zip, &pasta())
}

fn instalar_em(zip: &Path, destino: &Path) -> Result<usize, String> {
    let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "Esse pacote não abriu: não é um zip.".to_string())?;
    // Monta ao lado e troca no fim: um download pela metade não estraga o que havia.
    let novo = destino.with_file_name("dashx360-novo");
    let _ = std::fs::remove_dir_all(&novo);
    let mut n = 0;
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(|e| e.to_string())?;
        if !e.is_file() || e.size() > MAIOR { continue; }
        let Some(rel) = caminho(e.name()) else { continue };
        let alvo = novo.join(&rel);
        if let Some(p) = alvo.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mut saida = std::fs::File::create(&alvo).map_err(|e| e.to_string())?;
        std::io::copy(&mut e.take(MAIOR), &mut saida).map_err(|e| e.to_string())?;
        n += 1;
    }
    if n == 0 {
        let _ = std::fs::remove_dir_all(&novo);
        return Err("Esse pacote não é o do DashX360.".into());
    }
    std::fs::write(novo.join("pronto"), b"").map_err(|e| e.to_string())?;
    // O fundo escolhido e os fundos que a pessoa pôs continuam.
    if let Ok(t) = std::fs::read(destino.join("fundo.txt")) { let _ = std::fs::write(novo.join("fundo.txt"), t); }
    let velho = destino.with_file_name("dashx360-velho");
    let _ = std::fs::remove_dir_all(&velho);
    if destino.exists() { std::fs::rename(destino, &velho).map_err(|_| "Um arquivo do pacote antigo está em uso. Tente de novo.".to_string())?; }
    if let Err(e) = std::fs::rename(&novo, destino) {
        let _ = std::fs::rename(&velho, destino);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&velho);
    Ok(n)
}

/// Muda quando o que o tema mostra do pacote muda: as imagens são refeitas.
pub fn carimbo(tema: Tema) -> u64 {
    if !ligado(tema) { return 0; }
    let quando = pasta().join("pronto").metadata().and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(1, |d| d.as_nanos() as u64);
    fundo_escolhido().bytes().fold(quando | 1, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1
}

/// A da Metro e a da Blades.
const ABERTURAS: [&str; 2] = ["Boot/Boot Screen.mp4", "Boot/Blades Startup.mp4"];

/// A abertura do tema: a do pacote, ou a que veio sozinha com os sons.
pub fn intro(tema: Tema) -> Option<PathBuf> {
    if !com_sons(tema) { return None; }
    Some(pasta().join(ABERTURAS[(tema == Tema::Blades) as usize])).filter(|p| p.is_file())
}

/* ------------------------------------------------------------------ */
/* Os fundos ("Themes")                                                */
/* ------------------------------------------------------------------ */

/// Qual das quatro imagens de um fundo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tela { Inicio, Jogos, Apps, Ajustes }

pub const TELAS: [(Tela, &str); 4] = [(Tela::Inicio, "home.png"), (Tela::Jogos, "games.png"), (Tela::Apps, "apps.png"), (Tela::Ajustes, "settings.png")];

/// Os fundos do pacote: (a pasta, o nome para a tela). Sem o pacote, nenhum.
pub fn fundos(tema: Tema) -> Vec<(String, String)> {
    if !ligado(tema) { return Vec::new(); }
    let mut v: Vec<(String, String)> = std::fs::read_dir(pasta().join("Custom Files/Themes")).into_iter().flatten().flatten()
        .filter(|e| e.path().join("home.png").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .map(|p| { let nome = p.replace('_', " "); (p, nome) })
        .collect();
    v.sort_by_key(|(_, n)| n.to_lowercase());
    v
}

/// O fundo escolhido (a pasta dele); vazio, o padrão da dash.
pub fn fundo_escolhido() -> String {
    std::fs::read_to_string(pasta().join("fundo.txt")).map(|t| t.trim().to_string()).unwrap_or_default()
}

pub fn escolher_fundo(qual: &str) {
    if let Err(e) = std::fs::write(pasta().join("fundo.txt"), qual) { eprintln!("fundo do 360: {e}"); }
}

/// A imagem do fundo escolhido para uma tela; a do Início quando a dela falta.
pub fn imagem_do_fundo(tema: Tema, tela: Tela) -> Option<PathBuf> {
    let qual = fundo_escolhido();
    if qual.is_empty() || qual.contains(['/', '\\', ':']) || qual.contains("..") { return None; }
    let arq = TELAS.iter().find(|t| t.0 == tela).map_or("home.png", |t| t.1);
    arquivo(tema, &format!("Custom Files/Themes/{qual}/{arq}")).or_else(|| arquivo(tema, &format!("Custom Files/Themes/{qual}/home.png")))
}

/* ------------------------------------------------------------------ */
/* Os sons (AudioService.cs)                                           */
/* ------------------------------------------------------------------ */

/// Os sons das duas dashes, na ordem de `ARQUIVOS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Toque {
    Foco, Confirmar, Abrir, Fechar, Direita, Esquerda, Aviso,
    GuiaAbre, GuiaFecha, GuiaFoco, GuiaConfirma, GuiaVolta,
    /// As abas do guia, e as lâminas da Blades: da primeira para a segunda, e assim por diante.
    Lamina1, Lamina2, Lamina3, Lamina4,
    /// As lâminas do guia se abrindo, no fim da entrada dele (vai junto com `GuiaAbre`).
    LaminaAbre,
    /// Entrar numa categoria das Configurações.
    Caixa,
    /// As três teclas se revezam, e apagar tem a dela.
    Tecla1, Tecla2, Tecla3, Apagar,
    /// A dash aparecendo, depois da abertura.
    Entrada,
}
const QUANTOS: usize = Toque::Entrada as usize + 1;
/// Quando as lâminas se abrem depois de o guia ser chamado (`GuideWindow.cs`: 430 + 145 ms).
const LAMINA_DEPOIS: usize = 48 * 575;

/// (o da Metro, o da Blades), dentro de `Audio/Sounds/`.
const ARQUIVOS: [(&str, &str); QUANTOS] = [
    ("tile-hover.wav", "blades-hover.wav"),
    ("10. Select A.mp3", "blades-select.wav"),
    ("select-into-menu.wav", "blades-menu-open.wav"),
    ("select-out-menu.wav", "blades-back.wav"),
    // Os nomes dos arquivos são estes mesmos: no original a página da direita toca o "Left".
    ("08. Page Left.mp3", "blades-hover.wav"),
    ("09. Page Right.mp3", "blades-hover.wav"),
    ("notify-popup.wav", "notify-popup.wav"),
    ("hud-open.wav", "blades-guide-open.wav"),
    ("hud-close.wav", "blades-guide-close.wav"),
    ("guide-hover.wav", "blades-hover.wav"),
    ("guide-select.wav", "blades-select.wav"),
    ("guide-back.wav", "blades-back.wav"),
    ("blade-switch-1.wav", "blades-switch-marketplace-to-live.wav"),
    ("blade-switch-2.wav", "blades-switch-live-to-games.wav"),
    ("blade-switch-3.wav", "blades-switch-games-to-media.wav"),
    ("blade-switch-4.wav", "blades-switch-media-to-system.wav"),
    ("blade-open.wav", ""),
    ("11. Select A (Alt).mp3", "blades-select.wav"),
    ("8 (xwb).wav", "8 (xwb).wav"),
    ("29 (xwb).wav", "29 (xwb).wav"),
    ("31 (xwb).wav", "31 (xwb).wav"),
    ("7 (xwb).wav", "7 (xwb).wav"),
    ("startup-after-loading.wav", ""),
];

type Acervo = Vec<Vec<i16>>;
static METRO: OnceLock<Acervo> = OnceLock::new();
static BLADES: OnceLock<Acervo> = OnceLock::new();

fn acervo(tema: Tema) -> &'static OnceLock<Acervo> {
    if tema == Tema::Blades { &BLADES } else { &METRO }
}

/// De onde vêm os sons e as aberturas sem o pacote inteiro: o repositório, parado numa versão
/// conhecida.
const SOLTOS: &str = "https://raw.githubusercontent.com/ZivvoZ/dashx360/7d92705cf2131e6159120cfa5ae10736ddfabf68/Assets/";
/// O maior som tem 280 KB, e a maior abertura 8 MB.
const MAIOR_SOLTO: usize = 20 * 1024 * 1024;

/// Os arquivos de som das duas dashes, sem repetir.
fn nomes_dos_sons() -> Vec<&'static str> {
    let mut v: Vec<&str> = ARQUIVOS.iter().flat_map(|(m, b)| [*m, *b]).filter(|n| !n.is_empty()).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// O começo é o de um WAV, de um MP3 ou de um MP4, e não o de uma página de erro.
fn e_midia(b: &[u8]) -> bool {
    b.starts_with(b"RIFF") || b.starts_with(b"ID3") || matches!(b, [0xff, x, ..] if x & 0xe0 == 0xe0) || b.get(4..8) == Some(b"ftyp")
}

/// Baixa para `raiz` os arquivos dados (nomes do repositório) que ainda não estão no disco.
fn buscar_soltos(raiz: &Path, quais: &[String]) -> Result<(), String> {
    quais.iter().try_for_each(|rel| buscar(&format!("{SOLTOS}{rel}"), &raiz.join(rel), None))
}

/// Baixa um som ou um vídeo para `alvo`, se ele ainda não está lá. `sha256`: só vale este arquivo.
pub fn buscar(url: &str, alvo: &Path, sha256: Option<&str>) -> Result<(), String> {
    if alvo.is_file() { return Ok(()); }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let cliente = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(20)).timeout(std::time::Duration::from_secs(300))
            .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().map_err(|e| e.to_string())?;
        let mut resp = cliente.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
        let mut dados = Vec::new();
        while let Some(p) = resp.chunk().await.map_err(|e| e.to_string())? {
            dados.extend_from_slice(&p);
            if dados.len() > MAIOR_SOLTO { return Err(format!("{url}: grande demais")); }
        }
        if !e_midia(&dados) { return Err(format!("{url}: não é som nem vídeo")); }
        if sha256.is_some_and(|s| s != format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&dados))) { return Err(format!("{url}: não é mais o mesmo arquivo")); }
        if let Some(p) = alvo.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        // Escrito ao lado e trocado no fim: um arquivo pela metade nunca vale.
        let novo = alvo.with_extension("novo");
        std::fs::write(&novo, dados).and_then(|()| std::fs::rename(&novo, alvo)).map_err(|e| e.to_string())
    })
}

/// Baixa só os sons. A marca `sons` é a última a ser escrita: sem ela, eles não valem.
fn buscar_sons() -> Result<(), String> {
    buscar_soltos(&pasta(), &nomes_dos_sons().iter().map(|n| format!("Audio/Sounds/{n}")).collect::<Vec<_>>())?;
    std::fs::write(pasta().join("sons"), b"").map_err(|e| e.to_string())
}

/// Lê os sons do tema, fora da linha do desenho. Baixado o pacote, a leitura acontece na
/// próxima volta; feita uma vez, vale até fechar. Com `buscar`, os que faltam são baixados
/// antes, uma tentativa a cada vez que o programa abre.
pub fn carregar_sons(tema: Tema, buscar: bool) {
    use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    static LENDO: AtomicU8 = AtomicU8::new(0);
    static BUSCOU: AtomicBool = AtomicBool::new(false);
    let vez = if tema == Tema::Blades { 2 } else { 1 };
    if !usa(tema) || acervo(tema).get().is_some() || LENDO.load(Ordering::Relaxed) & vez != 0 { return; }
    let faltam = !com_sons(tema);
    if faltam && (!buscar || desligado(tema) || BUSCOU.swap(true, Ordering::Relaxed)) { return; }
    LENDO.fetch_or(vez, Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("sons-360".into()).spawn(move || {
        if faltam {
            if let Err(e) = buscar_sons() {
                eprintln!("sons do 360: {e}");
                LENDO.fetch_and(!vez, Ordering::Relaxed);
                return;
            }
        }
        let raiz = pasta().join("Audio/Sounds");
        let mut lidos: Acervo = ARQUIVOS.iter().map(|(m, b)| {
            let nome = if tema == Tema::Blades { b } else { m };
            if nome.is_empty() { return Vec::new(); }
            crate::pacote_tema::ler_som_estereo(&raiz.join(nome), 6).map(crate::sons_xbox::sem_espera).unwrap_or_default()
        }).collect();
        let lamina = std::mem::take(&mut lidos[Toque::LaminaAbre as usize]);
        juntar(&mut lidos[Toque::GuiaAbre as usize], &lamina, LAMINA_DEPOIS);
        // Faltando os principais, o pacote está quebrado: valem os da casa, e não se lê de novo.
        if !lidos[..4].iter().all(|s| !s.is_empty()) { return; }
        let _ = acervo(tema).set(lidos);
        // Com os sons já valendo, as aberturas: tocam da próxima vez que o Tungsten abrir.
        if buscar && !tem() {
            if let Err(e) = buscar_soltos(&pasta(), &ABERTURAS.map(String::from)) { eprintln!("aberturas do 360: {e}"); }
        }
        LENDO.fetch_and(!vez, Ordering::Relaxed);
    });
}

/// Põe `outro` por cima de `som` (os dois em estéreo), a partir de `quadro`.
fn juntar(som: &mut Vec<i16>, outro: &[i16], quadro: usize) {
    if som.is_empty() || outro.is_empty() { return; }
    let de = quadro * 2;
    if som.len() < de + outro.len() { som.resize(de + outro.len(), 0); }
    for (a, b) in som[de..].iter_mut().zip(outro) { *a = a.saturating_add(*b); }
}

/// Há com que tocar a navegação deste tema.
pub fn soa(tema: Tema) -> bool {
    usa(tema) && acervo(tema).get().is_some() && !desligado(tema)
}

pub fn amostras(tema: Tema, t: Toque) -> Option<(&'static [i16], f32)> {
    let v = &acervo(tema).get()?[t as usize];
    // O volume de fábrica do original é o cheio; aqui os cliques ficam na altura dos da casa.
    (!v.is_empty()).then_some((v.as_slice(), 0.45))
}

/// A tecla do teclado na tela: `vez` conta as letras escritas, que trocam de som em roda.
pub fn tecla(vez: usize) -> Toque { [Toque::Tecla1, Toque::Tecla2, Toque::Tecla3][vez % 3] }

/// Onde um gesto aconteceu.
#[derive(Clone, Copy, Debug, Default)]
pub struct Onde {
    /// O guia está aberto (antes, agora).
    pub guia: (bool, bool),
    /// De que aba para qual, na fileira de abas que mudou.
    pub abas: Option<(usize, usize)>,
    /// O gesto trocou de tela.
    pub pagina: bool,
    /// A pessoa já estava nas Configurações, e continua nelas.
    pub ajustes: bool,
}

/// O som de um gesto neste tema.
pub fn toque(tema: Tema, som: Som, Onde { guia, abas, pagina, ajustes }: Onde) -> Option<Toque> {
    let lamina = |a: usize, b: usize| [Toque::Lamina1, Toque::Lamina2, Toque::Lamina3, Toque::Lamina4][a.min(b).min(3)];
    Some(match (som, guia) {
        (Som::Abrir, (false, true)) => Toque::GuiaAbre,
        (Som::Fechar, (true, false)) => Toque::GuiaFecha,
        (Som::Proxima | Som::Anterior, (_, g)) if g || tema == Tema::Blades => abas.map_or(Toque::Foco, |(a, b)| lamina(a, b)),
        (Som::Proxima, _) => Toque::Direita,
        (Som::Anterior, _) => Toque::Esquerda,
        (Som::Foco, (_, true)) => Toque::GuiaFoco,
        (Som::Confirmar, (true, _)) => Toque::GuiaConfirma,
        (Som::Voltar, (true, _)) => Toque::GuiaVolta,
        (Som::Foco, _) => Toque::Foco,
        // Abrir uma tela é entrar num menu, e sair dela é sair dele (`OpenLibraryMenu`, `GoBack`).
        (Som::Confirmar, _) if pagina => if ajustes { Toque::Caixa } else { Toque::Abrir },
        (Som::Confirmar, _) => Toque::Confirmar,
        (Som::Voltar, _) => Toque::Fechar,
        (Som::Abrir, _) => Toque::Abrir,
        (Som::Fechar, _) => Toque::Fechar,
        (Som::Mensagem, _) => Toque::Aviso,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn so_entra_o_que_o_tema_usa_e_nada_sai_da_pasta() {
        assert_eq!(caminho("dashx360-main/Assets/Audio/Sounds/tile-hover.wav").as_deref(), Some("Audio/Sounds/tile-hover.wav"));
        assert_eq!(caminho(r"Assets\Misc\pin.png").as_deref(), Some("Misc/pin.png"));
        for ruim in ["dashx360-main/Assets/Misc/../../../../fora.png", "Assets/Misc/C:/x.png", "dashx360-main/app.ico", "x/Assets/Audio/Sounds/roda.exe",
            "Assets/GameArt/capa.png", "Assets//Misc/a.png", "Assets/Misc/", "MeusAssets/Misc/a.png", "Assets/Misc/a.png ", "Assets/Misc/aux?.png"] {
            assert_eq!(caminho(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn o_pacote_troca_inteiro_e_guarda_o_fundo_escolhido() {
        let dir = std::env::temp_dir().join(format!("tungsten-dashx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fazer = |nome: &str, entradas: &[(&str, &[u8])]| {
            let p = dir.join(nome);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for (n, d) in entradas { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); }
            z.finish().unwrap();
            p
        };
        let a = fazer("a.zip", &[("r-main/Assets/Audio/Sounds/tile-hover.wav", b"um"), ("r-main/Assets/Misc/pin.png", b"x"), ("r-main/readme.md", b"x"), ("r-main/Assets/../fora.png", b"x")]);
        let alvo = dir.join("dashx360");
        assert!(e_o_pacote(&a));
        assert_eq!(instalar_em(&a, &alvo).unwrap(), 2);
        std::fs::write(alvo.join("fundo.txt"), "Halo_4").unwrap();
        let b = fazer("b.zip", &[("Assets/Audio/Sounds/tile-hover.wav", b"dois")]);
        assert_eq!(instalar_em(&b, &alvo).unwrap(), 1);
        assert_eq!(std::fs::read(alvo.join("Audio/Sounds/tile-hover.wav")).unwrap(), b"dois");
        assert!(!alvo.join("Misc/pin.png").exists(), "o pacote velho saiu inteiro");
        assert_eq!(std::fs::read_to_string(alvo.join("fundo.txt")).unwrap(), "Halo_4");
        let nada = fazer("c.zip", &[("x/y.png", b"x")]);
        assert!(!e_o_pacote(&nada) && instalar_em(&nada, &alvo).is_err());
        assert!(alvo.join("pronto").is_file(), "um zip errado não apaga o que havia");
        assert!(!dir.join("fora.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Baixa da internet: `cargo test -- --ignored os_soltos_ainda_estao_la`.
    #[test]
    #[ignore]
    fn os_soltos_ainda_estao_la() {
        let dir = std::env::temp_dir().join(format!("tungsten-soltos-{}", std::process::id()));
        let quais: Vec<String> = nomes_dos_sons().iter().map(|n| format!("Audio/Sounds/{n}")).chain(ABERTURAS.map(String::from)).collect();
        buscar_soltos(&dir, &quais).unwrap();
        assert!(quais.iter().all(|q| dir.join(q).is_file()));
        assert!(buscar_soltos(&dir, &["Audio/Sounds/nao-existe.wav".into()]).is_err());
        for (i, o) in [&crate::pacote_tema::DO_SERIES, &crate::pacote_tema::DO_PS5].into_iter().enumerate() {
            let alvo = dir.join(format!("{i}.mp4"));
            assert!(buscar(o.url, &alvo, Some("outro")).is_err() && !alvo.exists());
            buscar(o.url, &alvo, Some(o.sha256)).unwrap();
            assert!(alvo.is_file());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn so_som_de_verdade_entra() {
        let nomes = nomes_dos_sons();
        assert!(nomes.contains(&"tile-hover.wav") && nomes.contains(&"blades-hover.wav") && !nomes.contains(&""));
        assert!(nomes.iter().all(|n| caminho(&format!("Assets/Audio/Sounds/{n}")).is_some()));
        assert!(ABERTURAS.iter().all(|a| caminho(&format!("Assets/{a}")).is_some()));
        assert!(e_midia(b"RIFF....WAVE") && e_midia(b"ID3\x04") && e_midia(&[0xff, 0xfb, 0x90]) && e_midia(b"\0\0\0\x20ftypisom"));
        assert!(!e_midia(b"<html>") && !e_midia(b"") && !e_midia(b"404: Not Found"));
    }

    #[test]
    fn cada_gesto_tem_o_som_do_original() {
        let m = Tema::Xbox360;
        let em = |antes, agora, abas| Onde { guia: (antes, agora), abas, ..Default::default() };
        assert_eq!(toque(m, Som::Foco, em(false, false, None)), Some(Toque::Foco));
        assert_eq!(toque(m, Som::Abrir, em(false, true, None)), Some(Toque::GuiaAbre));
        assert_eq!(toque(m, Som::Fechar, em(true, false, None)), Some(Toque::GuiaFecha));
        assert_eq!(toque(m, Som::Abrir, em(true, true, None)), Some(Toque::Abrir));
        assert_eq!(toque(m, Som::Proxima, em(false, false, Some((1, 2)))), Some(Toque::Direita));
        assert_eq!(toque(m, Som::Proxima, em(true, true, Some((1, 2)))), Some(Toque::Lamina2));
        assert_eq!(toque(m, Som::Anterior, em(true, true, Some((4, 3)))), Some(Toque::Lamina4));
        assert_eq!(toque(Tema::Blades, Som::Anterior, em(false, false, Some((1, 0)))), Some(Toque::Lamina1));
        assert_eq!(toque(m, Som::Conquista, em(false, false, None)), None);
        // O A que só age, o que abre uma tela, e o que entra numa categoria das Configurações.
        let abre = Onde { pagina: true, ..Default::default() };
        assert_eq!(toque(m, Som::Confirmar, Onde::default()), Some(Toque::Confirmar));
        assert_eq!(toque(m, Som::Confirmar, abre), Some(Toque::Abrir));
        assert_eq!(toque(m, Som::Confirmar, Onde { ajustes: true, ..abre }), Some(Toque::Caixa));
        assert_eq!(toque(m, Som::Voltar, abre), Some(Toque::Fechar));
        assert_eq!([0, 1, 2, 3].map(tecla), [Toque::Tecla1, Toque::Tecla2, Toque::Tecla3, Toque::Tecla1]);
        let mut som = vec![10i16, 20];
        juntar(&mut som, &[1, 2, 3, 4], 0);
        juntar(&mut som, &[i16::MAX, 5], 1);
        assert_eq!(som, [11, 22, i16::MAX, 9]);
    }
}
