//! O PC pelo celular: as telas, o som, a música, a energia e ligar o Matrix.
//!
//! NADA DAQUI PRECISA DO MATRIX ABERTO: tudo é perguntado e pedido ao Windows na hora em que o
//! celular pede. É o que o serviço (`bin/matrix_celular.rs`) atende com o Matrix fechado; o
//! que depende dele (a biblioteca, a fila, o jogo) vai por `Matrix` (ver `celular_base`).
//!
//! TROCAR DE TELA COM O MATRIX ABERTO É COM ELE: só ele sabe se há um jogo na tela e como
//! levá-lo junto. Fechado, a escolha é gravada nas preferências, e ele abre na tela certa.

use crate::celular_base::{Matrix, Requisicao, Resposta};
use crate::{display_mode, monitor_activation, monitors, processos, settings};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Sessao, GlobalSystemMediaTransportControlsSessionManager as Gerente,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Tocando,
};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Feito<T = ()> = Result<T, String>;

/// Ensaio: pede ao Windows só a confirmação de que daria (as telas) e não executa a energia nem
/// abre o Matrix. É como se testa a página no PC de alguém sem apagar a TV dele.
pub static ENSAIO: AtomicBool = AtomicBool::new(false);
/// O `vitrine_shell.exe` que abre o Matrix. O serviço recebe pela linha de comando.
pub static SHELL: OnceLock<PathBuf> = OnceLock::new();

fn ensaio() -> bool { ENSAIO.load(Ordering::Relaxed) }
fn trava<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
/* O APARTAMENTO DO COM FICA DE PÉ A VIDA TODA DO PROGRAMA. Cada pedido vem numa thread que acaba
 * logo depois; sem nenhuma, o Windows desmonta o apartamento e, um minuto mais tarde, descarrega
 * a DLL da música. O crate `windows` guarda o endereço da fábrica dela para sempre: o pedido
 * seguinte pulava para memória solta e o serviço caía (0xC0000005) depois de 60 s sem celular. */
fn com() {
    static DE_PE: std::sync::Once = std::sync::Once::new();
    DE_PE.call_once(|| unsafe { let _ = windows::Win32::System::Com::CoIncrementMTAUsage(); });
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
}
fn recusa(e: windows::core::Error) -> String { format!("O Windows não deixou ({})", e.code()) }

/// O que é do PC. `None`: a rota não é daqui.
pub fn atender(req: &Requisicao, matrix: &Matrix) -> Option<Resposta> {
    let corpo = req.json();
    let feito = |r: Feito<String>| Resposta::json(match r { Ok(s) => json!({ "ok": true, "status": s }), Err(e) => json!({ "erro": e }) });
    Some(match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/api/estado") => Resposta::json(estado(matrix)),
        ("GET", "/api/telas") => Resposta::json(telas()),
        ("GET", "/api/modos") => Resposta::json(modos(&req.param("id"))),
        ("POST", "/api/tela") => feito(tela(&corpo, matrix)),
        ("GET", "/api/som") => Resposta::json(som()),
        ("POST", "/api/som") => feito(mudar_som(&corpo).map(|_| String::new())),
        ("POST", "/api/musica") => feito(musica_fazer(corpo["acao"].as_str().unwrap_or_default()).map(|_| String::new())),
        ("GET", "/api/musica/arte") => match arte_da_musica() {
            Some(b) => Resposta { status: "200 OK".into(), tipo: tipo_da_imagem(&b).into(), local: String::new(), corpo: b },
            None => Resposta::nao_achei(),
        },
        ("POST", "/api/energia") => feito(energia(corpo["acao"].as_str().unwrap_or_default(), corpo["minutos"].as_u64().unwrap_or(0))),
        ("POST", "/api/matrix") => match corpo["acao"].as_str() {
            Some("ligar") if janela_do_matrix().is_none() => feito(ligar_o_matrix()),
            Some("ligar") => { acordar_as_telas(); matrix(&Requisicao::nova("POST", "/api/matrix", json!({ "acao": "mostrar" }))) }
            _ => return None,
        },
        // O gerenciador de tarefas: lê e encerra direto (ver `processos.rs`).
        ("GET", "/api/processos") => Resposta::json(processos::listar()),
        ("POST", "/api/encerrar") => encerrar(&corpo, matrix),
        _ => return None,
    })
}

