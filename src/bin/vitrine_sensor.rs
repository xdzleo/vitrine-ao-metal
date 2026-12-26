//! EasyFPS — o ajudante elevado da Vitrine.
//!
//! Três modos:
//! - `--instalar <SID>`: rodado UMA vez pela Vitrine com UAC. Copia este
//!   executável para `%ProgramFiles%\Vitrine\EasyFPS` (só o administrador grava
//!   lá — a tarefa elevada NUNCA aponta para uma pasta que o usuário comum pode
//!   alterar, senão qualquer programa trocaria o executável e ganharia
//!   administrador sem UAC), instala o driver PawnIO se faltar e registra a
//!   tarefa agendada que roda o ajudante elevado sem perguntar de novo.
//! - `--desinstalar`: remove a tarefa e a pasta (o PawnIO fica; ele tem
//!   desinstalador próprio e pode servir a outros programas).
//! - sem argumento (rodado pela tarefa): mede e publica até a Vitrine pedir para
//!   parar ou deixar de existir.
//!
//! O QUE MEDE:
//! - FPS de cada processo pelos eventos `Present_Start` do DXGI e do D3D9 (ETW,
//!   como o PresentMon). Nada é injetado no jogo — anti-cheat não tem o que ver.
//! - Temperatura do Ryzen pelo registrador SMN do sensor térmico, via PawnIO e
//!   o módulo assinado `AMDFamily17` (LGPL-2.1, embarcado sem modificação).
//! - GPU NVIDIA pelo NVML do próprio driver: temperatura, uso, memória, consumo, clock.
//! - Uso total da CPU por `GetSystemTimes`.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]

#[path = "../easyfps_shared.rs"]
mod shared;
#[path = "../fan_nct.rs"]
mod fan_nct;

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{GUID, HRESULT, HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;

const PAWNIO_SETUP: &[u8] = include_bytes!("../../assets/easyfps/PawnIO_setup.exe");
const AMD_FAMILY_17: &[u8] = include_bytes!("../../assets/easyfps/AMDFamily17.bin");
/// O módulo do PawnIO que dá acesso ao Super I/O da placa (as ventoinhas). Assinado,
/// embutido sem modificação (PawnIO.Modules 0.2.11, LGPL-2.1).
const LPC_IO: &[u8] = include_bytes!("../../assets/easyfps/LpcIO.bin");
const SESSION: &str = "VitrineEasyFPS";
/// `FlushTimer` em milissegundos (não está no crate `windows`).
const EVENT_TRACE_USE_MS_FLUSH_TIMER: u32 = 0x0000_0010;

/// Microsoft-Windows-DXGI: `Present_Start` (42) e `PresentMultiplaneOverlay_Start` (55).
const DXGI: GUID = GUID::from_u128(0xCA11C036_0102_4A2D_A6AD_F03CFED5D3C9);
/// Microsoft-Windows-D3D9: `Present_Start` (1).
const D3D9: GUID = GUID::from_u128(0x783ACA0A_790E_4D7F_8451_AA850511C6B9);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("--instalar") => match install(args.get(1).map(String::as_str)) {
            Ok(()) => 0,
            Err(e) => { log(&format!("instalacao falhou: {e}")); 1 }
        },
        Some("--desinstalar") => { uninstall(); 0 }
        Some("--teste") => { test_once(args.get(1).map(PathBuf::from)); 0 }
        Some("--ventoinhas-teste") => { fans_test(args.get(1).map(PathBuf::from)); 0 }
        Some("--ventoinhas-escrita") => { fans_write_test(args.get(1).map(PathBuf::from)); 0 }
        Some("--ventoinhas-grupos") => { fans_group_test(args.get(1).map(PathBuf::from)); 0 }
        _ => { run(); 0 }
    };
    std::process::exit(code);
}

/* ============================== instalação ============================== */

fn install_dir() -> PathBuf {
    let root = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).unwrap_or_else(|| "C:\\Program Files".into());
    PathBuf::from(root).join("Vitrine").join("EasyFPS")
}

/// Registro em `%ProgramFiles%\Vitrine\EasyFPS`, nunca numa pasta do usuário:
/// o ajudante roda elevado, e seguir um atalho plantado numa pasta gravável
/// seria escrever como administrador onde quem plantou quisesse.
fn log(line: &str) {
    use std::io::Write;
    let dir = install_dir();
    if !dir.exists() { return; }
    let path = dir.join("easyfps.log");
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) { let _ = std::fs::remove_file(&path); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{}] {line}", unsafe { GetTickCount64() });
    }
}

fn elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() { return false; }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut elevation as *mut _ as *mut c_void), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut size).is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// O SID do usuário dono deste processo, em texto (S-1-5-21-…).
pub fn current_sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut size = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
        let mut buffer = vec![0u8; size as usize];
        let ok = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), size, &mut size).is_ok();
        let _ = CloseHandle(token);
        if !ok { return None; }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        let _ = LocalFree(HLOCAL(text.0.cast()));
        sid
    }
}

fn valid_sid(sid: &str) -> bool {
    sid.starts_with("S-1-") && sid.len() < 200 && sid.chars().all(|c| c.is_ascii_digit() || c == '-' || c == 'S')
}

