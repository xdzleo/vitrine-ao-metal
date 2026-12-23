//! A prioridade da Vitrine nos dois sentidos: o máximo com ela na tela, o mínimo
//! com um jogo rodando.
//!
//! NA TELA, o laço de desenho entra no MMCSS como "Games" (o escalonador o trata
//! como trabalho de mídia e não o adia por trás de tarefas comuns) e o processo
//! pede ao Windows para nunca o economizar (sem EcoQoS, sem clock reduzido).
//!
//! COM UM JOGO NA FRENTE, o contrário: o laço sai do MMCSS e o processo entra no
//! EcoQoS. A Vitrine fica aberta, mas fora do caminho do jogo, que leva a CPU
//! inteira. A thread do controle (já `TIME_CRITICAL`, ver `input.rs`) e o áudio
//! das chamadas (MMCSS em tempo real pelo cpal) não mudam.
//!
//! O QUE NÃO ENTRA, e por quê: `REALTIME_PRIORITY_CLASS` pode deixar mouse, áudio
//! e o próprio jogo sem CPU; afinidade fixa ignora a topologia (ver
//! `pin_to_performance_core`); e subir a classe do processo inteiro subiria junto
//! as extrações e downloads, que devem esperar a tela.

use std::sync::{atomic::{AtomicBool, Ordering}, Condvar, Mutex};
use windows::core::w;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, GetCurrentProcess, ProcessPowerThrottling,
    SetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// A Vitrine está na tela.
    Tela,
    /// Um jogo está rodando e a Vitrine está escondida.
    Jogo,
    /// O mesmo, com a tela sendo transmitida (o jogo remoto).
    Transmitindo,
}

/// Qual modo vale agora.
/* TRANSMITINDO, NADA DE ECONOMIA. Quem captura a tela, codifica o vídeo e lê a entrada do
 * convidado são threads deste processo: com o jogo aberto (que é quando se transmite), ele
 * inteiro ia para o clock baixo e os núcleos econômicos, e o outro lado via a imagem travar. */
pub fn modo(jogo_rodando: bool, vitrine_visivel: bool, transmitindo: bool) -> Modo {
    if !jogo_rodando || vitrine_visivel { Modo::Tela } else if transmitindo { Modo::Transmitindo } else { Modo::Jogo }
}

/* O RELÓGIO DE 1 MS. Sem este pedido, toda espera do Windows arredonda para ~15,6 ms: o lowlat
 * conta com ele (o programa dele o faz ao abrir) e a transmissão andava aos trancos, a no
 * máximo uns 60 quadros. Vale enquanto existir. */
pub struct Relogio(());
impl Relogio {
    pub fn fino() -> Self {
        unsafe { windows::Win32::Media::timeBeginPeriod(1) };
        Self(())
    }
}
impl Drop for Relogio {
    fn drop(&mut self) {
        unsafe { windows::Win32::Media::timeEndPeriod(1) };
    }
}

/// Um processo que é só a sessão remota: nunca economizado, com ou sem a janela à vista.
pub fn processo_sem_economia() {
    unsafe { economia(false) };
}

/* O PREPARO ESPERA O JOGO FECHAR. Capas, índices e listas são para a próxima vez que alguém olhar a
 * Tungsten: com um jogo na frente ninguém olha. O clock reduzido (EcoQoS) não bastava: medido com
 * o jogo aberto, o preparo de uma primeira abertura ocupava de dois a cinco núcleos, na mesma
 * prioridade do jogo. Aqui ele DORME, sem acordar para perguntar, até o jogo sair ou a pessoa ir
 * para uma tela da Tungsten. O menu rápido não conta: o jogo continua rodando atrás dele.
 * O que a pessoa pediu (download, instalação, conversa) e o que o jogo usa (conquistas) não passa
 * por aqui. */
