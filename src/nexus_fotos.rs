//! As fotos da galeria de um mod do Nexus: `vitrine.exe --nexus-fotos <jogo> <nº do jogo>
//! <mod> <arquivo de saída>`.
//!
//! POR QUE UM NAVEGADOR: a API do Nexus só entrega a foto de capa do mod; a galeria só
//! existe na página dele, e o site (Cloudflare) recusa quem não é navegador. Então a
//! página é aberta num navegador SEM JANELA À VISTA, como qualquer visita, e as fotos são
//! lidas dela. Nada é enviado: é uma leitura da página pública do mod.
//!
//! O CHROME INSTALADO PRIMEIRO, pelo protocolo DevTools, e o WebView2 depois: o mesmo
//! motivo e a mesma ordem do login (`login_janela.rs`), porque numa máquina sem o Edge o
//! WebView2 não abre.
//!
//! UM PROCESSO À PARTE, também como o login: o WebView2 precisa de um laço de janelas
//! próprio. O `nexus.rs` abre este processo, espera e lê o arquivo.
//!
//! A saída é um JSON com a lista de endereços (vazia quando não deu).

use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

/// Quanto tempo a página tem para carregar e passar pela verificação do site.
const PRAZO: std::time::Duration = std::time::Duration::from_secs(40);
const LER: &str = "\u{1}ler";

fn fim(saida: &std::path::Path, json: &str) -> ! {
    let _ = std::fs::write(saida, json);
    std::process::exit(0)
}

/// Só o que parece uma lista de endereços de foto do Nexus sai daqui.
fn limpar(json: &str) -> String {
    let lista: Vec<String> = serde_json::from_str::<Vec<String>>(json).unwrap_or_default().into_iter()
        .filter(|u| u.starts_with("https://staticdelivery.nexusmods.com/mods/") && u.len() < 400)
        .take(60).collect();
    serde_json::to_string(&lista).unwrap_or_else(|_| "[]".into())
}

/// O que roda na página, a cada carga. Devolve (numa promessa) o JSON da lista, ou `null`
/// enquanto a página for a verificação do site (ela recarrega sozinha quando passa). Na
/// página do mod, junta os endereços das fotos que já estão nela e os da lista completa,
/// que o próprio site busca num pedaço à parte.
fn script(jogo: u64, id: u32) -> String {
    format!(
        r#"(async function () {{
  try {{
    if (!/(^|\.)nexusmods\.com$/.test(location.hostname)) return null;
    if (!document.querySelector('#pagetitle, .modpage, #mod-page-tabs, [data-mod-id], #feature')) return null;
    var re = /https:\/\/staticdelivery\.nexusmods\.com\/mods\/{jogo}\/images\/(?:thumbnails\/)?{id}[\/-][^"'\s)\\<>]+/g;
    var texto = document.documentElement.innerHTML;
    try {{
      var r = await fetch('/Core/Libs/Common/Widgets/ModImagesList?RH_ModImagesList=nav:true,home:false,type:0,user_id:0,game_id:{jogo},advfilt:true,include_adult:true,page_size:60,mod_id:{id}', {{ credentials: 'include' }});
      if (r.ok) texto += await r.text();
    }} catch (e) {{}}
    var vistos = {{}}, lista = [];
    (texto.match(re) || []).forEach(function (u) {{
      u = u.replace(/&amp;/g, '&').replace('/images/thumbnails/', '/images/');
      if (!vistos[u]) {{ vistos[u] = 1; lista.push(u); }}
    }});
    return JSON.stringify(lista);
  }} catch (e) {{ return '[]'; }}
}})()"#
    )
}

