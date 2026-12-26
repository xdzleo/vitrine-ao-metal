//! A FRENTE É DO TUNGSTEN: janela de fora não rouba o foco da dashboard.
//!
//! A política de foco do laço é reativa: um atualizador, um aviso de driver ou o cliente
//! da Steam toma a frente e a Vitrine o devolve um instante depois, mas a janela já piscou
//! por cima da TV e o controle já tinha ido para ela. Com a dashboard na frente, o
//! Tungsten tranca a frente (`LockSetForegroundWindow`): o Windows recusa o
//! `SetForegroundWindow` de qualquer outro processo, e a janela nova nasce atrás.
//!
//! O QUE CONTINUA PASSANDO: o próprio Tungsten (as janelas que ele apresenta, de outro
//! processo, ele traz com a mão dele) e a pessoa.
//!
//! NUNCA CONTRA A PESSOA. Para o Windows, quem troca de janela no Alt+Tab e na tecla Windows é
//! o Explorer, outro processo: trancada, a troca dele também é recusada. O Alt destranca, mas o
//! laço trancava de novo a cada 200 ms, antes de a pessoa soltar a tecla: o Alt+Tab não saía da
//! dashboard, e o Iniciar não abria. Com teclado ou mouse em uso (`em_uso`), a frente fica livre;
//! ela só tranca com eles parados, que é quando se está no controle, e abre na própria tecla
//! (`pessoa`, chamada pela janela), sem esperar a volta do laço.
//!
//! O QUE O TUNGSTEN ABRE: o jogo, um launcher, um instalador, o navegador. Esses precisam
//! vir para a frente, e quem os abre chama `liberar` antes: a frente fica destrancada uns
//! segundos, o bastante para a janela nascer. Com o jogo aberto, a frente é do jogo e o
//! Tungsten nem pode trancar (só quem está na frente tranca).
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, LockSetForegroundWindow, ASFW_ANY, LSFW_LOCK, LSFW_UNLOCK};

/// Quanto tempo a frente fica aberta depois de o Tungsten abrir alguma coisa.
const FOLGA_MS: u64 = 15_000;

static TRANCADA: AtomicBool = AtomicBool::new(false);
static LIVRE_ATE: AtomicU64 = AtomicU64::new(0);

/// Aberta agora e pelos próximos segundos: o Tungsten vai abrir uma janela de outro
/// processo que precisa da frente.
pub fn liberar() {
    let agora = unsafe { GetTickCount64() };
    LIVRE_ATE.fetch_max(agora + FOLGA_MS, Ordering::Relaxed);
    if TRANCADA.swap(false, Ordering::Relaxed) {
        unsafe {
            let _ = LockSetForegroundWindow(LSFW_UNLOCK);
        }
    }
    // Destrancada não basta: sem licença, o Windows só deixa vir para a frente quem recebeu a última
    // entrada, e o prazo em que isso caduca pode ser de dias (há programa que o muda).
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
}

/// Quanto tempo o teclado e o mouse têm de ficar parados para a frente poder trancar.
const PARADO_MS: u64 = 2_000;

/// Uma tecla ou um botão do mouse chegou à dashboard: a frente abre já.
pub fn pessoa() {
    if TRANCADA.swap(false, Ordering::Relaxed) {
        unsafe { let _ = LockSetForegroundWindow(LSFW_UNLOCK); }
    }
}

/// A pessoa está no teclado ou no mouse? `parado`: há quanto tempo nada chega deles. `segura`: uma
/// tecla de troca apertada (o Alt+Tab aberto, escolhendo sem pressa).
fn em_uso(parado: u64, segura: bool) -> bool {
    segura || parado < PARADO_MS
}

unsafe fn agora_em_uso() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let mut ultima = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let parado = if GetLastInputInfo(&mut ultima).as_bool() { (GetTickCount64() as u32).wrapping_sub(ultima.dwTime) as u64 } else { 0 };
    em_uso(parado, [VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0))
}

/// Chamada pelo laço: `quer` é a dashboard na frente, sem jogo nem janela apresentada.
/// Tranca de novo a cada volta, porque o Windows destranca sem avisar.
pub fn manter(quer: bool) {
    let agora = unsafe { GetTickCount64() };
    if quer && agora >= LIVRE_ATE.load(Ordering::Relaxed) && !unsafe { agora_em_uso() } {
        if unsafe { LockSetForegroundWindow(LSFW_LOCK) }.is_ok() {
            TRANCADA.store(true, Ordering::Relaxed);
        }
    } else if TRANCADA.swap(false, Ordering::Relaxed) {
        unsafe {
            let _ = LockSetForegroundWindow(LSFW_UNLOCK);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn com_a_pessoa_no_teclado_a_frente_nao_tranca() {
        assert!(super::em_uso(0, false) && super::em_uso(super::PARADO_MS - 1, false), "acabou de mexer");
        assert!(super::em_uso(60_000, true), "o Alt+Tab aberto, sem pressa");
        assert!(!super::em_uso(super::PARADO_MS, false), "só o controle: tranca");
    }

    #[test]
    fn liberar_abre_uma_folga() {
        super::liberar();
        let ate = super::LIVRE_ATE.load(std::sync::atomic::Ordering::Relaxed);
        let agora = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        assert!(ate > agora && ate <= agora + super::FOLGA_MS);
        // Dentro da folga, `manter(true)` não tranca.
        super::manter(true);
        assert!(!super::TRANCADA.load(std::sync::atomic::Ordering::Relaxed));
    }
}
