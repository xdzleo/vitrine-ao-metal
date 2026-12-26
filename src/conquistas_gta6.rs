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
use std::time::{Duration, SystemTime};

/// O título do GTA VI no Xbox: `7952987A`, o da configuração do jogo, que é também o
/// `XboxTitleId` do produto da loja (9NL3WWNZLZZN, 2035456122 em decimal) e o fim do SCID
/// (`00000000-0000-0000-0000-00007952987a`). É nele que ficam as conquistas e a presença.
pub const TITULO_XBOX: u64 = 0x7952_987A;
/// O que a configuração do jogo (`MicrosoftGame.Config`) e a pasta de dados dizem.
const TITULO_HEX: &str = "7952987A";
/// A capa da loja da Microsoft (o pôster do produto).
pub(crate) const CAPA: &str = "https://store-images.s-microsoft.com/image/apps.47529.14542422611289128.2df5f2de-8c5b-4180-adca-60031b66133a.38261ecb-5ee5-4e30-8586-070dd6251f17";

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

/// O arquivo de progresso em uso do GTA VI deste alvo (ver `arquivos_de`).
pub fn arquivo_de(alvo: &str) -> Option<PathBuf> {
    arquivos_de(alvo).into_iter().next()
}

/// Os arquivos de progresso do GTA VI deste alvo (o executável do emulador), se é ele, o em
/// uso primeiro. Também quando nenhum existe ainda (o mod ou o VODKA o cria na primeira
/// conquista). Vazio: não é o GTA VI de um emulador.
///
/// TODOS, E NÃO UM: quem trocou o mod antigo pelo novo (ou pelas conquistas do próprio
/// VODKA) tem os dois arquivos, e o vigia ficava no antigo, que ninguém mais escreve.
pub fn arquivos_de(alvo: &str) -> Vec<PathBuf> {
    let Some(pasta) = Path::new(alvo).parent() else { return Vec::new() };
    let launcher = do_launcher();
    let dados = launcher
        .as_ref()
        .filter(|(jogo, _)| mesma_pasta(jogo, pasta))
        .and_then(|(_, d)| d.clone());
    if !e_gta6(pasta) {
        return Vec::new();
    }
    let lista = em_uso_primeiro(candidatos(pasta, dados.as_deref()));
    // Sem arquivo ainda: só com quem os escreve na pasta (o jogo da loja não tem nenhum).
    let tem_quem = || pasta.join("mods").join("local_achievements.dll").is_file() || pasta.join("vodka.exe").is_file();
    if lista[0].is_file() || tem_quem() { lista } else { Vec::new() }
}

/// O escrito por último na frente; os que não existem, no fim e na ordem em que vieram.
fn em_uso_primeiro(mut lista: Vec<PathBuf>) -> Vec<PathBuf> {
    lista.sort_by_key(|p| std::cmp::Reverse(data_de(p)));
    lista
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

/// O que só o Xbox tem de cada conquista, pelo número dela: a imagem e quantos por cento dos
/// jogadores já a têm.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DoXbox { pub imagem: String, pub raridade: Option<f32> }

/// A parte do Xbox, guardada por uma semana. Sem conta ou sem rede, a guardada (mesmo velha).
/// Bloqueia: só fora da linha da tela.
pub fn do_xbox() -> BTreeMap<u32, DoXbox> {
    do_xbox_em(&crate::emulators::directory().join("conquistas-dados").join("xbox-gta6.json"), || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        rt.block_on(async { tokio::time::timeout(Duration::from_secs(60), crate::xbox::lista_da_conta(TITULO_XBOX)).await.ok()? })
    })
}

fn do_xbox_em(arquivo: &Path, buscar: impl FnOnce() -> Option<Vec<crate::xbox::Achievement>>) -> BTreeMap<u32, DoXbox> {
    let guardado: BTreeMap<u32, DoXbox> = std::fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let novo = data_de(arquivo).and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|i| i < Duration::from_secs(7 * 24 * 3600));
    if novo && !guardado.is_empty() { return guardado; }
    let Some(lista) = buscar() else { return guardado };
    let mut mapa: BTreeMap<u32, DoXbox> = lista.into_iter().filter(|a| a.icon_url.starts_with("http"))
        .filter_map(|a| Some((a.id.parse().ok()?, DoXbox { imagem: a.icon_url, raridade: a.raridade }))).collect();
    if mapa.is_empty() { return guardado; }
    /* A ÚLTIMA (a de ter todas) é a 1000 no Xbox e a 55 na lista do mod. Sobrando uma só de cada
     * lado, uma é a outra; com mais, não se sabe, e ficam sem. */
    let nossas = self::lista();
    let sem: Vec<u32> = nossas.keys().copied().filter(|n| !mapa.contains_key(n)).collect();
    let sobra: Vec<u32> = mapa.keys().copied().filter(|n| !nossas.contains_key(n)).collect();
    if let ([falta], [outra]) = (&sem[..], &sobra[..]) {
        if let Some(x) = mapa.remove(outra) { mapa.insert(*falta, x); }
    }
    if let Some(p) = arquivo.parent() { let _ = std::fs::create_dir_all(p); }
    let _ = std::fs::write(arquivo, serde_json::to_vec(&mapa).unwrap_or_default());
    mapa
}

