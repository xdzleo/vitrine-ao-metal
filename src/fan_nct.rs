//! As ventoinhas da placa-mãe: o chip Nuvoton NCT6701D (e o NCT6799D, da mesma família).
//!
//! PORTADO DO LIBREHARDWAREMONITOR, o motor aberto que o FanControl usa por baixo
//! (`LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Nct677X.cs` e `LpcIO.cs`,
//! MPL-2.0, Copyright (C) LibreHardwareMonitor and Contributors). O FanControl em si
//! tem código fechado; o que ele faz com este chip é o que está aqui:
//! - achar o chip no Super I/O (portas 0x2E/0x2F), ligar o dispositivo lógico do
//!   monitor de hardware (0x0B) e ler o endereço dele;
//! - ler a contagem de cada ventoinha (13 bits) e o PWM de saída de cada canal;
//! - pôr um canal em modo manual (registrador de modo = 0) e escrever o PWM, guardando
//!   antes o modo e o valor que a BIOS deixou, para devolver depois.
//!
//! O ACESSO ÀS PORTAS É PELO PAWNIO, com o módulo assinado `LpcIO` (a mesma coisa que o
//! LibreHardwareMonitor faz desde que trocou o WinRing0). Este arquivo não sabe do
//! PawnIO: recebe um `Lpc`, para poder ser testado com um chip de mentira.
//!
//! Este arquivo entra no ajudante elevado (`#[path]`), então só usa `std`.

#![allow(dead_code)]

/// O que o módulo `LpcIO` do PawnIO oferece.
pub trait Lpc {
    /// Escolhe o par de portas: 0 = 0x2E/0x2F, 1 = 0x4E/0x4F.
    fn select_slot(&mut self, slot: u8) -> bool;
    /// Lê/escreve um registrador do Super I/O (pelo par de portas escolhido).
    fn sio_in(&mut self, reg: u8) -> Option<u8>;
    fn sio_out(&mut self, reg: u8, value: u8) -> bool;
    /// Lê/escreve uma porta: o par do Super I/O ou as faixas achadas por `find_bars`.
    fn pio_in(&mut self, port: u16) -> Option<u8>;
    fn pio_out(&mut self, port: u16, value: u8) -> bool;
    /// Libera, no módulo, as faixas de portas dos dispositivos do chip.
    fn find_bars(&mut self) -> bool;
}

const REGISTER_PORT: u16 = 0x2E;
const CHIP_ID_REGISTER: u8 = 0x20;
const CHIP_REVISION_REGISTER: u8 = 0x21;
const DEVICE_SELECT_REGISTER: u8 = 0x07;
const HARDWARE_MONITOR_LDN: u8 = 0x0B;
const LOGICAL_DEVICE_ACTIVATE_REGISTER: u8 = 0x30;
const BASE_ADDRESS_REGISTER: u8 = 0x60;
const ALTERNATE_BASE_ADDRESS_REGISTER: u8 = 0x64;
const IO_SPACE_LOCK_REGISTER: u8 = 0x28;

/// O endereço do monitor de hardware: índice em +5, dado em +6, banco no registrador 0x4E.
const ADDRESS_REGISTER_OFFSET: u16 = 0x05;
const DATA_REGISTER_OFFSET: u16 = 0x06;
const BANK_SELECT_REGISTER: u8 = 0x4E;

/// Contagem de 13 bits: no máximo, a ventoinha está parada; abaixo do mínimo, é lixo.
const MAX_FAN_COUNT: u32 = 0x1FFF;
const MIN_FAN_COUNT: u32 = 0x15;

/// O modo "SmartFan IV" (bits 7..4 = 4): as curvas que a BIOS gravou. É o automático
/// quando não há o que devolver (o canal já estava em manual antes de nós).
const MODE_SMART_FAN_IV: u8 = 0x40;

pub const NCT6701D: u16 = 0xD806;
pub const NCT6799D: u16 = 0xD802;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub id: u16,
    pub fans: usize,
    count_reg: [u16; 7],
    pwm_out_reg: [u16; 7],
    pwm_command_reg: [u16; 7],
    control_mode_reg: [u16; 7],
}

