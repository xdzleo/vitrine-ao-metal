//! UM AVISO DO WINDOWS POR CIMA DA TELA TEM SAÍDA PELO CONTROLE.
//!
//! "We can't open this 'ms-gamebar' link", um erro de programa, um pedido de escolher
//! aplicativo: são janelas que o Windows põe por cima de tudo, pequenas, com um botão
//! que só o mouse alcança. Quem está no sofá com o controle ficava olhando para elas.
//!
//! Duas frentes:
//!
//! 1. A REDE GERAL (`por_cima`): a cada volta do laço, as janelas que estão por cima da
//!    dashboard na ordem do Windows são olhadas. O que for um aviso (ver `eh_aviso`)
//!    ganha a legenda "LB + RB Fechar aviso" na tela, e o LB+RB o fecha (`fechar`).
//! 2. O AVISO DO GAME BAR NA ORIGEM (`calar_gamebar`): com o Game Bar desinstalado, o
//!    botão Xbox faz o Windows abrir um link `ms-gamebar:` que ninguém atende, e sai
//!    aquele aviso a cada toque. O botão é do menu do Tungsten; o link ganha um
//!    destino que não faz nada, e o Windows para de perguntar.

use std::os::windows::process::CommandExt;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::WindowsAndMessaging::*;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Um aviso por cima da tela.
#[derive(Clone, Debug, PartialEq)]
pub struct Aviso {
    pub hwnd: isize,
    pub pid: u32,
    /// O nome do programa, em minúsculas ("openwith.exe").
    pub exe: String,
    pub titulo: String,
}

/// O que a janela é, para decidir se é um aviso. Separado da leitura para testar.
#[derive(Clone, Debug, Default)]
pub struct Janela {
    pub classe: String,
    pub exe: String,
    pub ex: u32,
    /// Largura e altura, e as da tela onde está.
    pub tamanho: (i32, i32),
    pub tela: (i32, i32),
}

/// Os programas do Windows que só existem para mostrar um aviso.
const DO_WINDOWS: [&str; 6] = ["openwith.exe", "werfault.exe", "wermgr.exe", "pickerhost.exe", "rundll32.exe", "systemsettingsadminflows.exe"];

/// A janela é um aviso que merece a saída pelo controle?
///
/// NÃO É "QUALQUER JANELA POR CIMA": com duas telas a pessoa abre o navegador por cima
/// da dashboard, e o LB+RB não pode fechar o navegador dela. Aviso é o que o Windows (ou
/// um programa) põe ACIMA de tudo e pede resposta: uma janela "sempre no topo" que
/// aceita foco, uma caixa de diálogo clássica (`#32770`) ou a janela de um dos programas
/// de aviso do próprio Windows. Ficam de fora o que não se fecha nem atrapalha: a barra
/// de tarefas, as camadas que não recebem clique (o OSD da placa, o overlay da Steam),
/// as dicas e os balões, o que cobre a tela inteira (um jogo) e o que é minúsculo.
pub fn eh_aviso(j: &Janela) -> bool {
    let tem = |bit: WINDOW_EX_STYLE| j.ex & bit.0 != 0;
    if tem(WS_EX_TOOLWINDOW) || tem(WS_EX_NOACTIVATE) || tem(WS_EX_TRANSPARENT) {
        return false;
    }
    const DA_CASCA: [&str; 9] = [
        "Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "tooltips_class32", "#32768",
        "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland", "ForegroundStaging",
    ];
    if DA_CASCA.contains(&j.classe.as_str()) {
        return false;
    }
    let (w, h) = j.tamanho;
    if w < 200 || h < 90 || (w >= j.tela.0 && h >= j.tela.1) {
        return false;
    }
    tem(WS_EX_TOPMOST) || j.classe == "#32770" || DO_WINDOWS.contains(&j.exe.as_str())
}

unsafe fn classe_de(hwnd: HWND) -> String {
    let mut nome = [0u16; 96];
    let n = GetClassNameW(hwnd, &mut nome).max(0) as usize;
    String::from_utf16_lossy(&nome[..n])
}

unsafe fn titulo_de(hwnd: HWND) -> String {
    let mut texto = [0u16; 160];
    let n = GetWindowTextW(hwnd, &mut texto).max(0) as usize;
    String::from_utf16_lossy(&texto[..n]).trim().to_string()
}

