//! A placa de vídeo do jogo, e a pressão que a faz soltar a memória dele.
//!
//! O QUE O JOGO DEIXOU DE PEDIR CONTINUA NA PLACA até alguém precisar do lugar. O condutor pede esse
//! lugar (reservas vazias), o Windows leva a memória do jogo para a RAM do PC, e ele a solta.
use crate::{erro, falta, jogo::livre, R};
use std::{ffi::c_void, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows::{core::Interface, Win32::{Foundation::LUID, Graphics::{Direct3D::D3D_FEATURE_LEVEL_11_0, Direct3D12::*, Dxgi::*}}};
use windows_sys::Win32::System::Performance::*;

/// O tamanho de cada reserva, em MB.
const PASSO: f64 = 128.0;
const NVIDIA: u32 = 0x10DE;

pub struct Placa {
    consulta: *mut c_void,
    uso: *mut c_void,
    dev: ID3D12Device,
    qual: LUID,
    reservas: Vec<ID3D12Heap>,
    /// MB que estavam vazios quando ele chegou, e os que o jogo deixou de pedir desde então.
    vazios: f64,
    saiu: f64,
}
unsafe impl Send for Placa {}

/// Os valores de um contador do Windows, por nome.
fn valores(c: *mut c_void) -> Vec<(String, i64)> {
    unsafe {
        let (mut n, mut k) = (0, 0);
        PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut n, &mut k, null_mut());
        if n == 0 { return Vec::new(); }
        let mut b = vec![0u64; n as usize / 8 + 8];
        let v = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut n, &mut k, v) != 0 { return Vec::new(); }
        std::slice::from_raw_parts(v, k as usize).iter().map(|i| {
            let mut t = 0;
            while *i.szName.add(t) != 0 { t += 1; }
            (String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, t)), i.FmtValue.Anonymous.largeValue)
        }).collect()
    }
}
/// `..._luid_0x00000000_0x0001ABCD_phys_0` → as duas metades.
fn luid(nome: &str) -> Option<LUID> {
    let mut p = nome.split("luid_").nth(1)?.split('_').map(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16));
    Some(LUID { HighPart: p.next()?.ok()? as i32, LowPart: p.next()?.ok()? })
}

/// MB vazios numa placa.
fn sobra(d: &DXGI_ADAPTER_DESC1, contador: *mut c_void, qual: LUID) -> f64 {
    let usados: i64 = valores(contador).iter().filter(|v| luid(&v.0) == Some(qual)).map(|v| v.1).sum();
    (d.DedicatedVideoMemory as i64 - usados).max(0) as f64 / 1_048_576.0
}
fn conta(q: *mut c_void, nome: &str, c: &mut *mut c_void) -> bool {
    unsafe { PdhAddEnglishCounterW(q, nome.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr(), 0, c) == 0 }
}
const TODAS: &str = "\\GPU Adapter Memory(*)\\Dedicated Usage";
/// MB vazios na placa de número `qual`, o que `Placa::qual` deu ao guardar. 0 na dúvida.
pub fn vazios(qual: u64) -> f64 {
    let qual = LUID { HighPart: (qual >> 32) as i32, LowPart: qual as u32 };
    let (mut consulta, mut toda) = (null_mut(), null_mut());
    unsafe {
        if PdhOpenQueryW(null(), 0, &mut consulta) != 0 { return 0.0; }
        let ok = conta(consulta, TODAS, &mut toda) && PdhCollectQueryData(consulta) == 0;
        let d = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).and_then(|f| f.EnumAdapterByLuid::<IDXGIAdapter1>(qual)).and_then(|a| a.GetDesc1());
        let r = match d { Ok(d) if ok => sobra(&d, toda, qual), _ => 0.0 };
        PdhCloseQuery(consulta);
        r
    }
}

