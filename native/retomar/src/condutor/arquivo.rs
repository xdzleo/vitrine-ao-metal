//! O arquivo de um jogo guardado, sem passar pelo cache do Windows.
//!
//! ELE FICA NO DISCO DEPOIS DA VOLTA. Na próxima vez só vão os blocos de 64 KB que mudaram: os de
//! conteúdo igual são achados pelo resumo, e os novos ocupam os buracos dos que saíram. Menos
//! espera, e menos desgaste do SSD.
use crate::{erro, falta, jogo::{Faixa, Paginas}, ponte::*, R};
use std::{cell::Cell, collections::HashMap, os::windows::ffi::OsStrExt, path::Path, ptr::{null, null_mut}, sync::Mutex};
use twox_hash::XxHash3_64;
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Threading::CreateEventW, IO::*}};

const MARCA: u64 = 0x5251_4D41_5458_0001;
const PAG: u64 = PG as u64;
fn acima(n: u64) -> u64 { n.next_multiple_of(PAG) }

/// Um bloco de até 64 KB do jogo: de onde veio, onde está no arquivo e o resumo do conteúdo.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Rec {
    pub onde: u64,
    pub pos: u64,
    pub h: [u64; 2],
    /// Bytes no arquivo; igual ao tamanho cru quando não compensou comprimir.
    pub ctam: u32,
    /// As páginas do bloco que estão aqui (um bit por página).
    pub tem: u16,
    /// Dessas, as que ainda valem: as outras mudaram e estão num registro mais novo.
    pub vale: u16,
    pub lote: i32,
    pub folga: u32,
}
impl Rec { pub fn cru(&self) -> usize { self.tem.count_ones() as usize * PG } }

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cabeca {
    marca: u64,
    pub pid: u64,
    pub nasceu: u64,
    n: u64,
    pos: u64,
    resumo: u64,
    pub lotes: u64,
    /// A RAM comum do jogo não mudou enquanto a placa esvaziava: dá para guardar as duas juntas.
    pub calma: u64,
}

#[derive(Clone, Copy)]
struct Lugar { pos: u64, ctam: u32, paginas: u16 }
#[derive(Default)]
struct Mapa { velhos: HashMap<[u64; 2], Lugar>, buracos: Vec<Faixa>, fim: u64 }

pub struct Arquivo { h: HANDLE, mapa: Mutex<Mapa> }
unsafe impl Send for Arquivo {}
unsafe impl Sync for Arquivo {}
impl Drop for Arquivo { fn drop(&mut self) { unsafe { CloseHandle(self.h); } } }

impl Arquivo {
    pub fn abrir(p: &Path, escreve: bool) -> R<Self> {
        let nome: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let (acesso, modo) = if escreve { (GENERIC_READ | GENERIC_WRITE, OPEN_ALWAYS) } else { (GENERIC_READ, OPEN_EXISTING) };
        let h = unsafe { CreateFileW(nome.as_ptr(), acesso, FILE_SHARE_READ, null(), modo, FILE_FLAG_NO_BUFFERING | FILE_FLAG_OVERLAPPED, null_mut()) };
        if h == INVALID_HANDLE_VALUE { return falta(erro::DISCO, format!("não abri {}: {}", p.display(), std::io::Error::last_os_error())); }
        Ok(Self { h, mapa: Mutex::new(Mapa { fim: PAG, ..Default::default() }) })
    }
    fn io(&self, grava: bool, b: *mut u8, pos: u64, n: usize) -> R<()> {
        thread_local! { static AVISO: Cell<HANDLE> = Cell::new(unsafe { CreateEventW(null(), 1, 0, null()) }); }
        for o in (0..n).step_by(T) {
            let (k, p) = ((n - o).min(T) as u32, pos + o as u64);
            unsafe {
                let mut ov: OVERLAPPED = std::mem::zeroed();
                ov.Anonymous.Anonymous.Offset = p as u32;
                ov.Anonymous.Anonymous.OffsetHigh = (p >> 32) as u32;
                ov.hEvent = AVISO.get();
                let r = if grava { WriteFile(self.h, b.add(o), k, null_mut(), &mut ov) } else { ReadFile(self.h, b.add(o), k, null_mut(), &mut ov) };
                let mut feito = 0;
                let ok = (r != 0 || GetLastError() == ERROR_IO_PENDING) && GetOverlappedResult(self.h, &ov, &mut feito, 1) != 0;
                if !ok || feito != k {
                    return falta(erro::DISCO, format!("o disco {} em {p:#x}: {}", if grava { "não gravou" } else { "não leu" }, std::io::Error::last_os_error()));
                }
            }
        }
        Ok(())
    }
    pub fn le(&self, b: &mut [u8], pos: u64) -> R<()> { self.io(false, b.as_mut_ptr(), pos, b.len()) }
    pub fn grava(&self, b: &[u8], pos: u64) -> R<()> { self.io(true, b.as_ptr().cast_mut(), pos, b.len()) }

