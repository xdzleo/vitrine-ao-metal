//! A guarda da TV: com "Jogo da TV sem foco" ligado, o que a pessoa faz no monitor não
//! chega à tela onde se joga.
//!
//! O componente dentro do jogo (`jogo_sem_foco`) faz o jogo continuar lendo o controle sem
//! o foco. Isto aqui é o resto da sala, de fora do jogo e sem tocar nele:
//!
//! * O MOUSE NÃO ENTRA NA TV. Um gancho de mouse de baixo nível recusa, antes de o Windows
//!   aplicar, todo movimento e todo clique que cairia na tela do jogo, e o cursor desliza
//!   pela borda. A primeira versão só conferia `ClipCursor` a cada 30 ms, e o Windows
//!   desfaz esse cerco a cada troca de janela: o mouse passava nesses intervalos.
//! * NENHUMA JANELA DE OUTRO PROGRAMA FICA NA TV. Os eventos de janela do Windows
//!   (aparecer, vir para a frente, mudar de lugar, sair de encoberta) levam a janela para
//!   a outra tela no instante em que acontecem; uma varredura repete isso para o que
//!   escapar. A primeira versão só varria de tempos em tempos e deixava o que já estava lá.
//!
//! O JOGO NÃO É POSTO "SEMPRE NO TOPO". A primeira versão fazia isso e o menu rápido da
//! Vitrine, que sobe sem tomar o foco quando a outra tela está em uso, ficava atrás dele.
//!
//! A GUARDA SÓ VALE COM O FOCO NA OUTRA TELA. Com o jogo ou a Vitrine em primeiro plano
//! (quem está na TV pegou o teclado, ou abriu o menu), o mouse é solto na hora. Nada aqui
//! é gravado; fechar a Vitrine desfaz tudo, porque os ganchos morrem com o processo.
use std::sync::{atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering}, Mutex, Once};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::{Accessibility::*, WindowsAndMessaging::*}};

static JOGO: AtomicUsize = AtomicUsize::new(0);
static PIDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static LIGAR: Once = Once::new();
static LACO: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
/// A outra tela está em uso agora: os ganchos agem. Escrita só pelo laço.
static ATIVA: AtomicBool = AtomicBool::new(false);
/// Uma janela está sendo arrastada: ela é julgada quando for solta.
static ARRASTO: AtomicBool = AtomicBool::new(false);
/// Há um jogo guardado agora (com ou sem o foco): a tecla Windows é tratada.
static ARMADA: AtomicBool = AtomicBool::new(false);
/// A TV é a tela principal do Windows: é nela que o menu Iniciar abriria.
static TV_PRINCIPAL: AtomicBool = AtomicBool::new(false);
static WIN_SOZINHA: AtomicBool = AtomicBool::new(false);
static TV: AtomicUsize = AtomicUsize::new(0);
static DESTINO: AtomicUsize = AtomicUsize::new(0);
static TV_RECT: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static CERCO: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];

fn guardar(em: &[AtomicI32; 4], r: RECT) {
    for (a, v) in em.iter().zip([r.left, r.top, r.right, r.bottom]) { a.store(v, Ordering::Relaxed); }
}
fn ler(de: &[AtomicI32; 4]) -> RECT {
    RECT { left: de[0].load(Ordering::Relaxed), top: de[1].load(Ordering::Relaxed), right: de[2].load(Ordering::Relaxed), bottom: de[3].load(Ordering::Relaxed) }
}

/// A janela do jogo acompanhado agora e os processos da sessão dele (0: nenhum jogo).
pub fn alvo(hwnd: u64, pids: &[u32]) {
    if hwnd != 0 {
        let mut guardados = PIDS.lock().unwrap_or_else(|e| e.into_inner());
        if guardados.as_slice() != pids { *guardados = pids.to_vec(); }
    }
    if JOGO.swap(hwnd as usize, Ordering::AcqRel) != hwnd as usize { acordar(); }
}