impl Placa {
    pub fn qual(&self) -> u64 { (self.qual.HighPart as u32 as u64) << 32 | self.qual.LowPart as u64 }
    pub fn do_jogo(pid: u32) -> R<Self> {
        let ruim = |e: windows::core::Error| crate::Erro { codigo: erro::SEM_PLACA, texto: format!("a placa recusou: {e}") };
        let (mut consulta, mut uso, mut toda) = (null_mut(), null_mut(), null_mut());
        unsafe {
            if PdhOpenQueryW(null(), 0, &mut consulta) != 0
                || !conta(consulta, &format!("\\GPU Process Memory(pid_{pid}_*)\\Local Usage"), &mut uso) || !conta(consulta, TODAS, &mut toda) {
                return falta(erro::SEM_PLACA, "sem os contadores da placa");
            }
            PdhCollectQueryData(consulta);
            let Some(qual) = valores(uso).into_iter().max_by_key(|v| v.1).and_then(|v| luid(&v.0)) else {
                return falta(erro::SEM_PLACA, "o jogo ainda não usa a placa");
            };
            let fabrica: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(ruim)?;
            let placa: IDXGIAdapter1 = fabrica.EnumAdapterByLuid(qual).map_err(ruim)?;
            let d = placa.GetDesc1().map_err(ruim)?;
            // Só foi provado nela: nas outras, a memória pode não sair do mesmo jeito.
            if d.VendorId != NVIDIA && std::env::var_os("MATRIX_RETOMAR_TESTE").is_none() {
                return falta(erro::SEM_PLACA, "por enquanto, só nas placas NVIDIA");
            }
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(&placa, D3D_FEATURE_LEVEL_11_0, &mut dev).map_err(ruim)?;
            let Some(dev) = dev else { return falta(erro::SEM_PLACA, "a placa não abriu") };
            let mut p = Self { consulta, uso, dev, qual, reservas: Vec::new(), vazios: sobra(&d, toda, qual), saiu: 0.0 };
            while p.cabe() < p.vazios - 500.0 && livre() > 3.0 && p.reserva() {}
            Ok(p)
        }
    }
    /// O tamanho das reservas, contando mais uma.
    fn cabe(&self) -> f64 { (self.reservas.len() + 1) as f64 * PASSO }
    fn reserva(&mut self) -> bool {
        let d = D3D12_HEAP_DESC {
            SizeInBytes: (PASSO as u64) << 20,
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS | D3D12_HEAP_FLAG_CREATE_NOT_ZEROED,
        };
        let mut h: Option<ID3D12Heap> = None;
        let ok = unsafe { self.dev.CreateHeap(&d, &mut h) }.is_ok();
        self.reservas.extend(h);
        ok
    }
    /// MB do jogo que ainda moram na placa.
    pub fn do_jogo_nela(&self) -> f64 {
        unsafe { PdhCollectQueryData(self.consulta); }
        valores(self.uso).iter().map(|v| v.1).sum::<i64>() as f64 / 1_048_576.0
    }
    /// O jogo deixou de pedir mais estes MB.
    pub fn deixou(&mut self, mb: f64) { self.saiu += mb; }
    /// Ocupa o lugar até o jogo ter só `alvo` MB na placa, ou parar de sair.
    pub fn empurra(&mut self, alvo: f64, folga: f64) {
        let (alvo, ini) = (alvo.max(60.0), Instant::now());
        let (mut ultimo, mut quando) = (f64::MAX, ini);
        while ini.elapsed() < Duration::from_secs(8) {
            let d = self.do_jogo_nela();
            if d <= alvo { break; }
            let ram = livre();
            if ram < 1.5 && !self.reservas.is_empty() { eprintln!("  freio: pouca RAM, soltei as reservas"); self.solta(); break; }
            if d < ultimo - 1.0 { ultimo = d; quando = Instant::now(); }
            let teto = self.vazios + self.saiu + folga;
            if self.cabe() < teto && ram > 3.0 {
                for _ in 0..4 { if self.cabe() >= teto || !self.reserva() { break; } }
                quando = Instant::now();
            } else if quando.elapsed() > Duration::from_millis(150) { break; } else { std::thread::sleep(Duration::from_millis(2)); }
        }
        self.segura();
    }
    /// Reserva criada pode ficar só no papel: esta chamada volta quando elas estão na placa.
    fn segura(&self) {
        if self.reservas.is_empty() { return; }
        let p: Vec<Option<ID3D12Pageable>> = self.reservas.iter().map(|h| h.cast().ok()).collect();
        unsafe { let _ = self.dev.MakeResident(&p); }
    }
    pub fn solta(&mut self) { self.reservas.clear(); }
}
impl Drop for Placa { fn drop(&mut self) { unsafe { PdhCloseQuery(self.consulta); } } }

#[cfg(test)]
mod tests {
    #[test]
    fn a_placa_sai_do_nome_do_contador() {
        let l = super::luid("pid_1234_luid_0x00000001_0x0001ABCD_phys_0").unwrap();
        assert_eq!((l.HighPart, l.LowPart), (1, 0x1ABCD));
        assert!(super::luid("pid_1234").is_none());
    }
}
