//! Modo sem foco, limitado a duas telas e com lease da Vitrine. Vale para todo jogo
//! acompanhado que não tenha sinal de anti-cheat; antes valia só para uma lista de onze
//! executáveis, e na prática quase nenhum jogo da pessoa entrava.
//! A DLL é carregada só na sessão acompanhada, nunca em processos encontrados pelo nome.
//! O que acontece FORA do jogo (cursor, janelas da outra pessoa) é da `guarda_tv`.
use std::{collections::HashSet, path::{Path, PathBuf}, process::{Child, Command},
    os::windows::process::CommandExt, sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering}, time::Instant};
use windows::{core::HSTRING, Win32::{Foundation::*, System::{Memory::*, SystemInformation::GetTickCount64, Threading::*}}};

const PROTECTED: &str = include_str!("../native/background/protected.txt");
static PERMITIDO: AtomicBool = AtomicBool::new(false);

pub fn permitir(sim: bool) { PERMITIDO.store(sim, Ordering::Release); }

/* O MENU POR CIMA DO JOGO EM TELA CHEIA EXCLUSIVA. O jogo que perde o foco sai da tela
 * cheia e entra de novo na volta: duas piscadas e uma pausa a cada menu. Com o componente
 * do modo sem foco dentro do jogo, ele continua acreditando que tem o foco enquanto a
 * dashboard está aberta por cima, não sai da tela cheia e lê um controle parado. É o
 * mesmo componente e as mesmas travas de proteção; só não vale a lista de perfis, que é
 * de quem continua JOGANDO sem o foco. */
static MENU_QUER: AtomicBool = AtomicBool::new(false);
static MENU_ABERTO: AtomicBool = AtomicBool::new(false);
static MENU_PRONTO: AtomicBool = AtomicBool::new(false);
/// A memória partilhada com o jogo ligado agora (0: nenhum). A trava cobre o desligamento.
static MENU_VISTA: std::sync::Mutex<usize> = std::sync::Mutex::new(0);

/// O jogo aberto está em tela cheia exclusiva (ou não há mais jogo): liga o componente a ele.
pub fn querer_menu(sim: bool) { MENU_QUER.store(sim, Ordering::Release); }
fn menu_quer() -> bool { MENU_QUER.load(Ordering::Acquire) }
/// O componente está no jogo e segura o controle: a dashboard pode abrir sem o jogo notar.
pub fn menu_pronto() -> bool { MENU_PRONTO.load(Ordering::Acquire) }
pub fn menu_aberto() -> bool { MENU_ABERTO.load(Ordering::Acquire) }
/// Avisa o jogo, na hora, de que a dashboard abriu (ou saiu) por cima dele. Devolve se o
/// jogo vai fingir o foco; `false`: vale o caminho de sempre, com o jogo perdendo o foco.
pub fn menu(aberto: bool) -> bool {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    let vale = aberto && *vista != 0 && menu_pronto();
    MENU_ABERTO.store(vale, Ordering::Release);
    if *vista != 0 { unsafe { (*(*vista as *const Shared)).menu.store(i32::from(vale), Ordering::Release); } }
    vale
}
fn permitido() -> bool { PERMITIDO.load(Ordering::Acquire) }
/* A GUARDA NÃO SAI QUANDO O MENU ABRE. `PERMITIDO` cai enquanto o menu da Vitrine está
 * pedido por cima do jogo (o jogo volta a ver o foco de verdade), mas a pessoa do monitor
 * continua lá: se a guarda saísse junto, o mouse dela entrava na TV com o menu aberto. */
static GUARDA: AtomicBool = AtomicBool::new(false);
pub fn guardar(sim: bool) { GUARDA.store(sim, Ordering::Release); }
/// A opção está ligada e há duas telas: é o que a `guarda_tv` pergunta.
pub fn ligado() -> bool { GUARDA.load(Ordering::Acquire) }
fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('#'))
}
fn protegido(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    entries(PROTECTED).any(|s| path.contains(s))
}
fn arquitetura(exe: &Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(exe).ok()?;
    let mut dos = [0u8; 64]; file.read_exact(&mut dos).ok()?;
    if &dos[..2] != b"MZ" { return None; }
    let offset = u32::from_le_bytes(dos[60..64].try_into().ok()?);
    if !(64..=16 * 1024 * 1024).contains(&offset) { return None; }
    file.seek(SeekFrom::Start(offset as u64)).ok()?;
    let mut pe = [0u8; 6]; file.read_exact(&mut pe).ok()?;
    if &pe[..4] != b"PE\0\0" { return None; }
    match u16::from_le_bytes([pe[4], pe[5]]) { 0x8664 => Some("x64"), 0x014c => Some("x86"), _ => None }
}

