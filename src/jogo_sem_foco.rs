//! Modo sem foco, limitado a duas telas e com lease da Vitrine. Vale para todo jogo
//! acompanhado que não tenha sinal de anti-cheat; antes valia só para uma lista de onze
//! executáveis, e na prática quase nenhum jogo da pessoa entrava.
//! A DLL é carregada só na sessão acompanhada, nunca em processos encontrados pelo nome.
//! O que acontece FORA do jogo (cursor, janelas da outra pessoa) é da `guarda_tv`.
use std::{collections::HashSet, path::{Path, PathBuf}, process::{Child, Command},
    os::windows::process::CommandExt, sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering}, time::Instant};
use windows::{core::HSTRING, Win32::{Foundation::*, System::{Memory::*, SystemInformation::GetTickCount64, Threading::*}}};

pub(crate) const PROTECTED: &str = include_str!("../native/background/protected.txt");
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
/// A janela está "sempre no topo" e cobre a tela: é a tela cheia exclusiva vista de fora.
pub fn toma_a_tela(j: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut r = RECT::default();
    unsafe {
        crate::launcher_overlay::topmost(j) && GetWindowRect(j, &mut r).is_ok()
            && crate::monitors::rect_of(crate::monitors::of_window(j)).is_some_and(|t| r.left <= t.left && r.top <= t.top && r.right >= t.right && r.bottom >= t.bottom)
    }
}
fn menu_quer() -> bool { MENU_QUER.load(Ordering::Acquire) }
/// O componente está no jogo e segura o controle: a dashboard pode abrir sem o jogo notar.
pub fn menu_pronto() -> bool { MENU_PRONTO.load(Ordering::Acquire) }
pub fn menu_aberto() -> bool { MENU_ABERTO.load(Ordering::Acquire) }

/* O CONTROLE CALADO, EM TODO JOGO. Perder o foco não basta: o XInput e o leitor de controle
 * do Windows entregam os botões também a quem está atrás (medido), e mexer no menu jogava o
 * jogo junto. Em janela ou tela cheia sem bordas o componente entra no modo LEVE: não finge
 * foco nem mexe na janela, só responde "controle parado" enquanto a Tungsten está por cima. */
static MUDO_QUER: AtomicBool = AtomicBool::new(false);
static CALADO: AtomicBool = AtomicBool::new(false);
/// O que o componente diz de si em `error`: sabe do modo leve; o modo inteiro está instalado.
const SABE_CALAR: i32 = 0x100;
const INTEIRO: i32 = 0x200;
/// O jogo ainda está na tela cheia exclusiva de verdade.
const EXCLUSIVO: i32 = 0x400;
/// O jogo pediu a tela cheia (a de verdade ou a que o componente responde): vale o modo inteiro.
const PEDIU_TELA: i32 = 0x800;
/// `enabled`: o jogo acabou de abrir; os pedidos de tela cheia dele já são respondidos com uma
/// janela sem bordas do tamanho da tela, e o monitor não troca de modo nenhuma vez.
const CEDO: i32 = 8;
/// `enabled`: só os leitores de controle.
const LEVE: i32 = 2;
/// `enabled`: sai já da exclusiva (ver `sair_cedo`).
const SAIR: i32 = 4;

