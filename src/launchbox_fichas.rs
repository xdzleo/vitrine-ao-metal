//! As fichas de quem a Steam não tem: a base pública do LaunchBox (o `Metadata.xml` que
//! `launchbox.rs` já baixa para as capas).
//!
//! POR QUE: a ficha do Tungsten vinha toda da loja da Steam, pelo número do jogo lá. Jogo de
//! console do catálogo (PS2, PS1, Switch, Xbox 360…) não tem esse número, e a ficha ficava
//! vazia. O LaunchBox tem, para quase todos, a descrição, a data, a desenvolvedora, a
//! publicadora, os gêneros, a nota da comunidade, as capturas de tela e a arte de fundo.
//!
//! ONDE FICA: `launchbox-fichas.zip`, montado junto com o índice das capas. Dentro dele,
//! `indice.tsv` (nome → plataforma → número do jogo) e um `<número>.json` por jogo. O zip
//! deixa ler UMA ficha sem carregar as dezenas de milhares.
//!
//! O NÚMERO NA FICHA: `PRIMEIRO_NUMERO + número do LaunchBox`, para não bater com nenhum da
//! Steam (que estão bem abaixo). Quem vê um número desses sabe que a ficha é daqui.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};

/// Os números de ficha a partir daqui são do LaunchBox (os da Steam estão abaixo de 4 milhões).
pub const PRIMEIRO_NUMERO: u32 = 0xF000_0000;

pub fn e_do_launchbox(numero: u32) -> bool {
    numero >= PRIMEIRO_NUMERO
}

/// Os números de ficha da loja da Microsoft (jogos que não estão na Steam, como o GTA VI).
pub const LOJA_MS: u32 = 0xE000_0000;
/// A ficha do GTA VI, da loja da Microsoft (produto 9NL3WWNZLZZN).
pub const FICHA_GTA6: u32 = LOJA_MS + 1;

/// A ficha não é da Steam (LaunchBox ou loja da Microsoft): a arte vem do `fundo` dela, e
/// nada é pedido à Steam por este número.
pub fn fora_da_steam(numero: u32) -> bool {
    numero >= LOJA_MS
}

pub fn path(root: &Path) -> PathBuf {
    root.join("launchbox-fichas.zip")
}

const IMAGENS: &str = "https://images.launchbox-app.com/";
/// Quantas capturas de tela entram na ficha.
const MAX_CAPTURAS: usize = 8;

/// A ficha de um jogo, como o LaunchBox descreve.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FichaLb {
    pub nome: String,
    pub plataforma: String,
    pub resumo: String,
    /// "2007-03-13" (o começo da data ISO).
    pub lancamento: String,
    pub desenvolvedora: String,
    pub publicadora: String,
    /// "Action; Fighting".
    pub generos: String,
    /// Nota da comunidade, de 0 a 5, e quantas pessoas votaram.
    pub nota: f32,
    pub votos: u32,
    pub jogadores: String,
    /// Endereços completos das imagens.
    pub fundo: String,
    pub logo: String,
    pub capturas: Vec<String>,
}

