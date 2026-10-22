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

// Fundacao: parte desta API e exercitada pelos testes e sera consumida pelas
// fases seguintes (ver docs/PLANO.md). O aviso de codigo nao usado seria ruido
// ate la.
#![allow(dead_code)]

use std::cell::Cell;
use std::ptr::NonNull;

use windows::Win32::System::Memory::*;

/// Onde o quadro parou. Devolver a arena a esta marca desfaz tudo o que veio
/// depois, sem tocar em nenhum byte.
#[derive(Clone, Copy, Debug)]
pub struct Mark(usize);

/// Como o bloco foi conseguido. Interessa porque é a diferença entre uma
/// entrada na tabela de tradução de endereços por bloco e uma a cada 4 KB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    /// Páginas grandes de 2 MB, com o privilégio de travar memória concedido.
    LargePages,
    /// Páginas comuns de 4 KB, comprometidas de uma vez só na abertura.
    Regular,
}

impl Backing {
    pub fn label(self) -> &'static str {
        match self {
            Backing::LargePages => "paginas grandes de 2 MB",
            Backing::Regular => "paginas comuns de 4 KB",
        }
    }
}

pub struct Arena {
    base: NonNull<u8>,
    capacity: usize,
    backing: Backing,
    offset: Cell<usize>,
    /// Maior uso já visto. É o número que diz se a reserva inicial está certa:
    /// muito abaixo da capacidade é desperdício, encostando nela é risco.
    peak: Cell<usize>,
}

impl Arena {
    /// Reserva o bloco. Uma vez, na inicialização — nunca no meio do laço.
    ///
    /// DOIS CAMINHOS. O primeiro pede páginas grandes de 2 MB: cada uma cobre
    /// quinhentas vezes mais memória com UMA entrada na tabela de tradução de
    /// endereços do processador, o que importa quando o percurso é grande o
    /// bastante para essa tabela transbordar.
    ///
    /// O segundo é o que quase sempre acontece, e não é um plano B
    /// envergonhado: páginas grandes exigem o privilégio de travar memória, que
    /// nenhuma conta tem por padrão. Quem abrir o programa sem essa política
    /// concedida recebe nulo do sistema, e um programa que morre por isso está
    /// errado. O caminho comum compromete tudo de uma vez na abertura, o que já
    /// garante que nenhuma página é buscada em disco no meio do quadro.
    ///
    /// Qual dos dois valeu está em `backing()`, para a medição poder comparar
    /// em vez de supor.
    pub fn with_capacity(capacity: usize) -> Self {
        if let Some(arena) = Self::try_large_pages(capacity) {
            return arena;
        }

        // SAFETY: reservar e comprometer de uma vez; o sistema devolve nulo em
        // caso de falha, e isso é conferido logo abaixo.
        let base = unsafe {
            VirtualAlloc(
                None,
                capacity,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        };
        let base = NonNull::new(base as *mut u8).expect("sem memória para a arena");

        Self {
            base,
            capacity,
            backing: Backing::Regular,
            offset: Cell::new(0),
            peak: Cell::new(0),
        }
    }

    /// Tenta o caminho das páginas grandes. `None` quando o sistema recusa, que
    /// é o caso comum.
    fn try_large_pages(capacity: usize) -> Option<Self> {
        unsafe {
            if !enable_lock_memory_privilege() {
                return None;
            }

            // O tamanho TEM que ser múltiplo do mínimo de página grande; pedir
            // um valor qualquer falha mesmo com o privilégio concedido.
            let minimum = GetLargePageMinimum();
            if minimum == 0 {
                return None;
            }
            let rounded = capacity.div_ceil(minimum) * minimum;

            let base = VirtualAlloc(
                None,
                rounded,
                MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES,
                PAGE_READWRITE,
            );
            let base = NonNull::new(base as *mut u8)?;

            Some(Self {
                base,
                capacity: rounded,
                backing: Backing::LargePages,
                offset: Cell::new(0),
                peak: Cell::new(0),
            })
        }
    }

    pub fn backing(&self) -> Backing {
        self.backing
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
        // SAFETY: mesmo ponteiro devolvido por `VirtualAlloc`. Com `MEM_RELEASE`
        // o tamanho tem que ser zero, por exigência da API.
        unsafe {
            let _ = VirtualFree(self.base.as_ptr() as *mut _, 0, MEM_RELEASE);
        }
    }
}

/// Pede ao sistema para ligar o privilégio de travar memória neste processo.
///
/// Isto NÃO concede o privilégio: só liga um que a conta já tenha recebido pela
/// política local. Numa instalação comum ninguém tem, e a chamada falha — que é
/// o comportamento esperado e o motivo de existir o caminho alternativo.
unsafe fn enable_lock_memory_privilege() -> bool {
    use windows::Win32::Foundation::{CloseHandle, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = windows::Win32::Foundation::HANDLE::default();
    if OpenProcessToken(
        GetCurrentProcess(),
        TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
        &mut token,
    )
    .is_err()
    {
        return false;
    }

    let mut luid = LUID::default();
    let name = windows::core::w!("SeLockMemoryPrivilege");
    if LookupPrivilegeValueW(None, name, &mut luid).is_err() {
        let _ = CloseHandle(token);
        return false;
    }

    let privileges = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };

    let adjusted = AdjustTokenPrivileges(token, false, Some(&privileges), 0, None, None).is_ok();

    /* `AdjustTokenPrivileges` devolve sucesso mesmo quando NÃO ligou o
     * privilégio; o jeito de saber é o último erro. Confiar no retorno aqui
     * faria o programa achar que tem páginas grandes e descobrir só na
     * alocação. */
    let granted = adjusted
        && windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::WIN32_ERROR(0);

    let _ = CloseHandle(token);
    granted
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
        // Com o privilégio de travar memória, o bloco vem em páginas grandes,
        // arredondado para 2 MB. A regra vale para o tamanho que existe.
        let real = arena.capacity;
        assert!(arena.backing() == Backing::LargePages || real == 64);
        assert!(arena.alloc_uninit::<u8>(real + 1).is_none());
        assert!(arena.alloc_uninit::<u8>(real).is_some());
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