fn install(sid: Option<&str>) -> Result<(), String> {
    if !elevated() { return Err("precisa rodar como administrador".into()); }
    // A tarefa é do usuário que abriu a Vitrine (passado por ela), não da conta
    // que digitou a senha no UAC, quando as duas são diferentes.
    let sid = sid.filter(|s| valid_sid(s)).map(str::to_string).or_else(current_sid).ok_or("sem SID do usuário")?;
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("pasta {}: {e}", dir.display()))?;
    stop_running_helper();
    let target = dir.join("vitrine_sensor.exe");
    // Um ajudante ainda rodando trava o arquivo; renomear um executável em uso é permitido.
    let old = dir.join("vitrine_sensor.old");
    let _ = std::fs::remove_file(&old);
    if target.exists() { let _ = std::fs::rename(&target, &old); }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::copy(&me, &target).map_err(|e| format!("copiar o ajudante: {e}"))?;
    log("ajudante copiado");

    if pawnio_dir().is_none() {
        let setup = dir.join("PawnIO_setup.exe");
        std::fs::write(&setup, PAWNIO_SETUP).map_err(|e| format!("gravar o instalador do PawnIO: {e}"))?;
        let status = std::process::Command::new(&setup).args(["-install", "-silent"]).status().map_err(|e| format!("instalador do PawnIO: {e}"))?;
        let _ = std::fs::remove_file(&setup);
        // Sem o driver, só a temperatura da CPU falta: o resto do EasyFPS segue.
        log(&format!("PawnIO instalado: {status}"));
    } else {
        log("PawnIO ja instalado");
    }

    let xml = task_xml(&sid, &target);
    let xml_path = dir.join("tarefa.xml");
    let mut bytes = vec![0xff, 0xfe];
    for unit in xml.encode_utf16() { bytes.extend(unit.to_le_bytes()); }
    std::fs::write(&xml_path, bytes).map_err(|e| format!("gravar a tarefa: {e}"))?;
    let out = std::process::Command::new(system32("schtasks.exe"))
        .args(["/Create", "/TN", shared::TASK_NAME, "/XML"]).arg(&xml_path).arg("/F")
        .creation_flags_no_window().output().map_err(|e| format!("schtasks: {e}"))?;
    let _ = std::fs::remove_file(&xml_path);
    if !out.status.success() {
        return Err(format!("schtasks recusou a tarefa: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    log("tarefa registrada");
    Ok(())
}

fn uninstall() {
    stop_running_helper();
    let _ = std::process::Command::new(system32("schtasks.exe")).args(["/Delete", "/TN", shared::TASK_NAME, "/F"]).creation_flags_no_window().status();
    let _ = std::fs::remove_dir_all(install_dir());
}

trait NoWindow { fn creation_flags_no_window(&mut self) -> &mut Self; }
impl NoWindow for std::process::Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }
}

fn system32(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32").join(name)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn task_xml(sid: &str, exe: &Path) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Vitrine EasyFPS: mede FPS e temperaturas enquanto a Vitrine pede. Iniciada pela Vitrine, nunca sozinha.</Description></RegistrationInfo>
  <Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{}"</Command></Exec></Actions>
</Task>
"#, xml_escape(&exe.display().to_string()))
}

fn stop_running_helper() {
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(shared::STOP_EVENT)) {
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
            std::thread::sleep(Duration::from_millis(700));
        }
    }
}

/* ============================== medição ============================== */

/// Os carimbos (QPC) dos `Present` de cada superfície (swap chain) de cada processo.
///
/// POR SUPERFÍCIE, NÃO POR PROCESSO: um jogo que apresenta também num launcher,
/// num vídeo ou numa segunda janela somava os dois (medido: 100 + 30 lia 130).
/// O FPS do processo é o da superfície que mais apresenta, que é a do jogo.
#[derive(Default)]
struct Presents { by_pid: HashMap<u32, HashMap<u64, VecDeque<i64>>> }
static PRESENTS: Mutex<Option<Presents>> = Mutex::new(None);

/// `DXGI_PRESENT_TEST`: o jogo coberto ou minimizado pergunta se pode apresentar.
/// Não é quadro nenhum, e contava (medido: 100 quadros com um teste cada liam 200).
const PRESENT_TEST: u32 = 0x1;

/// A superfície e as bandeiras do `Present_Start`: `pIDXGISwapChain` (ou
/// `pSwapchain` do D3D9) e `Flags`. O ponteiro tem o tamanho do processo que
/// apresentou (32 bits num jogo de 32 bits).
fn present_fields(header: &EVENT_HEADER, data: &[u8]) -> Option<(u64, u32)> {
    let wide = header.Flags as u32 & EVENT_HEADER_FLAG_32_BIT_HEADER == 0;
    let ptr = if wide { 8 } else { 4 };
    let chain = if wide { u64::from_le_bytes(data.get(..8)?.try_into().ok()?) } else { u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as u64 };
    let flags = u32::from_le_bytes(data.get(ptr..ptr + 4)?.try_into().ok()?);
    Some((chain, flags))
}
static ETW_DIAG: Mutex<String> = Mutex::new(String::new());

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let header = &(*record).EventHeader;
    let id = header.EventDescriptor.Id;
    let dxgi = header.ProviderId == DXGI && (id == 42 || id == 55);
    if !dxgi && !(header.ProviderId == D3D9 && id == 1) { return; }
    let record = &*record;
    let data = if record.UserData.is_null() { &[][..] } else { std::slice::from_raw_parts(record.UserData as *const u8, record.UserDataLength as usize) };
    let (chain, flags) = present_fields(header, data).unwrap_or((0, 0));
    if dxgi && flags & PRESENT_TEST != 0 { return; }
    if let Ok(mut guard) = PRESENTS.lock() {
        let presents = guard.get_or_insert_with(Presents::default);
        if presents.by_pid.len() > 256 && !presents.by_pid.contains_key(&header.ProcessId) { return; }
        let chains = presents.by_pid.entry(header.ProcessId).or_default();
        if chains.len() > 16 && !chains.contains_key(&chain) { return; }
        let list = chains.entry(chain).or_default();
        list.push_back(header.TimeStamp);
        while list.len() > 4096 { list.pop_front(); }
    }
}

fn properties_buffer() -> Vec<u8> {
    let name: Vec<u16> = SESSION.encode_utf16().chain([0]).collect();
    let size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + name.len() * 2 + 2048;
    let mut buffer = vec![0u8; size];
    unsafe {
        let props = &mut *(buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
        props.Wnode.BufferSize = size as u32;
        props.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        props.Wnode.ClientContext = 1; // carimbo de tempo em QPC
        /* ENTREGA A CADA 100 ms. Com o temporizador em segundos (o padrão), um
         * buffer pouco cheio só chegava depois de 1 s, e o último segundo de
         * quadros sempre estava pela metade. */
        props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_USE_MS_FLUSH_TIMER;
        props.BufferSize = 64;
        props.MinimumBuffers = 4;
        props.MaximumBuffers = 32;
        props.FlushTimer = 100;
        props.LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    }
    buffer
}

fn stop_session() {
    let mut buffer = properties_buffer();
    unsafe {
        let _ = ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, &HSTRING::from(SESSION), buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES, EVENT_TRACE_CONTROL_STOP);
    }
}