/* COM A OPÇÃO DESLIGADA, NADA DISTO EXISTE. Os ganchos de mouse e teclado são do sistema inteiro:
 * cada movimento do mouse passa por aqui antes de chegar a quem o espera. Eles entravam no primeiro
 * jogo aberto e ficavam até o Tungsten fechar, mesmo com a opção desligada, e o jogo recebia o mouse
 * mais tarde por nada. Agora só há ganchos com um jogo guardado, e o laço dorme sem prazo até a
 * opção ou o jogo mudar. */
pub fn acordar() {
    if LACO.get().is_none() {
        if JOGO.load(Ordering::Acquire) == 0 || !crate::jogo_sem_foco::ligado() { return; }
        LIGAR.call_once(|| {
            if let Ok(t) = std::thread::Builder::new().name("guarda-tv".into()).spawn(|| unsafe { laco() }) { let _ = LACO.set(t.thread().clone()); }
        });
    }
    if let Some(t) = LACO.get() { t.unpark(); }
}

/* A TECLA WINDOWS ABRE O INICIAR NO MONITOR, NÃO NA TV. O Windows abre o menu Iniciar na
 * tela PRINCIPAL, e a tela do console é mantida como principal para os jogos abrirem
 * nela: a pessoa do monitor apertava a tecla e o menu cobria o jogo. O menu não aceita ser
 * movido, mas cada barra de tarefas tem o seu botão Iniciar, e o botão da barra do monitor
 * abre o menu lá. Então o toque sozinho na tecla é trocado por esse botão, acionado pela
 * automação de interface do Windows (o mesmo que um leitor de tela faria).
 *
 * A tecla é "mascarada" como o AutoHotkey faz: a soltura de verdade é engolida e no lugar
 * vão uma tecla sem função (vkE8) e a soltura; o Windows deixa de ver um toque sozinho.
 * Atalhos (Win+E, Win+R, Win+setas) não são tocados. */
unsafe extern "system" fn teclado(codigo: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if codigo >= 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        /* O CONTROLE DA TV NÃO MEXE NO MONITOR. O Windows transforma o controle em teclas de
         * navegação (VK_GAMEPAD_*, de 0xC3 a 0xDA: analógicos, direcional, A, B...) e as
         * entrega à janela com o foco. Com o jogo na TV sem o foco, essa janela é a de quem
         * está no monitor: o analógico andava pelos ícones e o A abria coisas lá (medido com
         * o Lies of P: 86 dessas teclas em 12 s de jogo). O jogo e a Vitrine leem o controle
         * direto, não por essas teclas, então com um jogo guardado elas não passam. */
        if (0xC3..=0xDA).contains(&k.vkCode) && ARMADA.load(Ordering::Relaxed) { return LRESULT(1); }
        // Tecla de programa não conta, salvo a marcada pelo teste de tortura.
        if k.flags.0 & LLKHF_INJECTED.0 == 0 || k.dwExtraInfo == 0x7E57 {
            let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
            let desce = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if desce {
                WIN_SOZINHA.store(win, Ordering::Relaxed);
            } else if win && WIN_SOZINHA.swap(false, Ordering::Relaxed) && ARMADA.load(Ordering::Relaxed) && TV_PRINCIPAL.load(Ordering::Relaxed) {
                if let Some(barra) = barra_de(HMONITOR(DESTINO.load(Ordering::Acquire) as *mut _)) {
                    let tecla = |vk: u16, sobe: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if sobe { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } } };
                    let troca = [tecla(0xE8, false), tecla(0xE8, true), tecla(k.vkCode as u16, true)];
                    SendInput(&troca, std::mem::size_of::<INPUT>() as i32);
                    // A automação conversa com o Explorer e pode demorar: nunca dentro do gancho.
                    let barra = barra.0 as usize;
                    let _ = std::thread::Builder::new().name("guarda-tv-iniciar".into()).spawn(move || {
                        if let Err(e) = abrir_iniciar(HWND(barra as *mut _)) { eprintln!("guarda da TV: o Iniciar do monitor não abriu ({e})"); }
                    });
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), codigo, w, l)
}

