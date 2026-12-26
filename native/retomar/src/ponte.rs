//! O que a peça (dentro do jogo) e o condutor (de fora) dividem.
//!
//! Uma memória com nome por jogo, `Local\Matrix.Retomar.<pid>.<nascimento>`, com os pedidos e as
//! respostas; e outra, só enquanto o jogo vai ou volta, por onde os dados passam: ler e escrever
//! por dentro do jogo é várias vezes mais rápido que `ReadProcessMemory` na memória que a placa lê.
#![allow(dead_code)]
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicU32, AtomicU64};
use windows_sys::Win32::{Foundation::{FILETIME, HANDLE}, System::Threading::GetProcessTimes};

pub const MAGICA: u32 = 0x5251_4D31;
pub const VERSAO: u32 = 1;
/// Ajudantes dentro do jogo, e a turma do condutor que os usa.
pub const NAJ: usize = 16;
/// O maior pedaço de cada vez.
pub const T: usize = 4 << 20;
pub const PG: usize = 4096;
/// O bloco que vai para o arquivo.
pub const BK: usize = 65536;
/// A memória por onde os dados passam: uma faixa de `T` e uma lista de peças por ajudante.
pub const TAM_COPIA: usize = NAJ * T + NAJ * BK;
pub const TAM_PONTE: usize = 65536;

/// Os pedidos do condutor (`Ponte::cmd`).
pub mod cmd {
    /// Criar os ajudantes e a memória de passagem, com o jogo ainda andando.
    pub const PREPARAR: i32 = 1;
    /// Parar o jogo entre dois quadros, com a placa sem nada dele por fazer.
    pub const PARAR: i32 = 2;
    /// Tirar da placa o próximo lote, até somar `bytes`.
    pub const SOLTAR: i32 = 3;
    /// Pôr o lote `lote` de volta na placa.
    pub const DEVOLVER: i32 = 4;
    /// O jogo segue de onde parou.
    pub const SEGUIR: i32 = 5;
    /// Guardado: o condutor vai embora e o jogo continua parado.
    pub const GUARDADO: i32 = 6;
    /// Um condutor novo chegou para a volta.
    pub const CHEGUEI: i32 = 7;
}
/// Por que o jogo não parou (`Ponte::motivo`).
pub mod motivo {
    pub const SEM_QUADRO: i32 = 1;
    pub const PLACA_OCUPADA: i32 = 2;
    pub const CHEGUEI_TARDE: i32 = 3;
    pub const SEM_PLACA: i32 = 4;
}
/// O que um ajudante faz com `de..de+n` (`Vaga::op`).
pub mod op {
    /// Copiar do jogo para a faixa dele.
    pub const LER: i32 = 0;
    /// Espalhar a faixa pelas peças da lista (`n` é quantas).
    pub const ESCREVER: i32 = 1;
    pub const ZERAR: i32 = 2;
    /// O conteúdo já não serve: a RAM volta para o Windows.
    pub const SOLTAR: i32 = 3;
}

#[repr(C)]
pub struct Vaga { pub de: AtomicU64, pub n: AtomicU64, pub estado: AtomicI32, pub erro: AtomicI32, pub op: AtomicI32, folga: [u32; 9] }

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peca { pub onde: u64, pub o: u32, pub n: u32 }

#[repr(C)]
pub struct Ponte {
    pub magica: AtomicU32,
    pub versao: AtomicU32,
    /// 1: a peça está no jogo e ouvindo; -1: não conseguiu entrar.
    pub pronta: AtomicI32,
    pub cmd: AtomicI32,
    pub lote: AtomicI32,
    pub n: AtomicI32,
    pub falhas: AtomicI32,
    /// No `SOLTAR`: este lote morava na placa (o lote 0 é o que já está na RAM do PC).
    /// No `DEVOLVER`: ele voltou inteiro para ela, nada ficou na RAM.
    pub vram: AtomicI32,
    pub fim: AtomicI32,
    pub motivo: AtomicI32,
    /// O jogo está parado agora.
    pub parado: AtomicI32,
    /// O condutor já jogou fora memória do jogo: sem ele, não há como seguir.
    pub sem_volta: AtomicI32,
    pub filas: AtomicI32,
    pub alocacoes: AtomicI32,
    /// A última volta zerou e soltou a cópia que a RAM guardava do que mora na placa.
    pub limpa: AtomicI32,
    pub bytes: AtomicI64,
    /// Quanto saiu da placa ao todo, e que placa é (as duas metades do número dela).
    pub da_placa: AtomicI64,
    pub placa: AtomicU64,
    /// O processo do condutor, já como identificador válido dentro do jogo.
    pub condutor: AtomicU64,
    /// A memória da própria peça, que não entra na foto.
    pub minha: AtomicU64,
    pub minha_n: AtomicU64,
    pub quadros: AtomicU64,
    pub vagas: [Vaga; NAJ],
}
const _: () = assert!(std::mem::size_of::<Ponte>() <= TAM_PONTE && std::mem::size_of::<Vaga>() == 64);

pub fn nome(pid: u32, nasceu: u64, fim: &str) -> Vec<u16> {
    format!("Local\\Matrix.Retomar.{pid}.{nasceu}{fim}\0").encode_utf16().collect()
}
/// A tranca de quem mexe nos ganchos de um jogo. O MinHook para as outras tarefas para escrever:
/// duas peças do Matrix fazendo isso ao mesmo tempo parariam uma à outra para sempre.
pub fn nome_da_tranca(pid: u32) -> Vec<u16> { format!("Local\\Matrix.Ganchos.{pid}\0").encode_utf16().collect() }

/// A hora em que um processo nasceu: com o número dele, é a identidade que não se repete.
pub unsafe fn nasceu(processo: HANDLE) -> u64 {
    let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let p = t.as_mut_ptr();
    if GetProcessTimes(processo, p, p.add(1), p.add(2), p.add(3)) == 0 { return 0; }
    (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64
}