/// Abre a sessão e a consome numa thread. `Err` com o código do Windows.
fn start_etw() -> Result<(), String> {
    // Uma sessão de uma execução anterior que caiu ainda existe: fechar antes.
    stop_session();
    let mut buffer = properties_buffer();
    let mut handle = CONTROLTRACE_HANDLE::default();
    unsafe {
        let status = StartTraceW(&mut handle, &HSTRING::from(SESSION), buffer.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
        if status != ERROR_SUCCESS { return Err(format!("StartTrace {}", status.0)); }
        let mut enabled = 0;
        for (name, provider) in [("DXGI", DXGI), ("D3D9", D3D9)] {
            let status = EnableTraceEx2(handle, &provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, 5, u64::MAX, 0, 0, None);
            if status == ERROR_SUCCESS { enabled += 1; } else { log(&format!("EnableTraceEx2 {name}: {}", status.0)); }
            if let Ok(mut d) = ETW_DIAG.lock() { d.push_str(&format!("{name}={} ", status.0)); }
        }
        if enabled == 0 { stop_session(); return Err("nenhum provedor de apresentação aceitou".into()); }
    }
    std::thread::Builder::new().name("easyfps-etw".into()).spawn(|| unsafe {
        let mut name: Vec<u16> = SESSION.encode_utf16().chain([0]).collect();
        let mut logfile = EVENT_TRACE_LOGFILEW::default();
        logfile.LoggerName = PWSTR(name.as_mut_ptr());
        /* O CARIMBO EM QPC, COMO ESTÁ NA SESSÃO. Sem o modo cru, o Windows entrega
         * cada carimbo convertido para a hora do sistema, e a comparação com o QPC
         * de agora achava todo quadro "recente": nada saía da janela de 1 s e o FPS
         * só crescia (medido: 100 quadros por segundo liam 156, 269... 651). */
        logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = OpenTraceW(&mut logfile);
        if trace.Value == u64::MAX { log("OpenTrace falhou"); return; }
        let status = ProcessTrace(&[trace], None, None);
        if status != ERROR_SUCCESS { log(&format!("ProcessTrace terminou: {}", status.0)); }
        let _ = CloseTrace(trace);
    }).map_err(|e| e.to_string())?;
    Ok(())
}

/// O FPS de uma superfície: os quadros do último segundo ATÉ O ÚLTIMO QUE CHEGOU,
/// e não até agora. Os eventos chegam com atraso (o temporizador do ETW), e a
/// janela terminada em "agora" estava sempre com a ponta vazia. Uma superfície
/// que parou de apresentar há mais de 1,5 s não conta.
fn chain_fps(list: &VecDeque<i64>, now: i64, frequency: i64) -> Option<shared::ProcFps> {
    let last = *list.back()?;
    if now - last > frequency * 3 / 2 { return None; }
    let start = last - frequency;
    let recent: Vec<i64> = list.iter().copied().filter(|t| *t >= start).collect();
    if recent.len() < 2 { return None; }
    let ms = |a: i64, b: i64| (b - a) as f32 * 1000.0 / frequency as f32;
    let span = ms(recent[0], last);
    if span <= 0.0 { return None; }
    let frame_ms = span / (recent.len() - 1) as f32;
    let mut frames: Vec<f32> = list.iter().zip(list.iter().skip(1)).map(|(a, b)| ms(*a, *b)).collect();
    let low1 = shared::one_percent_low(&mut frames).unwrap_or(shared::NONE);
    Some(shared::ProcFps { pid: 0, fps: 1000.0 / frame_ms, low1, frame_ms })
}

/// FPS por processo a partir dos carimbos dos últimos 5 s: o da superfície que mais apresenta.
fn fps_table(now: i64, frequency: i64) -> Vec<shared::ProcFps> {
    let Ok(mut guard) = PRESENTS.lock() else { return Vec::new() };
    let Some(presents) = guard.as_mut() else { return Vec::new() };
    let horizon = now - frequency * 5;
    presents.by_pid.retain(|_, chains| {
        chains.retain(|_, list| {
            while list.front().is_some_and(|t| *t < horizon) { list.pop_front(); }
            !list.is_empty()
        });
        !chains.is_empty()
    });
    let mut out: Vec<shared::ProcFps> = presents.by_pid.iter().filter_map(|(pid, chains)| {
        let best = chains.values().filter_map(|list| chain_fps(list, now, frequency)).max_by(|a, b| a.fps.total_cmp(&b.fps))?;
        Some(shared::ProcFps { pid: *pid, ..best })
    }).collect();
    out.sort_by(|a, b| b.fps.total_cmp(&a.fps));
    out.truncate(shared::MAX_PROCS);
    out
}

/* ------------------------------ NVML ------------------------------ */

type NvmlFn0 = unsafe extern "C" fn() -> i32;
type NvmlCount = unsafe extern "C" fn(*mut u32) -> i32;
type NvmlHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlU32Arg = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type NvmlU32 = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type NvmlUtil = unsafe extern "C" fn(*mut c_void, *mut [u32; 2]) -> i32;
type NvmlMem = unsafe extern "C" fn(*mut c_void, *mut [u64; 3]) -> i32;

struct Nvml { device: *mut c_void, temperature: NvmlU32Arg, clock: NvmlU32Arg, power: NvmlU32, util: NvmlUtil, memory: NvmlMem }

impl Nvml {
    fn open() -> Option<Self> {
        unsafe {
            let module = LoadLibraryExW(&HSTRING::from("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let get = |name: &str| GetProcAddress(module, windows::core::PCSTR(format!("{name}\0").as_ptr()));
            let init: NvmlFn0 = std::mem::transmute(get("nvmlInit_v2")?);
            if init() != 0 { return None; }
            let count: NvmlCount = std::mem::transmute(get("nvmlDeviceGetCount_v2")?);
            let by_index: NvmlHandle = std::mem::transmute(get("nvmlDeviceGetHandleByIndex_v2")?);
            let mut n = 0u32;
            if count(&mut n) != 0 || n == 0 { return None; }
            let mut device = std::ptr::null_mut();
            if by_index(0, &mut device) != 0 { return None; }
            Some(Self {
                device,
                temperature: std::mem::transmute(get("nvmlDeviceGetTemperature")?),
                clock: std::mem::transmute(get("nvmlDeviceGetClockInfo")?),
                power: std::mem::transmute(get("nvmlDeviceGetPowerUsage")?),
                util: std::mem::transmute(get("nvmlDeviceGetUtilizationRates")?),
                memory: std::mem::transmute(get("nvmlDeviceGetMemoryInfo")?),
            })
        }
    }
    fn sample(&self, out: &mut shared::Snapshot) -> bool {
        unsafe {
            let mut value = 0u32;
            let mut ok = false;
            if (self.temperature)(self.device, 0, &mut value) == 0 { out.gpu_temp = value as f32; ok = true; }
            if (self.clock)(self.device, 0, &mut value) == 0 { out.gpu_clock_mhz = value as f32; }
            if (self.power)(self.device, &mut value) == 0 { out.gpu_power_w = value as f32 / 1000.0; }
            let mut util = [0u32; 2];
            if (self.util)(self.device, &mut util) == 0 { out.gpu_usage = util[0] as f32; }
            let mut memory = [0u64; 3];
            if (self.memory)(self.device, &mut memory) == 0 {
                out.gpu_mem_total_mb = memory[0] as f32 / 1048576.0;
                out.gpu_mem_used_mb = memory[2] as f32 / 1048576.0;
            }
            ok
        }
    }
}

/* ------------------------------ PawnIO ------------------------------ */

type PawnOpen = unsafe extern "system" fn(*mut HANDLE) -> HRESULT;
type PawnLoad = unsafe extern "system" fn(HANDLE, *const u8, usize) -> HRESULT;
type PawnExecute = unsafe extern "system" fn(HANDLE, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> HRESULT;
type PawnClose = unsafe extern "system" fn(HANDLE) -> HRESULT;

fn pawnio_dir() -> Option<PathBuf> {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut buffer = [0u16; 520];
        let mut size = (buffer.len() * 2) as u32;
        let status = RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO"),
            &HSTRING::from("InstallLocation"), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size));
        if status == ERROR_SUCCESS {
            let len = buffer.iter().position(|c| *c == 0).unwrap_or(0);
            let dir = PathBuf::from(String::from_utf16_lossy(&buffer[..len]));
            if dir.join("PawnIOLib.dll").exists() { return Some(dir); }
        }
    }
    let fallback = PathBuf::from(std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))?).join("PawnIO");
    fallback.join("PawnIOLib.dll").exists().then_some(fallback)
}

