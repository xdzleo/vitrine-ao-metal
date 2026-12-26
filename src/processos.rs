//! O gerenciador de tarefas do celular: os processos do PC e encerrar o que travou.
//!
//! COMO O DO WINDOWS, AGRUPADO POR PROGRAMA: quarenta `chrome.exe` são uma linha "Google
//! Chrome" com a soma de CPU e memória, e encerrar a linha encerra todos. "Aplicativos" são
//! os que têm janela na barra de tarefas (o título vem dela); o resto é "Em segundo plano".
//! O nome amigável vem da descrição do executável (`FileDescription`), guardada por caminho.
//!
//! CPU EM PORCENTAGEM DO PC INTEIRO: o tempo de CPU de cada processo entre duas leituras,
//! dividido pelo tempo de relógio vezes os núcleos. A primeira leitura não tem com o que
//! comparar e sai zerada; o celular lê de novo a cada 2 s.
//!
//! ENCERRAR TEM GUARDA: o processo é conferido pelo nome na hora (o PID pode ter sido
//! reaproveitado desde a leitura), e os que derrubam o Windows ou o próprio Tungsten ficam
//! de fora — o servidor recusa mesmo que alguém peça direto.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;

/// Processos que derrubam o Windows, a sessão ou o próprio Tungsten se encerrados.
const PROTEGIDOS: &[&str] = &[
    "system", "registry", "idle", "secure system", "memory compression", "smss.exe", "csrss.exe",
    "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe",
    "fontdrvhost.exe", "dwm.exe", "sihost.exe", "ctfmon.exe", "msmpeng.exe", "audiodg.exe",
    "vitrine.exe", "vitrine_shell.exe", "vitrine_sensor.exe", "ui_bridge.exe", "steam_achievements.exe",
    "torrent_host.exe", "xodus-service.exe", "matrix_celular.exe", "matrix_retomar_host.exe",
];

pub fn protegido(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    PROTEGIDOS.contains(&n.as_str())
}

fn tempo(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

struct Amostra {
    quando: Instant,
    cpu: HashMap<u32, u64>,
    sistema: Option<(u64, u64)>,
}
static ANTERIOR: Mutex<Option<Amostra>> = Mutex::new(None);
static DESCRICOES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// A descrição do executável ("Google Chrome"), guardada por caminho.
fn descricao(caminho: &str) -> String {
    if caminho.is_empty() { return String::new(); }
    if let Some(d) = DESCRICOES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(caminho).cloned()) {
        return d;
    }
    let d = unsafe { ler_descricao(caminho) }.unwrap_or_default();
    DESCRICOES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(caminho.to_string(), d.clone());
    d
}

unsafe fn ler_descricao(caminho: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let arquivo = HSTRING::from(caminho);
    let tamanho = GetFileVersionInfoSizeW(&arquivo, None);
    if tamanho == 0 || tamanho > 4 * 1024 * 1024 { return None; }
    let mut buf = vec![0u8; tamanho as usize];
    GetFileVersionInfoW(&arquivo, 0, tamanho, buf.as_mut_ptr().cast()).ok()?;
    let mut ptr = std::ptr::null_mut();
    let mut len = 0u32;
    let traducao = if VerQueryValueW(buf.as_ptr().cast(), &HSTRING::from("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() && len >= 4 {
        let p = ptr as *const u16;
        format!("{:04x}{:04x}", *p, *p.add(1))
    } else {
        "040904b0".to_string()
    };
    for t in [traducao.as_str(), "040904b0", "041604b0", "040904e4"] {
        let chave = HSTRING::from(format!("\\StringFileInfo\\{t}\\FileDescription"));
        if VerQueryValueW(buf.as_ptr().cast(), &chave, &mut ptr, &mut len).as_bool() && len > 1 {
            let s = std::slice::from_raw_parts(ptr as *const u16, len as usize);
            let fim = s.iter().position(|c| *c == 0).unwrap_or(s.len());
            let texto = String::from_utf16_lossy(&s[..fim]).trim().to_string();
            if !texto.is_empty() { return Some(texto); }
        }
    }
    None
}

/// O executável e o nome amigável de um processo ("chrome.exe", "Google Chrome").
pub fn nome_do_pid(pid: u32) -> Option<(String, String)> {
    let caminho = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        String::from_utf16_lossy(&buf[..n as usize])
    };
    let exe = caminho.rsplit('\\').next()?.to_string();
    let nome = descricao(&caminho);
    let nome = if nome.is_empty() { exe.trim_end_matches(".exe").to_string() } else { nome };
    Some((exe, nome))
}

/// Os PIDs com janela na barra de tarefas, com o título da janela.
fn janelas() -> HashMap<u32, String> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let mapa = &mut *(l.0 as *mut HashMap<u32, String>);
        let estilo = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let dono = GetWindow(h, GW_OWNER).unwrap_or_default();
        if IsWindowVisible(h).as_bool() && dono.0.is_null() && estilo & WS_EX_TOOLWINDOW.0 == 0 {
            let n = GetWindowTextLengthW(h);
            if n > 0 {
                let mut buf = vec![0u16; n as usize + 1];
                let lido = GetWindowTextW(h, &mut buf);
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let titulo = String::from_utf16_lossy(&buf[..lido.max(0) as usize]);
                if pid != 0 && !titulo.trim().is_empty() { mapa.entry(pid).or_insert(titulo); }
            }
        }
        BOOL(1)
    }
    let mut mapa: HashMap<u32, String> = HashMap::new();
    unsafe { let _ = EnumWindows(Some(cada), LPARAM(&mut mapa as *mut _ as isize)); }
    mapa
}