    /// O índice do que está guardado. `None`: não há, ou não confere.
    pub fn indice(&self) -> Option<(Cabeca, Vec<Rec>)> {
        let mut tam = 0;
        if unsafe { GetFileSizeEx(self.h, &mut tam) } == 0 || tam < 2 * PG as i64 { return None; }
        let mut p = Paginas::novas(PG);
        self.le(&mut p, 0).ok()?;
        let c = unsafe { *(p.as_ptr() as *const Cabeca) };
        let n = c.n as usize * std::mem::size_of::<Rec>();
        if c.marca != MARCA || c.n == 0 || c.pos % PAG != 0 || c.n > tam as u64 || c.pos + acima(n as u64) > tam as u64 { return None; }
        let mut t = Paginas::novas(acima(n as u64) as usize);
        self.le(&mut t, c.pos).ok()?;
        if XxHash3_64::oneshot(&t[..n]) != c.resumo { return None; }
        Some((c, unsafe { std::slice::from_raw_parts(t.as_ptr() as *const Rec, c.n as usize) }.to_vec()))
    }
    /// O índice vai por último, e a cabeça depois dele: até lá, vale o de antes ou nenhum.
    pub fn grava_indice(&self, pid: u32, nasceu: u64, lotes: i32, calma: bool, r: &[Rec]) -> R<u64> {
        let pos = self.mapa.lock().unwrap().fim;
        let n = std::mem::size_of_val(r);
        let mut t = Paginas::novas(acima(n as u64).max(PAG) as usize);
        t[..n].copy_from_slice(unsafe { std::slice::from_raw_parts(r.as_ptr().cast(), n) });
        self.grava(&t, pos)?;
        self.descarrega()?;
        let c = Cabeca { marca: MARCA, pid: pid as u64, nasceu, n: r.len() as u64, pos, resumo: XxHash3_64::oneshot(&t[..n]), lotes: lotes as u64, calma: calma as u64 };
        let mut p = Paginas::novas(PG);
        unsafe { *(p.as_mut_ptr() as *mut Cabeca) = c; }
        self.grava(&p, 0)?;
        self.descarrega()?;
        Ok(pos + t.len() as u64)
    }
    fn descarrega(&self) -> R<()> {
        if unsafe { FlushFileBuffers(self.h) } == 0 { return falta(erro::DISCO, "o disco não confirmou a gravação"); }
        Ok(())
    }

    /// Aproveita o que já está no arquivo de outra vez.
    pub fn aproveita(&self, r: &[Rec]) {
        let mut u: Vec<Faixa> = r.iter().filter(|r| r.vale != 0).map(|r| Faixa { a: r.pos, n: r.ctam as u64 }).collect();
        u.sort_by_key(|f| f.a);
        let (mut fim, mut soma, mut buracos) = (PAG, 0, Vec::new());
        for x in &u {
            let (a, z) = (acima(fim), x.a & !(PAG - 1));
            if z > a && z - a >= 128 << 10 { buracos.push(Faixa { a, n: z - a }); }
            if x.fim() > fim { soma += x.fim() - fim.max(x.a); fim = x.fim(); }
        }
        // Inchou: grava tudo de novo, por cima.
        if fim > soma * 2 { return; }
        buracos.sort_by_key(|b| b.n);
        let velhos = r.iter().filter(|r| r.vale != 0).map(|r| (r.h, Lugar { pos: r.pos, ctam: r.ctam, paginas: r.tem.count_ones() as u16 })).collect();
        *self.mapa.lock().unwrap() = Mapa { velhos, buracos, fim: acima(fim) };
    }
    /// Um bloco de conteúdo igual que já está no arquivo: onde, e quantos bytes.
    pub fn igual(&self, h: [u64; 2], paginas: usize) -> Option<(u64, u32)> {
        self.mapa.lock().unwrap().velhos.get(&h).filter(|l| l.paginas as usize == paginas).map(|l| (l.pos, l.ctam))
    }
    /// Lugar para `n` bytes: num buraco, do maior para o menor, ou no fim.
    pub fn vaga(&self, n: u64) -> u64 {
        let mut m = self.mapa.lock().unwrap();
        for vez in 0..4 {
            let k = m.buracos.len();
            let Some(b) = m.buracos.last_mut() else { break };
            if b.n >= n { let p = b.a; b.a += n; b.n -= n; return p; }
            if b.n < 256 << 10 || vez == 3 { m.buracos.pop(); } else { m.buracos.swap(k - 1, k / 2); }
        }
        let p = m.fim;
        m.fim += n;
        p
    }
}
