//! Metacritic, tempo para zerar e conquistas dos jogos que a Steam não tem (consoles).
//!
//! A ficha desses jogos vem do LaunchBox (`launchbox_fichas`). Os extras que a ficha da Steam
//! tem saem de outros lugares, pelo NOME e pela PLATAFORMA do jogo:
//! - Metacritic: a mesma API do site (já usada para os jogos da Steam), escolhendo a nota
//!   da plataforma do jogo ("PlayStation 2") em vez da de PC.
//! - HowLongToBeat: a busca do próprio site (`/api/search/site`, com o token que o site
//!   pede em `/api/search/site/init`), escolhendo a versão daquela plataforma.
//! - Conquistas e troféus: o Exophase, que junta troféus de PlayStation, conquistas do Xbox
//!   e as do RetroAchievements (jogos antigos). A busca é JSON público; a lista sai da
//!   página do jogo.
//!
//! Tudo opcional: o que um serviço não responder fica de fora, e a ficha abre do mesmo jeito.

/// Os nomes da plataforma em cada serviço, a partir do nome do LaunchBox.
pub struct Nomes {
    pub metacritic: &'static [&'static str],
    pub hltb: &'static [&'static str],
    pub exophase: &'static [&'static str],
}

pub fn nomes(plataforma_lb: &str) -> Nomes {
    let (metacritic, hltb, exophase): (&[&str], &[&str], &[&str]) = match plataforma_lb {
        // Sem nome no Exophase: as conquistas destes vêm do RetroAchievements (`conquistas_retro`).
        "Sony Playstation" => (&["PlayStation"], &["PlayStation"], &[]),
        "Sony Playstation 2" => (&["PlayStation 2"], &["PlayStation 2"], &[]),
        "Sony Playstation 3" => (&["PlayStation 3"], &["PlayStation 3"], &["PS3"]),
        "Sony Playstation 4" => (&["PlayStation 4"], &["PlayStation 4"], &["PS4"]),
        "Sony Playstation 5" => (&["PlayStation 5"], &["PlayStation 5"], &["PS5"]),
        "Sony PSP" => (&["PSP"], &["PlayStation Portable"], &[]),
        "Sony Playstation Vita" => (&["PlayStation Vita"], &["PlayStation Vita"], &["PS Vita"]),
        "Nintendo Switch" => (&["Nintendo Switch"], &["Nintendo Switch"], &[]),
        "Nintendo Switch 2" => (&["Nintendo Switch 2"], &["Nintendo Switch 2"], &[]),
        "Nintendo Wii" => (&["Wii"], &["Wii"], &[]),
        "Nintendo Wii U" => (&["Wii U"], &["Wii U"], &["Wii U"]),
        "Nintendo GameCube" => (&["GameCube"], &["GameCube"], &[]),
        "Nintendo 64" => (&["Nintendo 64"], &["Nintendo 64"], &[]),
        "Nintendo DS" => (&["DS"], &["Nintendo DS"], &[]),
        "Nintendo 3DS" => (&["3DS"], &["Nintendo 3DS"], &["3DS"]),
        "Nintendo Game Boy Advance" => (&["Game Boy Advance"], &["Game Boy Advance"], &[]),
        "Super Nintendo Entertainment System" => (&["Super Nintendo"], &["Super Nintendo"], &[]),
        "Microsoft Xbox" => (&["Xbox"], &["Xbox"], &["Xbox"]),
        "Microsoft Xbox 360" => (&["Xbox 360"], &["Xbox 360"], &["Xbox 360"]),
        "Microsoft Xbox One" => (&["Xbox One"], &["Xbox One"], &["Xbox One"]),
        "Sega Dreamcast" => (&["Dreamcast"], &["Dreamcast"], &[]),
        /* OS CLÁSSICOS: o Metacritic não dá nota aos originais de 8 e 16 bits; o nome da
         * plataforma não casa, e vale a nota do MESMO título (conferido pelo nome) nos
         * relançamentos (Virtual Console, Xbox 360, Switch). Sem isto, nada de nota. */
        "Nintendo Entertainment System" => (&["NES"], &["NES"], &[]),
        "Nintendo Famicom Disk System" => (&["NES"], &["Famicom Disk System", "NES"], &[]),
        "Nintendo Game Boy" => (&["Game Boy"], &["Game Boy"], &[]),
        "Nintendo Game Boy Color" => (&["Game Boy Color"], &["Game Boy Color"], &[]),
        "Nintendo Virtual Boy" => (&["Virtual Boy"], &["Virtual Boy"], &[]),
        "Sega Genesis" => (&["Genesis"], &["Sega Mega Drive/Genesis"], &[]),
        "Sega Master System" => (&["Master System"], &["Sega Master System"], &[]),
        "Sega Game Gear" => (&["Game Gear"], &["Sega Game Gear"], &[]),
        "Sega SG-1000" => (&["SG-1000"], &["Sega SG1000"], &[]),
        "Sega CD" => (&["Sega CD"], &["Sega CD"], &[]),
        "Sega 32X" => (&["Sega 32X"], &["Sega 32X"], &[]),
        "Sega Saturn" => (&["Saturn"], &["Sega Saturn"], &[]),
        "NEC TurboGrafx-16" => (&["TurboGrafx-16"], &["TurboGrafx-16"], &[]),
        "NEC TurboGrafx-CD" => (&["TurboGrafx-CD"], &["TurboGrafx-CD"], &[]),
        "Atari 2600" => (&["Atari 2600"], &["Atari 2600"], &[]),
        "Atari 7800" => (&["Atari 7800"], &["Atari 7800"], &[]),
        "Atari Lynx" => (&["Atari Lynx"], &["Atari Lynx"], &[]),
        "Atari Jaguar" => (&["Atari Jaguar"], &["Atari Jaguar"], &[]),
        "ColecoVision" => (&["ColecoVision"], &["ColecoVision"], &[]),
        "Mattel Intellivision" => (&["Intellivision"], &["Intellivision"], &[]),
        "SNK Neo Geo Pocket" => (&["Neo Geo Pocket"], &["Neo Geo Pocket"], &[]),
        "SNK Neo Geo Pocket Color" => (&["Neo Geo Pocket Color"], &["Neo Geo Pocket Color", "Neo Geo Pocket"], &[]),
        "WonderSwan" => (&["WonderSwan"], &["WonderSwan"], &[]),
        "WonderSwan Color" => (&["WonderSwan Color"], &["WonderSwan Color", "WonderSwan"], &[]),
        "3DO Interactive Multiplayer" => (&["3DO"], &["3DO"], &[]),
        "Arcade" => (&["Arcade"], &["Arcade"], &[]),
        "Windows" => (&["PC"], &["PC"], &["PC", "Steam"]),
        _ => (&[], &[], &[]),
    };
    Nomes { metacritic, hltb, exophase }
}

