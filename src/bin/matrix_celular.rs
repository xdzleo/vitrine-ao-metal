//! O serviço do celular: a página do Matrix no ar desde o login, com ele aberto ou fechado.
//!
//! O QUE FAZ: atende a porta 8370 na rede de casa. O que é do PC (as telas, o som, a música, a
//! energia, as tarefas, as capturas) ele mesmo resolve; o que é do Matrix (a biblioteca, a
//! fila, o jogo) ele pergunta ao Matrix aberto por dentro do PC. Com o Matrix fechado, mostra a
//! biblioteca da última vez e sabe ligá-lo, já entrando no jogo escolhido.
//!
//! QUEM O ABRE: a tarefa agendada `\Vitrine\Celular`, no login e sem administrador, e o próprio
//! Matrix (ver `celular_servico.rs`). Fecha quando o Matrix manda (desligado nas Configurações,
//! ou chegou a versão nova).
//!
//! PARADO, NÃO GASTA NADA: sem celular olhando, fica esperando a rede e acorda uma vez por
//! minuto só para ver se o Matrix abriu e guardar a lista dos jogos.
//!
//! PARA TESTAR: `--porta 18370 --ensaio` atende noutra porta e não muda nada no PC.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]
// Os módulos são os do Matrix, e cada programa usa só uma parte deles.
#![allow(dead_code)]

#[path = "../audio_outputs.rs"] mod audio_outputs;
#[path = "../celular_base.rs"] mod celular_base;
#[path = "../celular_pc.rs"] mod celular_pc;
#[path = "../console_model.rs"] mod console_model;
#[path = "../console_power.rs"] mod console_power;
#[path = "../controller_family.rs"] mod controller_family;
#[path = "../display_mode.rs"] mod display_mode;
#[path = "../monitor_activation.rs"] mod monitor_activation;
#[path = "../monitors.rs"] mod monitors;
#[path = "../processos.rs"] mod processos;
#[path = "../settings.rs"] mod settings;
#[path = "../update_store.rs"] mod update_store;
mod controller_glyphs { pub use crate::controller_family::Preference; }

use celular_base::{raiz_vitrine, Casa, Requisicao, Resposta, PORTA, PORTA_DO_MATRIX};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

/// A biblioteca da última vez que o Matrix esteve aberto.
const GUARDADA: &str = "celular-biblioteca.json";
/// Quanto um jogo pedido com o Matrix fechado espera ele abrir.
const PRAZO_DO_JOGO: Duration = Duration::from_secs(90);

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let valor = |nome: &str| args.windows(2).find(|a| a[0] == nome).map(|a| a[1].clone());
    let porta: u16 = valor("--porta").and_then(|p| p.to_str()?.parse().ok()).unwrap_or(PORTA);
    let real = porta == PORTA;
    celular_pc::ENSAIO.store(args.iter().any(|a| a == "--ensaio"), Ordering::Relaxed);
    if let Some(shell) = valor("--shell") { let _ = celular_pc::SHELL.set(shell.into()); }
    // Desligado nas Configurações com a tarefa ainda no login: não abre nem a porta.
    if real && !settings::load().celular { return; }
    unsafe {
        // Um por sessão. O de teste, noutra porta, não disputa com o de verdade.
        let _um_so = CreateMutexW(None, false, &HSTRING::from(format!("Local\\Matrix.Celular.{porta}")));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = std::fs::create_dir_all(raiz_vitrine());
        std::thread::spawn(move || atender(porta));
        std::thread::spawn(guardar_de_tempo_em_tempo);
        janela(real);
        // A resolução em teste não fica para trás sem ninguém para desfazer.
        celular_pc::desfazer_modo();
    }
}

