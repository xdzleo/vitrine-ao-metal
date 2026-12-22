//! O material da Tungsten: metal frio que esquenta onde a pessoa está.
//!
//! UMA COR SÓ, E ELA QUER DIZER UMA COISA. A interface inteira é grafite neutro; a
//! brasa do W da marca aparece apenas onde há calor de verdade:
//!   frio           a chapa em repouso (`panel`)
//!   morno          o que está aberto ou ligado, sem o foco (`MORNO`)
//!   incandescente  o foco e a ação principal (`BRASA`), com a letra escura por cima
//! Por isso o foco se lê do sofá sem depender do matiz: muda o preenchimento inteiro, e a
//! letra inverte. Não há cor por categoria: verde, amarelo e vermelho são estado (pronto,
//! atenção, perigo), e as cores do WhatsApp, do Discord e das lojas são delas.
//!
//! NÃO HÁ BRILHO, VIDRO NEM CÁPSULA. As chapas são opacas e lisas, com um canto só para a
//! casa toda (ver `QuadList::canto`). O que tem cor na tela é o jogo.
//!
//! O PROGRESSO ESQUENTA (`calor`): a barra de um download ou das conquistas sobe pela
//! escala de um metal no fogo, do vermelho escuro ao quase branco.

use crate::layout::QuadList;
use crate::motion::mix_color;
use crate::theme::{alpha, rgb, Color};

/// O fundo: grafite quase preto, sem azul.
pub const INK: Color = [0.051, 0.049, 0.047, 1.0];
/// A chapa em repouso, e a que fica por cima de outra.
pub const CHAPA: Color = [0.104, 0.100, 0.096, 1.0];
pub const CHAPA_ALTA: Color = [0.155, 0.149, 0.143, 1.0];
pub const TEXT: Color = [0.965, 0.953, 0.933, 1.0];
pub const SOFT: Color = [0.757, 0.733, 0.702, 1.0];
pub const FAINT: Color = [0.580, 0.555, 0.525, 1.0];
pub const DANGER: Color = [1.0, 0.545, 0.463, 1.0];
pub const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
/// O foco e a ação principal (#FFA02E, o laranja do W).
pub const BRASA: Color = [1.0, 0.627, 0.180, 1.0];
/// A letra por cima da brasa.
pub const TINTA: Color = [0.110, 0.055, 0.008, 1.0];
/// O que está aberto ou ligado, sem o foco: a brasa já escura.
pub const MORNO: Color = [0.278, 0.165, 0.071, 1.0];
/// Chapa sem corpo: só a linha, para emoldurar arte.
pub const INK_CLEAR: Color = [0.0, 0.0, 0.0, 0.0];

/// O fundo de uma tela de sistema: grafite liso, um nada mais claro no alto.
pub fn backdrop(list: &mut QuadList, w: f32, h: f32) {
    list.backdrop(w, h, INK);
}

/// Uma chapa em repouso.
pub fn panel(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, radius: f32, _s: f32) {
    list.rect(x, y, w, h, alpha(CHAPA, 0.96), radius);
}

/// A chapa do foco. `calor` 0..1: fria, morna na metade (o aberto sem foco) e
/// incandescente em 1. Uma chapa que chega passa pelo morno: ela esquenta.
pub fn lens(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, radius: f32, calor: f32) {
    if calor <= 0.001 {
        return;
    }
    let cor = mix_color(MORNO, BRASA, (calor * 2.0 - 1.0).clamp(0.0, 1.0));
    list.rect(x, y, w, h, alpha(cor, (calor * 2.0).min(1.0)), radius);
}

/// A cor da letra por cima de `lens`: `fria` fora do foco, tinta escura na brasa.
pub fn letra(fria: Color, calor: f32) -> Color {
    mix_color(fria, TINTA, (calor * 2.0 - 1.0).clamp(0.0, 1.0))
}

/// A cor do metal aquecido a `v` (0..1): vermelho escuro, laranja, âmbar, quase branco.
pub fn calor(v: f32) -> Color {
    const PASSOS: [u32; 5] = [0x8f2a12, 0xd9480f, 0xff7a1a, 0xffb03b, 0xffe9c2];
    let at = v.clamp(0.0, 1.0) * (PASSOS.len() - 1) as f32;
    let i = (at.floor() as usize).min(PASSOS.len() - 2);
    mix_color(rgb(PASSOS[i]), rgb(PASSOS[i + 1]), at - i as f32)
}

/// O filamento: o trilho frio e a parte percorrida, acesa na temperatura dela.
pub fn filamento(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, v: f32) {
    list.rect(x, y, w, h, alpha(WHITE, 0.14), h * 0.5);
    let v = v.clamp(0.0, 1.0);
    if v > 0.0 {
        let cheio = (w * v).max(h);
        list.ramp(x, y, cheio, h, calor(v * 0.35), calor(v), h * 0.5);
    }
}

/// A base quadrada de um ícone.
pub fn orb(list: &mut QuadList, x: f32, y: f32, d: f32) {
    list.rect(x, y, d, d, CHAPA_ALTA, d * 0.2);
}

/// O calor da linha por baixo, para quem escurece em cima dela. Nos consoles o foco é uma
/// chapa cinza (Xbox) ou uma moldura (PS5), e não a brasa: ali nada precisa escurecer.
fn sobre_a_brasa(focado: f32) -> f32 {
    if crate::temas::atual() != crate::temas::Tema::Tungsten { 0.0 } else { focado }
}

/// O alternador. `v` 0..1 desliza; ligado, o trilho acende.
pub fn switch(list: &mut QuadList, x: f32, y: f32, v: f32, focado: f32, s: f32) {
    let focado = sobre_a_brasa(focado);
    let (w, h) = (60.0 * s, 32.0 * s);
    // Por cima da brasa do foco, o trilho é escuro: aceso em cima de aceso sumiria.
    let desligado = mix_color(alpha(WHITE, 0.16), alpha(TINTA, 0.35), focado);
    let ligado = mix_color(BRASA, TINTA, focado);
    list.rect(x, y, w, h, mix_color(desligado, ligado, v), 8.0 * s);
    let pino = 24.0 * s;
    let kx = x + 4.0 * s + (w - pino - 8.0 * s) * v;
    let cor = mix_color(mix_color(SOFT, TINTA, v), BRASA, focado);
    list.rect(kx, y + 4.0 * s, pino, pino, cor, 5.0 * s);
}

/// Um trilho de valor (volume, ventoinha), com a parte cheia. `focado` é o calor da linha
/// por baixo: em cima da brasa ele escurece.
#[allow(clippy::too_many_arguments)]
pub fn trilho(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, v: f32, cor: Color, focado: f32) {
    let focado = sobre_a_brasa(focado);
    list.rect(x, y, w, h, mix_color(alpha(WHITE, 0.16), alpha(TINTA, 0.28), focado), h * 0.5);
    if v > 0.0 {
        list.rect(x, y, (w * v.min(1.0)).max(h), h, mix_color(cor, TINTA, focado), h * 0.5);
    }
}
