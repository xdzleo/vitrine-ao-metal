//! A janela do login de PC Windows: `vitrine.exe --login-xbox`.
//!
//! UM PROCESSO À PARTE, e não uma janela dentro da Vitrine: o WebView2 precisa de um laço de
//! janelas próprio (tao), e a Vitrine já tem o dela, Win32 e DirectX. Dois laços na mesma
//! thread brigam pela fila de mensagens. A Vitrine abre este processo, espera ele fechar e lê
//! a conta que ele guardou (ver `xbox_windows::entrar_pela_janela`).
//!
//! A pessoa digita a senha na própria página da Microsoft; a Vitrine nunca vê a senha. A página
//! é carregada como o Windows carrega (agente de usuário, cabeçalhos e o script de início de
//! `msa-device`), e responde por uma ponte (`XauLogin.postMessage`).
//!
//! Saída: 0 entrou, 1 a pessoa fechou, 2 erro.

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::{HeaderMap, HeaderName, HeaderValue};
use wry::{PageLoadEvent, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

use crate::xbox_windows::{self, PageReply, BRIDGE, FINISH_URL_PREFIX};

enum Pedido {
    Eval(String),
    Abrir(String),
    Fim(i32, String),
}

pub fn run() -> ! {
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => sair(2, &format!("sem runtime: {e}")),
    };
    // Registrar o dispositivo antes de mostrar a página: ela não serve sem ele.
    let page = match rt.block_on(xbox_windows::start()) {
        Ok(page) => page,
        Err(e) => sair(2, &format!("não consegui preparar o login: {e}")),
    };
    /* O CHROME INSTALADO PRIMEIRO. O WebView2 vem com o Edge, e numa máquina em que o Edge foi
     * removido ele não abre ("Package dependency criteria could not be resolved"), mesmo com o
     * registro do Windows dizendo que está instalado. */
    if let Some(chrome) = cdp::navegador() {
        match rt.block_on(cdp::login(&chrome, &page)) {
            Ok(codigo) => sair(codigo, ""),
            Err(e) => eprintln!("o login pelo Chrome falhou ({e}); tentando o WebView2"),
        }
    }

    let event_loop = EventLoopBuilder::<Pedido>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = match WindowBuilder::new()
        .with_title("Entrar no Xbox — Tungsten")
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 820.0))
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => sair(2, &format!("não consegui abrir a janela: {e}")),
    };

    let mut headers = HeaderMap::new();
    for (k, v) in &page.headers {
        if let (Ok(n), Ok(val)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v)) {
            headers.insert(n, val);
        }
    }
    // A página chama `window.external.notify(m)`, que o script de `msa-device` transforma em
    // `XauLogin.postMessage(m)`; aqui isso cai no canal do WebView2. Os objetos do próprio
    // WebView2 somem depois: a página da Microsoft muda conforme o que encontra ali.
    let init = format!(
        "(function () {{ var cw = window.chrome && window.chrome.webview; \
         window.{b} = {{ postMessage: function (m) {{ (cw ? cw : window.ipc).postMessage(String(m)); }} }}; \
         try {{ delete window.chrome.webview; }} catch (e) {{}} \
         try {{ Object.defineProperty(window.chrome, 'webview', {{ get: function () {{ return undefined; }}, configurable: true }}); }} catch (e) {{}} \
         try {{ delete window.ipc; }} catch (e) {{}} }})();\n{s}",
        b = BRIDGE,
        s = page.init_script
    );

    let perfil = std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("Vitrine").join(if nova_conta() { perfil_novo("login-webview") } else { "login-webview".to_string() }))
        .unwrap_or_else(std::env::temp_dir);
    let mut ctx = WebContext::new(Some(perfil));
    let handle = rt.handle().clone();
    let proxy_ipc = proxy.clone();
    let proxy_load = proxy.clone();
    let finish = page.finish_script.clone();
    let webview = match WebViewBuilder::with_web_context(&mut ctx)
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection")
        .with_user_agent(page.user_agent.clone())
        .with_initialization_script_for_main_only(&init, false)
        .with_ipc_handler(move |req| {
            let corpo = req.into_body();
            let proxy = proxy_ipc.clone();
            handle.spawn(async move {
                let pedido = match xbox_windows::on_message(&corpo).await {
                    Ok(PageReply::Ignore) => return,
                    Ok(PageReply::Eval(js)) => Pedido::Eval(js),
                    Ok(PageReply::Open(url)) => Pedido::Abrir(url),
                    Ok(PageReply::Done) => Pedido::Fim(0, String::new()),
                    Err(e) => Pedido::Fim(2, format!("a Microsoft recusou o login: {e}")),
                };
                let _ = proxy.send_event(pedido);
            });
        })
        .with_on_page_load_handler(move |ev, url| {
            if matches!(ev, PageLoadEvent::Finished) && url.starts_with(FINISH_URL_PREFIX) {
                let _ = proxy_load.send_event(Pedido::Eval(finish.clone()));
            }
        })
        .with_url_and_headers(page.url.clone(), headers)
        .build(&window)
    {
        Ok(w) => w,
        Err(e) => sair(2, &format!("não consegui abrir o WebView2: {e}")),
    };

    event_loop.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        let _ = &rt;
        match event {
            Event::UserEvent(Pedido::Eval(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(Pedido::Abrir(url)) => {
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(Pedido::Fim(codigo, motivo)) => sair(codigo, &motivo),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => sair(1, ""),
            _ => {}
        }
    })
}

