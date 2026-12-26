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
//!
//! MAS SÓ ELAS NÃO BASTAM, E ISSO FOI MEDIDO: o Hydra casa do lado do servidor
//! dele, e aqui, com as regras sozinhas, 2.450 de 6.954 jogos de três fontes
//! reais (35%) ficavam sem capa. Por isso `find` tenta várias formas do nome
//! (`candidatos`), da mais fiel para a mais curta, e a chave de comparação
//! (`chave`) ignora espaço e trata "II" como "2".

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
        } else if matches!(ch, '\u{2019}' | '\u{2018}' | '\u{b4}' | '\u{2bc}') {
            // Apóstrofo curvo some como o reto. Virar espaço fazia "Widower's Sky"
            // da fonte, com o curvo, não casar com o da Steam.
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
    cortar(title, true)
}

/// `corta_traco` falso mantém o que vem depois de um travessão: em "Monster Energy
/// Supercross - The Official Videogame 4" ele é o nome, não o barulho.
fn cortar(title: &str, corta_traco: bool) -> String {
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
        if !corta_traco && matches!(marker, " \u{2013} " | " \u{2014} " | " - ") {
            continue;
        }
        if let Some(at) = lower.find(marker) {
            cut = cut.min(at);
        }
    }
    // " v" seguido de dígito: "v1.5.78", "v612342", "v2.0.1". Com dois-pontos
    // colado é nome: "Danganronpa V3: Killing Harmony".
    let bytes = lower.as_bytes();
    for at in 0..bytes.len().saturating_sub(2) {
        // "Royal Edition -v1.13.0.1": o hífen grudado no "v" também é versão.
        if bytes[at] == b' ' && bytes[at + 1] == b'-' && at + 3 < bytes.len() && bytes[at + 2] == b'v' && bytes[at + 3].is_ascii_digit() {
            cut = cut.min(at);
            break;
        }
        if bytes[at] == b' ' && bytes[at + 1] == b'v' && bytes[at + 2].is_ascii_digit() {
            let token = lower[at + 1..].split(' ').next().unwrap_or("");
            if token.contains(':') {
                continue;
            }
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

/// A chave de comparação: o nome normalizado, sem espaços e com o romano virando
/// número. "Pillars of Eternity II" = "Pillars of Eternity 2", "Worms W.M.D" =
/// "Worms WMD", "Warhammer 40,000" = "Warhammer 40 000".
///
/// O X FICA DE FORA: "Mega Man X" e "Mega Man 10" são jogos diferentes.
pub fn chave(nome: &str) -> String {
    let mut saida = String::new();
    for palavra in normalize(nome).split(' ') {
        saida.push_str(match palavra {
            "ii" => "2",
            "iii" => "3",
            "iv" => "4",
            "v" => "5",
            "vi" => "6",
            "vii" => "7",
            "viii" => "8",
            "ix" => "9",
            outra => outra,
        });
    }
    saida
}

/// Versão pendurada no fim sem o "v": "Valheim 0.218.21", "Hacktag 1.1.9f9",
/// "Serious Sam Fusion 2017 440323". Número curto sem ponto é nome ("Portal 2").
fn sem_versao(nome: &str) -> Option<&str> {
    let (cabeca, ultima) = nome.trim_end().rsplit_once(' ')?;
    let u = ultima.as_bytes();
    let versao = u[0].is_ascii_digit()
        && u.iter().all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'.' | b'_'))
        // "Lost Castle 2 0.4.2.1_8"; "Battle Cry of Freedom 222004B": cinco
        // dígitos seguidos já são build, com ou sem letra no fim.
        && (u.contains(&b'.') || u.iter().take_while(|b| b.is_ascii_digit()).count() >= 5);
    versao.then(|| cabeca.trim_end())
}

/// "Cooking Simulator Beta" depois de tirar o "1.0": a fase não é nome.
fn sem_fase(nome: &str) -> Option<&str> {
    let (cabeca, ultima) = nome.trim_end().rsplit_once(' ')?;
    (["beta", "alpha", "demo"].iter().any(|f| ultima.eq_ignore_ascii_case(f)) && !cabeca.trim().is_empty()).then(|| cabeca.trim_end())
}

/// Trecho repetido no fim: "Borderlands GOTY Enhanced GOTY Enhanced".
fn sem_repeticao(nome: &str) -> Option<String> {
    let p: Vec<&str> = nome.split_whitespace().collect();
    (1..=3).find(|&k| p.len() > 2 * k && p[p.len() - 2 * k..p.len() - k].iter().zip(&p[p.len() - k..]).all(|(a, b)| a.eq_ignore_ascii_case(b)))
        .map(|k| p[..p.len() - k].join(" "))
}

/// A Steam escreve por extenso: "Borderlands Game of the Year Enhanced".
fn goty_por_extenso(nome: &str) -> Option<String> {
    let p: Vec<&str> = nome.split_whitespace().collect();
    p.iter().any(|w| w.eq_ignore_ascii_case("goty"))
        .then(|| p.iter().map(|w| if w.eq_ignore_ascii_case("goty") { "Game of the Year" } else { w }).collect::<Vec<_>>().join(" "))
}

/// Adjetivo de edição: "Digital Deluxe Edition" e "Ultimate Digital Edition" saem
/// inteiros, mesmo sem dois-pontos antes.
fn e_adjetivo(palavra: &str) -> bool {
    const ADJETIVOS: [&str; 20] = [
        "digital", "deluxe", "super", "ultimate", "gold", "premium", "day", "one", "royal",
        "complete", "anniversary", "special", "legendary", "definitive", "enhanced", "standard",
        "extended", "goty", "limited", "platinum",
    ];
    ADJETIVOS.iter().any(|a| palavra.eq_ignore_ascii_case(a))
}

