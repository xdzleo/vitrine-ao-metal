//! A conta Steam pela web, a biblioteca comprada e o download pelo cliente Steam —
//! o mesmo desenho do Hydra-xbox-steam (`src/main/services/steam-account`).
//!
//! O LOGIN acontece na PÁGINA REAL da Valve, num Chrome com perfil próprio da Vitrine
//! (`vitrine.exe --login-steam`). A Vitrine nunca vê senha nem Steam Guard: depois do
//! login, ela lê o `webapi_token` que a própria página expõe em
//! `#application_config` (o mecanismo do Playnite). O token dura poucas horas, o
//! cookie do perfil dura muito mais: quando o token vence, `--login-steam --silencioso`
//! abre a mesma página sem janela e lê um token novo.
//!
//! A BIBLIOTECA vem de `IPlayerService/GetOwnedGames` e, junto, dos jogos da família
//! (`IFamilyGroupsService`), e fica em cache no disco para aparecer já na abertura.
//!
//! O DOWNLOAD é do cliente Steam: os bytes vêm dos CDNs da Valve, cifrados por depot,
//! e só o cliente autenticado sabe montá-los. O auxiliar `steam_achievements` chama
//! `IClientAppManager::InstallApp` (o botão "Instalar" da Steam, sem abrir a janela
//! dela) e lê o progresso por byte de `GetUpdateInfo`. Se o auxiliar falhar, cai no
//! `steam://install/<appid>`, que sempre funciona, só que abrindo o diálogo.
//! Pausar, retomar e cancelar vão pelo mesmo auxiliar, um jogo de cada vez (`cumprir`).
use std::collections::HashMap;
use std::io::BufRead;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::{atomic::{AtomicU64, Ordering}, mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const PREFIXO: &str = "steam-loja:";
/// A tela de downloads do cliente Steam: a saída quando ela não aceita o pedido por aqui.
pub const DOWNLOADS: &str = "steam://open/downloads";
const LOGIN_URL: &str = "https://store.steampowered.com/login/?redir=explore%2F";
const EXPLORE_URL: &str = "https://store.steampowered.com/explore/";

/// Um jogo da conta Steam.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Jogo {
    pub appid: u32,
    pub titulo: String,
    /// Veio da família (Family Sharing), e não de compra própria.
    #[serde(default)]
    pub familia: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Andamento {
    pub pct: f32,
    pub etapa: String,
    pub bytes_por_segundo: u64,
    pub pausado: bool,
    /// Pedido e ainda sem andar: a Steam baixa outro jogo, ou espera o jogo aberto fechar.
    pub na_fila: bool,
    /// Bytes que ainda vêm; com a velocidade, dá o tempo.
    pub restam: u64,
    /// `Some(Ok)` instalado; `Some(Err)`; `None` andando.
    pub fim: Option<Result<(), String>>,
    /// O nome que o `appmanifest` dá. Só o download achado na Steam (ver `vigiar`) o
    /// traz: o jogo pode nem estar na biblioteca da conta que a Vitrine conhece.
    pub nome: String,
    /// O jogo já estava instalado: é uma atualização, e a linha some quando termina.
    pub atualizacao: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    /// O nome da conta (ou o SteamID). `None` sem login.
    pub conta: Option<String>,
    pub ocupado: bool,
    pub aviso: String,
    pub jogos: Vec<Jogo>,
    pub downloads: HashMap<u32, Andamento>,
}

pub enum Comando {
    /// Abre a sessão guardada e a biblioteca em cache, e atualiza por trás.
    Estado,
    Entrar,
    Biblioteca,
    Baixar(u32),
    Esquecer(u32),
    /// `true` pausa, `false` retoma.
    Pausar(u32, bool),
    /// Desiste do download novo (a Steam apaga o que veio) ou tira da fila a atualização de um
    /// jogo instalado. O jogo instalado nunca é apagado.
    Cancelar(u32),
}

pub struct Servico {
    comandos: mpsc::Sender<Comando>,
    /// As ordens que não podem esperar atrás de um login ou da biblioteca sendo lida.
    ordens: mpsc::Sender<Comando>,
    retrato: Arc<Mutex<(u64, Retrato)>>,
}

impl Servico {
    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let compartilhado = retrato.clone();
        let _ = std::thread::Builder::new().name("vitrine-steam-loja".into()).spawn(move || laco(entrada, compartilhado));
        let compartilhado = retrato.clone();
        let _ = std::thread::Builder::new().name("vitrine-steam-vigia".into()).spawn(move || vigiar(compartilhado));
        let (ordens, entrada) = mpsc::channel::<Comando>();
        let compartilhado = retrato.clone();
        let _ = std::thread::Builder::new().name("vitrine-steam-ordens".into()).spawn(move || {
            for ordem in entrada { cumprir(ordem, &compartilhado); }
        });
        let servico = Self { comandos, ordens, retrato };
        servico.send(Comando::Estado);
        servico
    }

    pub fn send(&self, comando: Comando) {
        let fila = if matches!(comando, Comando::Pausar(..) | Comando::Cancelar(_)) { &self.ordens } else { &self.comandos };
        let _ = fila.send(comando);
    }

    pub fn poll(&self, visto: &mut u64) -> Option<Retrato> {
        let r = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        if r.0 == *visto {
            return None;
        }
        *visto = r.0;
        Some(r.1.clone())
    }
}

type Compartilhado = Arc<Mutex<(u64, Retrato)>>;

fn publicar(r: &Compartilhado, muda: impl FnOnce(&mut Retrato)) {
    let mut g = r.lock().unwrap_or_else(|e| e.into_inner());
    muda(&mut g.1);
    g.0 += 1;
    drop(g);
    crate::wake::notify();
}

fn raiz() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine")
}

/// O token e o SteamID, cifrados pelo DPAPI do usuário.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Sessao {
    steamid: String,
    token: String,
    /// Os cookies da Valve com que a página entrou. A renovação silenciosa os põe de
    /// volta antes de abrir a loja (ver `login_cdp`).
    #[serde(default)]
    cookies: Vec<serde_json::Value>,
}

fn ler_sessao() -> Option<Sessao> {
    let texto = crate::secrets::load(&raiz().join("steam-sessao.bin")).ok()?;
    serde_json::from_str(&texto).ok()
}

fn salvar_sessao(s: &Sessao) -> Result<(), String> {
    let json = serde_json::to_string(s).map_err(|e| e.to_string())?;
    crate::secrets::save_account(&raiz().join("steam-sessao.bin"), &json).map_err(|e| e.to_string())
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Cache {
    conta: String,
    jogos: Vec<Jogo>,
}

fn ler_cache() -> Option<Cache> {
    serde_json::from_slice(&std::fs::read(raiz().join("steam-jogos.json")).ok()?).ok()
}

fn salvar_cache(c: &Cache) {
    if let Ok(json) = serde_json::to_vec(c) {
        let _ = std::fs::create_dir_all(raiz());
        let _ = std::fs::write(raiz().join("steam-jogos.json"), json);
    }
}

fn laco(entrada: mpsc::Receiver<Comando>, r: Compartilhado) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let mut sessao = ler_sessao();
    for pedido in entrada {
        match pedido {
            Comando::Estado => {
                if let Some(c) = ler_cache().filter(|_| sessao.is_some()) {
                    publicar(&r, |x| {
                        x.conta = Some(c.conta.clone()).filter(|c| !c.is_empty());
                        x.jogos = c.jogos.clone();
                    });
                }
                if sessao.is_some() {
                    biblioteca(&rt, &mut sessao, &r);
                }
            }
            Comando::Entrar => {
                publicar(&r, |x| { x.ocupado = true; x.aviso = "entre na sua conta Steam na janela que abriu".into(); });
                let ok = login(false);
                sessao = ler_sessao();
                publicar(&r, |x| {
                    x.ocupado = false;
                    x.aviso = if ok && sessao.is_some() { String::new() } else { "o login da Steam não terminou".into() };
                });
                if ok && sessao.is_some() {
                    biblioteca(&rt, &mut sessao, &r);
                }
            }
            Comando::Biblioteca => biblioteca(&rt, &mut sessao, &r),
            Comando::Baixar(appid) => {
                dispensados().remove(&appid);
                let r = r.clone();
                let _ = std::thread::Builder::new().name("vitrine-steam-download".into()).spawn(move || baixar(appid, &r));
            }
            Comando::Esquecer(appid) => {
                // Tirado da tela com o download ainda na Steam: a vigia não o traz de volta. O que
                // já ficou pronto não entra na conta: ela o anunciaria outra vez.
                let mut pronto = false;
                publicar(&r, |x| pronto = x.downloads.remove(&appid).is_some_and(|a| a.fim == Some(Ok(()))));
                if !pronto { dispensados().insert(appid, Instant::now()); }
            }
            // Ver `Servico::send`.
            Comando::Pausar(..) | Comando::Cancelar(_) => {}
        }
    }
}

/// Abre `vitrine.exe --login-steam` e espera. `silencioso`: sem janela, só pelo cookie.
fn login(silencioso: bool) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut c = std::process::Command::new(exe);
    c.arg("--login-steam");
    if silencioso {
        c.arg("--silencioso").creation_flags(CREATE_NO_WINDOW);
    }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::torrent::esperar_preso(&mut c).is_ok_and(|s| s.success())
}

#[derive(Debug)]
enum Falha {
    /// O token venceu ou foi recusado: renovar pelo cookie e tentar de novo.
    Sessao,
    Outra(String),
}