/// O código de plataforma das fontes (`ps2`, `ns`, `x360`…) no nome que o LaunchBox usa.
pub fn plataforma_do_codigo(codigo: &str) -> Option<&'static str> {
    Some(match codigo.trim().to_ascii_lowercase().as_str() {
        "pc" | "windows" => "Windows",
        "ps1" | "psx" => "Sony Playstation",
        "ps2" => "Sony Playstation 2",
        "ps3" => "Sony Playstation 3",
        "ps4" => "Sony Playstation 4",
        "ps5" => "Sony Playstation 5",
        "psp" | "psx_psp" => "Sony PSP",
        "psv" | "vita" => "Sony Playstation Vita",
        "ns" | "switch" => "Nintendo Switch",
        "ns2" | "switch2" => "Nintendo Switch 2",
        "wii" => "Nintendo Wii",
        "wiiu" => "Nintendo Wii U",
        "gc" | "ngc" => "Nintendo GameCube",
        "n64" => "Nintendo 64",
        "nds" => "Nintendo DS",
        "3ds" | "n3ds" => "Nintendo 3DS",
        "gba" => "Nintendo Game Boy Advance",
        "snes" => "Super Nintendo Entertainment System",
        "nes" => "Nintendo Entertainment System",
        "xbox" => "Microsoft Xbox",
        "x360" | "xbox360" => "Microsoft Xbox 360",
        "xone" | "xbo" => "Microsoft Xbox One",
        "dc" => "Sega Dreamcast",
        "md" | "genesis" => "Sega Genesis",
        "saturn" => "Sega Saturn",
        // Os consoles dos Clássicos, pelo nome que a Biblioteca mostra (`emulators::System::label`).
        "playstation" => "Sony Playstation",
        "playstation 2" => "Sony Playstation 2",
        "playstation 3" => "Sony Playstation 3",
        "xbox 360" => "Microsoft Xbox 360",
        "nintendo switch" => "Nintendo Switch",
        "nintendo switch 2" => "Nintendo Switch 2",
        "atari 2600" => "Atari 2600",
        "atari 7800" => "Atari 7800",
        "atari lynx" => "Atari Lynx",
        "atari jaguar" => "Atari Jaguar",
        "colecovision" => "ColecoVision",
        "intellivision" => "Mattel Intellivision",
        "famicom disk system" => "Nintendo Famicom Disk System",
        "super nintendo" => "Super Nintendo Entertainment System",
        "nintendo 64" => "Nintendo 64",
        "virtual boy" => "Nintendo Virtual Boy",
        "game boy" => "Nintendo Game Boy",
        "game boy color" => "Nintendo Game Boy Color",
        "game boy advance" => "Nintendo Game Boy Advance",
        "nintendo ds" => "Nintendo DS",
        "sg-1000" => "Sega SG-1000",
        "master system" => "Sega Master System",
        "game gear" => "Sega Game Gear",
        "mega drive" => "Sega Genesis",
        "sega 32x" => "Sega 32X",
        "sega cd" => "Sega CD",
        "sega saturn" => "Sega Saturn",
        "dreamcast" => "Sega Dreamcast",
        "pc engine" => "NEC TurboGrafx-16",
        "pc engine cd" => "NEC TurboGrafx-CD",
        "neo geo pocket" => "SNK Neo Geo Pocket",
        "neo geo pocket color" => "SNK Neo Geo Pocket Color",
        "wonderswan" => "WonderSwan",
        "wonderswan color" => "WonderSwan Color",
        "3do" => "3DO Interactive Multiplayer",
        "playstation 4" => "Sony Playstation 4",
        "playstation 5" => "Sony Playstation 5",
        "ps vita" => "Sony Playstation Vita",
        "xbox one" => "Microsoft Xbox One",
        "wii u" => "Nintendo Wii U",
        "gamecube" => "Nintendo GameCube",
        "nintendo 3ds" => "Nintendo 3DS",
        "arcade" => "Arcade",
        // Um código que só as fontes usam ("gbc", "Sega Mega Drive/Genesis"): pelo nome que a
        // Biblioteca dá a ele. Sem isto, a ficha do jogo de Game Boy era a de outro console.
        outro => {
            let nome = crate::library::console_do_codigo(outro).to_ascii_lowercase();
            return if nome.is_empty() || nome == outro { None } else { plataforma_do_codigo(&nome) };
        }
    })
}

/// Uma plataforma do LaunchBox que é um dos consoles da Biblioteca.
pub fn e_de_console(plataforma: &str) -> bool {
    const FORA_DOS_EMULADORES: [&str; 10] = ["PlayStation 4", "PlayStation 5", "PS Vita", "Xbox", "Xbox One", "Wii", "Wii U", "GameCube", "Nintendo 3DS", "Arcade"];
    crate::emulators::System::ALL.iter().map(|s| s.label()).chain(FORA_DOS_EMULADORES)
        .any(|nome| plataforma_do_codigo(nome) == Some(plataforma))
}

