//! As ventoinhas no menu rápido: a bomba do water cooler e os fans, cada grupo no
//! automático da BIOS ou num % fixo.
//!
//! QUEM MEXE NO CHIP É O AJUDANTE ELEVADO (`vitrine_sensor.exe`, o mesmo do EasyFPS),
//! pelo PawnIO; o driver do chip está em `fan_nct.rs`. A Vitrine só diz o que quer,
//! numa memória compartilhada que ela cria e o ajudante lê (`easyfps_shared::FanCommand`),
//! e lê de volta as RPM e o % de cada canal na leitura de sempre do EasyFPS.
//!
//! A ESCOLHA SOBREVIVE A FECHAR O TUNGSTEN (`ventoinhas.txt` ao lado das preferências),
//! mas as ventoinhas não ficam presas nela: ao fechar, o ajudante devolve tudo ao
//! automático da BIOS; ao abrir de novo, a escolha volta.

use crate::easyfps_shared as shared;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;

/// O passo dos lados do direcional.
pub const STEP: i32 = crate::console_model::FAN_STEP;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// 0 = automático da BIOS; senão, % fixo (já com o mínimo).
    pub pump: u32,
    pub fans: u32,
}

impl Choice {
    pub fn active(&self) -> bool { self.pump != 0 || self.fans != 0 }

    /// Os lados mudam de 5 em 5. Abaixo do mínimo, vai para o automático; do automático
    /// para a direita, começa no mínimo.
    pub fn adjust(value: u32, delta: i32, min: u32) -> u32 {
        if delta == 0 { return value; }
        if value == 0 { return if delta > 0 { min } else { 0 }; }
        let next = value as i32 + delta;
        if next < min as i32 { 0 } else { (next as u32).min(100) }
    }

    /// O A: do automático para um valor de partida; de um valor, de volta ao automático.
    pub fn toggle(value: u32, start: u32) -> u32 {
        if value == 0 { start } else { 0 }
    }
}

fn file() -> std::path::PathBuf {
    crate::settings::path().with_file_name("ventoinhas.txt")
}

pub fn load() -> Choice {
    let mut c = Choice::default();
    let Ok(text) = std::fs::read_to_string(file()) else { return c };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v: u32 = v.trim().parse().unwrap_or(0);
        match k.trim() {
            "bomba" => c.pump = v,
            "fans" => c.fans = v,
            _ => {}
        }
    }
    let c = shared::clamp_command(shared::FanCommand { pump: c.pump, fans: c.fans, ..Default::default() });
    Choice { pump: c.pump, fans: c.fans }
}

pub fn save(c: Choice) {
    let path = file();
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    let tmp = path.with_extension("parcial");
    let text = format!("# Ventoinhas do Tungsten. 0 = automatico da BIOS; senao, % fixo.\nbomba={}\nfans={}\n", c.pump, c.fans);
    if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, &path); }
}

/// O pedido publicado para o ajudante.
pub struct Fans {
    pub choice: Choice,
    view: Option<(HANDLE, *mut shared::FanCommand)>,
    seq: u32,
}

impl Drop for Fans {
    fn drop(&mut self) {
        if let Some((handle, view)) = self.view.take() {
            unsafe {
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: view.cast() });
                let _ = CloseHandle(handle);
            }
        }
    }
}

impl Fans {
    pub fn new(choice: Choice) -> Self {
        let mut me = Self { choice, view: None, seq: 0 };
        me.publish();
        me
    }

    /// Escreve o pedido na memória (criada na primeira vez; ela vive enquanto a Vitrine vive).
    pub fn publish(&mut self) {
        unsafe {
            if self.view.is_none() {
                let Ok(handle) = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, shared::FANS_SIZE as u32, &HSTRING::from(shared::FANS_MAPPING)) else { return };
                let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, shared::FANS_SIZE);
                if view.Value.is_null() { let _ = CloseHandle(handle); return; }
                self.view = Some((handle, view.Value as *mut shared::FanCommand));
            }
            let Some((_, view)) = self.view else { return };
            self.seq = self.seq.wrapping_add(1);
            std::ptr::write_volatile(view, shared::FanCommand {
                magic: shared::FANS_MAGIC, version: shared::VERSION, seq: self.seq,
                pump: self.choice.pump, fans: self.choice.fans, _pad: [0; 3],
            });
        }
    }

    pub fn set(&mut self, choice: Choice) {
        let c = shared::clamp_command(shared::FanCommand { pump: choice.pump, fans: choice.fans, ..Default::default() });
        let choice = Choice { pump: c.pump, fans: c.fans };
        if choice == self.choice { return; }
        self.choice = choice;
        save(choice);
        self.publish();
    }
}