async fn get_json(client: &reqwest::Client, url: &str, params: &[(&str, &str)]) -> Result<serde_json::Value, Falha> {
    // A Steam devolve 429 mesmo sem uso recente; o Playnite tenta de novo, e aqui também.
    for tentativa in 0..4 {
        let resposta = client.get(url).query(params).timeout(Duration::from_secs(30)).send().await
            .map_err(|e| Falha::Outra(format!("a Steam não respondeu ({e})")))?;
        match resposta.status().as_u16() {
            200..=299 => {
                let corpo = resposta.bytes().await.map_err(|_| Falha::Outra("a Steam cortou a resposta".into()))?;
                return serde_json::from_slice(&corpo).map_err(|_| Falha::Outra("a Steam respondeu algo ilegível".into()));
            }
            401 | 403 => return Err(Falha::Sessao),
            429 if tentativa < 3 => tokio::time::sleep(Duration::from_secs(4)).await,
            s => return Err(Falha::Outra(format!("a Steam recusou (HTTP {s})"))),
        }
    }
    Err(Falha::Outra("a Steam pediu para esperar um pouco".into()))
}

/// Os jogos comprados e os da família, sem repetir.
async fn jogos_da_conta(s: &Sessao) -> Result<(Vec<Jogo>, Option<String>), Falha> {
    let client = reqwest::Client::new();
    let dono = get_json(&client, "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/", &[
        ("access_token", &s.token), ("steamid", &s.steamid), ("format", "json"),
        ("include_appinfo", "true"), ("include_played_free_games", "true"),
        // Sem estes dois a Steam omite parte da conta: as licenças gratuitas e os
        // jogos que ela não "conferiu" para o perfil (o Playnite pede igual).
        ("include_free_sub", "true"), ("skip_unvetted_apps", "false"),
    ]).await?;
    let mut jogos: Vec<Jogo> = dono["response"]["games"].as_array().into_iter().flatten().filter_map(|g| {
        let appid = g["appid"].as_u64()? as u32;
        let titulo = g["name"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| format!("Steam {appid}"));
        Some(Jogo { appid, titulo, familia: false })
    }).collect();
    if jogos.is_empty() {
        // Conta válida sem jogo nenhum quase sempre é perfil privado.
        return Err(Falha::Outra("a Steam não devolveu nenhum jogo (o perfil está privado?)".into()));
    }
    // A família vem junto: um jogo dela é tão jogável quanto um comprado.
    if let Ok(grupo) = get_json(&client, "https://api.steampowered.com/IFamilyGroupsService/GetFamilyGroupForUser/v1/", &[
        ("access_token", &s.token), ("steamid", &s.steamid),
    ]).await {
        if let Some(id) = grupo["response"]["family_groupid"].as_str().filter(|_| grupo["response"]["is_not_member_of_any_group"] != true) {
            if let Ok(lista) = get_json(&client, "https://api.steampowered.com/IFamilyGroupsService/GetSharedLibraryApps/v1/", &[
                ("access_token", &s.token), ("steamid", &s.steamid), ("family_groupid", id),
            ]).await {
                let meus: std::collections::HashSet<u32> = jogos.iter().map(|j| j.appid).collect();
                for a in lista["response"]["apps"].as_array().into_iter().flatten() {
                    let Some(appid) = a["appid"].as_u64().map(|v| v as u32) else { continue };
                    if meus.contains(&appid) {
                        continue;
                    }
                    let titulo = a["name"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| format!("Steam {appid}"));
                    jogos.push(Jogo { appid, titulo, familia: true });
                }
            }
        }
    }
    jogos.sort_by(|a, b| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()));
    let nome = get_json(&client, "https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/", &[
        ("access_token", &s.token), ("steamids", &s.steamid),
    ]).await.ok().and_then(|v| v["response"]["players"][0]["personaname"].as_str().map(str::to_string));
    Ok((jogos, nome))
}

fn biblioteca(rt: &tokio::runtime::Runtime, sessao: &mut Option<Sessao>, r: &Compartilhado) {
    let Some(s) = sessao.clone() else {
        publicar(r, |x| x.aviso = "entre com a Steam em Configurações → Xbox".into());
        return;
    };
    publicar(r, |x| { x.ocupado = true; x.aviso = "lendo sua biblioteca da Steam".into(); });
    let mut resultado = rt.block_on(jogos_da_conta(&s));
    if matches!(resultado, Err(Falha::Sessao)) {
        // O token venceu: um novo pelo cookie, sem janela, e mais uma tentativa.
        if login(true) {
            *sessao = ler_sessao();
            if let Some(nova) = sessao.clone() {
                resultado = rt.block_on(jogos_da_conta(&nova));
            }
        }
    }
    match resultado {
        Ok((jogos, nome)) => {
            let conta = nome.unwrap_or_else(|| s.steamid.clone());
            salvar_cache(&Cache { conta: conta.clone(), jogos: jogos.clone() });
            let n = jogos.len();
            publicar(r, |x| {
                x.ocupado = false;
                x.conta = Some(conta);
                x.jogos = jogos;
                x.aviso = format!("{n} jogos da Steam na sua conta");
            });
        }
        Err(Falha::Sessao) => publicar(r, |x| {
            x.ocupado = false;
            x.conta = None;
            x.aviso = "a sessão da Steam venceu: entre de novo em Configurações → Xbox".into();
        }),
        Err(Falha::Outra(motivo)) => publicar(r, |x| { x.ocupado = false; x.aviso = motivo; }),
    }
}

/* ------------------------------------------------------------------------ */
/* O download, pelo cliente Steam                                            */
/* ------------------------------------------------------------------------ */

fn auxiliar() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let pasta = exe.parent()?;
    [pasta.join("steam_achievements.exe"), pasta.join("media/steam_achievements.exe")].into_iter().find(|p| p.is_file())
}

/// Uma ordem ao cliente Steam (`install`, `pause`, `resume`, `cancel`), e a resposta dela.
/// Com prazo: a Steam travada não pode prender as ordens seguintes.
fn mandar(aux: &std::path::Path, steam: &str, appid: u32, ordem: &str) -> Result<(), String> { mandar_com(aux, steam, appid, &[ordem]) }

/// O mesmo, para quem não é a tela de downloads.
pub(crate) fn ordem(steam: &str, appid: u32, ordem: &[&str]) -> Result<(), String> {
    mandar_com(&auxiliar().ok_or("falta o auxiliar da Steam: reinstale o Matrix")?, steam, appid, ordem)
}

fn mandar_com(aux: &std::path::Path, steam: &str, appid: u32, ordem: &[&str]) -> Result<(), String> {
    let mut filho = std::process::Command::new(aux).args([steam, &appid.to_string()]).args(ordem)
        .creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null()).spawn().map_err(|e| format!("o auxiliar da Steam não abriu ({e})"))?;
    let limite = Instant::now() + Duration::from_secs(20);
    while filho.try_wait().map_err(|e| e.to_string())?.is_none() {
        if Instant::now() > limite {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err("a Steam não respondeu".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let saida = filho.wait_with_output().map_err(|e| e.to_string())?;
    resposta_da_ordem(&String::from_utf8_lossy(&saida.stdout))
}

fn resposta_da_ordem(saida: &str) -> Result<(), String> {
    let v: serde_json::Value = saida.lines().last().and_then(|l| serde_json::from_str(l).ok()).ok_or("a Steam não respondeu")?;
    match (v["status"].as_str(), v["result"].as_i64()) {
        (Some("app"), Some(0)) => Ok(()),
        (Some("app"), Some(n)) => Err(format!("a Steam recusou ({n})")),
        _ => Err(v["message"].as_str().unwrap_or("a Steam não respondeu").to_string()),
    }
}

/// Pausar, retomar e cancelar, na ordem em que foram pedidos.
///
/// ANTES O MATRIX SÓ ABRIA A JANELA DE DOWNLOADS DA STEAM, atrás da tela cheia: quem apertava
/// não via nada acontecer. Ela só é aberta agora quando a Steam recusa o pedido.
fn cumprir(ordem: Comando, r: &Compartilhado) {
    let (appid, nome) = match ordem {
        Comando::Pausar(id, true) => (id, "pause"),
        Comando::Pausar(id, false) => (id, "resume"),
        Comando::Cancelar(id) => (id, "cancel"),
        _ => return,
    };
    let feito = (|| {
        let steam = crate::installed::steam_root().ok_or("o cliente Steam não está instalado")?.to_string_lossy().into_owned();
        let aux = auxiliar().ok_or("falta o auxiliar da Steam: reinstale o Matrix")?;
        if nome != "cancel" {
            mandar(&aux, &steam, appid, nome)?;
            if nome == "resume" { chamar(appid); }
            return Ok(());
        }
        let m = manifesto(appid);
        let atualizacao = m.as_ref().is_some_and(|m| m.ja_foi_instalado())
            || r.lock().unwrap_or_else(|e| e.into_inner()).1.downloads.get(&appid).is_some_and(|a| a.atualizacao);
        // A vigia não traz a linha de volta enquanto a Steam desfaz o download.
        dispensados().insert(appid, Instant::now());
        let resposta = if m.is_none() { Ok(()) } // ainda na janela de confirmação da Steam
            else { mandar(&aux, &steam, appid, if atualizacao { "pause" } else { "cancel" }) };
        if let Err(motivo) = resposta {
            dispensados().remove(&appid);
            return Err(motivo);
        }
        publicar(r, |x| {
            x.downloads.remove(&appid);
            if atualizacao { x.aviso = "A atualização saiu da fila; o jogo continua instalado".into(); }
        });
        Ok(())
    })();
    if let Err(motivo) = feito {
        let o_que = match nome { "pause" => "pausar", "resume" => "retomar", _ => "cancelar" };
        publicar(r, |x| x.aviso = format!("Não deu para {o_que} por aqui ({motivo}): use a janela da Steam"));
        crate::launch::hand_to_system(DOWNLOADS);
    }
}

/// Pede a instalação ao cliente Steam e acompanha até ficar jogável.
fn baixar(appid: u32, r: &Compartilhado) {
    let mudar = |muda: &dyn Fn(&mut Andamento)| publicar(r, |x| muda(x.downloads.entry(appid).or_default()));
    mudar(&|a| *a = Andamento { etapa: "pedindo à Steam".into(), ..Default::default() });
    let Some(steam) = crate::installed::steam_root() else {
        mudar(&|a| a.fim = Some(Err("o cliente Steam não está instalado: é ele quem baixa".into())));
        return;
    };
    let steam = steam.to_string_lossy().into_owned();
    let aux = auxiliar();
    // 1. Pelo auxiliar: a Steam baixa quieta, sem roubar a tela.
    let sem_dialogo = aux.as_ref().is_some_and(|aux| mandar(aux, &steam, appid, "install").is_ok());
    // 2. Senão, o diálogo da própria Steam.
    if !sem_dialogo {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &format!("steam://install/{appid}")])
            .creation_flags(CREATE_NO_WINDOW).status();
        mudar(&|a| a.etapa = "confirme a instalação na janela da Steam".into());
    }
    acompanhar(appid, &steam, aux.as_deref(), r, Origem::Pedido { dialogo: !sem_dialogo });
}

