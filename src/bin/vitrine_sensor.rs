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
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../easyfps_shared.rs"]
mod shared;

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
const SESSION: &str = "VitrineEasyFPS";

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

#[derive(Default)]
struct Presents { by_pid: HashMap<u32, VecDeque<i64>> }
static PRESENTS: Mutex<Option<Presents>> = Mutex::new(None);
static ETW_DIAG: Mutex<String> = Mutex::new(String::new());

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let header = &(*record).EventHeader;
    let id = header.EventDescriptor.Id;
    let present = (header.ProviderId == DXGI && (id == 42 || id == 55)) || (header.ProviderId == D3D9 && id == 1);
    if !present { return; }
    if let Ok(mut guard) = PRESENTS.lock() {
        let presents = guard.get_or_insert_with(Presents::default);
        if presents.by_pid.len() > 256 && !presents.by_pid.contains_key(&header.ProcessId) { return; }
        let list = presents.by_pid.entry(header.ProcessId).or_default();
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
        props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        props.BufferSize = 64;
        props.MinimumBuffers = 4;
        props.MaximumBuffers = 32;
        props.FlushTimer = 1;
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
        logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = OpenTraceW(&mut logfile);
        if trace.Value == u64::MAX { log("OpenTrace falhou"); return; }
        let status = ProcessTrace(&[trace], None, None);
        if status != ERROR_SUCCESS { log(&format!("ProcessTrace terminou: {}", status.0)); }
        let _ = CloseTrace(trace);
    }).map_err(|e| e.to_string())?;
    Ok(())
}

/// FPS por processo a partir dos carimbos dos últimos 5 s.
fn fps_table(now: i64, frequency: i64) -> Vec<shared::ProcFps> {
    let Ok(mut guard) = PRESENTS.lock() else { return Vec::new() };
    let Some(presents) = guard.as_mut() else { return Vec::new() };
    let horizon = now - frequency * 5;
    let second = now - frequency;
    let mut out = Vec::new();
    presents.by_pid.retain(|_, list| {
        while list.front().is_some_and(|t| *t < horizon) { list.pop_front(); }
        !list.is_empty()
    });
    for (pid, list) in &presents.by_pid {
        let recent: Vec<i64> = list.iter().copied().filter(|t| *t >= second).collect();
        if recent.is_empty() { continue; }
        let fps = recent.len() as f32 * frequency as f32 / (now - second).max(1) as f32;
        let ms = |a: i64, b: i64| (b - a) as f32 * 1000.0 / frequency as f32;
        let mut frames: Vec<f32> = list.iter().zip(list.iter().skip(1)).map(|(a, b)| ms(*a, *b)).collect();
        let recent_frames: Vec<f32> = recent.windows(2).map(|w| ms(w[0], w[1])).collect();
        let frame_ms = if recent_frames.is_empty() { shared::NONE } else { recent_frames.iter().sum::<f32>() / recent_frames.len() as f32 };
        let low1 = shared::one_percent_low(&mut frames).unwrap_or(shared::NONE);
        out.push(shared::ProcFps { pid: *pid, fps, low1, frame_ms });
    }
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

struct Sensors { nvml: Option<Nvml>, pawn: Option<Pawn>, cpu: CpuUsage, etw: bool, frequency: i64 }

impl Sensors {
    fn open() -> Self {
        let etw = match start_etw() { Ok(()) => true, Err(e) => { log(&format!("ETW indisponivel: {e}")); false } };
        let pawn = match Pawn::open() { Ok(p) => Some(p), Err(e) => { log(&e); None } };
        let nvml = Nvml::open();
        if nvml.is_none() { log("NVML indisponivel (sem placa NVIDIA?)"); }
        let mut frequency = 0i64;
        unsafe { let _ = QueryPerformanceFrequency(&mut frequency); }
        Self { nvml, pawn, cpu: CpuUsage::default(), etw, frequency: frequency.max(1) }
    }
    fn sample(&mut self) -> shared::Snapshot {
        let mut out = shared::Snapshot::default();
        out.tick_ms = unsafe { GetTickCount64() };
        out.cpu_usage = self.cpu.sample();
        if let Some(temp) = self.pawn.as_ref().and_then(Pawn::tctl) { out.cpu_temp = temp; out.flags |= shared::FLAG_CPU_TEMP; }
        if self.nvml.as_ref().is_some_and(|n| n.sample(&mut out)) { out.flags |= shared::FLAG_GPU; }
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
            if WaitForSingleObject(stop, 500) == WAIT_OBJECT_0 { log("parado pelo Tungsten"); break; }
            if vitrine_alive() { last_alive = Instant::now(); }
            else if last_alive.elapsed() > Duration::from_secs(5) { log("Tungsten fechou: parando"); break; }
        }
        stop_session();
        let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: mapping.view.cast() });
        let _ = CloseHandle(mapping.handle);
        let _ = CloseHandle(stop);
    }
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
