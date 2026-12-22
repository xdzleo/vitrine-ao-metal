//! AS CONQUISTAS DE UM JOGO DE CONSOLE NA FICHA, pelo RetroAchievements.
//!
//! Antes a lista vinha do Exophase, que passou a recusar o Tungsten (a busca volta com a
//! barreira anti-robô dele), e a ficha ficava vazia. Aqui ela sai da fonte, em dois passos:
//!
//! - que jogo é: o serviço diz, sem conta, o nome de todos os jogos com conquistas de cada
//!   console. Fica em `retro-listas/` por uma semana;
//! - quais conquistas, e quais a pessoa já tem: só com a conta do RetroAchievements, a
//!   mesma que o RetroArch usa (Configurações, Emuladores). Sem ela, a ficha diz que o jogo
//!   tem conquistas e oferece entrar.

use crate::conquistas_extra::{http_get, percent, ra_session, RaSession, RA};
use crate::layout::AchievementRow;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Onde está a busca das conquistas do jogo da ficha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Estado {
    /// Não é jogo de console, ou o RetroAchievements não tem este console.
    #[default]
    Fora,
    Buscando,
    /// O jogo tem conquistas, e falta a conta para ver a lista.
    PedeConta,
    /// O RetroAchievements não tem conquistas para este jogo.
    SemConquistas,
    Falhou,
    Pronto,
}

pub struct Resposta {
    /// De que jogo é (o endereço dele na biblioteca): a ficha pode ter mudado.
    pub alvo: String,
    pub estado: Estado,
    pub linhas: Vec<AchievementRow>,
}

/// O número do console no RetroAchievements, pelo nome que a biblioteca usa
/// (`library::console_do_codigo`). Game Boy e Game Boy Color são dois números lá.
pub fn consoles(plataforma: &str) -> &'static [u32] {
    match plataforma {
        "Mega Drive" => &[1, 10],
        "Nintendo 64" => &[2],
        "Super Nintendo" => &[3],
        "Game Boy" => &[4, 6],
        "Game Boy Color" => &[6, 4],
        "Game Boy Advance" => &[5],
        "NES" => &[7],
        "PC Engine" => &[8, 76],
        "PC Engine CD" => &[76],
        "Sega 32X" => &[10],
        "Atari Lynx" => &[13],
        "Neo Geo Pocket" | "Neo Geo Pocket Color" => &[14],
        "Sega CD" => &[9],
        "Master System" => &[11],
        "PlayStation" => &[12],
        "Game Gear" => &[15],
        "GameCube" => &[16],
        "Atari Jaguar" => &[17],
        "Nintendo DS" => &[18],
        "Wii" => &[19],
        "PlayStation 2" => &[21],
        "Atari 2600" => &[25],
        "Arcade" => &[27],
        "SG-1000" => &[33],
        "Sega Saturn" => &[39],
        "Dreamcast" => &[40],
        "PSP" => &[41],
        "3DO" => &[43],
        _ => &[],
    }
}

/// O nome reduzido ao que identifica o jogo: sem o que está entre parênteses e colchetes
/// (região, versão), sem o artigo ("Legend of Zelda, The: X" e "The Legend of Zelda: X"), sem
/// acentos (lá é "Pokémon Red Version", nas fontes é "Pokemon") e só com letras e algarismos.
fn chave(nome: &str) -> String {
    let mut limpo = String::with_capacity(nome.len());
    let mut dentro = 0u32;
    for c in nome.chars() {
        match c {
            '(' | '[' => dentro += 1,
            ')' | ']' => dentro = dentro.saturating_sub(1),
            _ if dentro == 0 => limpo.extend(c.to_lowercase().map(crate::sources::sem_acento)),
            _ => {}
        }
    }
    let limpo = limpo.replace('&', " and ").replace(", the:", ":").replace(", the -", " -");
    let limpo = limpo.trim().trim_end_matches(", the").trim_start_matches("the ");
    // "Final Fantasy II" e "Final Fantasy 2" são o mesmo. O X e o V ficam: são nome ("Mega Man X").
    let numero = |p: &str| ["ii", "iii", "iv", "vi", "vii", "viii", "ix"].iter().position(|r| *r == p).map(|n| ["2", "3", "4", "6", "7", "8", "9"][n]);
    limpo.split(|c: char| !c.is_alphanumeric()).map(|p| numero(p).unwrap_or(p)).collect()
}