/* ------------------------------------------------------------------------ */
/* O que a Steam baixa por conta dela                                        */
/* ------------------------------------------------------------------------ */

/// Os downloads tirados da tela com a Steam ainda sabendo deles, e quando.
fn dispensados() -> std::sync::MutexGuard<'static, HashMap<u32, Instant>> {
    static CONJUNTO: std::sync::OnceLock<Mutex<HashMap<u32, Instant>>> = std::sync::OnceLock::new();
    CONJUNTO.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/* ------------------------------------------------------------------------ */
/* A leitura ao vivo: um auxiliar só, para todos os downloads                */
/* ------------------------------------------------------------------------ */

/// O que a Steam diz de um app a cada segundo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tique {
    /// O instante da leitura, em milissegundos.
    at: u64,
    estado: u64,
    /// O app que a Steam baixa agora (zero se nenhum).
    da_vez: u64,
    /// `false`: a fila inteira está parada (pausada na tela da Steam, ou por um jogo aberto).
    ligada: bool,
    baixado: u64,
    a_baixar: u64,
    gravado: u64,
    a_gravar: u64,
    confiavel: bool,
}

fn ler_tiques(linha: &str) -> Vec<(u32, Tique)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(linha) else { return Vec::new() };
    if v["status"] != "tick" { return Vec::new(); }
    v["apps"].as_array().into_iter().flatten().filter_map(|app| {
        let p = &app["progress"];
        let n = |k: &str| p[k].as_u64().unwrap_or(0);
        Some((app["app_id"].as_u64()? as u32, Tique {
            at: v["at"].as_u64().unwrap_or(0),
            estado: app["state"].as_u64().unwrap_or(0),
            da_vez: v["downloading_app_id"].as_u64().unwrap_or(0),
            ligada: v["downloads_enabled"] != false,
            baixado: n("bytes_downloaded"), a_baixar: n("bytes_to_download"),
            gravado: n("bytes_staged"), a_gravar: n("bytes_to_stage"),
            confiavel: p["trusted"] == true,
        }))
    }).collect()
}

/// UM PROCESSO E UM CANAL NA STEAM PARA TODOS. Eram até quatro, um por download, e o quinto
/// ficava sem número. Abre com o primeiro download e fecha com o último.
struct Escuta {
    entrada: std::process::ChildStdin,
    /// (vaga, app, por onde vão os tiques dele).
    ouvintes: Vec<(u64, u32, mpsc::Sender<Tique>)>,
    /// Qual processo é este: a thread do anterior não mexe na escuta nova.
    vez: u64,
}
static ESCUTA: Mutex<Option<Escuta>> = Mutex::new(None);
static VAGAS: AtomicU64 = AtomicU64::new(1);

fn escuta() -> std::sync::MutexGuard<'static, Option<Escuta>> { ESCUTA.lock().unwrap_or_else(|e| e.into_inner()) }

/// Quem recebe os tiques de um app; ao sair, o auxiliar deixa de olhar para ele.
struct Ouvinte {
    vaga: u64,
    appid: u32,
    tiques: mpsc::Receiver<Tique>,
}

/// Os tiques deste app, um por segundo, até o auxiliar cair ou o ouvinte sair.
fn ouvir(appid: u32, steam: &str, aux: &std::path::Path) -> Option<Ouvinte> {
    use std::io::Write;
    let mut g = escuta();
    if g.is_none() {
        // O zero abre sem app nenhum: todos entram pela linha `watch`.
        let mut filho = std::process::Command::new(aux).args([steam, "0", "watch-install", "1000"])
            .creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null()).spawn().ok()?;
        let (entrada, saida, vez) = (filho.stdin.take()?, filho.stdout.take()?, VAGAS.fetch_add(1, Ordering::Relaxed));
        std::thread::Builder::new().name("vitrine-steam-escuta".into()).spawn(move || {
            for linha in std::io::BufReader::new(saida).lines().map_while(Result::ok) {
                let tiques = ler_tiques(&linha);
                let g = escuta();
                let Some(e) = g.as_ref().filter(|e| e.vez == vez) else { break };
                for (id, t) in tiques {
                    for (.., canal) in e.ouvintes.iter().filter(|(_, app, _)| *app == id) { let _ = canal.send(t); }
                }
            }
            // Caiu, ou ninguém mais ouve: os canais fecham, e cada download segue pelo manifesto.
            escuta().take_if(|e| e.vez == vez);
            let _ = filho.kill();
            let _ = filho.wait();
        }).ok()?;
        *g = Some(Escuta { entrada, ouvintes: Vec::new(), vez });
    }
    let e = g.as_mut()?;
    let (canal, tiques) = mpsc::channel();
    let vaga = VAGAS.fetch_add(1, Ordering::Relaxed);
    e.ouvintes.push((vaga, appid, canal));
    let _ = writeln!(e.entrada, "watch {appid}");
    Some(Ouvinte { vaga, appid, tiques })
}

impl Drop for Ouvinte {
    fn drop(&mut self) {
        use std::io::Write;
        let mut g = escuta();
        let Some(e) = g.as_mut() else { return };
        e.ouvintes.retain(|(vaga, ..)| *vaga != self.vaga);
        if e.ouvintes.is_empty() {
            *g = None; // fechar a entrada encerra o auxiliar
        } else if !e.ouvintes.iter().any(|(_, app, _)| *app == self.appid) {
            let _ = writeln!(e.entrada, "unwatch {}", self.appid);
        }
    }
}

/// Os downloads que a pessoa acabou de retomar: quem espera pelo manifesto volta a ouvir já.
static CHAMADOS: (Mutex<Vec<u32>>, std::sync::Condvar) = (Mutex::new(Vec::new()), std::sync::Condvar::new());

fn chamar(appid: u32) {
    let mut g = CHAMADOS.0.lock().unwrap_or_else(|e| e.into_inner());
    if !g.contains(&appid) { g.push(appid); }
    CHAMADOS.1.notify_all();
}

/// Espera até `prazo`, ou menos se este download for chamado. `true`: foi.
fn esperar_chamado(appid: u32, prazo: Duration) -> bool {
    let g = CHAMADOS.0.lock().unwrap_or_else(|e| e.into_inner());
    let (mut g, _) = CHAMADOS.1.wait_timeout_while(g, prazo, |c| !c.contains(&appid)).unwrap_or_else(|e| e.into_inner());
    let antes = g.len();
    g.retain(|id| *id != appid);
    g.len() < antes
}

/// Quantas linhas a vigia põe na tela, começando pelas que estão andando.
const VIGIADOS: usize = 12;

/// A BARRA NÃO É SÓ DO DOWNLOAD QUE A VITRINE PEDIU. O jogo instalado pelo cliente
/// Steam, a atualização que ele começou sozinho e o download que seguiu depois de a
/// Vitrine fechar e abrir eram invisíveis: a barra só existia para o `Baixar` da ficha,
/// e o estado dela morria com o processo. Aqui os `appmanifest` são olhados de tempos em
/// tempos, e o que estiver em andamento ganha o mesmo acompanhamento (`acompanhar`).
///
/// SÓ COM A STEAM ABERTA: com ela fechada o manifesto de um download interrompido
/// continua dizendo "em andamento", e a barra ficaria parada para sempre.
fn vigiar(r: Compartilhado) {
    let mut lidos: HashMap<PathBuf, (std::time::SystemTime, Option<Manifesto>)> = HashMap::new();
    let mut em_curso: std::collections::HashSet<u32> = Default::default();
    // Os que acabaram de terminar: o manifesto no disco ainda pode dizer "em andamento"
    // por um instante, e sem a espera a linha voltaria logo depois de sair.
    let mut recentes: HashMap<u32, Instant> = HashMap::new();
    loop {
        let agora: std::collections::HashSet<u32> = r.lock().unwrap_or_else(|e| e.into_inner()).1.downloads.iter()
            .filter(|(_, a)| a.fim.is_none()).map(|(id, _)| *id).collect();
        for id in em_curso.difference(&agora) {
            recentes.insert(*id, Instant::now());
        }
        recentes.retain(|_, t| t.elapsed() < Duration::from_secs(60));
        em_curso = agora;
        if let Some(steam) = crate::installed::steam_root().filter(|_| steam_aberta()) {
            let achados = varrer(&steam, &mut lidos);
            /* O que foi tirado da tela e acabou de instalar: o cartão tem que virar "Jogar". */
            let sairam: Vec<u32> = dispensados().keys().copied().filter(|id| !achados.iter().any(|m| m.appid == *id)).collect();
            for id in sairam {
                dispensados().remove(&id);
                if manifesto(id).is_some_and(|m| m.pronto()) {
                    publicar(&r, |x| { x.downloads.insert(id, Andamento { pct: 100.0, fim: Some(Ok(())), ..Default::default() }); });
                }
            }
            // A atualização tirada da fila aqui e retomada na Steam volta a ter linha.
            dispensados().retain(|id, quando| quando.elapsed() < Duration::from_secs(60) || achados.iter().any(|m| m.appid == *id && m.pausado()));
            let aux = auxiliar();
            for m in achados {
                if em_curso.len() >= VIGIADOS {
                    break;
                }
                if em_curso.contains(&m.appid) || recentes.contains_key(&m.appid) || dispensados().contains_key(&m.appid) {
                    continue;
                }
                em_curso.insert(m.appid);
                publicar(&r, |x| {
                    x.downloads.insert(m.appid, Andamento {
                        pct: m.pct,
                        etapa: if m.pausado() { motivo_da_parada(m.resultado).unwrap_or_else(|| PAUSADO.into()) } else { "na fila da Steam".into() },
                        pausado: m.pausado(),
                        na_fila: !m.pausado(),
                        nome: m.nome.clone(),
                        atualizacao: m.instalado(),
                        ..Default::default()
                    });
                });
                let (r, steam, aux, appid) = (r.clone(), steam.to_string_lossy().into_owned(), aux.clone(), m.appid);
                let _ = std::thread::Builder::new().name("vitrine-steam-download".into())
                    .spawn(move || acompanhar(appid, &steam, aux.as_deref(), &r, Origem::Achado));
            }
        }
        std::thread::sleep(Duration::from_secs(4));
    }
}