/// Sem plataforma pedida (ou sem o jogo nela): PC primeiro, console atual antes de antigo.
fn ordem_da_plataforma(p: &str) -> u8 {
    match p {
        "Windows" => 0,
        "Nintendo Switch" | "Nintendo Switch 2" | "Sony Playstation 4" | "Sony Playstation 5" | "Microsoft Xbox One" | "Microsoft Xbox Series X/S" => 1,
        "Microsoft Xbox 360" | "Sony Playstation 3" | "Nintendo Wii U" | "Nintendo 3DS" => 2,
        "Sony Playstation 2" | "Nintendo GameCube" | "Nintendo Wii" | "Microsoft Xbox" | "Sony PSP" => 3,
        _ => 4,
    }
}

/* ------------------------------ montar ------------------------------ */

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#xD;", "").replace("&#xA;", "\n").replace("&amp;", "&")
}

/// O valor de `<Tag>valor</Tag>`, ou o começo de um que continua nas linhas seguintes.
fn abre(linha: &str) -> Option<(&str, &str, bool)> {
    let resto = linha.strip_prefix('<')?;
    let (tag, resto) = resto.split_once('>')?;
    if tag.starts_with('/') || tag.ends_with('/') || tag.contains(' ') { return None; }
    let fecho = format!("</{tag}>");
    match resto.strip_suffix(fecho.as_str()) {
        Some(v) => Some((tag, v, true)),
        None => Some((tag, resto, false)),
    }
}

