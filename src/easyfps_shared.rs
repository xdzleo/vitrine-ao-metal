//! EasyFPS: o que o ajudante elevado (`vitrine_sensor.exe`) publica e a Vitrine lê.
//!
//! POR QUE UM AJUDANTE: contar os quadros de OUTRO processo sem injetar nada
//! nele só dá pelos eventos do núcleo gráfico (ETW, o que o PresentMon usa), e
//! abrir uma sessão ETW em tempo real exige administrador. A temperatura do
//! Ryzen exige um driver (PawnIO). A Vitrine continua sem privilégio nenhum; o
//! ajudante roda elevado por uma tarefa agendada instalada uma vez, com UAC.
//!
//! O CANAL É UMA MEMÓRIA COMPARTILHADA SÓ DE LEITURA para a Vitrine. O ajudante
//! escreve; ninguém de fora escreve nele (a lista de acesso só dá leitura aos
//! usuários interativos). O pior que um processo comum pode fazer é criar o
//! nome antes e mostrar números falsos na tela — nada que ganhe privilégio.
//!
//! Este arquivo entra nos dois binários (`#[path]` no ajudante), então só usa
//! `std`.

// Cada binário usa uma parte (o ajudante escreve, a Vitrine lê).
#![allow(dead_code)]

/// Nome da memória, no espaço da sessão (a Vitrine e o ajudante estão na mesma).
pub const MAPPING: &str = "Local\\VitrineEasyFPS.Dados";
/// Evento que a Vitrine sinaliza para o ajudante parar.
pub const STOP_EVENT: &str = "Local\\VitrineEasyFPS.Parar";
/// Um ajudante por sessão.
pub const INSTANCE_MUTEX: &str = "Local\\VitrineEasyFPS.Instancia";
/// A tarefa agendada que roda o ajudante elevado sem pedir UAC de novo.
pub const TASK_NAME: &str = "Vitrine\\EasyFPS";
/// Muda quando o formato abaixo muda: a Vitrine ignora um ajudante de outra versão.
pub const VERSION: u32 = 2;
pub const MAGIC: u32 = u32::from_le_bytes(*b"EFPS");
pub const MAX_PROCS: usize = 32;
/// Os canais de ventoinha do chip da placa (o NCT6701D tem 7).
pub const MAX_FANS: usize = 8;

/* AS VENTOINHAS: o pedido da Vitrine. Este é o único canal que vai da Vitrine para o
 * ajudante, e por isso o ajudante não confia nele: os mínimos (bomba e fans) e a
 * proteção de temperatura são aplicados do lado dele, não daqui. A Vitrine cria a
 * memória; o ajudante só lê. */
pub const FANS_MAPPING: &str = "Local\\VitrineEasyFPS.Ventoinhas";
pub const FANS_MAGIC: u32 = u32::from_le_bytes(*b"FANS");
/// A bomba nunca fica abaixo disto (sem fluxo, a água do water cooler ferve no bloco).
pub const PUMP_MIN: u32 = 30;
/// Os fans nunca ficam abaixo disto.
pub const FANS_MIN: u32 = 20;
/// Acima disto (Tctl do Ryzen), tudo vai a 100% até a CPU voltar a `SAFE_BACK_C`.
pub const SAFE_HOT_C: f32 = 90.0;
pub const SAFE_BACK_C: f32 = 80.0;

/// O que a Vitrine pede. `pump` e `fans`: 0 = automático da BIOS, 1..=100 = % fixo.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FanCommand {
    pub magic: u32,
    pub version: u32,
    pub seq: u32,
    pub pump: u32,
    pub fans: u32,
    pub _pad: [u32; 3],
}

pub const FANS_SIZE: usize = std::mem::size_of::<FanCommand>();

/// O pedido como o ajudante deve aplicar: os mínimos garantidos aqui também.
pub fn clamp_command(c: FanCommand) -> FanCommand {
    let lim = |v: u32, min: u32| if v == 0 { 0 } else { v.clamp(min, 100) };
    FanCommand { pump: lim(c.pump, PUMP_MIN), fans: lim(c.fans, FANS_MIN), ..c }
}