impl Chip {
    /// As tabelas do `Nct677X.cs` para os dois chips da família D8.
    fn of(id: u16) -> Option<Chip> {
        let pwm_out_reg = match id {
            // NCT6799D: os dois últimos canais têm a saída junto do comando.
            NCT6799D => [0x001, 0x003, 0x011, 0x013, 0x015, 0xA09, 0xB09],
            NCT6701D => [0x001, 0x003, 0x011, 0x013, 0x015, 0x017, 0x029],
            _ => return None,
        };
        Some(Chip {
            id,
            fans: 7,
            count_reg: [0x4B0, 0x4B2, 0x4B4, 0x4B6, 0x4B8, 0x4BA, 0x4CC],
            pwm_out_reg,
            pwm_command_reg: [0x109, 0x209, 0x309, 0x809, 0x909, 0xA09, 0xB09],
            control_mode_reg: [0x102, 0x202, 0x302, 0x802, 0x902, 0xA02, 0xB02],
        })
    }

    pub fn name(&self) -> &'static str {
        match self.id { NCT6701D => "Nuvoton NCT6701D", NCT6799D => "Nuvoton NCT6799D", _ => "Nuvoton" }
    }
}

/// O que o chip tinha antes de um canal ir para manual.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Saved { mode: u8, command: u8 }

pub struct Nct<L: Lpc> {
    lpc: L,
    pub chip: Chip,
    base: u16,
    saved: [Option<Saved>; 7],
}

/// A RPM a partir dos dois bytes da contagem (`Update13BitFan`). `None`: leitura sem sentido.
pub fn rpm(high: u8, low: u8) -> Option<f32> {
    let count = ((high as u32) << 5) | (low as u32 & 0x1F);
    if count >= MAX_FAN_COUNT { return Some(0.0); }
    (count >= MIN_FAN_COUNT).then(|| 1.35e6 / count as f32)
}

/// O PWM em 0..255 a partir de uma porcentagem.
pub fn pwm_of_percent(pct: u32) -> u8 {
    ((pct.min(100) as f32) * 2.55).round() as u8
}

fn invalid_base(address: u16) -> bool {
    address < 0x100 || (address & 0xF007) != 0
}

impl<L: Lpc> Nct<L> {
    /// Acha o chip (`LpcIO.DetectWinbondFintek` para a família D8) e prepara o acesso.
    /// O chamador segura o mutex do barramento ISA.
    pub fn open(mut lpc: L) -> Result<Self, String> {
        if !lpc.select_slot(0) { return Err("o módulo LpcIO recusou a porta 0x2E".into()); }
        // Entrar no modo de configuração (Winbond/Nuvoton): 0x87 duas vezes.
        lpc.pio_out(REGISTER_PORT, 0x87);
        lpc.pio_out(REGISTER_PORT, 0x87);
        let id = lpc.sio_in(CHIP_ID_REGISTER).unwrap_or(0);
        let revision = lpc.sio_in(CHIP_REVISION_REGISTER).unwrap_or(0);
        let chip_id = ((id as u16) << 8) | revision as u16;
        let Some(chip) = Chip::of(chip_id) else {
            lpc.pio_out(REGISTER_PORT, 0xAA);
            return Err(format!("chip da placa não suportado (id {chip_id:#06X})"));
        };
        lpc.find_bars();
        lpc.sio_out(DEVICE_SELECT_REGISTER, HARDWARE_MONITOR_LDN);
        // Algumas BIOS deixam o monitor de hardware do NCT6701D desligado.
        if chip.id == NCT6701D && lpc.sio_in(LOGICAL_DEVICE_ACTIVATE_REGISTER) == Some(0) {
            lpc.sio_out(LOGICAL_DEVICE_ACTIVATE_REGISTER, 0x01);
        }
        let word = |lpc: &mut L, reg: u8| -> u16 {
            ((lpc.sio_in(reg).unwrap_or(0xFF) as u16) << 8) | lpc.sio_in(reg + 1).unwrap_or(0xFF) as u16
        };
        let mut address = word(&mut lpc, BASE_ADDRESS_REGISTER);
        std::thread::sleep(std::time::Duration::from_millis(1));
        let mut verify = word(&mut lpc, BASE_ADDRESS_REGISTER);
        // A família D8 pode mostrar o endereço no par alternativo 0x64/0x65.
        if chip.id == NCT6701D && address == verify && invalid_base(address) {
            address = word(&mut lpc, ALTERNATE_BASE_ADDRESS_REGISTER);
            std::thread::sleep(std::time::Duration::from_millis(1));
            verify = word(&mut lpc, ALTERNATE_BASE_ADDRESS_REGISTER);
        }
        // Destrava o espaço de E/S do monitor de hardware.
        if address == verify {
            if let Some(options) = lpc.sio_in(IO_SPACE_LOCK_REGISTER) {
                if options & 0x10 != 0 { lpc.sio_out(IO_SPACE_LOCK_REGISTER, options & !0x10); }
            }
        }
        lpc.pio_out(REGISTER_PORT, 0xAA);
        if address != verify { return Err("o endereço do monitor de hardware não confirmou".into()); }
        if invalid_base(address) { return Err(format!("endereço do monitor de hardware inválido ({address:#X})")); }
        // Depois de achar as faixas, o próprio módulo só libera as portas delas: o
        // endereço precisa estar numa faixa de 8 portas que ele achou.
        let me = Nct { lpc, chip, base: address, saved: [None; 7] };
        Ok(me)
    }