fn atender(porta: u16) {
    let chave = celular_base::chave();
    // O de teste só atende dentro do PC: na rede, o Windows perguntaria do firewall na tela.
    let de_onde = if porta == PORTA { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    // No login, o Matrix de uma versão antiga pode estar com a porta; quando ele sair, ela é daqui.
    let ouvinte = loop {
        match TcpListener::bind((de_onde, porta)) {
            Ok(o) => break o,
            Err(_) => std::thread::sleep(Duration::from_secs(5)),
        }
    };
    if porta == PORTA { celular_base::anotar_endereco(&chave); }
    let do_matrix = chave.clone();
    let casa = Casa { chave, matrix: Box::new(move |r| pelo_matrix(r, &do_matrix)), publica: true };
    celular_base::servir(ouvinte, Arc::new(AtomicBool::new(false)), Arc::new(casa));
}

/// A janela invisível: é por ela que o Matrix acha o serviço e o fecha, que o instalador pede
/// para sair antes de trocar os arquivos e que o Windows avisa que vai desligar.
unsafe fn janela(real: bool) {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_CLOSE => { let _ = DestroyWindow(h); LRESULT(0) }
            WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            WM_ENDSESSION if w.0 != 0 => { let _ = DestroyWindow(h); LRESULT(0) }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    let modulo = GetModuleHandleW(None).unwrap_or_default();
    let classe = HSTRING::from(if real { celular_base::CLASSE_DO_SERVICO } else { "Matrix.Celular.Teste" });
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: modulo.into(), lpszClassName: PCWSTR(classe.as_ptr()), ..Default::default() });
    let titulo = HSTRING::from(celular_base::titulo_do_servico(&std::env::current_exe().unwrap_or_default()));
    if CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, &classe, &titulo, WS_POPUP, 0, 0, 0, 0, None, None, modulo, None).is_err() { return; }
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
}

/* ------------------------------------------------------------------ */
/* O Matrix aberto, por dentro do PC                                   */
/* ------------------------------------------------------------------ */

/// O Matrix responde; fechado, responde o que dá sem ele.
fn pelo_matrix(req: &Requisicao, chave: &str) -> Resposta {
    match repassar(req, chave) {
        Some(r) => r,
        None => fechado(req, chave),
    }
}

/// O mesmo pedido ao Matrix aberto. `None`: não há Matrix atendendo.
fn repassar(req: &Requisicao, chave: &str) -> Option<Resposta> {
    // Sem a janela não há quem atenda, e o arquivo da porta pode ser o de ontem.
    celular_pc::janela_do_matrix()?;
    let porta: u16 = std::fs::read_to_string(raiz_vitrine().join(PORTA_DO_MATRIX)).ok()?.trim().parse().ok()?;
    let mut c = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, porta).into(), Duration::from_millis(600)).ok()?;
    let _ = c.set_nodelay(true);
    let _ = c.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = c.set_write_timeout(Some(Duration::from_secs(5)));
    let mut pedido = format!("{} {} HTTP/1.1\r\nHost: matrix\r\nCookie: t={chave}\r\nContent-Length: {}\r\n\r\n", req.metodo, req.alvo, req.corpo.len()).into_bytes();
    pedido.extend_from_slice(&req.corpo);
    c.write_all(&pedido).ok()?;
    let mut tudo = Vec::new();
    c.take(16 << 20).read_to_end(&mut tudo).ok()?;
    ler_resposta(&tudo)
}

fn ler_resposta(tudo: &[u8]) -> Option<Resposta> {
    let fim = tudo.windows(4).position(|j| j == b"\r\n\r\n")?;
    let cabeca = std::str::from_utf8(&tudo[..fim]).ok()?;
    let mut linhas = cabeca.split("\r\n");
    let status = linhas.next()?.split_once(' ')?.1.to_string();
    let (mut tipo, mut local) = (String::from("text/plain"), String::new());
    for (nome, valor) in linhas.filter_map(|l| l.split_once(':')) {
        if nome.eq_ignore_ascii_case("content-type") { tipo = valor.trim().into(); }
        if nome.eq_ignore_ascii_case("location") { local = valor.trim().into(); }
    }
    Some(Resposta { status, tipo, local, corpo: tudo[fim + 4..].to_vec() })
}

/* ------------------------------------------------------------------ */
/* O Matrix fechado                                                    */
/* ------------------------------------------------------------------ */