/// Os manifestos com download em andamento, em todas as bibliotecas da Steam. Só o
/// arquivo que mudou desde a última volta é lido de novo.
fn varrer(steam: &std::path::Path, lidos: &mut HashMap<PathBuf, (std::time::SystemTime, Option<Manifesto>)>) -> Vec<Manifesto> {
    let mut vistos = std::collections::HashSet::new();
    let mut achados = Vec::new();
    for biblioteca in crate::installed::steam_libraries(steam) {
        let Ok(entradas) = std::fs::read_dir(&biblioteca) else { continue };
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            if !caminho.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(mudou) = entrada.metadata().and_then(|m| m.modified()) else { continue };
            if lidos.get(&caminho).is_none_or(|(quando, _)| *quando != mudou) {
                let m = std::fs::read_to_string(&caminho).ok().and_then(|t| ler_manifesto(&t));
                lidos.insert(caminho.clone(), (mudou, m));
            }
            if let Some(m) = lidos.get(&caminho).and_then(|(_, m)| m.as_ref()).filter(|m| m.em_andamento() && !crate::installed::steam_ferramenta(m.appid)) {
                achados.push(m.clone());
            }
            vistos.insert(caminho);
        }
    }
    lidos.retain(|caminho, _| vistos.contains(caminho));
    achados.sort_by_key(|m| (m.pausado(), m.appid));
    achados
}

/// O cliente Steam está aberto (`ActiveProcess\pid` no registro dela; zero ao fechar).
fn steam_aberta() -> bool {
    dword_da_steam("Software\\Valve\\Steam\\ActiveProcess", "pid") != 0
}

/// Por quanto tempo um download é acompanhado de uma vez.
const ACOMPANHA: Duration = Duration::from_secs(12 * 3600);
const CANCELADO: &str = "o download foi cancelado na Steam";

/// De onde veio o download acompanhado.
#[derive(Clone, Copy, PartialEq)]
enum Origem {
    /// A Tungsten pediu. `dialogo`: pela janela da Steam, que a pessoa pode fechar sem instalar.
    Pedido { dialogo: bool },
    /// Achado na Steam (`vigiar`).
    Achado,
}
/// Quanto a janela da Steam tem para virar um download antes de contar como fechada.
const DO_DIALOGO: Duration = Duration::from_secs(180);
/// De quanto em quanto tempo se tenta outra vez o auxiliar que caiu (a Steam estava abrindo).
const OUTRO_AUXILIAR: Duration = Duration::from_secs(15);

/// Quantos tiques um download pausado ainda é ouvido antes de o manifesto bastar.
const OUVE_PARADO: u32 = 30;

/// Lê o progresso até o jogo estar instalado. O FIM é decidido pelo ESTADO, nunca por a
/// barra ter chegado a 100%: depois do último byte ainda há descompactação.
///
/// O download achado na Steam larga o acompanhamento quando ela fecha ou desiste dele, em
/// vez de esperar por ele o dia inteiro.
///
/// QUEM DIZ SE ELE ANDA É A STEAM, NUNCA O `appmanifest`. Ela só o grava ao começar e ao parar, e
/// sem o bit "correndo" (256): num download de 55 GB a 500 Mb/s ele dizia 33% e "parado" com a
/// Steam em 83%. O acompanhamento só ouvia a Steam quando o manifesto trazia aquele bit, então
/// todo download achado nela (o que ela começou, e o que seguiu depois de o Matrix reabrir)
/// ficava "pausado", com a porcentagem do começo, até acabar.
fn acompanhar(appid: u32, steam: &str, aux: Option<&std::path::Path>, r: &Compartilhado, origem: Origem) {
    let externo = origem == Origem::Achado;
    // A linha tirada da tela (`Esquecer`, `Cancelar`) não volta: `false` manda parar de acompanhar.
    // Só o que mudou acorda a tela: um download pausado não a redesenha a cada segundo.
    let mudar = |muda: &dyn Fn(&mut Andamento)| {
        let mut g = r.lock().unwrap_or_else(|e| e.into_inner());
        let Some(a) = g.1.downloads.get_mut(&appid) else { return false };
        let antes = a.clone();
        muda(a);
        if *a != antes {
            g.0 += 1;
            drop(g);
            crate::wake::notify();
        }
        true
    };
    // A atualização de um jogo instalado some da tela ao terminar; o resto fica "PRONTA".
    let concluir = || publicar(r, |x| {
        if x.downloads.get(&appid).is_some_and(|a| a.atualizacao) {
            x.downloads.remove(&appid);
        } else if let Some(a) = x.downloads.get_mut(&appid) {
            a.pct = 100.0;
            a.fim = Some(Ok(()));
        }
    });
    let largar = || publicar(r, |x| { x.downloads.remove(&appid); });
    let inicio = Instant::now();
    // Carência: logo depois do pedido, a Steam ainda mostra o estado ANTERIOR, que
    // para um app já instalado parece "concluído".
    let carencia = Duration::from_secs(5);
    // O download pedido aqui já apareceu na Steam: se sumir dela, foi cancelado lá.
    let mut andou = false;
    // A janela da Steam foi fechada sem instalar: sem isto a ficha dizia "Baixando… 0%" por horas.
    let sem_resposta = || origem == Origem::Pedido { dialogo: true } && inicio.elapsed() > DO_DIALOGO;
    let (mut chamado, mut quedas) = (false, 0u32);
    loop {
        // O pausado não precisa de um auxiliar aberto: o manifesto diz quando ele sai da pausa.
        let tentar = aux.filter(|_| steam_aberta() && (chamado || !manifesto(appid).is_some_and(|m| m.pausado())));
        // Conta como tentativa mesmo sem abrir: senão ele era pedido a cada 3 s, sem a linha andar.
        let tentou = tentar.is_some();
        let ouvinte = tentar.and_then(|aux| ouvir(appid, steam, aux));
        let (mut voltas, mut parado) = (0u32, 0u32);
        if let Some(ouvinte) = ouvinte {
            // A Steam atualiza os bytes aos saltos: a velocidade é medida nos últimos
            // segundos, e não de um tique para o outro (que dava zero na maioria deles).
            let mut janela: std::collections::VecDeque<(u64, u64)> = Default::default();
            let mut erro = None;
            for q in ouvinte.tiques.iter() {
                voltas += 1;
                let usavel = q.confiavel && (q.a_baixar > 0 || q.a_gravar > 0);
                let instalado = q.estado & 4 != 0;
                let em_curso = q.estado & EM_CURSO != 0;
                let pendente = usavel && (q.baixado < q.a_baixar || q.gravado < q.a_gravar);
                janela.push_back((q.at, q.baixado));
                while janela.len() > 2 && janela.front().is_some_and(|(t, _)| q.at.saturating_sub(*t) > 6000) {
                    janela.pop_front();
                }
                let velocidade = velocidade_na_janela(&janela);
                if inicio.elapsed() > carencia && instalado && !em_curso && !pendente {
                    concluir();
                    return;
                }
                let correndo = q.estado & RODANDO != 0;
                parado = if correndo { 0 } else { parado + 1 };
                let (situacao, etapa) = situacao(Sinais {
                    estado: q.estado,
                    parado,
                    instalando: usavel && q.baixado >= q.a_baixar,
                    outro: q.da_vez != 0 && q.da_vez != appid as u64,
                    esperou: inicio.elapsed() > carencia,
                    jogo_aberto: parado > 0 && jogo_aberto_na_steam(),
                    desligada: !q.ligada,
                });
                // Por que ela parou só está no manifesto.
                if situacao != Situacao::Pausada { erro = None; }
                else if parado % 5 == 3 || voltas == 1 { erro = manifesto(appid).and_then(|m| motivo_da_parada(m.resultado)); }
                let andando = situacao == Situacao::Andando;
                let existe = mudar(&|a| {
                    // Sem número confiável fica o último que se sabia.
                    if usavel {
                        a.pct = porcentagem(q.baixado, q.a_baixar, q.gravado, q.a_gravar);
                        a.restam = q.a_baixar.saturating_sub(q.baixado);
                    }
                    a.bytes_por_segundo = if andando { velocidade } else { 0 };
                    (a.pausado, a.na_fila) = (situacao == Situacao::Pausada, situacao == Situacao::Fila);
                    a.etapa = erro.clone().unwrap_or_else(|| etapa.into());
                });
                // Tirado da tela.
                if !existe {
                    return;
                }
                andou |= em_curso;
                if voltas % 10 == 0 && !em_curso {
                    let m = manifesto(appid);
                    // Cancelado na Steam: o manifesto some (ou deixa de dizer "em andamento").
                    if externo && m.as_ref().is_none_or(|m| !m.em_andamento()) {
                        largar();
                        return;
                    }
                    /* CANCELADO NA STEAM, o que a Tungsten pediu: a linha dizia "parado na fila da
                     * Steam" por doze horas, e a ficha não deixava pedir de novo. */
                    if !externo && (andou || sem_resposta()) && !instalado && m.is_none() {
                        mudar(&|a| a.fim = Some(Err(CANCELADO.into())));
                        return;
                    }
                }
                // Passou do prazo: a linha sai e a vigia a traz de volta, se ainda houver download.
                // Parar de olhar sem tirar a linha deixava ela congelada até reabrir o Tungsten.
                if inicio.elapsed() > ACOMPANHA {
                    largar();
                    return;
                }
                // A Steam fechou com o auxiliar ainda de pé, ou o download está pausado e o manifesto
                // basta. O recém-retomado ainda pode dizer "pausado" nos primeiros tiques.
                if (voltas % 5 == 0 && !steam_aberta()) || (parado > OUVE_PARADO && q.estado & 512 != 0) {
                    break;
                }
            }
        }
        // O auxiliar que nem chega a responder é tentado cada vez menos (a Steam mudou, ou está travada).
        quedas = if tentou && voltas == 0 { (quedas + 1).min(5) } else { 0 };
        let outra_vez = OUTRO_AUXILIAR * (1 << quedas.saturating_sub(1));
        // Reserva: o `appmanifest` no disco, de 3 em 3 segundos.
        let desde = Instant::now();
        loop {
            chamado = esperar_chamado(appid, Duration::from_secs(3));
            if chamado {
                break;
            }
            let (lido, aberta) = (manifesto(appid), steam_aberta());
            // O achado na Steam não espera por ela fechada nem pelo download cancelado.
            if externo && (!aberta || lido.is_none()) {
                largar();
                return;
            }
            if lido.is_none() && (andou || sem_resposta()) {
                mudar(&|a| a.fim = Some(Err(CANCELADO.into())));
                return;
            }
            let sem_manifesto = lido.is_none();
            if let Some(m) = lido {
                andou |= m.em_andamento();
                if m.pronto() && inicio.elapsed() > carencia {
                    concluir();
                    return;
                }
                if externo && !m.em_andamento() {
                    largar();
                    return;
                }
                // Saiu da pausa: ouvir já. O auxiliar que caiu espera um pouco.
                let espera = if voltas > OUVE_PARADO || !tentou { Duration::ZERO } else { outra_vez };
                if aberta && !m.pausado() && aux.is_some() && desde.elapsed() > espera {
                    break;
                }
                let etapa = if !aberta { "a Steam está fechada: abra para continuar".into() }
                    else if m.pausado() { motivo_da_parada(m.resultado).unwrap_or_else(|| PAUSADO.into()) }
                    else { "a Steam não está dizendo o progresso agora".into() };
                let existe = mudar(&|a| {
                    // O manifesto é de quando o download começou ou parou: nunca volta a barra.
                    a.pct = a.pct.max(m.pct);
                    a.bytes_por_segundo = 0;
                    (a.pausado, a.na_fila) = (aberta && m.pausado(), !aberta);
                    a.etapa = etapa.clone();
                });
                if !existe {
                    return;
                }
            }
            if inicio.elapsed() > ACOMPANHA {
                largar();
                return;
            }
            // Pedido e ainda sem manifesto: a Steam pode estar abrindo.
            if aberta && sem_manifesto && aux.is_some() && desde.elapsed() > outra_vez {
                break;
            }
        }
    }
}