struct Pawn { handle: HANDLE, execute: PawnExecute, close: PawnClose, pci: HANDLE }

impl Pawn {
    fn open() -> Result<Self, String> {
        let dir = pawnio_dir().ok_or("PawnIO não instalado")?;
        unsafe {
            let module = LoadLibraryExW(&HSTRING::from(dir.join("PawnIOLib.dll").as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|e| format!("PawnIOLib: {e}"))?;
            let get = |name: &str| GetProcAddress(module, windows::core::PCSTR(format!("{name}\0").as_ptr())).ok_or(format!("PawnIOLib sem {name}"));
            let open: PawnOpen = std::mem::transmute(get("pawnio_open")?);
            let load: PawnLoad = std::mem::transmute(get("pawnio_load")?);
            let execute: PawnExecute = std::mem::transmute(get("pawnio_execute")?);
            let close: PawnClose = std::mem::transmute(get("pawnio_close")?);
            let mut handle = HANDLE::default();
            open(&mut handle).ok().map_err(|e| format!("pawnio_open: {e}"))?;
            if let Err(e) = load(handle, AMD_FAMILY_17.as_ptr(), AMD_FAMILY_17.len()).ok() {
                let _ = close(handle);
                return Err(format!("módulo AMDFamily17 recusado (CPU não é Ryzen?): {e}"));
            }
            // O mesmo mutex global que HWiNFO, LibreHardwareMonitor e companhia usam
            // para não intercalar acessos ao barramento PCI.
            let pci = CreateMutexW(None, false, &HSTRING::from("Global\\Access_PCI")).map_err(|e| format!("Access_PCI: {e}"))?;
            Ok(Self { handle, execute, close, pci })
        }
    }
    fn tctl(&self) -> Option<f32> {
        unsafe {
            let waited = WaitForSingleObject(self.pci, 50);
            if waited != WAIT_OBJECT_0 && waited != WAIT_ABANDONED { return None; }
            let input = [0x0005_9800u64];
            let mut output = [0u64; 1];
            let mut written = 0usize;
            let result = (self.execute)(self.handle, b"ioctl_read_smn\0".as_ptr(), input.as_ptr(), 1, output.as_mut_ptr(), 1, &mut written);
            let _ = ReleaseMutex(self.pci);
            (result.is_ok() && written == 1).then(|| shared::ryzen_tctl(output[0] as u32))
        }
    }
}

impl Drop for Pawn {
    fn drop(&mut self) { unsafe { let _ = (self.close)(self.handle); let _ = CloseHandle(self.pci); } }
}

/* ------------------------------ ventoinhas ------------------------------ */

/// O módulo `LpcIO` do PawnIO, num identificador próprio (um módulo por identificador).
struct LpcModule { handle: HANDLE, execute: PawnExecute, close: PawnClose }

impl LpcModule {
    fn open() -> Result<Self, String> {
        let dir = pawnio_dir().ok_or("PawnIO não instalado")?;
        unsafe {
            let module = LoadLibraryExW(&HSTRING::from(dir.join("PawnIOLib.dll").as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|e| format!("PawnIOLib: {e}"))?;
            let get = |name: &str| GetProcAddress(module, windows::core::PCSTR(format!("{name}\0").as_ptr())).ok_or(format!("PawnIOLib sem {name}"));
            let open: PawnOpen = std::mem::transmute(get("pawnio_open")?);
            let load: PawnLoad = std::mem::transmute(get("pawnio_load")?);
            let execute: PawnExecute = std::mem::transmute(get("pawnio_execute")?);
            let close: PawnClose = std::mem::transmute(get("pawnio_close")?);
            let mut handle = HANDLE::default();
            open(&mut handle).ok().map_err(|e| format!("pawnio_open: {e}"))?;
            if let Err(e) = load(handle, LPC_IO.as_ptr(), LPC_IO.len()).ok() {
                let _ = close(handle);
                return Err(format!("módulo LpcIO recusado: {e}"));
            }
            Ok(Self { handle, execute, close })
        }
    }
    fn call(&mut self, name: &str, input: &[u64], out: usize) -> Option<[u64; 1]> {
        let mut output = [0u64; 1];
        let mut written = 0usize;
        let name = format!("{name}\0");
        let result = unsafe { (self.execute)(self.handle, name.as_ptr(), input.as_ptr(), input.len(), output.as_mut_ptr(), out, &mut written) };
        (result.is_ok() && written == out).then_some(output)
    }
}

impl Drop for LpcModule {
    fn drop(&mut self) { unsafe { let _ = (self.close)(self.handle); } }
}

impl fan_nct::Lpc for LpcModule {
    fn select_slot(&mut self, slot: u8) -> bool { self.call("ioctl_select_slot", &[slot as u64], 0).is_some() }
    fn sio_in(&mut self, reg: u8) -> Option<u8> { self.call("ioctl_superio_inb", &[reg as u64], 1).map(|o| o[0] as u8) }
    fn sio_out(&mut self, reg: u8, value: u8) -> bool { self.call("ioctl_superio_outb", &[reg as u64, value as u64], 0).is_some() }
    fn pio_in(&mut self, port: u16) -> Option<u8> { self.call("ioctl_pio_inb", &[port as u64], 1).map(|o| o[0] as u8) }
    fn pio_out(&mut self, port: u16, value: u8) -> bool { self.call("ioctl_pio_outb", &[port as u64, value as u64], 0).is_some() }
    fn find_bars(&mut self) -> bool { self.call("ioctl_find_bars", &[], 0).is_some() }
}

/// As ventoinhas da placa: lê o pedido da Vitrine, aplica com os mínimos e a proteção
/// de temperatura, e publica RPM e PWM de cada canal. Ao fechar, devolve à BIOS tudo o
/// que pôs em manual.
struct Fans {
    nct: Option<fan_nct::Nct<LpcModule>>,
    /// O mesmo mutex global do barramento ISA que FanControl, LibreHardwareMonitor e
    /// HWiNFO usam: ninguém intercala acessos ao chip.
    isa: HANDLE,
    state: u32,
    command: Option<(HANDLE, *const shared::FanCommand)>,
    applied: Option<(shared::FanCommand, bool)>,
    applied_at: Instant,
    safety: bool,
}

impl Fans {
    fn open() -> Self {
        let isa = unsafe { CreateMutexW(None, false, &HSTRING::from("Global\\Access_ISABUS.HTP.Method")) }.unwrap_or_default();
        let mut me = Self { nct: None, isa, state: shared::FANS_UNKNOWN, command: None, applied: None, applied_at: Instant::now(), safety: false };
        match LpcModule::open() {
            Err(e) => { log(&format!("ventoinhas: {e}")); me.state = shared::FANS_NO_DRIVER; }
            Ok(lpc) => {
                let opened = me.locked(|| fan_nct::Nct::open(lpc));
                match opened {
                    Some(Ok(nct)) => { log(&format!("ventoinhas: {} achado", nct.chip.name())); me.state = shared::FANS_OK; me.nct = Some(nct); }
                    Some(Err(e)) => { log(&format!("ventoinhas: {e}")); me.state = shared::FANS_NO_CHIP; }
                    None => { log("ventoinhas: barramento ocupado por outro programa"); me.state = shared::FANS_NO_CHIP; }
                }
            }
        }
        me
    }

