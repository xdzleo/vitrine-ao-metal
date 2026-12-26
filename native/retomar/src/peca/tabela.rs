//! As alocações que o jogo tem na placa, para saber o que tirar e o que devolver.
//!
//! MORA NUMA MEMÓRIA PRÓPRIA, de endereço fixo e fora da foto: ela muda enquanto o jogo está
//! parado, e restaurada junto com ele voltaria ao que era antes de a placa esvaziar.
//!
//! TUDO EM TEMPO CONSTANTE. Um jogo de mundo aberto cria e apaga milhares por segundo, e isto roda
//! dentro das chamadas dele.
use std::{ptr::null_mut, sync::atomic::{AtomicU64, Ordering::Relaxed}};
use windows_sys::Win32::System::{Memory::*, Threading::*};

pub const MAX: usize = 1 << 18;
const CASAS: usize = MAX * 2;
const NADA: u32 = u32::MAX;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Al {
    pub h: u32,
    pub dev: u32,
    pub res: u32,
    /// Quantas vezes o jogo pediu para ela ficar na placa.
    pub resid: i32,
    pub lote: i32,
    /// Compartilhada, da tela ou de memória do próprio jogo: não se mexe.
    pub pular: bool,
    antes: u32,
    depois: u32,
    pub tam: u64,
}

/// Uma tabela de número para número, de endereçamento aberto e apagada sem deixar lápide.
struct Mapa(*mut [u32; 2]);
impl Mapa {
    fn casa(k: u32) -> usize { (k.wrapping_mul(0x9E37_79B1) >> 13) as usize & (CASAS - 1) }
    unsafe fn acha(&self, k: u32) -> Option<usize> {
        let mut i = Self::casa(k);
        loop {
            let c = *self.0.add(i);
            if c[0] == 0 { return None; }
            if c[0] == k { return Some(i); }
            i = (i + 1) & (CASAS - 1);
        }
    }
    unsafe fn le(&self, k: u32) -> Option<u32> { self.acha(k).map(|i| (*self.0.add(i))[1]) }
    unsafe fn poe(&self, k: u32, v: u32) {
        let mut i = Self::casa(k);
        while !matches!((*self.0.add(i))[0], c if c == 0 || c == k) { i = (i + 1) & (CASAS - 1); }
        *self.0.add(i) = [k, v];
    }
    unsafe fn tira(&self, k: u32) {
        let Some(mut buraco) = self.acha(k) else { return };
        let longe = |de: usize, ate: usize| ate.wrapping_sub(de) & (CASAS - 1);
        let mut i = buraco;
        loop {
            i = (i + 1) & (CASAS - 1);
            let c = *self.0.add(i);
            if c[0] == 0 { break; }
            // Quem ficou longe da casa dele por causa desta anda para o lugar dela.
            if longe(Self::casa(c[0]), i) >= longe(buraco, i) { *self.0.add(buraco) = c; buraco = i; }
        }
        *self.0.add(buraco) = [0, 0];
    }
}

pub struct Tabela { a: *mut Al, topo: usize, livre: u32, pub vivas: usize, por_h: Mapa, por_res: Mapa }
static mut TAB: Tabela = Tabela { a: null_mut(), topo: 0, livre: NADA, vivas: 0, por_h: Mapa(null_mut()), por_res: Mapa(null_mut()) };
static mut TRANCA: SRWLOCK = SRWLOCK { Ptr: null_mut() };
pub static ONDE: AtomicU64 = AtomicU64::new(0);
pub const TAMANHO: usize = MAX * std::mem::size_of::<Al>() + 2 * CASAS * 8;

/// A tranca da tabela. Com o jogo congelado ela fica na mão da peça, para nenhuma tarefa dele parar
/// no meio de uma mudança.
pub unsafe fn trancar() { AcquireSRWLockExclusive(&raw mut TRANCA); }
pub unsafe fn soltar() { ReleaseSRWLockExclusive(&raw mut TRANCA); }
/// Só com a tranca na mão.
#[allow(static_mut_refs)]
pub unsafe fn tab() -> &'static mut Tabela { &mut TAB }