/// Uma passada pelo `Metadata.xml`: o índice (chave do nome, plataforma, número) e as fichas.
pub fn montar(reader: impl BufRead) -> (Vec<(String, String, u32)>, HashMap<u32, FichaLb>) {
    #[derive(Default)]
    struct Bloco { campos: HashMap<String, String> }
    let mut fichas: HashMap<u32, FichaLb> = HashMap::new();
    let mut indice: Vec<(String, String, u32)> = Vec::new();
    let mut extras: Vec<(u32, String)> = Vec::new();
    // Por jogo: (capturas, fundo, logo), com a região de cada uma.
    let mut imagens: HashMap<u32, (Vec<(u8, String)>, Option<(u8, String)>, Option<(u8, String)>)> = HashMap::new();
    let mut atual: Option<(u8, Bloco)> = None;
    // Um campo que continua nas próximas linhas (a sinopse).
    let mut aberto: Option<(String, String)> = None;
    let regiao = |r: &str| -> u8 { match r { "" | "North America" | "World" | "United States" => 0, "Europe" | "United Kingdom" => 1, _ => 2 } };
    for linha in reader.split(b'\n') {
        crate::prioridade::ceder();
        let Ok(linha) = linha else { break };
        let linha = String::from_utf8_lossy(&linha);
        if let Some((tag, mut valor)) = aberto.take() {
            let fecho = format!("</{tag}>");
            match linha.trim_end().strip_suffix(fecho.as_str()) {
                Some(fim) => {
                    valor.push('\n');
                    valor.push_str(fim);
                    if let Some((_, b)) = atual.as_mut() { b.campos.insert(tag, valor); }
                }
                None => { valor.push('\n'); valor.push_str(&linha); aberto = Some((tag, valor)); }
            }
            continue;
        }
        let t = linha.trim();
        match t {
            "<Game>" => { atual = Some((0, Bloco::default())); continue; }
            "<GameAlternateName>" => { atual = Some((1, Bloco::default())); continue; }
            "<GameImage>" => { atual = Some((2, Bloco::default())); continue; }
            "</Game>" | "</GameAlternateName>" | "</GameImage>" => {
                let Some((tipo, b)) = atual.take() else { continue };
                let c = |k: &str| b.campos.get(k).map(|v| unescape(v.trim())).unwrap_or_default();
                let Ok(id) = c("DatabaseID").parse::<u32>() else { continue };
                match tipo {
                    0 => {
                        let nome = c("Name");
                        if nome.is_empty() { continue; }
                        let plataforma = c("Platform");
                        let chave = crate::steam::chave(&nome);
                        if !chave.is_empty() { indice.push((chave, plataforma.clone(), id)); }
                        let data = c("ReleaseDate");
                        fichas.insert(id, FichaLb {
                            nome,
                            plataforma,
                            resumo: c("Overview"),
                            lancamento: data.get(..10).unwrap_or("").to_string(),
                            desenvolvedora: c("Developer"),
                            publicadora: c("Publisher"),
                            generos: c("Genres"),
                            nota: c("CommunityRating").parse().unwrap_or(0.0),
                            votos: c("CommunityRatingCount").parse().unwrap_or(0),
                            jogadores: c("MaxPlayers"),
                            ..Default::default()
                        });
                    }
                    1 => { let n = c("AlternateName"); if !n.is_empty() { extras.push((id, n)); } }
                    _ => {
                        let arquivo = c("FileName");
                        if arquivo.is_empty() || arquivo.len() > 128 || !arquivo.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/')) { continue; }
                        let r = regiao(&c("Region"));
                        let e = imagens.entry(id).or_default();
                        match c("Type").as_str() {
                            "Screenshot - Gameplay" => e.0.push((r, arquivo)),
                            "Fanart - Background" => if e.1.as_ref().is_none_or(|(rr, _)| r < *rr) { e.1 = Some((r, arquivo)) },
                            "Clear Logo" => if e.2.as_ref().is_none_or(|(rr, _)| r < *rr) { e.2 = Some((r, arquivo)) },
                            _ => {}
                        }
                    }
                }
                continue;
            }
            _ => {}
        }
        let Some((_, b)) = atual.as_mut() else { continue };
        let Some((tag, valor, fechado)) = abre(t) else { continue };
        if fechado { b.campos.insert(tag.to_string(), valor.to_string()); } else { aberto = Some((tag.to_string(), valor.to_string())); }
    }
    for (id, nome) in extras {
        let (Some(f), chave) = (fichas.get(&id), crate::steam::chave(&nome)) else { continue };
        if !chave.is_empty() { indice.push((chave, f.plataforma.clone(), id)); }
    }
    for (id, (mut capturas, fundo, logo)) in imagens {
        let Some(f) = fichas.get_mut(&id) else { continue };
        capturas.sort_by_key(|(r, _)| *r);
        f.capturas = capturas.into_iter().take(MAX_CAPTURAS).map(|(_, a)| format!("{IMAGENS}{a}")).collect();
        f.fundo = fundo.map(|(_, a)| format!("{IMAGENS}{a}")).unwrap_or_default();
        f.logo = logo.map(|(_, a)| format!("{IMAGENS}{a}")).unwrap_or_default();
    }
    // Ficha sem nada para mostrar não vale o espaço.
    fichas.retain(|_, f| !f.resumo.is_empty() || !f.capturas.is_empty() || !f.fundo.is_empty());
    indice.retain(|(_, _, id)| fichas.contains_key(id));
    (indice, fichas)
}

/// Grava o zip das fichas (em nome temporário e renomeado).
pub fn gravar(destino: &Path, indice: &[(String, String, u32)], fichas: &HashMap<u32, FichaLb>) -> Option<()> {
    let temp = destino.with_extension("parcial");
    let arquivo = std::fs::File::create(&temp).ok()?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(arquivo));
    let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("indice.tsv", opcoes).ok()?;
    let mut texto = String::with_capacity(indice.len() * 48);
    for (k, p, id) in indice { texto.push_str(k); texto.push('\t'); texto.push_str(p); texto.push('\t'); texto.push_str(&id.to_string()); texto.push('\n'); }
    zip.write_all(texto.as_bytes()).ok()?;
    for (id, f) in fichas {
        zip.start_file(format!("{id}.json"), opcoes).ok()?;
        zip.write_all(&serde_json::to_vec(f).ok()?).ok()?;
    }
    zip.finish().ok()?;
    std::fs::rename(&temp, destino).ok()
}

