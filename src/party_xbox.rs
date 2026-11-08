//! A party do Xbox, com voz: `vitrine.exe --party-voz`.
//!
//! O PROTOCOLO É O DO XODUS NEXUS (domsvoboda/xodus-nexus e nexus-backend, GPL-3.0):
//! - o socket `wss://chat.xboxlive.com/.../chat/connect` dá o `connectionId` e o
//!   `serverNonce` (mensagem `WhoAmI`) e avisa mudanças na party (`ShoulderTap`);
//! - `xodus-cli native-social party` cria, entra, aceita convite, convida e sai, levando a
//!   oferta WebRTC; a resposta do relay do Xbox chega no documento da party;
//! - o WebRTC (um canal `control` e 16 trilhas de áudio Opus) roda no WebView2, que é o
//!   mesmo Chromium que o Nexus usa no Electron (`party_voz.html`).
//!
//! UM PROCESSO À PARTE, como o login (`login_janela`): o WebView2 precisa do laço de
//! janelas dele. A Vitrine manda comandos por linha na entrada (`{"op":"criar"}`...) e lê o
//! estado por linha na saída.

use std::io::{BufRead, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Em que pé está a party, como a Vitrine a desenha.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Fase {
    #[default]
    Nenhuma,
    Conectando,
    Conectada,
    Erro,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    pub fase: Fase,
    pub id: String,
    /// Os XUIDs na party (o documento do Xbox), sem esta conta.
    pub membros: Vec<String>,
    /// Quem está com o áudio ligado no relay agora.
    pub falando_com: Vec<String>,
    pub mudo: bool,
    /// O Windows não tem microfone: a party segue, só ouvindo.
    pub sem_mic: bool,
    pub tocando_audio: bool,
    pub erro: String,
}

impl Estado {
    pub fn ativa(&self) -> bool {
        matches!(self.fase, Fase::Conectando | Fase::Conectada)
    }
}

/* ------------------------------------------------------------------------ */
/* O lado da Vitrine                                                        */
/* ------------------------------------------------------------------------ */

/// O processo da party, aberto no primeiro uso.
pub struct Party {
    filho: Option<(std::process::Child, std::process::ChildStdin)>,
    estado: Arc<Mutex<(u64, Estado)>>,
}

impl Default for Party {
    fn default() -> Self {
        Self { filho: None, estado: Arc::default() }
    }
}

impl Party {
    fn abrir(&mut self) -> Result<(), String> {
        if let Some((f, _)) = self.filho.as_mut() {
            if f.try_wait().ok().flatten().is_none() {
                return Ok(());
            }
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut filho = std::process::Command::new(exe)
            .arg("--party-voz")
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdin = filho.stdin.take().ok_or("sem entrada")?;
        let saida = filho.stdout.take().ok_or("sem saída")?;
        let estado = self.estado.clone();
        std::thread::spawn(move || {
            for linha in std::io::BufReader::new(saida).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&linha) else { continue };
                let novo = estado_de(&v);
                let mut e = estado.lock().unwrap_or_else(|e| e.into_inner());
                if e.1 != novo {
                    e.1 = novo;
                    e.0 += 1;
                    crate::wake::notify();
                }
            }
            let mut e = estado.lock().unwrap_or_else(|e| e.into_inner());
            if e.1.ativa() {
                e.1 = Estado { fase: Fase::Erro, erro: "A party fechou.".into(), ..Default::default() };
                e.0 += 1;
                crate::wake::notify();
            }
        });
        self.filho = Some((filho, stdin));
        Ok(())
    }

    fn enviar(&mut self, comando: Value) {
        if let Err(e) = self.abrir() {
            let mut s = self.estado.lock().unwrap_or_else(|e| e.into_inner());
            s.1 = Estado { fase: Fase::Erro, erro: format!("A party não abriu: {e}"), ..Default::default() };
            s.0 += 1;
            return;
        }
        let ok = self.filho.as_mut().is_some_and(|(_, stdin)| writeln!(stdin, "{comando}").and_then(|_| stdin.flush()).is_ok());
        if !ok {
            self.filho = None;
        }
    }

    /// Cria uma party (e convida `xuid`, se veio).
    pub fn criar(&mut self, convidar: Option<&str>) {
        self.enviar(json!({"op": "criar", "convidar": convidar}));
    }
    /// Aceita um convite: o `handle` do convite de party.
    pub fn aceitar(&mut self, convite: &str) {
        self.enviar(json!({"op": "aceitar", "convite": convite}));
    }
    pub fn convidar(&mut self, xuid: &str) {
        self.enviar(json!({"op": "convidar", "xuid": xuid}));
    }
    pub fn sair(&mut self) {
        if self.filho.is_some() {
            self.enviar(json!({"op": "sair"}));
        }
    }
    pub fn mudo(&mut self, mudo: bool) {
        self.enviar(json!({"op": "mudo", "valor": mudo}));
    }
    /// Toca um áudio gravado na party (diagnóstico).
    pub fn falar(&mut self, wav: &Path) {
        self.enviar(json!({"op": "falar", "wav": wav}));
    }

    pub fn poll(&self, visto: &mut u64) -> Option<Estado> {
        let e = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        if e.0 == *visto {
            return None;
        }
        *visto = e.0;
        Some(e.1.clone())
    }
}