/// O nome sem o pacote: ": Digital Deluxe Edition", "Complete Edition", " Bundle".
/// Da forma mais longa para a mais curta.
fn sem_pacote(nome: &str) -> Vec<String> {
    const FINAIS: [&str; 7] = ["edition", "collection", "bundle", "pack", "cut", "version", "remastered"];
    let palavras: Vec<&str> = nome.split_whitespace().collect();
    let Some(ultima) = palavras.last() else { return Vec::new() };
    if !FINAIS.iter().any(|f| ultima.eq_ignore_ascii_case(f)) {
        return Vec::new();
    }
    // "Remastered" sai sozinho: com ele a regra dos dois-pontos comia o
    // subtítulo, e "Need for Speed: Undercover Remastered" virava "Need for Speed".
    if ultima.eq_ignore_ascii_case("remastered") {
        let limpo = palavras[..palavras.len() - 1].join(" ");
        return if limpo.is_empty() { Vec::new() } else { vec![limpo] };
    }
    let mut saida = Vec::new();
    // Até seis palavras, mas da quinta em diante só até um separador:
    // "Cult of the Lamb: The One Who Waits Bundle".
    for tira in 1..=6.min(palavras.len().saturating_sub(1)) {
        let antes = &palavras[..palavras.len() - tira];
        // O que vem depois de dois-pontos ou travessão é o pacote inteiro: nada
        // além dele sai do nome.
        let fim = antes.last().copied().unwrap_or("");
        let separa = fim.ends_with(':') || fim.ends_with(',') || matches!(fim, "-" | "\u{2013}" | "\u{2014}");
        let limpo = antes.join(" ");
        let limpo = limpo.trim_end_matches([':', ',', '-', '\u{2013}', '\u{2014}', ' ']);
        // Sem separador, no máximo duas palavras além do "Edition" ("Digital Deluxe
        // Edition"): mais que isso come o nome, e "Anno 1701 History Edition" virava
        // "Anno". Com separador, "Northgard: The Viking Age Edition" sai inteiro.
        let tirou = &palavras[palavras.len() - tira..palavras.len() - 1];
        let so_adjetivos = tirou.iter().all(|p| e_adjetivo(p));
        if !limpo.is_empty() && (separa || ((tira <= 2 || so_adjetivos) && tira <= 4)) {
            saida.push(limpo.to_string());
        }
        if separa {
            break;
        }
    }
    saida
}

/// As formas de um título de fonte para procurar na Steam, da mais fiel para a mais
/// curta. A primeira que casar vence, então "Danganronpa V3: Killing Harmony" é
/// tentado inteiro antes de qualquer corte.
pub fn candidatos(titulo: &str) -> Vec<String> {
    candidatos_com(titulo, true)
}

/// As formas de um título de console. O QUE VEM DEPOIS DO TRAÇO É O JOGO: nas listas de ROM
/// (No-Intro, Redump) a série vem antes dele, "Legend of Zelda, The - Majora's Mask (USA)".
/// Sem o traço, sobrava a série, e a capa e a ficha eram as do primeiro jogo dela.
pub fn candidatos_de_console(titulo: &str) -> Vec<String> {
    candidatos_com(&nome_de_console(titulo), false)
}

/// O nome do cartão de um título de console: sem as etiquetas da frente e do fim, com o
/// subtítulo, e com o artigo no lugar.
pub fn nome_de_console(titulo: &str) -> String {
    let sem_frente = sem_prefixo(titulo);
    let nome = cortar(sem_frente.as_deref().unwrap_or(titulo), false);
    artigo_na_frente(&nome).unwrap_or(nome)
}

/// "Legend of Zelda, The - Majora's Mask" -> "The Legend of Zelda - Majora's Mask". O artigo
/// só volta para a frente quando fecha o nome ou a série: em "Fashion Show, The Snap" ele é
/// o começo de outra coisa.
pub fn artigo_na_frente(nome: &str) -> Option<String> {
    const ARTIGOS: [&str; 14] = ["The", "A", "An", "Le", "La", "Les", "El", "Los", "Las", "Der", "Die", "Das", "Il", "O"];
    let mut de = 0;
    while let Some(at) = nome.get(de..)?.find(", ").map(|i| i + de) {
        let resto = &nome[at + 2..];
        for artigo in ARTIGOS {
            let Some(depois) = resto.get(..artigo.len()).filter(|a| a.eq_ignore_ascii_case(artigo)).map(|_| &resto[artigo.len()..]) else { continue };
            if at > 0 && (depois.is_empty() || depois.starts_with(" - ") || depois.starts_with(": ")) {
                return Some(format!("{artigo} {}{depois}", &nome[..at]));
            }
        }
        de = at + 2;
    }
    None
}

fn candidatos_com(titulo: &str, corta_traco: bool) -> Vec<String> {
    let mut saida: Vec<String> = Vec::new();
    // Colchete colado ("Deluxe Edition[All DLCs") e nome duplo ("RESIDENT EVIL 2 /
    // BIOHAZARD RE: 2") também acabam o nome, mas só depois de tentar sem cortar:
    // "ExeLate[st]" é nome de jogo.
    let cortado = |base: String| -> String {
        let fim = [base.find('['), base.find(" / ")].into_iter().flatten().min().unwrap_or(base.len());
        base[..fim].trim().to_string()
    };
    let mut bases = vec![cortar(titulo, false), cortar(titulo, true), cortado(cortar(titulo, false)), cortado(cortar(titulo, true))];
    if !corta_traco { bases.truncate(3); bases.remove(1); }
    for base in bases {
        let curto = sem_versao(&base).map(str::to_string);
        let fase = curto.as_deref().and_then(sem_fase).map(str::to_string);
        let mut nomes = vec![base];
        nomes.extend(curto);
        nomes.extend(fase);
        for extra in nomes.iter().filter_map(|n| sem_repeticao(n)).collect::<Vec<_>>() { nomes.push(extra); }
        for extra in nomes.iter().filter_map(|n| goty_por_extenso(n)).collect::<Vec<_>>() { nomes.push(extra); }
        for nome in nomes {
            let pacotes = sem_pacote(&nome);
            for forma in std::iter::once(nome).chain(pacotes) {
                if !saida.contains(&forma) {
                    saida.push(forma);
                }
            }
        }
    }
    /* AS FORMAS DE RESERVA, DEPOIS DE TODAS AS FIÉIS: só valem quando nada acima casou,
     * então um nome que já achava a capa certa continua achando a mesma. Vêm das fontes
     * de console, que escrevem o nome do seu jeito ("[PS VR] Arca's Path VR", "5749 -
     * Solatorobo", "Raiden Project, The", "Mafia III 3 Definitive Edition"). */
    if titulo.chars().count() <= 400 {
        let mut reserva: Vec<String> = Vec::new();
        if let Some(sem) = sem_prefixo(titulo) {
            for forma in candidatos_com(&sem, corta_traco) {
                reserva.push(forma);
            }
        }
        for nome in saida.clone() {
            reserva.extend(formas_de_reserva(&nome));
        }
        for forma in reserva {
            let forma = forma.trim().to_string();
            if forma.chars().filter(|c| c.is_alphanumeric()).count() >= 2 && !saida.contains(&forma) {
                saida.push(forma);
            }
        }
    }
    saida
}

