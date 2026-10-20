//! Capa para título de catálogo: casar o nome com o catálogo da Steam.
//!
//! O PROBLEMA: as fontes de catálogo listam título e endereço de download, e
//! mais nada. Não há arte. Sem capa, uma grade de dez mil títulos é uma parede
//! de degradês, e a pessoa não reconhece nada.
//!
//! A SOLUÇÃO, QUE É A MESMA QUE O HYDRA USA: a Steam publica a lista inteira de
//! aplicativos dela — identificador e nome — e serve a arte de capa por
//! endereço fixo derivado do identificador. Casar o nome do título com essa
//! lista dá o identificador, e o identificador dá a capa.
//!
//! O NOME É O PROBLEMA DE VERDADE. Um título de fonte vem assim:
//!
//! > `Elden Ring: Shadow of the Erdtree Deluxe Edition v1.12 + 6 DLCs`
//!
//! e a Steam chama de `ELDEN RING`. Casar exige normalizar os dois lados com as
//! MESMAS regras, e as regras aqui são as do Hydra, lidas do código dele:
//! tirar o ano entre parênteses, tirar o nome da edição especial, trocar ponto
//! e sublinhado por espaço, remover tudo o que não é letra, dígito ou espaço, e
//! colapsar os espaços que sobraram.
//!
//! POR QUE AS MESMAS REGRAS E NÃO REGRAS MELHORES: porque as fontes foram
//! escritas por gente que testou contra o Hydra. Uma normalização "melhor" que
//! discorde da dele casaria menos, não mais.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

/// A lista de aplicativos da Steam. Dois formatos: o da API antiga
/// (`{"applist":{"apps":[...]}}`) e o do espelho comunitário, uma lista simples
/// (`[{"appid":..,"name":..}]`).
#[derive(Deserialize)]
#[serde(untagged)]
enum AppList {
    Wrapped { applist: Apps },
    Plain(Vec<App>),
}

#[derive(Deserialize)]
struct Apps {
    apps: Vec<App>,
}

#[derive(Deserialize)]
struct App {
    appid: u32,
    name: String,
}

/// De onde vem a lista inteira, na ordem em que se tenta.
///
/// A Valve REMOVEU `ISteamApps/GetAppList/v2` (responde 404); o substituto
/// oficial, `IStoreService/GetAppList`, exige chave de API. O espelho público
/// `jsnli/steamappidlist` é regenerado todo dia a partir da lista oficial
/// (conferido em 20/10/2026: atualizado no mesmo dia, 19,7 MB). O endereço
/// antigo continua primeiro, caso a Valve o devolva.
pub const APP_LIST_URLS: &[&str] = &[
    "https://api.steampowered.com/ISteamApps/GetAppList/v2/",
    "https://raw.githubusercontent.com/jsnli/steamappidlist/master/data/games_appid.json",
];

/// A arte de capa em retrato, 600x900 — exatamente a proporção do cartão.
///
/// Existem outras artes por aplicativo (cabeçalho em paisagem, plano de fundo),
/// e nenhuma serve: recortar paisagem para retrato corta justamente o título
/// impresso na arte.
pub fn cover_url(appid: u32) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg")
}