/// A barra de tarefas que está na tela `monitor` (a principal ou uma secundária). Pela
/// mesma regra da guarda da barra (`barra_tarefas::barra_da_tela`): a barra desmontada de um
/// monitor que saiu fica fora de toda tela, e pela tela "mais próxima" ela passava por esta.
unsafe fn barra_de(monitor: HMONITOR) -> Option<HWND> {
    if monitor.0.is_null() { return None; }
    crate::barra_tarefas::barra_da_tela(monitor)
}

/// Aciona o botão Iniciar daquela barra de tarefas: abre o menu na tela dela (ou fecha, se aberto).
unsafe fn abrir_iniciar(barra: HWND) -> windows::core::Result<()> {
    use windows::Win32::System::Com::*;
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let feito = (|| {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let raiz = uia.ElementFromHandle(barra)?;
        let qual = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &windows::core::VARIANT::from("StartButton"))?;
        let botao = raiz.FindFirst(TreeScope_Descendants, &qual)?;
        let alterna: IUIAutomationTogglePattern = botao.GetCurrentPatternAs(UIA_TogglePatternId)?;
        alterna.Toggle()
    })();
    CoUninitialize();
    feito
}

/* A BARRA DE TAREFAS DA TV SOME ENQUANTO O JOGO COBRE A TELA. O jogo joga sem o foco, e para
 * o Windows uma tela cheia sem o foco não é tela cheia: a cada toque na tecla Windows (e a
 * cada troca de janela no monitor) a barra de tarefas da TV subia por cima do jogo e
 * piscava ali (16 vezes em 40 toques, medido com o Lies of P). Escondida, não tem o que
 * subir (0 em 40).
 *
 * QUEM ESCONDE É A GUARDA DA BARRA (`barra_tarefas`), por dentro do Explorer: aqui só se
 * anota a tela, e o laço do Tungsten a junta às que ficam sem a barra do Windows. Antes ela
 * era escondida daqui, com `ShowWindow` de fora, brigando com o Explorer a cada volta; se a
 * Vitrine caísse, ficava escondida até a próxima abertura. A guarda se solta sozinha quando
 * o Tungsten some, e devolve a barra como o Explorer a queria. */
static BARRA: AtomicUsize = AtomicUsize::new(0);
fn barra(esconder: Option<HMONITOR>) {
    let nova = esconder.map_or(0, |m| m.0 as usize);
    // O laço dorme com o jogo na frente: é ele quem esconde, e precisa saber.
    if BARRA.swap(nova, Ordering::AcqRel) != nova { crate::wake::notify(); }
}

/// A tela da TV, enquanto o jogo a cobre: a barra de tarefas dela deve ficar escondida.
pub fn tela_sem_barra() -> Option<HMONITOR> {
    let m = BARRA.load(Ordering::Acquire);
    (m != 0).then(|| HMONITOR(m as *mut _))
}

/// Na abertura e no fechamento: mostra de novo uma barra que tenha ficado escondida de fora
/// por uma versão antiga (a Vitrine caiu com um jogo cobrindo a TV). Só a que está numa tela
/// de verdade: a de um monitor que saiu o Explorer esconde e desmonta, e mostrá-la deixava
/// uma barra fantasma à vista.
pub fn restaurar_barras() {
    BARRA.store(0, Ordering::Release);
    for (b, _) in crate::barra_tarefas::barras() {
        unsafe { if !IsWindowVisible(b).as_bool() { let _ = ShowWindowAsync(b, SW_SHOWNA); } }
    }
}

unsafe fn soltar(preso: &mut Option<RECT>) {
    ATIVA.store(false, Ordering::Release);
    if let Some(r) = preso.take() {
        let mut atual = RECT::default();
        // Só solta o que é dela: outro programa pode ter prendido o cursor depois.
        if GetClipCursor(&mut atual).is_ok() && atual == r { let _ = ClipCursor(None); }
    }
}