/// O FanControl (ou outro programa que mande nas ventoinhas) está aberto: os dois
/// escreveriam no mesmo chip, e quem escreveu por último ganha.
pub fn rival_open() -> Option<&'static str> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    const RIVAIS: [(&str, &str); 4] = [("fancontrol.exe", "FanControl"), ("librehardwaremonitor.exe", "LibreHardwareMonitor"), ("armourycrate.service.exe", ""), ("speedfan.exe", "SpeedFan")];
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return None };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = None;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more && found.is_none() {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
            found = RIVAIS.iter().find(|(exe, label)| *exe == name && !label.is_empty()).map(|(_, label)| *label);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

/// O que a página mostra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub chip: String,
    /// Uma linha por canal: nome, RPM, %, se é bomba e se está em manual pela Vitrine.
    pub channels: Vec<(String, String, String, bool, bool)>,
    /// O aviso de cima (ajudante, chip, rival, proteção); vazio quando está tudo certo.
    pub note: String,
    pub ok: bool,
}

pub fn view(s: Option<&shared::Snapshot>, helper_status: &str, rival: Option<&str>) -> View {
    let mut v = View::default();
    let Some(s) = s.filter(|s| s.flags & shared::FLAG_FANS != 0 || s.fan_state != shared::FANS_UNKNOWN) else {
        v.note = if helper_status.is_empty() || helper_status == "Desligado" {
            "Escolha um valor para ligar o controle (o Windows pede permissão na primeira vez).".into()
        } else {
            format!("Ajudante: {helper_status}")
        };
        return v;
    };
    v.chip = match s.fan_chip as u16 {
        crate::fan_nct::NCT6701D => "Nuvoton NCT6701D".into(),
        crate::fan_nct::NCT6799D => "Nuvoton NCT6799D".into(),
        _ => String::new(),
    };
    for ch in 0..(s.fan_count as usize).min(shared::MAX_FANS) {
        let rpm = s.fan_rpm[ch];
        let pwm = s.fan_pwm[ch];
        v.channels.push((
            crate::fan_nct::CHANNEL_NAMES.get(ch).copied().unwrap_or("Canal").to_string(),
            if rpm.is_finite() { format!("{rpm:.0} RPM") } else { "—".into() },
            if pwm.is_finite() { format!("{pwm:.0}%") } else { "—".into() },
            crate::fan_nct::is_pump(ch),
            s.fan_manual & (1 << ch) != 0,
        ));
    }
    v.ok = s.fan_state == shared::FANS_OK;
    v.note = match s.fan_state {
        shared::FANS_NO_DRIVER => "O PawnIO não deixou o ajudante falar com a placa.".into(),
        shared::FANS_NO_CHIP => "O chip de ventoinhas desta placa não é um que o Tungsten conhece.".into(),
        shared::FANS_SAFETY => format!("CPU acima de {:.0} °C: tudo a 100% até ela voltar a {:.0} °C.", shared::SAFE_HOT_C, shared::SAFE_BACK_C),
        _ => match rival {
            Some(r) => format!("O {r} está aberto e manda nas mesmas ventoinhas: feche-o, senão os dois brigam."),
            None => String::new(),
        },
    };
    v
}

/// O valor como a página escreve.
pub fn label(value: u32) -> String {
    if value == 0 { "Automático (BIOS)".into() } else { format!("{value}%") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lados_e_a() {
        assert_eq!(Choice::adjust(0, STEP, shared::PUMP_MIN), shared::PUMP_MIN, "do automático, começa no mínimo");
        assert_eq!(Choice::adjust(shared::PUMP_MIN, -STEP, shared::PUMP_MIN), 0, "abaixo do mínimo, automático");
        assert_eq!(Choice::adjust(0, -STEP, shared::PUMP_MIN), 0);
        assert_eq!(Choice::adjust(98, STEP, shared::FANS_MIN), 100);
        assert_eq!(Choice::adjust(50, STEP, shared::FANS_MIN), 55);
        assert_eq!(Choice::toggle(0, 70), 70);
        assert_eq!(Choice::toggle(55, 70), 0);
    }

    #[test]
    fn pagina_com_o_chip() {
        let mut s = shared::Snapshot::default();
        s.flags = shared::FLAG_FANS;
        s.fan_state = shared::FANS_OK;
        s.fan_chip = crate::fan_nct::NCT6701D as u32;
        s.fan_count = 7;
        s.fan_rpm[6] = 2810.4;
        s.fan_pwm[6] = 70.2;
        s.fan_manual = 1 << 6;
        let v = view(Some(&s), "Ligado", Some("FanControl"));
        assert_eq!(v.chip, "Nuvoton NCT6701D");
        assert_eq!(v.channels.len(), 7);
        assert_eq!(v.channels[6], ("AIO Pump".into(), "2810 RPM".into(), "70%".into(), true, true));
        assert!(v.note.contains("FanControl"));
        assert_eq!(label(0), "Automático (BIOS)");
    }
}