/// Há um jogo na tela, já assentado: o componente pode entrar nele para calar o controle.
pub fn querer_mudo(sim: bool) { MUDO_QUER.store(sim, Ordering::Release); }
/// Vale na hora, para o jogo atrás: enquanto `sim`, nenhum comando do controle chega a ele.
pub fn calar(sim: bool) {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    CALADO.store(sim, Ordering::Release);
    escrever_menu(*vista);
}
/// O jogo está saindo da tela cheia exclusiva para o menu poder subir por cima dele. Coberto
/// antes disso, o DirectX o tiraria dela no meio do menu, e o foco ia parar noutra janela.
pub fn saindo_da_exclusiva() -> bool {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    if *vista == 0 { return false; }
    let state = unsafe { &*(*vista as *const Shared) };
    state.menu.load(Ordering::Acquire) != 0 && state.error.load(Ordering::Acquire) & EXCLUSIVO != 0
}
/// O jogo está agora na tela cheia exclusiva de verdade, e vai ter que sair dela para o menu.
pub fn na_exclusiva() -> bool {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    *vista != 0 && unsafe { &*(*vista as *const Shared) }.error.load(Ordering::Acquire) & EXCLUSIVO != 0
}
/// Com o controle já calado, o jogo ainda não sai da exclusiva: a imagem dele está indo para trás
/// da janela dele (`jogo_atras::Cortina`), que fica vazia por um instante na saída.
static SEGURA: AtomicBool = AtomicBool::new(false);
/// SAIR DA EXCLUSIVA TROCA O MODO DO MONITOR, e ele fica sem imagem (com HDR, um segundo ou mais).
/// Isso não pode acontecer no meio do jogo, ao abrir o menu: acontece uma vez, logo depois de o
/// jogo entrar em tela cheia, que é uma troca igual. Daí em diante nenhum menu mexe no monitor.
static SAIR_CEDO: AtomicBool = AtomicBool::new(false);
pub fn sair_cedo(sim: bool) { SAIR_CEDO.store(sim, Ordering::Release); }
pub fn segurar_saida(sim: bool) {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    SEGURA.store(sim, Ordering::Release);
    escrever_menu(*vista);
}
/// O componente só entra com a janela do jogo parada há este tempo: durante a abertura o jogo
/// troca de janela, e é quando as proteções dele se conferem.
pub const ASSENTAR: std::time::Duration = std::time::Duration::from_secs(5);
/* O MONITOR NÃO PISCA NENHUMA VEZ. Ele perde a imagem quando o jogo entra na tela cheia exclusiva
 * e quando sai dela (medido no sinal do monitor), e só. Chegando antes do primeiro pedido, o
 * componente responde a ele com uma janela sem bordas e não há troca nenhuma. Chegando logo
 * depois, a saída acontece junto da piscada que o jogo já dá ao abrir. */
static CEDO_VALE: AtomicBool = AtomicBool::new(false);
pub fn querer_cedo(sim: bool) { CEDO_VALE.store(sim, Ordering::Release); }
/// Um jogo aberto há mais que isto já passou da tela cheia dele: vale o caminho com a cortina.
const RECEM_ABERTO: u64 = 60 * 10_000_000;

/* O JOGO QUE CAI COM O COMPONENTE. Entrar cedo pega o jogo no meio da abertura. Se um cair logo
 * depois, da próxima vez o componente espera como antes; se cair de novo, não entra mais. */