/// O título sem o que as fontes põem na frente do nome: etiquetas entre colchetes
/// ("[PS VR]", "[Kinect]", "[XBOX360E]", "[3 in 1]"), "Download ", e o número de
/// catálogo das listas de DS ("5749 - Solatorobo", "4738 Super Robot Wars").
pub fn sem_prefixo(titulo: &str) -> Option<String> {
    let mut resto = titulo.trim();
    let mut mudou = false;
    loop {
        if let Some(depois) = resto.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(_, d)| d.trim_start()) {
            if depois.is_empty() { break; }
            resto = depois;
            mudou = true;
            continue;
        }
        if resto.len() > 9 && resto.get(..9).is_some_and(|p| p.eq_ignore_ascii_case("download ")) {
            resto = resto[9..].trim_start();
            mudou = true;
            continue;
        }
        // Quatro dígitos e depois o nome (com ou sem o traço): o número da lista, não um ano
        // seguido de subtítulo, porque o nome que sobra começa com letra.
        let b = resto.as_bytes();
        if b.len() > 6 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b' ' {
            let depois = resto[5..].trim_start().trim_start_matches(['-', '\u{2013}']).trim_start();
            if depois.chars().next().is_some_and(char::is_alphabetic) {
                resto = depois;
                mudou = true;
                continue;
            }
        }
        break;
    }
    (mudou && !resto.is_empty()).then(|| resto.to_string())
}

/// Romano e arábico do mesmo número.
fn mesmo_numero(a: &str, b: &str) -> bool {
    const PARES: [(&str, &str); 9] = [("ii", "2"), ("iii", "3"), ("iv", "4"), ("v", "5"), ("vi", "6"), ("vii", "7"), ("viii", "8"), ("ix", "9"), ("x", "10")];
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    PARES.iter().any(|(r, n)| (a == *r && b == *n) || (a == *n && b == *r))
}

/// Formas de reserva de um nome já limpo.
fn formas_de_reserva(nome: &str) -> Vec<String> {
    let mut v = Vec::new();
    let nome = nome.trim();
    // "Raiden Project, The" -> "The Raiden Project".
    for artigo in ["The", "A", "An"] {
        let sufixo = format!(", {artigo}");
        let corte = nome.len().saturating_sub(sufixo.len());
        if corte > 0 && nome.get(corte..).is_some_and(|f| f.eq_ignore_ascii_case(&sufixo)) {
            v.push(format!("{artigo} {}", &nome[..corte]));
        }
    }
    // "Vallery Irons Protection aka V.I.P" -> o primeiro nome.
    let minusculo = nome.to_ascii_lowercase();
    if let Some(at) = minusculo.find(" aka ").or_else(|| minusculo.find(" a.k.a. ")) {
        v.push(nome[..at].to_string());
    }
    /* "Spy Hunter/SpyHunter: Nowhere to Run" -> o nome antes da barra, SÓ QUANDO O DEPOIS
     * É O MESMO NOME escrito de outro jeito: em "Rugby League/Union Team Manager 3" a
     * barra está no meio do nome, e "Rugby League" é outro jogo. */
    if let Some((antes, depois)) = nome.split_once('/') {
        let (a, d) = (chave(antes), chave(depois));
        if a.chars().count() >= 3 && d.starts_with(&a) {
            v.push(antes.trim().to_string());
        }
    }
    // Numeral repetido: "Mafia III 3 Definitive Edition", "Industry Giant 2 II".
    let palavras: Vec<&str> = nome.split_whitespace().collect();
    if let Some(i) = (1..palavras.len()).find(|&i| mesmo_numero(palavras[i - 1], palavras[i])) {
        let mut sem: Vec<&str> = palavras.clone();
        sem.remove(i);
        let sem = sem.join(" ");
        v.extend(sem_pacote(&sem));
        v.push(sem);
    }
    // Versão grudada com ponto: "Civilization V.v1.0.3.144", "MetaPhysical B.10.2.4".
    let b = nome.as_bytes();
    if let Some(at) = (1..b.len().saturating_sub(2)).find(|&i| b[i] == b'.' && matches!(b[i + 1], b'v' | b'V' | b'b' | b'B') && b[i + 2].is_ascii_digit()) {
        v.push(nome[..at].to_string());
    }
    // O que as fontes de console penduram no fim e o nome da loja não tem.
    // Sem "Trilogy", "Series" ou "Collection": "Alien Trilogy" sem a palavra é o "Alien",
    // que é outro jogo. Pacote é pacote; capa de um jogo só não serve.
    const CAUDA: [&str; 9] = ["complete", "season", "greatest", "hits", "remaster", "undub", "hd", "essentials", "1"];
    let mut fim = palavras.len();
    while fim > 1 && CAUDA.iter().any(|c| palavras[fim - 1].trim_end_matches([':', ',']).eq_ignore_ascii_case(c)) {
        fim -= 1;
    }
    if fim < palavras.len() {
        v.push(palavras[..fim].join(" ").trim_end_matches([':', ',', '-']).trim().to_string());
    }
    v
}