pub fn run(dominio: &str, jogo: u64, id: u32, saida: &std::path::Path) -> ! {
    if dominio.is_empty() || !dominio.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        fim(saida, "[]");
    }
    let url = format!("https://www.nexusmods.com/{dominio}/mods/{id}?tab=images");
    let ler = script(jogo, id);
    if let Some(chrome) = crate::login_janela::cdp::navegador() {
        if let Ok(rt) = tokio::runtime::Runtime::new() {
            match rt.block_on(async { tokio::time::timeout(PRAZO, pelo_chrome(&chrome, &url, &ler)).await }) {
                Ok(Ok(json)) => fim(saida, &limpar(&json)),
                Ok(Err(e)) => eprintln!("as fotos pelo Chrome falharam ({e}); tentando o WebView2"),
                Err(_) => fim(saida, "[]"),
            }
        }
    }

    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let Ok(window) = WindowBuilder::new().with_title("Tungsten").with_visible(false).with_decorations(false).build(&event_loop) else { fim(saida, "[]") };
    let perfil = std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Vitrine").join("nexus-webview")).unwrap_or_else(std::env::temp_dir);
    let mut ctx = WebContext::new(Some(perfil));
    let (da_pagina, da_carga) = (proxy.clone(), proxy.clone());
    let webview = WebViewBuilder::with_web_context(&mut ctx)
        .with_ipc_handler(move |req| {
            let _ = da_pagina.send_event(req.into_body());
        })
        .with_on_page_load_handler(move |ev, _| {
            if matches!(ev, PageLoadEvent::Finished) {
                let _ = da_carga.send_event(LER.to_string());
            }
        })
        .with_url(url)
        .build(&window);
    let Ok(webview) = webview else { fim(saida, "[]") };
    let ler = format!("{ler}.then(function (r) {{ if (r) window.ipc.postMessage(r); }});");

    std::thread::spawn(move || {
        std::thread::sleep(PRAZO);
        let _ = proxy.send_event("[]".to_string());
    });
    let saida = saida.to_path_buf();
    event_loop.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        let _ = &window;
        if let Event::UserEvent(m) = event {
            if m == LER {
                let _ = webview.evaluate_script(&ler);
            } else {
                fim(&saida, &limpar(&m));
            }
        }
    })
}