/// Encerra daqui; o que roda como administrador só o Matrix aberto consegue.
fn encerrar(corpo: &Value, matrix: &Matrix) -> Resposta {
    let (resposta, barrados) = encerrar_aqui(corpo);
    if barrados > 0 && janela_do_matrix().is_some_and(|h| dono(h) != std::process::id()) {
        let outra = matrix(&Requisicao::nova("POST", "/api/encerrar", corpo.clone()));
        if outra.ok() { return outra; }
    }
    resposta
}
/// A resposta e quantos o Windows não deixou.
pub fn encerrar_aqui(corpo: &Value) -> (Resposta, usize) {
    let exe = corpo["exe"].as_str().unwrap_or_default();
    let pids: Vec<u32> = corpo["pids"].as_array().into_iter().flatten().filter_map(|p| p.as_u64()).map(|p| p as u32).take(512).collect();
    if ensaio() { return (Resposta::json(serde_json::json!({ "ok": true, "status": "Ensaio: nada foi encerrado" })), 0); }
    let (v, barrados) = match processos::encerrar(exe, &pids) {
        Ok((1, 0)) => (json!({ "ok": true, "status": format!("{exe} encerrado") }), 0),
        Ok((n, 0)) => (json!({ "ok": true, "status": format!("{n} processos de {exe} encerrados") }), 0),
        Ok((0, f)) => (json!({ "erro": format!("O Windows não deixou encerrar {exe}") }), f),
        Ok((n, f)) => (json!({ "ok": true, "status": format!("{n} encerrados; {f} o Windows não deixou encerrar") }), f),
        Err(e) => (json!({ "erro": e }), 0),
    };
    (Resposta::json(v), barrados)
}

/* ------------------------------------------------------------------ */
/* O Matrix: aberto, abrindo ou fechado                               */
/* ------------------------------------------------------------------ */

pub fn janela_do_matrix() -> Option<HWND> {
    unsafe { FindWindowW(windows::core::w!("vitrine"), PCWSTR::null()).ok().filter(|h| !h.0.is_null()) }
}
fn dono(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    pid
}

/// Quando o celular mandou abrir. A janela leva uns segundos para nascer.
static ABRINDO: Mutex<Option<Instant>> = Mutex::new(None);
const PRAZO_DE_ABRIR: Duration = Duration::from_secs(60);
pub fn abrindo() -> bool { trava(&ABRINDO).is_some_and(|t| t.elapsed() < PRAZO_DE_ABRIR) }

/// O que deu um pedido demorado (ligar o Matrix e já entrar num jogo): vai junto do estado.
static RECADO: Mutex<Option<(String, Instant)>> = Mutex::new(None);
pub fn recado(texto: impl Into<String>) { *trava(&RECADO) = Some((texto.into(), Instant::now())); }

pub fn ligar_o_matrix() -> Feito<String> {
    if abrindo() { return Ok("O Matrix já está abrindo".into()); }
    let shell = SHELL.get().filter(|s| s.is_file()).ok_or("Não achei o Matrix neste PC. Instale de novo pelo Setup")?;
    if !ensaio() {
        acordar_as_telas();
        // Sem a marca do login, senão ele nasceria escondido.
        let _ = std::fs::remove_file(crate::celular_base::raiz_vitrine().join("abrir-escondido.txt"));
        std::process::Command::new(shell).current_dir(shell.parent().unwrap_or(Path::new("."))).spawn()
            .map_err(|e| format!("Não consegui abrir o Matrix ({e})"))?;
    }
    *trava(&ABRINDO) = Some(Instant::now());
    Ok("Ligando o Matrix".into())
}

/// A tela que dormiu acende: um toque mínimo no mouse, que volta para o lugar.
fn acordar_as_telas() {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if ensaio() { return; }
    let toque = |dx| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } };
    unsafe {
        SetThreadExecutionState(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        SendInput(&[toque(1), toque(-1)], std::mem::size_of::<INPUT>() as i32);
    }
}

/* ------------------------------------------------------------------ */
/* O estado: o que a página inteira mostra de relance                  */
/* ------------------------------------------------------------------ */