/// O nome antes do subtítulo: "Donkey Kong Country 2: Diddy's Kong Quest". `None` sem subtítulo.
fn sem_subtitulo(nome: &str) -> Option<&str> {
    let fim = [": ", " - "].iter().filter_map(|s| nome.find(s)).min()?;
    Some(&nome[..fim]).filter(|b| !b.trim().is_empty())
}

/// O jogo na lista do console. Os nomes de lá juntam os de cada região com " | "; os
/// "~Hack~" e os "[Subset - …]" (desafios à parte) não são o jogo.
pub fn achar(lista: &HashMap<u32, String>, nomes: &[String]) -> Option<u32> {
    let procurados: Vec<String> = nomes.iter().map(|n| chave(n)).filter(|c| !c.is_empty()).collect();
    let jogos = || lista.iter().filter(|(_, nome)| !nome.starts_with('~') && !nome.contains("[Subset"));
    if let Some(id) = jogos().filter(|(_, nome)| nome.split(" | ").map(chave).any(|c| procurados.contains(&c))).map(|(id, _)| *id).min() {
        return Some(id);
    }
    /* AS FONTES CORTAM O SUBTÍTULO: "Donkey Kong Country 2" é o "Donkey Kong Country 2:
     * Diddy's Kong Quest". Só quando um jogo só tem aquele começo: "Zelda" pode ser vários,
     * e conquista de outro jogo é pior que nenhuma. */
    let mut parecidos = jogos().filter(|(_, nome)| nome.split(" | ").filter_map(sem_subtitulo).map(chave).any(|c| procurados.contains(&c)));
    match (parecidos.next(), parecidos.next()) {
        (Some((id, _)), None) => Some(*id),
        _ => None,
    }
}

fn ler_lista(corpo: &[u8]) -> Option<HashMap<u32, String>> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    Some(raiz["Response"].as_object()?.iter().filter_map(|(id, nome)| Some((id.parse().ok()?, nome.as_str()?.to_string()))).collect())
}

/// Os jogos com conquistas de um console, do disco (uma semana) ou do serviço. Sem rede, a
/// lista velha ainda serve.
fn lista_do_console(raiz: &Path, console: u32) -> Option<HashMap<u32, String>> {
    let pasta = raiz.join("retro-listas");
    let arquivo = pasta.join(format!("{console}.json"));
    let guardada = std::fs::read(&arquivo).ok().and_then(|b| ler_lista(&b));
    let nova = std::fs::metadata(&arquivo).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|i| i.as_secs() < 7 * 86_400);
    if nova && guardada.is_some() {
        return guardada;
    }
    let Some((corpo, lista)) = http_get(&format!("{RA}?r=officialgameslist&c={console}")).and_then(|b| ler_lista(&b).map(|l| (b, l))) else { return guardada };
    let _ = std::fs::create_dir_all(&pasta);
    let parcial = arquivo.with_extension("parcial");
    if std::fs::write(&parcial, corpo).is_ok() {
        let _ = std::fs::rename(&parcial, &arquivo);
    }
    Some(lista)
}

/// As conquistas do jogo, com as da pessoa na frente. As não oficiais (em teste) e o aviso
/// que o serviço manda no lugar de uma conquista ficam de fora.
fn ler_conquistas(corpo: &[u8], obtidas: &HashSet<u32>) -> Option<Vec<AchievementRow>> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let mut linhas: Vec<AchievementRow> = raiz["PatchData"]["Achievements"]
        .as_array()?
        .iter()
        .filter(|a| a["Flags"].as_u64() == Some(3))
        .filter_map(|a| {
            let id = a["ID"].as_u64().filter(|id| *id < crate::conquistas_extra::RECADO_DO_RA as u64)? as u32;
            let descricao = a["Description"].as_str().unwrap_or("");
            let pontos = a["Points"].as_u64().unwrap_or(0);
            let emblema = a["BadgeName"].as_str().unwrap_or("");
            Some(AchievementRow {
                name: a["Title"].as_str().unwrap_or("").to_string(),
                description: if pontos > 0 { format!("{descricao} · {pontos} pontos") } else { descricao.to_string() },
                unlocked: obtidas.contains(&id),
                unlocked_on: String::new(),
                gamerscore: 0,
                secret: false,
                icon_url: if emblema.is_empty() { String::new() } else { format!("https://media.retroachievements.org/Badge/{emblema}.png") },
                icon: -1,
                raridade: None,
            })
        })
        .collect();
    linhas.sort_by_key(|l| !l.unlocked);
    Some(linhas)
}