/// O nome da loja é este título? Exige nome igual, em alguma das formas dos dois
/// lados. "DiRT Rally" não casa com "DiRT Rally 2.0": capa nenhuma é melhor que a
/// de outro jogo.
pub fn mesmo_jogo(titulo: &str, nome_na_loja: &str) -> bool {
    let chaves: Vec<String> = candidatos(titulo).iter().map(|c| chave(c)).filter(|c| !c.is_empty()).collect();
    formas_na_loja(nome_na_loja).iter().any(|c| chaves.contains(&chave(c)))
}

/// As formas do nome oficial. SEM TIRAR VERSÃO: na loja, o "2.0" de "DiRT Rally 2.0"
/// é parte do nome.
fn formas_na_loja(nome: &str) -> Vec<String> {
    let mut formas = vec![nome.to_string()];
    formas.extend(sem_pacote(nome));
    formas
}

/// O identificador de um endereço de `cover_url`.
pub fn appid_da_capa(url: &str) -> Option<u32> {
    let resto = url.strip_prefix("https://cdn.cloudflare.steamstatic.com/steam/apps/")?;
    let (id, arquivo) = resto.split_once('/')?;
    (arquivo == "library_600x900.jpg").then(|| id.parse().ok()).flatten()
}

/// Onde está a arte de cada jogo, segundo a própria loja. API pública, sem chave.
///
/// `library_600x900.jpg` no endereço fixo responde 404 em jogo antigo (a arte chama
/// `portrait.png`) e em jogo novo (o caminho leva um hash). Sem arte em retrato,
/// vale o cabeçalho.
pub fn enderecos_de_capa(resposta: &[u8]) -> HashMap<u32, String> {
    artes_da_loja(resposta, &CHAVES_DA_CAPA)
        .into_iter()
        .filter_map(|(id, achadas)| achadas.into_iter().flatten().next().map(|url| (id, url)))
        .collect()
}

/// A arte em pé, na ordem em que vale: a de biblioteca em dobro, a simples, o cabeçalho.
pub const CHAVES_DA_CAPA: [&str; 3] = ["library_capsule_2x", "library_capsule", "header"];

/// Onde está cada arte pedida de cada jogo, segundo a própria loja: `chaves` são os campos de
/// `assets` (`library_hero_2x`, `page_background`...), e a lista sai alinhada com elas
/// (`None` para a que o jogo não tem).
///
/// JOGO NOVO SÓ TEM ARTE NO CAMINHO COM HASH (`steam/apps/4115450/1cd52ca8…/library_hero.jpg`):
/// os endereços fixos de sempre (`steam/apps/4115450/library_hero.jpg`) respondem 404, e o
/// Phantom Blade Zero ficava sem a arte larga, sem o fundo do PS5ish e sem a arte da ficha.
pub fn artes_da_loja(resposta: &[u8], chaves: &[&str]) -> HashMap<u32, Vec<Option<String>>> {
    const BASE: &str = "https://shared.cloudflare.steamstatic.com/store_item_assets/";
    let mut saida = HashMap::new();
    let Ok(raiz) = serde_json::from_slice::<serde_json::Value>(resposta) else { return saida };
    for item in raiz["response"]["store_items"].as_array().into_iter().flatten() {
        let (Some(id), assets) = (item["appid"].as_u64(), &item["assets"]) else { continue };
        let Some(formato) = assets["asset_url_format"].as_str() else { continue };
        let formato = formato.split('?').next().unwrap_or(formato);
        let achadas: Vec<Option<String>> = chaves
            .iter()
            .map(|k| assets[*k].as_str().filter(|a| !a.is_empty()).map(|arquivo| format!("{BASE}{}", formato.replace("${FILENAME}", arquivo))))
            .collect();
        if achadas.iter().any(Option::is_some) {
            saida.insert(id as u32, achadas);
        }
    }
    saida
}

/// A arte deste jogo nos endereços que a loja dá (ver `artes_da_loja`), alinhada com
/// `chaves`. `Err`: a loja não respondeu, e aí não se sabe se a arte existe.
pub async fn arte_na_loja(cliente: &reqwest::Client, appid: u32, chaves: &[&str]) -> Result<Vec<Option<String>>, ()> {
    let resposta = cliente
        .get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
        .query(&[("input_json", pedido_de_capas(&[appid]))])
        .send()
        .await
        .map_err(|_| ())?;
    if !resposta.status().is_success() {
        return Err(());
    }
    let corpo = resposta.bytes().await.map_err(|_| ())?;
    Ok(artes_da_loja(&corpo, chaves).remove(&appid).unwrap_or_else(|| vec![None; chaves.len()]))
}

pub fn pedido_de_capas(ids: &[u32]) -> String {
    let lista: Vec<_> = ids.iter().map(|id| serde_json::json!({ "appid": id })).collect();
    serde_json::json!({
        "ids": lista,
        "context": { "language": "english", "country_code": "US" },
        "data_request": { "include_assets": true }
    })
    .to_string()
}

/// O que a busca da loja achou para este título, só se for o mesmo jogo.
pub fn achado_na_busca(resposta: &[u8], titulo: &str) -> Option<(u32, String)> {
    let raiz: serde_json::Value = serde_json::from_slice(resposta).ok()?;
    raiz["items"].as_array()?.iter().find_map(|item| {
        let nome = item["name"].as_str()?;
        mesmo_jogo(titulo, nome).then(|| (item["id"].as_u64().unwrap_or(0) as u32, nome.to_string()))
    }).filter(|(id, _)| *id != 0)
}

/// TODOS os resultados da busca que são este jogo pelo nome (ver `cartuchos_ficha::casar`,
/// que não escolhe quando há mais de um).
pub fn todos_na_busca(resposta: &[u8], titulo: &str) -> Vec<(u32, String)> {
    let raiz: serde_json::Value = serde_json::from_slice(resposta).unwrap_or_default();
    raiz["items"].as_array().into_iter().flatten()
        .filter_map(|i| Some((i["id"].as_u64().filter(|&n| n != 0)? as u32, i["name"].as_str()?.to_string())))
        .filter(|(_, nome)| titulo.is_empty() || mesmo_jogo(titulo, nome)).collect()
}