unsafe fn pid_de(hwnd: HWND) -> u32 {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid
}

unsafe fn outras_telas(tv: HMONITOR) -> Vec<(HMONITOR, RECT)> {
    unsafe extern "system" fn visita(monitor: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
        (*(data.0 as *mut Vec<(HMONITOR, RECT)>)).push((monitor, *rect));
        BOOL(1)
    }
    let mut todas: Vec<(HMONITOR, RECT)> = Vec::new();
    let _ = EnumDisplayMonitors(HDC::default(), None, Some(visita), LPARAM(&mut todas as *mut _ as isize));
    todas.retain(|(m, _)| *m != tv);
    todas
}

fn cruza(a: RECT, b: RECT) -> bool { a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom }
fn dentro(menor: RECT, maior: RECT) -> bool {
    menor.left >= maior.left && menor.top >= maior.top && menor.right <= maior.right && menor.bottom <= maior.bottom
}
fn contem(r: RECT, p: POINT) -> bool { p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom }

/// Onde o cursor pode andar: todas as outras telas juntas quando esse retângulo não passa
/// pela TV (ela numa ponta do arranjo); senão, só a tela `atual`.
fn cercado(outras: &[RECT], tv: RECT, atual: RECT) -> RECT {
    let uniao = outras.iter().fold(atual, |u, r| RECT { left: u.left.min(r.left), top: u.top.min(r.top), right: u.right.max(r.right), bottom: u.bottom.max(r.bottom) });
    if cruza(uniao, tv) { atual } else { uniao }
}

/// O cerco do Windows precisa ser refeito? Um cerco menor, dentro do permitido, é de outro
/// programa (um jogo no monitor) e fica. MENOS SE FOR O NOSSO DE ANTES: ligada mais uma tela, o
/// permitido cresce, e o cerco velho, tido como de outro, prendia o mouse no primeiro monitor.
fn refazer_cerco(atual: RECT, cerco: RECT, preso: Option<RECT>) -> bool {
    atual != cerco && (preso == Some(atual) || !dentro(atual, cerco))
}

/// O ponto mais perto de `p` dentro de `r`: o cursor desliza pela borda em vez de parar.
fn puxado(p: POINT, r: RECT) -> POINT {
    POINT { x: p.x.clamp(r.left, (r.right - 1).max(r.left)), y: p.y.clamp(r.top, (r.bottom - 1).max(r.top)) }
}

/// Uma janela comum de outro programa, que não tem o que fazer na tela do jogo.
unsafe fn comum(hwnd: HWND, pids: &[u32]) -> bool {
    if hwnd.0 as usize == JOGO.load(Ordering::Acquire) { return false; }
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || crate::monitors::is_shell(hwnd) { return false; }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 { return false; }
    if GetWindow(hwnd, GW_OWNER).is_ok_and(|dono| !dono.0.is_null()) { return false; }
    /* A REGRA DO FANCYZONES (PowerToys, `FancyZonesWindowProcessing::DefineWindowType`): uma
     * janela "popup" só é de programa se tiver borda de redimensionar e título ou botões de
     * minimizar/maximizar. As outras são menus, balões e avisos, que não se movem. */
    let estilo = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    /* Mais largo que a regra do FancyZones, que exige borda de redimensionar: ele só quer
     * janelas que encaixam em zonas; aqui o que tem barra de título é de programa (o Mapa
     * de Caracteres e outros diálogos-programa ficavam na TV), e só o popup sem título
     * (menu, balão, aviso) é deixado. */
    let popup = estilo & WS_POPUP.0 != 0;
    let moldura = estilo & WS_CAPTION.0 == WS_CAPTION.0 || (estilo & WS_THICKFRAME.0 != 0 && estilo & (WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0) != 0);
    if popup && !moldura { return false; }
    let pid = pid_de(hwnd);
    if pid == 0 || pid == GetCurrentProcessId() || pids.contains(&pid) { return false; }
    {
        use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
        let mut encoberta = 0u32;
        if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut encoberta as *mut _ as *mut _, 4).is_ok() && encoberta != 0 { return false; }
    }
    // O menu Iniciar, a busca, o Alt+Tab e os avisos do Windows não aceitam ser movidos.
    let mut classe = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut classe).max(0) as usize;
    let classe = String::from_utf16_lossy(&classe[..n]);
    if matches!(classe.as_str(), "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging"
        | "TaskListThumbnailWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "Ghost" | "#32768") { return false; }
    // O que a própria Vitrine abre (login, avisos, auxiliares) fica onde ela pôs.
    if let Ok(processo) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(processo, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(processo);
        if ok {
            let exe = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
            if let Some(casa) = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)) {
                if exe.starts_with(&casa) { return false; }
            }
            // As partes do próprio Windows (Iniciar, busca, central de avisos), como no FancyZones.
            if exe.to_string_lossy().to_ascii_uppercase().contains("\\SYSTEMAPPS\\") { return false; }
        }
    }
    true
}