pub unsafe fn criar() -> bool {
    let p = VirtualAlloc(null_mut(), TAMANHO, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as *mut u8;
    if p.is_null() { return false; }
    let t = tab();
    t.a = p.cast();
    t.por_h = Mapa(p.add(MAX * std::mem::size_of::<Al>()).cast());
    t.por_res = Mapa(p.add(MAX * std::mem::size_of::<Al>() + CASAS * 8).cast());
    ONDE.store(p as u64, Relaxed);
    true
}

impl Tabela {
    unsafe fn al(&self, i: u32) -> &'static mut Al { &mut *self.a.add(i as usize) }
    pub unsafe fn por_handle(&mut self, h: u32) -> Option<&'static mut Al> { self.por_h.le(h).map(|i| self.al(i)) }
    pub unsafe fn nova(&mut self, h: u32, dev: u32, res: u32, pular: bool) {
        if h == 0 { return; }
        self.apaga(h);
        let i = if self.livre != NADA {
            let i = self.livre;
            self.livre = self.al(i).depois;
            i
        } else if self.topo < MAX { self.topo += 1; self.topo as u32 - 1 } else { return };
        let depois = if res != 0 { self.por_res.le(res).unwrap_or(NADA) } else { NADA };
        if depois != NADA { self.al(depois).antes = i; }
        if res != 0 { self.por_res.poe(res, i); }
        *self.al(i) = Al { h, dev, res, resid: 0, lote: -1, pular, antes: NADA, depois, tam: 0 };
        self.por_h.poe(h, i);
        self.vivas += 1;
    }
    pub unsafe fn apaga(&mut self, h: u32) {
        let Some(i) = self.por_h.le(h) else { return };
        let v = *self.al(i);
        if v.depois != NADA { self.al(v.depois).antes = v.antes; }
        if v.antes != NADA { self.al(v.antes).depois = v.depois; }
        else if v.res != 0 && v.depois != NADA { self.por_res.poe(v.res, v.depois); }
        else if v.res != 0 { self.por_res.tira(v.res); }
        self.por_h.tira(h);
        let a = self.al(i);
        (a.h, a.depois) = (0, self.livre);
        self.livre = i;
        self.vivas -= 1;
    }
    pub unsafe fn apaga_recurso(&mut self, res: u32) {
        while let Some(i) = self.por_res.le(res) { self.apaga(self.al(i).h); }
    }
    /// As que se tira e devolve.
    pub unsafe fn minhas(&self) -> impl Iterator<Item = &'static mut Al> {
        let a = self.a;
        (0..self.topo).map(move |i| &mut *a.add(i)).filter(|a| a.h != 0 && !a.pular && a.resid > 0)
    }
}

/// Contra um mapa comum, com muito mais troca do que um jogo faz.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    #[test]
    fn a_tabela_faz_o_mesmo_que_um_mapa_comum() {
        unsafe {
            assert!(criar());
            let t = tab();
            let (mut certo, mut acaso) = (BTreeMap::<u32, u32>::new(), 12345u32);
            let mut sorte = |n: u32| { acaso ^= acaso << 13; acaso ^= acaso >> 17; acaso ^= acaso << 5; acaso % n };
            for vez in 0..300_000 {
                // Os números do Windows são assim: múltiplos de 0x40, e reaproveitados.
                let (h, res) = (0x4000_0000 + (sorte(20_000) + 1) * 0x40, sorte(3000) * 0x40);
                match sorte(10) {
                    0..=5 => { t.nova(h, 1, res, false); certo.insert(h, res); }
                    6..=8 => { t.apaga(h); certo.remove(&h); }
                    _ if res != 0 => { t.apaga_recurso(res); certo.retain(|_, r| *r != res); }
                    _ => {}
                }
                if vez % 10_000 != 0 { continue; }
                assert_eq!(t.vivas, certo.len());
                for (h, res) in &certo { assert_eq!(t.por_handle(*h).map(|a| (a.h, a.res)), Some((*h, *res))); }
                for (_, a) in certo.keys().zip(certo.keys()) { t.por_handle(*a).unwrap().resid = 1; }
                assert_eq!(t.minhas().map(|a| a.h).collect::<BTreeSet<_>>(), certo.keys().copied().collect());
            }
            for h in certo.keys().copied().collect::<Vec<_>>() { t.apaga(h); }
            assert_eq!((t.vivas, t.minhas().count()), (0, 0));
            assert!((0..CASAS).all(|i| *t.por_h.0.add(i) == [0, 0] && *t.por_res.0.add(i) == [0, 0]), "sobrou lixo nas tabelas");
        }
    }
}
