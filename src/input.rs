// Fundacao em construcao: partes desta API sao exercitadas pelos testes e
// serao consumidas pelas fases seguintes (ver docs/HYDRA-SHELL.md). O aviso de
// codigo nao usado seria ruido ate la.
#![allow(dead_code)]

//! Entrada: uma thread só dela, e uma fila que nunca trava.
//!
//! POR QUE UMA THREAD SEPARADA: no laço de desenho, ler a entrada compete com
//! gravar comandos e esperar a placa. Se o quadro atrasa, a leitura atrasa
//! junto, e o atraso aparece como o direcional "engasgando" justamente quando a
//! tela está mais cheia — que é quando a pessoa mais navega. Numa thread
//! própria, a leitura acontece na cadência do dispositivo (mil vezes por
//! segundo num controle moderno), independente do que o desenho esteja fazendo.
//!
//! POR QUE A FILA NÃO USA TRAVA: uma trava entre a entrada e o desenho
//! transforma o pior caso do desenho no pior caso da entrada. Se o laço segura
//! a trava e é interrompido pelo escalonador, a thread de entrada para de ler
//! até ele voltar. Com um produtor e um consumidor únicos, dá para trocar
//! mensagens só com índices atômicos: cada lado escreve no seu, lê o do outro,
//! e nenhum dos dois espera.
//!
//! A ordenação da memória é o que faz isso funcionar, e não é decoração:
//! `Release` na escrita do produtor e `Acquire` na leitura do consumidor
//! garantem que quem vê o índice novo também vê o dado que ele descreve.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// Potência de dois: o resto da divisão vira uma máscara de bits.
const CAPACITY: usize = 256;
const MASK: usize = CAPACITY - 1;