/// Só letras e números, em minúsculas: para comparar nomes.
fn so_letras(t: &str) -> String {
    t.chars().map(crate::sources::sem_acento).filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// "9,4" horas → "9½ h" (o HowLongToBeat mostra de meia em meia hora).
pub fn horas(segundos: u64) -> String {
    if segundos == 0 { return String::new(); }
    let meias = ((segundos as f64) / 1800.0).round() as u64;
    if meias == 0 { return format!("{} min", (segundos / 60).max(1)); }
    let (h, meia) = (meias / 2, meias % 2 == 1);
    match (h, meia) { (0, _) => "½ h".into(), (h, true) => format!("{h}½ h"), (h, false) => format!("{h} h") }
}

/* ------------------------------ HowLongToBeat ------------------------------ */

const NAVEGADOR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

/// A resposta da busca: a versão daquela plataforma (ou a de nome igual), em tempos.
pub fn escolher_hltb(corpo: &[u8], nome: &str, plataformas: &[&str]) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(corpo) else { return Vec::new() };
    let lista = v["data"].as_array().cloned().unwrap_or_default();
    let alvo = so_letras(nome);
    let mesmo_nome = |g: &serde_json::Value| so_letras(g["game_name"].as_str().unwrap_or("")) == alvo;
    let da_plataforma = |g: &serde_json::Value| {
        let p = g["profile_platform"].as_str().unwrap_or("");
        plataformas.iter().any(|x| p.split(',').any(|y| y.trim().eq_ignore_ascii_case(x)))
    };
    let g = lista.iter().find(|g| mesmo_nome(g) && da_plataforma(g)).or_else(|| lista.iter().find(|g| mesmo_nome(g)));
    let Some(g) = g else { return Vec::new() };
    [("História", "comp_main"), ("Com extras", "comp_plus"), ("100%", "comp_100")].iter()
        .filter_map(|(rotulo, campo)| {
            let t = horas(g[*campo].as_u64().unwrap_or(0));
            (!t.is_empty()).then(|| (rotulo.to_string(), t))
        })
        .collect()
}