/// Leva a janela da TV para a tela `to`, sem esperar por ela. Devolve se pediu.
///
/// Maximizada vai num pedido só, mesmo cobrindo a tela (ver `monitors::levar_maximizada`).
unsafe fn levar(hwnd: HWND, to: HMONITOR) -> bool {
    if !IsZoomed(hwnd).as_bool() { return crate::monitors::move_into(hwnd, to); }
    let from = crate::monitors::of_window(hwnd);
    let (Some(de), Some(para)) = (crate::monitors::rect_of(from), crate::monitors::rect_of(to)) else { return false };
    if from == to { return false; }
    crate::monitors::levar_maximizada(hwnd, de, para)
}

thread_local! {
    /// Pedidos recentes desta thread, para dois eventos seguidos da mesma janela não
    /// virarem dois pedidos enquanto o primeiro ainda não foi atendido.
    static RECENTES: std::cell::RefCell<Vec<(usize, std::time::Instant)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A janela está na TV e é de outro programa: vai embora.
unsafe fn expulsar(hwnd: HWND) -> bool {
    let (tv, destino) = (HMONITOR(TV.load(Ordering::Acquire) as *mut _), HMONITOR(DESTINO.load(Ordering::Acquire) as *mut _));
    if tv.0.is_null() || destino.0.is_null() || crate::monitors::of_window(hwnd) != tv { return false; }
    let agora = std::time::Instant::now();
    let repetido = RECENTES.with(|r| {
        let mut r = r.borrow_mut();
        r.retain(|(_, quando)| agora.duration_since(*quando).as_millis() < 250);
        if r.iter().any(|(h, _)| *h == hwnd.0 as usize) { return true; }
        r.push((hwnd.0 as usize, agora));
        false
    });
    if repetido { return false; }
    let pids = PIDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    comum(hwnd, &pids) && levar(hwnd, destino)
}

unsafe fn na_tv(tv: HMONITOR) -> Vec<HWND> {
    struct Visita { tv: HMONITOR, achadas: Vec<HWND> }
    unsafe extern "system" fn visita(hwnd: HWND, data: LPARAM) -> BOOL {
        let v = &mut *(data.0 as *mut Visita);
        if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && crate::monitors::of_window(hwnd) == v.tv { v.achadas.push(hwnd); }
        BOOL(1)
    }
    let mut v = Visita { tv, achadas: Vec::new() };
    let _ = EnumWindows(Some(visita), LPARAM(&mut v as *mut _ as isize));
    v.achadas
}

/* ------------------------------------------------------------------ */
/* Os ganchos: agem no instante, numa thread só deles                  */
/* ------------------------------------------------------------------ */

/// Todo movimento e clique de mouse do sistema passa aqui ANTES de valer. O que cairia na
/// tela do jogo é recusado; no movimento, o cursor vai para o ponto mais perto do cerco.
/// Tem de ser rápido: o Windows remove o gancho que demora, e nada aqui espera por nada.
unsafe extern "system" fn rato(codigo: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if codigo >= 0 && ATIVA.load(Ordering::Relaxed) {
        let m = &*(l.0 as *const MSLLHOOKSTRUCT);
        if contem(ler(&TV_RECT), m.pt) {
            if w.0 as u32 == WM_MOUSEMOVE {
                let p = puxado(m.pt, ler(&CERCO));
                let _ = SetCursorPos(p.x, p.y);
            }
            return LRESULT(1);
        }
    }
    CallNextHookEx(HHOOK::default(), codigo, w, l)
}

unsafe extern "system" fn evento(_: HWINEVENTHOOK, evento: u32, hwnd: HWND, objeto: i32, filho: i32, _: u32, _: u32) {
    match evento {
        EVENT_SYSTEM_MOVESIZESTART => { ARRASTO.store(true, Ordering::Relaxed); return; }
        EVENT_SYSTEM_MOVESIZEEND => ARRASTO.store(false, Ordering::Relaxed),
        EVENT_SYSTEM_FOREGROUND | EVENT_SYSTEM_MINIMIZEEND | EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED => {}
        EVENT_OBJECT_LOCATIONCHANGE => { if ARRASTO.load(Ordering::Relaxed) { return; } }
        _ => return,
    }
    // Só a janela inteira (o cursor e os controles de dentro dela também geram eventos).
    if !ATIVA.load(Ordering::Relaxed) || hwnd.0.is_null() || objeto != OBJID_WINDOW.0 || filho != 0 { return; }
    if GetAncestor(hwnd, GA_ROOT) != hwnd { return; }
    if expulsar(hwnd) { eprintln!("guarda da TV: janela levada para a outra tela (evento {evento:#x})"); }
}

/// Os ganchos no ar, numa thread só deles; largados, saem.
struct Ganchos(u32, Option<std::thread::JoinHandle<()>>);
impl Ganchos {
    fn novos() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new().name("guarda-tv-ganchos".into()).spawn(move || unsafe { ganchos(tx) }).ok();
        Self(rx.recv().unwrap_or(0), thread)
    }
}
impl Drop for Ganchos {
    fn drop(&mut self) {
        if self.0 != 0 { let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) }; }
        if let Some(t) = self.1.take() { let _ = t.join(); }
    }
}