fn ler_obtidas(corpo: &[u8]) -> HashSet<u32> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).unwrap_or_default();
    raiz["UserUnlocks"].as_array().into_iter().flatten().filter_map(|id| id.as_u64().map(|id| id as u32)).collect()
}

fn do_jogo(conta: &RaSession, jogo: u32) -> Option<Vec<AchievementRow>> {
    let pedir = |r: &str, extra: &str| http_get(&format!("{RA}?r={r}&u={}&t={}&g={jogo}{extra}", percent(&conta.user), percent(&conta.token)));
    let corpo = pedir("patch", "")?;
    // Sem esta resposta a lista ainda vale: só não diz quais já são da pessoa.
    let obtidas = pedir("unlocks", "&h=0").map(|b| ler_obtidas(&b)).unwrap_or_default();
    ler_conquistas(&corpo, &obtidas)
}

/// De onde saem as conquistas deste console, para a ficha dizer. Vazio: de lugar nenhum.
pub fn fonte(plataforma: &str) -> &'static str {
    match plataforma {
        "Nintendo Switch" | "Nintendo Switch 2" => "TrophyNX",
        "PlayStation 3" => "RPCS3",
        "Xbox 360" => "Xenia",
        p if consoles(p).is_empty() => "",
        _ => "RetroAchievements",
    }
}

