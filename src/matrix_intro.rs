//! A intro do tema Matrix: a marca se acende célula por célula e a tela se abre em células.
//! O relógio, o pular e a preferência de ligar moram em `abertura.rs`; aqui é só o desenho.
//!
//! | tempo       | o que acontece                                                      |
//! |-------------|---------------------------------------------------------------------|
//! | 0,00 – 0,42 | do escuro surge o campo de pontos e, no meio, a grade apagada        |
//! | 0,42 – 1,12 | as treze células acendem, no caminho de quem escreve um M           |
//! | 1,22        | a marca fecha: o clarão, e uma onda de luz corre pelo campo          |
//! | 1,34 – 1,90 | M A T R I X: cada letra sai de uma célula                           |
//! | 2,35 – 3,05 | a marca cresce e some, e a tela se abre em células do meio para fora |
//!
//! Não usa textura: são retângulos com os materiais de `matrix_luz.hlsl`.

use crate::layout::{mode, Fonts, Quad, QuadList};
use crate::matrix::{celula, luz_da_linha, LUZ, MARCA, MENTA, VAO};
use crate::motion::mix_color;
use crate::text::Atlas;
use crate::theme::{alpha, rgb};

pub const ACENDE: f32 = 0.42;
const PASSO: f32 = 0.058;
pub const BATIDA: f32 = 1.22;
pub const PALAVRA: f32 = 1.34;
pub const SAIDA: f32 = 2.35;
pub const DURACAO: f32 = 3.05;

/// As células na ordem em que acendem: coluna, linha e o passo de cada uma.
pub const CAMINHO: [(usize, usize, usize); 13] = [
    (0, 4, 0), (0, 3, 1), (0, 2, 2), (0, 1, 3), (0, 0, 4), (1, 1, 5), (2, 2, 6),
    (3, 1, 7), (4, 0, 8), (4, 1, 9), (4, 2, 10), (4, 3, 11), (4, 4, 12),
];

pub fn acende_em(k: usize) -> f32 {
    ACENDE + PASSO * CAMINHO[k].2 as f32
}

fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn entre(t: f32, de: f32, ate: f32) -> f32 {
    ((t - de) / (ate - de)).clamp(0.0, 1.0)
}
/// Chega um pouco além e volta.
fn salta(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * x * x * x + 1.2 * x * x
}