    fn read(&mut self, address: u16) -> Option<u8> {
        let (bank, register) = ((address >> 8) as u8, (address & 0xFF) as u8);
        let (index, data) = (self.base + ADDRESS_REGISTER_OFFSET, self.base + DATA_REGISTER_OFFSET);
        self.lpc.pio_out(index, BANK_SELECT_REGISTER);
        self.lpc.pio_out(data, bank);
        self.lpc.pio_out(index, register);
        self.lpc.pio_in(data)
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        let (bank, register) = ((address >> 8) as u8, (address & 0xFF) as u8);
        let (index, data) = (self.base + ADDRESS_REGISTER_OFFSET, self.base + DATA_REGISTER_OFFSET);
        self.lpc.pio_out(index, BANK_SELECT_REGISTER)
            && self.lpc.pio_out(data, bank)
            && self.lpc.pio_out(index, register)
            && self.lpc.pio_out(data, value)
    }

    /// A RPM de um canal (`None`: sem leitura).
    pub fn fan_rpm(&mut self, ch: usize) -> Option<f32> {
        let reg = *self.chip.count_reg.get(ch)?;
        let high = self.read(reg)?;
        let low = self.read(reg + 1)?;
        rpm(high, low)
    }

    /// O PWM de saída de um canal, em %.
    pub fn fan_pwm(&mut self, ch: usize) -> Option<f32> {
        let reg = *self.chip.pwm_out_reg.get(ch)?;
        self.read(reg).map(|v| v as f32 / 2.55)
    }

    /// O canal em modo manual com este PWM (`SetControl`). Guarda o que a BIOS tinha na
    /// primeira vez.
    pub fn set_manual(&mut self, ch: usize, pct: u32) -> bool {
        if ch >= self.chip.fans { return false; }
        let (mode_reg, command_reg) = (self.chip.control_mode_reg[ch], self.chip.pwm_command_reg[ch]);
        if self.saved[ch].is_none() {
            let (Some(mode), Some(command)) = (self.read(mode_reg), self.read(command_reg)) else { return false };
            self.saved[ch] = Some(Saved { mode, command });
        }
        self.write(mode_reg, 0) && self.write(command_reg, pwm_of_percent(pct))
    }

