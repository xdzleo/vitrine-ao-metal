//! O condutor do quick resume: um processo do Matrix que põe a peça no jogo, leva a memória dele
//! para o SSD e a traz de volta. Ver `LEIAME.md`.
//!
//! ```text
//! matrix_retomar_host entrar  <pid> <nasceu> <exe> <pasta do jogo> <matrix_retomar.dll>
//! matrix_retomar_host guardar <pid> <nasceu> <arquivo> [prova]
//! matrix_retomar_host voltar  <pid> <nasceu> <arquivo>
//! ```
//!
//! Deu certo: sai com 0 e uma linha `OK chave=valor…`. Não deu: o código de `erro`, e `ERRO texto`.
//! O passo a passo vai para a saída de erros.
#[path = "../ponte.rs"]
mod ponte;
mod arquivo;
mod entrar;
mod guardar;
mod jogo;
mod placa;
mod voltar;

use std::path::Path;

/// O Matrix conhece estes números: ver `src/retomar.rs`.
pub mod erro {
    pub const PEDIDO: i32 = 2;
    pub const IDENTIDADE: i32 = 3;
    pub const ARQUITETURA: i32 = 4;
    pub const PROTEGIDO: i32 = 5;
    pub const RECUSOU: i32 = 6;
    pub const SEM_PECA: i32 = 7;
    pub const POUCA_RAM: i32 = 10;
    pub const DISCO_CHEIO: i32 = 11;
    pub const SEM_PLACA: i32 = 12;
    pub const DISCO: i32 = 13;
    pub const MEMORIA: i32 = 14;
    pub const MUDO: i32 = 15;
    pub const NAO_CONFERE: i32 = 16;
    pub const NAO_GUARDADO: i32 = 17;
    /// O jogo não tem como continuar, e foi encerrado.
    pub const PERDIDO: i32 = 20;
    /// Mais o motivo (`ponte::motivo`).
    pub const NAO_PAROU: i32 = 30;
}
#[derive(Debug)]
pub struct Erro { pub codigo: i32, pub texto: String }
pub type R<T> = Result<T, Erro>;
pub fn falta<T>(codigo: i32, texto: impl Into<String>) -> R<T> { Err(Erro { codigo, texto: texto.into() }) }

fn faz(a: &[String]) -> R<String> {
    let t: Vec<&str> = a.iter().map(String::as_str).collect();
    let numeros = |p: &str, n: &str| match (p.parse(), n.parse()) { (Ok(p), Ok(n)) => Ok((p, n)), _ => falta(erro::PEDIDO, "pedido sem sentido") };
    const MB: u64 = 1 << 20;
    match t[..] {
        ["entrar", p, n, exe, raiz, dll] => {
            let (p, n) = numeros(p, n)?;
            entrar::entrar(p, n, Path::new(exe), Path::new(raiz), Path::new(dll)).map(|_| "OK".into())
        }
        ["guardar", p, n, arq, ref resto @ ..] => {
            let (p, n) = numeros(p, n)?;
            let f = guardar::guardar(p, n, Path::new(arq), resto.first().copied().unwrap_or(""))?;
            Ok(format!("OK jogo={} gravou={} arquivo={} vivo={} parar={:.2} placa={:.2} total={:.2}", f.novos / MB, f.gravados / MB, f.arquivo / MB, f.vivo / MB, f.parar, f.placa_livre, f.total))
        }
        ["voltar", p, n, arq] => {
            let (p, n) = numeros(p, n)?;
            let f = voltar::voltar(p, n, Path::new(arq))?;
            Ok(format!("OK jogo={} leu={} falhas={} total={:.2}", f.devolvidos / MB, f.lidos / MB, f.falhas, f.total))
        }
        _ => falta(erro::PEDIDO, "pedido sem sentido"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match faz(&a) {
        Ok(t) => println!("{t}"),
        Err(e) => { println!("ERRO {}", e.texto); std::process::exit(e.codigo); }
    }
}