/// A mesma leitura no Chrome (ou outro Chromium) instalado, pelo protocolo DevTools.
///
/// A JANELA FICA FORA DA TELA, e não em modo sem janela (`--headless`): o site reconhece
/// o modo sem janela e não deixa passar.
#[allow(unused_assignments)] // o último `enviar!` conta um número que ninguém mais usa
async fn pelo_chrome(exe: &std::path::Path, url: &str, ler: &str) -> Result<String, String> {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message;

    let perfil = std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Vitrine").join("nexus-chrome")).unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&perfil);
    let porta = perfil.join("DevToolsActivePort");
    let _ = std::fs::remove_file(&porta);
    let mut args: Vec<String> = vec![
        "--remote-debugging-port=0".to_string(),
        format!("--user-data-dir={}", perfil.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-extensions".into(),
        "--disable-sync".into(),
        "--disable-default-apps".into(),
        "--mute-audio".into(),
    ];
    args.extend(["--window-position=-32000,-32000".to_string(), "--window-size=1280,900".into(), "--app=about:blank".into()]);
    // Fora da tela da pessoa: ver `abrir_minimizado`.
    let _fechar = unsafe { abrir_minimizado(exe, &args) }?;

    // "PORTA\n/devtools/browser/ID"
    let inicio = std::time::Instant::now();
    let ws_url = loop {
        if let Ok(texto) = std::fs::read_to_string(&porta) {
            let mut linhas = texto.lines();
            if let (Some(p), Some(caminho)) = (linhas.next(), linhas.next()) {
                break format!("ws://127.0.0.1:{}{}", p.trim(), caminho.trim());
            }
        }
        if inicio.elapsed() > std::time::Duration::from_secs(20) {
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
            if let Some(s) = &sessao {
                msg["sessionId"] = json!(s);
            }
            sink.send(Message::Text(msg.to_string())).await.map_err(|e| e.to_string())?;
            id
        }};
    }

    // A sessão do site guardada (`entrar`): a leitura entra logada, e vê o que é 18+.
    if let Some(cookies) = ler_sessao() {
        enviar!("Storage.setCookies", json!({ "cookies": cookies }));
    }
    let pedido_alvos = enviar!("Target.getTargets", json!({}));
    let (mut pedido_anexo, mut leituras) = (0u64, Vec::new());
    let mut achado: Option<String> = None;
    while let Some(msg) = stream.next().await {
        let Ok(Message::Text(texto)) = msg else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&texto) else { continue };
        if let Some(id) = v["id"].as_u64() {
            if id == pedido_alvos {
                let alvo = v["result"]["targetInfos"].as_array()
                    .and_then(|a| a.iter().find(|t| t["type"] == "page"))
                    .and_then(|t| t["targetId"].as_str())
                    .ok_or("o navegador não abriu uma página")?
                    .to_string();
                pedido_anexo = enviar!("Target.attachToTarget", json!({ "targetId": alvo, "flatten": true }));
            } else if id == pedido_anexo {
                sessao = Some(v["result"]["sessionId"].as_str().ok_or("sem sessão da página")?.to_string());
                enviar!("Page.enable", json!({}));
                enviar!("Page.navigate", json!({ "url": url }));
            } else if leituras.contains(&id) {
                if let Some(json) = v["result"]["result"]["value"].as_str() {
                    achado = Some(json.to_string());
                    break;
                }
            }
            continue;
        }
        match v["method"].as_str().unwrap_or("") {
            "Page.loadEventFired" => {
                leituras.push(enviar!("Runtime.evaluate", json!({ "expression": ler, "awaitPromise": true, "returnByValue": true })));
            }
            "Inspector.detached" | "Target.targetCrashed" => break,
            _ => {}
        }
    }
    /* A SESSÃO SE RENOVA A CADA LEITURA: os cookies que o site mandou agora são guardados
     * de novo. Se o site diz que não há login, a sessão guardada acabou (a pessoa saiu,
     * ou expirou do lado do Nexus): ela some, e a tela volta a oferecer "Entrar". */
    if achado.is_some() && sessao_guardada() {
        let pedido = enviar!("Runtime.evaluate", json!({ "expression": CHECAR, "returnByValue": true }));
        let estado = resposta(&mut stream, pedido).await.and_then(|v| v["result"]["result"]["value"].as_str().map(str::to_string));
        sessao = None;
        match estado.as_deref() {
            Some("sim") => {
                let pedido = enviar!("Storage.getCookies", json!({}));
                if let Some(v) = resposta(&mut stream, pedido).await { guardar_sessao(&v["result"]["cookies"]); }
            }
            Some("nao") => { let _ = std::fs::remove_file(arquivo_sessao()); }
            _ => {}
        }
    }
    sessao = None;
    let _ = enviar!("Browser.close", json!({}));
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    achado.ok_or_else(|| "a página fechou antes de mostrar as fotos".to_string())
}

/// A resposta ao pedido `id` do DevTools (o que chega antes dele é deixado de lado).
async fn resposta<S>(stream: &mut S, id: u64) -> Option<serde_json::Value>
where
    S: futures_util::Stream<Item = Result<tokio_tungstenite::tungstenite::Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    use futures_util::StreamExt;
    let espera = async {
        // O que não é texto (um "ping" do navegador) não é o fim da conversa.
        while let Some(Ok(msg)) = stream.next().await {
            let tokio_tungstenite::tungstenite::Message::Text(texto) = msg else { continue };
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&texto) {
                if v["id"].as_u64() == Some(id) { return Some(v); }
            }
        }
        None
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), espera).await.ok().flatten()
}

/// O navegador aberto: fechado na saída, saia por onde sair (inclusive pelo prazo).
struct Aberto(windows::Win32::Foundation::HANDLE);

