//! Vitrine Glass: o material das telas de sistema.
//!
//! A estrutura vem do console — trilho de categorias, foco que desliza, tipo
//! grande, ícones planos, tudo alcançável pelo direcional. O acabamento vem do
//! vidro líquido: lâminas translúcidas sobre luz colorida, aro aceso em cima,
//! cápsulas em vez de retângulos, e o foco como uma lente mais clara que passa
//! por cima das opções.
//!
//! NÃO HÁ DESFOQUE NEM REFRAÇÃO. Os dois exigiriam ler a imagem já desenhada —
//! um segundo passo de tela inteira por quadro, que é o que esta casa não
//! paga. A leitura de vidro sai de três coisas baratas, todas na mesma chamada
//! de desenho: luz difusa no fundo (modo GLOW), a lâmina translúcida com
//! reflexo e aro (modo GLASS) e a cor de cada categoria vazando por baixo.
//!
//! O FUNDO NÃO RESPIRA. As manchas de luz só se deslocam enquanto a pessoa
//! navega (seguem o foco) e param exatamente quando o foco para.

use crate::layout::QuadList;
use crate::motion::{mix, mix_color};
use crate::theme::{alpha, rgb, Color};

pub const INK: Color = [0.027, 0.035, 0.059, 1.0];
pub const TEXT: Color = [0.957, 0.969, 0.992, 1.0];
pub const SOFT: Color = [0.690, 0.737, 0.812, 1.0];
pub const FAINT: Color = [0.506, 0.553, 0.631, 1.0];
pub const DANGER: Color = [1.0, 0.690, 0.682, 1.0];
pub const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
/// Lâmina sem corpo: só aro e reflexo, para emoldurar arte.
pub const INK_CLEAR: Color = [0.0, 0.0, 0.0, 0.0];

/// A cor de cada categoria. Ela tinge a luz do fundo, o rótulo do cartão de
/// estado e o alternador ligado, e atravessa de uma para a outra ao navegar.
pub fn tint(index: usize) -> Color {
    rgb(match index % 9 {
        0 => 0x6f9bff, // Fontes
        1 => 0x4fd1a1, // Real-Debrid
        2 => 0x56c8e8, // Downloads
        3 => 0xf06ba8, // Som
        4 => 0xa98bff, // Controle
        5 => 0xf2b84b, // Aplicativos
        6 => 0x5fcf5a, // Xbox
        7 => 0x8aa7ff, // Sistema
        _ => 0xff8a65, // Clássicos
    })
}

/// O fundo: tinta quase preta e duas luzes difusas na cor da categoria.
/// `drift` (0..1) é o foco do trilho: as luzes acompanham a navegação.
pub fn backdrop(list: &mut QuadList, w: f32, h: f32, color: Color, drift: f32) {
    backdrop_with_art(list, w, h, color, drift, 0.0);
}

/// O fundo com a arte ambiente do console por cima, na opacidade dada.
///
/// UMA PASSADA SÓ. Eram cinco camadas de tela inteira (o fundo, três luzes e a sombra,
/// mais a arte): cada pixel era lido e misturado de novo em cada uma, 4,6 telas de
/// pixels por quadro só de fundo. Agora o shader faz a mesma conta das cinco, na mesma
/// ordem, num pixel só, e escreve uma vez (`mode::BACKDROP`). O resultado é o mesmo.
pub fn backdrop_with_art(list: &mut QuadList, w: f32, h: f32, color: Color, drift: f32, art: f32) {
    list.backdrop(w, h, color, INK, drift, art);
}

/// Uma lâmina em repouso.
pub fn panel(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, radius: f32, s: f32) {
    list.glass(x, y, w, h, alpha(WHITE, 0.045), alpha(WHITE, 0.20), 1.3 * s, radius);
}

/// O foco: uma lente mais clara, com luz da categoria por baixo.
/// `strength` 0..1 é o quanto ela está acesa (coluna em foco, chegada).
pub fn lens(
    list: &mut QuadList,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    strength: f32,
    color: Color,
    s: f32,
) {
    if strength <= 0.001 {
        return;
    }
    list.glow(
        x + w * 0.5,
        y + h * 0.5,
        w * 0.62,
        h * 1.25,
        alpha(color, 0.30 * strength),
    );
    list.glass(
        x,
        y,
        w,
        h,
        alpha(mix_color(WHITE, color, 0.18), 0.05 + 0.11 * strength),
        alpha(WHITE, 0.25 + 0.55 * strength),
        1.6 * s,
        radius,
    );
}

/// Um círculo de vidro com um ícone dentro.
pub fn orb(list: &mut QuadList, x: f32, y: f32, d: f32, color: Color, s: f32) {
    list.glow(x + d * 0.5, y + d * 0.5, d * 0.9, d * 0.9, alpha(color, 0.28));
    list.glass(x, y, d, d, alpha(mix_color(WHITE, color, 0.35), 0.10), alpha(WHITE, 0.45), 1.2 * s, d * 0.5);
}

/// O alternador: trilho de vidro, pino branco que desliza. `v` 0..1.
pub fn switch(list: &mut QuadList, x: f32, y: f32, v: f32, color: Color, s: f32) {
    let (w, h) = (56.0 * s, 32.0 * s);
    let track = mix_color(alpha(WHITE, 0.10), alpha(color, 0.85), v);
    list.glass(x, y, w, h, track, alpha(WHITE, 0.35 + 0.25 * v), 1.2 * s, h * 0.5);
    let knob = 26.0 * s;
    let kx = x + 3.0 * s + (w - knob - 6.0 * s) * v;
    list.glow(kx + knob * 0.5, y + h * 0.5 + 2.0 * s, knob * 0.8, knob * 0.7, alpha(INK, 0.45));
    list.glass(kx, y + 3.0 * s, knob, knob, alpha(WHITE, 0.96), alpha(WHITE, 1.0), 1.0 * s, knob * 0.5);
}

/// A barra de legendas: uma cápsula de vidro no pé da tela.
pub fn footer(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, s: f32) {
    list.glass(x, y, w, h, alpha(WHITE, 0.035), alpha(WHITE, 0.16), 1.0 * s, h * 0.5);
}