/// Roda numa thread à parte: lê o disco e a rede.
pub fn buscar(raiz: &Path, alvo: String, plataforma: &str, nomes: &[String], tempo: crate::trofeus_switch::Tempo) -> Resposta {
    let pronta = |l: Option<Vec<AchievementRow>>| match l.filter(|l| !l.is_empty()) {
        Some(linhas) => (Estado::Pronto, linhas),
        None => (Estado::SemConquistas, Vec::new()),
    };
    let local = match fonte(plataforma) {
        "TrophyNX" => {
            crate::trofeus_switch::atualizar_listas();
            Some(pronta(crate::trofeus_switch::da_ficha(nomes, tempo)))
        }
        "RPCS3" => Some(pronta(crate::conquistas_emu::da_ficha(crate::emulators::System::Ps3, nomes))),
        "Xenia" => Some(pronta(crate::conquistas_emu::da_ficha(crate::emulators::System::Xbox360, nomes))),
        _ => None,
    };
    if let Some((estado, linhas)) = local {
        return Resposta { alvo, estado, linhas };
    }
    let (mut estado, mut linhas) = (Estado::SemConquistas, Vec::new());
    for console in consoles(plataforma) {
        let Some(lista) = lista_do_console(raiz, *console) else {
            estado = Estado::Falhou;
            continue;
        };
        let Some(jogo) = achar(&lista, nomes) else { continue };
        estado = match ra_session() {
            None => Estado::PedeConta,
            Some(conta) => match do_jogo(&conta, jogo) {
                Some(l) if !l.is_empty() => {
                    linhas = l;
                    Estado::Pronto
                }
                Some(_) => Estado::SemConquistas,
                None => Estado::Falhou,
            },
        };
        break;
    }
    Resposta { alvo, estado, linhas }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_o_jogo_pelo_nome_de_qualquer_lado() {
        let lista: HashMap<u32, String> = [
            (9, "~Hack~ Chrono Trigger"),
            (8, "Chrono Trigger [Subset - Bonus]"),
            (319, "Chrono Trigger"),
            (10, "Legend of Zelda, The: Ocarina of Time"),
            (11, "Adventures of Batman & Robin, The"),
            (20, "Donkey Kong Country"),
            (21, "Donkey Kong Country 2: Diddy's Kong Quest | Super Donkey Kong 2"),
            (22, "Ninja Gaiden II: The Dark Sword of Chaos"),
            (13, "Pokémon Red Version | Pocket Monsters: Aka"),
            (12, "Akumajou Dracula X: Chi no Rondo | Castlevania: Rondo of Blood"),
        ]
        .into_iter()
        .map(|(i, n)| (i, n.to_string()))
        .collect();
        let um = |n: &str| achar(&lista, &[n.to_string()]);
        assert_eq!(um("Chrono Trigger (USA) [!]"), Some(319), "nem o hack nem o desafio à parte");
        assert_eq!(um("The Legend of Zelda: Ocarina of Time"), Some(10));
        assert_eq!(um("The Adventures of Batman and Robin"), Some(11));
        assert_eq!(um("Castlevania - Rondo of Blood"), Some(12));
        assert_eq!(um("Pokemon Red Version (USA, Europe)"), Some(13), "sem o acento");
        assert_eq!(um("Pokémon Red Version"), Some(13));
        assert_eq!(um("Chrono Cross"), None);
        assert_eq!(um("Donkey Kong Country"), Some(20));
        assert_eq!(um("Donkey Kong Country 2 (USA)"), Some(21), "a fonte cortou o subtítulo");
        assert_eq!(um("Donkey Kong Country 3"), None);
        assert_eq!(um("Ninja Gaiden 2 - The Dark Sword of Chaos"), Some(22));
        assert_eq!(um("Legend of Zelda"), Some(10));
        let mut duas = lista.clone();
        duas.insert(30, "Legend of Zelda, The: A Link to the Past".into());
        assert_eq!(achar(&duas, &["Legend of Zelda".to_string()]), None, "dois com o mesmo começo: não adivinha");
        assert_eq!(um("(USA)"), None, "nome vazio não casa com nada");
        assert_eq!(achar(&lista, &["110-in-1".into(), "Chrono Trigger".into()]), Some(319), "qualquer um dos nomes serve");
    }

    #[test]
    fn le_a_lista_e_marca_as_da_pessoa() {
        let corpo = br#"{"Success":true,"PatchData":{"ID":319,"Achievements":[
            {"ID":1,"Title":"Primeira","Description":"Comece","Points":5,"BadgeName":"00001","Flags":3},
            {"ID":2,"Title":"Segunda","Description":"Termine","Points":0,"BadgeName":"","Flags":3},
            {"ID":3,"Title":"Em teste","Flags":5},
            {"ID":101000001,"Title":"Warning: Unknown Emulator","Flags":3}]}}"#;
        let l = ler_conquistas(corpo, &ler_obtidas(br#"{"Success":true,"UserUnlocks":[2,77]}"#)).unwrap();
        assert_eq!(l.iter().map(|a| (a.name.as_str(), a.unlocked)).collect::<Vec<_>>(), [("Segunda", true), ("Primeira", false)]);
        assert_eq!(l[1].description, "Comece \u{b7} 5 pontos");
        assert_eq!(l[1].icon_url, "https://media.retroachievements.org/Badge/00001.png");
        assert!(l[0].icon_url.is_empty());
        assert!(ler_conquistas(b"<html>", &HashSet::new()).is_none());
        assert!(ler_obtidas(b"lixo").is_empty());
    }

    /// `cargo test --bin vitrine -- --ignored retro_de_verdade --nocapture`
    #[test]
    #[ignore = "rede"]
    fn retro_de_verdade() {
        let raiz = std::env::temp_dir().join("tungsten-retro");
        for (p, n) in [("PlayStation", "007: The World Is Not Enough"), ("PlayStation 2", "50 Cent: Bulletproof"), ("NES", "Contra"), ("Super Nintendo", "Chrono Trigger"), ("Mega Drive", "Sonic the Hedgehog 2"), ("Nintendo 64", "The Legend of Zelda: Ocarina of Time"), ("NES", "110-in-1"), ("Super Nintendo", "Donkey Kong Country 2"), ("Super Nintendo", "Final Fantasy 3")] {
            println!("{p} / {n}: {:?}", buscar(&raiz, String::new(), p, &[n.to_string()], Default::default()).estado);
        }
    }
}