fn arquivo_das_quedas() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Vitrine").join("jogos-componente.txt"))
}
pub(crate) fn quedas_em(texto: &str, exe: &str) -> usize {
    texto.lines().filter(|l| l.trim().eq_ignore_ascii_case(exe)).count()
}
fn quedas(exe: &str) -> usize {
    arquivo_das_quedas().and_then(|p| std::fs::read_to_string(p).ok()).map_or(0, |t| quedas_em(&t, exe))
}
fn anotar_queda(exe: &str) {
    use std::io::Write;
    let Some(p) = arquivo_das_quedas() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{exe}"); }
    eprintln!("componente do jogo: o jogo caiu logo depois; da próxima vez ele entra mais tarde ou não entra");
}
/// Um erro do Windows (0xC...), e não um jogo que a pessoa fechou.
pub(crate) fn caiu(codigo: u32, depois: std::time::Duration) -> bool {
    codigo >= 0xC000_0000 && codigo != 0xC000_013A && depois.as_secs() < 90
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frente { Nenhuma, Tungsten, Jogo, Outra, OutraTela }
#[derive(Clone, Copy)]
pub struct Cena {
    /// O botão já foi apertado e o menu ainda não subiu.
    pub menu_vindo: bool,
    /// Há quanto tempo a Tungsten foi pedida por cima do jogo.
    pub pedida: Option<std::time::Duration>,
    pub frente: Frente,
    /// O controle está de mouse num aplicativo aberto por cima do jogo.
    pub controle_no_app: bool,
}
/// O controle é da Tungsten (ou do aplicativo que ela abriu), e não do jogo de trás.
pub fn deve_calar(c: Cena, antes: bool) -> bool {
    if c.menu_vindo { return true; }
    match c.frente {
        Frente::Tungsten => true,
        // No meio da troca de janelas ninguém está na frente: fica como estava.
        Frente::Nenhuma => antes || c.pedida.is_some(),
        // Pedida e ainda não chegou à frente. Se não chegou em 2 s, não chega: o jogo não fica mudo.
        Frente::Jogo => c.pedida.is_some_and(|d| d.as_millis() < 2000),
        Frente::Outra => c.pedida.is_some() || c.controle_no_app,
        // Com a pessoa do monitor mexendo lá, só o menu aberto na TV cala o jogo.
        Frente::OutraTela => c.pedida.is_some(),
    }
}
/// 1: finge o foco e cala; 2: só cala (um componente antigo, já no jogo, não conhece o 2).
fn escrever_menu(vista: usize) {
    if vista == 0 { return; }
    let state = unsafe { &*(vista as *const Shared) };
    let valor = if MENU_ABERTO.load(Ordering::Acquire) { 1 }
        else if CALADO.load(Ordering::Acquire) && state.error.load(Ordering::Acquire) & SABE_CALAR != 0 { 2 } else { 0 };
    let segura = if valor != 0 && SEGURA.load(Ordering::Acquire) { 4 } else { 0 };
    state.menu.store(valor | segura, Ordering::Release);
}
/// Avisa o jogo, na hora, de que a dashboard abriu (ou saiu) por cima dele. Devolve se o
/// jogo vai fingir o foco; `false`: vale o caminho de sempre, com o jogo perdendo o foco.
pub fn menu(aberto: bool) -> bool {
    let vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
    let vale = aberto && *vista != 0 && menu_pronto();
    MENU_ABERTO.store(vale, Ordering::Release);
    if aberto { CALADO.store(true, Ordering::Release); }
    escrever_menu(*vista);
    vale
}
fn permitido() -> bool { PERMITIDO.load(Ordering::Acquire) }
/* A GUARDA NÃO SAI QUANDO O MENU ABRE. `PERMITIDO` cai enquanto o menu da Vitrine está
 * pedido por cima do jogo (o jogo volta a ver o foco de verdade), mas a pessoa do monitor
 * continua lá: se a guarda saísse junto, o mouse dela entrava na TV com o menu aberto. */
static GUARDA: AtomicBool = AtomicBool::new(false);
pub fn guardar(sim: bool) { if GUARDA.swap(sim, Ordering::AcqRel) != sim { crate::guarda_tv::acordar(); } }
/// A opção está ligada e há duas telas: é o que a `guarda_tv` pergunta.
pub fn ligado() -> bool { GUARDA.load(Ordering::Acquire) }
fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('#'))
}
pub(crate) fn protegido(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    entries(PROTECTED).any(|s| path.contains(s))
}
pub(crate) fn arquitetura(exe: &Path) -> Option<&'static str> {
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
    cedo: bool,
    /// A janela mudou no meio da entrada: vale tentar de novo com a nova.
    refazer: bool,
    /// Entrou no nascimento do processo, antes da primeira janela.
    sem_janela: bool,
    /// A janela do jogo e desde quando é a mesma.
    janela_desde: (u64, Instant),
    exe: String, processo: HANDLE,
}
impl Conexao {
    fn state(&self) -> &Shared { unsafe { &*self.view } }
    fn abrir(target: &crate::bridge_model::Target, root: &Path, so_menu: bool, cedo: bool) -> Result<Self, String> {
        let arch = arquitetura(Path::new(&target.exe)).ok_or("arquitetura do jogo não suportada")?;
        let helper = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("media/background").join(arch).join("vitrine_background_host.exe")))
            .filter(|p| p.is_file()).ok_or("componente do modo sem foco ausente")?;
        unsafe {
            let name = HSTRING::from(format!("Local\\Vitrine.Background.{}.{}", target.pid, target.born));
            let handle = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 64, &name)
                .map_err(|e| e.to_string())?;
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, 64).Value.cast::<Shared>();
            if view.is_null() { let _ = CloseHandle(handle); return Err("não foi possível criar a conexão".into()); }
            let mut connection = Self { handle, view, key: (target.pid, target.born), child: None, began: Instant::now(), announced: false, owns: false, so_menu, cedo, refazer: false, sem_janela: target.hwnd == 0, janela_desde: (target.hwnd, Instant::now()),
                exe: target.exe.clone(), processo: OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, target.pid).unwrap_or_default() };
            let state = connection.state();
            // An existing DLL keeps the mapping alive across dashboard restarts. A live
            // owner cannot be replaced; creation time guards against recycled PIDs.
            let previous_pid = state.owner_pid.load(Ordering::Acquire);
            if previous_pid != 0 && previous_pid != GetCurrentProcessId() {
                if let Ok(owner) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, previous_pid) {
                    let alive = creation(owner) == Some(state.owner_created.load(Ordering::Acquire)) && WaitForSingleObject(owner, 0) == WAIT_TIMEOUT;
                    let _ = CloseHandle(owner);
                    if alive { return Err("o jogo já está ligado a outro Matrix".into()); }
                } else if GetLastError() != ERROR_INVALID_PARAMETER { return Err("não foi possível verificar o Matrix anterior".into()); }
            }
            connection.owns = true;
            let state = connection.state();
            // Um componente antigo, de antes desta versão, leria o modo leve como "jogue sem foco".
            let antigo = previous_pid != 0 && state.status.load(Ordering::Acquire) != 0 && state.error.load(Ordering::Acquire) & SABE_CALAR == 0;
            state.enabled.store(if so_menu && !menu_quer() && !antigo { LEVE } else { 0 } | if cedo { CEDO } else { 0 }, Ordering::Release);
            state.game_pid.store(target.pid, Ordering::Release);
            state.game_created.store(target.born, Ordering::Release);
            state.owner_created.store(creation(GetCurrentProcess()).ok_or("identidade do Matrix indisponível")?, Ordering::Release);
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
        if self.janela_desde.0 != window { self.janela_desde = (window, Instant::now()); }
        let state = self.state();
        state.window.store(window, Ordering::Release);
        state.heartbeat.store(unsafe { GetTickCount64() }, Ordering::Release);
        // Pediu a tela cheia: para o menu ele vai precisar fingir o foco, e não só calar.
        if self.so_menu && state.error.load(Ordering::Acquire) & PEDIU_TELA != 0 { querer_menu(true); }
        /* O DirectX 9 (e quem pediu a tela antes de o componente chegar) não passa por aquele pedido:
         * é visto de fora. Quem entrou cedo já está dentro e não espera a janela assentar. A conferência é daqui porque esta thread já acorda de qualquer jeito, e o
         * laço da dashboard dorme com o jogo na frente. */
        else if self.so_menu && self.announced && !menu_quer() && window != 0 && self.janela_desde.1.elapsed() >= if self.cedo { std::time::Duration::from_secs(1) } else { ASSENTAR }
            && toma_a_tela(HWND(window as *mut _)) { querer_menu(true); }
        let pedido = i32::from(permitido() && self.announced)
            | if state.enabled.load(Ordering::Acquire) & LEVE != 0 && !permitido() && !menu_quer() { LEVE } else { 0 }
            | if self.announced && SAIR_CEDO.load(Ordering::Acquire) { SAIR } else { 0 }
            | if self.cedo { CEDO } else { 0 };
        state.enabled.store(pedido, Ordering::Release);
        // Pronto para o menu: o componente respondeu e segura ao menos um leitor de controle.
        // Para só calar basta ele ter respondido; para fingir o foco, também o modo inteiro (um
        // componente antigo só segura o XInput, e precisa de um leitor dele).
        let respondeu = self.announced && state.status.load(Ordering::Acquire) == 1;
        let dito = state.error.load(Ordering::Acquire);
        let pronto = respondeu && if dito & SABE_CALAR == 0 { dito != 0 } else { dito & INTEIRO != 0 };
        {
            let mut vista = MENU_VISTA.lock().unwrap_or_else(|e| e.into_inner());
            MENU_PRONTO.store(pronto, Ordering::Release);
            if !pronto { MENU_ABERTO.store(false, Ordering::Release); }
            *vista = if respondeu { self.view as usize } else { 0 };
            if respondeu { escrever_menu(*vista); } else { state.menu.store(0, Ordering::Release); }
        }
        if self.announced && state.status.load(Ordering::Acquire) < 0 {
            state.enabled.fetch_and(LEVE, Ordering::AcqRel);
            self.announced = false;
            if self.so_menu { return None; }
            return Some("O modo sem foco foi desativado: a verificação de compatibilidade mudou.".into());
        }
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(exit)) => {
                    self.child = None;
                    if !exit.success() {
                        self.state().enabled.fetch_and(LEVE, Ordering::AcqRel);
                        eprintln!("componente do jogo: recusado ({})", exit.code().unwrap_or(-1));
                        // Antes da primeira janela, qualquer recusa que não seja a da proteção também vale outra vez.
                        self.refazer = matches!(exit.code(), Some(3 | 6)) || self.sem_janela && exit.code() != Some(5);
                        if self.so_menu { return None; }
                        return Some(format!("Modo sem foco indisponível para esta sessão ({}).", exit.code().unwrap_or(-1)));
                    }
                    self.announced = true;
                    if self.so_menu { eprintln!("componente do jogo: pronto para o menu ({} ms, cedo={}, sem janela={}, estado {:#x})", self.began.elapsed().as_millis(), self.cedo, self.sem_janela, dito); return None; }
                    return permitido().then(|| "Modo sem foco pronto para este jogo. O teclado e o mouse continuam na outra tela.".into());
                }
                Ok(None) if self.began.elapsed().as_secs() >= 12 => {
                    let _ = child.kill(); let _ = child.wait(); self.child = None;
                    self.state().enabled.fetch_and(LEVE, Ordering::AcqRel);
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
            self.state().enabled.fetch_and(LEVE, Ordering::AcqRel);
            self.state().heartbeat.store(0, Ordering::Release);
        }
        if let Some(child) = self.child.as_mut() { let _ = child.kill(); let _ = child.wait(); }
        if !self.processo.is_invalid() {
            let mut codigo = 0;
            if self.state().status.load(Ordering::Acquire) != 0 && GetExitCodeProcess(self.processo, &mut codigo).is_ok() && caiu(codigo, self.began.elapsed()) { anotar_queda(&self.exe); }
            let _ = CloseHandle(self.processo);
        }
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
pub struct Sessao { connection: Option<Conexao>, attempted: HashSet<(u32, u64, bool)>, refeitas: u32 }
impl Sessao {
    pub fn necessaria(&self) -> bool { permitido() || menu_quer() || MUDO_QUER.load(Ordering::Acquire) || CEDO_VALE.load(Ordering::Acquire) || self.connection.is_some() }
    /// O componente ainda não entrou: vale olhar o jogo mais vezes, para chegar antes da tela cheia.
    pub fn com_pressa(&self) -> bool { CEDO_VALE.load(Ordering::Acquire) && match &self.connection { Some(c) => !c.announced && c.child.is_some(), None => self.attempted.is_empty() } }
    pub fn atualizar(&mut self, target: &crate::bridge_model::Target, root: Option<&Path>, origem: &str, steam_id: u32, paths: &[PathBuf]) -> Option<String> {
        let key = (target.pid, target.born);
        if self.connection.as_ref().is_some_and(|c| c.key != key) { self.connection = None; }
        if self.connection.as_ref().is_some_and(|c| c.refazer) && self.refeitas < 4 {
            self.refeitas += 1; self.connection = None; self.attempted.clear();
        }
        if let Some(c) = self.connection.as_mut() { return c.tick(target.hwnd); }
        let exe = Path::new(&target.exe);
        // Com a opção desligada, o componente só entra para o menu por cima do jogo.
        let so_menu = !permitido();
        let agora = unsafe { let f = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime(); (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 };
        let caidas = quedas(&target.exe);
        let cedo = so_menu && CEDO_VALE.load(Ordering::Acquire) && caidas == 0 && agora.saturating_sub(target.born) < RECEM_ABERTO;
        if !(permitido() || menu_quer() || MUDO_QUER.load(Ordering::Acquire) || cedo) { return None; }
        if so_menu && caidas > 1 || target.hwnd == 0 && !cedo { return None; }
        let vez = (key.0, key.1, so_menu);
        if self.attempted.contains(&vez) { return None; }
        // A pessoa não pediu nada aqui: em jogo online, ou sem saber se é, não se entra.
        if so_menu {
            use crate::jogo_online::{de_loja, parecer, Parecer};
            match parecer(steam_id, de_loja(origem) || de_loja(&target.exe)) {
                Parecer::Esperando => return None,
                Parecer::NaoPode => { self.attempted.insert(vez); eprintln!("componente do jogo: fora, jogo online ou desconhecido"); return None; }
                Parecer::Pode => {}
            }
        }
        self.attempted.insert(vez);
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
        match Conexao::abrir(target, root, so_menu, cedo) {
            Ok(c) => { self.connection = Some(c); None }
            Err(e) if so_menu => { eprintln!("componente do jogo: {e}"); None }
            Err(e) => Some(format!("Modo sem foco indisponível: {e}.")),
        }
    }
    /// O jogo é o mesmo e a janela também: só o sinal de vida do componente.
    pub fn bater(&mut self, janela: u64) -> Option<String> { self.connection.as_mut().filter(|c| !c.refazer)?.tick(janela) }
    pub fn suspender(&mut self) {
        if let Some(c) = &self.connection { c.state().enabled.fetch_and(LEVE | CEDO, Ordering::AcqRel); c.state().menu.store(0, Ordering::Release); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cala_com_o_menu_e_devolve_ao_jogo() {
        let ms = std::time::Duration::from_millis;
        let cena = |frente, pedida, menu_vindo, controle_no_app| Cena { menu_vindo, pedida, frente, controle_no_app };
        assert!(deve_calar(cena(Frente::Jogo, None, true, false), false), "do aperto do botão em diante");
        assert!(deve_calar(cena(Frente::Jogo, Some(ms(300)), false, false), true), "o menu ainda está subindo");
        assert!(!deve_calar(cena(Frente::Jogo, Some(ms(2500)), false, false), true), "o menu não veio");
        assert!(!deve_calar(cena(Frente::Jogo, None, false, false), true), "de volta ao jogo");
        assert!(deve_calar(cena(Frente::Tungsten, None, false, false), false));
        assert!(deve_calar(cena(Frente::Nenhuma, None, false, false), true) && !deve_calar(cena(Frente::Nenhuma, None, false, false), false));
        assert!(deve_calar(cena(Frente::Outra, None, false, true), false) && !deve_calar(cena(Frente::Outra, None, false, false), true));
        assert!(!deve_calar(cena(Frente::OutraTela, None, false, true), true), "a TV é de quem joga");
    }
    #[test]
    fn a_queda_logo_depois_de_entrar_conta() {
        let s = std::time::Duration::from_secs;
        assert!(caiu(0xC000_0005, s(8)) && caiu(0xC000_0409, s(40)));
        assert!(!caiu(0, s(8)) && !caiu(1, s(8)) && !caiu(0xC000_0005, s(600)), "fechado pela pessoa, ou caiu muito depois");
        assert!(!caiu(259, s(8)) && !caiu(0xC000_013A, s(8)), "ainda aberto, ou encerrado por fora");
        assert_eq!(quedas_em("C:\\A\\jogo.exe\nc:\\a\\JOGO.exe\nD:\\outro.exe\n", "C:\\a\\jogo.exe"), 2);
    }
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