unsafe fn ganchos(pronta: std::sync::mpsc::Sender<u32>) {
    let mut msg = MSG::default();
    // A fila de mensagens existe a partir daqui: o pedido de saída já não se perde.
    let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
    // O mouse do sistema inteiro espera por esta thread.
    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    let _ = pronta.send(GetCurrentThreadId());
    let modulo = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
    let gancho = SetWindowsHookExW(WH_MOUSE_LL, Some(rato), HINSTANCE(modulo.0), 0);
    if let Err(e) = &gancho { eprintln!("guarda da TV: sem o gancho de mouse ({e})"); }
    let das_teclas = SetWindowsHookExW(WH_KEYBOARD_LL, Some(teclado), HINSTANCE(modulo.0), 0);
    if let Err(e) = &das_teclas { eprintln!("guarda da TV: sem o gancho de teclado ({e})"); }
    let fora = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let eventos = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)]
        .map(|(de, ate)| SetWinEventHook(de, ate, None, Some(evento), 0, 0, fora));
    // Os dois tipos de gancho são entregues pela fila de mensagens desta thread.
    while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    for g in [gancho, das_teclas].into_iter().flatten() { let _ = UnhookWindowsHookEx(g); }
    for e in eventos { if !e.is_invalid() { let _ = UnhookWinEvent(e); } }
    // Um arrasto ou uma tecla deixados no meio não valem para a próxima vez.
    ARRASTO.store(false, Ordering::Relaxed);
    WIN_SOZINHA.store(false, Ordering::Relaxed);
}