/// Sem leitura: o sensor não existe ou falhou.
pub const NONE: f32 = f32::NAN;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcFps {
    pub pid: u32,
    /// Apresentações no último segundo.
    pub fps: f32,
    /// 1% low: o FPS do percentil 99 do tempo de quadro nos últimos 5 s.
    pub low1: f32,
    /// Tempo médio de quadro no último segundo, em ms.
    pub frame_ms: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub magic: u32,
    pub version: u32,
    /// Ímpar enquanto o ajudante escreve (seqlock).
    pub seq: u32,
    pub flags: u32,
    /// `GetTickCount64` do ajudante na última escrita: dado velho é dado nenhum.
    pub tick_ms: u64,
    pub cpu_temp: f32,
    pub cpu_usage: f32,
    pub gpu_temp: f32,
    pub gpu_usage: f32,
    pub gpu_mem_used_mb: f32,
    pub gpu_mem_total_mb: f32,
    pub gpu_power_w: f32,
    pub gpu_clock_mhz: f32,
    pub proc_count: u32,
    pub _pad: u32,
    pub procs: [ProcFps; MAX_PROCS],
    /// As ventoinhas: o estado do chip (`FANS_*`), quantos canais, as RPM e o PWM de
    /// cada um (0..100 %), e quais estão em modo manual pela Vitrine (bit por canal).
    pub fan_state: u32,
    pub fan_count: u32,
    pub fan_rpm: [f32; MAX_FANS],
    pub fan_pwm: [f32; MAX_FANS],
    pub fan_manual: u32,
    /// O chip (0xD806 = NCT6701D).
    pub fan_chip: u32,
}

/// `fan_state`: ainda não tentou, funcionando, sem chip conhecido, PawnIO/módulo recusou,
/// e a proteção de temperatura ativa (tudo a 100%).
pub const FANS_UNKNOWN: u32 = 0;
pub const FANS_OK: u32 = 1;
pub const FANS_NO_CHIP: u32 = 2;
pub const FANS_NO_DRIVER: u32 = 3;
pub const FANS_SAFETY: u32 = 4;

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            magic: MAGIC, version: VERSION, seq: 0, flags: 0, tick_ms: 0,
            cpu_temp: NONE, cpu_usage: NONE, gpu_temp: NONE, gpu_usage: NONE,
            gpu_mem_used_mb: NONE, gpu_mem_total_mb: NONE, gpu_power_w: NONE, gpu_clock_mhz: NONE,
            proc_count: 0, _pad: 0, procs: [ProcFps::default(); MAX_PROCS],
            fan_state: FANS_UNKNOWN, fan_count: 0, fan_rpm: [NONE; MAX_FANS], fan_pwm: [NONE; MAX_FANS], fan_manual: 0, fan_chip: 0,
        }
    }
}

/// Os sensores que de fato responderam, em `flags`.
pub const FLAG_ETW: u32 = 1;
pub const FLAG_CPU_TEMP: u32 = 2;
pub const FLAG_GPU: u32 = 4;
pub const FLAG_FANS: u32 = 8;

pub const SIZE: usize = std::mem::size_of::<Snapshot>();

impl Snapshot {
    /// O FPS de um processo, se ele apresentou algo.
    pub fn fps_of(&self, pid: u32) -> Option<ProcFps> {
        self.procs[..(self.proc_count as usize).min(MAX_PROCS)].iter().copied().find(|p| p.pid == pid)
    }
}

/// Escrita do ajudante: seq ímpar, dados, seq par. `base` aponta para a memória mapeada.
///
/// # Safety
/// `base` precisa apontar para `SIZE` bytes graváveis, alinhados para `Snapshot`.
pub unsafe fn publish(base: *mut Snapshot, data: &Snapshot) {
    use std::sync::atomic::{fence, AtomicU32, Ordering};
    let seq = &*(std::ptr::addr_of_mut!((*base).seq) as *const AtomicU32);
    let next = seq.load(Ordering::Relaxed).wrapping_add(1) | 1;
    seq.store(next, Ordering::Relaxed);
    fence(Ordering::Release);
    let mut copy = *data;
    copy.seq = next;
    std::ptr::write_volatile(base, copy);
    fence(Ordering::Release);
    seq.store(next.wrapping_add(1), Ordering::Release);
}

