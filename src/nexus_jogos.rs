//! Qual é a página de um jogo no Nexus Mods, pelo título que a biblioteca tem.
//!
//! O NEXUS ESCREVE OS NOMES DO JEITO DELE: "Skyrim Special Edition" é o "The Elder Scrolls V:
//! Skyrim Special Edition" da Steam, "Dark Souls 3" é o "DARK SOULS III", "Resident Evil 4
//! (2023)" é o "Resident Evil 4". Comparando letra por letra, os jogos com mais mods do site
//! apareciam como "sem página". E o contrário também acontecia: o "Resident Evil 4" de 2023
//! casava com a página do jogo de 2005, e os mods oferecidos eram os do outro jogo.
//!
//! PARECIDO CONTINUA NÃO VALENDO: o mod de outro jogo, posto na pasta deste, estraga o jogo.
//! Só entram o mesmo nome (com os números romanos, os acentos e a edição resolvidos), o mesmo
//! nome com o ano no fim, e os apelidos escritos aqui, conferidos um a um na
//! lista do site em 22/12/2026.

/// Um jogo da lista do Nexus.
#[derive(Clone, Debug, PartialEq)]
pub struct Jogo {
    pub id: u64,
    pub nome: String,
    pub dominio: String,
    pub downloads: u64,
}

/// Jogos de mesmo nome (o refeito e o antigo): na Steam, quem diz qual é é o número.
const PELA_STEAM: &[(u32, &str)] = &[
    (2050650, "Resident Evil 4 (2023)"),
    (254700, "Resident Evil 4"),
    (883710, "Resident Evil 2 (2019)"),
    (952060, "Resident Evil 3 (2020)"),
    (480490, "Prey (2017)"),
    (1237950, "Star Wars: Battlefront II (2017)"),
    (6060, "Star Wars: Battlefront II"),
    (1693980, "Dead Space (2023)"),
    (17470, "Dead Space"),
    (1501750, "Lords of the Fallen (2023)"),
    (265300, "Lords of the Fallen"),
    (203160, "Tomb Raider (2013)"),
    (2124490, "Silent Hill 2 (2024)"),
];

/// Os que o Nexus chama por outro nome: (a `chave` do título, o nome lá).
const APELIDOS: &[(&str, &str)] = &[
    ("theelderscrolls5skyrimanniversaryedition", "Skyrim Special Edition"),
    ("skyrimanniversaryedition", "Skyrim Special Edition"),
    // As versões de VR usam os mods (e a página) do jogo comum.
    ("theelderscrolls5skyrimvr", "Skyrim Special Edition"),
    ("skyrimvr", "Skyrim Special Edition"),
    ("fallout4vr", "Fallout 4"),
    ("thewitcher2assassinsofkings", "The Witcher 2"),
    ("starwarsknightsoftheoldrepublic", "Knights of the Old Republic"),
    ("starwarsknightsoftheoldrepublic2", "Knights of the Old Republic II"),
    ("starwarsknightsoftheoldrepublic2thesithlords", "Knights of the Old Republic II"),
    ("residentevil7biohazard", "Resident Evil 7"),
    ("finalfantasy7remakeintergrade", "Final Fantasy VII Remake"),
    ("finalfantasy15windowsedition", "Final Fantasy XV"),
    ("dyinglight2stayhuman", "Dying Light 2"),
    ("darksouls2scholarofthefirstsin", "Dark Souls 2"),
    ("nierreplicantver122474487139", "NieR Replicant"),
    ("kingdomhearts3remind", "Kingdom Hearts III"),
    ("grandtheftauto5", "Grand Theft Auto V Legacy"),
    ("yakuzakiwami", "Yakuza Kiwami Legacy"),
    ("yakuzakiwami2", "Yakuza Kiwami 2 Legacy"),
    ("grandtheftautothetrilogythedefinitiveedition", "Grand Theft Auto: The Trilogy"),
    ("grandtheftauto3thedefinitiveedition", "Grand Theft Auto: The Trilogy"),
    ("grandtheftautovicecitythedefinitiveedition", "Grand Theft Auto: The Trilogy"),
    ("grandtheftautosanandreasthedefinitiveedition", "Grand Theft Auto: The Trilogy"),
];