/* ------------------------------ ler ------------------------------ */

/// O índice das fichas: nome → (plataforma, número).
pub struct Indice(HashMap<String, Vec<(String, u32)>>);

impl Indice {
    pub fn load(root: &Path) -> Option<Self> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path(root)).ok()?).ok()?;
        let mut texto = String::new();
        zip.by_name("indice.tsv").ok()?.read_to_string(&mut texto).ok()?;
        let mut mapa: HashMap<String, Vec<(String, u32)>> = HashMap::new();
        for linha in texto.lines() {
            let mut p = linha.split('\t');
            let (Some(k), Some(plat), Some(id)) = (p.next(), p.next(), p.next().and_then(|i| i.parse().ok())) else { continue };
            mapa.entry(k.to_string()).or_default().push((plat.to_string(), id));
        }
        (!mapa.is_empty()).then_some(Self(mapa))
    }

    /// O jogo pelo nome, na plataforma pedida quando ela existe (senão a de PC, a atual…).
    pub fn achar(&self, titulo: &str, plataforma: Option<&str>) -> Option<u32> {
        /* As formas do nome: como veio; sem as marcas entre colchetes do começo
         * ("[PS2-PS3] God of War II"); e com "and" e "&" trocados ("Hit And Run" é
         * "Hit & Run" no LaunchBox). Só o nome muda: o casamento continua exato. */
        let sem_marca = {
            let mut t = titulo.trim();
            while let Some(resto) = t.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(_, r)| r.trim_start()) { t = resto; }
            t.to_string()
        };
        let mut formas = vec![titulo.to_string()];
        for base in [titulo.to_string(), sem_marca] {
            for f in [base.clone(), base.replace(" And ", " & ").replace(" and ", " & "), base.replace(" & ", " and ")] {
                if !formas.contains(&f) { formas.push(f); }
            }
        }
        let de_console = plataforma.is_some_and(|p| p != "Windows");
        let achadas: Vec<_> = formas.iter().flat_map(|f| self.das_formas(f, de_console)).collect();
        /* A PLATAFORMA PEDIDA PRIMEIRO, EM TODAS AS FORMAS DO NOME: a forma mais fiel que
         * casava com outro console encerrava a busca, e a do console certo nem era olhada. */
        plataforma
            .and_then(|p| achadas.iter().find_map(|l| l.iter().filter(|(pp, _)| pp == p).map(|(_, id)| *id).min()))
            .or_else(|| achadas.first()?.iter().min_by_key(|(pp, id)| (ordem_da_plataforma(pp), *id)).map(|(_, id)| *id))
    }

    /// TODOS os jogos com este nome exato nesta plataforma. Mais de um é sinal de dúvida: há um
    /// "Prey" de 2006 e outro de 2017.
    pub fn todos(&self, titulo: &str, plataforma: &str) -> Vec<u32> {
        let mut v: Vec<u32> = self.0.get(&crate::steam::chave(titulo)).into_iter().flatten().filter(|(p, _)| p == plataforma).map(|(_, id)| *id).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Este nome é, no LaunchBox, o jogo `id`: o nome dele ou um dos nomes alternativos
    /// ("A.O.T. 2" é o Attack on Titan 2 de PC na Europa).
    pub fn e_o_mesmo(&self, nome: &str, id: u32) -> bool {
        let chaves: Vec<String> = std::iter::once(crate::steam::chave(nome))
            .chain(crate::steam::candidatos(nome).iter().map(|c| crate::steam::chave(c)))
            .filter(|c| !c.is_empty())
            .collect();
        chaves.iter().any(|c| self.0.get(c).is_some_and(|l| l.iter().any(|(_, i)| *i == id)))
    }

    /// Os jogos de cada forma do nome, da mais fiel para a mais curta.
    fn das_formas(&self, titulo: &str, de_console: bool) -> Vec<&Vec<(String, u32)>> {
        let formas = if de_console { crate::steam::candidatos_de_console(titulo) } else { crate::steam::candidatos(titulo) };
        formas.iter().filter_map(|c| self.0.get(&crate::steam::chave(c))).collect()
    }
}

