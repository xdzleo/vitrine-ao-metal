//! Janela de interface ou tela de jogo? Sem perfil por jogo.
//!
//! O PROBLEMA: muitos jogos abrem antes (ou depois) uma janela de launcher —
//! Batman: Arkham (WinForms), configuradores em MFC, diálogos de resolução —
//! e cada uma precisava de um perfil escrito à mão. Sem perfil, a janela era
//! tratada como o próprio jogo: a Vitrine dava a partida como iniciada, o
//! controle não chegava ao launcher e o LB+RB não tinha o que fechar.
//!
//! O CRITÉRIO É COMO A JANELA É FEITA, não como o jogo se chama. Um jogo se
//! desenha numa superfície só (Unreal, Unity, XNA, SDL: nenhuma janela-filha
//! de controle). Um launcher é feito de controles do sistema ou de um
//! framework de aplicativo. O que conta como interface:
//! - diálogo do Windows (`#32770`);
//! - WinForms com janelas-filhas (XNA também é WinForms, mas sem filhas);
//! - qualquer janela com controles interativos de verdade (botão, caixa de
//!   texto, lista, abas…) — `Static` e barra de progresso não contam, que é o
//!   que uma tela de abertura tem;
//! - WPF e Qt, que são frameworks de aplicativo;
//! - Chromium/Electron SÓ com "launcher" no nome do executável: jogos de RPG
//!   Maker (NW.js) e alguns jogos Electron usam a mesma classe de janela, e
//!   errar para o lado deles transformaria o controle em mouse dentro do jogo.
//!
//! E NADA QUE COBRE A TELA É LAUNCHER: em tela cheia é jogo (ou um app que a
//! pessoa quis em tela cheia), qualquer que seja a classe.

use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Controles que só existem em interface: alguém clica, digita ou escolhe.
const CONTROLS: [&str; 12] = [
    "button", "edit", "combobox", "comboboxex32", "listbox", "syslistview32",
    "systreeview32", "msctls_trackbar32", "msctls_updown32", "systabcontrol32", "syslink", "scrollbar",
];

fn interactive_control(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    CONTROLS.contains(&class.as_str())
        || class.starts_with("richedit")
        || class.starts_with("windowsforms10.button")
        || class.starts_with("windowsforms10.edit")
        || class.starts_with("windowsforms10.combobox")
        || class.starts_with("windowsforms10.listbox")
}

fn exe_stem(exe: &str) -> String {
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_ascii_lowercase()
}

/// A decisão, sem Win32: classe da janela, executável, se cobre o monitor e as
/// classes das janelas-filhas visíveis.
pub fn classify(class: &str, exe: &str, covers_monitor: bool, children: &[String]) -> bool {
    if covers_monitor { return false; }
    if class == "#32770" { return true; }
    if class.starts_with("WindowsForms10.") && !children.is_empty() { return true; }
    if children.iter().any(|c| interactive_control(c)) { return true; }
    if class.starts_with("HwndWrapper[") { return true; }
    if class.starts_with("Qt") && class.contains("QWindow") { return true; }
    if class.starts_with("Chrome_WidgetWin_") && exe_stem(exe).contains("launcher") { return true; }
    false
}

/// A janela é interface (launcher, configurador, diálogo), não a tela do jogo.
pub unsafe fn looks_like_launcher(hwnd: HWND, exe: &str) -> bool {
    let mut buffer = [0u16; 256];
    let n = GetClassNameW(hwnd, &mut buffer).max(0) as usize;
    if n == 0 { return false; }
    let class = String::from_utf16_lossy(&buffer[..n]);
    classify(&class, exe, covers_monitor(hwnd), &child_classes(hwnd))
}

unsafe fn covers_monitor(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() { return false; }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() { return false; }
    let m = info.rcMonitor;
    rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom
}

/// As classes das janelas-filhas visíveis (no máximo 64: o bastante para decidir).
unsafe fn child_classes(hwnd: HWND) -> Vec<String> {
    unsafe extern "system" fn visit(child: HWND, data: LPARAM) -> BOOL {
        let out = &mut *(data.0 as *mut Vec<String>);
        if IsWindowVisible(child).as_bool() {
            let mut buffer = [0u16; 128];
            let n = GetClassNameW(child, &mut buffer).max(0) as usize;
            if n > 0 { out.push(String::from_utf16_lossy(&buffer[..n])); }
        }
        BOOL((out.len() < 64) as i32)
    }
    let mut out = Vec::new();
    let _ = EnumChildWindows(hwnd, Some(visit), LPARAM(&mut out as *mut _ as isize));
    out
}

#[cfg(test)]
mod tests {
    use super::classify;

    fn v(items: &[&str]) -> Vec<String> { items.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn launchers_de_verdade() {
        // Batman: Arkham Asylum GOTY: WinForms com quatro painéis desenhados.
        let forms = "WindowsForms10.Window.8.app.0.297b065_r7_ad1";
        assert!(classify(forms, r"C:\Batman\Binaries\BmLauncher.exe", false, &v(&[forms, forms, forms, forms])));
        // Configurador MFC com botões.
        assert!(classify("Afx:00400000:0", r"C:\Jogo\FalloutLauncher.exe", false, &v(&["Button", "Static", "ComboBox"])));
        assert!(classify("#32770", r"C:\Jogo\setup.exe", false, &[]));
        assert!(classify("HwndWrapper[Launcher;;abc]", r"C:\Jogo\Launcher.exe", false, &[]));
        assert!(classify("Qt5152QWindowIcon", r"C:\Jogo\config.exe", false, &[]));
        assert!(classify("Chrome_WidgetWin_1", r"C:\Jogo\Paradox Launcher.exe", false, &[]));
    }

    #[test]
    fn jogos_nunca() {
        assert!(!classify("LaunchUnrealUWindowsClient", r"C:\Batman\Binaries\ShippingPC-BmGame.exe", false, &[]));
        assert!(!classify("UnityWndClass", r"C:\Jogo\Jogo.exe", false, &[]));
        // XNA/MonoGame: WinForms sem filha nenhuma.
        assert!(!classify("WindowsForms10.Window.8.app.0.33c0d9d", r"C:\Jogo\Terraria.exe", false, &[]));
        // RPG Maker MV/MZ (NW.js): Chromium, sem "launcher" no nome.
        assert!(!classify("Chrome_WidgetWin_1", r"C:\Jogo\Game.exe", false, &[]));
        // Tela de abertura com imagem e barra de progresso: não é interface.
        assert!(!classify("SplashWindow", r"C:\Jogo\Jogo.exe", false, &v(&["Static", "msctls_progress32"])));
    }

    #[test]
    fn tela_cheia_e_sempre_jogo() {
        assert!(!classify("#32770", r"C:\Jogo\Jogo.exe", true, &[]));
        assert!(!classify("HwndWrapper[Jogo;;x]", r"C:\Jogo\Jogo.exe", true, &v(&["Button"])));
    }
}