/// Normaliza um nome para comparação.
///
/// As regras são as do Hydra, na mesma ordem. Ver a nota no topo do arquivo
/// para o motivo de copiá-las em vez de melhorá-las.
pub fn normalize(name: &str) -> String {
    let lower = name.to_lowercase();

    // Ano de lançamento entre parênteses: "(2019)".
    let mut out = String::with_capacity(lower.len());
    let bytes: Vec<char> = lower.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '('
            && i + 5 < bytes.len()
            && bytes[i + 1..i + 5].iter().all(|c| c.is_ascii_digit())
            && bytes[i + 5] == ')'
        {
            i += 6;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }

    // Nome de edição especial. A lista é a do Hydra.
    const EDITIONS: [&str; 13] = [
        "goty",
        "deluxe",
        "standard",
        "ultimate",
        "definitive",
        "enhanced",
        "collector's",
        "collectors",
        "premium",
        "digital",
        "limited",
        "game of the year",
        "reloaded",
    ];
    for edition in EDITIONS {
        // Só quando seguido de "edition": "Premium" sozinho pode ser parte do
        // nome de verdade, e "Premium Edition" nunca é.
        let needle = format!("{edition} edition");
        while let Some(at) = out.find(&needle) {
            out.replace_range(at..at + needle.len(), "");
        }
    }
    // "1998 Edition", "2016 Edition" — ano seguido de edição.
    /* POR CARACTERE, NÃO POR BYTE: um nome com acento antes de " edition"
     * ("Pokémon … Edition", "Über … Edition") cortava um `ü` ao meio e o
     * programa caía — com `panic = "abort"`, o app inteiro. Os quatro últimos
     * caracteres só podem ser um ano se forem dígitos ASCII, que têm um byte. */
    while let Some(at) = out.find(" edition") {
        let before = out[..at].trim_end();
        let is_year = before.chars().rev().take(4).filter(|c| c.is_ascii_digit()).count() == 4;
        if !is_year {
            break;
        }
        out.replace_range(before.len() - 4..at + " edition".len(), "");
    }

    out = out.replace("director's cut", "");
    out = out.replace("friend's pass", "");

    // Sublinhado, ponto e espaço rígido viram espaço; o resto que não é letra,
    // dígito ou espaço some.
    let mut cleaned = String::with_capacity(out.len());
    for ch in out.chars() {
        if ch == '_' || ch == '.' || ch == '\u{a0}' {
            cleaned.push(' ');
        } else if ch.is_ascii_alphanumeric() || ch == ' ' {
            cleaned.push(ch);
        } else if !ch.is_ascii() {
            // Acentuado vira a letra sem acento quando é fácil, e some quando
            // não é. Nome de jogo com acento é raro e a Steam costuma publicar
            // sem.
            cleaned.push(fold(ch));
        }
    }

    // Espaços duplicados.
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Letra acentuada para a letra base. Cobre latim, que é o que aparece.
fn fold(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => ' ',
    }
}

/// Tira do título de repack o que vem depois do nome do jogo.
///
/// Um título de fonte carrega versão, contagem de conteúdo adicional, idioma e
/// nome de quem empacotou. Nada disso existe no nome da Steam, e tudo isso
/// impede o casamento. O corte é no primeiro marcador reconhecido.
pub fn strip_repack_noise(title: &str) -> String {
    /* MINÚSCULAS ASCII, NÃO UNICODE: o corte é feito no texto original pelo
     * índice achado na cópia, e só a versão ASCII garante que os dois têm os
     * mesmos bytes nas mesmas posições. Com `to_lowercase`, uma letra que muda
     * de tamanho ao virar minúscula deslocava o corte para o meio de um
     * caractere — e o programa caía. */
    let lower = title.to_ascii_lowercase();

    /* O que as fontes penduram depois do nome: versão, build, etiqueta de
     * repack, DLCs, e o "Free Download" das fontes de sites de download. */
    const MARKERS: [&str; 18] = [
        " build ", " build-", " repack", " multi", " + ", " incl ", " [", " (",
        " update ", " dlc", " free download", " – ", " — ", " - ", " early access",
        " portable", " pre-installed", " preinstalled",
    ];

    let mut cut = title.len();
    for marker in MARKERS {
        if let Some(at) = lower.find(marker) {
            cut = cut.min(at);
        }
    }
    // " v" seguido de dígito: "v1.5.78", "v612342", "v2.0.1".
    let bytes = lower.as_bytes();
    for at in 0..bytes.len().saturating_sub(2) {
        if bytes[at] == b' ' && bytes[at + 1] == b'v' && bytes[at + 2].is_ascii_digit() {
            cut = cut.min(at);
            break;
        }
    }

    let mut name = title[..cut]
        .trim()
        .trim_end_matches(['-', '–', '—', ':', ',', '.'])
        .trim();
    /* O grupo grudado no fim com hífen, sem espaço: "1000xRESIST-GOG",
     * "Hades-TiNYiSO". Só grupos conhecidos: "Spider-Man" fica inteiro. */
    const GROUPS: [&str; 20] = [
        "gog", "tinyiso", "tenoke", "rune", "flt", "codex", "skidrow", "plaza", "doge",
        "empress", "razor1911", "darksiders", "elamigos", "p2p", "reloaded", "cpy",
        "hoodlum", "goldberg", "fitgirl", "dodi",
    ];
    if let Some((head, tail)) = name.rsplit_once('-') {
        if GROUPS.iter().any(|g| tail.trim().eq_ignore_ascii_case(g)) && !head.trim().is_empty() {
            name = head.trim();
        }
    }
    name.to_string()
}