/// Todas, na ordem dos números, com a hora das obtidas (0: não se sabe).
pub fn com_hora(arquivo: &Path) -> Vec<(u32, Entrada, Option<u64>)> {
    let prog = progresso(&ler(arquivo).unwrap_or_default());
    lista().into_iter().map(|(id, e)| (id, e, prog.get(&id).filter(|(pct, _)| *pct >= 100).map(|(_, q)| *q))).collect()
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
                unlocked_on: if obtida && quando > 0 { crate::perfil::dia_br(quando) } else { String::new() },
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

/// Um arquivo de progresso vigiado.
struct Vigiado {
    arquivo: PathBuf,
    carimbo: Option<SystemTime>,
    /// O que já estava nele foi lido. Um arquivo que existia e não pôde ser lido na abertura
    /// ainda não tem linha de base.
    lido: bool,
}

/// Os arquivos de progresso enquanto o jogo roda, e o que já foi visto obtido em qualquer um.
struct Vigia {
    arquivos: Vec<Vigiado>,
    vistas: std::collections::BTreeSet<u32>,
}

fn data_de(arquivo: &Path) -> Option<SystemTime> {
    arquivo.metadata().and_then(|m| m.modified()).ok()
}

/// A leitura que vale como linha de base: duas iguais, com a mesma data, com um intervalo no
/// meio (como `conquistas_extra::ler_estavel`). O ARQUIVO PEGO NO MEIO DA GRAVAÇÃO é texto
/// válido a que só faltam linhas: como linha de base, as conquistas antigas que faltavam
/// saíam como novas, na tela e no Xbox, que não tem desfazer.
fn ler_estavel(arquivo: &Path) -> Option<(Option<SystemTime>, String)> {
    let antes = data_de(arquivo);
    let primeira = ler(arquivo).filter(|t| !t.trim().is_empty())?;
    std::thread::sleep(Duration::from_millis(120));
    let segunda = ler(arquivo)?;
    (antes.is_some() && antes == data_de(arquivo) && primeira == segunda).then_some((antes, segunda))
}

impl Vigia {
    /// O que já estava obtido ao abrir é a linha de base (não avisa de novo).
    fn abrir(arquivos: Vec<PathBuf>) -> Self {
        let mut v = Self { arquivos: Vec::new(), vistas: Default::default() };
        for arquivo in arquivos {
            // Arquivo que ainda não existe: tudo que aparecer nele é novo.
            let mut um = Vigiado { lido: !arquivo.exists(), arquivo, carimbo: None };
            v.linha_de_base(&mut um);
            v.arquivos.push(um);
        }
        v
    }

    fn linha_de_base(&mut self, um: &mut Vigiado) {
        if um.lido {
            return;
        }
        let Some((carimbo, texto)) = ler_estavel(&um.arquivo) else { return };
        self.vistas.extend(obtidas(&texto));
        (um.carimbo, um.lido) = (carimbo, true);
    }

    /// As que chegaram a 100% desde a última volta, e se o mod já avisa por conta própria.
    fn volta(&mut self) -> Vec<(u32, bool)> {
        let mut novas = Vec::new();
        let mut arquivos = std::mem::take(&mut self.arquivos);
        for um in &mut arquivos {
            if !um.lido {
                self.linha_de_base(um);
                continue;
            }
            // A data ANTES da leitura: o que for escrito depois dela muda a data, e é lido na próxima.
            let agora = data_de(&um.arquivo);
            if agora.is_none() || agora == um.carimbo {
                continue;
            }
            let Some(texto) = ler(&um.arquivo) else { continue };
            um.carimbo = agora;
            let silencioso = mod_avisa(&texto);
            novas.extend(obtidas(&texto).into_iter().filter(|id| self.vistas.insert(*id)).map(|id| (id, silencioso)));
        }
        self.arquivos = arquivos;
        novas
    }
}

/// O vigia: lê o progresso a cada 1,5 s e avisa a que chegou a 100% depois da abertura.
/// Quando o mod mostra o próprio aviso, o do Tungsten vem com `silencioso` (só para o
/// registro e o celular), para não aparecer dois por cima do jogo.
pub fn vigiar(arquivos: Vec<PathBuf>) -> (mpsc::Receiver<(Earned, bool)>, Arc<AtomicBool>) {
    let (tx, rx) = mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let sair = parar.clone();
    let _ = std::thread::Builder::new().name("vitrine-conquistas-gta6".into()).spawn(move || {
        let lista = lista();
        let mut vigia = Vigia::abrir(arquivos);
        while !sair.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1500));
            for (id, silencioso) in vigia.volta() {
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
    fn imagens_do_xbox_pelo_numero_e_guardadas() {
        let dir = std::env::temp_dir().join(format!("tungsten-gta6-xbox-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let arq = dir.join("x.json");
        let a = |id: &str, icon_url: &str| crate::xbox::Achievement { id: id.into(), icon_url: icon_url.into(), raridade: Some(12.5), ..Default::default() };
        assert!(do_xbox_em(&arq, || None).is_empty(), "sem conta, nada");
        let m = do_xbox_em(&arq, || Some(vec![a("7", "https://x/7.png"), a("8", ""), a("nove", "https://x/9.png")]));
        assert_eq!(m, BTreeMap::from([(7, DoXbox { imagem: "https://x/7.png".into(), raridade: Some(12.5) })]));
        assert_eq!(do_xbox_em(&arq, || panic!("a guardada é desta semana")), m);
        let _ = std::fs::remove_file(&arq);
        let nossas = lista();
        let (ultima, resto) = (*nossas.keys().last().unwrap(), nossas.len() - 1);
        let m = do_xbox_em(&arq, || Some(nossas.keys().take(resto).chain([&1000]).map(|n| a(&n.to_string(), &format!("https://x/{n}"))).collect()));
        assert_eq!((m.len(), m[&ultima].imagem.as_str()), (nossas.len(), "https://x/1000"), "a última tem outro número no Xbox");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lista_pelo_numero_sem_progresso_na_descricao() {
        let arq = std::env::temp_dir().join(format!("tungsten-gta6-hora-{}.txt", std::process::id()));
        let ids: Vec<u32> = lista().into_keys().take(2).collect();
        std::fs::write(&arq, format!("# id pct hora\n{} 100 1700000000\n{} 4 0\n", ids[0], ids[1])).unwrap();
        let l = com_hora(&arq);
        assert_eq!((l.len(), l[0].0, l[0].2, l[1].2), (lista().len(), ids[0], Some(1_700_000_000), None));
        assert_eq!(l[1].1, lista()[&ids[1]]);
        let _ = std::fs::remove_file(&arq);
    }

    /// Ao vivo, só lê: quantas das conquistas têm a imagem no Xbox.
    #[test]
    #[ignore = "usa a conta do Xbox guardada; só lê"]
    fn imagens_do_xbox_de_verdade() {
        let m = do_xbox();
        eprintln!("{} de {} com imagem; sem: {:?}", m.len(), lista().len(), lista().keys().filter(|k| !m.contains_key(k)).collect::<Vec<_>>());
        eprintln!("{:?}", m.iter().next());
        assert!(!m.is_empty());
    }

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

    /// O que já estava obtido nunca sai como novo, nem de um arquivo que não deu para ler na
    /// abertura, nem do que o mod novo copia do antigo.
    #[test]
    fn so_a_que_chega_depois_da_abertura_avisa() {
        let dir = std::env::temp_dir().join(format!("vitrine-gta6-vigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (velho, novo, meio) = (dir.join("velho.txt"), dir.join("novo.txt"), dir.join("meio.txt"));
        let escrever = |p: &Path, t: &str, s: u64| {
            std::fs::write(p, t).unwrap();
            let f = std::fs::File::options().write(true).open(p).unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + s)).unwrap();
        };
        escrever(&velho, "1 100 5\n2 50 0\n", 1);
        escrever(&meio, "", 1); // truncado: a gravação ainda não terminou
        let mut v = Vigia::abrir(vec![velho.clone(), novo.clone(), meio.clone()]);
        assert!(v.volta().is_empty());
        escrever(&meio, "7 100 1\n8 100 1\n", 2);
        assert!(v.volta().is_empty(), "o que o arquivo truncado tinha é antigo");
        escrever(&novo, "1 100 5\n3 100 9\n", 3);
        assert_eq!(v.volta(), vec![(3, false)], "a 1 veio copiada do antigo");
        escrever(&velho, "1 100 5\n2 100 9\n", 4);
        assert_eq!(v.volta(), vec![(2, false)]);
        escrever(&meio, "7 100 1\n8 100 1\n9 100 1\n", 5);
        assert_eq!(v.volta(), vec![(9, false)]);
        assert!(v.volta().is_empty());
        let falta = dir.join("nao-existe.txt");
        assert_eq!(em_uso_primeiro(vec![falta.clone(), velho.clone(), meio.clone()]), vec![meio, velho, falta]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn o_aviso_do_mod() {
        assert!(mod_avisa(ARQUIVO));
        assert!(!mod_avisa(&ARQUIVO.replace("popup = on", "popup = off")));
        assert!(!mod_avisa("1 100 0\n"), "o VODKA sem o mod: só o Matrix avisa");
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