/// Os resultados da busca com um APELIDO no nome da loja: "Attack on Titan 2 - A.O.T.2"
/// para o título "Attack on Titan 2". Um lado do traço é este título, e o outro é o
/// apelido: (número, nome na loja, apelido).
///
/// NÃO É PROVA SOZINHO: "Attack on Titan - Episode 2" também tem um lado igual a "Attack
/// on Titan". Quem chama confirma o apelido em outra base (ver `sources::steam_pelo_apelido`).
pub fn com_apelido_na_busca(resposta: &[u8], titulo: &str) -> Vec<(u32, String, String)> {
    let Ok(raiz) = serde_json::from_slice::<serde_json::Value>(resposta) else { return Vec::new() };
    let mut saida = Vec::new();
    for item in raiz["items"].as_array().into_iter().flatten() {
        let (Some(nome), Some(id)) = (item["name"].as_str(), item["id"].as_u64().filter(|i| *i != 0)) else { continue };
        for traco in [" - ", " \u{2013} ", " \u{2014} "] {
            let Some((a, b)) = nome.split_once(traco) else { continue };
            let (a, b) = (a.trim(), b.trim());
            let apelido = if mesmo_jogo(titulo, a) { b } else if mesmo_jogo(titulo, b) { a } else { continue };
            if !chave(apelido).is_empty() {
                saida.push((id as u32, nome.to_string(), apelido.to_string()));
            }
            break;
        }
    }
    saida
}