fn estado(matrix: &Matrix) -> Value {
    let aberto = janela_do_matrix().is_some();
    let agora = if aberto { matrix(&Requisicao::nova("GET", "/api/agora", Value::Null)) } else { Resposta::nao_achei() };
    let respondeu = agora.ok();
    if respondeu { *trava(&ABRINDO) = None; }
    let agora = if respondeu { agora.valor() } else { Value::Null };
    let situacao = if respondeu {
        if agora["escondido"] == true { "escondido" } else { "aberto" }
    } else if abrindo() {
        "abrindo"
    } else if aberto {
        // A janela existe e não atende: aberto no PC agora mesmo, ou ocupado.
        "ocupado"
    } else {
        "fechado"
    };
    let (cpu, usada, total) = medidas();
    let (volume, mudo, saida) = ler_volume(eRender).unwrap_or_default();
    let ligadas = monitors::list();
    let console = monitors::chosen(&ligadas, &settings::load().monitor);
    json!({
        "pc": std::env::var("COMPUTERNAME").unwrap_or_default(), "versao": env!("CARGO_PKG_VERSION"),
        "ligado_ha": unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000,
        "matrix": situacao, "agora": agora,
        "som": { "volume": volume, "mudo": mudo, "saida": saida, "tem": !saida.is_empty() },
        "musica": musica(), "cpu": cpu, "memoria_usada": usada, "memoria_total": total,
        "tela": console.map(|m| m.name).unwrap_or_default(), "telas_ligadas": ligadas.len(),
        "energia": marcada(), "teste_de_modo": falta_do_modo(),
        "recado": trava(&RECADO).as_ref().filter(|r| r.1.elapsed() < Duration::from_secs(12)).map(|r| r.0.clone()),
    })
}

/// A CPU do PC desde a última pergunta (em %) e a memória.
fn medidas() -> (f64, u64, u64) {
    static ANTES: Mutex<Option<((u64, u64), Instant, f64)>> = Mutex::new(None);
    let (usada, total) = processos::memoria_total();
    let mut antes = trava(&ANTES);
    // Dois celulares perguntando juntos: um intervalo curto demais não mede nada.
    if let Some((_, quando, ultima)) = *antes { if quando.elapsed() < Duration::from_millis(700) { return (ultima, usada, total); } }
    let agora = processos::sistema();
    let cpu = match (*antes, agora) {
        (Some(((i0, t0), ..)), Some((i1, t1))) if t1 > t0 => ((1.0 - i1.saturating_sub(i0) as f64 / (t1 - t0) as f64) * 1000.0).round().clamp(0.0, 1000.0) / 10.0,
        _ => 0.0,
    };
    *antes = agora.map(|a| (a, Instant::now(), cpu));
    (cpu, usada, total)
}

/* ------------------------------------------------------------------ */
/* As telas                                                            */
/* ------------------------------------------------------------------ */

/// Uma troca por vez: duas ao mesmo tempo dariam ao Windows um arranjo velho.
static MEXENDO: Mutex<()> = Mutex::new(());

fn telas() -> Value {
    let ativas = monitors::list();
    let prefs = settings::load();
    let console = monitors::chosen(&ativas, &prefs.monitor).map(|m| m.id).unwrap_or_default();
    let hdr = estados_hdr();
    let lista: Vec<Value> = monitor_activation::available(&ativas).iter().map(|m| {
        let ligada = m.width() > 0;
        json!({
            "id": m.id, "nome": m.name, "ligada": ligada, "ausente": m.ausente, "principal": m.primary,
            "console": ligada && m.id == console, "escolhida": m.e_a(&prefs.monitor), "duplicada": !m.iguais.is_empty(),
            "x": m.rect.left, "y": m.rect.top, "w": m.width(), "h": m.height(), "hz": m.hz,
            // Sem HDR, nulo: a página nem mostra a chave.
            "hdr": hdr.iter().find(|h| h.1 && m.e_a(&h.0)).map(|h| h.2),
        })
    }).collect();
    json!({ "telas": lista, "aberto": janela_do_matrix().is_some(), "teste_de_modo": falta_do_modo() })
}