pub(crate) unsafe fn exe_de(pid: u32) -> String {
    use windows::Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    let Ok(processo) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut caminho = [0u16; 520];
    let mut n = caminho.len() as u32;
    let ok = QueryFullProcessImageNameW(processo, PROCESS_NAME_WIN32, windows::core::PWSTR(caminho.as_mut_ptr()), &mut n).is_ok();
    let _ = CloseHandle(processo);
    if !ok {
        return String::new();
    }
    let inteiro = String::from_utf16_lossy(&caminho[..n as usize]);
    inteiro.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase()
}

/// O aviso que está por cima da dashboard, se há um. `fora`: janelas que não contam (o
/// jogo, a janela que o assistente está apresentando).
///
/// A ordem das janelas é lida de baixo para cima, a partir da dashboard: o que vem
/// antes dela na lista do Windows está por cima. O limite é para a ordem que muda no
/// meio da leitura não prender o laço.
pub unsafe fn por_cima(dashboard: HWND, fora: &[HWND]) -> Option<Aviso> {
    let nosso = GetCurrentProcessId();
    let tela = crate::monitors::rect_of(crate::monitors::of_window(dashboard))?;
    let mut achado = None;
    let mut atual = dashboard;
    for _ in 0..1024 {
        let Ok(acima) = GetWindow(atual, GW_HWNDPREV) else { break };
        if acima.0.is_null() {
            break;
        }
        atual = acima;
        if fora.contains(&acima) || !IsWindowVisible(acima).as_bool() || IsIconic(acima).as_bool() {
            continue;
        }
        let mut encoberta = 0u32;
        if DwmGetWindowAttribute(acima, DWMWA_CLOAKED, &mut encoberta as *mut _ as *mut _, 4).is_ok() && encoberta != 0 {
            continue;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(acima, Some(&mut pid));
        if pid == 0 || pid == nosso {
            continue;
        }
        let mut r = RECT::default();
        if GetWindowRect(acima, &mut r).is_err() {
            continue;
        }
        // Só o que está nesta tela: o meio da janela dentro dela.
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        if cx < tela.left || cx >= tela.right || cy < tela.top || cy >= tela.bottom {
            continue;
        }
        let exe = exe_de(pid);
        let janela = Janela {
            classe: classe_de(acima),
            exe: exe.clone(),
            ex: GetWindowLongPtrW(acima, GWL_EXSTYLE) as u32,
            tamanho: (r.right - r.left, r.bottom - r.top),
            tela: (tela.right - tela.left, tela.bottom - tela.top),
        };
        if eh_aviso(&janela) {
            // O de cima de todos é o que a pessoa vê: a leitura continua até o topo.
            achado = Some(Aviso { hwnd: acima.0 as isize, pid, exe, titulo: titulo_de(acima) });
        }
    }
    achado
}

impl Aviso {
    /// O nome que a legenda mostra: o título da janela, ou o programa.
    pub fn rotulo(&self) -> String {
        if !self.titulo.is_empty() {
            self.titulo.clone()
        } else if !self.exe.is_empty() {
            self.exe.trim_end_matches(".exe").to_string()
        } else {
            "aviso do Windows".to_string()
        }
    }
}

/// Fecha o aviso. `insistir`: o primeiro pedido não fechou (a janela ignorou), e a
/// pessoa apertou de novo. Aí o programa de aviso do Windows é encerrado, e a janela
/// de qualquer outro programa é minimizada — encerrar o programa de alguém por causa
/// de uma janela teimosa perderia o que estivesse aberto nele.
pub unsafe fn fechar(aviso: &Aviso, insistir: bool) {
    let janela = HWND(aviso.hwnd as *mut _);
    if !IsWindow(janela).as_bool() {
        return;
    }
    if !insistir {
        let _ = PostMessageW(janela, WM_CLOSE, WPARAM(0), LPARAM(0));
        return;
    }
    if DO_WINDOWS.contains(&aviso.exe.as_str()) {
        if let Ok(processo) = OpenProcess(PROCESS_TERMINATE, false, aviso.pid) {
            let _ = TerminateProcess(processo, 1);
            let _ = CloseHandle(processo);
        }
    } else {
        let _ = PostMessageW(janela, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
        let _ = ShowWindowAsync(janela, SW_MINIMIZE);
    }
}

/// O link `ms-gamebar:` (e o `ms-gamingoverlay:`) ganha um destino que não faz nada,
/// se ninguém o atende; e o botão Xbox deixa de chamar o Game Bar.
///
/// SÓ QUANDO NÃO HÁ QUEM ATENDA: com o Game Bar instalado o link é dele e nada é
/// tocado. O destino é o `systray.exe` do Windows, que abre e sai sem janela — o
/// conserto de sempre para este aviso. Vale para este usuário (HKCU) e se desfaz
/// apagando as duas chaves em `Software\Classes`.
pub fn calar_gamebar() {
    let reg = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(CREATE_NO_WINDOW).output().is_ok_and(|s| s.status.success());
    let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let comando = format!("\"{sistema}\\System32\\systray.exe\"");
    let mut mudou = false;
    for link in ["ms-gamebar", "ms-gamingoverlay"] {
        if reg(&["query", &format!("HKCR\\{link}")]) {
            continue;
        }
        let chave = format!("HKCU\\Software\\Classes\\{link}");
        mudou |= reg(&["add", &chave, "/ve", "/d", &format!("URL:{link}"), "/f"])
            && reg(&["add", &chave, "/v", "URL Protocol", "/d", "", "/f"])
            && reg(&["add", &chave, "/v", "NoOpenWith", "/d", "", "/f"])
            && reg(&["add", &format!("{chave}\\shell\\open\\command"), "/ve", "/d", &comando, "/f"]);
    }
    // O botão Xbox é do menu do Tungsten: o Windows não o usa para abrir o Game Bar.
    // Só junto com o conserto acima (com o Game Bar instalado, a escolha é da pessoa).
    if mudou {
        let _ = reg(&["add", "HKCU\\Software\\Microsoft\\GameBar", "/v", "UseNexusForGameBarEnabled", "/t", "REG_DWORD", "/d", "0", "/f"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(classe: &str, exe: &str, ex: u32, tamanho: (i32, i32)) -> Janela {
        Janela { classe: classe.into(), exe: exe.into(), ex, tamanho, tela: (2560, 1440) }
    }

    #[test]
    fn so_o_que_pede_resposta_e_aviso() {
        let topo = WS_EX_TOPMOST.0;
        // O aviso do link sem aplicativo, do programa de avisos do Windows.
        assert!(eh_aviso(&j("Shell_Flyout", "openwith.exe", 0, (600, 230))));
        // Uma caixa de diálogo clássica de qualquer programa, e um erro "sempre no topo".
        assert!(eh_aviso(&j("#32770", "jogo.exe", 0, (420, 180))));
        assert!(eh_aviso(&j("QualquerClasse", "instalador.exe", topo, (500, 300))));
        // O navegador da pessoa por cima da dashboard não é aviso: o LB+RB não o fecha.
        assert!(!eh_aviso(&j("MozillaWindowClass", "firefox.exe", 0, (1600, 900))));
        // A barra de tarefas, o OSD da placa (não recebe clique), uma dica e um balão.
        assert!(!eh_aviso(&j("Shell_TrayWnd", "explorer.exe", topo, (2560, 48))));
        assert!(!eh_aviso(&j("NVOverlay", "nvcontainer.exe", topo | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0, (800, 600))));
        assert!(!eh_aviso(&j("tooltips_class32", "explorer.exe", topo, (300, 100))));
        assert!(!eh_aviso(&j("Balao", "x.exe", topo | WS_EX_TOOLWINDOW.0, (300, 100))));
        // Um jogo em tela cheia "sempre no topo", e uma janela minúscula.
        assert!(!eh_aviso(&j("UnrealWindow", "jogo.exe", topo, (2560, 1440))));
        assert!(!eh_aviso(&j("#32770", "x.exe", 0, (120, 40))));
    }

    #[test]
    fn a_legenda_tem_sempre_um_nome() {
        let a = |titulo: &str, exe: &str| Aviso { hwnd: 1, pid: 1, exe: exe.into(), titulo: titulo.into() };
        assert_eq!(a("Pick an app", "openwith.exe").rotulo(), "Pick an app");
        assert_eq!(a("", "openwith.exe").rotulo(), "openwith");
        assert_eq!(a("", "").rotulo(), "aviso do Windows");
    }
}
