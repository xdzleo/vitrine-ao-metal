//! A PESSOA SAIU DA TUNGSTEN PELO TECLADO OU PELO MOUSE: Alt+Tab, a tecla Windows, um clique
//! noutra janela.
//!
//! A guarda da frente (`main`, `foreground_changed`) existe para quem está no controle: uma janela
//! que aparece sozinha não pode deixá-lo na área de trabalho. Ela valia também contra a pessoa: a
//! troca do Alt+Tab acontecia e a Tungsten pedia a frente de volta em seguida. Medido com o vídeo
//! integrado: 8 de 8 Alt+Tab presos, e a barra do Windows escondida.
//!
//! O QUE CONTA COMO A PESSOA é o gesto de trocar, e não "houve uma tecla há pouco": quem joga ou
//! digita na busca aperta teclas o tempo todo, e o aviso que aparecesse nessa hora ficaria por cima.
//!
//! COMO FICA: é o modo livre (`mouse_controle::LIVRE`), com a barra DO WINDOWS no lugar da do
//! console (`PELO_PC`): quem saiu com o mouse quer a barra do mouse. Acaba sozinho quando a
//! Tungsten ou o jogo voltam para a frente, por onde for.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// O modo livre de agora começou pelo teclado ou pelo mouse.
static PELO_PC: AtomicBool = AtomicBool::new(false);
/// O último gesto de troca, em ms do Windows (0: nenhum).
static GESTO: AtomicU64 = AtomicU64::new(0);
/// A última janela a ganhar a frente foi a do próprio Alt+Tab.
static NA_TROCA: AtomicBool = AtomicBool::new(false);

/// Por quanto tempo um gesto explica a janela que veio para a frente.
const VALE_MS: u64 = 1_500;

pub fn pelo_pc() -> bool {
    PELO_PC.load(Ordering::Acquire) && crate::mouse_controle::LIVRE.load(Ordering::Acquire)
}

pub fn sair() {
    PELO_PC.store(true, Ordering::Release);
    crate::mouse_controle::LIVRE.store(true, Ordering::Release);
}

/// A Tungsten ou o jogo voltaram: `true` se era este o modo, que acaba aqui.
pub fn voltar() -> bool {
    let era = pelo_pc();
    PELO_PC.store(false, Ordering::Release);
    if era {
        crate::mouse_controle::LIVRE.store(false, Ordering::Release);
    }
    era
}

pub fn gesto() {
    GESTO.store(unsafe { GetTickCount64() }, Ordering::Release);
}

/// Uma tecla chegou à dashboard: o Alt e a tecla Windows são o começo de uma troca.
pub fn tecla(vk: u16) {
    if [VK_MENU, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].iter().any(|k| k.0 == vk) {
        gesto();
    }
}

/// Um clique na própria Tungsten não é saída: o "apertado desde a última pergunta" dele é gasto aqui.
pub fn clique_nosso() {
    unsafe {
        for k in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON] {
            let _ = GetAsyncKeyState(k.0 as i32);
        }
    }
}

unsafe fn classe(janela: HWND) -> String {
    let mut c = [0u16; 64];
    let n = GetClassNameW(janela, &mut c).max(0) as usize;
    String::from_utf16_lossy(&c[..n])
}

/// A janela do Alt+Tab e a do Win+Tab: a escolha ainda está em curso.
fn classe_da_troca(classe: &str) -> bool {
    matches!(classe, "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging")
}

pub unsafe fn escolhendo(janela: HWND) -> bool {
    classe_da_troca(&classe(janela))
}

/// Uma janela de outro programa ganhou a frente (o aviso do Windows). A que vem logo depois da do
/// Alt+Tab é a escolhida, por mais que a pessoa tenha demorado.
pub unsafe fn ganhou_a_frente(janela: HWND) {
    let agora = escolhendo(janela);
    if NA_TROCA.swap(agora, Ordering::AcqRel) || agora {
        gesto();
    }
}

fn decide(ha: Option<u64>, segura: bool, clicou_nela: bool) -> bool {
    segura || clicou_nela || ha.is_some_and(|ms| ms < VALE_MS)
}

/// Foi a pessoa quem trouxe `janela` para a frente?
pub unsafe fn foi_a_pessoa(janela: HWND) -> bool {
    let quando = GESTO.load(Ordering::Acquire);
    let ha = (quando != 0).then(|| GetTickCount64().saturating_sub(quando));
    let apertada = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
    // Ctrl+Esc (Iniciar) e Ctrl+Shift+Esc (Gerenciador de Tarefas) também são do Windows.
    let segura = apertada(VK_MENU) || apertada(VK_LWIN) || apertada(VK_RWIN) || (apertada(VK_CONTROL) && apertada(VK_ESCAPE));
    // Apertado agora, ou desde a última pergunta (`clique_nosso` gasta os que foram para a Tungsten).
    let apertou = [VK_LBUTTON, VK_RBUTTON].iter().fold(false, |a, k| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8001) != 0 || a);
    let mut p = POINT::default();
    let nela = GetCursorPos(&mut p).is_ok() && GetAncestor(WindowFromPoint(p), GA_ROOT) == janela;
    decide(ha, segura, apertou && nela)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_gesto_de_trocar_e_da_pessoa() {
        assert!(decide(Some(0), false, false) && decide(Some(VALE_MS - 1), false, false), "o Alt+Tab de agora");
        assert!(decide(None, true, false), "o Alt ainda apertado");
        assert!(decide(None, false, true), "clicou na janela");
        assert!(!decide(None, false, false), "apareceu sozinha");
        assert!(!decide(Some(VALE_MS), false, false), "o gesto já é velho");
    }

    #[test]
    fn a_janela_do_alt_tab_ainda_nao_e_a_escolha() {
        assert!(classe_da_troca("XamlExplorerHostIslandWindow") && classe_da_troca("ForegroundStaging"));
        assert!(!classe_da_troca("CabinetWClass") && !classe_da_troca("Shell_TrayWnd") && !classe_da_troca("Windows.UI.Core.CoreWindow"));
    }
}