/// As palavras de um título, em minúsculas e sem acento; o apóstrofo e o ponto não separam.
fn palavras(titulo: &str) -> Vec<String> {
    let mut v = vec![String::new()];
    for c in titulo.chars().flat_map(char::to_lowercase) {
        match c {
            '\'' | '’' | '‘' | '.' | '™' | '®' | '©' => {}
            'δ' => v.push("delta".into()),
            c if c.is_alphanumeric() => v.last_mut().expect("há sempre uma").push(crate::sources::sem_acento(c)),
            _ => v.push(String::new()),
        }
    }
    v.retain(|p| !p.is_empty());
    v
}

fn romano(p: &str) -> Option<&'static str> {
    const R: [(&str, &str); 16] = [("i", "1"), ("ii", "2"), ("iii", "3"), ("iv", "4"), ("v", "5"), ("vi", "6"), ("vii", "7"), ("viii", "8"),
        ("ix", "9"), ("x", "10"), ("xi", "11"), ("xii", "12"), ("xiii", "13"), ("xiv", "14"), ("xv", "15"), ("xvi", "16")];
    R.iter().find(|(r, _)| *r == p).map(|(_, n)| *n)
}

/// O nome reduzido ao que identifica: "DARK SOULS™ III" e "Dark Souls 3" dão a mesma chave.
pub fn chave(titulo: &str) -> String {
    palavras(titulo).iter().filter(|p| *p != "and").map(|p| romano(p).unwrap_or(p)).collect()
}

/// O título sem o que vem entre parênteses ("Mafia II (Classic)"), se havia algum.
fn sem_parenteses(t: &str) -> Option<String> {
    let mut saida = String::new();
    let mut fundo = 0usize;
    for c in t.chars() {
        match c {
            '(' => fundo += 1,
            ')' => fundo = fundo.saturating_sub(1),
            c if fundo == 0 => saida.push(c),
            _ => {}
        }
    }
    (saida.trim() != t.trim() && !saida.trim().is_empty()).then(|| saida.trim().to_string())
}

/// "Total War: ROME II - Emperor Edition" → "Total War: ROME II". A "Definitive Edition" fica:
/// costuma ser outro jogo, com outros arquivos.
fn sem_edicao_no_fim(t: &str) -> Option<String> {
    let corte = [": ", " - ", " – ", " — "].iter().filter_map(|s| t.rfind(s)).max()?;
    let fim = palavras(&t[corte..]);
    (corte > 0 && fim.last().is_some_and(|p| p == "edition") && !fim.iter().any(|p| p == "definitive")).then(|| t[..corte].trim().to_string())
}

/// "The Elder Scrolls V: Skyrim" → "Skyrim": o Nexus não usa o nome da série.
fn sem_a_serie(t: &str) -> Option<String> {
    let (serie, resto) = t.split_once(':')?;
    let p = palavras(serie);
    (p.len() <= 4 && p.starts_with(&["the".into(), "elder".into(), "scrolls".into()]) && !resto.trim().is_empty()).then(|| resto.trim().to_string())
}