/// Leitura da Vitrine: tenta algumas vezes uma cópia coerente.
///
/// # Safety
/// `base` precisa apontar para `SIZE` bytes legíveis, alinhados para `Snapshot`.
pub unsafe fn read(base: *const Snapshot) -> Option<Snapshot> {
    use std::sync::atomic::{fence, AtomicU32, Ordering};
    let seq = &*(std::ptr::addr_of!((*base).seq) as *const AtomicU32);
    for _ in 0..8 {
        let before = seq.load(Ordering::Acquire);
        if before & 1 == 1 { std::hint::spin_loop(); continue; }
        let copy = std::ptr::read_volatile(base);
        fence(Ordering::Acquire);
        if seq.load(Ordering::Relaxed) == before {
            if copy.magic != MAGIC || copy.version != VERSION { return None; }
            return Some(copy);
        }
    }
    None
}

/// O FPS do 1% mais lento a partir de tempos de quadro (ms). `None` com poucos quadros.
pub fn one_percent_low(frame_ms: &mut [f32]) -> Option<f32> {
    if frame_ms.len() < 20 { return None; }
    frame_ms.sort_by(|a, b| a.total_cmp(b));
    let index = ((frame_ms.len() as f32) * 0.99).floor() as usize;
    let slow = frame_ms[index.min(frame_ms.len() - 1)];
    (slow > 0.0).then(|| 1000.0 / slow)
}

/// Temperatura do Tctl de um Ryzen (família 17h a 1Ah) a partir do registrador
/// SMN `THM_TCON_CUR_TMP` (0x00059800): bits 31..21 em oitavos de grau, e o bit 19
/// diz que a faixa vai de -49 °C.
pub fn ryzen_tctl(raw: u32) -> f32 {
    let mut celsius = ((raw >> 21) & 0x7ff) as f32 * 0.125;
    if raw & 0x80000 != 0 { celsius -= 49.0; }
    celsius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seqlock_ida_e_volta() {
        let mut slot = Snapshot::default();
        let mut data = Snapshot::default();
        data.cpu_temp = 71.5;
        data.proc_count = 1;
        data.procs[0] = ProcFps { pid: 42, fps: 144.0, low1: 120.0, frame_ms: 6.9 };
        unsafe { publish(&mut slot, &data) };
        let back = unsafe { read(&slot) }.expect("leitura coerente");
        assert_eq!(back.cpu_temp, 71.5);
        assert_eq!(back.fps_of(42).unwrap().fps, 144.0);
        assert!(back.fps_of(7).is_none());
        assert_eq!(back.seq & 1, 0);
    }

    #[test]
    fn versao_errada_nao_e_lida() {
        let mut slot = Snapshot::default();
        let mut data = Snapshot::default();
        data.version = VERSION + 1;
        unsafe { publish(&mut slot, &data) };
        assert!(unsafe { read(&slot) }.is_none());
    }

    #[test]
    fn minimos_das_ventoinhas() {
        let c = |pump, fans| clamp_command(FanCommand { pump, fans, ..Default::default() });
        assert_eq!((c(0, 0).pump, c(0, 0).fans), (0, 0), "0 é o automático da BIOS");
        assert_eq!(c(5, 5).pump, PUMP_MIN);
        assert_eq!(c(5, 5).fans, FANS_MIN);
        assert_eq!(c(250, 250).pump, 100);
        assert_eq!(c(70, 55).fans, 55);
    }

    #[test]
    fn um_por_cento() {
        let mut frames: Vec<f32> = std::iter::repeat(10.0).take(99).chain([40.0]).collect();
        assert_eq!(one_percent_low(&mut frames), Some(25.0));
        assert_eq!(one_percent_low(&mut [10.0; 5]), None);
    }

    #[test]
    fn tctl_do_ryzen() {
        // 65,0 °C: 520 oitavos nos bits 31..21.
        assert_eq!(ryzen_tctl(520 << 21), 65.0);
        // Com o bit de faixa, desconta 49.
        assert_eq!(ryzen_tctl((520 << 21) | 0x80000), 16.0);
    }
}