struct Proc { pid: u32, nome: String, caminho: String, memoria: u64, cpu: u64 }

fn instantaneo() -> Vec<Proc> {
    let mut saida = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return saida };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(foto, &mut e).is_ok();
        while ok {
            let fim = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let nome = String::from_utf16_lossy(&e.szExeFile[..fim]);
            let pid = e.th32ProcessID;
            let (mut caminho, mut memoria, mut cpu) = (String::new(), 0, 0);
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buf = [0u16; 1024];
                let mut n = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                    caminho = String::from_utf16_lossy(&buf[..n as usize]);
                }
                let mut m = windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS::default();
                if windows::Win32::System::ProcessStatus::K32GetProcessMemoryInfo(h, &mut m, std::mem::size_of_val(&m) as u32).as_bool() {
                    memoria = m.WorkingSetSize as u64;
                }
                let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u).is_ok() { cpu = tempo(k) + tempo(u); }
                let _ = CloseHandle(h);
            }
            if pid != 0 { saida.push(Proc { pid, nome, caminho, memoria, cpu }); }
            ok = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    saida
}

pub fn sistema() -> Option<(u64, u64)> {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).ok()?; }
    // (ocioso, total): o tempo de núcleo já inclui o ocioso.
    Some((tempo(i), tempo(k) + tempo(u)))
}

pub fn memoria_total() -> (u64, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { if GlobalMemoryStatusEx(&mut m).is_err() { return (0, 0); } }
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

/// Um programa da lista: todos os processos com o mesmo executável juntos.
#[derive(Clone, Debug, Default)]
pub struct Programa {
    /// O nome amigável ("Google Chrome"), ou o executável sem o ".exe".
    pub nome: String,
    pub exe: String,
    /// O caminho do executável (o ícone sai dele); vazio quando o Windows não deixa ler.
    pub caminho: String,
    /// O título da janela, quando é um aplicativo.
    pub titulo: String,
    pub pids: Vec<u32>,
    pub memoria: u64,
    /// Porcentagem do PC inteiro.
    pub cpu: f32,
    /// Tem janela na barra de tarefas.
    pub app: bool,
    /// Do Windows ou do Tungsten: não se encerra daqui.
    pub protegido: bool,
}

/// O PC agora: os programas (aplicativos primeiro, o mais pesado no alto), a CPU e a memória.
#[derive(Clone, Debug, Default)]
pub struct Resumo {
    pub programas: Vec<Programa>,
    pub cpu: f32,
    pub memoria_usada: u64,
    pub memoria_total: u64,
    /// Quantos processos ao todo.
    pub quantos: usize,
}

/// A lista agrupada, a mais pesada primeiro, com CPU e memória do PC inteiro.
pub fn resumo() -> Resumo {
    let procs = instantaneo();
    let janelas = janelas();
    let agora = Instant::now();
    let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let sis = sistema();
    let mut anterior = ANTERIOR.lock().unwrap_or_else(|e| e.into_inner());
    let (dt, antes_cpu, antes_sis) = match anterior.as_ref() {
        Some(a) => (agora.duration_since(a.quando).as_secs_f64(), Some(&a.cpu), a.sistema),
        None => (0.0, None, None),
    };
    // Tempo de CPU em unidades de 100 ns; o relógio, em segundos.
    let pct = |pid: u32, cpu: u64| -> f64 {
        match antes_cpu.and_then(|m| m.get(&pid)) {
            Some(&c) if dt > 0.2 && cpu >= c => ((cpu - c) as f64 / 1e7) / (dt * nucleos) * 100.0,
            _ => 0.0,
        }
    };
    let cpu_total = match (antes_sis, sis) {
        (Some((i0, t0)), Some((i1, t1))) if t1 > t0 => (1.0 - (i1 - i0) as f64 / (t1 - t0) as f64) * 100.0,
        _ => 0.0,
    };

    struct Grupo { nome: String, exe: String, titulo: String, pids: Vec<u32>, memoria: u64, cpu: f64, app: bool }
    let mut grupos: HashMap<String, Grupo> = HashMap::new();
    let eu = std::process::id();
    for p in &procs {
        let chave = p.nome.to_ascii_lowercase();
        let g = grupos.entry(chave).or_insert_with(|| Grupo {
            nome: String::new(), exe: p.nome.clone(), titulo: String::new(), pids: Vec::new(), memoria: 0, cpu: 0.0, app: false,
        });
        if g.nome.is_empty() { g.nome = descricao(&p.caminho); }
        if let Some(t) = janelas.get(&p.pid) {
            g.app = true;
            if g.titulo.is_empty() { g.titulo = t.clone(); }
        }
        g.pids.push(p.pid);
        g.memoria += p.memoria;
        g.cpu += pct(p.pid, p.cpu);
    }
    let mut lista: Vec<Grupo> = grupos.into_values().collect();
    lista.sort_by(|a, b| b.app.cmp(&a.app).then(b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal)).then(b.memoria.cmp(&a.memoria)));
    let caminhos: HashMap<String, String> = procs.iter().filter(|p| !p.caminho.is_empty()).map(|p| (p.nome.to_ascii_lowercase(), p.caminho.clone())).collect();
    let programas: Vec<Programa> = lista.into_iter().map(|g| Programa {
        nome: if g.nome.is_empty() { g.exe.trim_end_matches(".exe").to_string() } else { g.nome },
        caminho: caminhos.get(&g.exe.to_ascii_lowercase()).cloned().unwrap_or_default(),
        protegido: protegido(&g.exe) || g.pids.contains(&eu),
        exe: g.exe, titulo: g.titulo, pids: g.pids, memoria: g.memoria,
        cpu: ((g.cpu.clamp(0.0, 100.0) * 10.0).round() / 10.0) as f32, app: g.app,
    }).collect();
    *anterior = Some(Amostra { quando: agora, cpu: procs.iter().map(|p| (p.pid, p.cpu)).collect(), sistema: sis });
    let (usada, total) = memoria_total();
    Resumo { programas, cpu: ((cpu_total.clamp(0.0, 100.0) * 10.0).round() / 10.0) as f32, memoria_usada: usada, memoria_total: total, quantos: procs.len() }
}