/// Os nomes com que o jogo pode estar no Nexus, do mais certo para o menos. O segundo campo
/// diz que os parênteses do título (o ano, "Classic") saíram: aí vale só o nome sem ano, que
/// é como o Nexus chama o jogo antigo.
fn nomes(titulo: &str) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = Vec::new();
    let mut por = |t: String, antigo: bool| {
        let t = t.trim().trim_end_matches([':', '-', '–', '—']).trim().to_string();
        if !chave(&t).is_empty() && !v.iter().any(|(n, _)| chave(n) == chave(&t)) {
            v.push((t, antigo));
        }
    };
    let limpo: String = titulo.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    let bases: Vec<(String, bool)> = std::iter::once((limpo.clone(), false)).chain(sem_parenteses(&limpo).map(|t| (t, true))).collect();
    for (t, antigo) in &bases {
        por(t.clone(), *antigo);
    }
    for (t, antigo) in &bases {
        for base in std::iter::once(t.clone()).chain(sem_a_serie(t)) {
            por(base.clone(), *antigo);
            por(crate::renodx::sem_edicao(&base), *antigo);
            if let Some(curto) = sem_edicao_no_fim(&base) {
                por(curto.clone(), *antigo);
                por(crate::renodx::sem_edicao(&curto), *antigo);
            }
        }
    }
    v.truncate(8);
    v
}

/// O que procurar no site: os nomes inteiros e, para cada um, as palavras que não mudam de
/// uma grafia para outra (sem números, que podem ser romanos lá, e sem pontuação, que faz a
/// busca do site não achar nada).
pub fn buscas(titulo: &str, steam_id: u32) -> (Vec<String>, Vec<String>) {
    let nomes: Vec<String> = nomes(titulo).into_iter().map(|(n, _)| n).collect();
    let mut inteiros: Vec<String> = PELA_STEAM.iter().filter(|(id, _)| *id == steam_id && steam_id != 0).map(|(_, n)| n.to_string()).collect();
    let mut termos: Vec<String> = Vec::new();
    for n in &nomes {
        let c = chave(n);
        inteiros.extend(APELIDOS.iter().filter(|(a, _)| *a == c).map(|(_, nome)| nome.to_string()));
        inteiros.push(n.clone());
        let separado: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let firmes: Vec<&str> = separado.iter().copied()
            .filter(|p| p.is_ascii() && romano(&p.to_lowercase()).is_none() && !p.chars().all(|c| c.is_ascii_digit()) && !p.eq_ignore_ascii_case("and")).collect();
        let t = if firmes.is_empty() { separado.join(" ") } else { firmes.join(" ") };
        if !t.is_empty() && !termos.contains(&t) {
            termos.push(t);
        }
    }
    let mut vistos = std::collections::HashSet::new();
    inteiros.retain(|n| vistos.insert(n.to_lowercase()));
    (inteiros, termos)
}

/// O nome do Nexus sem o ano do fim, se tem.
fn sem_o_ano(nome: &str) -> Option<String> {
    let n = nome.trim();
    let (r, ano) = n.strip_suffix(')')?.rsplit_once('(')?;
    (ano.len() == 4 && ano.bytes().all(|b| b.is_ascii_digit())).then(|| r.trim().to_string())
}