impl Drop for Party {
    fn drop(&mut self) {
        if let Some((mut f, mut stdin)) = self.filho.take() {
            let _ = writeln!(stdin, "{}", json!({"op": "sair"}));
            let _ = stdin.flush();
            drop(stdin);
            std::thread::sleep(std::time::Duration::from_millis(800));
            let _ = f.kill();
        }
    }
}

fn estado_de(v: &Value) -> Estado {
    let lista = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    Estado {
        fase: match v["fase"].as_str() {
            Some("conectando") => Fase::Conectando,
            Some("conectada") => Fase::Conectada,
            Some("erro") => Fase::Erro,
            _ => Fase::Nenhuma,
        },
        id: v["id"].as_str().unwrap_or_default().to_owned(),
        membros: lista("membros"),
        falando_com: lista("audio"),
        mudo: v["mudo"].as_bool().unwrap_or(true),
        sem_mic: v["sem_mic"].as_bool().unwrap_or(false),
        tocando_audio: v["tocando"].as_bool().unwrap_or(false),
        erro: v["erro"].as_str().unwrap_or_default().to_owned(),
    }
}

/* ------------------------------------------------------------------------ */
/* O processo da party                                                      */
/* ------------------------------------------------------------------------ */

/// O `xodus-cli native-social listen`: a sessão do Xbox fica aberta entre os pedidos.
struct Canal {
    cli: PathBuf,
    vivo: Option<(std::process::Child, std::process::ChildStdin, std::io::BufReader<std::process::ChildStdout>)>,
    id: u64,
}