/// O índice de nome normalizado para identificador da Steam.
pub struct Index {
    by_name: HashMap<String, u32>,
    /// O nome oficial de cada identificador escolhido, para o cartão do
    /// catálogo dizer "Hollow Knight" e não o nome cru do repack.
    names: HashMap<u32, String>,
}

impl Index {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let list: AppList =
            serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        let apps = match list {
            AppList::Wrapped { applist } => applist.apps,
            AppList::Plain(apps) => apps,
        };

        let mut by_name = HashMap::with_capacity(apps.len());
        let mut names = HashMap::new();
        for app in apps {
            let key = normalize(&app.name);
            if key.is_empty() {
                continue;
            }
            /* O MENOR identificador vence em caso de empate. A Steam publica o
             * jogo principal antes das demos, dos pacotes de trilha sonora e
             * das ferramentas, que compartilham o nome e recebem números
             * maiores. Sem esta regra, "Half-Life" poderia casar com o editor
             * de mapas dele. */
            by_name
                .entry(key)
                .and_modify(|existing: &mut u32| *existing = (*existing).min(app.appid))
                .or_insert(app.appid);
            names.entry(app.appid).or_insert(app.name);
        }
        // Só os nomes dos identificadores que venceram ficam: o resto é memória à toa.
        let winners: std::collections::HashSet<u32> = by_name.values().copied().collect();
        names.retain(|id, _| winners.contains(id));