impl Drop for Aberto {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::TerminateProcess(self.0, 0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

unsafe fn abrir_minimizado(exe: &std::path::Path, args: &[String]) -> Result<Aberto, String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::System::Threading::{CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW};
    const SW_SHOWMINNOACTIVE: u16 = 7;
    let aspas = |a: &String| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() };
    let linha = format!("\"{}\" {}", exe.display(), args.iter().map(aspas).collect::<Vec<_>>().join(" "));
    let mut linha: Vec<u16> = linha.encode_utf16().chain([0]).collect();
    /* NUMA ÁREA DE TRABALHO À PARTE. Pedir janela minimizada não basta: o Chrome abre a
     * dele na frente assim mesmo, e a guarda de janelas do Tungsten a trata como um
     * aplicativo que a pessoa abriu. Uma área de trabalho própria (CreateDesktop) não é
     * vista nem toma a frente da tela da pessoa, e some quando este processo fecha. */
    let mut nome: Vec<u16> = "TungstenFotos".encode_utf16().chain([0]).collect();
    let _area = CreateDesktopW(PCWSTR(nome.as_ptr()), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), 0x01FF /* acesso total à área */, None)
        .map_err(|e| format!("não criei a área do navegador: {e}"))?;
    let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(nome.as_mut_ptr()), dwFlags: STARTF_USESHOWWINDOW, wShowWindow: SW_SHOWMINNOACTIVE, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    CreateProcessW(PCWSTR::null(), PWSTR(linha.as_mut_ptr()), None, None, false, PROCESS_CREATION_FLAGS(0), None, PCWSTR::null(), &si, &mut pi)
        .map_err(|e| format!("não abri o navegador: {e}"))?;
    let _ = windows::Win32::Foundation::CloseHandle(pi.hThread);
    Ok(Aberto(pi.hProcess))
}

/* ---------------------------------------------------------------------------------------
 * O LOGIN NO SITE DO NEXUS: `vitrine.exe --nexus-entrar`. Saída: 0 entrou, 1 a pessoa
 * fechou a janela, 2 erro.
 *
 * Para que serve: a galeria de um mod 18+ o site só mostra a quem está logado. A chave da
 * API (o X da tela) não é login no site; isto é.
 *
 * A pessoa entra na própria página do Nexus, numa janela do Chrome com o mesmo perfil das
 * leituras de fotos; a senha fica entre ela e o site. Quando a página do Nexus aparece
 * logada, os cookies do site são guardados num arquivo protegido pelo Windows (DPAPI, só
 * esta conta do Windows abre) e a janela fecha.
 *
 * POR QUE GUARDAR OS COOKIES, se o perfil já guarda: a sessão do site pode vir em cookies
 * "de sessão", que o Chrome apaga ao fechar, e o Chrome das fotos fecha a cada leitura. Os
 * cookies guardados voltam a cada leitura com validade longa, e são renovados a cada uma.
 * ------------------------------------------------------------------------------------- */

/// A página do site está logada? "sim", "nao", "espera" (verificação do site, outra
/// página, carregando) ou "outra" (o site novo do Nexus, sem a marca: ir para a de conferir).
/// As páginas de mod (o site antigo) marcam o corpo com `logged-in` ou `logged-out`.
const CHECAR: &str = r#"(function () {
  if (location.hostname !== 'www.nexusmods.com') return 'espera';
  if (/just a moment|um momento|attention required/i.test(document.title)) return 'espera';
  var c = document.body ? document.body.classList : null;
  if (!c) return 'espera';
  if (c.contains('logged-out')) return 'nao';
  // Na página de mod, sem a marca de quem não entrou, é porque entrou.
  if (c.contains('logged-in') || c.contains('modpage')) return 'sim';
  return 'outra';
})()"#;

/// Uma página de mod do site antigo, a que traz a marca de logado.
const CONFERIR: &str = "https://www.nexusmods.com/skyrimspecialedition/mods/266";
const ENTRAR: &str = "https://users.nexusmods.com/auth/sign_in?redirect_url=https%3A%2F%2Fwww.nexusmods.com%2Fskyrimspecialedition%2Fmods%2F266";

fn arquivo_sessao() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Vitrine").join("nexus-sessao.bin")).unwrap_or_else(|| std::env::temp_dir().join("nexus-sessao.bin"))
}

/// Há uma sessão do site guardada (a pessoa entrou e ela não acabou).
pub fn sessao_guardada() -> bool {
    arquivo_sessao().is_file()
}