fn tela(corpo: &Value, matrix: &Matrix) -> Feito<String> {
    let acao = corpo["acao"].as_str().unwrap_or_default();
    // Confirmar e desfazer a resolução não esperam a troca em andamento.
    match acao {
        "modo_manter" => return manter_modo(),
        "modo_desfazer" => { desfazer_modo(); return Ok("Voltou como estava".into()); }
        _ => {}
    }
    let _vez = MEXENDO.try_lock().map_err(|_| "As telas já estão mudando; espere um instante")?;
    let id = corpo["id"].as_str().unwrap_or_default();
    let ativas = monitors::list();
    let alvo = monitor_activation::available(&ativas).into_iter().find(|m| m.e_a(id)).ok_or("Essa tela não está mais aqui")?;
    if alvo.ausente { return Err(format!("O Windows não enxerga {}. Ligue no botão dela e confira o cabo", alvo.name)); }
    let ligada = alvo.width() > 0;
    let prefs = settings::load();
    match acao {
        "matrix" => usar_no_matrix(&alvo, prefs, matrix),
        "so" => {
            let recado = usar_no_matrix(&alvo, prefs, matrix)?;
            let outras: Vec<_> = monitors::list().into_iter().filter(|m| !m.e_a(&alvo.id)).collect();
            // No ensaio a tela pode nem estar ligada: não há o que perguntar das outras.
            if !ensaio() || ligada {
                for outra in &outras { monitor_activation::disable(&outra.id, &alvo.id, ensaio())?; }
            }
            Ok(if outras.is_empty() { recado } else { format!("Só {} ficou ligada", alvo.name) })
        }
        "ligar" => monitor_activation::enable(&alvo.id, ensaio()).map(|_| format!("{} ligada", alvo.name)),
        "desligar" => {
            let console = monitors::chosen(&ativas, &prefs.monitor).map(|m| m.id).unwrap_or_default();
            if ligada && alvo.e_a(&console) { return Err(format!("O Matrix usa {}. Passe ele para outra tela antes de desligar esta", alvo.name)); }
            monitor_activation::disable(&alvo.id, &console, ensaio()).map(|_| format!("{} desligada", alvo.name))
        }
        "principal" | "hdr" | "modo" if !ligada => Err(format!("Ligue {} primeiro", alvo.name)),
        "principal" => {
            if ensaio() { monitors::validate_primary(&alvo)? } else { monitors::make_primary(&alvo)? }
            Ok(format!("{} é a tela principal do Windows", alvo.name))
        }
        "hdr" => {
            let quer = corpo["ligar"].as_bool().unwrap_or(false);
            mudar_hdr(&alvo, quer)?;
            Ok(format!("HDR {} em {}", if quer { "ligado" } else { "desligado" }, alvo.name))
        }
        "modo" => {
            let n = |k: &str| corpo[k].as_u64().unwrap_or(0) as u32;
            testar_modo(&alvo, display_mode::Mode { width: n("w"), height: n("h"), hz: n("hz") })
        }
        _ => Err("Não entendi o pedido".into()),
    }
}

/// O Matrix passa para esta tela (ligada antes, se preciso).
fn usar_no_matrix(alvo: &monitors::Monitor, mut prefs: settings::Settings, matrix: &Matrix) -> Feito<String> {
    if ensaio() {
        if alvo.width() == 0 { monitor_activation::enable(&alvo.id, true)?; } else { monitors::validate_primary(alvo)?; }
        return Ok(format!("O Matrix vai para {}", alvo.name));
    }
    if janela_do_matrix().is_some() {
        let r = matrix(&Requisicao::nova("POST", "/api/tela-do-matrix", json!({ "id": alvo.id })));
        let v = r.valor();
        return if r.ok() { Ok(v["status"].as_str().unwrap_or_default().into()) } else { Err(v["erro"].as_str().unwrap_or("O Matrix não respondeu").into()) };
    }
    monitor_activation::enable(&alvo.id, false)?;
    prefs.monitor = alvo.id.clone();
    let principal = prefs.games_follow;
    settings::save(&prefs);
    if principal {
        if let Some(m) = monitors::list().into_iter().find(|m| m.e_a(&alvo.id)) { monitors::make_primary(&m)?; }
    }
    Ok(format!("O Matrix vai abrir em {}", alvo.name))
}

/* A RESOLUÇÃO PASSA POR 15 SEGUNDOS DE TESTE, como no Windows: um modo que a tela anuncia e não
 * mostra deixaria a pessoa no escuro. Sem o "Manter" do celular, volta sozinha. */
struct Teste { guarda: display_mode::Preview, modo: display_mode::Mode, desde: Instant, vez: u64 }
static TESTANDO: Mutex<Option<Teste>> = Mutex::new(None);
static VEZ_DO_MODO: AtomicU64 = AtomicU64::new(0);
const TESTE_DO_MODO: Duration = Duration::from_secs(15);

fn falta_do_modo() -> Option<u64> { trava(&TESTANDO).as_ref().map(|t| TESTE_DO_MODO.saturating_sub(t.desde.elapsed()).as_secs() + 1) }