/// Quanto já foi feito, de 0 a 99: 100 é só do que está instalado. Conta o que chegou E o que já
/// foi gravado: uma atualização pode baixar 20 MB e regravar 36 GB, e a barra ficava parada em
/// 100% quase um minuto.
fn porcentagem(baixado: u64, a_baixar: u64, gravado: u64, a_gravar: u64) -> f32 {
    let total = a_baixar as f64 + a_gravar as f64;
    if total <= 0.0 { return 0.0; }
    ((baixado as f64 + gravado as f64) / total * 100.0).clamp(0.0, 99.0) as f32
}

/// Bytes por segundo entre a primeira e a última leitura da janela (instante em ms, bytes).
fn velocidade_na_janela(janela: &std::collections::VecDeque<(u64, u64)>) -> u64 {
    match (janela.front(), janela.back()) {
        (Some((t0, b0)), Some((t1, b1))) if t1 > t0 => b1.saturating_sub(*b0) * 1000 / (t1 - t0),
        _ => 0,
    }
}

/// Os bits do estado de um app na Steam: 256 atualização correndo; os altos são as etapas dela
/// (reconfigurar, conferir, juntar arquivos, reservar espaço, baixar, gravar, finalizar).
const RODANDO: u64 = 256 | 0x1_0000 | 0x2_0000 | 0x4_0000 | 0x8_0000 | 0x10_0000 | 0x20_0000 | 0x40_0000;
/// O download existe: correndo, pausado (512) ou começado (1024).
const EM_CURSO: u64 = RODANDO | 512 | 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Situacao { Andando, Fila, Pausada }
#[derive(Clone, Copy, Default)]
struct Sinais {
    estado: u64,
    /// Há quantas leituras seguidas nada anda.
    parado: u32,
    /// Já chegou tudo: falta gravar.
    instalando: bool,
    /// A Steam está baixando outro jogo.
    outro: bool,
    esperou: bool,
    jogo_aberto: bool,
    /// A fila inteira está parada na Steam: pausada na tela dela, ou por um jogo aberto.
    desligada: bool,
}
const PAUSADO: &str = "pausado na Steam";

/// O que a ficha e a tela de Downloads dizem do download.
///
/// PARADO NA FILA TEM MOTIVO, E ELE É DITO. A Steam aceita o pedido de instalar e põe
/// o jogo na fila, mas não baixa nada enquanto há um jogo aberto (a opção dela de
/// baixar durante o jogo vem desligada) nem com a fila pausada. Na ficha isso era um
/// "Baixando… 0%" que não saía do lugar, sem barra e sem explicação.
///
/// "COMEÇADO" (1024) NÃO É "BAIXANDO": ao parar, a Steam tira o "correndo" (256). O que segue
/// na vez dela mantém o "na fila" (8); o que foi pausado o perde.
fn situacao(s: Sinais) -> (Situacao, &'static str) {
    use Situacao::*;
    if s.estado & 512 != 0 { return (Pausada, PAUSADO); }
    if s.estado & RODANDO != 0 {
        return (Andando, if s.estado & 0x2_0000 != 0 { "conferindo os arquivos" }
            else if s.estado & 0x8_0000 != 0 { "reservando espaço no disco" }
            else if s.instalando { "instalando" } else { "baixando" });
    }
    // Um jogo aberto também desliga a fila, e ela volta sozinha quando ele fecha.
    if s.desligada && !s.jogo_aberto { return (Pausada, "a fila da Steam está pausada"); }
    if s.outro { return (Fila, "a Steam está baixando outro jogo"); }
    if !s.esperou || s.parado < 3 { return (Fila, "na fila da Steam"); }
    if s.jogo_aberto { return (Fila, "a Steam espera o jogo aberto fechar para baixar"); }
    if s.estado & 8 != 0 { return (Fila, "na fila da Steam"); }
    // Fora da fila dela e sem motivo: só anda se alguém retomar.
    (Pausada, if s.estado & 1024 != 0 { PAUSADO } else { "parado na fila da Steam" })
}

/// O `UpdateResult` do manifesto, quando a Steam parou por um problema e não por um pedido
/// (1 a 4: sem motivo, pausado, cancelado, suspenso).
fn motivo_da_parada(resultado: u64) -> Option<String> {
    Some(match resultado {
        0..=4 => return None,
        6 | 7 | 21 => "a Steam ficou sem conexão para baixar".into(),
        10 | 11 => "a Steam não conseguiu ler ou gravar no disco".into(),
        12 => "falta espaço no disco para a Steam continuar".into(),
        n => format!("a Steam parou por um erro ({n}): abra os downloads dela"),
    })
}

/// A Steam tem um jogo aberto agora (`RunningAppID` no registro dela).
pub(crate) fn jogo_aberto_na_steam() -> bool {
    dword_da_steam("Software\\Valve\\Steam", "RunningAppID") != 0
}

/// Um número do registro da Steam (zero se não houver).
fn dword_da_steam(chave: &str, nome: &str) -> u32 {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let (mut valor, mut bytes) = (0u32, 4u32);
    let lido = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_DWORD, None,
            Some((&mut valor as *mut u32).cast()), Some(&mut bytes)).is_ok()
    };
    if lido { valor } else { 0 }
}

/// O que um `appmanifest_<appid>.acf` diz do download. É um ponto de checagem que a
/// Steam grava ao começar e ao parar: serve para achar o download e de reserva, não para
/// a barra andar nem para saber se ele corre (isso vem do auxiliar, byte a byte).
#[derive(Clone, Debug, PartialEq)]
struct Manifesto {
    appid: u32,
    nome: String,
    pct: f32,
    /// `StateFlags`: 4 instalado por inteiro, 512 pausada, 1024 começada. O 256 (correndo) e o
    /// 8 (na fila) só existem no estado ao vivo.
    flags: u64,
    /// `UpdateResult`: ver `motivo_da_parada`.
    resultado: u64,
    /// `SizeOnDisk`: zero num download novo, por mais que já tenha chegado.
    no_disco: u64,
}

