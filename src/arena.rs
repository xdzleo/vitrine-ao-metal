// Fundacao em construcao: partes desta API sao exercitadas pelos testes e
// serao consumidas pelas fases seguintes (ver docs/HYDRA-SHELL.md). O aviso de
// codigo nao usado seria ruido ate la.
#![allow(dead_code)]

//! Memória do quadro: um bloco reservado uma vez, consumido em linha reta.
//!
//! POR QUE NÃO O ALOCADOR NORMAL: pedir memória ao sistema no meio do quadro é
//! imprevisível por natureza — pode devolver na hora ou pode ir buscar página
//! nova no sistema operacional, e não há como saber qual das duas antes de
//! acontecer. Num laço com orçamento de fração de milissegundo, uma única
//! visita ao sistema estoura o quadro, e o pior caso é o que a pessoa vê.
//!
//! Aqui a conta é outra: a memória já está reservada, alocar é somar a um
//! deslocamento, e liberar é zerar esse deslocamento no fim do quadro. Não há
//! percurso de lista livre, não há fragmentação, e o custo é o mesmo todo
//! quadro — que é a propriedade que interessa.
//!
//! O preço é a disciplina: nada que viva além do quadro pode sair daqui.

use std::alloc::{alloc, dealloc, Layout};
use std::cell::Cell;
use std::ptr::NonNull;

/// Onde o quadro parou. Devolver a arena a esta marca desfaz tudo o que veio
/// depois, sem tocar em nenhum byte.
#[derive(Clone, Copy, Debug)]
pub struct Mark(usize);

pub struct Arena {
    base: NonNull<u8>,
    capacity: usize,
    offset: Cell<usize>,
    /// Maior uso já visto. É o número que diz se a reserva inicial está certa:
    /// muito abaixo da capacidade é desperdício, encostando nela é risco.
    peak: Cell<usize>,
}

impl Arena {
    /// Reserva o bloco. Uma vez, na inicialização — nunca no meio do laço.
    pub fn with_capacity(capacity: usize) -> Self {
        let layout = Layout::from_size_align(capacity, 64).expect("capacidade inválida");

        // SAFETY: `capacity` é diferente de zero e o alinhamento é potência de
        // dois, que é o contrato de `alloc`.
        let base = unsafe { alloc(layout) };
        let base = NonNull::new(base).expect("sem memória para a arena");

        Self {
            base,
            capacity,
            offset: Cell::new(0),
            peak: Cell::new(0),
        }
    }

    /// Espaço para `count` itens de `T`, sem inicializar.
    ///
    /// Devolve `None` quando não cabe, em vez de crescer o bloco: crescer
    /// significaria realocar no meio do quadro, que é exatamente o que esta
    /// estrutura existe para evitar. Quem chama trata a falta de espaço como o
    /// defeito de dimensionamento que ela é.
    pub fn alloc_uninit<T>(&self, count: usize) -> Option<&mut [T]> {
        let size = size_of::<T>() * count;
        let align = align_of::<T>();

        let start = (self.offset.get() + align - 1) & !(align - 1);
        let end = start.checked_add(size)?;

        if end > self.capacity {
            return None;
        }

        self.offset.set(end);
        if end > self.peak.get() {
            self.peak.set(end);
        }

        // SAFETY: `start..end` está dentro do bloco, alinhado para `T`, e o
        // deslocamento avançou — nenhuma outra alocação devolverá esta faixa
        // até o próximo `reset`.
        unsafe {
            let ptr = self.base.as_ptr().add(start) as *mut T;
            Some(std::slice::from_raw_parts_mut(ptr, count))
        }
    }

    /// Espaço para `count` itens, todos iguais a `value`.
    pub fn alloc_filled<T: Copy>(&self, count: usize, value: T) -> Option<&mut [T]> {
        let slice = self.alloc_uninit::<T>(count)?;
        slice.fill(value);
        Some(slice)
    }

    pub fn mark(&self) -> Mark {
        Mark(self.offset.get())
    }

    /// Devolve a arena a uma marca. O conteúdo além dela vira lixo acessível
    /// apenas por referência já emprestada — daí o `&mut self`: o verificador
    /// de empréstimos garante que ninguém segura nada daqui quando isto roda.
    pub fn rewind(&mut self, mark: Mark) {
        debug_assert!(mark.0 <= self.offset.get(), "marca de outra arena");
        self.offset.set(mark.0);
    }

    /// Fim do quadro. O custo é uma atribuição, não importa quanto foi usado.
    pub fn reset(&mut self) {
        self.offset.set(0);
    }

    pub fn used(&self) -> usize {
        self.offset.get()
    }

    pub fn peak(&self) -> usize {
        self.peak.get()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        let layout = Layout::from_size_align(self.capacity, 64).unwrap();
        // SAFETY: mesmo ponteiro e mesmo layout usados em `with_capacity`.
        unsafe { dealloc(self.base.as_ptr(), layout) }
    }
}

// A arena é dona do bloco e não compartilha o ponteiro; mandá-la para outra
// thread é seguro. `Sync` fica de fora de propósito: `Cell` não é sincronizado,
// e duas threads alocando ao mesmo tempo é justamente o que não pode acontecer.
unsafe impl Send for Arena {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aloca_em_linha_e_respeita_alinhamento() {
        let arena = Arena::with_capacity(1024);

        let a = arena.alloc_filled::<u8>(3, 7).unwrap();
        let b = arena.alloc_filled::<u64>(2, 9).unwrap();

        assert_eq!(a, &[7, 7, 7]);
        assert_eq!(b, &[9, 9]);
        assert_eq!(b.as_ptr() as usize % align_of::<u64>(), 0);
    }

    #[test]
    fn recusa_em_vez_de_crescer() {
        let arena = Arena::with_capacity(64);
        assert!(arena.alloc_uninit::<u8>(65).is_none());
        assert!(arena.alloc_uninit::<u8>(64).is_some());
    }

    #[test]
    fn reset_devolve_o_espaco_inteiro() {
        let mut arena = Arena::with_capacity(256);
        arena.alloc_filled::<u32>(10, 0).unwrap();
        assert!(arena.used() > 0);

        let peak = arena.peak();
        arena.reset();

        assert_eq!(arena.used(), 0);
        assert_eq!(arena.peak(), peak, "o pico sobrevive ao reset");
        assert!(arena.alloc_uninit::<u32>(10).is_some());
    }

    #[test]
    fn rewind_desfaz_ate_a_marca() {
        let mut arena = Arena::with_capacity(256);
        arena.alloc_filled::<u32>(4, 1).unwrap();

        let mark = arena.mark();
        arena.alloc_filled::<u32>(4, 2).unwrap();
        let after = arena.used();

        arena.rewind(mark);
        assert!(arena.used() < after);
        assert_eq!(arena.used(), mark.0 as usize);
    }
}