    fn locked<T>(&self, f: impl FnOnce() -> T) -> Option<T> {
        unsafe {
            let waited = WaitForSingleObject(self.isa, 200);
            if waited != WAIT_OBJECT_0 && waited != WAIT_ABANDONED { return None; }
            let out = f();
            let _ = ReleaseMutex(self.isa);
            Some(out)
        }
    }

    /// O pedido da Vitrine (sem memória ou sem pedido: tudo no automático).
    fn read_command(&mut self) -> shared::FanCommand {
        unsafe {
            if self.command.is_none() {
                if let Ok(handle) = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(shared::FANS_MAPPING)) {
                    let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, shared::FANS_SIZE);
                    if view.Value.is_null() { let _ = CloseHandle(handle); } else { self.command = Some((handle, view.Value as *const shared::FanCommand)); }
                }
            }
            let Some((_, view)) = self.command else { return shared::FanCommand::default() };
            let c = std::ptr::read_volatile(view);
            if c.magic != shared::FANS_MAGIC || c.version != shared::VERSION { return shared::FanCommand::default(); }
            shared::clamp_command(c)
        }
    }

    fn tick(&mut self, cpu_temp: f32, out: &mut shared::Snapshot) {
        out.fan_state = self.state;
        if self.nct.is_none() { return; }
        let command = self.read_command();
        // Proteção: com a CPU quente demais, o que estiver em manual vai a 100%.
        if cpu_temp.is_finite() {
            if cpu_temp >= shared::SAFE_HOT_C && !self.safety { self.safety = true; log(&format!("ventoinhas: CPU a {cpu_temp:.0} C, tudo a 100%")); }
            if cpu_temp <= shared::SAFE_BACK_C && self.safety { self.safety = false; log("ventoinhas: CPU voltou, pedido de volta"); }
        }
        let wanted = (command, self.safety);
        // Reaplica de tempos em tempos: a BIOS ou outro programa pode ter mexido.
        let due = self.applied != Some(wanted) || self.applied_at.elapsed() > Duration::from_secs(10);
        let safety = self.safety;
        let nct = self.nct.as_mut().unwrap();
        let isa = self.isa;
        let lock = || unsafe { let w = WaitForSingleObject(isa, 200); w == WAIT_OBJECT_0 || w == WAIT_ABANDONED };
        if !lock() { return; }
        if due {
            for ch in 0..nct.chip.fans {
                let target = if fan_nct::is_pump(ch) { command.pump } else { command.fans };
                if target == 0 {
                    if nct.is_ours(ch) { nct.set_auto(ch); }
                } else {
                    nct.set_manual(ch, if safety { 100 } else { target });
                }
            }
            self.applied = Some(wanted);
            self.applied_at = Instant::now();
        }
        out.fan_chip = nct.chip.id as u32;
        out.fan_count = nct.chip.fans as u32;
        for ch in 0..nct.chip.fans.min(shared::MAX_FANS) {
            out.fan_rpm[ch] = nct.fan_rpm(ch).unwrap_or(shared::NONE);
            out.fan_pwm[ch] = nct.fan_pwm(ch).unwrap_or(shared::NONE);
            if nct.is_ours(ch) { out.fan_manual |= 1 << ch; }
        }
        unsafe { let _ = ReleaseMutex(isa); }
        out.flags |= shared::FLAG_FANS;
        if safety { out.fan_state = shared::FANS_SAFETY; }
    }
}

