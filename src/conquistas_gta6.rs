//! As conquistas do GTA VI nos emuladores de PC (VODKA, Kelvaroq, Jax, LarpCity...).
//!
//! O jogo é o do Xbox Series (configuração `7952987A`), e a cada progresso ele tenta mandar a
//! atualização para `achievements.xboxlive.com`. O mod Local Achievements (Kindeeer,
//! github.com/Kindeeer/local-achievements, GPL-3.0) lê essa atualização antes de ela
//! falhar e guarda, por número, a porcentagem e a hora de cada conquista. OS NÚMEROS SÃO
//! OS DO PRÓPRIO XBOX: não há nome para casar, e por isso não há como casar errado.
//!
//! Onde fica o progresso (o primeiro que existir):
//! - o mod 3.x/4.x: `<pasta do jogo>\mods\Local-interactives\local_achievements.txt`,
//!   um arquivo de partes (`[[achievements.txt]]`, `[[achievements.ini]]`, ...);
//! - o mod 2.x: `<pasta do jogo>\mods\local-achievements\achievements.txt`;
//! - o VODKA com as conquistas embutidas: `<dados>\7952987A\achievements.txt`, ao lado do
//!   `settings.ini` do título.
//!
//! Cada linha do progresso: `<número> <porcentagem> <obtida em, segundos Unix>`, depois de
//! um comentário `#`. 100 é obtida.
//!
//! Os nomes, descrições e pontos (`conquistas_gta6/*.txt`) são as listas do mesmo mod,
//! tiradas das listagens públicas; o formato é o dele.
//!
//! O Tungsten avisa na tela, mostra a lista no menu rápido, põe nas recentes do celular e
//! LEVA PARA A CONTA DO XBOX pelo número (`xbox::Command::SyncIds` e a ponte de cada
//! uma), no título da loja `TITULO_XBOX`. As conquistas dele são das que o próprio jogo
//! destranca (não por eventos): vão direto, como as de um jogo de PC do Xbox.
use crate::achievement_watch::Earned;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// O título do GTA VI no Xbox: `7952987A`, o da configuração do jogo, que é também o
/// `XboxTitleId` do produto da loja (9NL3WWNZLZZN, 2035456122 em decimal) e o fim do SCID
/// (`00000000-0000-0000-0000-00007952987a`). É nele que ficam as conquistas e a presença.
pub const TITULO_XBOX: u64 = 0x7952_987A;
/// O que a configuração do jogo (`MicrosoftGame.Config`) e a pasta de dados dizem.
const TITULO_HEX: &str = "7952987A";
/// A capa da loja da Microsoft (o pôster do produto).
const CAPA: &str = "https://store-images.s-microsoft.com/image/apps.47529.14542422611289128.2df5f2de-8c5b-4180-adca-60031b66133a.38261ecb-5ee5-4e30-8586-070dd6251f17";

const LISTA_PT: &str = include_str!("conquistas_gta6/pt.txt");
const LISTA_EN: &str = include_str!("conquistas_gta6/en.txt");

/// Uma conquista da lista: nome, descrição, pontos e se é secreta.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrada {
    pub nome: String,
    pub descricao: String,
    pub pontos: u32,
    pub secreta: bool,
}

/// A lista no formato do mod: `<número>=<nome> | <descrição> | <pontos> | /<meta> | secret`.
fn lista_de(texto: &str) -> BTreeMap<u32, Entrada> {
    texto
        .trim_start_matches('\u{FEFF}')
        .lines()
        .filter_map(|linha| {
            let t = linha.trim();
            if t.starts_with(['#', ';']) {
                return None;
            }
            let (id, resto) = t.split_once('=')?;
            let id = id.trim().parse().ok()?;
            let mut campos = resto.split('|').map(str::trim);
            let mut e = Entrada {
                nome: campos.next().unwrap_or("").to_owned(),
                descricao: campos.next().unwrap_or("").to_owned(),
                ..Default::default()
            };
            for c in campos {
                if c.starts_with('/') {
                    continue;
                } else if let Ok(p) = c.parse() {
                    e.pontos = p;
                } else if matches!(c.to_lowercase().as_str(), "secret" | "hidden") {
                    e.secreta = true;
                }
            }
            (!e.nome.is_empty()).then_some((id, e))
        })
        .collect()
}

/// A lista em português; o que faltar nela, em inglês.
pub fn lista() -> BTreeMap<u32, Entrada> {
    let mut l = lista_de(LISTA_EN);
    l.extend(lista_de(LISTA_PT));
    l
}