/// A ficha de um jogo pelo número do LaunchBox.
pub fn ficha(root: &Path, id: u32) -> Option<FichaLb> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path(root)).ok()?).ok()?;
    let mut bytes = Vec::new();
    zip.by_name(&format!("{id}.json")).ok()?.read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// "2007-03-13" → "13/mar./2007", como a loja da Steam escreve em português.
pub fn data_por_extenso(iso: &str) -> String {
    const MESES: [&str; 12] = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];
    let mut p = iso.split('-');
    match (p.next(), p.next().and_then(|m| m.parse::<usize>().ok()), p.next().and_then(|d| d.parse::<u32>().ok())) {
        (Some(a), Some(m @ 1..=12), Some(d)) if a.len() == 4 => format!("{d:02}/{}/{a}", MESES[m - 1]),
        (Some(a), _, _) if a.len() == 4 => a.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" standalone="yes"?>
<LaunchBox>
  <Game>
    <Name>God of War II</Name>
    <ReleaseDate>2007-03-13T00:00:00-03:00</ReleaseDate>
    <Overview>Kratos is back.
He wants revenge &amp; more.</Overview>
    <DatabaseID>10</DatabaseID>
    <Platform>Sony Playstation 2</Platform>
    <Developer>SCE Santa Monica</Developer>
    <Publisher>Sony</Publisher>
    <Genres>Action; Adventure</Genres>
    <CommunityRating>4.6</CommunityRating>
    <CommunityRatingCount>120</CommunityRatingCount>
  </Game>
  <Game>
    <Name>God of War II</Name>
    <Overview>Remaster.</Overview>
    <DatabaseID>11</DatabaseID>
    <Platform>Sony Playstation 3</Platform>
  </Game>
  <Game>
    <Name>Sem nada</Name>
    <DatabaseID>12</DatabaseID>
    <Platform>Windows</Platform>
  </Game>
  <GameAlternateName>
    <AlternateName>Kratos Returns</AlternateName>
    <DatabaseID>10</DatabaseID>
  </GameAlternateName>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>a-b.jpg</FileName>
    <Type>Screenshot - Gameplay</Type>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>fundo.jpg</FileName>
    <Type>Fanart - Background</Type>
    <Region>Europe</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>..\evil.jpg</FileName>
    <Type>Screenshot - Gameplay</Type>
  </GameImage>
</LaunchBox>"#;

    #[test]
    fn monta_e_acha_pela_plataforma() {
        let (indice, fichas) = montar(XML.as_bytes());
        assert!(!fichas.contains_key(&12), "sem resumo nem imagem fica de fora");
        let f = &fichas[&10];
        assert_eq!(f.resumo, "Kratos is back.\nHe wants revenge & more.", "sinopse de várias linhas");
        assert_eq!(f.lancamento, "2007-03-13");
        assert_eq!(f.capturas, vec![format!("{IMAGENS}a-b.jpg")], "nome de arquivo estranho não vira endereço");
        assert_eq!(f.fundo, format!("{IMAGENS}fundo.jpg"));
        assert_eq!(f.nota, 4.6);

        let dir = std::env::temp_dir().join(format!("vitrine-lb-fichas-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        gravar(&path(&dir), &indice, &fichas).expect("zip");
        let i = Indice::load(&dir).expect("índice");
        assert_eq!(i.achar("God of War II [PAL/NTSC-J] [Multi+RUS]", Some("Sony Playstation 2")), Some(10));
        assert_eq!(i.achar("God of War II", Some("Sony Playstation 3")), Some(11));
        assert_eq!(i.achar("Kratos Returns", None), Some(10), "pelo nome alternativo");
        assert_eq!(ficha(&dir, 10).as_ref(), Some(f));
        assert!(i.achar("Jogo Que Não Existe", None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_e_plataforma() {
        assert_eq!(data_por_extenso("2007-03-13"), "13/mar./2007");
        assert_eq!(data_por_extenso("2007"), "2007");
        assert_eq!(data_por_extenso(""), "");
        assert_eq!(plataforma_do_codigo("ps2"), Some("Sony Playstation 2"));
        assert_eq!(plataforma_do_codigo("psx_psp"), Some("Sony PSP"));
        assert_eq!(plataforma_do_codigo("ZZZ"), None);
        assert!(e_do_launchbox(PRIMEIRO_NUMERO + 10) && !e_do_launchbox(1_627_720));
    }
}

#[cfg(test)]
mod cobertura {
    /// Quantos jogos de console do catálogo (a fonte com plataforma) acham ficha. SÓ LÊ.
    #[test]
    #[ignore = "lê o catálogo e o índice desta máquina"]
    fn cobertura_do_catalogo() {
        let raiz = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
        let indice = super::Indice::load(&raiz).expect("índice");
        let mut por: std::collections::BTreeMap<String, (u32, u32, Vec<String>)> = Default::default();
        for f in std::fs::read_dir(raiz.join("fontes")).unwrap().flatten() {
            let Ok(b) = std::fs::read(f.path()) else { continue };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else { continue };
            for d in v["downloads"].as_array().into_iter().flatten() {
                let plat = d["platform"].as_str().unwrap_or("");
                if plat.is_empty() { continue; }
                let titulo = crate::steam::strip_repack_noise(d["title"].as_str().unwrap_or(""));
                let achou = indice.achar(&titulo, super::plataforma_do_codigo(plat)).is_some();
                let e = por.entry(plat.to_string()).or_default();
                e.0 += 1;
                if achou { e.1 += 1 } else if e.2.len() < 4 { e.2.push(titulo) }
            }
        }
        for (p, (n, a, faltam)) in &por {
            println!("{p:8} {a:5}/{n:5} ({:.0}%)  ex.: {:?}", *a as f32 * 100.0 / *n as f32, faltam);
        }
    }
}

#[cfg(test)]
mod amostra {
    /// A ficha que a tela mostraria para alguns jogos de console. SÓ LÊ.
    #[test]
    #[ignore = "lê o índice desta máquina"]
    fn fichas_de_exemplo() {
        let raiz = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
        let i = super::Indice::load(&raiz).expect("índice");
        for (nome, plat) in [("Shadow of the Colossus", "ps2"), ("[PS2-PS3] God of War II", "ps3"), ("God of War II [PAL/NTSC-J] [Multi+RUS] [1.00]", "ps2"), ("The Simpsons: Hit And Run", "ps2"), ("Dragon Ball Z: Budokai Tenkaichi 3", "ps2")] {
            let titulo = crate::steam::strip_repack_noise(nome);
            match i.achar(&titulo, super::plataforma_do_codigo(plat)) {
                None => println!("{nome} [{plat}] -> NADA (limpo: {titulo:?})"),
                Some(id) => {
                    let f = super::ficha(&raiz, id).unwrap();
                    let g = crate::sources::ficha_do_launchbox(super::PRIMEIRO_NUMERO + id, f);
                    println!("{nome} [{plat}] -> {} | {} | {} | {} | {} capturas | fundo {} | {:.70}", g.name, g.release, g.developers, g.genres, g.screenshots.len(), !g.fundo.is_empty(), g.description.replace('\n', " "));
                }
            }
        }
    }
}

#[cfg(test)]
mod extras_de_verdade {
    /// Metacritic, tempo para zerar e conquistas de alguns jogos de console, pela rede.
    #[test]
    #[ignore = "rede e o índice desta máquina"]
    fn extras_de_exemplo() {
        let raiz = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
        let i = super::Indice::load(&raiz).expect("índice");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build().unwrap();
        for (nome, plat) in [("The Last of Us", "PlayStation 3"), ("Red Dead Redemption", "PlayStation 3"), ("Demon's Souls", "PlayStation 3"),
            ("Halo 3", "Xbox 360"), ("Gears of War 2", "Xbox 360"), ("Forza Horizon", "Xbox 360"),
            ("Super Mario Odyssey", "Nintendo Switch"), ("The Legend of Zelda: Breath of the Wild", "Nintendo Switch"), ("Mario Kart 8 Deluxe", "Nintendo Switch"),
            ("Mario Kart World", "Nintendo Switch 2"), ("Donkey Kong Bananza", "Nintendo Switch 2"), ("Pokémon Legends: Z-A", "Nintendo Switch 2")] {
            let Some(id) = i.achar(nome, super::plataforma_do_codigo(plat)) else { println!("{nome}: sem ficha"); continue };
            let mut g = crate::sources::ficha_do_launchbox(super::PRIMEIRO_NUMERO + id, super::ficha(&raiz, id).unwrap());
            rt.block_on(crate::sources::extras_de_console(&client, &mut g));
            println!("{nome} [{}] meta={} ({} criticas) usuarios={} | comunidade {} {}% de {} | jogadores {:?} | hltb={:?} | conquistas={}", g.plataforma, g.metacritic, g.meta_criticas, g.meta_usuarios, g.reviews, g.reviews_pct, g.reviews_total, g.jogadores, g.hltb, g.achievements_total);
        }
    }
}


#[cfg(test)]
mod aot2 {
    /// O que cada versão do Attack on Titan 2 do catálogo recebe: Steam ou LaunchBox. SÓ LÊ.
    #[test]
    #[ignore = "lê o catálogo e os índices desta máquina"]
    fn attack_on_titan_2() {
        let raiz = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
        let steam = crate::steam::Index::parse(&std::fs::read(crate::steam::Index::cache_path(&raiz)).unwrap()).unwrap();
        let lb = super::Indice::load(&raiz).unwrap();
        for (t, p) in [("Attack on Titan 2 – Final Battle [All DLCs + MULTi9] - [DODI Repack]", ""), ("Attack on Titan 2: Final Battle + All DLCs", ""), ("Attack on Titan 2 Build 19112019", ""),
                       ("A.O.T. 2 / Attack on Titan 2 [EUR/ENG] (v1.00)", "ps4"), ("Attack on Titan 2 Final Battle + 58 DLC [NSZ][RUS (Mod.)/ENG]", "ns")] {
            let limpo = crate::steam::strip_repack_noise(t);
            let appid = steam.find(t);
            let ficha = lb.achar(&limpo, super::plataforma_do_codigo(p)).and_then(|id| super::ficha(&raiz, id)).map(|f| format!("{} [{}] {} capturas", f.nome, f.plataforma, f.capturas.len()));
            println!("{t:.60} | limpo {limpo:?} | steam {appid:?} | launchbox {ficha:?}");
            if let Some(id) = lb.achar(&limpo, super::plataforma_do_codigo(p)) {
                let mut g = crate::sources::ficha_do_launchbox(super::PRIMEIRO_NUMERO + id, super::ficha(&raiz, id).unwrap());
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build().unwrap();
                rt.block_on(crate::sources::extras_de_console(&client, &mut g));
                println!("   -> resumo {} letras · fundo {} · {} · meta {} · hltb {:?} · conquistas {}", g.description.len(), !g.fundo.is_empty(), g.release, g.metacritic, g.hltb, g.achievements_total);
            }
        }
    }
}