fn fechado(req: &Requisicao, chave: &str) -> Resposta {
    match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/api/lista") => Resposta::json(lista_guardada(&ler_guardada(), &req.param("aba"), &req.param("q"),
            req.param("desde").parse().unwrap_or(0), req.param("n").parse().unwrap_or(60usize).clamp(1, 400))),
        ("GET", "/api/jogo") => {
            let i: u64 = req.param("i").parse().unwrap_or(u64::MAX);
            let g = ler_guardada();
            let jogo = g["jogos"].as_array().into_iter().flatten().find(|j| j["i"].as_u64() == Some(i)).cloned();
            Resposta::json(jogo.map(|mut j| { j["guardada"] = true.into(); j }).unwrap_or_else(|| json!({ "erro": "Ligue o Matrix para ver este jogo" })))
        }
        ("GET", "/api/downloads") => Resposta::json(json!({ "downloads": [], "ativos": 0, "guardada": true })),
        ("POST", "/api/jogar") => jogar_quando_abrir(req.json()["titulo"].as_str().unwrap_or_default().to_string(), chave.to_string()),
        (_, c) if c.starts_with("/api/") => Resposta::erro("409 Conflict", if celular_pc::abrindo() { "O Matrix ainda está abrindo" } else { "O Matrix está fechado. Ligue por aqui primeiro" }),
        _ => Resposta::nao_achei(),
    }
}

/// Liga o Matrix e, assim que a biblioteca dele responder, abre o jogo.
fn jogar_quando_abrir(titulo: String, chave: String) -> Resposta {
    static ESPERANDO: Mutex<Option<String>> = Mutex::new(None);
    if titulo.is_empty() { return Resposta::erro("400 Bad Request", "Qual jogo?"); }
    if let Err(e) = celular_pc::ligar_o_matrix() { return Resposta::json(json!({ "erro": e })); }
    let status = format!("Ligando o Matrix para abrir {titulo}");
    // Vale o último pedido: quem mudou de ideia não quer os dois.
    if ESPERANDO.lock().unwrap_or_else(|e| e.into_inner()).replace(titulo).is_some() { return Resposta::json(json!({ "ok": true, "status": status })); }
    std::thread::spawn(move || {
        let fim = Instant::now() + PRAZO_DO_JOGO;
        let mut ultimo = String::from("O Matrix não abriu a tempo");
        while Instant::now() < fim {
            std::thread::sleep(Duration::from_millis(800));
            let Some(titulo) = ESPERANDO.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
            let Some(r) = repassar(&Requisicao::nova("POST", "/api/jogar", json!({ "titulo": titulo })), &chave) else { continue };
            let v = r.valor();
            if r.ok() {
                *ESPERANDO.lock().unwrap_or_else(|e| e.into_inner()) = None;
                return celular_pc::recado(v["status"].as_str().unwrap_or_default());
            }
            // Logo ao abrir a biblioteca ainda está sendo lida: "não achei" pode ser só cedo.
            ultimo = v["erro"].as_str().unwrap_or("O Matrix não respondeu").into();
        }
        *ESPERANDO.lock().unwrap_or_else(|e| e.into_inner()) = None;
        celular_pc::recado(ultimo);
    });
    Resposta::json(json!({ "ok": true, "status": status }))
}

/* ------------------------------------------------------------------ */
/* A biblioteca guardada                                               */
/* ------------------------------------------------------------------ */