/// Um quadro da intro. `t` é o relógio e `saida` vai de 0 a 1 enquanto ela se desfaz (pulando,
/// ela começa antes da hora, do ponto em que o desenho estiver).
#[allow(clippy::too_many_arguments)]
pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, w: f32, h: f32, t: f32, saida: f32) {
    let s = (w / 1920.0).min(h / 1080.0);
    let (cx, cy) = (w * 0.5, h * 0.435);
    let preto = alpha(rgb(0x030605), 1.0);

    // O escuro que cobre o Início. Na saída ele se abre em células, do meio para fora.
    let lado = (w / 40.0).round();
    list.push(Quad {
        rect: [0.0, 0.0, w, h],
        fill: preto,
        border: alpha(LUZ, 0.85),
        params: [lado, 0.0, mode::SOLID, 11.0],
        uv: [saida, cy / h, saida, cy / h],
    });

    // O campo de pontos, e a onda que corre por ele quando a marca fecha.
    let campo = suave(entre(t, 0.05, 0.9)) * (1.0 - suave(saida * 3.0));
    if campo > 0.0 {
        let onda = (t - BATIDA).max(0.0) * 1.45;
        list.push(Quad {
            rect: [0.0, 0.0, w, h],
            fill: alpha(LUZ, campo),
            border: [cx, cy, 0.0, 0.0],
            params: [(24.0 * s).round().max(6.0), 0.0, mode::SOLID, 13.0],
            uv: [onda, suave(entre(t, 0.05, BATIDA)), onda, suave(entre(t, 0.05, BATIDA))],
        });
    }

    let marca = list.mark();
    let d = 300.0 * s;
    let c = d / (5.0 + 4.0 * VAO);
    let passo = c * (1.0 + VAO);
    let (x0, y0) = (cx - d * 0.5, cy - d * 0.5);
    let bate = if t >= BATIDA { (-(t - BATIDA) * 4.6).exp() } else { 0.0 };
    let acesas = CAMINHO.iter().enumerate().filter(|(k, _)| t >= acende_em(*k)).count() as f32 / 13.0;

    // A luz que a marca joga no escuro.
    list.glow(cx, cy, d * (1.5 + 0.5 * bate), d * (1.25 + 0.4 * bate), alpha(LUZ, 0.15 * acesas + 0.22 * bate));

    // A grade apagada, do meio para fora.
    for (j, linha) in MARCA.iter().enumerate() {
        for (i, acende) in linha.iter().enumerate() {
            let longe = ((i as f32 - 2.0).powi(2) + (j as f32 - 2.0).powi(2)).sqrt();
            let a = suave(entre(t, 0.08 + 0.055 * longe, 0.34 + 0.055 * longe));
            if a <= 0.0 { continue; }
            let k = 0.4 + 0.6 * a;
            let (x, y) = (x0 + i as f32 * passo + c * (1.0 - k) * 0.5, y0 + j as f32 * passo + c * (1.0 - k) * 0.5);
            let forca = if *acende { 0.9 } else { 0.9 + 0.5 * bate };
            list.rect(x, y, c * k, c * k, mix_color(alpha(rgb(0x0c1712), a), alpha(rgb(0x17452e), a), (forca - 0.9) * 2.0), c * 0.24 * k);
        }
    }

    // As acesas: cada uma chega maior e branca, e assenta na cor da linha dela.
    for (k, &(i, j, _)) in CAMINHO.iter().enumerate() {
        let idade = t - acende_em(k);
        if idade < 0.0 { continue; }
        let chega = salta(idade / 0.20);
        let quente = (-idade * 9.0).exp().max(bate * 0.75);
        let lado = c * (0.55 + 0.45 * chega + 0.05 * bate);
        let (mx, my) = (x0 + i as f32 * passo + c * 0.5, y0 + j as f32 * passo + c * 0.5);
        list.glow(mx, my, c * (1.25 + 1.1 * quente), c * (1.25 + 1.1 * quente), alpha(LUZ, 0.26 + 0.46 * quente));
        let f = j as f32;
        let (alto, pe) = (mix_color(luz_da_linha(f - 0.25), rgb(0xf4fff9), quente * 0.85), mix_color(luz_da_linha(f + 0.45), MENTA, quente * 0.85));
        celula(list, mx - lado * 0.5, my - lado * 0.5, lado, lado, lado * 0.24, alpha(alto, suave(idade / 0.05)), pe);
    }

    // O nome: uma célula corre na frente de cada letra.
    let palavra = t - PALAVRA;
    if palavra > 0.0 {
        let fonte = atlas.font(fonts.matrix + 3);
        let abre = suave(palavra / 0.62);
        let espaco = fonte.line_height * (0.34 + 0.10 * abre);
        let letras: Vec<char> = crate::abertura::NOME.chars().collect();
        let largura = letras.iter().map(|&c| fonte.glyph(c).advance).sum::<f32>() + espaco * (letras.len() - 1) as f32;
        let mut x = cx - largura * 0.5;
        let y = y0 + d + 62.0 * s;
        for (n, ch) in letras.iter().enumerate() {
            let p = palavra - 0.055 * n as f32;
            let adv = fonte.glyph(*ch).advance;
            let bloco = suave(p / 0.10) * (1.0 - suave((p - 0.09) / 0.22));
            if bloco > 0.0 {
                let q = 18.0 * s;
                let (bx, by) = (x + (adv - q) * 0.5, y + (fonte.line_height - q) * 0.5);
                list.glow(bx + q * 0.5, by + q * 0.5, q * 2.2, q * 2.2, alpha(LUZ, 0.5 * bloco));
                celula(list, bx, by, q, q, q * 0.24, alpha(MENTA, bloco), LUZ);
            }
            let mut um = [0u8; 4];
            list.text(fonte, x, y, ch.encode_utf8(&mut um), alpha(rgb(0xf1faf4), suave((p - 0.08) / 0.24)));
            x += adv + espaco;
        }
    }

    if saida > 0.0 {
        list.scale_from(marca, cx, cy, 1.0 + 0.16 * saida * saida);
        list.shift_fade(marca, 0.0, 0.0, 1.0 - suave(saida * 1.9));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_caminho_acende_cada_celula_da_marca_uma_vez_e_em_ordem() {
        let mut vistas = [[false; 5]; 5];
        for (k, &(i, j, passo)) in CAMINHO.iter().enumerate() {
            assert!(MARCA[j][i] && !vistas[j][i], "{i},{j}");
            vistas[j][i] = true;
            assert_eq!(k, passo);
            if k > 0 {
                let (a, b, _) = CAMINHO[k - 1];
                assert!(a.abs_diff(i) <= 1 && b.abs_diff(j) <= 1, "não pula casa: {k}");
            }
        }
        assert_eq!(vistas, MARCA);
        assert!(acende_em(12) < BATIDA && BATIDA < PALAVRA && PALAVRA + 0.7 < SAIDA && SAIDA < DURACAO);
        assert!(DURACAO <= 3.2, "curta");
    }
}