/// A parte `nome` de um arquivo de partes (`[[nome]]` até a próxima). Sem partes no
/// arquivo, ele todo é a parte (o `achievements.txt` solto).
fn parte<'a>(texto: &'a str, nome: &str) -> Option<&'a str> {
    let cabeca = format!("[[{nome}]]");
    if !texto.lines().any(|l| l.trim().starts_with("[[")) {
        return Some(texto);
    }
    let inicio = texto.find(&cabeca)? + cabeca.len();
    let resto = &texto[inicio..];
    let fim = resto.find("\n[[").map_or(resto.len(), |i| i + 1);
    Some(&resto[..fim])
}

/// O progresso: número → (porcentagem, obtida em). Linhas tortas ficam de fora.
pub fn progresso(texto: &str) -> BTreeMap<u32, (u8, u64)> {
    let Some(p) = parte(texto, "achievements.txt") else { return BTreeMap::new() };
    p.lines()
        .filter_map(|linha| {
            let t = linha.trim();
            if t.is_empty() || t.starts_with(['#', ';']) {
                return None;
            }
            let mut c = t.split_whitespace();
            let id = c.next()?.parse().ok()?;
            let pct: u8 = c.next()?.parse::<u32>().ok()?.min(100) as u8;
            let quando = c.next().and_then(|q| q.parse().ok()).unwrap_or(0);
            Some((id, (pct, quando)))
        })
        .collect()
}

/// As obtidas (100%).
pub fn obtidas(texto: &str) -> std::collections::BTreeSet<u32> {
    progresso(texto).into_iter().filter(|(_, (p, _))| *p >= 100).map(|(id, _)| id).collect()
}

