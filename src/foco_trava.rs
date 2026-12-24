//! A FRENTE É DO TUNGSTEN: janela de fora não rouba o foco da dashboard.
//!
//! A política de foco do laço é reativa: um atualizador, um aviso de driver ou o cliente
//! da Steam toma a frente e a Vitrine o devolve um instante depois, mas a janela já piscou
//! por cima da TV e o controle já tinha ido para ela. Com a dashboard na frente, o
//! Tungsten tranca a frente (`LockSetForegroundWindow`): o Windows recusa o
//! `SetForegroundWindow` de qualquer outro processo, e a janela nova nasce atrás.
//!
//! O QUE CONTINUA PASSANDO: o próprio Tungsten (as janelas que ele apresenta, de outro
//! processo, ele traz com a mão dele) e a pessoa — o Windows destranca sozinho com o Alt
//! ou um clique em outra janela.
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

/// Chamada pelo laço: `quer` é a dashboard na frente, sem jogo nem janela apresentada.
/// Tranca de novo a cada volta, porque o Alt destranca sem avisar.
pub fn manter(quer: bool) {
    let agora = unsafe { GetTickCount64() };
    if quer && agora >= LIVRE_ATE.load(Ordering::Relaxed) {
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