impl Manifesto {
    fn instalado(&self) -> bool {
        self.flags & 4 != 0
    }
    fn pausado(&self) -> bool {
        self.flags & 512 != 0
    }
    fn em_andamento(&self) -> bool {
        self.flags & EM_CURSO != 0
    }
    /// Já houve uma instalação completa: cancelar aqui não pode apagar nada.
    fn ja_foi_instalado(&self) -> bool {
        self.instalado() || self.no_disco > 0
    }
    /// Instalado por inteiro e sem atualização no meio.
    fn pronto(&self) -> bool {
        self.instalado() && !self.em_andamento()
    }
}

fn ler_manifesto(texto: &str) -> Option<Manifesto> {
    let pares = crate::installed::parse_vdf(texto);
    let texto_de = |k: &str| pares.iter().find(|p| p.key == k).map(|p| p.value.as_str());
    let valor = |k: &str| texto_de(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let appid = valor("appid") as u32;
    let (feito, total) = (valor("BytesDownloaded"), valor("BytesToDownload"));
    (appid != 0).then(|| Manifesto {
        appid,
        nome: texto_de("name").unwrap_or_default().chars().filter(|c| !matches!(c, '™' | '®' | '©' | '℠')).collect(),
        pct: porcentagem(feito, total, valor("BytesStaged"), valor("BytesToStage")),
        resultado: valor("UpdateResult"),
        no_disco: valor("SizeOnDisk"),
        flags: valor("StateFlags"),
    })
}

fn manifesto(appid: u32) -> Option<Manifesto> {
    let raiz = crate::installed::steam_root()?;
    // O mesmo jogo pode ter um manifesto velho noutra biblioteca: vale o que está em andamento.
    let mut lidos: Vec<Manifesto> = crate::installed::steam_libraries(&raiz).into_iter()
        .filter_map(|l| ler_manifesto(&std::fs::read_to_string(l.join(format!("appmanifest_{appid}.acf"))).ok()?)).collect();
    let qual = lidos.iter().position(|m| m.em_andamento()).or_else(|| lidos.iter().position(|m| m.instalado())).unwrap_or(0);
    (!lidos.is_empty()).then(|| lidos.swap_remove(qual))
}

/* ------------------------------------------------------------------------ */
/* `vitrine.exe --login-steam`: a página da Valve num Chrome com perfil próprio */
/* ------------------------------------------------------------------------ */

/// O processo do login. Saída: 0 entrou (sessão salva), 1 a pessoa fechou ou o cookie
/// morreu (no silencioso), 2 erro.
pub fn run_login(silencioso: bool) -> ! {
    /* UM TETO PARA O PROCESSO INTEIRO, além dos limites de dentro: cada pedido ao DevTools
     * espera a resposta sem prazo, e um navegador sem janela que trava (diálogo de JS
     * aberto, GPU parada) deixava os limites sem ser conferidos. Quem chama (`login`)
     * espera este processo sem prazo, então a thread da loja Steam inteira parava:
     * biblioteca, entrar e baixar sem resposta até reabrir o Tungsten. O navegador morre
     * junto (`kill_on_drop`). */
    let teto = if silencioso { Duration::from_secs(90) } else { Duration::from_secs(21 * 60) };
    let codigo = match tokio::runtime::Runtime::new() {
        Ok(rt) => match rt.block_on(async { tokio::time::timeout(teto, login_cdp(silencioso)).await }) {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => {
                eprintln!("{e}");
                2
            }
            Err(_) => 1,
        },
        Err(_) => 2,
    };
    std::process::exit(codigo)
}

pub fn navegador() -> Option<PathBuf> {
    let raizes: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter().filter_map(|v| std::env::var_os(v).map(PathBuf::from)).collect();
    [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"]
        .iter().flat_map(|c| raizes.iter().map(move |r| r.join(c))).find(|p| p.is_file())
}

/// O que a página expõe para si mesma em `#application_config`.
const LER_TOKEN: &str = r#"(() => {
  const n = document.querySelector('#application_config');
  return JSON.stringify({ url: location.href,
    cfg: n ? n.getAttribute('data-store_user_config') : null,
    info: n ? n.getAttribute('data-userinfo') : null });
})()"#;

/// Onde a Valve põe os cookies do login: a loja e o servidor que renova o da loja.
const DOMINIOS_DO_LOGIN: [&str; 3] = ["https://store.steampowered.com/", "https://login.steampowered.com/", "https://steamcommunity.com/"];

/// Os cookies lidos do navegador, só com os campos que ele aceita de volta.
fn cookies_a_guardar(lidos: &serde_json::Value) -> Vec<serde_json::Value> {
    lidos.as_array().into_iter().flatten().filter_map(|c| {
        let (nome, valor, dominio) = (c["name"].as_str()?, c["value"].as_str()?, c["domain"].as_str()?);
        let mut novo = serde_json::json!({
            "name": nome, "value": valor, "domain": dominio,
            "path": c["path"].as_str().unwrap_or("/"),
            "secure": c["secure"].as_bool().unwrap_or(false),
            "httpOnly": c["httpOnly"].as_bool().unwrap_or(false),
        });
        // Cookie de sessão (sem validade) volta como de sessão.
        if let Some(validade) = c["expires"].as_f64().filter(|v| *v > 0.0) {
            novo["expires"] = serde_json::json!(validade);
        }
        if let Some(mesmo_site) = c["sameSite"].as_str() {
            novo["sameSite"] = serde_json::json!(mesmo_site);
        }
        Some(novo)
    }).collect()
}