/* ------------------------------------------------------------------ */
/* O laço: decide se a guarda vale e repete o que os ganchos fazem     */
/* ------------------------------------------------------------------ */

unsafe fn laco() {
    let mut preso: Option<RECT> = None;
    let mut avisadas = std::collections::HashSet::<usize>::new();
    let mut volta = 0u32;
    let mut no_ar: Option<Ganchos> = None;
    loop {
        volta = volta.wrapping_add(1);
        let jogo = HWND(JOGO.load(Ordering::Acquire) as *mut _);
        let vale = !jogo.0.is_null() && crate::jogo_sem_foco::ligado();
        if !vale || !IsWindow(jogo).as_bool() || IsIconic(jogo).as_bool() {
            no_ar = None;
            soltar(&mut preso);
            barra(None);
            ARMADA.store(false, Ordering::Release);
            avisadas.clear();
            // Sem jogo ou sem a opção não há o que olhar: dorme até `acordar`.
            if vale { std::thread::sleep(std::time::Duration::from_millis(100)); } else { std::thread::park(); }
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        let tv = crate::monitors::of_window(jogo);
        let Some(tv_rect) = crate::monitors::rect_of(tv) else { soltar(&mut preso); barra(None); ARMADA.store(false, Ordering::Release); continue };
        let outras = outras_telas(tv);
        // A outra tela desligou no meio do jogo: não há quem guardar, e as teclas do controle e a
        // tecla Windows voltam a ser do Windows.
        if outras.is_empty() { no_ar = None; soltar(&mut preso); barra(None); ARMADA.store(false, Ordering::Release); continue; }
        let pids = PIDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let sob_cursor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let destino = outras.iter().find(|(m, _)| *m == sob_cursor).copied().unwrap_or(outras[0]);
        let todas: Vec<RECT> = outras.iter().map(|(_, r)| *r).collect();
        let cerco = cercado(&todas, tv_rect, destino.1);
        TV.store(tv.0 as usize, Ordering::Release);
        DESTINO.store(destino.0 .0 as usize, Ordering::Release);
        guardar(&TV_RECT, tv_rect);
        guardar(&CERCO, cerco);
        TV_PRINCIPAL.store(tv_rect.left == 0 && tv_rect.top == 0, Ordering::Release);
        ARMADA.store(true, Ordering::Release);
        no_ar.get_or_insert_with(Ganchos::novos);
        let frente = crate::console_guard::foreground_root();
        // Entre um programa e outro o Windows fica um instante sem janela na frente: nada muda.
        if frente.0.is_null() { continue; }
        let pid = pid_de(frente);
        /* NADA SOLTA O MOUSE ENQUANTO O JOGO COBRE A TV. Nem o jogo na frente, nem o menu da
         * Vitrine com o foco (ele é do controle), nem a busca ou um painel do Windows que
         * abra na TV: com a opção ligada o mouse é de quem está no monitor desde o primeiro
         * instante, sai da TV e não volta. Antes cada um desses casos soltava, e o mouse
         * "funcionava nas duas telas". A única exceção é um launcher ou um aviso DO JOGO na
         * frente (janela dele que não cobre a tela), porque esses pedem um clique. */
        let mut r = RECT::default();
        let cobre = GetWindowRect(jogo, &mut r).is_ok() && dentro(tv_rect, r);
        barra(cobre.then_some(tv));
        if !cobre || (pids.contains(&pid) && frente != jogo) { soltar(&mut preso); continue; }
        let da_casa = pid == GetCurrentProcessId() || pids.contains(&pid);
        // Um programa do monitor ganhou a frente EM CIMA do jogo: vai para a tela de quem o abriu.
        if !da_casa && !crate::monitors::is_shell(frente) && crate::monitors::of_window(frente) == tv && !expulsar(frente)
            && avisadas.insert(frente.0 as usize) {
            eprintln!("guarda da TV: janela em primeiro plano na TV que não pode ser levada");
        }
        ATIVA.store(true, Ordering::Release);
        // O cursor já dentro da TV (a guarda acabou de entrar): sai agora.
        if contem(tv_rect, cursor) {
            let p = puxado(cursor, cerco);
            let _ = SetCursorPos(p.x, p.y);
        }
        // O cerco do Windows continua, como segunda barreira (o gancho é a primeira).
        let mut atual = RECT::default();
        if GetClipCursor(&mut atual).is_ok() && refazer_cerco(atual, cerco, preso) && ClipCursor(Some(&cerco)).is_ok() { preso = Some(cerco); }
        if volta % 5 != 0 { continue; }
        // A VARREDURA: o que os eventos não pegaram, e o que já estava na TV quando a guarda entrou.
        for hwnd in na_tv(tv) {
            if expulsar(hwnd) { eprintln!("guarda da TV: janela levada para a outra tela (varredura)"); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT { RECT { left, top, right, bottom } }
    #[test]
    fn sem_a_opcao_nao_ha_gancho_nem_laco() {
        // A opção nasce desligada: um jogo aberto não põe nada no ar.
        alvo(0x1234, &[1]);
        assert!(LACO.get().is_none());
        alvo(0, &[]);
        assert!(LACO.get().is_none());
    }
    #[test]
    fn os_ganchos_saem_quando_largados() {
        let g = Ganchos::novos();
        assert_ne!(g.0, 0);
        let antes = std::time::Instant::now();
        drop(g);
        assert!(antes.elapsed().as_millis() < 1000, "a thread deles acabou");
    }
    #[test]
    fn cerco_junta_as_outras_telas_so_quando_nao_passa_pela_tv() {
        let (a, b, tv) = (r(0, 0, 1920, 1080), r(1920, 0, 3840, 1080), r(3840, 0, 7680, 2160));
        // TV na ponta: o mouse anda pelos dois monitores.
        assert_eq!(cercado(&[a, b], tv, a), r(0, 0, 3840, 1080));
        // TV no meio: só o monitor onde o mouse está.
        let tv_meio = r(1920, 0, 3840, 1080);
        let c = r(3840, 0, 5760, 1080);
        assert_eq!(cercado(&[a, c], tv_meio, a), a);
        // Uma tela só além da TV.
        assert_eq!(cercado(&[a], r(1920, 0, 5760, 2160), a), a);
    }
    #[test]
    fn o_cerco_cresce_com_a_tela_nova_mas_respeita_o_dos_outros() {
        let (um, dois) = (r(0, 0, 1920, 1080), r(0, 0, 3840, 1080));
        assert!(!refazer_cerco(um, um, Some(um)));
        assert!(refazer_cerco(um, dois, Some(um)), "o cerco velho é nosso: cresce");
        assert!(!refazer_cerco(um, dois, None), "o menor de outro programa fica");
        assert!(!refazer_cerco(r(10, 10, 500, 500), um, Some(um)));
        assert!(refazer_cerco(r(0, 0, 7680, 2160), um, None), "solto: cerca");
    }
    #[test]
    fn o_cursor_desliza_pela_borda() {
        let monitor = r(0, 0, 1920, 1080);
        // Tentou entrar na TV à direita: fica no último pixel do monitor, na mesma altura.
        assert_eq!(puxado(POINT { x: 1950, y: 400 }, monitor), POINT { x: 1919, y: 400 });
        // TV mais alta que o monitor: a altura também é trazida para dentro.
        assert_eq!(puxado(POINT { x: 2000, y: 1500 }, monitor), POINT { x: 1919, y: 1079 });
        assert!(contem(monitor, POINT { x: 1919, y: 0 }) && !contem(monitor, POINT { x: 1920, y: 0 }));
    }
}