impl Canal {
    fn pedir(&mut self, args: &[&str], entrada: Option<&str>) -> Result<Value, String> {
        for _ in 0..2 {
            if self.vivo.is_none() {
                let mut f = std::process::Command::new(&self.cli)
                    .args(["native-social", "listen"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|e| e.to_string())?;
                let i = f.stdin.take().ok_or("sem entrada")?;
                let o = std::io::BufReader::new(f.stdout.take().ok_or("sem saída")?);
                self.vivo = Some((f, i, o));
            }
            self.id += 1;
            let linha = json!({"id": self.id, "args": args, "input": entrada}).to_string();
            let Some((_, i, o)) = self.vivo.as_mut() else { continue };
            let mut resposta = String::new();
            if writeln!(i, "{linha}").and_then(|_| i.flush()).is_err() || o.read_line(&mut resposta).map_or(true, |n| n == 0) {
                if let Some((mut f, _, _)) = self.vivo.take() {
                    let _ = f.kill();
                }
                continue;
            }
            let v: Value = serde_json::from_str(&resposta).map_err(|_| "resposta inválida do Xbox".to_string())?;
            return if v["ok"] == true { Ok(v["result"].clone()) } else { Err(v["stage"].as_str().unwrap_or("o Xbox recusou").to_owned()) };
        }
        Err("o Xbox não respondeu".into())
    }
}

/// O que chega ao trabalhador da party.
enum Pedido {
    /// Uma linha da Vitrine.
    Vitrine(Value),
    /// Uma mensagem da página (WebRTC).
    Pagina(Value),
    /// O socket de chat: a party mudou, ou esta conta saiu dela.
    Mudou,
    Expulso,
    SocketCaiu,
}

/// O Chrome (ou Edge, ou Brave) instalado: o WebRTC da party roda nele.
fn navegador() -> Option<PathBuf> {
    let raizes: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var_os(v).map(PathBuf::from)).collect();
    [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"]
        .iter()
        .flat_map(|c| raizes.iter().map(move |r| r.join(c)))
        .find(|p| p.is_file())
}

/// O endereço da página: `localhost` é contexto seguro (microfone) e o CDP a serve
/// direto, sem servidor de verdade.
const PAGINA: &str = "http://localhost:47391/party";
const PONTE: &str = "__party";

/// O Chrome da party: encerrado em qualquer saída (`process::exit` não roda os `Drop`).
static CHROME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn encerrar(codigo: i32) -> ! {
    let pid = CHROME.load(std::sync::atomic::Ordering::Relaxed);
    if pid != 0 {
        let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(CREATE_NO_WINDOW).output();
    }
    std::process::exit(codigo)
}

/* O WEBVIEW2 NÃO SERVE AQUI: numa máquina sem o Edge ele não abre ("Package dependency
 * criteria could not be resolved"), como no login (login_janela). O Chrome instalado,
 * pelo DevTools, roda o mesmo WebRTC. Com janela (fora da tela e minimizada) e não
 * headless: no headless o Chrome não toca áudio. */
pub fn run() -> ! {
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { std::process::exit(2) };
    let codigo = rt.block_on(async {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Pedido>();
        let (js_tx, js_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for linha in std::io::stdin().lock().lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str::<Value>(&linha) {
                        let _ = tx.send(Pedido::Vitrine(v));
                    }
                }
                // A Vitrine fechou: sai da party e fecha.
                let _ = tx.send(Pedido::Vitrine(json!({"op": "sair"})));
                std::thread::sleep(std::time::Duration::from_millis(2500));
                encerrar(0);
            });
        }
        tokio::spawn(trabalhador(rx, tx.clone(), js_tx));
        match navegar(js_rx, tx).await {
            Ok(()) => 0,
            Err(e) => {
                emitir(&json!({"fase": "erro", "erro": format!("O áudio da party não abriu: {e}")}));
                2
            }
        }
    });
    encerrar(codigo)
}