fn modos(id: &str) -> Value {
    let Some(m) = monitors::list().into_iter().find(|m| m.e_a(id)) else { return json!({ "erro": "Essa tela está desligada" }) };
    let lista: Vec<Value> = display_mode::list_de(&m.gdi).into_iter().map(|m| json!({ "w": m.width, "h": m.height, "hz": m.hz })).collect();
    json!({ "atual": { "w": m.width(), "h": m.height(), "hz": m.hz }, "modos": lista })
}
fn testar_modo(alvo: &monitors::Monitor, modo: display_mode::Mode) -> Feito<String> {
    if !display_mode::list_de(&alvo.gdi).contains(&modo) { return Err("Essa tela não tem esse modo".into()); }
    if ensaio() { return Ok(format!("{} em teste", modo.label())); }
    let mut vaga = trava(&TESTANDO);
    if vaga.is_some() { return Err("Confirme ou desfaça a resolução de antes".into()); }
    display_mode::set_device(&alvo.gdi);
    let guarda = display_mode::Preview::start(modo)?;
    let vez = VEZ_DO_MODO.fetch_add(1, Ordering::Relaxed);
    *vaga = Some(Teste { guarda, modo, desde: Instant::now(), vez });
    drop(vaga);
    std::thread::spawn(move || {
        std::thread::sleep(TESTE_DO_MODO);
        let mut vaga = trava(&TESTANDO);
        if vaga.as_ref().is_some_and(|t| t.vez == vez) { *vaga = None; }
    });
    Ok(format!("{} em teste", modo.label()))
}
fn manter_modo() -> Feito<String> {
    let mut t = trava(&TESTANDO).take().ok_or("O teste já acabou e a tela voltou como estava")?;
    t.guarda.keep(t.modo)?;
    Ok(format!("{} ficou", t.modo.label()))
}
/// Soltar o teste devolve o modo de antes (ver `Drop for Preview`).
pub fn desfazer_modo() { let _ = trava(&TESTANDO).take(); }

/// Cada tela ligada: (caminho, tem HDR, está ligado).
fn estados_hdr() -> Vec<(String, bool, bool)> {
    caminhos().into_iter().filter_map(|(id, p)| {
        let mut i = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        i.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
        i.header.size = std::mem::size_of_val(&i) as u32;
        i.header.adapterId = p.targetInfo.adapterId;
        i.header.id = p.targetInfo.id;
        if unsafe { DisplayConfigGetDeviceInfo(&mut i.header) } != 0 { return None; }
        // Os bits: tem cor avançada; ligada; a cor ampla forçada, que não é HDR.
        let v = unsafe { i.Anonymous.value };
        Some((id, v & 1 != 0, v & 2 != 0 && v & 4 == 0))
    }).collect()
}
fn mudar_hdr(alvo: &monitors::Monitor, ligar: bool) -> Feito {
    let (_, p) = caminhos().into_iter().find(|(id, _)| alvo.e_a(id)).ok_or("Essa tela está desligada")?;
    if !estados_hdr().iter().any(|h| h.1 && alvo.e_a(&h.0)) { return Err(format!("{} não tem HDR", alvo.name)); }
    if ensaio() { return Ok(()); }
    let mut s = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE::default();
    s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE;
    s.header.size = std::mem::size_of_val(&s) as u32;
    s.header.adapterId = p.targetInfo.adapterId;
    s.header.id = p.targetInfo.id;
    s.Anonymous.value = ligar as u32;
    match unsafe { DisplayConfigSetDeviceInfo(&s.header) } { 0 => Ok(()), n => Err(format!("O Windows recusou o HDR (código {n})")) }
}
/// As saídas de vídeo ligadas, com o caminho de cada tela.
fn caminhos() -> Vec<(String, DISPLAYCONFIG_PATH_INFO)> {
    // A tela que liga entre o tamanho e a leitura pede outra volta (ver `monitors`).
    for _ in 0..4 {
        unsafe {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS { return Vec::new(); }
            let (mut p, mut m) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
            let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, p.as_mut_ptr(), &mut nm, m.as_mut_ptr(), None);
            if r == ERROR_INSUFFICIENT_BUFFER { continue; }
            if r != ERROR_SUCCESS { return Vec::new(); }
            p.truncate(np as usize);
            return p.into_iter().filter_map(|p| {
                let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
                t.header.size = std::mem::size_of_val(&t) as u32;
                t.header.adapterId = p.targetInfo.adapterId;
                t.header.id = p.targetInfo.id;
                if DisplayConfigGetDeviceInfo(&mut t.header) != 0 { return None; }
                let caminho = t.monitorDevicePath;
                let fim = caminho.iter().position(|c| *c == 0).unwrap_or(caminho.len());
                Some((String::from_utf16_lossy(&caminho[..fim]), p))
            }).collect();
        }
    }
    Vec::new()
}

