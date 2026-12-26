//! Process supervisor and independent, event-driven Win32 recovery surface.
//! Deliberately does not link the dashboard renderer, account or download code.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]
#![allow(dead_code)]
#[path = "../deep_link.rs"]
mod deep_link;
#[path = "../cartuchos_abrir.rs"]
mod cartuchos_abrir;
#[path = "../controller_family.rs"]
mod controller_family;
mod controller_glyphs {
    pub use crate::controller_family::{Family, Preference};
}
#[path = "../input.rs"]
mod input;
#[path = "../settings.rs"]
mod settings;
#[path = "../shell_link.rs"]
mod shell_link;
#[path = "../supervision.rs"]
mod supervision;
#[path = "../display_mode.rs"]
mod display_mode;
#[path = "../monitors.rs"]
mod monitors;
#[path = "../display_prompt.rs"]
mod display_prompt;
#[path = "../console_boot.rs"] mod console_boot;
#[path = "../update_store.rs"] mod update_store;
#[path = "../console_model.rs"] mod console_model;
#[path = "../console_power.rs"] mod console_power;
#[path = "../elevacao.rs"] mod elevacao;

use shell_link::{wide, Event};
use std::{
    cell::RefCell,
    fs::{File, OpenOptions},
    io::Write,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const CLASS: PCWSTR = w!("Vitrine.Recovery");
const HOTKEY: i32 = 0x5653;
const CREATE_NO_WINDOW: u32 = 0x08000000;
thread_local! {static UI:RefCell<View>=RefCell::new(View::default());static ACTION:RefCell<std::collections::VecDeque<Action>>=RefCell::new(std::collections::VecDeque::with_capacity(32));}

#[derive(Clone, Copy, Debug)]
enum Action {
    Accept,
    Back,
    Up,
    Down,
    Close,
    SystemShutdown,
}
#[derive(Default)]
struct View {
    console_mode:bool,
    system_menu:bool,
    system_confirm:Option<usize>,
    reason: String,
    detail: String,
    selected: usize,
    diagnostics: bool,
    confirm_exit: bool,
    report: String,
    visible: bool,
    test: bool,
    busy: bool,
    preview_size: Option<(i32, i32)>,
    capture: Option<PathBuf>,
    family: controller_family::Family,
    icons: controller_family::Preference,
    paints: u64,
}
// Preserve navigation before confirmation even when multiple readings/messages
// arrive together. This bounded queue allocates only once and never grows.
fn push_action(action: Action) {
    ACTION.with(|q| {
        let mut q = q.borrow_mut();
        if matches!(action, Action::Close) {
            q.clear();
        }
        if q.len() < 32 {
            q.push_back(action);
        }
    });
}
struct Input {
    queue: std::sync::Arc<input::EventQueue>,
    stop: input::InputShutdown,
}
impl Input {
    fn new() -> Self {
        let queue = input::EventQueue::new();
        let stop = input::spawn(queue.clone(), input::Stats::new());
        Self { queue, stop }
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.stop.signal();
    }
}

struct Running {
    update_slot: Option<String>,
    update_trial: bool,
    restart:Event,
    child: Child,
    ready: Event,
    pulse: Event,
    pause: Event,
    started: Instant,
    last: Instant,
    ready_at: Option<Instant>,
    safe: bool,
    /// A recuperação foi aberta por falta de resposta, e não pela pessoa.
    travou: bool,
}
impl Running {
    fn handle(&self) -> HANDLE {
        HANDLE(self.child.as_raw_handle())
    }
    fn start(exe: &Path, args: &[std::ffi::OsString], safe: bool, base: &Path) -> std::io::Result<Self> {
        let prefix = format!("Local\\Vitrine.Child.{}.{}", std::process::id(), unsafe {
            windows::Win32::System::SystemInformation::GetTickCount64()
        });
        let make = |suffix: &str, manual| {
            Event::create(&format!("{prefix}.{suffix}"), manual).map_err(std::io::Error::other)
        };
        let ready = make("ready", true)?;
        let pulse = make("pulse", true)?;
        let pause = make("pause", true)?;
        let restart=make("restart",true)?;
        let mut command = Command::new(exe);
        command
            .args(args)
            .env(shell_link::ENV, &prefix)
            .env("VITRINE_INSTALL_ROOT", base)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .creation_flags(CREATE_NO_WINDOW);
        if safe {
            command.arg("--safe-graphics");
        }
        let child = command.spawn()?;
        unsafe {
            let _ = AllowSetForegroundWindow(child.id());
        }
        Ok(Self {
            update_slot:None,update_trial:false,
            restart,
            child,
            ready,
            pulse,
            pause,
            started: Instant::now(),
            last: Instant::now(),
            ready_at: None,
            safe,
            travou: false,
        })
    }
    fn request_close(&self) {
        unsafe {
            EnumWindows(Some(close_child), LPARAM(self.child.id() as isize)).ok();
        }
    }
}
unsafe extern "system" fn close_child(hwnd: HWND, l: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == l.0 as u32 {
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    BOOL(1)
}
unsafe extern "system" fn focus_child(hwnd: HWND, l: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == l.0 as u32
        && IsWindowVisible(hwnd).as_bool()
        && GetWindow(hwnd, GW_OWNER).unwrap_or_default().0.is_null()
    {
        activate(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
}
/// O que o "Iniciar com o Windows" grava no Run: abrir escondida.
const ARG_LOGIN: &str = "--login";
fn marca_escondida() -> PathBuf {
    root().join("abrir-escondido.txt")
}
fn agora_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
/// A marca do login, se for recente (dois minutos dão para a tarefa elevada
/// abrir mesmo num login lento). Lida uma vez: apaga sempre.
fn tomar_marca_escondida() -> bool {
    let caminho = marca_escondida();
    let Ok(texto) = std::fs::read_to_string(&caminho) else { return false };
    let _ = std::fs::remove_file(&caminho);
    texto.trim().parse::<u64>().is_ok_and(|t| agora_unix().saturating_sub(t) <= 120)
}
fn record(root: &Path, event: &str, pid: u32, code: Option<i32>) {
    let path = root.join("recovery.jsonl");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let previous = root.join("recovery.previous.jsonl");
        let _ = std::fs::remove_file(&previous);
        let _ = std::fs::rename(&path, previous);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let entry = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"event":event,"pid":pid,"exit_code":code,
            "at":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()});
        let _ = writeln!(file, "{entry}");
    }
}

unsafe fn activate(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    let _ = SetForegroundWindow(hwnd);
    if GetAncestor(GetForegroundWindow(), GA_ROOT) == hwnd {
        return;
    }
    if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_F24]
        .iter()
        .any(|k| GetAsyncKeyState(k.0 as i32) < 0)
    {
        return;
    }
    if RegisterHotKey(hwnd, HOTKEY, MOD_NOREPEAT, VK_F24.0 as u32).is_ok() {
        let keys = [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].map(|flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_F24,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        });
        if SendInput(&keys, std::mem::size_of::<INPUT>() as i32) != 2 {
            let _ = UnregisterHotKey(hwnd, HOTKEY);
        }
    }
}
/// A recuperação cobre a TELA DO CONSOLE, e não a principal do Windows: com o console na TV e o
/// monitor como principal, quem estava no sofá via a TV apagar e a pergunta ficava no monitor.
unsafe fn fit_display(hwnd: HWND) {
    let (left, top, width, height) = match UI.with(|v| v.borrow().preview_size) {
        Some((w, h)) => (0, 0, w, h),
        None => monitors::chosen(&monitors::list(), &settings::load().monitor).map_or(
            (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)),
            |m| (m.rect.left, m.rect.top, m.width(), m.height()),
        ),
    };
    let _ = SetWindowPos(
        hwnd,
        None,
        left,
        top,
        width,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
unsafe fn show(hwnd: HWND, reason: &str, detail: &str) {
    fit_display(hwnd);
    UI.with(|v| {
        let mut v = v.borrow_mut();
        v.reason = reason.into();
        v.detail = detail.into();
        v.visible = true;
        v.selected = 0;
        v.diagnostics = false;
        v.confirm_exit = false;
        v.busy = false;
    });
    activate(hwnd);
    fit_display(hwnd);
    let _ = InvalidateRect(hwnd, None, false);
    let _ = UpdateWindow(hwnd);
}
unsafe fn hide(hwnd: HWND) {
    UI.with(|v| v.borrow_mut().visible = false);
    let _ = ShowWindow(hwnd, SW_HIDE);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE => {
            fit_display(hwnd);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PRINTCLIENT => {
            render(hwnd, HDC(w.0 as *mut _), None);
            return LRESULT(0);
        }
        WM_PAINT => {
            paint(hwnd);
            return LRESULT(0);
        }
        WM_HOTKEY if w.0 == HOTKEY as usize => {
            let _ = UnregisterHotKey(hwnd, HOTKEY);
            let _ = SetForegroundWindow(hwnd);
            return LRESULT(0);
        }
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if w.0 != 0 => {
            push_action(Action::SystemShutdown);
            return LRESULT(0);
        }
        WM_CLOSE => {
            push_action(Action::Close);
            return LRESULT(0);
        }
        WM_DESTROY => {
            let _ = UnregisterHotKey(hwnd, HOTKEY);
            PostQuitMessage(0);
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let action = match VIRTUAL_KEY(w.0 as u16) {
                VK_UP => Some(Action::Up),
                VK_DOWN => Some(Action::Down),
                VK_RETURN => Some(Action::Accept),
                VK_ESCAPE => Some(Action::Back),
                _ => None,
            };
            if let Some(action) = action {
                push_action(action);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (l.0 as u16) as i16 as i32;
            let y = ((l.0 >> 16) as u16) as i16 as i32;
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let scale = (r.right as f32 / 1280.).min(r.bottom as f32 / 720.);
            UI.with(|v| {
                let mut v = v.borrow_mut();
                let count = if v.busy{1}else if v.system_confirm.is_some(){2}else if v.diagnostics || v.confirm_exit {1}else if v.system_menu{5}else if v.console_mode{4}else{5};
                for i in 0..count {
                    let rect = button_rect(r, scale, i);
                    if x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom {
                        v.selected = i;
                        push_action(Action::Accept);
                    }
                }
            });
            return LRESULT(0);
        }
        m if m == WM_APP + 21 && UI.with(|v| v.borrow().test) => {
            let _ = save_capture(hwnd);
            return LRESULT(0);
        }
        m if m == WM_APP + 20 && UI.with(|v| v.borrow().test) => {
            let a = match w.0 {
                0 => Action::Accept,
                1 => Action::Back,
                2 => Action::Up,
                3 => Action::Down,
                _ => return LRESULT(0),
            };
            push_action(a);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

fn color(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | (g << 8) | (b << 16))
}
unsafe fn fill(dc: HDC, rect: RECT, c: COLORREF) {
    let b = CreateSolidBrush(c);
    FillRect(dc, &rect, b);
    let _ = DeleteObject(b);
}
unsafe fn text(
    dc: HDC,
    rect: RECT,
    size: i32,
    weight: i32,
    c: COLORREF,
    value: &str,
    flags: DRAW_TEXT_FORMAT,
) {
    if value.is_empty() {
        return;
    }
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        0,
        w!("Segoe UI"),
    );
    let old = SelectObject(dc, font);
    SetTextColor(dc, c);
    SetBkMode(dc, TRANSPARENT);
    let mut value = wide(value);
    let mut rect = rect;
    DrawTextW(dc, &mut value, &mut rect, flags | DT_NOPREFIX);
    SelectObject(dc, old);
    let _ = DeleteObject(font);
}
fn button_rect(r: RECT, s: f32, i: usize) -> RECT {
    RECT {
        left: (r.right as f32 * 0.53) as i32,
        right: r.right - (64. * s) as i32,
        top: ((208. + i as f32 * 90.) * s) as i32,
        bottom: ((284. + i as f32 * 90.) * s) as i32,
    }
}
unsafe fn draw_icon(dc: HDC, instance: HMODULE, id: usize, x: i32, y: i32, size: i32) {
    if let Ok(handle) = LoadImageW(
        instance,
        PCWSTR(id as *const u16),
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    ) {
        let icon = HICON(handle.0);
        let _ = DrawIconEx(dc, x, y, icon, size, size, 0, None, DI_NORMAL);
        let _ = DestroyIcon(icon);
    }
}
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let target = BeginPaint(hwnd, &mut ps);
    render(hwnd, target, None);
    let _ = EndPaint(hwnd, &ps);
}
unsafe fn render(hwnd: HWND, target: HDC, size: Option<(i32, i32)>) {
    if target.0.is_null() {
        return;
    }
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    if let Some((width, height)) = size {
        r.right = width;
        r.bottom = height;
    }
    let dc = CreateCompatibleDC(target);
    let bitmap = CreateCompatibleBitmap(target, r.right.max(1), r.bottom.max(1));
    let old = SelectObject(dc, bitmap);
    let s = (r.right as f32 / 1280.).min(r.bottom as f32 / 720.);
    let p = |v: f32| (v * s) as i32;
    fill(dc, r, color(5, 9, 7));
    fill(
        dc,
        RECT {
            left: 0,
            top: 0,
            right: p(5.),
            bottom: r.bottom,
        },
        color(44, 240, 133),
    );
    let instance = GetModuleHandleW(None).unwrap_or_default();
    draw_icon(dc, instance, 101, p(62.), p(47.), p(40.));
    let white = color(240, 248, 243);
    let muted = color(160, 184, 171);
    let mint = color(125, 252, 182);
    let rect = |x: f32, y: f32, w: f32, h: f32| RECT {
        left: p(x),
        top: p(y),
        right: p(x + w),
        bottom: p(y + h),
    };
    text(
        dc,
        rect(118., 48., 700., 50.),
        p(24.),
        600,
        white,
        "MATRIX  /  RECUPERAÇÃO",
        DT_SINGLELINE,
    );
    UI.with(|v|{let mut v=v.borrow_mut();v.paints+=1;
        text(dc,rect(64.,163.,515.,28.),p(14.),600,mint,"SISTEMA DE RECUPERAÇÃO",DT_SINGLELINE);
        let heading=if v.busy{"Preparando\no painel."}else if v.system_confirm.is_some(){"Confirmar a ação?"}else if v.system_menu{"Seu console."}else if v.confirm_exit{"Encerrar o painel?"}else if v.diagnostics{"Diagnóstico local"}else{"Vamos colocar\nvocê de volta."};
        text(dc,rect(64.,207.,490.,138.),p(48.),600,white,heading,DT_WORDBREAK);
        let detail=if v.confirm_exit{"Somente o painel será encerrado. Jogos abertos e seus arquivos permanecem no computador."}else if v.diagnostics{"O relatório contém versão, códigos de saída e eventos do supervisor. Contas, tokens e catálogo não são incluídos."}else{&v.detail};
        text(dc,rect(64.,378.,475.,126.),p(20.),400,muted,detail,DT_WORDBREAK);
        text(dc,rect(64.,535.,510.,68.),p(17.),400,mint,if v.diagnostics{&v.report}else{&v.reason},DT_WORDBREAK);
        let buttons:&[(&str,&str)]=if v.busy{&[("Aguarde um instante","Concluindo a troca de processo do painel")]}else if v.system_confirm.is_some(){&[("Cancelar","Manter o console como está"),("Confirmar ação","Executar a opção escolhida")]}
        else if v.system_menu{&[("Reiniciar console","Reiniciar o Windows com encerramento normal"),("Desligar console","Desligar com encerramento normal"),("Restaurar desktop","Restaurar interface anterior no próximo login"),("Voltar","Retornar à recuperação"),("Versão anterior","Restaurar a versão anterior do painel")]}
        else if v.confirm_exit{&[("Encerrar Matrix","O jogo aberto continuará em execução")]}else if v.diagnostics{&[("Salvar relatório","Guardar diagnóstico neste computador")]}else if v.console_mode{&[("Reiniciar painel","Tentar a abertura normal novamente"),("Modo de compatibilidade","Diagnosticar problemas com o driver gráfico"),("Diagnóstico","Ver e salvar informações desta falha"),("Sistema","Energia e restauração da interface")]}
        else{&[("Reiniciar painel","Tentar a abertura normal novamente"),("Modo de compatibilidade","Diagnosticar problemas com o driver gráfico"),("Diagnóstico","Ver e salvar informações desta falha"),("Encerrar Matrix","Sair do painel com confirmação"),("Sistema","Energia e restauração da interface")]};
        for (i,(title,subtitle)) in buttons.iter().enumerate(){
            let b=button_rect(r,s,i);let selected=i==v.selected;
            let brush=CreateSolidBrush(if selected{color(14,58,36)}else{color(14,23,18)});let pen=CreatePen(PS_SOLID,if selected{p(2.).max(1)}else{1},if selected{mint}else{color(32,52,41)});
            let ob=SelectObject(dc,brush);let op=SelectObject(dc,pen);let _=RoundRect(dc,b.left,b.top,b.right,b.bottom,p(16.),p(16.));SelectObject(dc,op);SelectObject(dc,ob);let _=DeleteObject(pen);let _=DeleteObject(brush);
            let t=RECT{left:b.left+p(24.),top:b.top+p(12.),right:b.right-p(20.),bottom:b.bottom};
            text(dc,t,p(23.),600,white,title,DT_SINGLELINE);
            text(dc,RECT{top:t.top+p(33.),..t},p(15.),400,muted,subtitle,DT_SINGLELINE);
        }
        let sony=v.icons.resolve(v.family)==controller_family::Family::PlayStation;
        for (x,id,label) in [(64.,if sony{104}else{102},"Confirmar"),(228.,if sony{105}else{103},"Voltar")]{
            draw_icon(dc,instance,id,p(x),r.bottom-p(62.),p(28.));
            text(dc,RECT{left:p(x+38.),top:r.bottom-p(60.),right:p(x+160.),bottom:r.bottom-p(22.)},p(17.),400,muted,label,DT_SINGLELINE);
        }
        text(dc,RECT{left:r.right-p(365.),top:r.bottom-p(57.),right:r.right-p(64.),bottom:r.bottom-p(22.)},p(14.),400,muted,concat!("MATRIX ",env!("CARGO_PKG_VERSION"),"  ·  RECUPERAÇÃO"),DT_RIGHT|DT_SINGLELINE);
    });
    let _ = BitBlt(target, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap);
    let _ = DeleteDC(dc);
}

// Render to an owned DIB for diagnostics. The attached 1440p monitor can fit a
// window smaller than 4K; this captures the actual renderer at the requested
// size, without scaling a screenshot or passing an HDC across process ownership.
unsafe fn save_capture(hwnd: HWND) -> std::io::Result<()> {
    let (path, size) = UI.with(|v| {
        let v = v.borrow();
        (v.capture.clone(), v.preview_size)
    });
    let Some(path) = path else {
        return Ok(());
    };
    let (width, height) =
        size.unwrap_or((GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)));
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: 40,
        biWidth: width,
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let target = GetDC(hwnd);
    let dc = CreateCompatibleDC(target);
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(target, &info, DIB_RGB_COLORS, &mut bits, None, 0)
        .map_err(std::io::Error::other)?;
    let old = SelectObject(dc, bitmap);
    render(hwnd, dc, Some((width, height)));
    let _ = GdiFlush();
    let count = (width as usize) * (height as usize) * 4;
    let mut bytes = Vec::with_capacity(count + 54);
    bytes.extend(b"BM");
    bytes.extend(((count + 54) as u32).to_le_bytes());
    bytes.extend([0u8; 4]);
    bytes.extend(54u32.to_le_bytes());
    bytes.extend(std::slice::from_raw_parts(
        (&info.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),
        40,
    ));
    bytes.extend(std::slice::from_raw_parts(bits.cast::<u8>(), count));
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap);
    let _ = DeleteDC(dc);
    ReleaseDC(hwnd, target);
    let temporary = path.with_extension("partial");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(temporary, path)
}