/// O índice de nome normalizado para identificador da Steam.
pub struct Index {
    by_name: HashMap<String, u32>,
    /// Só os nomes cuja `chave` empata com a de outro jogo ("Storyteller" e "Story
    /// Teller"): quem escreve igual ganha. Poucos nomes, então pouca memória.
    exatos: HashMap<String, u32>,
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
        let mut primeiro: HashMap<String, (String, u32)> = HashMap::with_capacity(apps.len());
        let mut exatos: HashMap<String, u32> = HashMap::new();
        for app in apps {
            let key = chave(&app.name);
            if key.is_empty() {
                continue;
            }
            let escrito = normalize(&app.name);
            match primeiro.get(&key) {
                Some((outro, id)) if *outro != escrito => {
                    exatos.entry(outro.clone()).and_modify(|e| *e = (*e).min(*id)).or_insert(*id);
                    exatos.entry(escrito).and_modify(|e| *e = (*e).min(app.appid)).or_insert(app.appid);
                }
                Some(_) => {
                    if let Some(e) = exatos.get_mut(&escrito) {
                        *e = (*e).min(app.appid);
                    }
                }
                None => {
                    primeiro.insert(key.clone(), (escrito, app.appid));
                }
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
        let winners: std::collections::HashSet<u32> = by_name.values().chain(exatos.values()).copied().collect();
        names.retain(|id, _| winners.contains(id));

        Ok(Self { by_name, exatos, names })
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
        candidatos(title).iter().find_map(|nome| {
            self.exatos.get(&normalize(nome)).or_else(|| self.by_name.get(&chave(nome))).copied()
        })
    }

    /// Guarda o que a busca da loja achou: a lista espelhada não tem tudo (faltam
    /// DiRT Rally, Blood Bowl 3, Ravenlok...).
    pub fn aprender(&mut self, titulo: &str, appid: u32, nome: &str) {
        for forma in candidatos(titulo).iter().take(1).cloned().chain(formas_na_loja(nome)) {
            let key = chave(&forma);
            if !key.is_empty() {
                self.by_name.entry(key).or_insert(appid);
            }
        }
        self.names.entry(appid).or_insert_with(|| nome.to_string());
    }

    /// Onde a cópia local da lista fica.
    pub fn cache_path(root: &std::path::Path) -> PathBuf {
        root.join("steam-applist.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Títulos reais do catálogo que ficavam sem capa (auditoria de 2026-11-08).
    #[test]
    fn titulos_que_ficavam_sem_capa_casam() {
        let index = Index::parse(br#"[{"appid":1358710,"name":"Battle Cry of Freedom"},{"appid":2445690,"name":"Lost Castle 2"},
            {"appid":1158310,"name":"Crusader Kings III"},{"appid":373930,"name":"Sudden Strike 4"},{"appid":220240,"name":"Far Cry 3"},
            {"appid":729040,"name":"Borderlands Game of the Year Enhanced"},{"appid":1313140,"name":"Cult of the Lamb"},
            {"appid":641320,"name":"Cooking Simulator"},{"appid":49520,"name":"Borderlands 2"}]"#).unwrap();
        for (titulo, id) in [
            ("Battle Cry of Freedom 222004B", 1358710),
            ("Lost Castle 2 0.4.2.1_8", 2445690),
            ("Crusader Kings III: Royal Edition -v1.13.0.1 (Basileus) + 16 DLCs + Windows 7 Fix", 1158310),
            ("Sudden Strike 4 Day One Edition (v1.12.28520 + DLCs) - [DODI Repack]", 373930),
            ("Far Cry 3 Remastered (v1.05 + All DLCs + Ultra HD Textures Pack) - [DODI Repack]", 220240),
            ("Borderlands GOTY Enhanced GOTY Enhanced v1.0", 729040),
            ("Cult of the Lamb: The One Who Waits Bundle – v1.4.3.588 + 24 DLCs/Bonuses", 1313140),
            ("Cooking Simulator Beta 1.0", 641320),
        ] {
            assert_eq!(index.find(titulo), Some(id), "{titulo}");
        }
        // Continua sem comer nome: número curto é nome e "2" não vira outro jogo.
        assert_eq!(index.find("Borderlands 2 Remastered"), Some(49520));
        assert_eq!(index.find("Anno 1701 History Edition"), None);
        let nfs = Index::parse(br#"[{"appid":1262540,"name":"Need for Speed"}]"#).unwrap();
        assert_eq!(nfs.find("Need for Speed: Undercover Remastered - [DODI Repack]"), None);
    }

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

    /// Títulos reais que ficavam sem capa, com o nome que a Steam dá a eles.
    #[test]
    fn titulos_reais_que_nao_casavam() {
        let casos = [
            ("Valheim", "Valheim 0.218.21"),
            ("PAYDAY 2", "PAYDAY 2 1.143.230"),
            ("Hacktag", "Hacktag 1.1.9f9"),
            ("RWBY: Grimm Eclipse", "RWBY Grimm Eclipse 1.9.03r"),
            ("Serious Sam Fusion 2017", "Serious Sam Fusion 2017 440323"),
            ("Widower's Sky", "Widower\u{2019}s Sky"),
            ("Tom Clancy's Rainbow Six\u{ae}: Vegas", "Tom Clancy\u{2019}s Rainbow Six: Vegas (v1.06.215 / 1.03) \u{2013} [DODI Repack]"),
            ("Danganronpa V3: Killing Harmony", "Danganronpa V3: Killing Harmony"),
            ("Pillars of Eternity II: Deadfire", "Pillars of Eternity 2: Deadfire \u{2013} v4.0.0.0034 + All DLCs"),
            ("Worms W.M.D", "Worms WMD Build 23062019"),
            ("Warhammer 40,000: Rogue Trader", "Warhammer 40 000 Rogue Trader 1.1.46"),
            ("Battlefield\u{2122} 1", "Battlefield 1: Digital Deluxe Edition [Update 3 +All DLCs + MULTi12] - [DODI Repack]"),
            ("Mass Effect 3 (2012 Edition)", "Mass Effect 3: Digital Deluxe Edition \u{2013} v1.05.5427.124 + All DLCs"),
            ("Crusader Kings III", "Crusader Kings III: Royal Edition (v1.13.0.1 - Basileus Update + All DLCs + MULTi8)"),
            ("Borderlands 3", "Borderlands 3: Super Deluxe Edition (Build 5382210 + All DLCs + MULTi11) (Fast Install)"),
            ("Company of Heroes 2", "Company of Heroes 2: Master Collection \u{2013} v4.0.0.21748 + All DLCs"),
            ("This War of Mine", "This War of Mine: Final Cut (v20191213 + All DLCs + OST + MULTi12) \u{2013} [DODI Repack]"),
            ("GRID Autosport", "GRID Autosport Complete Edition"),
            ("Total War: NAPOLEON \u{2013} Definitive Edition", "Total War NAPOLEON Definitive Edition 1.3.0.1754.335753"),
            ("Monster Energy Supercross - The Official Videogame 4", "Monster Energy Supercross - The Official Videogame 4 (DLCs + MULTi7) - [DODI Repack]"),
        ];
        for (i, (na_steam, _)) in casos.iter().enumerate() {
            let json = format!(r#"[{{"appid":{},"name":{}}}]"#, i + 1, serde_json::to_string(na_steam).unwrap());
            let index = Index::parse(json.as_bytes()).unwrap();
            assert_eq!(index.find(casos[i].1), Some(i as u32 + 1), "{:?} -> {:?}", casos[i].1, na_steam);
        }
    }

    /// Os nomes das fontes de console que ficavam sem capa (catálogo real, 14/11/2026).
    #[test]
    fn nomes_de_console_que_ficavam_sem_capa() {
        let casos = [
            ("Arca's Path VR", "[PS VR] Arca's Path VR [EUR] [MULTI] [1.00]"),
            ("Rise of Nightmares", "[Kinect] Rise of Nightmares [GOD] [Region Free / ENG]"),
            ("Solatorobo: Red the Hunter", "5749 - Solatorobo: Red the Hunter [ENG]"),
            ("Super Robot Wars OG Saga: Endless Frontier Exceed", "4738 Super Robot Wars OG Saga: Endless Frontier Exceed [ENG NDS]"),
            ("The Raiden Project", "Raiden Project, The [SCUS-94402] [ENG]"),
            ("Mafia III", "Mafia III 3 Definitive Edition [EUR] [EUR/RUS] [1.12]"),
            ("Assassin's Creed IV Black Flag", "Assassin's Creed IV 4 Black Flag [EUR/RUS] (v1.04)"),
            ("Silent Hill 2", "Silent Hill 2 Greatest Hits [NTSC] [ENG/RUS] [1.0] [4:3]"),
            ("Vallery Irons Protection", "Vallery Irons Protection aka V.I.P. (VIP) [SLUS-01228]"),
            ("Spy Hunter", "Spy Hunter/SpyHunter: Nowhere to Run [RUS/ENG|PAL]"),
            ("Knight Squad", "Knight Squad 1 / 2 [NSZ][ENG,RUS]"),
            ("Sid Meier's Civilization V", "Sid Meier's Civilization V.v1.0.3.144"),
            ("Tell Me Why", "Tell Me Why: Complete Season (All Chapters 1, 2 & 3) (MULTi8) - [DODI Repack]"),
            ("The Wolf Among Us", "The Wolf Among Us Complete Season - [DODI Repack]"),
            ("Bunny The Horror Game", "Download Bunny The Horror Game"),
            ("Thousand Arms", "Thousand Arms UNDUB [SLUS-00845/00858] [ENG]"),
            ("Secret of Mana", "Secret of Mana Remaster [EUR/ENG] (v1.00)"),
        ];
        for (i, (na_loja, da_fonte)) in casos.iter().enumerate() {
            let json = format!(r#"[{{"appid":{},"name":{}}}]"#, i + 1, serde_json::to_string(na_loja).unwrap());
            let index = Index::parse(json.as_bytes()).unwrap();
            assert_eq!(index.find(da_fonte), Some(i as u32 + 1), "{da_fonte:?} -> {na_loja:?}: {:?}", candidatos(da_fonte));
        }
        // A forma fiel continua vencendo: com os dois na loja, o nome inteiro ganha.
        let index = Index::parse(br#"[{"appid":1,"name":"Silent Hill 2"},{"appid":2,"name":"Silent Hill 2 Greatest Hits"}]"#).unwrap();
        assert_eq!(index.find("Silent Hill 2 Greatest Hits [NTSC]"), Some(2));
        // A barra no meio do nome, e o pacote, não viram o primeiro jogo.
        let index = Index::parse(br#"[{"appid":1,"name":"Rugby League"},{"appid":2,"name":"Alien"},{"appid":3,"name":"Dragon's Lair"}]"#).unwrap();
        assert_eq!(index.find("Rugby League/Union Team Manager 3 + 2 DLCs"), None);
        assert_eq!(index.find("Alien Trilogy [NTSC-U] [RUS] [1.00]"), None);
        assert_eq!(index.find("Dragon's Lair Trilogy [USA] [Multi+RUS] [1.0]"), None);
        // Ano no começo com subtítulo não é número de lista.
        assert!(sem_prefixo("1942: Joint Strike").is_none());
        assert!(sem_prefixo("2064: Read Only Memories").is_none());
    }

    /// Casar mais não pode virar casar errado: capa de outro jogo é pior que nenhuma.
    #[test]
    fn nao_casa_jogo_diferente() {
        let json = br#"[{"appid":1,"name":"Mega Man 10"},{"appid":2,"name":"DiRT Rally 2.0"},{"appid":3,"name":"Portal"},{"appid":4,"name":"Doom"}]"#;
        let index = Index::parse(json).unwrap();
        assert_eq!(index.find("Mega Man X"), None);
        assert_eq!(index.find("DiRT Rally \u{2013} v1.23"), None);
        assert_eq!(index.find("Portal 2"), None);
        assert_eq!(index.find("Doom Eternal"), None);
        assert!(!mesmo_jogo("DiRT Rally \u{2013} v1.23", "DiRT Rally 2.0"));
        assert!(!mesmo_jogo("Stela (MULTi16) - [DODI Repack]", "STELA BOSS"));
        assert!(mesmo_jogo("Worms WMD Build 23062019", "Worms W.M.D"));
        assert!(mesmo_jogo("Blood Bowl 3: Brutal Edition \u{2013} Build 50513 + 6 DLCs", "Blood Bowl 3"));
        // Tirar o pacote não pode comer o nome.
        assert!(!mesmo_jogo("Anno: History Collection", "Anno 1701 History Edition"));
        assert!(mesmo_jogo("Anno 1701 History Edition 1.0", "Anno 1701 History Edition"));
        assert!(mesmo_jogo("Northgard: The Viking Age Edition (v2.7.2 + All DLCs)", "Northgard"));
        assert!(mesmo_jogo("Battlefield Bad Company 2 Ultimate Digital Edition", "Battlefield Bad Company 2"));
        // Sem espaço e com espaço podem ser dois jogos: quem escreve igual ganha.
        let json = br#"[{"appid":1,"name":"Story Teller"},{"appid":2,"name":"Storyteller"},{"appid":3,"name":"Way Down"}]"#;
        let index = Index::parse(json).unwrap();
        assert_eq!(index.find("Storyteller: Soundtrack Edition (v1.0.8 + Bonus OST, MULTi17) [FitGirl Repack]"), Some(2));
        assert_eq!(index.find("Story Teller"), Some(1));
        assert_eq!(index.find("WayDown"), Some(3), "sem empate, o espaço não importa");
        // Colchete colado e nome duplo, sem estragar o colchete que é nome.
        let json = br#"[{"appid":1,"name":"Devil May Cry 5"},{"appid":2,"name":"RESIDENT EVIL 2"},{"appid":3,"name":"UNDER NIGHT IN-BIRTH Exe:Late[st]"}]"#;
        let index = Index::parse(json).unwrap();
        assert_eq!(index.find("Devil May Cry 5: Deluxe Edition[All DLCs + Bonus + MULTi12] - [DODI Repack]"), Some(1));
        assert_eq!(index.find("RESIDENT EVIL 2 / BIOHAZARD RE: 2 \u{2013} Deluxe Edition [V1.04 / Update 5]"), Some(2));
        assert_eq!(index.find("UNDER NIGHT IN-BIRTH ExeLate[st] (+ All DLCs & OST, MULTi4) [DODI Repack]"), Some(3));
    }

    #[test]
    fn a_loja_diz_onde_esta_a_arte() {
        let r = br#"{"response":{"store_items":[
          {"appid":239250,"assets":{"asset_url_format":"steam/apps/239250/${FILENAME}?t=1","library_capsule":"portrait.png","header":"header.jpg"}},
          {"appid":3837340,"assets":{"asset_url_format":"steam/apps/3837340/${FILENAME}?t=2","library_capsule":"3b50/library_capsule.jpg"}},
          {"appid":7,"assets":{"asset_url_format":"steam/apps/7/${FILENAME}?t=3","header":"header.jpg"}},
          {"appid":8}
        ]}}"#;
        let e = enderecos_de_capa(r);
        assert_eq!(e[&239250], "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/239250/portrait.png");
        assert_eq!(e[&3837340], "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/3837340/3b50/library_capsule.jpg");
        assert_eq!(e[&7], "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/7/header.jpg");
        assert!(!e.contains_key(&8));
        assert_eq!(appid_da_capa(&cover_url(239250)), Some(239250));
        assert_eq!(appid_da_capa("https://exemplo.com/x.jpg"), None);
    }

    /// Os `assets` da resposta de verdade do Phantom Blade Zero (18/12/2026; o resto do item
    /// cortado): toda arte com hash no caminho, e nenhum logotipo.
    #[test]
    fn a_arte_grande_do_jogo_novo_vem_do_caminho_com_hash() {
        let r = br#"{"response":{"store_items":[{"item_type":0,"id":4115450,"success":1,"visible":true,"name":"Phantom Blade Zero","appid":4115450,"type":0,
          "assets":{"asset_url_format":"steam/apps/4115450/${FILENAME}?t=1793261976",
            "main_capsule":"98af27aecb2eedd674e4e18b5fb3e58754729589/capsule_616x353.jpg",
            "main_capsule_2x":"98af27aecb2eedd674e4e18b5fb3e58754729589/capsule_616x353_2x.jpg",
            "small_capsule":"aef06490c9a4ad912142fe3b766ee08a2b38ef80/capsule_231x87.jpg",
            "small_capsule_2x":"aef06490c9a4ad912142fe3b766ee08a2b38ef80/capsule_231x87_2x.jpg",
            "header":"7f882f889630270d3d3fb93825ac6f55b55e7a6c/header.jpg",
            "header_2x":"7f882f889630270d3d3fb93825ac6f55b55e7a6c/header_2x.jpg",
            "page_background":"8477e332081c0d28657885bf4b3c509823e289c9/page_bg_v6.jpg",
            "hero_capsule":"50119189210964783051d73cb8f4fd3cdd8ad546/hero_capsule.jpg",
            "hero_capsule_2x":"50119189210964783051d73cb8f4fd3cdd8ad546/hero_capsule_2x.jpg",
            "library_capsule":"471e77854910665c03eb9a53ad06f2ac12903acd/library_capsule.jpg",
            "library_capsule_2x":"471e77854910665c03eb9a53ad06f2ac12903acd/library_capsule_2x.jpg",
            "library_hero":"1cd52ca84a3d974c4206e9cb90231956324c5999/library_hero.jpg",
            "library_hero_2x":"1cd52ca84a3d974c4206e9cb90231956324c5999/library_hero_2x.jpg",
            "community_icon":"ce420dc458dd3d7af276f48fbaa44a05876760dc",
            "page_background_path":"app/4115450?t=1793261976",
            "raw_page_background":"8477e332081c0d28657885bf4b3c509823e289c9/page_bg_raw.jpg",
            "last_modified":1793261976}}]}}"#;
        let a = artes_da_loja(r, &["library_hero_2x", "logo", "raw_page_background", "page_background", "library_hero"]);
        let base = "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/4115450/";
        assert_eq!(
            a[&4115450],
            vec![
                Some(format!("{base}1cd52ca84a3d974c4206e9cb90231956324c5999/library_hero_2x.jpg")),
                // Sem logotipo na resposta: nenhum endereço inventado.
                None,
                Some(format!("{base}8477e332081c0d28657885bf4b3c509823e289c9/page_bg_raw.jpg")),
                Some(format!("{base}8477e332081c0d28657885bf4b3c509823e289c9/page_bg_v6.jpg")),
                Some(format!("{base}1cd52ca84a3d974c4206e9cb90231956324c5999/library_hero.jpg")),
            ],
            "na ordem pedida, sem o `?t=` do formato"
        );
        // O jogo sem nenhuma das pedidas fica de fora, e a capa em retrato continua a mesma.
        assert!(artes_da_loja(r, &["logo"]).is_empty());
        assert_eq!(enderecos_de_capa(r)[&4115450], format!("{base}471e77854910665c03eb9a53ad06f2ac12903acd/library_capsule_2x.jpg"));
        // Campo vazio é o mesmo que não ter; resposta quebrada não derruba nada.
        let vazio = br#"{"response":{"store_items":[{"appid":9,"assets":{"asset_url_format":"steam/apps/9/${FILENAME}","page_background":"","library_hero":"h/library_hero.jpg"}}]}}"#;
        assert_eq!(artes_da_loja(vazio, &["page_background", "library_hero"])[&9][0], None);
        assert!(artes_da_loja(b"<html>", &["library_hero"]).is_empty());
    }

    /// A pergunta de verdade à loja, para o Phantom Blade Zero: `cargo test arte_na_loja_de_verdade -- --ignored`.
    #[test]
    #[ignore = "usa a rede"]
    fn arte_na_loja_de_verdade() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let cliente = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().unwrap();
        let achadas = rt.block_on(arte_na_loja(&cliente, 4115450, &["library_hero", "raw_page_background", "logo"])).expect("a loja respondeu");
        println!("{achadas:#?}");
        assert!(achadas[0].as_deref().is_some_and(|u| u.ends_with("/library_hero.jpg") && u.contains("/4115450/")));
        for url in achadas.iter().flatten() {
            let r = rt.block_on(async { cliente.get(url).send().await }).unwrap();
            assert!(r.status().is_success(), "{url}: {}", r.status());
        }
    }

