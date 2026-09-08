//! A single serialized owner for the game session. No process enumeration in a frame.
use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
use windows::{core::PWSTR, Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, Threading::*}, UI::WindowsAndMessaging::*}};

#[derive(Clone, Debug, Default)]
pub struct Game {
    pub target: String,
    pub name: String,
    pub steam_id: u32,
    pub xbox_id: Option<u64>,
    pub xbox_account: String,
}
pub enum Command { Launch(Game), Resume }
#[derive(Debug)]
pub enum Event { Started(Game), Ended, Error(String) }
pub struct Service { tx: mpsc::Sender<Command>, rx: mpsc::Receiver<Event> }
impl Service {
    pub fn start() -> Self {
        let (tx, commands) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut active: Option<Session> = None;
            loop {
                let command = if active.is_some() {
                    match commands.recv_timeout(Duration::from_millis(500)) {
                        Ok(c) => Some(c), Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    }
                } else { match commands.recv() { Ok(c) => Some(c), Err(_) => break } };
                match command {
                    Some(Command::Resume) => { if let Some(s) = &active { s.resume(); } }
                    Some(Command::Launch(game)) => {
                        if active.as_ref().is_some_and(|s| s.game.target == game.target && s.alive()) {
                            active.as_ref().unwrap().resume();
                            let _ = events.send(Event::Started(game));
                            continue;
                        }
                        if let Some(s) = active.as_mut() {
                            if let Err(error) = s.close() { let _ = events.send(Event::Error(error)); continue; }
                        }
                        if active.take().is_some() { let _ = events.send(Event::Ended); }
                        match Session::launch(game) {
                            Ok(s) => { let _ = events.send(Event::Started(s.game.clone())); active = Some(s); }
                            Err(error) => { let _ = events.send(Event::Error(error)); }
                        }
                    }
                    None => {}
                }
                if let Some(s) = active.as_mut() {
                    s.refresh();
                    if !s.alive() && s.last_alive.elapsed() > Duration::from_secs(3) {
                        active = None;
                        let _ = events.send(Event::Ended);
                    }
                }
            }
            // Exiting the dashboard never terminates a game. Handles simply close.
        });
        Self { tx, rx }
    }
    pub fn send(&self, command: Command) { let _ = self.tx.send(command); }
    pub fn poll(&self) -> Option<Event> { self.rx.try_recv().ok() }
}