    /// Devolve o canal ao automático (`RestoreDefaultFanControl`). Se ele já estava em
    /// manual quando o pegamos (o FanControl, por exemplo, deixa assim), o automático é
    /// o SmartFan IV, com as curvas que a BIOS gravou.
    pub fn set_auto(&mut self, ch: usize) -> bool {
        if ch >= self.chip.fans { return false; }
        let (mode_reg, command_reg) = (self.chip.control_mode_reg[ch], self.chip.pwm_command_reg[ch]);
        match self.saved[ch].take() {
            Some(s) if s.mode & 0xF0 != 0 => self.write(mode_reg, s.mode) && self.write(command_reg, s.command),
            Some(s) => self.write(mode_reg, (s.mode & 0x0F) | MODE_SMART_FAN_IV),
            None => {
                let Some(mode) = self.read(mode_reg) else { return false };
                if mode & 0xF0 == 0 { self.write(mode_reg, (mode & 0x0F) | MODE_SMART_FAN_IV) } else { true }
            }
        }
    }

    /// Devolve o canal exatamente ao modo e ao valor que tinha (para o teste de escrita:
    /// não troca um manual de outro programa pelo automático).
    pub fn restore_exact(&mut self, ch: usize) -> bool {
        let Some(s) = self.saved.get_mut(ch).and_then(Option::take) else { return false };
        let (mode_reg, command_reg) = (self.chip.control_mode_reg[ch], self.chip.pwm_command_reg[ch]);
        self.write(mode_reg, s.mode) && self.write(command_reg, s.command)
    }

    /// Este canal está em manual por nós.
    pub fn is_ours(&self, ch: usize) -> bool {
        self.saved.get(ch).is_some_and(Option::is_some)
    }

    /// Tudo o que pusemos em manual volta ao que era (ao sair).
    pub fn restore_all(&mut self) {
        for ch in 0..self.chip.fans {
            if self.is_ours(ch) { self.set_auto(ch); }
        }
    }
}

/// Quais canais são a bomba nesta placa. No ROG Crosshair X870E Apex (e nas ASUS da
/// mesma geração com este chip), o canal 5 é o W_PUMP+ e o 6 o AIO_PUMP; os outros são
/// fans (CPU_FAN, CHA_FAN1..3 e o opcional). Os nomes são os que o FanControl mostra.
pub const PUMP_CHANNELS: [usize; 2] = [5, 6];
pub const CHANNEL_NAMES: [&str; 7] = ["Chassis Fan 1", "CPU Fan", "Chassis Fan 2", "Extra Flow Fan", "Fan opcional", "Water Pump", "AIO Pump"];