    #[test]
    fn apelido_no_nome_da_loja() {
        let r = br#"{"items":[{"id":486005,"name":"Attack on Titan - Episode 2"},{"id":601050,"name":"Attack on Titan 2 - A.O.T.2"},{"id":1001060,"name":"Attack on Titan 2: Final Battle Upgrade Pack"}]}"#;
        assert_eq!(com_apelido_na_busca(r, "Attack on Titan 2 (DODI Repack)"), vec![(601050, "Attack on Titan 2 - A.O.T.2".to_string(), "A.O.T.2".to_string())]);
        // O outro jogo também aparece aqui; quem descarta é a confirmação.
        assert_eq!(com_apelido_na_busca(r, "Attack on Titan").len(), 1);
        assert_eq!(com_apelido_na_busca(r, "Hollow Knight"), vec![]);
    }

    #[test]
    fn busca_da_loja_so_aceita_o_mesmo_jogo() {
        let r = br#"{"items":[{"id":690790,"name":"DiRT Rally 2.0"},{"id":310560,"name":"DiRT Rally"}]}"#;
        assert_eq!(achado_na_busca(r, "DiRT Rally \u{2013} v1.23"), Some((310560, "DiRT Rally".to_string())));
        let r = br#"{"items":[{"id":690790,"name":"DiRT Rally 2.0"}]}"#;
        assert_eq!(achado_na_busca(r, "DiRT Rally \u{2013} v1.23"), None);
        let mut index = Index::parse(b"[]").unwrap();
        index.aprender("DiRT Rally \u{2013} v1.23", 310560, "DiRT Rally");
        assert_eq!(index.find("DiRT Rally \u{2013} v1.23"), Some(310560));
        assert_eq!(index.name(310560), Some("DiRT Rally"));
    }

    #[test]
    fn endereco_da_capa_e_o_retrato() {
        assert!(cover_url(1245620).ends_with("/1245620/library_600x900.jpg"));
    }
}