/* ------------------------------------------------------------------ */
/* O som                                                               */
/* ------------------------------------------------------------------ */

unsafe fn aparelho(fluxo: EDataFlow) -> windows::core::Result<IMMDevice> {
    com();
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    e.GetDefaultAudioEndpoint(fluxo, eConsole)
}
unsafe fn volume_de(fluxo: EDataFlow) -> windows::core::Result<(IAudioEndpointVolume, String)> {
    let d = aparelho(fluxo)?;
    let nome = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName))
        .map(|v| v.to_string()).unwrap_or_else(|_| "Som do PC".into());
    Ok((d.Activate(CLSCTX_ALL, None)?, nome))
}
/// O volume (0 a 100), se está mudo e o nome do aparelho em uso.
fn ler_volume(fluxo: EDataFlow) -> windows::core::Result<(u8, bool, String)> {
    unsafe {
        let (v, nome) = volume_de(fluxo)?;
        Ok(((v.GetMasterVolumeLevelScalar()?.clamp(0.0, 1.0) * 100.0).round() as u8, v.GetMute()?.as_bool(), nome))
    }
}

fn som() -> Value {
    let Ok((volume, mudo, nome)) = ler_volume(eRender) else { return json!({ "erro": "Nenhuma saída de som ligada" }) };
    let saidas: Vec<Value> = crate::audio_outputs::list().map(|(v, _)| v.into_iter().map(|o| json!({ "id": o.id, "nome": o.name, "atual": o.console })).collect()).unwrap_or_default();
    let mic = ler_volume(eCapture).ok().map(|(nivel, mudo, nome)| json!({ "nome": nome, "nivel": nivel, "mudo": mudo }));
    let programas: Vec<Value> = mesa().unwrap_or_default().iter()
        .map(|p| json!({ "exe": p.exe, "nome": p.nome, "volume": p.volume, "mudo": p.mudo, "tocando": p.tocando })).collect();
    json!({ "volume": volume, "mudo": mudo, "nome": nome, "saidas": saidas, "mic": mic, "programas": programas })
}

/// `saida`: troca a saída. `programa`: mexe só nele. `mic`: no microfone. Senão, no volume geral.
fn mudar_som(c: &Value) -> Feito {
    if ensaio() { return Ok(()); }
    com();
    let volume = c["volume"].as_f64().map(|n| (n / 100.0).clamp(0.0, 1.0) as f32);
    let mudo = c["mudo"].as_bool();
    if let Some(id) = c["saida"].as_str() { return crate::audio_outputs::select(id).map(|_| ()); }
    if let Some(exe) = c["programa"].as_str() {
        let faixa = mesa().map_err(recusa)?.into_iter().find(|p| p.exe.eq_ignore_ascii_case(exe)).ok_or("Esse programa parou de tocar")?;
        for v in &faixa.controles {
            unsafe {
                if let Some(n) = volume { v.SetMasterVolume(n, std::ptr::null()).map_err(recusa)?; }
                if let Some(m) = mudo { v.SetMute(m, std::ptr::null()).map_err(recusa)?; }
            }
        }
        return Ok(());
    }
    let mic = c["mic"].as_bool() == Some(true);
    unsafe {
        let (v, _) = volume_de(if mic { eCapture } else { eRender }).map_err(recusa)?;
        if let Some(n) = volume { v.SetMasterVolumeLevelScalar(n, std::ptr::null()).map_err(recusa)?; }
        // Subir o volume com o som mudo é querer ouvir.
        if let Some(m) = mudo.or(volume.filter(|n| *n > 0.0 && !mic).map(|_| false)) { v.SetMute(m, std::ptr::null()).map_err(recusa)?; }
    }
    Ok(())
}