/// Só os cookies do Nexus, só os campos que o `Storage.setCookies` aceita, e os de sessão
/// com validade de um ano (é isto que mantém o login entre uma leitura e outra).
fn para_guardar(cookies: &serde_json::Value) -> Vec<serde_json::Value> {
    let ano = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) + 365.0 * 86_400.0;
    cookies.as_array().into_iter().flatten()
        .filter(|c| c["domain"].as_str().is_some_and(|d| d == "nexusmods.com" || d.ends_with(".nexusmods.com")))
        .filter_map(|c| {
            let mut n = serde_json::json!({
                "name": c["name"].as_str()?, "value": c["value"].as_str()?, "domain": c["domain"].as_str()?,
                "path": c["path"].as_str().unwrap_or("/"), "secure": c["secure"].as_bool().unwrap_or(false),
                "httpOnly": c["httpOnly"].as_bool().unwrap_or(false),
            });
            if let Some(s) = c["sameSite"].as_str() { n["sameSite"] = s.into(); }
            let expira = c["expires"].as_f64().unwrap_or(-1.0);
            n["expires"] = if c["session"].as_bool().unwrap_or(false) || expira <= 0.0 { ano.into() } else { expira.into() };
            Some(n)
        })
        .collect()
}

fn guardar_sessao(cookies: &serde_json::Value) {
    let lista = para_guardar(cookies);
    if lista.is_empty() { return; }
    if let Some(pasta) = arquivo_sessao().parent() { let _ = std::fs::create_dir_all(pasta); }
    if let Ok(json) = serde_json::to_vec(&lista) {
        let _ = crate::secrets::save_large(&arquivo_sessao(), &json);
    }
}

fn ler_sessao() -> Option<serde_json::Value> {
    let bytes = crate::secrets::load_large(&arquivo_sessao()).ok()?;
    serde_json::from_slice(&bytes).ok().filter(|v: &serde_json::Value| v.as_array().is_some_and(|a| !a.is_empty()))
}

pub fn run_entrar() -> ! {
    let codigo = match crate::login_janela::cdp::navegador() {
        None => { eprintln!("sem Chrome, Edge ou Brave instalado"); 2 }
        Some(exe) => match tokio::runtime::Runtime::new() {
            Err(_) => 2,
            // Dez minutos para a pessoa entrar (e passar pela verificação em duas etapas).
            Ok(rt) => match rt.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(600), entrar(&exe)).await }) {
                Ok(Ok(c)) => c,
                Ok(Err(e)) => { eprintln!("o login no Nexus falhou: {e}"); 2 }
                Err(_) => 1,
            },
        },
    };
    std::process::exit(codigo)
}

/// Uma página do Nexus sem a marca de logado ("outra"): ir para a de conferir, MAS SÓ UMA
/// VEZ SEGUIDA. Se a própria página de conferir vier sem a marca (o site mudou o desenho
/// dela), mandar de novo para ela seria um laço sem fim de recargas na tela da pessoa,
/// por dez minutos. Qualquer outra resposta (`conferindo = false`) libera de novo.
fn ir_conferir(conferindo: &mut bool) -> bool {
    !std::mem::replace(conferindo, true)
}