async fn navegar(mut js: tokio::sync::mpsc::UnboundedReceiver<String>, tx: tokio::sync::mpsc::UnboundedSender<Pedido>) -> Result<(), String> {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let exe = navegador().ok_or("não há Chrome, Edge nem Brave instalado")?;
    let perfil = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("party-chrome");
    let _ = std::fs::create_dir_all(&perfil);
    let porta = perfil.join("DevToolsActivePort");
    let _ = std::fs::remove_file(&porta);
    let mut filho = tokio::process::Command::new(&exe)
        .args([
            "--remote-debugging-port=0".to_string(),
            format!("--user-data-dir={}", perfil.display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--disable-extensions".into(),
            "--disable-sync".into(),
            "--disable-default-apps".into(),
            "--disable-background-timer-throttling".into(),
            "--disable-renderer-backgrounding".into(),
            "--disable-backgrounding-occluded-windows".into(),
            "--use-fake-ui-for-media-stream".into(),
            "--autoplay-policy=no-user-gesture-required".into(),
            "--window-position=-32000,-32000".into(),
            "--window-size=320,240".into(),
            "--app=about:blank".into(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("não abri o navegador: {e}"))?;
    CHROME.store(filho.id().unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
    let inicio = std::time::Instant::now();
    let ws_url = loop {
        if let Ok(texto) = std::fs::read_to_string(&porta) {
            let mut l = texto.lines();
            if let (Some(p), Some(c)) = (l.next(), l.next()) {
                break format!("ws://127.0.0.1:{}{}", p.trim(), c.trim());
            }
        }
        if inicio.elapsed() > std::time::Duration::from_secs(30) {
            return Err("o navegador não respondeu".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    let (ws, _) = tokio_tungstenite::connect_async(&ws_url).await.map_err(|e| format!("DevTools: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let mut proximo = 1u64;
    let mut sessao: Option<String> = None;
    macro_rules! enviar {
        ($metodo:expr, $params:expr) => {{
            let id = proximo;
            proximo += 1;
            let mut msg = json!({ "id": id, "method": $metodo, "params": $params });
            if let Some(s) = &sessao { msg["sessionId"] = json!(s); }
            sink.send(Message::Text(msg.to_string())).await.map_err(|e| e.to_string())?;
            id
        }};
    }
    let pedido_alvos = enviar!("Target.getTargets", json!({}));
    let (mut pedido_anexo, mut pedido_janela) = (0u64, 0u64);
    let html = include_str!("party_voz.html");
    loop {
        tokio::select! {
            m = stream.next() => {
                let Some(m) = m else { break };
                let Ok(Message::Text(texto)) = m else { continue };
                let Ok(v) = serde_json::from_str::<Value>(&texto) else { continue };
                if let Some(id) = v["id"].as_u64() {
                    if id == pedido_alvos {
                        let alvo = v["result"]["targetInfos"].as_array().and_then(|a| a.iter().find(|t| t["type"] == "page")).and_then(|t| t["targetId"].as_str()).ok_or("o navegador não abriu uma página")?.to_string();
                        pedido_anexo = enviar!("Target.attachToTarget", json!({"targetId": alvo, "flatten": true}));
                        pedido_janela = enviar!("Browser.getWindowForTarget", json!({"targetId": alvo}));
                    } else if id == pedido_janela {
                        if let Some(w) = v["result"]["windowId"].as_u64() {
                            let s = sessao.take();
                            enviar!("Browser.setWindowBounds", json!({"windowId": w, "bounds": {"windowState": "minimized"}}));
                            sessao = s;
                        }
                    } else if id == pedido_anexo {
                        sessao = Some(v["result"]["sessionId"].as_str().ok_or("sem sessão da página")?.to_string());
                        enviar!("Runtime.enable", json!({}));
                        enviar!("Runtime.addBinding", json!({"name": PONTE}));
                        enviar!("Fetch.enable", json!({"patterns": [{"urlPattern": format!("{PAGINA}*"), "requestStage": "Request"}]}));
                        enviar!("Page.navigate", json!({"url": PAGINA}));
                    }
                    continue;
                }
                let params = &v["params"];
                match v["method"].as_str().unwrap_or("") {
                    "Fetch.requestPaused" => {
                        use base64::Engine;
                        let rid = params["requestId"].as_str().unwrap_or("").to_string();
                        enviar!("Fetch.fulfillRequest", json!({"requestId": rid, "responseCode": 200,
                            "responseHeaders": [{"name": "Content-Type", "value": "text/html; charset=utf-8"}],
                            "body": base64::engine::general_purpose::STANDARD.encode(html)}));
                    }
                    "Runtime.bindingCalled" if params["name"] == PONTE => {
                        if let Ok(p) = serde_json::from_str::<Value>(params["payload"].as_str().unwrap_or("")) {
                            let _ = tx.send(Pedido::Pagina(p));
                        }
                    }
                    "Runtime.consoleAPICalled" | "Runtime.exceptionThrown" => {
                        eprintln!("party (página): {}", params);
                    }
                    "Inspector.detached" | "Target.targetCrashed" => break,
                    _ => {}
                }
            }
            j = js.recv() => {
                let Some(j) = j else { break };
                enviar!("Runtime.evaluate", json!({"expression": j}));
            }
        }
    }
    let _ = filho.start_kill();
    Err("o navegador fechou".into())
}

fn emitir(e: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{e}");
    let _ = out.flush();
}

fn url_codificar(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// O socket de chat: `WhoAmI` → (connectionId, serverNonce); depois só avisa a party.
async fn abrir_chat(xuid: &str, chave: &str, tx: tokio::sync::mpsc::UnboundedSender<Pedido>) -> Result<(String, String, tokio::task::JoinHandle<()>), String> {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
    let url = format!("wss://chat.xboxlive.com/users/xuid({xuid})/chat/connect?AuthKey={}", url_codificar(chave));
    let mut req = url.into_client_request().map_err(|_| "endereço do chat inválido")?;
    req.headers_mut().insert("Sec-WebSocket-Protocol", "chat".parse().unwrap());
    let (ws, _) = tokio::time::timeout(std::time::Duration::from_secs(20), tokio_tungstenite::connect_async(req))
        .await
        .map_err(|_| "o chat do Xbox não respondeu")?
        .map_err(|_| "o chat do Xbox recusou a conexão")?;
    let (mut envio, mut chegada) = ws.split();
    envio.send(Message::Text(json!({"clientSeqNum": 1, "channel": {"type": "System"}, "messageType": "WhoAmI"}).to_string())).await.map_err(|_| "o chat caiu")?;
    let fim = tokio::time::Instant::now() + std::time::Duration::from_secs(20);
    let (conexao, nonce) = loop {
        let m = tokio::time::timeout_at(fim, chegada.next()).await.map_err(|_| "o chat do Xbox não se identificou")?;
        let Some(Ok(Message::Text(t))) = m else {
            if matches!(m, Some(Ok(_))) { continue; }
            return Err("o chat caiu antes de se identificar".into());
        };
        let v: Value = serde_json::from_str(&t).unwrap_or_default();
        if v["channel"]["type"] == "System" && v["messageType"] == "WhoAmI" {
            let (Some(c), Some(n)) = (v["connectionId"].as_str(), v["serverNonce"].as_str()) else { return Err("o chat não mandou a identidade".into()) };
            break (c.to_owned(), n.to_owned());
        }
    };
    envio.send(Message::Text(json!({"clientSeqNum": 2, "channel": {"type": "Party", "id": xuid}, "messageType": "JoinChannel"}).to_string())).await.map_err(|_| "o chat caiu")?;
    let eu = xuid.to_owned();
    let tarefa = tokio::spawn(async move {
        let _envio = envio;
        while let Some(Ok(m)) = chegada.next().await {
            let Message::Text(t) = m else { continue };
            let v: Value = serde_json::from_str(&t).unwrap_or_default();
            if v["channel"]["type"] == "Party" && v["channel"]["id"] == eu.as_str() && v["messageType"] == "Party" {
                match v["payload"]["type"].as_str() {
                    Some("ShoulderTap") => { let _ = tx.send(Pedido::Mudou); }
                    Some("Kicked") => { let _ = tx.send(Pedido::Expulso); }
                    _ => {}
                }
            }
        }
        let _ = tx.send(Pedido::SocketCaiu);
    });
    Ok((conexao, nonce, tarefa))
}

#[derive(Default)]
struct Sessao {
    conta: String,
    eu: String,
    party: String,
    membros: Vec<String>,
    audio: Vec<String>,
    conectada: bool,
    conectando: bool,
    mudo: bool,
    sem_mic: bool,
    tocando: bool,
    erro: String,
    convidar: Vec<String>,
    chat: Option<tokio::task::JoinHandle<()>>,
}

impl Sessao {
    fn publicar(&self) {
        let fase = if self.conectada { "conectada" } else if self.conectando { "conectando" } else if !self.erro.is_empty() { "erro" } else { "nenhuma" };
        emitir(&json!({"fase": fase, "id": self.party, "membros": self.membros.iter().filter(|m| **m != self.eu).collect::<Vec<_>>(),
            "audio": self.audio, "mudo": self.mudo, "sem_mic": self.sem_mic, "tocando": self.tocando, "erro": self.erro}));
    }
    fn limpar(&mut self) {
        if let Some(t) = self.chat.take() {
            t.abort();
        }
        let conta = std::mem::take(&mut self.conta);
        let eu = std::mem::take(&mut self.eu);
        *self = Sessao { conta, eu, mudo: true, ..Default::default() };
    }
}

fn membros_do(doc: &Value) -> Vec<String> {
    doc["members"].as_array().map(|a| a.iter().filter_map(|m| m["xuid"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

async fn trabalhador(mut rx: tokio::sync::mpsc::UnboundedReceiver<Pedido>, tx: tokio::sync::mpsc::UnboundedSender<Pedido>, janela: tokio::sync::mpsc::UnboundedSender<String>) {
    let Some(cli) = std::env::var_os("VITRINE_XODUS_CLI").map(PathBuf::from).or_else(crate::xbox_loja::ferramenta) else {
        emitir(&json!({"fase": "erro", "erro": "falta o xodus-cli; reinstale a Vitrine"}));
        return;
    };
    let canal = Arc::new(Mutex::new(Canal { cli, vivo: None, id: 0 }));
    let pedir = |args: Vec<String>, entrada: Option<String>| {
        let canal = canal.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                canal.lock().unwrap_or_else(|e| e.into_inner()).pedir(&a, entrada.as_deref())
            })
            .await
            .unwrap_or_else(|_| Err("o Xbox não respondeu".into()))
        }
    };
    let party_rpc = |conta: String, mut corpo: Value| {
        corpo["account"] = json!(conta);
        let entrada = corpo.to_string();
        let pedir = pedir.clone();
        async move { pedir(vec!["party".into()], Some(entrada)).await.map(|v| v["result"].clone()) }
    };
    let eval = |js: String| {
        let _ = janela.send(js);
    };
    let responder = |id: u64, ok: bool, valor: Value| {
        let _ = janela.send(format!("window.__resposta({id},{ok},{valor})"));
    };
    let mut s = Sessao { mudo: true, ..Default::default() };
    let mut pronta = false;
    let mut fila: Vec<String> = Vec::new();
    s.publicar();

    while let Some(p) = rx.recv().await {
        match p {
            Pedido::Vitrine(v) => {
                let js = match v["op"].as_str() {
                    Some("criar") => {
                        if let Some(x) = v["convidar"].as_str() { s.convidar.push(x.to_owned()); }
                        if s.conectada || s.conectando { None } else { s.erro.clear(); s.conectando = true; s.publicar(); Some("voz.start()".to_string()) }
                    }
                    Some("aceitar") => {
                        let c = v["convite"].as_str().unwrap_or_default();
                        s.limpar();
                        s.conectando = true;
                        s.publicar();
                        Some(format!("voz.accept({})", json!(c)))
                    }
                    Some("convidar") => {
                        let x = v["xuid"].as_str().unwrap_or_default().to_owned();
                        if s.conectada && !s.party.is_empty() {
                            if let Err(e) = party_rpc(s.conta.clone(), json!({"operation": "invite", "partyId": s.party, "xuid": x})).await {
                                s.erro = format!("O convite não foi: {e}");
                                s.publicar();
                            }
                            None
                        } else {
                            s.convidar.push(x);
                            if s.conectando { None } else { s.erro.clear(); s.conectando = true; s.publicar(); Some("voz.start()".to_string()) }
                        }
                    }
                    Some("sair") => Some("voz.leave()".to_string()),
                    Some("mudo") => Some(format!("voz.setMuted({})", v["valor"].as_bool().unwrap_or(true))),
                    Some("falar") => {
                        use base64::Engine;
                        v["wav"].as_str().and_then(|w| std::fs::read(w).ok()).map(|b| format!("voz.falar('{}')", base64::engine::general_purpose::STANDARD.encode(b)))
                    }
                    _ => None,
                };
                if let Some(js) = js {
                    if pronta { eval(js) } else { fila.push(js) }
                }
            }
            Pedido::Pagina(v) => {
                let id = v["id"].as_u64().unwrap_or(0);
                match v["t"].as_str() {
                    Some("pronta") => {
                        pronta = true;
                        for js in fila.drain(..) { eval(js); }
                    }
                    Some("estado") => {
                        let e = &v["estado"];
                        s.mudo = e["muted"].as_bool().unwrap_or(true);
                        s.tocando = e["falando"].as_bool().unwrap_or(false);
                        s.sem_mic = e["semMic"].as_bool().unwrap_or(false);
                        s.audio = e["peers"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
                        if let Some(erro) = e["error"].as_str() { s.erro = erro.to_owned(); s.conectando = false; s.conectada = false; }
                        s.publicar();
                    }
                    Some("iniciar") => {
                        let r: Result<Value, String> = async {
                            // A conta e o socket de chat (connectionId e serverNonce da oferta).
                            let auth = pedir(vec!["chat-auth".into()], None).await?;
                            let (Some(conta), Some(xuid), Some(chave)) = (auth["account"].as_str(), auth["xuid"].as_str(), auth["authKey"].as_str()) else {
                                return Err("o Xbox não deu a chave do chat".into());
                            };
                            s.conta = conta.to_owned();
                            s.eu = xuid.to_owned();
                            let (conexao, nonce, tarefa) = abrir_chat(xuid, chave, tx.clone()).await?;
                            s.chat = Some(tarefa);
                            let mut corpo = json!({"offer": v["offer"], "connectionId": conexao, "serverNonce": nonce});
                            corpo["operation"] = if let Some(c) = v["inviteId"].as_str() {
                                corpo["inviteId"] = json!(c);
                                json!("accept-invite")
                            } else if let Some(p) = v["partyId"].as_str() {
                                corpo["partyId"] = json!(p);
                                json!("join")
                            } else {
                                json!("create")
                            };
                            let mut doc = party_rpc(s.conta.clone(), corpo).await?;
                            let party = doc["id"].as_str().unwrap_or_default().to_owned();
                            s.party = party.clone();
                            s.membros = membros_do(&doc);
                            s.publicar();
                            // A resposta do relay aparece no documento em alguns segundos.
                            let fim = std::time::Instant::now() + std::time::Duration::from_secs(30);
                            // Vazio é "ainda não": o relay aparece no documento em alguns segundos (como no Nexus).
                            while doc["transportResponse"].as_str().is_none_or(str::is_empty) && std::time::Instant::now() < fim {
                                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                doc = party_rpc(s.conta.clone(), json!({"operation": "get", "partyId": party})).await?;
                                s.membros = membros_do(&doc);
                            }
                            let bruto = doc["transportResponse"].clone();
                            let resposta: Value = match &bruto {
                                Value::String(t) => serde_json::from_str(t).ok(),
                                Value::Object(_) => Some(bruto.clone()),
                                _ => None,
                            }.ok_or("o Xbox não deu o relay de voz")?;
                            if resposta["status"] != "success" || resposta["sdpType"] != "answer" {
                                return Err("o Xbox recusou o relay de voz".into());
                            }
                            Ok(json!({"id": party, "answer": {"sdpType": resposta["sdpType"], "sdp": resposta["sdp"], "iceCandidates": resposta["iceCandidates"]}}))
                        }
                        .await;
                        match r {
                            Ok(valor) => responder(id, true, valor),
                            Err(e) => {
                                let id_party = std::mem::take(&mut s.party);
                                if !id_party.is_empty() {
                                    let _ = party_rpc(s.conta.clone(), json!({"operation": "leave", "partyId": id_party})).await;
                                }
                                responder(id, false, json!(e));
                            }
                        }
                    }
                    Some("confirmar") => {
                        s.conectando = false;
                        s.conectada = true;
                        s.erro.clear();
                        s.publicar();
                        responder(id, true, json!(true));
                        // O microfone liga ao entrar, como na party do console; sem microfone, só avisa.
                        eval("voz.setMuted(false)".into());
                        for x in std::mem::take(&mut s.convidar) {
                            if let Err(e) = party_rpc(s.conta.clone(), json!({"operation": "invite", "partyId": s.party, "xuid": x})).await {
                                s.erro = format!("O convite não foi: {e}");
                                s.publicar();
                            }
                        }
                    }
                    Some("permissao") => {
                        let x = v["xuid"].as_str().unwrap_or_default();
                        let ok = party_rpc(s.conta.clone(), json!({"operation": "voice-policy", "xuid": x})).await.map(|r| r["isAllowed"] == true).unwrap_or(false);
                        responder(id, true, json!(ok));
                    }
                    Some("sair") => {
                        if !s.party.is_empty() && !s.conta.is_empty() {
                            let _ = party_rpc(s.conta.clone(), json!({"operation": "leave", "partyId": s.party})).await;
                        }
                        let erro = std::mem::take(&mut s.erro);
                        s.limpar();
                        s.erro = erro;
                        s.publicar();
                        responder(id, true, json!(true));
                    }
                    _ => {}
                }
            }
            Pedido::Mudou => {
                if !s.party.is_empty() {
                    if let Ok(doc) = party_rpc(s.conta.clone(), json!({"operation": "get", "partyId": s.party})).await {
                        s.membros = membros_do(&doc);
                        s.publicar();
                    }
                }
            }
            Pedido::Expulso => {
                eval("voz.closeMedia()".into());
                s.limpar();
                s.erro = "Você saiu da party.".into();
                s.publicar();
            }
            Pedido::SocketCaiu => {
                if s.conectada {
                    s.erro = "O aviso da party caiu; saia e entre de novo.".into();
                    s.publicar();
                }
            }
        }
    }
}