/// O token da página, se ela estiver logada.
fn token_da_pagina(valor: &str) -> (String, Option<Sessao>) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(valor) else { return (String::new(), None) };
    let url = v["url"].as_str().unwrap_or("").to_string();
    let cfg: serde_json::Value = v["cfg"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    let info: serde_json::Value = v["info"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    let sessao = match (info["logged_in"].as_bool(), info["steamid"].as_str(), cfg["webapi_token"].as_str()) {
        (Some(true), Some(id), Some(t)) if !id.is_empty() && !t.is_empty() => Some(Sessao { steamid: id.into(), token: t.into(), cookies: Vec::new() }),
        _ => None,
    };
    (url, sessao)
}

async fn login_cdp(silencioso: bool) -> Result<i32, String> {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message;

    let exe = navegador().ok_or("o Matrix precisa do Chrome (ou Edge) para mostrar a página da Steam")?;
    let perfil = raiz().join("steam-chrome");
    let _ = std::fs::create_dir_all(&perfil);
    let porta = perfil.join("DevToolsActivePort");
    let _ = std::fs::remove_file(&porta);
    let mut args = vec![
        "--remote-debugging-port=0".to_string(),
        format!("--user-data-dir={}", perfil.display()),
        "--no-first-run".into(), "--no-default-browser-check".into(), "--disable-extensions".into(),
        "--disable-sync".into(), "--disable-default-apps".into(),
    ];
    if silencioso {
        args.push("--headless=new".into());
        args.push(EXPLORE_URL.into());
    } else {
        args.push("--window-size=520,780".into());
        args.push(format!("--app={LOGIN_URL}"));
    }
    let mut filho = tokio::process::Command::new(&exe).args(&args)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .kill_on_drop(true).spawn().map_err(|e| format!("não abri o navegador: {e}"))?;

    let inicio = Instant::now();
    let ws_url = loop {
        if let Ok(texto) = std::fs::read_to_string(&porta) {
            let mut l = texto.lines();
            if let (Some(p), Some(c)) = (l.next(), l.next()) {
                break format!("ws://127.0.0.1:{}{}", p.trim(), c.trim());
            }
        }
        if inicio.elapsed() > Duration::from_secs(30) {
            return Err("o navegador não respondeu".into());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let (ws, _) = tokio_tungstenite::connect_async(&ws_url).await.map_err(|e| format!("DevTools: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let mut proximo = 0u64;
    let mut sessao_cdp: Option<String> = None;

    // Manda e espera a resposta daquele pedido. `None`: o navegador fechou.
    macro_rules! pedir {
        ($metodo:expr, $params:expr) => {{
            proximo += 1;
            let id = proximo;
            let mut msg = json!({ "id": id, "method": $metodo, "params": $params });
            if let Some(s) = &sessao_cdp {
                msg["sessionId"] = json!(s);
            }
            if sink.send(Message::Text(msg.to_string())).await.is_err() {
                None
            } else {
                let mut resposta = None;
                while let Some(m) = stream.next().await {
                    let Ok(Message::Text(t)) = m else { continue };
                    let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                    if v["id"].as_u64() == Some(id) {
                        resposta = Some(v);
                        break;
                    }
                }
                resposta
            }
        }};
    }

    // A página que o navegador abriu.
    let alvos = pedir!("Target.getTargets", json!({})).ok_or("o navegador fechou")?;
    let alvo = alvos["result"]["targetInfos"].as_array()
        .and_then(|a| a.iter().find(|t| t["type"] == "page")).and_then(|t| t["targetId"].as_str())
        .ok_or("o navegador não abriu uma página")?.to_string();
    let anexo = pedir!("Target.attachToTarget", json!({ "targetId": alvo, "flatten": true })).ok_or("o navegador fechou")?;
    sessao_cdp = Some(anexo["result"]["sessionId"].as_str().ok_or("sem sessão da página")?.to_string());

    /* OS COOKIES SÃO GUARDADOS AQUI, E NÃO SÓ NO PERFIL DO CHROME. O Chrome grava os
     * cookies no disco de tempos em tempos, e a janela do login era fechada no instante
     * em que o token aparecia: o login nunca chegava ao disco, a renovação silenciosa
     * abria a loja deslogada e a biblioteca ficava parada na lista do primeiro dia.
     * Na renovação eles voltam para o navegador antes de a loja abrir. */
    if silencioso {
        let guardados = ler_sessao().map(|s| s.cookies).unwrap_or_default();
        if !guardados.is_empty() {
            let _ = pedir!("Network.setCookies", json!({ "cookies": guardados }));
            let _ = pedir!("Page.navigate", json!({ "url": EXPLORE_URL }));
        }
    }
    let limite = if silencioso { Duration::from_secs(25) } else { Duration::from_secs(20 * 60) };
    let mut mandou_explorar = false;
    loop {
        tokio::time::sleep(Duration::from_millis(800)).await;
        let Some(v) = pedir!("Runtime.evaluate", json!({ "expression": LER_TOKEN, "returnByValue": true })) else {
            return Ok(1); // a pessoa fechou a janela
        };
        let (url, achou) = token_da_pagina(v["result"]["result"]["value"].as_str().unwrap_or(""));
        if let Some(mut s) = achou {
            if let Some(c) = pedir!("Network.getCookies", json!({ "urls": DOMINIOS_DO_LOGIN })) {
                s.cookies = cookies_a_guardar(&c["result"]["cookies"]);
            }
            salvar_sessao(&s)?;
            // Fechar com calma: o Chrome ainda grava o perfil ao sair.
            let _ = pedir!("Browser.close", json!({}));
            if tokio::time::timeout(Duration::from_secs(8), filho.wait()).await.is_err() {
                let _ = filho.kill().await;
            }
            return Ok(0);
        }
        if silencioso && url.contains("/login") {
            // O cookie também morreu: só com a pessoa.
            let _ = pedir!("Browser.close", json!({}));
            return Ok(1);
        }
        // Logado numa página da loja que não traz a configuração: vai para a que traz.
        if !mandou_explorar && url.starts_with("https://store.steampowered.com") && !url.contains("/login") && !url.contains("/explore") {
            mandou_explorar = true;
            let _ = pedir!("Page.navigate", json!({ "url": EXPLORE_URL }));
        }
        if inicio.elapsed() > limite {
            let _ = pedir!("Browser.close", json!({}));
            return Ok(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_os_cookies_do_jeito_que_o_navegador_aceita() {
        let lidos = serde_json::json!([
            { "name": "steamLoginSecure", "value": "abc", "domain": "store.steampowered.com", "path": "/", "expires": 1900000000.5, "size": 20, "httpOnly": true, "secure": true, "session": false, "sameSite": "None", "priority": "Medium" },
            { "name": "sessionid", "value": "x", "domain": "store.steampowered.com", "path": "/", "expires": -1, "size": 10, "httpOnly": false, "secure": true, "session": true },
            { "name": "sem-valor", "domain": "store.steampowered.com" },
        ]);
        let guardados = cookies_a_guardar(&lidos);
        assert_eq!(guardados.len(), 2);
        assert_eq!(guardados[0]["expires"], 1900000000.5);
        assert_eq!(guardados[0]["sameSite"], "None");
        assert!(guardados[0].get("size").is_none() && guardados[0].get("session").is_none());
        assert!(guardados[1].get("expires").is_none(), "cookie de sessão não ganha validade");
        // A sessão antiga, sem cookies, continua abrindo.
        let antiga: Sessao = serde_json::from_str(r#"{"steamid":"1","token":"t"}"#).unwrap();
        assert!(antiga.cookies.is_empty());
    }

    #[test]
    fn a_velocidade_da_steam_nao_some_entre_os_saltos() {
        // A Steam publica os bytes aos saltos: dois tiques iguais seguidos não são "parado".
        let j: std::collections::VecDeque<(u64, u64)> = [(0, 0), (1000, 50_000_000), (2000, 50_000_000), (3000, 50_000_000)].into_iter().collect();
        assert_eq!(velocidade_na_janela(&j), 50_000_000 / 3);
        assert_eq!(velocidade_na_janela(&std::collections::VecDeque::from([(5, 9)])), 0);
    }

    #[test]
    fn o_manifesto_diz_o_que_a_steam_esta_baixando() {
        let acf = |flags: u32, feito: u64, total: u64| format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"367520\"\n\t\"name\"\t\t\"Hollow Knight\u{2122}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"{total}\"\n\t\"BytesDownloaded\"\t\t\"{feito}\"\n}}\n");
        // Instalação nova, pela metade.
        let m = ler_manifesto(&acf(1026, 500, 1000)).unwrap();
        assert_eq!((m.appid, m.nome.as_str(), m.pct), (367_520, "Hollow Knight", 50.0));
        assert!(m.em_andamento() && !m.instalado() && !m.pausado() && !m.pronto());
        // Atualização de um jogo instalado, pausada.
        let m = ler_manifesto(&acf(4 | 2 | 512, 0, 1000)).unwrap();
        assert!(m.em_andamento() && m.instalado() && m.pausado() && !m.pronto());
        // Instalado e parado: não é download. Atualização só agendada (6) também não.
        assert!(ler_manifesto(&acf(4, 1000, 1000)).unwrap().pronto());
        assert!(!ler_manifesto(&acf(6, 0, 0)).unwrap().em_andamento());
        assert!(ler_manifesto("lixo").is_none());
    }

    #[test]
    fn download_parado_na_fila_diz_o_motivo() {
        // 1050: começado (1024) e na vez (8), como a Steam deixa o que ela mesma segurou.
        let base = Sinais { estado: 1050, parado: 9, esperou: true, ..Default::default() };
        // Recém-pedido: ainda é só a fila.
        assert_eq!(situacao(Sinais { estado: 2, esperou: false, jogo_aberto: true, ..base }), (Situacao::Fila, "na fila da Steam"));
        // Passada a carência sem baixar: com jogo aberto, é ele; com outro na vez, é o outro.
        for desligada in [false, true] { assert!(situacao(Sinais { jogo_aberto: true, desligada, ..base }).1.contains("jogo aberto")); }
        assert!(situacao(Sinais { outro: true, ..base }).1.contains("outro jogo"));
        assert_eq!(situacao(base), (Situacao::Fila, "na fila da Steam"));
        // A fila inteira pausada na Steam: o A retoma, então a linha é "PAUSADA".
        assert_eq!(situacao(Sinais { desligada: true, outro: true, ..base }), (Situacao::Pausada, "a fila da Steam está pausada"));
        // Fora da fila dela, só anda se alguém retomar; mas não no primeiro instante.
        assert_eq!(situacao(Sinais { estado: 1026, ..base }), (Situacao::Pausada, "pausado na Steam"));
        assert_eq!(situacao(Sinais { estado: 2, ..base }).0, Situacao::Pausada);
        assert_eq!(situacao(Sinais { estado: 1026, parado: 1, ..base }).0, Situacao::Fila);
        assert_eq!(situacao(Sinais { estado: 1024 | 512, parado: 1, ..base }).0, Situacao::Pausada);
        // Andando, o motivo não aparece (mesmo com jogo aberto: a pessoa pode ter liberado).
        let anda = Sinais { estado: 1050 | 256, parado: 0, jogo_aberto: true, ..base };
        assert_eq!(situacao(anda), (Situacao::Andando, "baixando"));
        assert_eq!(situacao(Sinais { instalando: true, ..anda }), (Situacao::Andando, "instalando"));
        assert!(situacao(Sinais { estado: anda.estado | 0x2_0000, ..anda }).1.contains("conferindo"));
    }

    /// Lidos da Steam em 26/12/2026, num download de 55 GB dela, com o `appmanifest` parado em
    /// 33% desde o começo (18.087.307.712 bytes).
    #[test]
    fn a_porcentagem_vem_da_steam_e_nao_do_manifesto_do_comeco() {
        let linha = |baixado: u64, gravado: u64| format!(
            r#"{{"status":"tick","at":1798277499476,"downloading_app_id":208650,"downloads_enabled":true,"apps":[{{"app_id":208650,"state":1306,"installed":false,"downloading":true,"paused":false,"progress":{{"live":true,"bytes_downloaded":{baixado},"bytes_to_download":55581186832,"bytes_staged":{gravado},"bytes_to_stage":59951936011,"overflow":false,"trusted":true}}}}]}}"#);
        let (antes, depois) = (ler_tiques(&linha(46_028_896_112, 49_330_430_402)), ler_tiques(&linha(46_148_088_880, 49_550_127_635)));
        let ((id, a), (_, b)) = (antes[0], depois[0]);
        assert_eq!((id, a.estado, a.da_vez, a.ligada, a.confiavel), (208_650, 1306, 208_650, true, true));
        let pct = |t: Tique| porcentagem(t.baixado, t.a_baixar, t.gravado, t.a_gravar);
        assert!((82.0..84.0).contains(&pct(a)) && pct(b) > pct(a), "{} {}", pct(a), pct(b));
        // O manifesto daquele mesmo instante: diz "em andamento", mas nem "correndo" nem quanto falta.
        let m = ler_manifesto("\"AppState\"\n{\n\t\"appid\"\t\t\"208650\"\n\t\"StateFlags\"\t\t\"1042\"\n\t\"SizeOnDisk\"\t\t\"0\"\n\t\"BytesToDownload\"\t\t\"55581186832\"\n\t\"BytesDownloaded\"\t\t\"18087307712\"\n\t\"BytesToStage\"\t\t\"59951936011\"\n\t\"BytesStaged\"\t\t\"19173474600\"\n}\n").unwrap();
        assert!(m.em_andamento() && m.flags & RODANDO == 0 && m.pct < 33.0);
        // Por isso ele não pode ser tomado por pausado: é o que decide ouvir a Steam.
        assert!(!m.pausado() && !m.ja_foi_instalado());
        // Outra linha do auxiliar não vira leitura.
        assert!(ler_tiques(r#"{"status":"error","message":"x"}"#).is_empty() && ler_tiques("lixo").is_empty());
    }

    #[test]
    fn a_atualizacao_de_um_jogo_nunca_e_cancelada_como_download_novo() {
        let acf = |flags: u32, disco: u64| ler_manifesto(&format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"1\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"SizeOnDisk\"\t\t\"{disco}\"\n}}\n")).unwrap();
        assert!(!acf(1026, 0).ja_foi_instalado(), "download novo, com o que já veio na pasta de download");
        assert!(acf(1542, 9_000).ja_foi_instalado() && acf(6, 9_000).ja_foi_instalado());
        // A Steam tirou o "instalado", mas há um jogo no disco: também não se apaga.
        assert!(acf(1026, 9_000).ja_foi_instalado());
    }

    #[test]
    fn a_steam_que_recusa_a_ordem_diz_por_que() {
        assert_eq!(resposta_da_ordem("{\"status\":\"app\",\"result\":0}\n"), Ok(()));
        assert!(resposta_da_ordem(r#"{"status":"app","result":1}"#).unwrap_err().contains("(1)"));
        assert_eq!(resposta_da_ordem(r#"{"status":"error","message":"esta versao da Steam nao tem mais UninstallApp"}"#).unwrap_err(), "esta versao da Steam nao tem mais UninstallApp");
        assert!(resposta_da_ordem("").is_err() && resposta_da_ordem(r#"{"status":"app"}"#).is_err());
    }

    #[test]
    fn retomar_acorda_so_quem_espera_por_aquele_download() {
        let t = Instant::now();
        assert!(!esperar_chamado(7_001, Duration::from_millis(30)), "ninguém chamou");
        let outro = std::thread::spawn(|| esperar_chamado(7_003, Duration::from_millis(400)));
        let espera = std::thread::spawn(|| esperar_chamado(7_002, Duration::from_secs(20)));
        std::thread::sleep(Duration::from_millis(50));
        chamar(7_002);
        assert!(espera.join().unwrap() && !outro.join().unwrap());
        assert!(t.elapsed() < Duration::from_secs(10));
        // O chamado vale uma vez.
        assert!(!esperar_chamado(7_002, Duration::from_millis(10)));
    }

    #[test]
    fn a_barra_nao_para_enquanto_a_steam_grava() {
        // 20 MB baixados e 36 GB por gravar: a barra segue a gravação, e 100% é só do instalado.
        let (mb, gb) = (1u64 << 20, 1u64 << 30);
        assert!(porcentagem(20 * mb, 20 * mb, 0, 36 * gb) < 1.0);
        assert!((porcentagem(20 * mb, 20 * mb, 18 * gb, 36 * gb) - 50.0).abs() < 0.1);
        assert_eq!(porcentagem(20 * mb, 20 * mb, 36 * gb, 36 * gb), 99.0);
        assert_eq!((porcentagem(0, 0, 0, 0), porcentagem(500, 1000, 0, 0)), (0.0, 50.0));
    }

    #[test]
    fn a_steam_parada_por_um_erro_diz_qual() {
        assert!((0..=4).all(|n| motivo_da_parada(n).is_none()), "pausar não é erro");
        assert!(motivo_da_parada(12).unwrap().contains("espaço"));
        assert!(motivo_da_parada(35).unwrap().contains("35"));
    }

    #[test]
    fn le_o_token_so_com_a_pagina_logada() {
        let logado = serde_json::json!({
            "url": "https://store.steampowered.com/explore/",
            "cfg": r#"{"webapi_token":"abc123"}"#,
            "info": r#"{"logged_in":true,"steamid":"76561198000000000"}"#,
        }).to_string();
        let (url, s) = token_da_pagina(&logado);
        assert!(url.contains("explore"));
        let s = s.expect("logado");
        assert_eq!(s.steamid, "76561198000000000");
        assert_eq!(s.token, "abc123");
        let deslogado = serde_json::json!({ "url": "https://store.steampowered.com/login/", "cfg": null, "info": null }).to_string();
        assert!(token_da_pagina(&deslogado).1.is_none());
        let sem_token = serde_json::json!({ "url": "x", "cfg": "{}", "info": r#"{"logged_in":true,"steamid":"1"}"# }).to_string();
        assert!(token_da_pagina(&sem_token).1.is_none());
    }
}

#[cfg(test)]
mod barra_ao_vivo {
    use super::*;

    /// `cargo test o_ciclo_inteiro_na_steam -- --ignored --nocapture` com `VITRINE_TESTE_APPID`
    /// (um app da conta que NÃO esteja instalado): baixar, ver a porcentagem andar, pausar,
    /// retomar e cancelar, pelo mesmo serviço que a tela usa. Não sobra nada instalado.
    #[test]
    #[ignore = "baixa um app de verdade pela Steam desta máquina"]
    fn o_ciclo_inteiro_na_steam() {
        let appid: u32 = std::env::var("VITRINE_TESTE_APPID").expect("VITRINE_TESTE_APPID").parse().unwrap();
        let _ = auxiliar().expect("steam_achievements.exe ao lado do teste");
        assert!(manifesto(appid).is_none(), "o app {appid} já existe aqui: escolha outro");
        // Achado na Steam: o serviço não pediu este download, que é o caso que ficava parado.
        let achado = std::env::var_os("VITRINE_TESTE_ACHADO").is_some();
        let servico = Servico::start();
        let inicio = Instant::now();
        let mut visto = 0u64;
        let mut ultimo: Option<Andamento> = None;
        // Espera até a linha ficar como se quer, contando cada mudança dela.
        let mut ate = |o_que: &str, prazo: u64, quer: &dyn Fn(Option<&Andamento>) -> bool| {
            let desde = Instant::now();
            let mut mudancas = 0u32;
            loop {
                if let Some(r) = servico.poll(&mut visto) {
                    let novo = r.downloads.get(&appid).cloned();
                    if novo != ultimo {
                        mudancas += 1;
                        println!("{:>6.1}s {}", inicio.elapsed().as_secs_f32(), novo.as_ref().map_or("(sem linha)".into(), |a| format!("{:.2}% {} MB/s, faltam {} MB, pausado={} fila={} fim={:?} | {}", a.pct, a.bytes_por_segundo >> 20, a.restam >> 20, a.pausado, a.na_fila, a.fim, a.etapa)));
                    }
                    ultimo = novo;
                }
                if quer(ultimo.as_ref()) {
                    println!("       -> {o_que} em {:.1}s, {mudancas} mudanças", desde.elapsed().as_secs_f32());
                    return ultimo.clone();
                }
                assert!(desde.elapsed().as_secs() < prazo, "{o_que}: não aconteceu em {prazo}s; manifesto {:?}", manifesto(appid));
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        if achado {
            let steam = crate::installed::steam_root().unwrap().to_string_lossy().into_owned();
            mandar(&auxiliar().unwrap(), &steam, appid, "install").expect("instalar");
        } else {
            servico.send(Comando::Baixar(appid));
        }
        let a = ate("baixando", 90, &|a| a.is_some_and(|a| a.pct > 1.0 && !a.pausado && a.bytes_por_segundo > 0)).unwrap();
        let b = ate("a porcentagem anda", 30, &|b| b.is_some_and(|b| b.pct > a.pct + 3.0)).unwrap();
        servico.send(Comando::Pausar(appid, true));
        let c = ate("pausado", 20, &|a| a.is_some_and(|a| a.pausado)).unwrap();
        assert!(c.pct >= b.pct - 0.5, "pausar guarda o que já veio");
        // `VITRINE_TESTE_PAUSA` acima de 30 s: o auxiliar já fechou, e quem conta é o manifesto.
        let pausa = std::env::var("VITRINE_TESTE_PAUSA").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
        std::thread::sleep(Duration::from_secs(pausa));
        assert_eq!(escuta().is_none(), pausa > OUVE_PARADO as u64 + 3, "o auxiliar só fica aberto enquanto serve");
        let parado = ate("continua pausado", 5, &|a| a.is_some_and(|a| a.pausado && a.bytes_por_segundo == 0)).unwrap();
        println!("       manifesto na pausa: {:?}", manifesto(appid));
        servico.send(Comando::Pausar(appid, false));
        ate("retomou de onde parou", 40, &|a| a.is_some_and(|a| !a.pausado && !a.na_fila && a.pct > parado.pct + 1.0));
        if pausa > OUVE_PARADO as u64 {
            // Pausado aqui e retomado na janela da Steam: a linha volta a andar sozinha.
            servico.send(Comando::Pausar(appid, true));
            let c = ate("pausado de novo", 20, &|a| a.is_some_and(|a| a.pausado)).unwrap();
            std::thread::sleep(Duration::from_secs(pausa));
            mandar(&auxiliar().unwrap(), &crate::installed::steam_root().unwrap().to_string_lossy(), appid, "resume").expect("retomar por fora");
            ate("retomado por fora", 40, &|a| a.is_some_and(|a| !a.pausado && a.pct > c.pct + 1.0));
        }
        servico.send(Comando::Cancelar(appid));
        ate("a linha sai", 20, &|a| a.is_none());
        let desde = Instant::now();
        while manifesto(appid).is_some() {
            assert!(desde.elapsed().as_secs() < 60, "o download cancelado ainda está na Steam: {:?}", manifesto(appid));
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("       -> sem manifesto em {:.1}s", desde.elapsed().as_secs_f32());
        std::thread::sleep(Duration::from_secs(9));
        ate("e não volta", 1, &|a| a.is_none());
    }
}