/// O jogo do título, entre os que o site devolveu; `None` se nenhum é ele com certeza.
pub fn escolher(lista: &[Jogo], titulo: &str, steam_id: u32) -> Option<Jogo> {
    let chamado = |nome: &str| lista.iter().find(|j| j.nome.eq_ignore_ascii_case(nome)).cloned();
    if let Some(j) = PELA_STEAM.iter().find(|(id, _)| *id == steam_id && steam_id != 0).and_then(|(_, n)| chamado(n)) {
        return Some(j);
    }
    for (nome, antigo) in nomes(titulo) {
        let alvo = chave(&nome);
        if let Some(j) = APELIDOS.iter().find(|(a, _)| *a == alvo).and_then(|(_, n)| chamado(n)) {
            return Some(j);
        }
        // Com mais de um de mesmo nome (o antigo e o refeito), o que tem mais downloads.
        // Antes disso, a mesma escrita: "Mega Man X" não é o "Mega Man 10".
        let letras = palavras(&nome).concat();
        let achado = lista.iter().filter_map(|j| {
            let igual = [Some(j.nome.clone()), sem_o_ano(&j.nome).filter(|_| !antigo)].into_iter().flatten().find(|n| chave(n) == alvo)?;
            Some(((palavras(&igual).concat() == letras, j.downloads), j))
        }).max_by_key(|(peso, _)| *peso).map(|(_, j)| j);
        if let Some(j) = achado {
            return Some(j.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um pedaço da lista do site (22/12/2026), com o número de downloads dela.
    fn lista() -> Vec<Jogo> {
        [
            (1704, "Skyrim Special Edition", "skyrimspecialedition", 14_238_741_890u64), (110, "Skyrim", "skyrim", 1_993_908_793),
            (101, "Oblivion", "oblivion", 344_377_006), (7587, "Oblivion Remastered", "oblivionremastered", 40_732_416), (100, "Morrowind", "morrowind", 148_985_425),
            (130, "Fallout New Vegas", "newvegas", 1_419_172_836), (120, "Fallout 3", "fallout3", 200_000_000), (1151, "Fallout 4", "fallout4", 2_542_522_121),
            (952, "The Witcher 3: Wild Hunt", "witcher3", 227_745_126), (153, "The Witcher 2", "witcher2", 7_803_832),
            (396, "Dark Souls 3", "darksouls3", 9_000_000), (482, "Dark Souls 2", "darksouls2", 5_457_681), (162, "Dark Souls", "darksouls", 6_000_000),
            (1129, "Grand Theft Auto V Legacy", "gta5", 5_000_000), (7999, "Grand Theft Auto V Enhanced", "gta5enhanced", 100_000), (8888, "Grand Theft Auto VI", "gta6", 1),
            (4142, "Grand Theft Auto: The Trilogy", "grandtheftautothetrilogy", 1_957_511), (77, "Grand Theft Auto: San Andreas", "gtasanandreas", 9_000_000),
            (5195, "Resident Evil 4 (2023)", "residentevil42023", 51_102_442), (300, "Resident Evil 4", "residentevil4", 2_000_000),
            (2702, "Resident Evil 2 (2019)", "residentevil22019", 24_963_329), (2907, "Resident Evil 2 (1998)", "residentevil21998", 96_261),
            (6829, "God of War Ragnarok", "godofwarragnarok", 742_319), (533, "Watch Dogs", "watchdogs", 1_890_752), (256, "Mafia 2", "mafia2", 719_425),
            (3272, "Mafia II: Definitive Edition", "mafia2definitiveedition", 239_246), (2891, "Total War: Rome II", "totalwarrome2", 29_569),
            (2823, "Yakuza Kiwami 2 Legacy", "yakuzakiwami2", 728_415), (8535, "Yakuza Kiwami 2 (2025)", "yakuzakiwami22025", 22_131),
            (3900, "Hollow Knight", "hollowknight", 5_000_000), (4000, "Hogwarts Legacy", "hogwartslegacy", 60_000_000), (3303, "Baldur's Gate 3", "baldursgate3", 400_000_000),
        ].into_iter().map(|(id, nome, dominio, downloads)| Jogo { id, nome: nome.into(), dominio: dominio.into(), downloads }).collect()
    }

    #[test]
    fn os_titulos_da_steam_acham_a_pagina_do_nexus() {
        let l = lista();
        let qual = |t: &str| escolher(&l, t, 0).map(|j| j.dominio).unwrap_or_default();
        for (titulo, dominio) in [
            ("The Elder Scrolls V: Skyrim Special Edition", "skyrimspecialedition"),
            ("The Elder Scrolls V: Skyrim Anniversary Edition", "skyrimspecialedition"),
            ("The Elder Scrolls V: Skyrim", "skyrim"),
            ("The Elder Scrolls IV: Oblivion® Game of the Year Edition (2009)", "oblivion"),
            ("The Elder Scrolls IV: Oblivion Remastered", "oblivionremastered"),
            ("The Elder Scrolls III: Morrowind® Game of the Year Edition", "morrowind"),
            ("Fallout: New Vegas", "newvegas"),
            ("Fallout 3 - Game of the Year Edition", "fallout3"),
            ("The Witcher® 3: Wild Hunt", "witcher3"),
            ("The Witcher 2: Assassins of Kings Enhanced Edition", "witcher2"),
            ("DARK SOULS™ III", "darksouls3"),
            ("DARK SOULS™ II: Scholar of the First Sin", "darksouls2"),
            ("DARK SOULS™: Prepare To Die™ Edition", "darksouls"),
            ("Grand Theft Auto V", "gta5"),
            ("Grand Theft Auto V Enhanced", "gta5enhanced"),
            ("Grand Theft Auto: San Andreas – The Definitive Edition", "grandtheftautothetrilogy"),
            ("God of War Ragnarök", "godofwarragnarok"),
            ("Watch_Dogs", "watchdogs"),
            ("Mafia II (Classic)", "mafia2"),
            ("Mafia II: Definitive Edition", "mafia2definitiveedition"),
            ("Total War: ROME II - Emperor Edition", "totalwarrome2"),
            ("Yakuza Kiwami 2 (Legacy)", "yakuzakiwami2"),
            ("Yakuza Kiwami 2", "yakuzakiwami2"),
            ("Resident Evil 2", "residentevil22019"),
            ("Resident Evil 4", "residentevil42023"),
            ("Resident Evil 4 (2005)", "residentevil4"),
            ("Baldur’s Gate 3", "baldursgate3"),
        ] {
            assert_eq!(qual(titulo), dominio, "{titulo}");
        }
        // Na Steam, o número desempata os de mesmo nome.
        assert_eq!(escolher(&l, "Resident Evil 4", 254_700).unwrap().dominio, "residentevil4");
        assert_eq!(escolher(&l, "Resident Evil 4", 2_050_650).unwrap().dominio, "residentevil42023");
    }

    #[test]
    fn parecido_continua_nao_sendo_o_mesmo_jogo() {
        let l = lista();
        for titulo in ["Hollow Knight: Silksong", "Grand Theft Auto IV", "Hogwarts", "Resident Evil", "Fallout", "The Witcher", "Dark Souls Remake X", "", "™"] {
            assert_eq!(escolher(&l, titulo, 0), None, "{titulo}");
        }
    }

    #[test]
    fn o_x_do_nome_nao_vira_o_dez() {
        let l: Vec<Jogo> = [("Mega Man X", "megamanx", 1), ("Mega Man 10", "megaman10", 900)].into_iter()
            .map(|(nome, dominio, downloads)| Jogo { id: 1, nome: nome.into(), dominio: dominio.into(), downloads }).collect();
        assert_eq!(escolher(&l, "Mega Man X", 0).unwrap().dominio, "megamanx");
        assert_eq!(escolher(&l, "Mega Man 10", 0).unwrap().dominio, "megaman10");
    }

    #[test]
    fn a_busca_vai_sem_numero_nem_pontuacao() {
        let (inteiros, termos) = buscas("DARK SOULS™ III", 0);
        assert_eq!((inteiros[0].as_str(), termos[0].as_str()), ("DARK SOULS III", "DARK SOULS"));
        assert_eq!(buscas("Fallout: New Vegas", 0).1, vec!["Fallout New Vegas"]);
        assert_eq!(buscas("God of War Ragnarök", 0).1, vec!["God of War"], "a letra com acento pode estar sem ele lá");
        assert_eq!(buscas("2048", 0).1, vec!["2048"], "só número: vai o número");
        assert_eq!(buscas("Resident Evil 4", 2_050_650).0[0], "Resident Evil 4 (2023)");
        assert!(buscas("The Elder Scrolls V: Skyrim Special Edition", 0).1.contains(&"Skyrim Special Edition".to_string()));
    }
}