/// A janela do login, À VISTA e na tela da pessoa (ao contrário da leitura das fotos).
#[allow(unused_assignments)] // idem
async fn entrar(exe: &std::path::Path) -> Result<i32, String> {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message;

    let perfil = std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Vitrine").join("nexus-chrome")).unwrap_or_else(std::env::temp_dir);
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
            "--window-size=560,880".into(),
            "--app=about:blank".into(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("não abri o navegador: {e}"))?;

    let inicio = std::time::Instant::now();
    let ws_url = loop {
        if let Ok(texto) = std::fs::read_to_string(&porta) {
            let mut linhas = texto.lines();
            if let (Some(p), Some(caminho)) = (linhas.next(), linhas.next()) {
                break format!("ws://127.0.0.1:{}{}", p.trim(), caminho.trim());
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

    if let Some(cookies) = ler_sessao() {
        enviar!("Storage.setCookies", json!({ "cookies": cookies }));
    }
    let pedido_alvos = enviar!("Target.getTargets", json!({}));
    let (mut pedido_anexo, mut checagens, mut pedido_cookies) = (0u64, Vec::new(), 0u64);
    let mut conferindo = false;
    while let Some(msg) = stream.next().await {
        let Ok(Message::Text(texto)) = msg else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&texto) else { continue };
        if let Some(id) = v["id"].as_u64() {
            if id == pedido_alvos {
                let alvo = v["result"]["targetInfos"].as_array()
                    .and_then(|a| a.iter().find(|t| t["type"] == "page"))
                    .and_then(|t| t["targetId"].as_str())
                    .ok_or("o navegador não abriu uma página")?
                    .to_string();
                pedido_anexo = enviar!("Target.attachToTarget", json!({ "targetId": alvo, "flatten": true }));
            } else if id == pedido_anexo {
                sessao = Some(v["result"]["sessionId"].as_str().ok_or("sem sessão da página")?.to_string());
                enviar!("Page.enable", json!({}));
                enviar!("Page.navigate", json!({ "url": ENTRAR }));
            } else if checagens.contains(&id) && v["result"]["result"]["value"] == "outra" {
                if ir_conferir(&mut conferindo) {
                    enviar!("Page.navigate", json!({ "url": CONFERIR }));
                }
            } else if checagens.contains(&id) && v["result"]["result"]["value"] == "sim" && pedido_cookies == 0 {
                let pagina = sessao.take();
                pedido_cookies = enviar!("Storage.getCookies", json!({}));
                sessao = pagina;
            } else if checagens.contains(&id) {
                conferindo = false;
            } else if pedido_cookies != 0 && id == pedido_cookies {
                guardar_sessao(&v["result"]["cookies"]);
                sessao = None;
                let _ = enviar!("Browser.close", json!({}));
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                return Ok(if sessao_guardada() { 0 } else { 2 });
            }
            continue;
        }
        match v["method"].as_str().unwrap_or("") {
            "Page.loadEventFired" => checagens.push(enviar!("Runtime.evaluate", json!({ "expression": CHECAR, "returnByValue": true }))),
            "Inspector.detached" | "Target.targetCrashed" => break,
            _ => {}
        }
    }
    let _ = child.start_kill();
    Ok(1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pagina_de_conferir_sem_marca_nao_recarrega_sem_fim() {
        let mut conferindo = false;
        assert!(super::ir_conferir(&mut conferindo), "a primeira \"outra\" vai para a de conferir");
        assert!(!super::ir_conferir(&mut conferindo), "a de conferir sem a marca não recarrega de novo");
        assert!(!super::ir_conferir(&mut conferindo));
        conferindo = false; // outra resposta (a página de entrar, a verificação do site)
        assert!(super::ir_conferir(&mut conferindo));
    }

    #[test]
    fn sessao_guarda_so_o_nexus_e_os_de_sessao_ganham_validade() {
        let cookies = serde_json::json!([
            { "name": "nexusmods_session", "value": "abc", "domain": ".nexusmods.com", "path": "/", "secure": true, "httpOnly": true, "sameSite": "Lax", "expires": -1, "session": true, "size": 20, "partitionKey": { "x": 1 } },
            { "name": "cf_clearance", "value": "z", "domain": "www.nexusmods.com", "path": "/", "secure": true, "httpOnly": false, "expires": 1_900_000_000.0, "session": false },
            { "name": "outro", "value": "y", "domain": ".google.com", "path": "/", "expires": -1, "session": true },
            { "name": "falso", "value": "w", "domain": "nexusmods.com.evil.com", "path": "/", "expires": -1, "session": true },
        ]);
        let lista = super::para_guardar(&cookies);
        assert_eq!(lista.len(), 2, "só os do nexusmods.com: {lista:?}");
        assert!(lista[0]["expires"].as_f64().unwrap() > 1_700_000_000.0, "o de sessão ganha validade longa");
        assert!(lista[0].get("partitionKey").is_none() && lista[0].get("size").is_none(), "só os campos que o setCookies aceita");
        assert_eq!(lista[0]["sameSite"], "Lax");
        assert_eq!(lista[1]["expires"].as_f64(), Some(1_900_000_000.0), "o que já tem validade fica com ela");
    }
}