struct Process { handle: HANDLE, pid: u32 }
impl Drop for Process { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.handle); } } }
impl Process {
    fn open(pid: u32) -> Option<Self> {
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().map(|handle| Self { handle, pid }) }
    }
    fn alive(&self) -> bool { unsafe { WaitForSingleObject(self.handle, 0) == WAIT_TIMEOUT } }
    fn path(&self) -> Option<PathBuf> {
        let mut buf = [0u16; 32768]; let mut len = buf.len() as u32;
        unsafe { QueryFullProcessImageNameW(self.handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()?; }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
    fn terminate(&self) -> Result<(), String> {
        if !self.alive() { return Ok(()); }
        // Duplicate the held handle, never reopen by PID (which could be reused).
        unsafe {
            let mut kill = HANDLE::default();
            DuplicateHandle(GetCurrentProcess(), self.handle, GetCurrentProcess(), &mut kill,
                PROCESS_TERMINATE.0 | PROCESS_SYNCHRONIZE.0, false, DUPLICATE_HANDLE_OPTIONS(0))
                .map_err(|e| format!("Nao consegui encerrar o jogo anterior: {e}"))?;
            let result = TerminateProcess(kill, 0).map_err(|e| format!("O jogo anterior recusou encerrar: {e}"));
            if result.is_ok() { WaitForSingleObject(kill, 5000); }
            let _ = CloseHandle(kill);
            result
        }
    }
}
struct Session { game: Game, root: Option<PathBuf>, processes: Vec<Process>, last_alive: Instant }
impl Session {
    fn launch(game: Game) -> Result<Self, String> {
        let root = if game.steam_id != 0 {
            Some(crate::installed::steam_games().into_iter().find(|g| g.app_id == game.steam_id)
                .ok_or("A instalacao desse jogo nao foi encontrada na Steam")?.install_dir)
        } else {
            None // Local targets are tracked by returned handle, never by a broad folder.
        };
        let handle = crate::launch::start_tracked(&game.target).ok_or("Nao consegui abrir esse jogo")?;
        let mut session = Self { game, root, processes: Vec::new(), last_alive: Instant::now() };
        // Steam's returned process is the client or a temporary launcher, never the game.
        if !handle.is_invalid() {
            if session.game.steam_id == 0 {
                session.processes.push(Process { pid: unsafe { GetProcessId(handle) }, handle });
            } else { unsafe { let _ = CloseHandle(handle); } }
        }
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            session.refresh();
            if session.alive() { return Ok(session); }
            if Instant::now() >= deadline { return Err("O jogo nao iniciou em 60 s; nao ha sessao confirmada".into()); }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    fn alive(&self) -> bool { self.processes.iter().any(Process::alive) }
    fn refresh(&mut self) {
        // Keep dead parent handles until the session ends, so child ownership
        // can be checked against the parent's lifetime instead of a bare PID.
        for child in discover_children(&self.processes) {
            if !self.processes.iter().any(|p|p.pid==child.pid) { self.processes.push(child); }
        }
        if !self.alive() { if let Some(root) = self.root.as_ref() {
            for p in discover(root) {
                if !self.processes.iter().any(|existing| existing.pid == p.pid) { self.processes.push(p); }
            }
        }
        }
        if self.alive() { self.last_alive = Instant::now(); }
    }
    fn resume(&self) { visit_windows(&self.processes, true); }
    fn close(&mut self) -> Result<(), String> {
        self.refresh();
        if let Some(root) = self.root.as_ref() {
            for p in discover(root) { if !self.processes.iter().any(|known|known.pid == p.pid) { self.processes.push(p); } }
        }
        visit_windows(&self.processes, false);
        let deadline = Instant::now() + Duration::from_secs(4);
        while self.alive() && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(50)); }
        for process in &self.processes { process.terminate()?; }
        self.refresh();
        if self.alive() { return Err("O jogo anterior ainda esta aberto; a troca foi cancelada".into()); }
        Ok(())
    }
}
fn owned_path(root: &Path, exe: &Path) -> bool {
    // Component-aware comparison excludes C:\Games\Foo2 from C:\Games\Foo.
    let root = PathBuf::from(root.to_string_lossy().to_lowercase());
    let exe = PathBuf::from(exe.to_string_lossy().to_lowercase());
    if root.parent().is_none() || !exe.starts_with(&root) { return false; }
    let name = exe.file_name().unwrap_or_default().to_string_lossy();
    !["steam.exe", "steamwebhelper.exe", "vitrine.exe", "explorer.exe", "unins000.exe", "setup.exe", "crashreporter.exe"]
        .contains(&name.as_ref())
}
fn process_times(process: &Process) -> Option<(u64,u64)> {
    unsafe {
        let (mut c,mut e,mut k,mut u) = (FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
        GetProcessTimes(process.handle,&mut c,&mut e,&mut k,&mut u).ok()?;
        let ticks=|t:FILETIME|(t.dwHighDateTime as u64)<<32|t.dwLowDateTime as u64;
        Some((ticks(c),ticks(e)))
    }
}
fn discover_children(parents: &[Process]) -> Vec<Process> {
    let mut found=Vec::new(); if parents.is_empty() { return found; }
    unsafe {
        let Ok(snapshot)=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0) else { return found; };
        let mut e=PROCESSENTRY32W { dwSize:std::mem::size_of::<PROCESSENTRY32W>() as u32,..Default::default() };
        let mut more=Process32FirstW(snapshot,&mut e).is_ok();
        while more {
            if !parents.iter().any(|p|p.pid==e.th32ProcessID) {
                if let Some(parent)=parents.iter().find(|p|p.pid==e.th32ParentProcessID) {
                    if let Some(child)=Process::open(e.th32ProcessID) {
                        if let (Some((start,end)),Some((birth,_)),Some(parent_path),Some(child_path))=(process_times(parent),process_times(&child),parent.path(),child.path()) {
                            if birth>=start && (end==0 || birth<=end) && parent_path.parent().is_some_and(|root|owned_path(root,&child_path)) {
                                found.push(child);
                            }
                        }
                    }
                }
            }
            more=Process32NextW(snapshot,&mut e).is_ok();
        }
        let _=CloseHandle(snapshot);
    }
    found
}
fn discover(root: &Path) -> Vec<Process> {
    let mut result = Vec::new();
    // Only window-owning processes can be the game. This also excludes crash
    // handlers that remain alive after the game exits.
    unsafe extern "system" fn window_pid(hwnd: HWND, data: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() && GetWindowLongW(hwnd,GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 {
            let pids = &mut *(data.0 as *mut std::collections::HashSet<u32>);
            let mut pid = 0; GetWindowThreadProcessId(hwnd,Some(&mut pid)); pids.insert(pid);
        }
        BOOL(1)
    }
    let mut windows = std::collections::HashSet::<u32>::new();
    unsafe { let _ = EnumWindows(Some(window_pid),LPARAM(&mut windows as *mut _ as isize)); }
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return result; };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(snapshot, &mut entry).is_ok();
        while next {
            if entry.th32ProcessID != GetCurrentProcessId() && windows.contains(&entry.th32ProcessID) {
                if let Some(p) = Process::open(entry.th32ProcessID) {
                    if p.path().is_some_and(|path| owned_path(root, &path)) { result.push(p); }
                }
            }
            next = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    result
}
fn visit_windows(processes: &[Process], resume: bool) {
    struct Visit<'a> { processes: &'a [Process], resume: bool }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let data = &*(data.0 as *const Visit);
        let mut pid = 0; GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if data.processes.iter().any(|p| p.pid == pid && p.alive()) && IsWindowVisible(hwnd).as_bool() {
            if data.resume { foreground(hwnd); return BOOL(0); }
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        BOOL(1)
    }
    let visit_data = Visit { processes, resume };
    unsafe { let _ = EnumWindows(Some(visit), LPARAM(&visit_data as *const _ as isize)); }
}
pub unsafe fn foreground(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    let foreground_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    let ours = GetCurrentThreadId();
    let attached = foreground_thread != 0 && foreground_thread != ours
        && AttachThreadInput(ours, foreground_thread, true).as_bool();
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(hwnd);
    if attached { let _ = AttachThreadInput(ours, foreground_thread, false); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_directory_is_component_aware_and_excludes_launchers() {
        let root = Path::new("C:\\Games\\Foo");
        assert!(owned_path(root, Path::new("c:\\games\\foo\\bin\\game.exe")));
        assert!(!owned_path(root, Path::new("C:\\Games\\Foo2\\game.exe")));
        assert!(!owned_path(root, Path::new("C:\\Games\\Foo\\steam.exe")));
        assert!(!owned_path(Path::new("C:\\"), Path::new("C:\\game.exe")));
    }
    #[test]
    fn closing_one_tracked_process_does_not_kill_another() {
        use std::os::windows::process::CommandExt;
        let spawn = || std::process::Command::new("C:\\Windows\\System32\\ping.exe")
            .args(["-n","60","127.0.0.1"]).creation_flags(0x08000000)
            .stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut first = spawn(); let mut second = spawn();
        let process = Process::open(first.id()).unwrap();
        let result = process.terminate();
        let unrelated_alive = second.try_wait().unwrap().is_none();
        let _ = first.kill(); let _ = first.wait(); let _ = second.kill(); let _ = second.wait();
        assert!(result.is_ok(), "{result:?}");
        assert!(!process.alive()); assert!(unrelated_alive);
        assert!(process.terminate().is_ok());
    }

}