/// A lista para o celular (JSON): a mesma de `resumo`.
pub fn listar() -> serde_json::Value {
    let r = resumo();
    let processos: Vec<serde_json::Value> = r.programas.iter().map(|g| serde_json::json!({
        "nome": g.nome, "exe": g.exe, "titulo": g.titulo, "pids": g.pids, "quantos": g.pids.len(),
        "memoria": g.memoria, "cpu": g.cpu, "app": g.app, "protegido": g.protegido,
    })).collect();
    serde_json::json!({
        "processos": processos, "cpu": r.cpu,
        "memoria_usada": r.memoria_usada, "memoria_total": r.memoria_total, "quantos": r.quantos,
    })
}

/// Encerra os processos `pids` que ainda se chamam `exe`. Devolve (encerrados, falhas).
pub fn encerrar(exe: &str, pids: &[u32]) -> Result<(usize, usize), String> {
    if protegido(exe) {
        return Err(format!("{exe} é do Windows ou do Matrix e não pode ser encerrado daqui"));
    }
    let eu = std::process::id();
    let atuais: HashMap<u32, String> = instantaneo().into_iter().map(|p| (p.pid, p.nome)).collect();
    let (mut feitos, mut falhas) = (0, 0);
    for &pid in pids {
        // O PID pode ter sido reaproveitado por outro programa desde a leitura.
        if pid == eu || !atuais.get(&pid).is_some_and(|n| n.eq_ignore_ascii_case(exe)) { continue; }
        let ok = unsafe {
            match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(h) => { let r = TerminateProcess(h, 1).is_ok(); let _ = CloseHandle(h); r }
                Err(_) => false,
            }
        };
        if ok { feitos += 1 } else { falhas += 1 }
    }
    if feitos == 0 && falhas == 0 {
        return Err(format!("{exe} já não está aberto"));
    }
    Ok((feitos, falhas))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_windows_e_o_tungsten_ficam_de_fora() {
        for n in ["csrss.exe", "LSASS.EXE", "svchost.exe", "dwm.exe", "vitrine.exe", "System"] {
            assert!(protegido(n), "{n}");
            assert!(encerrar(n, &[4]).is_err(), "{n}");
        }
        for n in ["chrome.exe", "explorer.exe", "Steam.exe", "notepad.exe"] {
            assert!(!protegido(n), "{n}");
        }
    }

    #[test]
    fn encerrar_confere_o_nome_do_pid() {
        // O PID deste teste não se chama notepad.exe: nada é encerrado.
        assert!(encerrar("notepad.exe", &[std::process::id()]).is_err());
    }

    #[test]
    #[ignore = "lê os processos deste PC"]
    fn lista_os_processos_deste_pc() {
        let _ = listar();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let v = listar();
        let p = v["processos"].as_array().unwrap();
        println!("{} grupos, {} processos, CPU {}%, memória {}/{} MB", p.len(), v["quantos"], v["cpu"],
            v["memoria_usada"].as_u64().unwrap() / 1_000_000, v["memoria_total"].as_u64().unwrap() / 1_000_000);
        for g in p.iter().take(12) { println!("  {} | {} | {} x{} | {:.1}% | {} MB | app={} prot={}", g["nome"], g["titulo"], g["exe"], g["quantos"], g["cpu"].as_f64().unwrap(), g["memoria"].as_u64().unwrap() / 1_000_000, g["app"], g["protegido"]); }
        assert!(p.len() > 10);
        assert!(p.iter().any(|g| g["exe"].as_str().is_some_and(|e| e.eq_ignore_ascii_case("explorer.exe"))));
    }
}