static COM_JOGO: AtomicBool = AtomicBool::new(false);
static ACABOU: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());
static ACABOU_ASYNC: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// O jogo está à vista, na frente ou atrás do menu rápido. Chamar a cada volta: só age na mudança.
pub fn com_jogo(sim: bool) {
    if COM_JOGO.load(Ordering::Acquire) == sim { return; }
    let _g = ACABOU.0.lock().unwrap_or_else(|e| e.into_inner());
    COM_JOGO.store(sim, Ordering::Release);
    if !sim {
        ACABOU.1.notify_all();
        ACABOU_ASYNC.notify_waiters();
    }
}

/// Há um jogo à vista (ver `com_jogo`)?
pub fn jogo_a_vista() -> bool { COM_JOGO.load(Ordering::Acquire) }

/// Um passo do preparo pode seguir? Com um jogo na frente, dorme até poder. Barato: uma leitura.
pub fn ceder() {
    if !COM_JOGO.load(Ordering::Acquire) { return; }
    let mut g = ACABOU.0.lock().unwrap_or_else(|e| e.into_inner());
    while COM_JOGO.load(Ordering::Acquire) { g = ACABOU.1.wait(g).unwrap_or_else(|e| e.into_inner()); }
}

/// O mesmo, para o que roda numa linha com mais tarefas.
pub async fn ceder_async() {
    loop {
        let aviso = ACABOU_ASYNC.notified();
        tokio::pin!(aviso);
        // Inscrito antes de olhar: o aviso que vier entre uma coisa e outra não se perde.
        aviso.as_mut().enable();
        if !COM_JOGO.load(Ordering::Acquire) { return; }
        aviso.await;
    }
}

/// Esta thread é de preparo: a tela, o controle e o jogo passam na frente dela.
pub fn abaixo_da_tela() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
}

/// Desfaz `abaixo_da_tela`, numa thread que vai servir a outra coisa.
pub fn na_altura_de_sempre() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_NORMAL};
    unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL); }
}

/// Guarda o registro no MMCSS da thread do laço. Chamar só da thread do laço.
#[derive(Default)]
pub struct Prioridade {
    atual: Option<Modo>,
    mmcss: Option<HANDLE>,
}

impl Prioridade {
    /// Aplica o modo, se mudou. Barato quando não muda: uma comparação.
    pub fn aplicar(&mut self, modo: Modo) {
        if self.atual == Some(modo) {
            return;
        }
        self.atual = Some(modo);
        unsafe {
            match modo {
                Modo::Tela => {
                    economia(false);
                    if self.mmcss.is_none() {
                        let mut tarefa = 0u32;
                        self.mmcss = AvSetMmThreadCharacteristicsW(w!("Games"), &mut tarefa).ok();
                    }
                }
                Modo::Jogo | Modo::Transmitindo => {
                    if let Some(h) = self.mmcss.take() {
                        let _ = AvRevertMmThreadCharacteristics(h);
                    }
                    economia(modo == Modo::Jogo);
                }
            }
        }
    }

    /// O modo aplicado e se a thread está no MMCSS (para conferir).
    pub fn estado(&self) -> (Option<Modo>, bool) {
        (self.atual, self.mmcss.is_some())
    }
}