pub fn is_pump(ch: usize) -> bool {
    PUMP_CHANNELS.contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Um NCT6701D de mentira: Super I/O, bancos e registradores.
    struct Fake {
        slot: Option<u8>,
        entered: u8,
        sio: HashMap<u8, u8>,
        ldn: u8,
        bank: u8,
        index: u8,
        regs: HashMap<u16, u8>,
        base: u16,
    }

    impl Fake {
        fn new() -> Self {
            let base = 0x290u16;
            let mut sio = HashMap::new();
            sio.insert(CHIP_ID_REGISTER, 0xD8);
            sio.insert(CHIP_REVISION_REGISTER, 0x06);
            sio.insert(BASE_ADDRESS_REGISTER, (base >> 8) as u8);
            sio.insert(BASE_ADDRESS_REGISTER + 1, base as u8);
            sio.insert(LOGICAL_DEVICE_ACTIVATE_REGISTER, 0);
            sio.insert(IO_SPACE_LOCK_REGISTER, 0x10);
            let mut regs = HashMap::new();
            // Canal 1 (CPU Fan): 1350000 / 1000 = 1350 RPM → contagem 1000 = 0b11111_01000.
            regs.insert(0x4B2, (1000u32 >> 5) as u8);
            regs.insert(0x4B3, (1000u32 & 0x1F) as u8);
            for ch in 0..7 { regs.insert([0x102, 0x202, 0x302, 0x802, 0x902, 0xA02, 0xB02][ch], 0x40); }
            regs.insert(0x003, 128);
            Fake { slot: None, entered: 0, sio, ldn: 0, bank: 0, index: 0, regs, base }
        }
    }

    impl Lpc for &mut Fake {
        fn select_slot(&mut self, slot: u8) -> bool { self.slot = Some(slot); slot == 0 }
        fn sio_in(&mut self, reg: u8) -> Option<u8> {
            if reg == DEVICE_SELECT_REGISTER { return Some(self.ldn); }
            (self.entered >= 2).then(|| *self.sio.get(&reg).unwrap_or(&0xFF))
        }
        fn sio_out(&mut self, reg: u8, value: u8) -> bool {
            if reg == DEVICE_SELECT_REGISTER { self.ldn = value; } else { self.sio.insert(reg, value); }
            true
        }
        fn pio_in(&mut self, port: u16) -> Option<u8> {
            if port == self.base + DATA_REGISTER_OFFSET {
                if self.index == BANK_SELECT_REGISTER { return Some(self.bank); }
                return Some(*self.regs.get(&(((self.bank as u16) << 8) | self.index as u16)).unwrap_or(&0));
            }
            None
        }
        fn pio_out(&mut self, port: u16, value: u8) -> bool {
            if port == REGISTER_PORT { if value == 0x87 { self.entered += 1 } else if value == 0xAA { self.entered = 0 } return true; }
            if port == self.base + ADDRESS_REGISTER_OFFSET { self.index = value; return true; }
            if port == self.base + DATA_REGISTER_OFFSET {
                if self.index == BANK_SELECT_REGISTER { self.bank = value; } else { self.regs.insert(((self.bank as u16) << 8) | self.index as u16, value); }
                return true;
            }
            false
        }
        fn find_bars(&mut self) -> bool { true }
    }

    #[test]
    fn acha_o_nct6701d_e_le_as_ventoinhas() {
        let mut fake = Fake::new();
        let mut nct = Nct::open(&mut fake).expect("chip achado");
        assert_eq!(nct.chip.id, NCT6701D);
        assert_eq!(nct.fan_rpm(1).map(f32::round), Some(1350.0));
        assert_eq!(nct.fan_pwm(1).map(f32::round), Some(50.0));
        drop(nct);
        assert_eq!(fake.sio[&LOGICAL_DEVICE_ACTIVATE_REGISTER], 1, "o monitor de hardware foi ligado");
        assert_eq!(fake.sio[&IO_SPACE_LOCK_REGISTER] & 0x10, 0, "o espaço de E/S foi destravado");
        assert_eq!(fake.entered, 0, "saiu do modo de configuração");
    }

    #[test]
    fn manual_e_volta_ao_que_a_bios_tinha() {
        let mut fake = Fake::new();
        {
            let mut nct = Nct::open(&mut fake).unwrap();
            assert!(nct.set_manual(5, 70));
            assert!(nct.is_ours(5));
        }
        assert_eq!(fake.regs[&0xA02], 0, "modo manual");
        assert_eq!(fake.regs[&0xA09], 179, "70% de 255");
        let mut nct = Nct::open(&mut fake).unwrap();
        nct.set_manual(5, 70);
        nct.restore_all();
        drop(nct);
        assert_eq!(fake.regs[&0xA02], 0x40, "voltou ao SmartFan IV da BIOS");
    }

    #[test]
    fn automatico_quando_ja_estava_manual() {
        let mut fake = Fake::new();
        fake.regs.insert(0x102, 0x00);
        let mut nct = Nct::open(&mut fake).unwrap();
        nct.set_manual(0, 40);
        nct.set_auto(0);
        drop(nct);
        assert_eq!(fake.regs[&0x102], 0x40, "sem modo da BIOS para devolver, o automático é o SmartFan IV");
    }

    #[test]
    fn chip_desconhecido_sai_do_modo_de_configuracao() {
        let mut fake = Fake::new();
        fake.sio.insert(CHIP_REVISION_REGISTER, 0x99);
        assert!(Nct::open(&mut fake).is_err());
        assert_eq!(fake.entered, 0);
    }

    #[test]
    fn rpm_dos_limites() {
        assert_eq!(rpm(0xFF, 0x1F), Some(0.0), "contagem máxima: parada");
        assert_eq!(rpm(0, 3), None, "abaixo do mínimo: lixo");
        assert_eq!(pwm_of_percent(100), 255);
        assert_eq!(pwm_of_percent(0), 0);
    }
}