        Ok(Self { by_name, names })
    }

    /// O nome oficial na Steam de um identificador casado.
    pub fn name(&self, appid: u32) -> Option<&str> {
        self.names.get(&appid).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    /// O identificador de um título de fonte, se houver um que case.
    pub fn find(&self, title: &str) -> Option<u32> {
        let cleaned = strip_repack_noise(title);
        let key = normalize(&cleaned);
        if key.is_empty() {
            return None;
        }
        self.by_name.get(&key).copied()
    }

    /// Onde a cópia local da lista fica.
    pub fn cache_path(root: &std::path::Path) -> PathBuf {
        root.join("steam-applist.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_como_o_hydra() {
        assert_eq!(normalize("ELDEN RING"), "elden ring");
        assert_eq!(normalize("Hi-Fi RUSH"), "hifi rush");
        assert_eq!(normalize("DOOM (2016)"), "doom");
        assert_eq!(normalize("Cyberpunk 2077"), "cyberpunk 2077");
        assert_eq!(
            normalize("Resident Evil 4 Deluxe Edition"),
            "resident evil 4"
        );
        assert_eq!(normalize("Sam_and_Max.Save.The.World"), "sam and max save the world");
    }

    #[test]
    fn tira_o_barulho_do_repack() {
        assert_eq!(
            strip_repack_noise("Elden Ring v1.12 + 6 DLCs"),
            "Elden Ring"
        );
        assert_eq!(
            strip_repack_noise("Cyberpunk 2077 [FitGirl Repack]"),
            "Cyberpunk 2077"
        );
        assert_eq!(
            strip_repack_noise("DOOM Eternal MULTi13"),
            "DOOM Eternal"
        );
        assert_eq!(
            strip_repack_noise("Hades II Build 12345"),
            "Hades II"
        );
        // Titulo limpo passa inteiro.
        assert_eq!(strip_repack_noise("Hollow Knight"), "Hollow Knight");
        // O que as fontes reais penduram (SteamRIP, SteamGG, Shisuy, FitGirl).
        assert_eq!(strip_repack_noise("$1 Ride Free Download (Build 1248738)"), "$1 Ride");
        assert_eq!(strip_repack_noise("#BLUD   Build 16031108 + Claws for Alarm DLC"), "#BLUD");
        assert_eq!(strip_repack_noise("1000 Deaths (Thousand Deaths) – v1.0.5.20250809"), "1000 Deaths");
        assert_eq!(strip_repack_noise("Aarklash Legacy v612342"), "Aarklash Legacy");
        assert_eq!(strip_repack_noise("100 Wars- Free Download (TENOKE)"), "100 Wars");
        assert_eq!(strip_repack_noise("1000xRESIST-TiNYiSO Free Download"), "1000xRESIST");
        assert_eq!(strip_repack_noise("Marvel's Spider-Man Remastered"), "Marvel's Spider-Man Remastered");
        assert_eq!(strip_repack_noise("Çağrı – v1.0"), "Çağrı", "acento não desloca o corte");
    }

    #[test]
    fn casa_titulo_de_repack_com_a_lista_da_steam() {
        let json = br#"{"applist":{"apps":[
            {"appid":1245620,"name":"ELDEN RING"},
            {"appid":1091500,"name":"Cyberpunk 2077"},
            {"appid":1817070,"name":"Marvel's Spider-Man Remastered"}
        ]}}"#;

        let index = Index::parse(json).unwrap();
        assert_eq!(index.find("Elden Ring v1.12 + 6 DLCs"), Some(1245620));
        assert_eq!(
            index.find("Cyberpunk 2077 Ultimate Edition [FitGirl Repack]"),
            Some(1091500)
        );
        assert_eq!(index.find("Um Jogo Que Nao Existe"), None);
    }

    /// Nome com acento antes de " edition" derrubava o programa (corte de
    /// texto no meio de um caractere). A lista real da Steam tem vários.
    #[test]
    fn acento_antes_de_edition_nao_derruba() {
        assert_eq!(normalize("Mädchen Für Alles Edition"), normalize("Mädchen Für Alles Edition"));
        assert_eq!(normalize("Pokémon Über 2016 Edition"), normalize("Pokémon Über"));
        let _ = Index::parse(r#"[{"appid":1,"name":"Brütal Legend Ünique Edition"}]"#.as_bytes()).unwrap();
    }

    /// O formato do espelho comunitário (lista simples, com campos a mais),
    /// que substitui o endpoint que a Valve removeu.
    #[test]
    fn le_a_lista_simples_do_espelho() {
        let json = br#"[{"appid":367520,"name":"Hollow Knight","last_modified":1,"price_change_number":2},
            {"appid":1245620,"name":"ELDEN RING","last_modified":3,"price_change_number":4}]"#;
        let index = Index::parse(json).unwrap();
        assert_eq!(index.len(), 2);
        assert_eq!(index.find("Hollow Knight v1.5.78 [DODI Repack]"), Some(367520));
    }

    #[test]
    fn o_menor_identificador_vence_no_empate() {
        // A Steam publica o jogo antes da demo e da trilha sonora, que
        // compartilham o nome e recebem numeros maiores.
        let json = br#"{"applist":{"apps":[
            {"appid":999999,"name":"Half-Life"},
            {"appid":70,"name":"Half-Life"}
        ]}}"#;
        let index = Index::parse(json).unwrap();
        assert_eq!(index.find("Half-Life"), Some(70));
    }

    #[test]
    fn endereco_da_capa_e_o_retrato() {
        assert!(cover_url(1245620).ends_with("/1245620/library_600x900.jpg"));
    }
}