impl Drop for Fans {
    fn drop(&mut self) {
        if let Some(mut nct) = self.nct.take() {
            if self.locked(|| nct.restore_all()).is_some() { log("ventoinhas: devolvidas ao automatico da BIOS"); }
        }
        unsafe {
            if let Some((handle, view)) = self.command.take() {
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: view as *mut _ });
                let _ = CloseHandle(handle);
            }
            if !self.isa.is_invalid() { let _ = CloseHandle(self.isa); }
        }
    }
}

/* ------------------------------ CPU total ------------------------------ */

#[derive(Default)]
struct CpuUsage { last: Option<(u64, u64)> }
impl CpuUsage {
    fn sample(&mut self) -> f32 {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { if windows::Win32::System::Threading::GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() { return shared::NONE; } }
        let v = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        let (idle, total) = (v(idle), v(kernel) + v(user));
        let usage = self.last.map(|(i, t)| {
            let dt = total.saturating_sub(t);
            if dt == 0 { shared::NONE } else { (1.0 - idle.saturating_sub(i) as f32 / dt as f32).clamp(0.0, 1.0) * 100.0 }
        }).unwrap_or(shared::NONE);
        self.last = Some((idle, total));
        usage
    }
}

/* ------------------------------ laço ------------------------------ */

fn vitrine_alive() -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return true };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case("vitrine.exe") { found = true; break; }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

struct Mapping { handle: HANDLE, view: *mut shared::Snapshot }

fn create_mapping() -> Result<Mapping, String> {
    unsafe {
        // Sistema e administradores: tudo. Usuários interativos: só leitura.
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GR;;;IU)"), 1, &mut descriptor, None)
            .map_err(|e| format!("descritor: {e}"))?;
        let attributes = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor.0, bInheritHandle: false.into() };
        let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, Some(&attributes), PAGE_READWRITE, 0, shared::SIZE as u32, &HSTRING::from(shared::MAPPING));
        let _ = LocalFree(HLOCAL(descriptor.0));
        let handle = handle.map_err(|e| format!("memória compartilhada: {e}"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Alguém criou o nome antes: pode ter outra lista de acesso. Não escrevemos em memória alheia.
            let _ = CloseHandle(handle);
            return Err("o nome da memória compartilhada já existia".into());
        }
        let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, shared::SIZE);
        if view.Value.is_null() { let _ = CloseHandle(handle); return Err("MapViewOfFile".into()); }
        Ok(Mapping { handle, view: view.Value as *mut shared::Snapshot })
    }
}

struct Sensors { nvml: Option<Nvml>, pawn: Option<Pawn>, cpu: CpuUsage, etw: bool, frequency: i64, fans: Fans }

impl Sensors {
    fn open() -> Self {
        let etw = match start_etw() { Ok(()) => true, Err(e) => { log(&format!("ETW indisponivel: {e}")); false } };
        let pawn = match Pawn::open() { Ok(p) => Some(p), Err(e) => { log(&e); None } };
        let nvml = Nvml::open();
        if nvml.is_none() { log("NVML indisponivel (sem placa NVIDIA?)"); }
        let mut frequency = 0i64;
        unsafe { let _ = QueryPerformanceFrequency(&mut frequency); }
        let fans = Fans::open();
        Self { nvml, pawn, cpu: CpuUsage::default(), etw, frequency: frequency.max(1), fans }
    }
    fn sample(&mut self) -> shared::Snapshot {
        let mut out = shared::Snapshot::default();
        out.tick_ms = unsafe { GetTickCount64() };
        out.cpu_usage = self.cpu.sample();
        if let Some(temp) = self.pawn.as_ref().and_then(Pawn::tctl) { out.cpu_temp = temp; out.flags |= shared::FLAG_CPU_TEMP; }
        if self.nvml.as_ref().is_some_and(|n| n.sample(&mut out)) { out.flags |= shared::FLAG_GPU; }
        self.fans.tick(out.cpu_temp, &mut out);
        if self.etw {
            out.flags |= shared::FLAG_ETW;
            let mut now = 0i64;
            unsafe { let _ = QueryPerformanceCounter(&mut now); }
            let table = fps_table(now, self.frequency);
            out.proc_count = table.len() as u32;
            out.procs[..table.len()].copy_from_slice(&table);
        }
        out
    }
}

fn run() {
    unsafe {
        let instance = CreateMutexW(None, true, &HSTRING::from(shared::INSTANCE_MUTEX));
        if instance.is_err() || GetLastError() == ERROR_ALREADY_EXISTS { return; }
        // A Vitrine (sem elevação) precisa poder sinalizar: usuários interativos
        // ganham só EVENT_MODIFY_STATE | SYNCHRONIZE.
        let stop = {
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x100002;;;IU)"), 1, &mut descriptor, None).is_err() { return; }
            let attributes = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor.0, bInheritHandle: false.into() };
            let event = CreateEventW(Some(&attributes), true, false, &HSTRING::from(shared::STOP_EVENT));
            let _ = LocalFree(HLOCAL(descriptor.0));
            match event { Ok(e) => e, Err(_) => return }
        };
        // A Vitrine pode ter deixado o evento sinalizado de um pedido anterior.
        let _ = ResetEvent(stop);
        let mapping = match create_mapping() { Ok(m) => m, Err(e) => { log(&e); return } };
        log("ajudante iniciado");
        let mut sensors = Sensors::open();
        let mut last_alive = Instant::now();
        loop {
            let snapshot = sensors.sample();
            shared::publish(mapping.view, &snapshot);
            if WaitForSingleObject(stop, 500) == WAIT_OBJECT_0 { log("parado pelo Matrix"); break; }
            if vitrine_alive() { last_alive = Instant::now(); }
            else if last_alive.elapsed() > Duration::from_secs(5) { log("Matrix fechou: parando"); break; }
        }
        stop_session();
        let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: mapping.view.cast() });
        let _ = CloseHandle(mapping.handle);
        let _ = CloseHandle(stop);
    }
}