/// A página de login no Chrome (ou outro Chromium) instalado, pelo protocolo DevTools.
/// Enxuto do `cdphost.rs` do xau-web: janela de verdade (modo aplicativo), sem screencast.
pub mod cdp {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message;

    use crate::xbox_windows::{self, LoginPage, PageReply, BRIDGE, FINISH_URL_PREFIX};

    const INLINE_LOGIN: &str = "https://login.live.com/ppsecure/InlineLogin.srf";
    /// A função que a página chama para falar com a Vitrine (`Runtime.addBinding`).
    const BINDING: &str = "__vitrineLogin";

    pub fn navegador() -> Option<std::path::PathBuf> {
        let raizes: Vec<std::path::PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(std::path::PathBuf::from))
            .collect();
        [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"]
            .iter()
            .flat_map(|c| raizes.iter().map(move |r| r.join(c)))
            .find(|p| p.is_file())
    }

    /// 0 entrou, 1 a pessoa fechou a janela.
    pub async fn login(exe: &std::path::Path, page: &LoginPage) -> Result<i32, String> {
        let perfil = std::env::var_os("LOCALAPPDATA")
            .map(|p| std::path::PathBuf::from(p).join("Vitrine").join(if super::nova_conta() { super::perfil_novo("login-chrome") } else { "login-chrome".to_string() }))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&perfil);
        let porta = perfil.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&porta);
        let mut child = tokio::process::Command::new(exe)
            .args([
                "--remote-debugging-port=0".to_string(),
                format!("--user-data-dir={}", perfil.display()),
                "--no-first-run".into(),
                "--no-default-browser-check".into(),
                "--disable-extensions".into(),
                "--disable-sync".into(),
                "--disable-default-apps".into(),
                "--window-size=480,820".into(),
                "--app=about:blank".into(),
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("não abri o navegador: {e}"))?;

        // "PORTA\n/devtools/browser/ID"
        let inicio = std::time::Instant::now();
        let ws_url = loop {
            if let Ok(texto) = std::fs::read_to_string(&porta) {
                let mut linhas = texto.lines();
                if let (Some(p), Some(caminho)) = (linhas.next(), linhas.next()) {
                    break format!("ws://127.0.0.1:{}{}", p.trim(), caminho.trim());
                }
            }
            if inicio.elapsed() > Duration::from_secs(30) {
                return Err("o navegador não respondeu".into());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let (ws, _) = tokio_tungstenite::connect_async(&ws_url).await.map_err(|e| format!("DevTools: {e}"))?;
        let (mut sink, mut stream) = ws.split();
        let proximo = AtomicU64::new(1);
        let mut sessao: Option<String> = None;

        macro_rules! enviar {
            ($metodo:expr, $params:expr) => {{
                let id = proximo.fetch_add(1, Ordering::SeqCst);
                let mut msg = json!({ "id": id, "method": $metodo, "params": $params });
                if let Some(s) = &sessao {
                    msg["sessionId"] = json!(s);
                }
                sink.send(Message::Text(msg.to_string())).await.map_err(|e| e.to_string())?;
                id
            }};
        }

        let pedido_alvos = enviar!("Target.getTargets", json!({}));
        let mut pedido_anexo = 0u64;
        let mut ultima_url = String::new();
        let ponte = format!("window.{BRIDGE} = {{ postMessage: function (m) {{ window.{BINDING}(String(m)); }} }};");
        // Um link que pede janela nova abre nesta, como no WebView do Windows.
        let popups = "window.open = function (u) { if (u) location.href = String(u); return window; };";
        let script = format!("(function () {{ {ponte} {popups} }})();\n{}", page.init_script);

        while let Some(msg) = stream.next().await {
            let Ok(Message::Text(texto)) = msg else { continue };
            let Ok(v) = serde_json::from_str::<Value>(&texto) else { continue };
            if let Some(id) = v["id"].as_u64() {
                if id == pedido_alvos {
                    let alvo = v["result"]["targetInfos"]
                        .as_array()
                        .and_then(|a| a.iter().find(|t| t["type"] == "page"))
                        .and_then(|t| t["targetId"].as_str())
                        .ok_or("o navegador não abriu uma página")?
                        .to_string();
                    pedido_anexo = enviar!("Target.attachToTarget", json!({ "targetId": alvo, "flatten": true }));
                } else if id == pedido_anexo {
                    sessao = Some(v["result"]["sessionId"].as_str().ok_or("sem sessão da página")?.to_string());
                    enviar!("Page.enable", json!({}));
                    enviar!("Runtime.enable", json!({}));
                    enviar!("Network.setUserAgentOverride", json!({ "userAgent": page.user_agent }));
                    enviar!("Runtime.addBinding", json!({ "name": BINDING }));
                    enviar!("Page.addScriptToEvaluateOnNewDocument", json!({ "source": script }));
                    enviar!("Fetch.enable", json!({ "patterns": [{ "urlPattern": format!("{INLINE_LOGIN}*"), "resourceType": "Document" }] }));
                    enviar!("Page.navigate", json!({ "url": page.url }));
                }
                continue;
            }
            let params = &v["params"];
            match v["method"].as_str().unwrap_or("") {
                "Runtime.bindingCalled" if params["name"] == BINDING => {
                    let corpo = params["payload"].as_str().unwrap_or("").to_string();
                    match xbox_windows::on_message(&corpo).await {
                        Ok(PageReply::Ignore) => {}
                        Ok(PageReply::Eval(js)) => {
                            enviar!("Runtime.evaluate", json!({ "expression": js }));
                        }
                        Ok(PageReply::Open(url)) => {
                            enviar!("Page.navigate", json!({ "url": url }));
                        }
                        Ok(PageReply::Done) => {
                            enviar!("Browser.close", json!({}));
                            return Ok(0);
                        }
                        Err(e) => return Err(format!("a Microsoft recusou o login: {e}")),
                    }
                }
                "Page.frameNavigated" if params["frame"]["parentId"].is_null() => {
                    ultima_url = params["frame"]["url"].as_str().unwrap_or("").to_string();
                }
                "Page.loadEventFired" if ultima_url.starts_with(FINISH_URL_PREFIX) => {
                    enviar!("Runtime.evaluate", json!({ "expression": page.finish_script }));
                }
                // Os cabeçalhos do Windows só no pedido da própria página de login: nos outros
                // endereços que ela chama, eles quebram a página.
                "Fetch.requestPaused" => {
                    let rid = params["requestId"].as_str().unwrap_or("").to_string();
                    let mut cabecalhos: Vec<Value> = params["request"]["headers"]
                        .as_object()
                        .map(|o| {
                            o.iter()
                                .filter(|(k, _)| !page.headers.iter().any(|(h, _)| h.eq_ignore_ascii_case(k)))
                                .filter_map(|(k, v)| Some(json!({ "name": k, "value": v.as_str()? })))
                                .collect()
                        })
                        .unwrap_or_default();
                    cabecalhos.extend(page.headers.iter().map(|(k, v)| json!({ "name": k, "value": v })));
                    enviar!("Fetch.continueRequest", json!({ "requestId": rid, "headers": cabecalhos }));
                }
                "Inspector.detached" | "Target.targetCrashed" => break,
                _ => {}
            }
        }
        let _ = child.start_kill();
        Ok(1)
    }
}

/// `--nova-conta`: o login de uma conta a mais, num perfil de navegador limpo (sem a sessão
/// da Microsoft de antes, que entrava direto na conta já logada).
fn nova_conta() -> bool {
    std::env::args().any(|a| a == "--nova-conta")
}

/// Um perfil temporário só para este login, apagado na saída.
fn perfil_novo(base: &str) -> String {
    format!("{base}-nova-{}", std::process::id())
}

fn sair(codigo: i32, motivo: &str) -> ! {
    if nova_conta() {
        if let Some(raiz) = std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Vitrine")) {
            for base in ["login-chrome", "login-webview"] {
                let _ = std::fs::remove_dir_all(raiz.join(perfil_novo(base)));
            }
        }
    }
    if !motivo.is_empty() {
        eprintln!("{motivo}");
    }
    std::process::exit(codigo)
}