/// Um programa com o som aberto na saída atual, como no "Mixer de volume" do Windows.
struct Faixa { exe: String, nome: String, volume: u8, mudo: bool, tocando: bool, controles: Vec<ISimpleAudioVolume> }
fn mesa() -> windows::core::Result<Vec<Faixa>> {
    let mut saida: Vec<Faixa> = Vec::new();
    unsafe {
        let g: IAudioSessionManager2 = aparelho(eRender)?.Activate(CLSCTX_ALL, None)?;
        let lista = g.GetSessionEnumerator()?;
        for i in 0..lista.GetCount()?.min(128) {
            let Ok(s) = lista.GetSession(i) else { continue };
            let (Ok(estado), Ok(s2), Ok(v)) = (s.GetState(), s.cast::<IAudioSessionControl2>(), s.cast::<ISimpleAudioVolume>()) else { continue };
            // Os sons do Windows entram como o processo 0; os que já saíram continuam listados.
            let pid = s2.GetProcessId().unwrap_or(0);
            if pid == 0 || estado == AudioSessionStateExpired { continue; }
            let Some((exe, nome)) = processos::nome_do_pid(pid) else { continue };
            let volume = (v.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as u8;
            let mudo = v.GetMute().is_ok_and(|m| m.as_bool());
            let tocando = estado == AudioSessionStateActive;
            match saida.iter_mut().find(|p| p.exe.eq_ignore_ascii_case(&exe)) {
                Some(p) => { p.volume = p.volume.max(volume); p.mudo &= mudo; p.tocando |= tocando; p.controles.push(v); }
                None => saida.push(Faixa { exe, nome, volume, mudo, tocando, controles: vec![v] }),
            }
        }
    }
    saida.sort_by_key(|p| (!p.tocando, p.nome.to_lowercase()));
    Ok(saida)
}

/* ------------------------------------------------------------------ */
/* A música, de qualquer programa                                      */
/* ------------------------------------------------------------------ */

fn sessao() -> Option<Sessao> { com(); Gerente::RequestAsync().and_then(|r| r.get()).ok()?.GetCurrentSession().ok() }

fn musica() -> Option<Value> {
    let s = sessao()?;
    let p = s.TryGetMediaPropertiesAsync().and_then(|r| r.get()).ok()?;
    let titulo = p.Title().map(|t| t.to_string()).unwrap_or_default();
    if titulo.is_empty() { return None; }
    let artista = p.Artist().map(|t| t.to_string()).unwrap_or_default();
    let tocando = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == Tocando::Playing);
    // Muda com a faixa: a página só pede a capa outra vez quando ela é outra.
    let chave = format!("{titulo}\n{artista}").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    Some(json!({ "titulo": titulo, "artista": artista, "tocando": tocando, "chave": format!("{chave:016x}"), "arte": p.Thumbnail().is_ok() }))
}
fn arte_da_musica() -> Option<Vec<u8>> {
    let p = sessao()?.TryGetMediaPropertiesAsync().and_then(|r| r.get()).ok()?;
    let ler = || -> windows::core::Result<Vec<u8>> {
        let s = p.Thumbnail()?.OpenReadAsync()?.get()?;
        let r = windows::Storage::Streams::DataReader::CreateDataReader(&s)?;
        let n = r.LoadAsync(s.Size()?.min(8 << 20) as u32)?.get()?;
        let mut b = vec![0u8; n as usize];
        r.ReadBytes(&mut b)?;
        Ok(b)
    };
    ler().ok().filter(|b| !b.is_empty())
}
fn tipo_da_imagem(b: &[u8]) -> &'static str {
    match b { [0x89, b'P', ..] => "image/png", [b'G', b'I', b'F', ..] => "image/gif", [b'R', b'I', b'F', b'F', ..] => "image/webp", _ => "image/jpeg" }
}
fn musica_fazer(acao: &str) -> Feito {
    if ensaio() { return Ok(()); }
    let s = sessao().ok_or("Nada tocando no PC agora")?;
    let r = match acao {
        "alternar" => s.TryTogglePlayPauseAsync(),
        "proxima" => s.TrySkipNextAsync(),
        "anterior" => s.TrySkipPreviousAsync(),
        _ => return Err("Não entendi o pedido".into()),
    };
    if r.and_then(|r| r.get()).map_err(recusa)? { Ok(()) } else { Err("O programa da música não aceitou".into()) }
}

/* ------------------------------------------------------------------ */
/* A energia                                                           */
/* ------------------------------------------------------------------ */

struct Marcada { acao: String, quando: Instant, vez: u64 }
static MARCADA: Mutex<Option<Marcada>> = Mutex::new(None);
static VEZ: AtomicU64 = AtomicU64::new(0);