/// O cliente do HowLongToBeat, SEMPRE no rustls: as dependências do Xbox ligam o
/// `native-tls` do reqwest, e com ele o padrão vira o TLS do Windows (schannel), que o
/// HowLongToBeat barra com uma página "Client Challenge" no lugar do JSON. Todo tempo
/// para zerar das fichas de console vinha vazio.
fn cliente_hltb() -> Option<&'static reqwest::Client> {
    static CLIENTE: std::sync::OnceLock<Option<reqwest::Client>> = std::sync::OnceLock::new();
    CLIENTE.get_or_init(|| reqwest::Client::builder().use_rustls_tls().timeout(std::time::Duration::from_secs(12)).build().ok()).as_ref()
}

pub async fn hltb(client: &reqwest::Client, nome: &str, plataformas: &[&str]) -> Vec<(String, String)> {
    let client = cliente_hltb().unwrap_or(client);
    let token = async {
        let r = client.get(format!("https://howlongtobeat.com/api/search/site/init?t={}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()))
            .header("User-Agent", NAVEGADOR).header("Referer", "https://howlongtobeat.com/").send().await.ok()?;
        let v: serde_json::Value = r.json().await.ok()?;
        v["token"].as_str().map(str::to_string)
    }.await;
    let Some(token) = token else { return Vec::new() };
    let termos: Vec<&str> = nome.split_whitespace().collect();
    let corpo = serde_json::json!({
        "searchType": "games", "searchTerms": termos, "searchPage": 1, "size": 20,
        "searchOptions": {
            "games": { "userId": 0, "platform": "", "sortCategory": "popular", "rangeCategory": "main",
                "rangeTime": { "min": null, "max": null }, "gameplay": { "perspective": "", "flow": "", "genre": "", "difficulty": "" },
                "rangeYear": { "min": "", "max": "" }, "modifier": "" },
            "users": { "sortCategory": "postcount" }, "lists": { "sortCategory": "follows" },
            "filter": "", "sort": 0, "randomizer": 0
        },
        "useCache": true
    });
    let Ok(r) = client.post("https://howlongtobeat.com/api/search/site").header("User-Agent", NAVEGADOR)
        .header("Referer", "https://howlongtobeat.com/").header("Origin", "https://howlongtobeat.com")
        .header("x-auth-token", token).json(&corpo).send().await else { return Vec::new() };
    if !r.status().is_success() { return Vec::new(); }
    let Ok(b) = r.bytes().await else { return Vec::new() };
    escolher_hltb(&b, nome, plataformas)
}

/* ------------------------------ Exophase ------------------------------ */

/// Uma conquista: nome, descrição, ícone e quantos por cento dos jogadores têm.
pub type Conquista = (String, String, String, f32);

/// O endereço da lista de conquistas do jogo, pela busca: o de nome igual naquela
/// plataforma; os "Subset" do RetroAchievements (desafios extras) só se não houver outro.
pub fn escolher_exophase(corpo: &[u8], nome: &str, plataformas: &[&str]) -> Option<(String, u32)> {
    let v: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let alvo = so_letras(nome);
    let lista = v["games"]["list"].as_array()?;
    let candidato = |subset: bool| lista.iter().find(|g| {
        let titulo = g["title"].as_str().unwrap_or("");
        let e_subset = titulo.contains("[Subset");
        let plat = g["platforms"].as_array().is_some_and(|ps| ps.iter().any(|p| plataformas.iter().any(|x| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(x)))));
        e_subset == subset && plat && so_letras(titulo.split(" [").next().unwrap_or(titulo)) == alvo
    });
    let g = candidato(false).or_else(|| candidato(true))?;
    let url = g["endpoint_awards"].as_str()?.to_string();
    url.starts_with("https://www.exophase.com/game/").then(|| (url, g["total_awards"].as_u64().unwrap_or(0) as u32))
}

fn desfazer_html(t: &str) -> String {
    // O `&amp;` por último: antes, `&amp;lt;` (o texto "&lt;") virava `<`.
    t.replace("&quot;", "\"").replace("&#039;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
}

/// A lista da página do jogo no Exophase.
pub fn ler_conquistas(html: &str) -> Vec<Conquista> {
    let mut saida = Vec::new();
    for bloco in html.split("<li class=\"").skip(1) {
        if !bloco.split('"').next().unwrap_or("").split_whitespace().any(|c| c == "award") { continue; }
        let fim = bloco.find("</li>").unwrap_or(bloco.len());
        let b = &bloco[..fim];
        let entre = |abre: &str, fecha: &str| b.find(abre).map(|i| &b[i + abre.len()..]).and_then(|r| r.find(fecha).map(|j| r[..j].to_string()));
        let nome = entre("award-title", "</a>").and_then(|t| t.rsplit('>').next().map(desfazer_html)).unwrap_or_default();
        if nome.is_empty() { continue; }
        /* O RESTO DA TAG (`" class="...">`) sai pelo primeiro `>` AINDA CRU: depois de
         * desfazer o `&gt;` do texto ("mais de 100 &gt; pontos"), o corte caía nele. */
        let descricao = entre("award-description", "</div>")
            .map(|t| {
                let t = t.replace("<p>", "").replace("</p>", "");
                desfazer_html(t.split_once('>').map_or(t.as_str(), |(_, d)| d))
            })
            .unwrap_or_default();
        let icone = entre("src=\"", "\"").filter(|u| u.starts_with("https://m.exophase.com/")).unwrap_or_default();
        let raridade = entre("data-average=\"", "\"").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        saida.push((nome, descricao, icone, raridade));
    }
    saida
}

/* O EXOPHASE FICA ATRÁS DA CLOUDFLARE, que recusa o cliente HTTP do Tungsten (pela
 * assinatura do TLS) e aceita o `curl.exe` que vem com o Windows. Então as duas leituras
 * dele passam pelo `curl`, sem janela e com prazo. */
fn curl(url: &str, consulta: Option<(&str, &str)>) -> Option<Vec<u8>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("curl.exe");
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-s", "-f", "-L", "--max-time", "15", "-A", NAVEGADOR]);
    if let Some((chave, valor)) = consulta { cmd.arg("-G").arg("--data-urlencode").arg(format!("{chave}={valor}")); }
    let saida = cmd.arg(url).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    (saida.status.success() && !saida.stdout.is_empty()).then_some(saida.stdout)
}

/// `None` quando o Exophase não respondeu (ele barra o Tungsten de vez em quando): isso não
/// é "o jogo não tem conquistas" e não pode ficar guardado como se fosse.
pub async fn conquistas(nome: &str, plataformas: &[&str]) -> Option<Vec<Conquista>> {
    if plataformas.is_empty() { return Some(Vec::new()); }
    let (nome, plataformas) = (nome.to_string(), plataformas.iter().map(|p| p.to_string()).collect::<Vec<_>>());
    tokio::task::spawn_blocking(move || {
        let refs: Vec<&str> = plataformas.iter().map(String::as_str).collect();
        let busca = curl("https://api.exophase.com/public/archive/games?sort=added", Some(("q", &nome)))?;
        // A barreira anti-robô dele é uma página, e não a resposta da busca.
        serde_json::from_slice::<serde_json::Value>(&busca).ok()?;
        let Some((url, _)) = escolher_exophase(&busca, &nome, &refs) else { return Some(Vec::new()) };
        let pagina = curl(&url, None)?;
        Some(ler_conquistas(&String::from_utf8_lossy(&pagina)))
    }).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classicos_tem_metacritic_e_hltb() {
        // Os nomes que `launchbox_fichas::plataforma_do_codigo` dá aos consoles dos Clássicos.
        for codigo in ["NES", "Mega Drive", "Game Boy", "Game Boy Color", "Master System", "Game Gear", "Sega Saturn", "PC Engine", "Atari 2600", "Super Nintendo", "Nintendo 64", "PlayStation"] {
            let plat = crate::launchbox_fichas::plataforma_do_codigo(codigo).unwrap();
            let n = nomes(plat);
            assert!(!n.metacritic.is_empty() && !n.hltb.is_empty(), "{codigo} ({plat}) sem nomes");
        }
    }

    #[test]
    fn horas_de_meia_em_meia() {
        assert_eq!(horas(33840), "9½ h", "9,4 h");
        assert_eq!(horas(36000), "10 h");
        assert_eq!(horas(600), "10 min");
        assert_eq!(horas(0), "");
    }

    #[test]
    fn hltb_escolhe_a_plataforma() {
        let corpo = br#"{"data":[
            {"game_name":"Shadow of the Colossus","profile_platform":"PlayStation 4","comp_main":25920,"comp_plus":34920,"comp_100":100440},
            {"game_name":"Shadow of the Colossus","profile_platform":"PlayStation 2, PlayStation 3","comp_main":33840,"comp_plus":41400,"comp_100":80280},
            {"game_name":"The Ico & Shadow of the Colossus Collection","profile_platform":"PlayStation 3","comp_main":53280}]}"#;
        assert_eq!(escolher_hltb(corpo, "Shadow of the Colossus", &["PlayStation 2"]),
            vec![("História".into(), "9½ h".into()), ("Com extras".into(), "11½ h".into()), ("100%".into(), "22½ h".into())]);
        assert_eq!(escolher_hltb(corpo, "Shadow of the Colossus", &["Dreamcast"])[0].1, "7 h", "sem a plataforma, o de nome igual");
        assert!(escolher_hltb(corpo, "Outro Jogo", &[]).is_empty());
    }

    #[test]
    fn exophase_escolhe_e_le() {
        let busca = br#"{"success":true,"games":{"list":[
            {"title":"God of War II [Subset - Bonus]","platforms":[{"name":"PS2"}],"total_awards":28,"endpoint_awards":"https:\/\/www.exophase.com\/game\/god-of-war-ii-subset-bonus-retro\/achievements\/"},
            {"title":"God of War II","platforms":[{"name":"PS3"}],"total_awards":35,"endpoint_awards":"https:\/\/www.exophase.com\/game\/god-of-war-ii\/trophies\/"},
            {"title":"God of War II","platforms":[{"name":"PS2"}],"total_awards":52,"endpoint_awards":"https:\/\/www.exophase.com\/game\/god-of-war-ii-retro\/achievements\/"}]}}"#;
        assert_eq!(escolher_exophase(busca, "God of War II", &["PS2"]), Some(("https://www.exophase.com/game/god-of-war-ii-retro/achievements/".into(), 52)));
        assert_eq!(escolher_exophase(busca, "God of War II", &["PS3"]).map(|x| x.1), Some(35));
        assert!(escolher_exophase(busca, "God of War II", &["Xbox 360"]).is_none());
        let html = r#"<ul><li class="col-12 locked t0 award visible" data-award-id="1" data-average="53.68"> <img data-tippy-content="x" class="award-image" src="https://m.exophase.com/retro/awards/s/7b8j117.png?4732" /> <div class="text-medium award-title hidden-toggle fw-bolder"> <a href="https://www.exophase.com/achievement/x">Who Else but Kratos?</a> </div> <div class="award-description hidden-toggle"><p>Find the women in Rhodes &amp; more</p></div> </li><li class="nav-item">menu</li></ul>"#;
        let c = ler_conquistas(html);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].0, "Who Else but Kratos?");
        assert_eq!(c[0].1, "Find the women in Rhodes & more");
        assert!(c[0].2.starts_with("https://m.exophase.com/"));
        assert_eq!(c[0].3, 53.68);
        // Classe só `award-description` e um `&gt;` no texto: a frase sai inteira.
        let html = r#"<li class="award" data-average="1.5"><div class="award-title"><a href="x">Mira</a></div><div class="award-description"><p>Acerte mais de 100 &gt; 50 vezes &amp;lt;3</p></div></li>"#;
        assert_eq!(ler_conquistas(html)[0].1, "Acerte mais de 100 > 50 vezes &lt;3");
    }
}

#[cfg(test)]
mod hltb_ao_vivo {
    #[test]
    #[ignore = "rede"]
    fn hltb_responde_mesmo_com_o_tls_do_windows_no_padrao() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let client = reqwest::Client::new();
            let v = super::hltb(&client, "Super Mario World", &["Super Nintendo"]).await;
            println!("tempos {v:?}");
            assert!(!v.is_empty(), "o HowLongToBeat respondeu vazio");
        });
    }
}