fn ler_guardada() -> Value {
    std::fs::read(raiz_vitrine().join(GUARDADA)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// A mesma resposta da lista do Matrix, tirada da biblioteca guardada. O catálogo (dezenas de
/// milhares de jogos para baixar) não é guardado: sem o Matrix não há como baixar.
fn lista_guardada(g: &Value, aba: &str, busca: &str, desde: usize, n: usize) -> Value {
    let busca = busca.to_lowercase();
    let recentes = &g["recentes"];
    let da_aba = if aba == "recentes" { recentes } else { &g["jogos"] };
    let todos: Vec<&Value> = da_aba.as_array().into_iter().flatten().filter(|j| {
        let na_aba = match aba {
            "instalados" => j["estado"] == "instalado",
            "xbox" => j["origem"] == "xbox",
            "steam" => j["origem"] == "steam",
            "catalogo" => false,
            _ => true,
        };
        na_aba && (busca.is_empty() || j["titulo"].as_str().unwrap_or_default().to_lowercase().contains(&busca))
    }).collect();
    json!({ "total": todos.len(), "jogos": todos.iter().skip(desde).take(n).collect::<Vec<_>>(), "ativos": 0, "guardada": true })
}

/// Guarda a biblioteca um pouco depois de o Matrix abrir, e a cada dez minutos com ele aberto.
fn guardar_de_tempo_em_tempo() {
    let chave = celular_base::chave();
    let mut em: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_secs(60));
        if celular_pc::janela_do_matrix().is_none() { em = None; continue; }
        if em.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { continue; }
        if guardar(&chave).is_some() { em = Some(Instant::now()); }
    }
}
fn guardar(chave: &str) -> Option<()> {
    let pagina = |aba: &str, desde: usize| repassar(&Requisicao::nova("GET", &format!("/api/lista?aba={aba}&desde={desde}&n=400"), Value::Null), chave).filter(Resposta::ok).map(|r| r.valor());
    let mut jogos: Vec<Value> = Vec::new();
    loop {
        let v = pagina("todos", jogos.len())?;
        let mais = v["jogos"].as_array()?.clone();
        let total = v["total"].as_u64()? as usize;
        let acabou = mais.is_empty();
        jogos.extend(mais);
        if acabou || jogos.len() >= total.min(20_000) { break; }
    }
    // Biblioteca ainda não lida: fica a de antes.
    if jogos.is_empty() { return None; }
    let recentes = pagina("recentes", 0)?["jogos"].clone();
    update_store::atomic(&raiz_vitrine().join(GUARDADA), json!({ "jogos": jogos, "recentes": recentes }).to_string().as_bytes()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guardada() -> Value {
        json!({ "recentes": [{ "i": 2, "titulo": "Sekiro", "estado": "instalado", "origem": "steam" }], "jogos": [
            { "i": 0, "titulo": "Gears of War", "estado": "instalado", "origem": "xbox" },
            { "i": 1, "titulo": "Hollow Knight", "estado": "", "origem": "steam" },
            { "i": 2, "titulo": "Sekiro", "estado": "instalado", "origem": "steam" },
        ] })
    }

    #[test]
    fn a_biblioteca_guardada_filtra_como_a_do_matrix() {
        let g = guardada();
        let nomes = |aba: &str, q: &str| lista_guardada(&g, aba, q, 0, 60)["jogos"].as_array().unwrap().iter().map(|j| j["titulo"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(nomes("todos", ""), ["Gears of War", "Hollow Knight", "Sekiro"]);
        assert_eq!(nomes("instalados", ""), ["Gears of War", "Sekiro"]);
        assert_eq!(nomes("steam", "KNIGHT"), ["Hollow Knight"]);
        assert_eq!(nomes("recentes", ""), ["Sekiro"]);
        assert!(nomes("catalogo", "").is_empty());
        let pagina = lista_guardada(&g, "todos", "", 2, 60);
        assert_eq!((pagina["total"].as_u64(), pagina["jogos"].as_array().unwrap().len()), (Some(3), 1));
        assert!(lista_guardada(&Value::Null, "todos", "", 0, 60)["jogos"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_resposta_do_matrix_passa_inteira() {
        let r = ler_resposta(b"HTTP/1.1 302 Found\r\nContent-Type: text/plain\r\nLocation: https://x/y.jpg\r\n\r\n").unwrap();
        assert_eq!((r.status.as_str(), r.local.as_str(), r.corpo.len()), ("302 Found", "https://x/y.jpg", 0));
        let r = ler_resposta("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"a\":\"é\"}".as_bytes()).unwrap();
        assert!(r.ok());
        assert_eq!(r.valor()["a"], "é");
        assert!(ler_resposta(b"HTTP/1.1 200 OK\r\n").is_none());
    }
}