/// O que está marcado para daqui a pouco ("desligar em 30 minutos").
fn marcada() -> Option<Value> {
    trava(&MARCADA).as_ref().map(|m| json!({ "acao": m.acao, "faltam": m.quando.saturating_duration_since(Instant::now()).as_secs() }))
}

fn energia(acao: &str, minutos: u64) -> Feito<String> {
    let nome = match acao {
        "cancelar" => { *trava(&MARCADA) = None; return Ok("Cancelado".into()); }
        "suspender" => "O PC vai dormir",
        "reiniciar" => "O PC vai reiniciar",
        "desligar" => "O PC vai desligar",
        "bloquear" => "PC bloqueado",
        "apagar_telas" => "Telas apagadas",
        "acordar_telas" => "Telas acesas",
        _ => return Err("Não entendi o pedido".into()),
    };
    let minutos = minutos.min(24 * 60);
    let espera = if minutos == 0 { Duration::from_millis(700) } else { Duration::from_secs(minutos * 60) };
    let vez = VEZ.fetch_add(1, Ordering::Relaxed);
    if minutos > 0 { *trava(&MARCADA) = Some(Marcada { acao: acao.into(), quando: Instant::now() + espera, vez }); }
    let acao = acao.to_string();
    // A resposta sai antes: dormindo ou desligando, ela não chegaria ao celular.
    std::thread::spawn(move || {
        std::thread::sleep(espera);
        if minutos > 0 {
            let mut m = trava(&MARCADA);
            if !m.as_ref().is_some_and(|m| m.vez == vez) { return; }
            *m = None;
        }
        if let Err(e) = executar(&acao) { recado(e); }
    });
    Ok(if minutos > 0 { format!("{nome} em {minutos} min") } else { nome.into() })
}
fn executar(acao: &str) -> Feito {
    use crate::console_model::PowerAction;
    if ensaio() { return Ok(()); }
    let pc = |a| crate::console_power::execute(a).map_err(recusa);
    match acao {
        "suspender" => pc(PowerAction::Repouso),
        "reiniciar" => pc(PowerAction::Restart),
        "desligar" => pc(PowerAction::Shutdown),
        "bloquear" => unsafe { windows::Win32::System::Shutdown::LockWorkStation().map_err(recusa) },
        "acordar_telas" => { acordar_as_telas(); Ok(()) }
        "apagar_telas" => unsafe {
            // Quem apaga é o próprio Windows, ao receber o pedido por uma janela qualquer.
            let janela = FindWindowW(&HSTRING::from(crate::celular_base::CLASSE_DO_SERVICO), PCWSTR::null()).unwrap_or_else(|_| GetShellWindow());
            PostMessageW(janela, WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)).map_err(recusa)
        },
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fechado() -> Matrix { Box::new(|_| Resposta::erro("503 Service Unavailable", "fechado")) }

    /// Lê as telas, o som e o estado deste PC, e só pergunta se cada troca daria certo.
    #[test]
    #[ignore = "lê as telas e o som deste PC"]
    fn o_retrato_deste_pc() {
        ENSAIO.store(true, Ordering::Relaxed);
        for v in [estado(&fechado()), telas(), som()] { println!("{}", serde_json::to_string_pretty(&v).unwrap()); }
        for t in telas()["telas"].as_array().unwrap() {
            for acao in ["matrix", "principal", "so", "ligar", "desligar"] {
                println!("{} {acao}: {:?}", t["nome"], tela(&json!({ "id": t["id"], "acao": acao }), &fechado()));
            }
        }
    }

    #[test]
    fn a_energia_marcada_pode_ser_cancelada() {
        ENSAIO.store(true, Ordering::Relaxed);
        assert_eq!(energia("desligar", 30).unwrap(), "O PC vai desligar em 30 min");
        let m = marcada().expect("marcada");
        assert_eq!(m["acao"], "desligar");
        assert!((1790..=1800).contains(&m["faltam"].as_u64().unwrap()));
        energia("cancelar", 0).unwrap();
        assert!(marcada().is_none());
        assert!(energia("formatar", 0).is_err());
    }

    #[test]
    fn a_capa_da_musica_diz_o_que_e() {
        assert_eq!(tipo_da_imagem(&[0x89, b'P', b'N', b'G']), "image/png");
        assert_eq!(tipo_da_imagem(&[0xFF, 0xD8, 0xFF]), "image/jpeg");
    }
}