/// O mod mostra o próprio aviso? (`popup` na parte `[[achievements.ini]]`; ligado de
/// fábrica). Ligado, o Tungsten não põe um segundo aviso por cima do jogo.
pub fn mod_avisa(texto: &str) -> bool {
    let Some(ini) = parte(texto, "achievements.ini").filter(|_| texto.contains("[[achievements.ini]]")) else {
        return false;
    };
    !ini.lines().any(|l| {
        let mut kv = l.splitn(2, '=');
        kv.next().is_some_and(|k| k.trim().eq_ignore_ascii_case("popup"))
            && kv.next().is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// A pasta é a de um GTA VI do Xbox (o `MicrosoftGame.Config` diz o título)?
fn e_gta6(pasta: &Path) -> bool {
    crate::update_store::read_bounded(&pasta.join("MicrosoftGame.Config"), 1024 * 1024)
        .is_ok_and(|b| String::from_utf8_lossy(&b).to_ascii_uppercase().contains(TITULO_HEX))
}

/// O produto do GTA VI na loja da Microsoft (a ficha: descrição, capturas, trailers).
pub const PRODUTO_LOJA: &str = "9NL3WWNZLZZN";

/// A entrada da Biblioteca é o GTA VI do VODKA? Só texto (vale para cada quadro): o nome que
/// `jogo_instalado` dá e o executável do VODKA.
pub fn e_entrada_gta6(nome: &str, alvo: &str) -> bool {
    let exe = alvo.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    nome == "Grand Theft Auto VI" && (exe == "vodka-launcher.exe" || exe == "vodka.exe")
}

/// O alvo (um executável) está na pasta de um GTA VI?
pub fn e_alvo_gta6(alvo: &str) -> bool {
    Path::new(alvo).parent().is_some_and(e_gta6)
}

/// O GTA VI instalado com o VODKA, para a biblioteca: a pasta do launcher dele, conferida
/// pela configuração do jogo. Abre pelo launcher (é nele que ficam a placa de vídeo, o
/// DLSS, o perfil...), e o Tungsten segue até o jogo aparecer, como em todo launcher.
pub fn jogo_instalado() -> Option<crate::installed::Game> {
    let (pasta, _) = do_launcher()?;
    if !e_gta6(&pasta) {
        return None;
    }
    let alvo = ["vodka-launcher.exe", "vodka.exe"].iter().map(|n| pasta.join(n)).find(|p| p.is_file())?;
    Some(crate::installed::Game {
        name: "Grand Theft Auto VI".into(),
        app_id: 0,
        target: alvo.to_string_lossy().into_owned(),
        cover_url: CAPA.into(),
        store: crate::installed::Store::Vitrine,
        install_dir: pasta,
    })
}

/// Os números das obtidas no arquivo, para levar ao Xbox o que já estava lá.
pub fn numeros_obtidos(arquivo: &Path) -> Vec<String> {
    ler(arquivo).map(|t| obtidas(&t).into_iter().map(|id| id.to_string()).collect()).unwrap_or_default()
}

/// As pastas do VODKA segundo o launcher dele: (jogo, dados).
pub fn do_launcher() -> Option<(PathBuf, Option<PathBuf>)> {
    let cfg = std::env::var_os("APPDATA").map(PathBuf::from)?.join("app.skuza.vodka").join("launcher-config.json");
    let v: serde_json::Value = serde_json::from_slice(&crate::update_store::read_bounded(&cfg, 1024 * 1024).ok()?).ok()?;
    let jogo = v["paths"]["gameDir"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from)?;
    let dados = v["paths"]["dataDir"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from);
    Some((jogo, dados))
}

/// Os arquivos de progresso possíveis de um jogo nesta pasta, do mais novo formato ao
/// mais velho.
fn candidatos(pasta: &Path, dados: Option<&Path>) -> Vec<PathBuf> {
    let dados = dados.map(Path::to_path_buf).unwrap_or_else(|| pasta.join("data"));
    vec![
        pasta.join("mods").join("Local-interactives").join("local_achievements.txt"),
        pasta.join("mods").join("local-achievements").join("achievements.txt"),
        dados.join(TITULO_HEX).join("achievements.txt"),
    ]
}

/// O arquivo de progresso do GTA VI deste alvo (o executável do emulador), se é ele.
/// Também quando o arquivo ainda não existe (o mod o cria na primeira conquista): aí
/// vale o caminho do mod.
pub fn arquivo_de(alvo: &str) -> Option<PathBuf> {
    let exe = Path::new(alvo);
    let pasta = exe.parent()?;
    let launcher = do_launcher();
    let dados = launcher
        .as_ref()
        .filter(|(jogo, _)| mesma_pasta(jogo, pasta))
        .and_then(|(_, d)| d.clone());
    if !e_gta6(pasta) {
        return None;
    }
    let lista = candidatos(pasta, dados.as_deref());
    lista.iter().find(|p| p.is_file()).cloned().or_else(|| {
        // Sem arquivo ainda: o do mod, se o mod está na pasta.
        pasta.join("mods").join("local_achievements.dll").is_file().then(|| lista[0].clone())
    })
}

fn mesma_pasta(a: &Path, b: &Path) -> bool {
    let limpo = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    limpo(a) == limpo(b)
}

fn ler(arquivo: &Path) -> Option<String> {
    crate::update_store::read_bounded(arquivo, 16 * 1024 * 1024).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// O aviso de uma conquista obtida, pelo número.
pub fn aviso(id: u32, lista: &BTreeMap<u32, Entrada>) -> Earned {
    let e = lista.get(&id).cloned().unwrap_or_default();
    Earned {
        key: format!("gta6:{id}"),
        title: if e.nome.is_empty() { format!("Conquista {id}") } else { e.nome },
        description: e.descricao,
        icon_url: String::new(),
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: false,
        gamerscore: e.pontos,
    }
}

/// A lista do menu rápido: todas, com as obtidas na frente.
pub fn linhas(arquivo: &Path) -> Vec<crate::layout::AchievementRow> {
    let texto = ler(arquivo).unwrap_or_default();
    let prog = progresso(&texto);
    let mut out: Vec<crate::layout::AchievementRow> = lista()
        .into_iter()
        .map(|(id, e)| {
            let (pct, quando) = prog.get(&id).copied().unwrap_or((0, 0));
            let obtida = pct >= 100;
            crate::layout::AchievementRow {
                name: e.nome,
                description: if !obtida && pct > 0 { format!("{} ({pct}%)", e.descricao) } else { e.descricao },
                unlocked: obtida,
                unlocked_on: if obtida && quando > 0 { data(quando) } else { String::new() },
                gamerscore: e.pontos,
                secret: e.secreta && !obtida,
                icon: -1,
                ..Default::default()
            }
        })
        .collect();
    out.sort_by_key(|l| !l.unlocked);
    out
}

/// "dd/mm/aaaa" de segundos Unix (UTC).
fn data(segundos: u64) -> String {
    let dias = (segundos / 86_400) as i64;
    // Dias desde 1970-01-01 → data civil (Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}/{m:02}/{y}")
}

/// O vigia: lê o progresso a cada 1,5 s e avisa a que chegou a 100% depois da abertura.
/// O que já estava obtido ao abrir é a linha de base (não avisa de novo). Quando o mod
/// mostra o próprio aviso, o do Tungsten vem com `silencioso` (só para o registro e o
/// celular), para não aparecer dois por cima do jogo.
pub fn vigiar(arquivo: PathBuf) -> (mpsc::Receiver<(Earned, bool)>, Arc<AtomicBool>) {
    let (tx, rx) = mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let sair = parar.clone();
    let _ = std::thread::Builder::new().name("vitrine-conquistas-gta6".into()).spawn(move || {
        let lista = lista();
        let mut base: Option<std::collections::BTreeSet<u32>> = ler(&arquivo).map(|t| obtidas(&t));
        // Arquivo que ainda não existe: tudo que aparecer nele é novo.
        if base.is_none() && !arquivo.exists() {
            base = Some(Default::default());
        }
        let mut carimbo = arquivo.metadata().and_then(|m| m.modified()).ok();
        while !sair.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1500));
            let agora = arquivo.metadata().and_then(|m| m.modified()).ok();
            if agora == carimbo && base.is_some() {
                continue;
            }
            let Some(texto) = ler(&arquivo) else { continue };
            carimbo = agora;
            let ja = obtidas(&texto);
            let Some(antes) = base.as_mut() else {
                // Sem linha de base (não deu para ler na abertura): esta leitura é ela.
                base = Some(ja);
                continue;
            };
            let silencioso = mod_avisa(&texto);
            for id in ja.difference(antes).copied().collect::<Vec<_>>() {
                antes.insert(id);
                if tx.send((aviso(id, &lista), silencioso)).is_err() {
                    return;
                }
                crate::wake::notify();
            }
        }
    });
    (rx, parar)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARQUIVO: &str = "; Local Achievements\n\n[[achievements.ini]]\nlanguage = auto\npopup = on\n\n[[achievements.txt]]\n# VODKA achievement progress, kept on this PC only: <id>\t<percent>\t<unlocked at, Unix seconds>\n1\t100\t1797754108\n13\t7\t0\n34\t40\t0\n\n[[tally.txt]]\n1\t2\t3\n";

    #[test]
    fn le_o_progresso_do_arquivo_de_partes() {
        let p = progresso(ARQUIVO);
        assert_eq!(p.get(&1), Some(&(100, 1797754108)));
        assert_eq!(p.get(&13), Some(&(7, 0)));
        assert_eq!(p.len(), 3, "a parte tally.txt não entra");
        assert_eq!(obtidas(ARQUIVO).into_iter().collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn le_o_achievements_txt_solto_do_vodka() {
        let solto = "# progress\n1 100 1797754108\n2 55 0\n";
        assert_eq!(obtidas(solto).len(), 1);
        assert_eq!(progresso(solto).get(&2), Some(&(55, 0)));
    }

    #[test]
    fn o_aviso_do_mod() {
        assert!(mod_avisa(ARQUIVO));
        assert!(!mod_avisa(&ARQUIVO.replace("popup = on", "popup = off")));
        assert!(!mod_avisa("1 100 0\n"), "o VODKA sem o mod: só o Tungsten avisa");
    }

    #[test]
    fn a_lista_em_portugues_com_pontos() {
        let l = lista();
        assert!(l.len() >= 50, "{} conquistas", l.len());
        let um = l.get(&1).unwrap();
        assert_eq!(um.nome, "Vivendo no Paraíso");
        assert_eq!(um.pontos, 5);
        assert!(um.secreta);
        let e = aviso(1, &l);
        assert_eq!((e.key.as_str(), e.gamerscore), ("gta6:1", 5));
        assert!(e.xbox_title.is_none(), "o título e a conta entram no main, com a conta conectada");
        assert_eq!(TITULO_XBOX, 2_035_456_122, "o XboxTitleId da loja");
    }

    #[test]
    fn data_em_dia_mes_ano() {
        assert_eq!(data(1797754108), "20/12/2026");
        assert_eq!(data(0), "01/01/1970");
    }

    /// Com o GTA VI desta máquina: `-- --ignored gta6_desta_maquina --nocapture`.
    #[test]
    #[ignore]
    fn gta6_desta_maquina() {
        let (jogo, _) = do_launcher().expect("sem o launcher do VODKA");
        let alvo = jogo.join("vodka.exe");
        let arquivo = arquivo_de(&alvo.to_string_lossy()).expect("não achei o progresso");
        println!("{}", arquivo.display());
        let g = jogo_instalado().expect("o GTA VI não entrou na biblioteca");
        println!("biblioteca: {} · {} · {}", g.name, g.target, g.cover_url);
        println!("já obtidas para levar ao Xbox: {:?}", numeros_obtidos(&arquivo));
        for l in linhas(&arquivo).iter().take(12) {
            println!("{} {} · {} · {} G {}", if l.unlocked { "✔" } else { " " }, l.name, l.description, l.gamerscore, l.unlocked_on);
        }
    }
}