#[repr(C, align(8))]
struct Shared {
    magic: AtomicU32, version: AtomicU32, game_pid: AtomicU32, owner_pid: AtomicU32,
    game_created: AtomicU64, owner_created: AtomicU64, window: AtomicU64, heartbeat: AtomicU64,
    /// `error`: quantos leitores de XInput o componente segurou; `menu`: a dashboard aberta por cima.
    enabled: AtomicI32, status: AtomicI32, error: AtomicI32, menu: AtomicI32,
}
const _: () = assert!(std::mem::size_of::<Shared>() == 64);
struct Conexao {
    handle: HANDLE, view: *mut Shared, key: (u32, u64), child: Option<Child>, began: Instant, announced: bool, owns: bool,
    /// Ligado com a opção desligada, só para o menu: não avisa nada. Se a pessoa ligar a
    /// opção com o jogo aberto, o mesmo componente passa a valer para jogar sem o foco.
    so_menu: bool,
}
impl Conexao {
    fn state(&self) -> &Shared { unsafe { &*self.view } }
    fn abrir(target: &crate::bridge_model::Target, root: &Path, so_menu: bool) -> Result<Self, String> {
        let arch = arquitetura(Path::new(&target.exe)).ok_or("arquitetura do jogo não suportada")?;
        let helper = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("media/background").join(arch).join("vitrine_background_host.exe")))
            .filter(|p| p.is_file()).ok_or("componente do modo sem foco ausente")?;
        unsafe {
            let name = HSTRING::from(format!("Local\\Vitrine.Background.{}.{}", target.pid, target.born));
            let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 64, &name)
                .map_err(|e| e.to_string())?;
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, 64).Value.cast::<Shared>();
            if view.is_null() { let _ = CloseHandle(handle); return Err("não foi possível criar a conexão".into()); }
            let mut connection = Self { handle, view, key: (target.pid, target.born), child: None, began: Instant::now(), announced: false, owns: false, so_menu };
            let state = connection.state();
            // An existing DLL keeps the mapping alive across dashboard restarts. A live
            // owner cannot be replaced; creation time guards against recycled PIDs.
            let previous_pid = state.owner_pid.load(Ordering::Acquire);
            if previous_pid != 0 && previous_pid != GetCurrentProcessId() {
                if let Ok(owner) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, previous_pid) {
                    let alive = creation(owner) == Some(state.owner_created.load(Ordering::Acquire)) && WaitForSingleObject(owner, 0) == WAIT_TIMEOUT;
                    let _ = CloseHandle(owner);
                    if alive { return Err("o jogo já está ligado a outro Tungsten".into()); }
                } else if GetLastError() != ERROR_INVALID_PARAMETER { return Err("não foi possível verificar o Tungsten anterior".into()); }
            }
            connection.owns = true;
            let state = connection.state();
            state.enabled.store(0, Ordering::Release);
            state.game_pid.store(target.pid, Ordering::Release);
            state.game_created.store(target.born, Ordering::Release);
            state.owner_created.store(creation(GetCurrentProcess()).ok_or("identidade do Tungsten indisponível")?, Ordering::Release);
            state.owner_pid.store(GetCurrentProcessId(), Ordering::Release);
            state.window.store(target.hwnd, Ordering::Release);
            state.heartbeat.store(GetTickCount64(), Ordering::Release);
            state.status.store(0, Ordering::Release);
            state.error.store(0, Ordering::Release);
            state.menu.store(0, Ordering::Release);
            state.version.store(1, Ordering::Release);
            state.magic.store(0x56424731, Ordering::Release);
            // Native helper checks the full installation, loaded modules, PID + birth,
            // canonical path, window ownership, bitness and owner before any injection.
            let mut helper = Command::new(helper);
            helper.args([target.pid.to_string(), target.born.to_string(), target.exe.clone(), target.hwnd.to_string()]).arg(root);
            if so_menu { helper.arg("menu"); }
            let child = helper.creation_flags(0x08000000).stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?;
            connection.child = Some(child);
            Ok(connection)
        }
    }
    fn tick(&mut self, window: u64) -> Option<String> {
        let state = self.state();
        state.window.store(window, Ordering::Release);
        state.heartbeat.store(unsafe { GetTickCount64() }, Ordering::Release);
        state.enabled.store(i32::from(permitido() && self.announced), Ordering::Release);
        // Pronto para o menu: o componente respondeu e segura ao menos um leitor de controle.
        let pronto = self.announced && state.status.load(Ordering::Acquire) == 1 && state.error.load(Ordering::Acquire) > 0;
        MENU_PRONTO.store(pronto, Ordering::Release);
        *MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner()) = if pronto { self.view as usize } else { 0 };
        if !pronto { state.menu.store(0, Ordering::Release); MENU_ABERTO.store(false, Ordering::Release); }
        if self.announced && state.status.load(Ordering::Acquire) < 0 {
            state.enabled.store(0, Ordering::Release);
            self.announced = false;
            if self.so_menu { return None; }
            return Some("O modo sem foco foi desativado: a verificação de compatibilidade mudou.".into());
        }
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(exit)) => {
                    self.child = None;
                    if !exit.success() {
                        self.state().enabled.store(0, Ordering::Release);
                        eprintln!("componente do jogo: recusado ({})", exit.code().unwrap_or(-1));
                        if self.so_menu { return None; }
                        return Some(format!("Modo sem foco indisponível para esta sessão ({}).", exit.code().unwrap_or(-1)));
                    }
                    self.announced = true;
                    if self.so_menu { eprintln!("componente do jogo: pronto para o menu"); return None; }
                    return permitido().then(|| "Modo sem foco pronto para este jogo. O teclado e o mouse continuam na outra tela.".into());
                }
                Ok(None) if self.began.elapsed().as_secs() >= 12 => {
                    let _ = child.kill(); let _ = child.wait(); self.child = None;
                    self.state().enabled.store(0, Ordering::Release);
                    if self.so_menu { return None; }
                    return Some("O modo sem foco não respondeu. O jogo continua pelo modo normal.".into());
                }
                Err(_) => { self.child = None; if self.so_menu { return None; } return Some("Não foi possível acompanhar o modo sem foco.".into()); }
                _ => {}
            }
        }
        None
    }
}
impl Drop for Conexao {
    fn drop(&mut self) { unsafe {
        {
            let mut vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
            if *vista == self.view as usize { *vista = 0; MENU_PRONTO.store(false, Ordering::Release); MENU_ABERTO.store(false, Ordering::Release); }
        }
        if self.owns {
            self.state().menu.store(0, Ordering::Release);
            self.state().enabled.store(0, Ordering::Release);
            self.state().heartbeat.store(0, Ordering::Release);
        }
        if let Some(child) = self.child.as_mut() { let _ = child.kill(); let _ = child.wait(); }
        let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view.cast() });
        let _ = CloseHandle(self.handle);
    } }
}
unsafe fn creation(process: HANDLE) -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    GetProcessTimes(process, &mut c, &mut e, &mut k, &mut u).ok()?;
    Some((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
}

#[derive(Default)]
pub struct Sessao { connection: Option<Conexao>, attempted: HashSet<(u32, u64)> }
impl Sessao {
    pub fn necessaria(&self) -> bool { permitido() || menu_quer() || self.connection.is_some() }
    pub fn atualizar(&mut self, target: &crate::bridge_model::Target, root: Option<&Path>, origem: &str, paths: &[PathBuf]) -> Option<String> {
        let key = (target.pid, target.born);
        if self.connection.as_ref().is_some_and(|c| c.key != key) { self.connection = None; }
        if let Some(c) = self.connection.as_mut() { return c.tick(target.hwnd); }
        let exe = Path::new(&target.exe);
        // Com a opção desligada, o componente só entra para o menu por cima da tela cheia exclusiva.
        let so_menu = !permitido();
        if !(permitido() || menu_quer()) { return None; }
        if !self.attempted.insert(key) { return None; }
        /* CRACK DE HYPERVISOR É PROTEGIDO: a proteção do jogo (Denuvo) continua lá,
         * só que virtualizada, e acusa a DLL como "Fatal error" com o jogo rodando
         * (visto no Phantom Blade Zero). */
        let crack = crate::crack_hv::script_do_jogo(Path::new(origem)).is_some()
            || crate::crack_hv::script_do_jogo(exe).is_some();
        if crack || protegido(origem) || protegido(&target.exe) || paths.iter().any(|p| protegido(&p.to_string_lossy())) {
            eprintln!("componente do jogo: bloqueado pela proteção");
            if so_menu { return None; }
            return Some("Modo sem foco bloqueado: esta sessão tem sinais de proteção contra modificações.".into());
        }
        let inferred = crate::tela_cheia::raiz_do_exe(exe);
        let root = root.unwrap_or(&inferred);
        match Conexao::abrir(target, root, so_menu) {
            Ok(c) => { self.connection = Some(c); None }
            Err(e) if so_menu => { eprintln!("componente do jogo: {e}"); None }
            Err(e) => Some(format!("Modo sem foco indisponível: {e}.")),
        }
    }
    pub fn suspender(&mut self) {
        if let Some(c) = &self.connection { c.state().enabled.store(0, Ordering::Release); c.state().menu.store(0, Ordering::Release); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protecao_vence() {
        for path in [r"C:\Gears\start_protected_game.exe", r"C:\Game\EasyAntiCheat\service.exe", r"C:\Battleye\BEClient_x64.dll", r"C:\Game\EAAntiCheat.GameService.exe"] {
            assert!(protegido(path), "{path}");
        }
        assert!(!protegido(r"C:\Games\Cuphead\Cuphead.exe"));
    }
    #[test]
    fn protocolo_e_arquitetura_do_proprio_teste() {
        assert_eq!(std::mem::size_of::<Shared>(), 64);
        assert_eq!(std::mem::align_of::<Shared>(), 8);
        assert_eq!(arquitetura(&std::env::current_exe().unwrap()), Some("x64"));
        assert_eq!(arquitetura(Path::new("missing-background-test.exe")), None);
    }
}