/// Diagnóstico das ventoinhas, SÓ LEITURA: acha o chip e lê RPM e PWM de cada canal
/// duas vezes, sem pôr nada em manual. Precisa de administrador (o PawnIO).
fn fans_test(output: Option<PathBuf>) {
    let mut text = format!("elevado={}
", elevated());
    let mut fans = Fans::open();
    text.push_str(&format!("estado={}
", fans.state));
    for rodada in 0..2 {
        if let Some(nct) = fans.nct.as_mut() {
            let isa = fans.isa;
            let ok = unsafe { let w = WaitForSingleObject(isa, 500); w == WAIT_OBJECT_0 || w == WAIT_ABANDONED };
            text.push_str(&format!("rodada {rodada} ({}) barramento={ok}
", nct.chip.name()));
            if ok {
                for ch in 0..nct.chip.fans {
                    let rpm = nct.fan_rpm(ch);
                    let pwm = nct.fan_pwm(ch);
                    text.push_str(&format!("  {ch} {:<15} rpm={:?} pwm={:?}
", fan_nct::CHANNEL_NAMES[ch], rpm.map(|v| v.round()), pwm.map(|v| v.round())));
                }
                unsafe { let _ = ReleaseMutex(isa); }
            }
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    drop(fans);
    match output { Some(path) => { let _ = std::fs::write(path, text); } None => println!("{text}") }
}

/// Teste de ESCRITA, curto: o canal 3 (Extra Flow Fan) a 60% por 5 s, e depois de volta
/// exatamente ao que estava (modo e valor). A bomba não é tocada.
fn fans_write_test(output: Option<PathBuf>) {
    const CH: usize = 3;
    let mut text = format!("elevado={}
", elevated());
    let mut fans = Fans::open();
    let isa = fans.isa;
    let lock = || unsafe { let w = WaitForSingleObject(isa, 500); w == WAIT_OBJECT_0 || w == WAIT_ABANDONED };
    if let Some(nct) = fans.nct.as_mut() {
        let mut ler = |nct: &mut fan_nct::Nct<LpcModule>, quando: &str, text: &mut String| {
            if lock() {
                text.push_str(&format!("{quando}: rpm={:?} pwm={:?}
", nct.fan_rpm(CH).map(|v| v.round()), nct.fan_pwm(CH).map(|v| v.round())));
                unsafe { let _ = ReleaseMutex(isa); }
            }
        };
        ler(nct, "antes", &mut text);
        if lock() { let ok = nct.set_manual(CH, 60); unsafe { let _ = ReleaseMutex(isa); } text.push_str(&format!("set_manual(60)={ok}
")); }
        for t in [1, 3, 5] {
            std::thread::sleep(Duration::from_secs(if t == 1 { 1 } else { 2 }));
            ler(nct, &format!("{t}s em 60%"), &mut text);
        }
        if lock() { let ok = nct.restore_exact(CH); unsafe { let _ = ReleaseMutex(isa); } text.push_str(&format!("devolvido={ok}
")); }
        std::thread::sleep(Duration::from_secs(3));
        ler(nct, "3s depois de devolver", &mut text);
    } else {
        text.push_str(&format!("sem chip (estado {})
", fans.state));
    }
    drop(fans);
    match output { Some(path) => { let _ = std::fs::write(path, text); } None => println!("{text}") }
}

/// Teste dos dois grupos: todas as fans a 50% por 6 s, depois a bomba a 60% por 6 s,
/// e tudo de volta exatamente ao que estava.
fn fans_group_test(output: Option<PathBuf>) {
    let mut text = format!("elevado={}
", elevated());
    let mut fans = Fans::open();
    let isa = fans.isa;
    let lock = || unsafe { let w = WaitForSingleObject(isa, 500); w == WAIT_OBJECT_0 || w == WAIT_ABANDONED };
    let unlock = || unsafe { let _ = ReleaseMutex(isa); };
    if let Some(nct) = fans.nct.as_mut() {
        let n = nct.chip.fans;
        let ler = |nct: &mut fan_nct::Nct<LpcModule>, quando: &str, text: &mut String| {
            if !lock() { return; }
            let linha: Vec<String> = (0..n).map(|ch| format!("{}={:.0}rpm/{:.0}%", fan_nct::CHANNEL_NAMES[ch], nct.fan_rpm(ch).unwrap_or(-1.0), nct.fan_pwm(ch).unwrap_or(-1.0))).collect();
            unlock();
            text.push_str(&format!("{quando}: {}
", linha.join("  ")));
        };
        ler(nct, "antes", &mut text);
        for (grupo, pct, bomba) in [("fans", 50u32, false), ("bomba", 60, true)] {
            if lock() { for ch in 0..n { if fan_nct::is_pump(ch) == bomba { nct.set_manual(ch, pct); } } unlock(); }
            std::thread::sleep(Duration::from_secs(6));
            ler(nct, &format!("{grupo} a {pct}% (6s)"), &mut text);
            if lock() { for ch in 0..n { nct.restore_exact(ch); } unlock(); }
            std::thread::sleep(Duration::from_secs(4));
            ler(nct, &format!("{grupo} devolvido (4s)"), &mut text);
        }
    } else {
        text.push_str(&format!("sem chip (estado {})
", fans.state));
    }
    drop(fans);
    match output { Some(path) => { let _ = std::fs::write(path, text); } None => println!("{text}") }
}

/// Diagnóstico sem elevação: abre o que der, mede duas vezes e grava em texto.
fn test_once(output: Option<PathBuf>) {
    // Com um ajudante de verdade rodando, abrir outra sessão derrubaria a dele.
    unsafe {
        if let Ok(other) = OpenMutexW(SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000), false, &HSTRING::from(shared::INSTANCE_MUTEX)) {
            let _ = CloseHandle(other);
            let text = "o ajudante ja esta rodando; teste nao executado".to_string();
            match output { Some(path) => { let _ = std::fs::write(path, text); } None => println!("{text}") }
            return;
        }
    }
    let mut sensors = Sensors::open();
    let _ = sensors.sample();
    std::thread::sleep(Duration::from_millis(3000));
    let s = sensors.sample();
    let text = format!(
        "elevado={} etw={} ({}) pawnio={} nvml={}\ncpu_temp={:.1} cpu_uso={:.1}\ngpu_temp={:.0} gpu_uso={:.0} vram={:.0}/{:.0} MB potencia={:.0} W clock={:.0} MHz\nprocessos_com_fps={}\n{}",
        elevated(), sensors.etw, ETW_DIAG.lock().map(|d| d.clone()).unwrap_or_default(), sensors.pawn.is_some(), sensors.nvml.is_some(),
        s.cpu_temp, s.cpu_usage, s.gpu_temp, s.gpu_usage, s.gpu_mem_used_mb, s.gpu_mem_total_mb, s.gpu_power_w, s.gpu_clock_mhz,
        s.proc_count,
        s.procs[..s.proc_count as usize].iter().map(|p| format!("  pid {} fps {:.0} 1% {:.0} {:.2} ms", p.pid, p.fps, p.low1, p.frame_ms)).collect::<Vec<_>>().join("\n"));
    if sensors.etw { stop_session(); }
    match output { Some(path) => { let _ = std::fs::write(path, text); } None => println!("{text}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*, Dxgi::*};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// Um apresentador de ritmo conhecido numa janela escondida, até `stop`.
    /// `testes`: uma chamada `Present(DXGI_PRESENT_TEST)` entre cada quadro, como
    /// um jogo coberto ou minimizado faz (não é quadro nenhum).
    fn apresentador(hz: f64, testes: bool, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<u64> {
        std::thread::spawn(move || unsafe {
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("STATIC"), windows::core::w!("fps-teste"), WS_POPUP,
                0, 0, 320, 240, None, None, None, None).expect("janela");
            let desc = DXGI_SWAP_CHAIN_DESC {
                BufferDesc: DXGI_MODE_DESC { Width: 320, Height: 240, Format: DXGI_FORMAT_B8G8R8A8_UNORM, ..Default::default() },
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                OutputWindow: hwnd,
                Windowed: true.into(),
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let (mut chain, mut device) = (None, None);
            D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None,
                D3D11_SDK_VERSION, Some(&desc), Some(&mut chain), Some(&mut device), None, None).expect("D3D11");
            let chain: IDXGISwapChain = chain.unwrap();
            let periodo = Duration::from_secs_f64(1.0 / hz);
            let inicio = Instant::now();
            let mut quadros = 0u64;
            while !stop.load(Ordering::Relaxed) {
                let _ = chain.Present(0, DXGI_PRESENT(0));
                quadros += 1;
                if testes { let _ = chain.Present(0, DXGI_PRESENT_TEST); }
                let alvo = inicio + periodo * quadros as u32;
                while Instant::now() < alvo {
                    let falta = alvo.saturating_duration_since(Instant::now());
                    if falta > Duration::from_millis(2) { std::thread::sleep(falta - Duration::from_millis(1)); } else { std::hint::spin_loop(); }
                }
            }
            let _ = DestroyWindow(hwnd);
            drop(device);
            quadros
        })
    }

    /// Lê o FPS deste processo como o laço do ajudante: uma amostra a cada 500 ms.
    fn medir(sensors: &mut Sensors, segundos: f64) -> Vec<f32> {
        let pid = std::process::id();
        let mut lidas = Vec::new();
        let fim = Instant::now() + Duration::from_secs_f64(segundos);
        while Instant::now() < fim {
            std::thread::sleep(Duration::from_millis(500));
            lidas.push(sensors.sample().fps_of(pid).map_or(0.0, |p| p.fps));
        }
        lidas
    }

    fn cenario(sensors: &mut Sensors, nome: &str, ritmos: &[(f64, bool)], esperado: f32) -> (f32, f32, f32) {
        if let Ok(mut g) = PRESENTS.lock() { *g = None; }
        let stop = Arc::new(AtomicBool::new(false));
        let fios: Vec<_> = ritmos.iter().map(|&(hz, t)| apresentador(hz, t, stop.clone())).collect();
        // Os primeiros dois segundos enchem a janela de medida.
        std::thread::sleep(Duration::from_secs(2));
        let lidas = medir(sensors, 6.0);
        stop.store(true, Ordering::Relaxed);
        for f in fios { let _ = f.join(); }
        let mut ord = lidas.clone();
        ord.sort_by(f32::total_cmp);
        let (min, med, max) = (ord[0], ord[ord.len() / 2], ord[ord.len() - 1]);
        eprintln!("{nome}: esperado {esperado} · mínimo {min:.1} · mediana {med:.1} · máximo {max:.1} · lidas {lidas:.0?}");
        (min, med, max)
    }

    /// Roda à mão (abre uma sessão de ETW, que este PC permite sem elevação):
    /// `cargo test --bin vitrine_sensor fps_de_ritmo_conhecido -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn fps_de_ritmo_conhecido() {
        let mut sensors = Sensors::open();
        assert!(sensors.etw, "ETW indisponível");
        let a = cenario(&mut sensors, "uma superfície a 100", &[(100.0, false)], 100.0);
        let b = cenario(&mut sensors, "100 com Present de teste entre os quadros", &[(100.0, true)], 100.0);
        let c = cenario(&mut sensors, "100 e uma segunda superfície a 30", &[(100.0, false), (30.0, false)], 100.0);
        let d = cenario(&mut sensors, "30", &[(30.0, false)], 30.0);
        let e = cenario(&mut sensors, "240", &[(240.0, false)], 240.0);
        stop_session();
        for (nome, alvo, (min, med, max)) in [("uma superfície", 100.0, a), ("Present de teste", 100.0, b), ("duas superfícies", 100.0, c), ("30", 30.0, d), ("240", 240.0, e)] {
            assert!((med - alvo).abs() <= alvo * 0.03, "{nome}: mediana {med}");
            assert!(min >= alvo * 0.95 && max <= alvo * 1.05, "{nome}: de {min} a {max}");
        }
    }
}