fn main() {
    let args:Vec<_>=std::env::args().collect();
    /* A TAREFA QUE ABRE A VITRINE ELEVADA: registrada pelo instalador (que já é
     * administrador) e removida pelo desinstalador. Ver `elevacao.rs`. */
    if args.iter().any(|s|s=="--registrar-elevacao"){
        let shell=std::env::current_exe().unwrap_or_default();
        std::process::exit(match elevacao::registrar(&shell){Ok(())=>0,Err(e)=>{eprintln!("elevacao: {e}");1}});
    }
    if args.iter().any(|s|s=="--remover-elevacao"){elevacao::remover();std::process::exit(0);}
    if let Some(index)=args.iter().position(|s|s=="--display-preview"){
        let values:Option<Vec<u32>>=args.iter().skip(index+1).take(3).map(|s|s.parse().ok()).collect();
        if let Some(v)=values.filter(|v|v.len()==3){
            // A tela do console, quando não é a principal: sem ela o modo ia para a principal.
            if let Some(gdi)=args.get(index+4).filter(|s|s.starts_with(r"\\.\")){display_mode::set_device(gdi);}
            let outcome=display_prompt::run(display_mode::Mode{width:v[0],height:v[1],hz:v[2]});
            std::process::exit(match outcome{Ok(true)=>0,Ok(false)=>2,Err(e)=>{eprintln!("Tela: {e}");3}});
        }std::process::exit(3);
    }
    if let Some(index)=args.iter().position(|s|s=="--wait-for-exit"){
        let pid=args.get(index+1).and_then(|s|s.parse::<u32>().ok());
        let stamp=args.get(index+2).and_then(|s|s.parse::<u64>().ok());
        if let (Some(pid),Some(stamp))=(pid,stamp){unsafe{
            if let Ok(handle)=OpenProcess(PROCESS_SYNCHRONIZE|PROCESS_QUERY_LIMITED_INFORMATION,false,pid){
                let (mut c,mut e,mut k,mut u)=(FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
                let same=GetProcessTimes(handle,&mut c,&mut e,&mut k,&mut u).is_ok()&&((c.dwHighDateTime as u64)<<32|c.dwLowDateTime as u64)==stamp;
                let ended=!same||WaitForSingleObject(handle,15000)==WAIT_OBJECT_0;let _=CloseHandle(handle);
                if !ended{std::process::exit(4);}
            }
        }}else{std::process::exit(4);}
    }

    if let Err(e) = unsafe { run() } {
        record(
            &root(),
            "supervisor-error",
            std::process::id(),
            Some(e.code().0),
        );
    }
}
unsafe fn run() -> windows::core::Result<()> {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    /* JOGO ABERTO PELO ATALHO DA STEAM: só o número dele é lido, e o resto da linha não é
     * opção. Este processo é o que a Steam vê como "o jogo", então ele espera o jogo fechar. */
    if args.first().is_some_and(|a| a == cartuchos_abrir::OPCAO) {
        let id = args.get(1).map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
        if !cartuchos_abrir::id_valido(&id) { record(&root(), "atalho-recusado", std::process::id(), None); return Ok(()); }
        let _ = cartuchos_abrir::pedir(&root(), &id);
        record(&root(), "atalho-da-steam", std::process::id(), None);
        let janela = || FindWindowW(windows::core::w!("vitrine"), None).ok();
        match janela() {
            // O Matrix aberto recebe daqui: este processo veio da Steam, que está na frente, e
            // passa adiante o direito de vir para a frente. (Ele também vigia a pasta.)
            Some(j) => {
                let mut pid = 0;
                GetWindowThreadProcessId(j, Some(&mut pid));
                if pid != 0 { let _ = AllowSetForegroundWindow(pid); }
                let _ = PostMessageW(j, deep_link::WM_LINK, WPARAM(0), LPARAM(0));
            }
            None => {
                /* SEM O QUE A STEAM DEIXA NO AMBIENTE (o número do atalho, o overlay): o Matrix e
                 * os jogos que ele abrir depois não são este atalho. */
                if elevacao::elevado() || !elevacao::abrir_elevado() {
                    let mut c = std::process::Command::new(std::env::current_exe().unwrap_or_default());
                    for (k, _) in std::env::vars_os() { if k.to_string_lossy().to_ascii_lowercase().starts_with("steam") { c.env_remove(k); } }
                    let _ = c.spawn();
                }
            }
        }
        // Quatro minutos para o jogo aparecer: abrir o Matrix, achar o jogo e o jogo carregar.
        cartuchos_abrir::esperar(&root(), &id, 240, Duration::from_secs(1), || janela().is_some());
        return Ok(());
    }
    /* LINK DO SITE: o que vem depois de `--link` é da internet e não é opção.
     * Sem esvaziar a lista, um link forjado passaria `--recovery` ou `--`. */
    let veio_de_link = args.first().is_some_and(|a| a == deep_link::OPCAO);
    if veio_de_link {
        let fontes = args.get(1).map(|l| deep_link::fontes_do_link(&l.to_string_lossy())).unwrap_or_default();
        if !fontes.is_empty() {
            let _ = deep_link::deixar(&root(), &fontes);
        }
        // O rastro diz, sem adivinhar, se o navegador chegou a chamar a Vitrine.
        record(&root(), if fontes.is_empty() { "link-recusado" } else { "link-recebido" }, std::process::id(), None);
        args.clear();
        /* A TUNGSTEN JÁ ABERTA RECEBE DAQUI MESMO. Este processo foi aberto pelo
         * navegador, que está na frente: é ele quem tem o direito de passar a frente
         * adiante. Pela tarefa de admin esse direito e o "veio de link" se perdiam, e
         * o link ficava na pasta até a próxima abertura. (Ela também vigia a pasta.) */
        if !fontes.is_empty() {
            if let Ok(janela) = FindWindowW(windows::core::w!("vitrine"), None) {
                let mut pid = 0;
                GetWindowThreadProcessId(janela, Some(&mut pid));
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                    let _ = PostMessageW(janela, deep_link::WM_LINK, WPARAM(0), LPARAM(0));
                    record(&root(), "link-entregue", std::process::id(), None);
                    return Ok(());
                }
            }
        }
    }
    /* SEMPRE COMO ADMINISTRADOR, SEM AVISO. Aberta sem elevação (atalho, login
     * no modo console), a Vitrine pede ao Agendador a cópia elevada e sai. A cópia
     * aberta pela tarefa traz `--elevado` e não tenta de novo, mesmo que a
     * elevação não tenha vindo (conta sem administrador): segue como está.
     * Só a abertura comum: `--recovery`, testes e afins ficam como pedidos. */
    /* ABERTA PELO LOGIN DO WINDOWS (`--login`, do "Iniciar com o Windows"): a
     * Tungsten nasce escondida e espera o botão Xbox/PS. A ordem passa por um
     * arquivo, e não por argumento, porque a cópia elevada é aberta pela tarefa
     * agendada, que tem argumentos fixos. */
    if args.iter().any(|a| a == ARG_LOGIN) {
        args.retain(|a| a != ARG_LOGIN);
        let _ = std::fs::create_dir_all(root());
        let _ = std::fs::write(marca_escondida(), agora_unix().to_string());
    }
    let pela_tarefa = args.iter().any(|a| a == elevacao::ARG_ELEVADO);
    args.retain(|a| a != elevacao::ARG_ELEVADO);
    if args.is_empty() && !pela_tarefa && !elevacao::elevado() && elevacao::abrir_elevado() {
        record(&root(), "aberta-elevada", std::process::id(), None);
        return Ok(());
    }
    let test = args.iter().any(|a| a == "--test");
    let value = |flag: &str| args.windows(2).find(|a| a[0] == flag).map(|a| a[1].clone());
    let exe = if test {
        value("--test-child").map(PathBuf::from)
    } else {
        None
    }
    .unwrap_or(
        std::env::current_exe()
            .unwrap_or_default()
            .with_file_name("vitrine.exe"),
    );
    let base=exe.parent().unwrap_or(Path::new(".")).to_owned();
    let updates_enabled=if test{cfg!(debug_assertions)&&args.iter().any(|s|s=="--test-updates")}else{update_store::can_run_slots()};
    let child_args = args
        .iter()
        .position(|a| a == "--")
        .map(|i| args[i + 1..].to_vec())
        .unwrap_or_default();
    let recovery = args.iter().any(|a| a == "--recovery");
    let console_mode=args.iter().any(|a|a=="--console-shell");
    if !test {
        if let Ok(eu) = std::env::current_exe() {
            deep_link::registrar(&eu);
        }
    }
    UI.with(|v|v.borrow_mut().console_mode=console_mode);
    let (system_tx,system_rx)=std::sync::mpsc::channel::<(String,bool)>();
    let startup = if test {
        value("--test-startup-ms")
            .and_then(|v| v.to_str()?.parse().ok())
            .map(Duration::from_millis)
    } else {
        None
    }
    .unwrap_or(supervision::STARTUP);
    let heartbeat = if test {
        value("--test-hang-ms")
            .and_then(|v| v.to_str()?.parse().ok())
            .map(Duration::from_millis)
    } else {
        None
    }
    .unwrap_or(supervision::UNRESPONSIVE);
    if args.iter().any(|a|a=="--uninstall-check") {
        let result=std::env::current_exe().map_err(|e|e.to_string()).and_then(|p|console_boot::uninstall_check(p.parent().unwrap()));
        if let Err(message)=result {let wide:Vec<u16>=message.encode_utf16().chain(Some(0)).collect();
            let _=wide; eprintln!("{message}");std::process::exit(4);}
        std::process::exit(0);
    }
    let data = root();
    std::fs::create_dir_all(&data).map_err(|_| windows::core::Error::from_win32())?;
    let hash = data
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        });
    let activate_event = Event::create(&format!("Local\\Vitrine.Supervisor.{hash:016x}"), true)?;
    let recovery_event = Event::create(
        &format!("Local\\Vitrine.Supervisor.{hash:016x}.recovery"),
        true,
    )?;
    let _lock: File = match OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(data.join("supervisor.lock"))
    {
        Ok(file) => file,
        Err(error) if error.raw_os_error() == Some(32) => {
            if let Ok(window) = FindWindowW(CLASS, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(window, Some(&mut pid));
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
            }
            if recovery {
                recovery_event.set();
            } else {
                activate_event.set();
            }
            if veio_de_link {
                // A Vitrine já está aberta: ela recolhe o endereço e vem para a frente.
                if let Ok(janela) = FindWindowW(windows::core::w!("vitrine"), None) {
                    let mut pid = 0;
                    GetWindowThreadProcessId(janela, Some(&mut pid));
                    if pid != 0 {
                        let _ = AllowSetForegroundWindow(pid);
                    }
                    let _ = PostMessageW(janela, deep_link::WM_LINK, WPARAM(0), LPARAM(0));
                }
            }
            return Ok(());
        }
        Err(_) => return Err(windows::core::Error::from_win32()),
    };
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let instance = GetModuleHandleW(None)?;
    let icon = LoadIconW(instance, PCWSTR(101usize as *const u16))?;
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: CLASS,
        hIcon: icon,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    });
    let (width, height) = if test {
        value("--ui-size").and_then(|v| {
            let s = v.to_str()?;
            let (a, b) = s.split_once('x')?;
            Some((
                a.parse::<i32>().ok()?.clamp(1280, 3840),
                b.parse::<i32>().ok()?.clamp(720, 2160),
            ))
        })
    } else {
        None
    }
    .unwrap_or((GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)));
    UI.with(|v| {
        let mut v = v.borrow_mut();
        v.test = test;
        if test {
            v.capture = value("--test-capture-file").map(PathBuf::from);
        }
        v.preview_size = (test && value("--ui-size").is_some()).then_some((width, height));
        v.icons = settings::load().controller_icons;
        if test {
            if let Some(icons) = value("--controller-icons") {
                v.icons = controller_family::Preference::parse(&icons.to_string_lossy());
            }
        }
    });
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        CLASS,
        w!("Matrix Recovery"),
        WS_POPUP,
        0,
        0,
        width,
        height,
        None,
        None,
        instance,
        None,
    )?;
    let mut policy = supervision::Policy::default();
    let mut current: Option<Running> = None;
    let mut inputs: Option<Input> = None;
    let mut restart = if recovery {
        None
    } else {
        Some((Instant::now(), false))
    };
    let mut stopping: Option<(Instant, Option<bool>)> = None;
    let mut shutting_down = false;
    let mut escondida = !recovery && !test && tomar_marca_escondida();
    if recovery {
        show(hwnd,"PRONTO PARA DIAGNÓSTICO","Escolha como abrir o painel ou consulte o diagnóstico. Seus dados permanecem no computador.");
        inputs = Some(Input::new());
    }
    record(&data, "supervisor-start", std::process::id(), None);
    loop {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            if message.message == WM_QUIT {
                shutting_down = true;
            }
            // Discard elapsed suspend time; a sleeping PC is not a hung UI.
            if message.message == WM_POWERBROADCAST {
                if let Some(c) = current.as_mut() {
                    c.last = Instant::now();
                    if c.ready_at.is_none() {
                        c.started = Instant::now();
                    }
                }
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if let Some(c) = current.as_mut() {
            if c.ready.take() {
                c.ready_at = Some(Instant::now());
                c.last = Instant::now();
                hide(hwnd);
                inputs = None;
                record(
                    &data,
                    if c.safe { "ready-safe" } else { "ready" },
                    c.child.id(),
                    None,
                );
            }
            if c.pulse.take() {
                c.last = Instant::now();
                /* O PAINEL VOLTOU SOZINHO. A pausa joga fora todo botão, e a janela da
                 * recuperação pode ter aberto atrás do painel: a pessoa via a tela normal com o
                 * controle morto e nada para apertar. Respondendo de novo, ele retoma. */
                if c.travou && stopping.is_none() && !UI.with(|v| { let v = v.borrow(); v.busy || v.diagnostics || v.confirm_exit || v.system_menu || v.system_confirm.is_some() }) {
                    c.travou = false;
                    c.pause.reset();
                    hide(hwnd);
                    inputs = None;
                    record(&data, "recovery-resumed", c.child.id(), None);
                }
            }
            if c.update_trial&&c.ready_at.is_some_and(|at|at.elapsed()>=Duration::from_secs(10))&&c.last.elapsed()<heartbeat {
                if update_store::healthy(&update_store::root(),c.update_slot.as_deref()).is_ok(){c.update_trial=false;record(&data,"update-healthy",c.child.id(),None);}
            }
            if let Ok(Some(status)) = c.child.try_wait() {
                record(&data, "child-exit", c.child.id(), status.code());
                let requested=c.restart.signaled()&&status.success();
                let rolled_back=updates_enabled&&c.update_trial&&!status.success()&&update_store::failed(&update_store::root()).unwrap_or(false);
                if updates_enabled&&c.update_trial&&status.success()&&c.ready_at.is_some(){let _=update_store::healthy(&update_store::root(),c.update_slot.as_deref());}
                if rolled_back{record(&data,"update-rollback",c.child.id(),status.code());}
                let decision = if rolled_back {supervision::Decision::Restart(Duration::ZERO)}else if requested{supervision::Decision::Restart(Duration::ZERO)}else if console_mode&&status.success(){supervision::Decision::Recovery}else{policy.ended(status.success(), c.ready_at.map(|at| at.elapsed()))};
                current = None;
                if let Some((_, next)) = stopping.take() {
                    if let Some(safe) = next {
                        restart = Some((Instant::now(), safe));
                    } else {
                        break;
                    }
                } else if shutting_down {
                    break;
                } else {
                    match decision {
                        supervision::Decision::Exit => break,
                        supervision::Decision::Restart(delay) => {
                            restart = Some((Instant::now() + delay, false));
                            if requested {record(&data,"display-restart",0,None);}
                            else {show(hwnd,"REINÍCIO AUTOMÁTICO","O painel foi interrompido. Preparando uma nova tentativa de abertura.");}
                        }
                        supervision::Decision::Recovery => {
                            restart = None;
                            if console_mode&&status.success(){show(hwnd,"PAINEL ENCERRADO","Reabra o painel ou use Sistema para desligar, reiniciar ou restaurar a interface anterior.");}
                            else{show(hwnd,"ABERTURA INTERROMPIDA","Não foi possível abrir o painel após duas novas tentativas. Escolha um caminho de recuperação.");}
                            record(&data, "recovery-crash-loop", 0, status.code());
                        }
                    }
                }
            } else if stopping.is_none() && !UI.with(|v| v.borrow().visible) {
                let overdue = if c.ready_at.is_some() {
                    c.last.elapsed() > heartbeat
                } else {
                    c.started.elapsed() > startup
                };
                if overdue && c.update_trial {
                    if update_store::failed(&update_store::root()).unwrap_or(false){
                        c.update_trial=false;c.request_close();stopping=Some((Instant::now()+Duration::from_secs(2),Some(false)));
                        record(&data,"update-timeout-rollback",c.child.id(),None);
                    }
                }
                if overdue {
                    c.pause.set();
                    c.travou = c.ready_at.is_some();
                    show(hwnd,"PAINEL SEM RESPOSTA","O painel deixou de responder. Reinicie apenas o painel ou tente o modo de compatibilidade.");
                    record(&data, "recovery-timeout", c.child.id(), None);
                }
            }
        }
        if let Some((deadline, next)) = stopping {
            if Instant::now() >= deadline {
                if let Some(c) = current.as_mut() {
                    // Exact owned process handle, never the process tree or an image name.
                    // Forced shutdown is only after an explicit recovery action.
                    if !shutting_down {
                        let _ = c.child.kill();
                        record(&data, "child-terminated", c.child.id(), None);
                        /* O fim pedido ao Windows não é imediato (preso no driver de
                         * vídeo, leva segundos): sem um novo prazo, o laço girava a
                         * zero de espera matando e gravando no rastro sem parar. */
                        stopping = Some((Instant::now() + Duration::from_secs(1), next));
                    } else {
                        break;
                    }
                } else {
                    stopping = None;
                    if let Some(safe) = next {
                        restart = Some((Instant::now(), safe));
                    } else {
                        break;
                    }
                }
            }
        }
        if shutting_down && stopping.is_none() {
            restart = None;
            if let Some(c) = current.as_ref() {
                c.request_close();
                stopping = Some((Instant::now() + Duration::from_secs(2), None));
            } else {
                break;
            }
        }
        if recovery_event.take() {
            record(
                &data,
                "recovery-manual",
                current.as_ref().map_or(0, |c| c.child.id()),
                None,
            );
            if let Some(c) = current.as_mut() {
                c.pause.set();
                c.travou = false;
            }
            show(hwnd,"RECUPERAÇÃO MANUAL","Escolha como reiniciar o painel ou consulte o diagnóstico. Os jogos abertos permanecem em execução.");
        }
        if activate_event.take() {
            if UI.with(|v| v.borrow().visible) {
                activate(hwnd);
            } else if let Some(c) = current.as_ref() {
                let _ = AllowSetForegroundWindow(c.child.id());
                let _ = EnumWindows(Some(focus_child), LPARAM(c.child.id() as isize));
            }
        }
        if UI.with(|v| v.borrow().visible) && inputs.is_none() && restart.is_none() && stopping.is_none() {
            inputs = Some(Input::new());
        }
        if let Some(input) = inputs.as_ref() {
            while let Some(event) = input.queue.pop() {
                if let input::Kind::ControllerChanged(family) = event.kind {
                    UI.with(|v| v.borrow_mut().family = family);
                    let _ = InvalidateRect(hwnd, None, false);
                }
                if event.kind == input::Kind::Guide {
                    activate(hwnd);
                }
                if GetAncestor(GetForegroundWindow(), GA_ROOT) != hwnd {
                    continue;
                }
                let action = match event.kind {
                    input::Kind::Accept => Some(Action::Accept),
                    input::Kind::Back => Some(Action::Back),
                    input::Kind::Move(input::Direction::Up) => Some(Action::Up),
                    input::Kind::Move(input::Direction::Down) => Some(Action::Down),
                    _ => None,
                };
                if action.is_some() {
                    if let Some(action) = action {
                        push_action(action);
                    }
                }
            }
        }
        if let Ok((message,again))=system_rx.try_recv(){
            if again{if let Some(c)=current.as_ref(){c.request_close();stopping=Some((Instant::now()+Duration::from_secs(2),Some(false)));}else{restart=Some((Instant::now(),false));}}
            UI.with(|v|{let mut v=v.borrow_mut();v.busy=false;v.detail=message;v.system_confirm=None;v.selected=0;});let _=InvalidateRect(hwnd,None,false);}
        if let Some(action) = ACTION.with(|v| v.borrow_mut().pop_front()) {
            if matches!(action,Action::Close)&&console_mode {
                show(hwnd,"SISTEMA","Escolha o que deseja fazer com o console.");UI.with(|v|v.borrow_mut().system_menu=true);
            } else if matches!(action, Action::Close|Action::SystemShutdown) {
                shutting_down = true;
            } else if UI.with(|v| {let v=v.borrow();v.visible&&!v.busy}) && stopping.is_none() && restart.is_none() {
                let mut resume = false;
                let mut launch = None;
                let mut exit = false;
                let mut system_action=None;
                UI.with(|v|{let mut v=v.borrow_mut();match action{
                    Action::Up=>v.selected=v.selected.saturating_sub(1),
                    Action::Down=>v.selected=(v.selected+1).min(if v.system_confirm.is_some(){1}else if v.diagnostics||v.confirm_exit{0}else if v.system_menu{4}else if v.console_mode{3}else{4}),
                    Action::Back if v.system_confirm.is_some()=>{v.system_confirm=None;v.selected=0;},
                    Action::Back if v.system_menu=>{v.system_menu=false;v.selected=0;},
                    Action::Back=>{resume=!v.confirm_exit&&!v.diagnostics;v.confirm_exit=false;v.diagnostics=false;v.selected=0;},
                    Action::Accept if v.system_confirm.is_some()=>{if v.selected==1{system_action=v.system_confirm.take();v.busy=true;}else{v.system_confirm=None;}v.selected=0;},
                    Action::Accept if v.system_menu=>{if v.selected==3{v.system_menu=false;}else{v.system_confirm=Some(v.selected);}v.selected=0;},
                    Action::Accept if v.confirm_exit=>exit=true,
                    Action::Accept if v.diagnostics=>{
                        let path=data.join("diagnostico-recuperacao.json");
                        let report=serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"reason":v.reason,"supervisor_pid":std::process::id(),"child_pid":current.as_ref().map(|c|c.child.id()),"safe_graphics":current.as_ref().map(|c|c.safe),"renderer":"Win32 GDI recovery; main dashboard DX12","events":std::fs::read_to_string(data.join("recovery.jsonl")).unwrap_or_default()});
                        v.report=if std::fs::write(path,serde_json::to_vec_pretty(&report).unwrap_or_default()).is_ok(){"Relatório salvo em AppData / Local / Vitrine / diagnostico-recuperacao.json".into()}else{"Não foi possível salvar o relatório. Verifique o espaço em disco.".into()};
                    },
                    Action::Accept=>match v.selected{0=>launch=Some(false),1=>launch=Some(true),2=>{v.diagnostics=true;v.selected=0;},3 if !v.console_mode=>{v.confirm_exit=true;v.selected=0;},_=>{v.system_menu=true;v.selected=0;}},_=>{}
                }});
                if let Some(action)=system_action{
                    let tx=system_tx.clone();let window=hwnd.0 as usize;let simulate=test;let test_updates=updates_enabled;
                    std::thread::spawn(move||{
                        let mut again=false;
                        let message=if action==4&&(!simulate||test_updates){
                            match update_store::rollback(&update_store::root()){Ok(())=>{again=true;"Versão anterior restaurada".into()},Err(e)=>e}
                        }else if simulate{"Teste: energia e política preservadas.".into()}else if action==2{console_boot::restore().unwrap_or_else(|e|e)}else{
                            match console_power::execute(if action==0{console_model::PowerAction::Restart}else{console_model::PowerAction::Shutdown}){Ok(())=>"Pedido enviado ao Windows.".into(),Err(e)=>format!("O Windows recusou o pedido ({})",e.code())}
                        };
                        let _=tx.send((message,again));let _=PostMessageW(HWND(window as *mut _),WM_APP+45,WPARAM(0),LPARAM(0));
                    });
                }
                if resume {
                    if let Some(c) = current
                        .as_ref()
                        .filter(|c| c.ready_at.is_some() && c.last.elapsed() < heartbeat)
                    {
                        c.pause.reset();
                        hide(hwnd);
                        inputs = None;
                        let _ = AllowSetForegroundWindow(c.child.id());
                        let _ = EnumWindows(Some(focus_child), LPARAM(c.child.id() as isize));
                    }
                }
                if launch.is_some() || exit {
                    policy.manual();
                    restart = None;
                    UI.with(|v| {
                        let mut v = v.borrow_mut();
                        v.busy = true;
                        v.diagnostics = false;
                        v.confirm_exit = false;
                        v.reason = "PREPARANDO O PAINEL".into();
                    });
                    if let Some(c) = current.as_ref() {
                        c.request_close();
                        stopping = Some((Instant::now() + Duration::from_secs(2), launch));
                    } else if exit {
                        break;
                    } else if let Some(safe) = launch {
                        restart = Some((Instant::now(), safe));
                    }
                }
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        if shutting_down && stopping.is_none() {
            continue;
        }
        if let Some((at, safe)) = restart {
            if Instant::now() >= at && current.is_none() && !shutting_down {
                restart = None;
                let chosen=if updates_enabled{
                    match update_store::begin(&update_store::root(),&base){Ok(v)=>v,Err(_)=>{record(&data,"update-state-unavailable",0,None);update_store::Launch{exe:exe.clone(),slot:None,trial:false}}}
                }else{update_store::Launch{exe:exe.clone(),slot:None,trial:false}};
                // Escondida só na primeira abertura: reinícios (troca de tela, queda) voltam à vista.
                let mut argumentos = child_args.clone();
                if escondida { argumentos.push("--minimizado".into()); }
                match Running::start(&chosen.exe, &argumentos, safe, &base) {
                    Ok(mut child) => {
                        escondida = false;
                        child.update_slot=chosen.slot;child.update_trial=chosen.trial;
                        record(
                            &data,
                            if safe { "launch-safe" } else { "launch" },
                            child.child.id(),
                            None,
                        );
                        current = Some(child);
                        hide(hwnd);
                        inputs = None;
                    }
                    Err(e) => {
                        if chosen.trial&&update_store::failed(&update_store::root()).unwrap_or(false){restart=Some((Instant::now(),false));record(&data,"update-spawn-rollback",0,e.raw_os_error());}
                        show(hwnd,"ARQUIVO INDISPONÍVEL","Não foi possível iniciar o painel. Tente novamente ou repare a instalação do Matrix.");
                        record(&data, "spawn-error", 0, e.raw_os_error());
                    }
                }
            }
        }
        if ACTION.with(|v| !v.borrow().is_empty()) {
            continue;
        }
        let mut handles = [HANDLE::default(); 6];
        handles[0] = activate_event.0;
        handles[1] = recovery_event.0;
        let mut count = 2;
        if let Some(c) = current.as_ref() {
            handles[count..count + 3].copy_from_slice(&[c.handle(), c.ready.0, c.pulse.0]);
            count += 3;
        }
        if let Some(i) = inputs.as_ref() {
            handles[count] = i.queue.wake_handle();
            count += 1;
        }
        let until = |at: Instant| {
            at.saturating_duration_since(Instant::now())
                .as_millis()
                .min((INFINITE - 1) as u128) as u32
        };
        let mut timeout = restart.map_or(INFINITE, |(at, _)| until(at));
        if let Some((at, _)) = stopping {
            timeout = timeout.min(until(at));
        }
        if !UI.with(|v| v.borrow().visible) {
            if let Some(c) = current.as_ref() {
                timeout = timeout.min(until(if c.ready_at.is_some() {
                    c.last + heartbeat
                } else {
                    c.started + startup
                }));
            }
        }
        if MsgWaitForMultipleObjectsEx(
            Some(&handles[..count]),
            timeout,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        ) == WAIT_FAILED
        {
            break;
        }
    }
    if let Some(c) = current.as_ref() {
        c.pause.reset();
    }
    record(&data, "supervisor-exit", std::process::id(), None);
    drop(inputs);
    let _ = DestroyWindow(hwnd);
    Ok(())
}