/// O que a entrada tem a dizer ao laço de desenho.
///
/// Deliberadamente pequeno e sem ponteiro: a mensagem é copiada, não
/// referenciada, então não existe pergunta sobre quem é dono do quê nem risco
/// de o consumidor ler algo que o produtor já reaproveitou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    /// Direcional, teclado ou analógico já resolvido em direção.
    Move(Direction),
    /// Confirmar. `A` no controle, Enter no teclado.
    Accept,
    /// Voltar. `B` no controle, Esc no teclado.
    Back,
    /// Posição do analógico, para rolagem contínua. De -1 a 1.
    Axis { x: f32, y: f32 },
    /// Instante da leitura, em ciclos do contador de alta resolução. É o que
    /// permite medir a latência real da entrada até o pixel.
    Timestamp(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Fila circular de um produtor e um consumidor, sem travas.
pub struct EventQueue {
    slots: Box<[std::cell::UnsafeCell<InputEvent>]>,
    /// Escrito só pelo produtor, lido pelos dois.
    head: AtomicUsize,
    /// Escrito só pelo consumidor, lido pelos dois.
    tail: AtomicUsize,
    /// Eventos descartados por fila cheia. Se isto sobe, o desenho está lento
    /// demais para acompanhar a entrada, e é melhor saber disso do que fingir.
    dropped: AtomicUsize,
}

// SAFETY: o acesso às células é disciplinado pelos índices — o produtor só
// escreve onde o consumidor ainda não chegou, e o consumidor só lê o que o
// produtor já publicou com `Release`.
unsafe impl Sync for EventQueue {}
unsafe impl Send for EventQueue {}

impl EventQueue {
    pub fn new() -> Arc<Self> {
        let slots = (0..CAPACITY)
            .map(|_| std::cell::UnsafeCell::new(InputEvent::Timestamp(0)))
            .collect::<Vec<_>>()
            .into_boxed_slice();

        Arc::new(Self {
            slots,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
        })
    }

    /// Só a thread de entrada chama isto.
    ///
    /// Descarta quando cheio em vez de esperar: numa fila de entrada, o evento
    /// velho não interessa mais do que manter a leitura em dia. Esperar aqui
    /// seria trocar a garantia de latência por completude que ninguém pediu.
    pub fn push(&self, event: InputEvent) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);

        if head.wrapping_sub(tail) >= CAPACITY {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        // SAFETY: esta posição está além do que o consumidor já leu, então
        // ninguém mais a toca até o `store` abaixo publicá-la.
        unsafe { *self.slots[head & MASK].get() = event }

        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// Só o laço de desenho chama isto.
    pub fn pop(&self) -> Option<InputEvent> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);

        if tail == head {
            return None;
        }

        // SAFETY: o `Acquire` acima emparelha com o `Release` do produtor, então
        // o dado desta posição já está publicado por inteiro.
        let event = unsafe { *self.slots[tail & MASK].get() };

        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(event)
    }

    pub fn dropped(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Sinaliza à thread de entrada que é hora de encerrar.
pub struct InputShutdown(Arc<AtomicBool>);

impl InputShutdown {
    pub fn signal(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Sobe a thread de entrada.
///
/// A prioridade de tempo crítico e a fixação a um núcleo não são exagero: uma
/// thread que lê a mil por segundo e faz quase nada é a candidata perfeita a
/// ser preterida pelo escalonador, e cada vez que isso acontece a entrada
/// engasga. Fixá-la também evita que ela migre entre núcleos e perca o cache.
pub fn spawn(_queue: Arc<EventQueue>) -> InputShutdown {
    // A fila entra em uso quando a leitura dos dispositivos chegar; ate la o
    // parametro existe para fixar a assinatura e o dono desde ja.
    let running = Arc::new(AtomicBool::new(false));
    let shutdown = InputShutdown(running.clone());

    std::thread::Builder::new()
        .name("hydra-shell-input".into())
        .spawn(move || {
            #[cfg(windows)]
            unsafe {
                use windows::Win32::System::Threading::{
                    GetCurrentThread, SetThreadAffinityMask, SetThreadPriority,
                    THREAD_PRIORITY_TIME_CRITICAL,
                };

                let thread = GetCurrentThread();
                let _ = SetThreadPriority(thread, THREAD_PRIORITY_TIME_CRITICAL);
                // Núcleo 1, e não o 0: o zero costuma receber as interrupções
                // do sistema, e dividir com elas anula o ganho de fixar.
                SetThreadAffinityMask(thread, 0b10);
            }

            while !running.load(Ordering::Acquire) {
                // A leitura de verdade dos dispositivos entra na fase 1; por
                // ora a thread existe para provar o caminho e a fila.
                std::thread::yield_now();
            }
        })
        .expect("não consegui criar a thread de entrada");

    shutdown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entrega_na_ordem_em_que_entrou() {
        let queue = EventQueue::new();

        queue.push(InputEvent::Move(Direction::Down));
        queue.push(InputEvent::Accept);

        assert_eq!(queue.pop(), Some(InputEvent::Move(Direction::Down)));
        assert_eq!(queue.pop(), Some(InputEvent::Accept));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn descarta_quando_cheia_em_vez_de_esperar() {
        let queue = EventQueue::new();

        for _ in 0..CAPACITY {
            assert!(queue.push(InputEvent::Back));
        }

        assert!(!queue.push(InputEvent::Back), "aceitou além da capacidade");
        assert_eq!(queue.dropped(), 1);
    }

    #[test]
    fn da_a_volta_sem_perder_nada() {
        let queue = EventQueue::new();

        // Três voltas completas: se os índices e a máscara estivessem errados,
        // o dado sairia trocado ou a fila travaria aqui.
        for round in 0..3 {
            for _ in 0..CAPACITY {
                queue.push(InputEvent::Timestamp(round));
            }
            for _ in 0..CAPACITY {
                assert_eq!(queue.pop(), Some(InputEvent::Timestamp(round)));
            }
        }

        assert!(queue.is_empty());
        assert_eq!(queue.dropped(), 0);
    }

    #[test]
    fn produtor_e_consumidor_em_threads_separadas() {
        let queue = EventQueue::new();
        let producer = queue.clone();

        let total = 100_000usize;
        let sender = std::thread::spawn(move || {
            let mut sent = 0usize;
            while sent < total {
                if producer.push(InputEvent::Timestamp(sent as u64)) {
                    sent += 1;
                }
            }
        });

        let mut received = 0usize;
        while received < total {
            if queue.pop().is_some() {
                received += 1;
            }
        }

        sender.join().unwrap();
        assert_eq!(received, total);
    }
}