/// `true`: EcoQoS (o Windows pode rodar a Vitrine devagar e no núcleo mais econômico).
/// `false`: nunca economizar a Vitrine.
unsafe fn economia(ligada: bool) {
    let estado = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Fora da economia, o pedido de relógio fino vale mesmo com a janela coberta pelo jogo
        // (o Windows 11 o ignora em processo sem janela à vista).
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | if ligada { 0 } else { PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION },
        StateMask: if ligada { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    let _ = SetProcessInformation(
        GetCurrentProcess(),
        ProcessPowerThrottling,
        &estado as *const _ as *const core::ffi::c_void,
        std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
    );
}

/// Esta thread nunca é economizada, nem com o processo no EcoQoS: nele, uma espera de poucos
/// milissegundos pode virar centenas (medido na vigia do guia, em `input.rs`).
pub fn thread_sem_economia() {
    use windows::Win32::System::Threading::*;
    let estado = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    unsafe {
        let _ = SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            &estado as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_jogo_com_a_vitrine_escondida_economiza() {
        assert_eq!(modo(false, true, false), Modo::Tela);
        assert_eq!(modo(false, false, false), Modo::Tela, "sem jogo, mesmo escondida, ela não economiza");
        assert_eq!(modo(true, true, false), Modo::Tela, "o menu por cima do jogo responde no máximo");
        assert_eq!(modo(true, false, false), Modo::Jogo);
        assert_eq!(modo(true, false, true), Modo::Transmitindo, "o jogo transmitido não trava do outro lado");
        assert_eq!(modo(true, true, true), Modo::Tela);
    }

    /// Com o relógio fino, uma espera de 1 ms é de 1 a 3 ms, e não de 15,6.
    #[test]
    fn o_relogio_fino_vale_neste_processo() {
        processo_sem_economia();
        let _r = Relogio::fino();
        let mut v: Vec<f64> = (0..60).map(|_| { let a = std::time::Instant::now(); std::thread::sleep(std::time::Duration::from_millis(1)); a.elapsed().as_secs_f64() * 1000. }).collect();
        v.sort_by(f64::total_cmp);
        assert!(v[30] < 8., "a espera do meio levou {} ms", v[30]);
    }

    /// `cargo test mede_a_espera -- --ignored --nocapture`: as voltas de 4 ms do mouse do
    /// controle com o processo na economia, com e sem a thread fora dela. Com o PC folgado dá
    /// igual (4,1 ms nas duas, pior 4,6): a garantia é para o jogo usando a CPU toda.
    #[test]
    #[ignore = "mede, não confere"]
    fn mede_a_espera_na_economia() {
        use windows::Win32::System::Threading::*;
        for fora in [false, true] {
            let r = std::thread::spawn(move || unsafe {
                economia(true);
                if fora { thread_sem_economia(); }
                let t = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).unwrap();
                let mut v: Vec<f64> = (0..1000).map(|_| {
                    let a = std::time::Instant::now();
                    let vence = -40_000i64;
                    SetWaitableTimer(t, &vence, 0, None, None, false).unwrap();
                    WaitForSingleObject(t, 50);
                    a.elapsed().as_secs_f64() * 1000.
                }).collect();
                v.sort_by(f64::total_cmp);
                (v[500], v[990], v[999])
            }).join().unwrap();
            println!("fora da economia: {fora}; mediana, 99%, pior (ms): {r:?}");
        }
        unsafe { economia(false) };
    }

    /// Aplica de verdade nesta thread e confere a volta. O MMCSS precisa do serviço
    /// do Windows rodando (padrão no Windows 10/11).
    #[test]
    fn aplica_e_volta() {
        let mut p = Prioridade::default();
        p.aplicar(Modo::Tela);
        assert_eq!(p.estado(), (Some(Modo::Tela), true), "a thread entrou no MMCSS");
        p.aplicar(Modo::Jogo);
        assert_eq!(p.estado(), (Some(Modo::Jogo), false), "saiu do MMCSS com o jogo");
        p.aplicar(Modo::Jogo);
        p.aplicar(Modo::Tela);
        assert!(p.estado().1);
    }

    /// Com o jogo, o preparo dorme; sem ele, segue, nas duas formas.
    #[test]
    fn o_preparo_espera_o_jogo() {
        com_jogo(true);
        let (tx, rx) = std::sync::mpsc::channel();
        let t2 = tx.clone();
        std::thread::spawn(move || { ceder(); let _ = tx.send(1); });
        std::thread::spawn(move || { tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(ceder_async()); let _ = t2.send(2); });
        assert!(rx.recv_timeout(std::time::Duration::from_millis(150)).is_err(), "o preparo não esperou o jogo");
        com_jogo(false);
        let mut v = [0; 2].map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).expect("o preparo não voltou"));
        v.sort();
        assert_eq!(v, [1, 2]);
        ceder();
    }
}
