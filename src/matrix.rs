//! O tema Matrix: a dash da casa em verde sobre preto.
//!
//! A IDEIA É UMA SÓ: UMA MATRIZ DE LUZES. A marca é uma grade de cinco por cinco com as acesas
//! formando um M; o fundo é um campo de pontos que cresce onde a luz bate; o foco é uma chapa
//! acesa que joga luz em volta e se desfaz em células na ponta; a arte do jogo some no preto
//! célula por célula. A grade fica sempre no canto do olho: atrás de texto há chapa lisa.
//!
//! COMO ELE ENTRA SEM MEXER NAS TELAS. As telas pedem as cores de `glass.rs` (grafite e brasa),
//! que os outros temas também reconhecem e traduzem. Aqui é igual: `vestir` recebe cada
//! retângulo no último passo (`QuadList::push`), troca a cor e escolhe o material. Uma tela
//! nova já nasce no Matrix. O tema guarda o identificador antigo (`Tema::Tungsten`, e
//! "tungsten" nas preferências): quem já o usava continua nele.
//!
//! | arquivo            | o que tem                                              |
//! |--------------------|--------------------------------------------------------|
//! | `matrix_luz.hlsl`  | o fundo, o halo e as chapas (modos novos no shader)    |
//! | `matrix_inicio.rs` | a tela inicial                                         |
//! | `matrix_intro.rs`  | a intro                                                |
//! | `matrix_som.rs`    | os sons da intro e da navegação                        |

use crate::layout::{mode, Quad, QuadList};
use crate::motion::mix_color;
use crate::theme::{alpha, rgb, Color};

/// O foco (#2CF085): mais frio que o verde de "pronto" e longe do verde do Xbox.
pub const LUZ: Color = [0.173, 0.941, 0.522, 1.0];
/// A letra por cima da luz.
pub const TINTA: Color = [0.004, 0.078, 0.039, 1.0];
/// O aberto sem foco.
pub const MORNO: Color = [0.047, 0.208, 0.133, 1.0];
/// O fundo.
pub const PRETO: Color = [0.012, 0.024, 0.018, 1.0];
/// A beira clara da luz, para fios e brilhos.
pub const MENTA: Color = [0.710, 1.0, 0.835, 1.0];

/// A marca: as células acesas da grade de cinco por cinco (a mesma de `fonte-icone/marca.py`).
pub const MARCA: [[bool; 5]; 5] = {
    const S: bool = true;
    const N: bool = false;
    [[S, N, N, N, S], [S, S, N, S, S], [S, N, S, N, S], [S, N, N, N, S], [S, N, N, N, S]]
};
/// O vão entre as células da marca, em frações da célula.
pub const VAO: f32 = 0.24;

/// Na biblioteca, o jogo da capa em foco: o nome na letra dos títulos e o que se sabe dele. Só a
/// capa, de longe, não diz o nome de todo jogo.
#[allow(clippy::too_many_arguments)]
pub fn legenda_da_capa(list: &mut QuadList, atlas: &crate::text::Atlas, fonts: &crate::layout::Fonts, library: &crate::library::Library, game: usize, x: f32, y: f32, w: f32, entra: f32, s: f32) {
    use crate::glass::{SOFT, TEXT};
    let (titulo, micro) = (atlas.font(fonts.empty_title), atlas.font(fonts.micro));
    let mut fatos = library.source[game].label().to_string();
    let minutos = library.minutes[game];
    if minutos >= 60 {
        fatos += &format!("   {} h jogadas", minutos / 60);
    } else if minutos > 0 {
        fatos += &format!("   {minutos} min jogados");
    }
    if library.total[game] > 0 {
        fatos += &format!("   {} de {} conquistas", library.unlocked[game], library.total[game]);
    }
    let sobra = w - micro.measure(&fatos) - 24.0 * s;
    let nome = titulo.elide(library.title(game), sobra);
    let at = list.mark();
    let usado = list.text(titulo, x, y, &nome, TEXT);
    list.text(micro, x + usado + 20.0 * s, y + titulo.ascent - micro.ascent, &fatos, SOFT);
    list.shift_fade(at, (1.0 - entra) * 14.0 * s, 0.0, entra);
}

/// A cor de uma linha da marca (0 em cima, 4 embaixo), no alto e no pé da célula.
pub fn luz_da_linha(linha: f32) -> Color {
    const PASSOS: [u32; 5] = [0xd6ffe6, 0x7dfcb6, 0x37ea84, 0x1ccb6c, 0x0c9550];
    let at = linha.clamp(0.0, 4.0);
    let i = (at as usize).min(3);
    mix_color(rgb(PASSOS[i]), rgb(PASSOS[i + 1]), at - i as f32)
}

/// Uma célula acesa: o degradê e a beira clara. `alto` e `pe` são as cores dela.
#[allow(clippy::too_many_arguments)]
pub fn celula(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, raio: f32, alto: Color, pe: Color) {
    list.push(Quad { rect: [x, y, w, h], fill: alto, border: [pe[0], pe[1], pe[2], 0.0], params: [raio, 0.0, mode::SOLID, 10.0], uv: [0.0; 4] });
}

/// A marca sem a placa, num quadrado de lado `d`.
pub fn marca(list: &mut QuadList, x: f32, y: f32, d: f32, opaco: f32) {
    let c = d / (5.0 + 4.0 * VAO);
    list.cores_exatas(|list| {
        list.glow(x + d * 0.5, y + d * 0.42, d * 1.5, d * 1.4, alpha(LUZ, 0.16 * opaco));
        for (j, linha) in MARCA.iter().enumerate() {
            for (i, _) in linha.iter().enumerate().filter(|(_, acesa)| **acesa) {
                let f = j as f32;
                celula(list, x + i as f32 * c * (1.0 + VAO), y + f * c * (1.0 + VAO), c, c, c * 0.24,
                    alpha(luz_da_linha(f - 0.25), opaco), luz_da_linha(f + 0.45));
            }
        }
    });
}

/// O destaque da casa numa janela que se desenha sem tema (os avisos por cima do jogo).
pub fn acento() -> Color {
    if crate::temas::no_matrix() { LUZ } else { crate::glass::BRASA }
}

/// Uma chapa em repouso, só no Matrix: a tela que os outros temas separam por fios. Diz se desenhou.
pub fn chapa(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, s: f32) -> bool {
    if list.no_matrix() {
        list.rect(x, y, w, h, alpha(crate::glass::CHAPA, 0.86), 10.0 * s);
    }
    list.no_matrix()
}

/// A arte que some no preto célula por célula, de cima para baixo (ou da direita para a
/// esquerda, com `de_lado`), acabando na cor `cor`.
#[allow(clippy::too_many_arguments)]
pub fn desfaz(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, cor: Color, celula: f32, de_lado: bool) {
    list.push(Quad { rect: [x, y, w, h], fill: cor, border: [0.0; 4], params: [celula.round(), f32::from(de_lado), mode::SOLID, 9.0], uv: [0.0; 4] });
}

/// O grafite quente da casa em preto esverdeado. `v` é o quanto ele é claro.
fn neutro(c: Color) -> Color {
    let v = (c[0] + c[1] + c[2]) / 3.0;
    // Os pretos descem mais que as chapas: elas se soltam do fundo sem precisar de linha.
    let k = ((v - 0.03) / 0.13).clamp(0.0, 1.0);
    let v = v * (0.50 + 0.42 * k + 0.08 * ((v - 0.16) / 0.3).clamp(0.0, 1.0));
    let f = 1.0 - v;
    [v * (1.0 - 0.42 * f), (v * (1.0 + 0.10 * f)).min(1.0), v * (1.0 - 0.16 * f), c[3]]
}

/// A brasa em qualquer força (tinta, morno, incandescente) em luz.
fn luz(c: Color) -> Color {
    let alto = c[0].max(c[1]).max(c[2]);
    let v = if alto <= 0.110 {
        std::array::from_fn(|k| TINTA[k] * (alto / 0.110))
    } else if alto <= 0.278 {
        mix_color(TINTA, MORNO, (alto - 0.110) / 0.168)
    } else {
        mix_color(MORNO, LUZ, (alto - 0.278) / 0.722)
    };
    [v[0], v[1], v[2], c[3]]
}

/// O laranja pálido e o quase branco da barra de progresso (`glass::calor`).
fn aquecido(c: Color) -> Color {
    const PASSOS: [(f32, u32); 5] = [(0.20, 0x0b4a2b), (0.43, 0x12965a), (0.60, 0x2cf085), (0.74, 0x93ffc6), (0.92, 0xe4fff0)];
    let v = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
    let n = PASSOS.iter().skip(1).position(|p| v <= p.0).unwrap_or(PASSOS.len() - 2);
    let ((a, de), (b, ate)) = (PASSOS[n], PASSOS[n + 1]);
    alpha(mix_color(rgb(de), rgb(ate), ((v - a) / (b - a)).clamp(0.0, 1.0)), c[3])
}

/// A cor da casa traduzida. Estado (verde, amarelo, vermelho) e marcas de fora passam como estão.
pub fn cor(c: Color) -> Color {
    if crate::temas::da_brasa(c) {
        return luz(c);
    }
    let croma = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    if croma <= 0.075 && c[0] >= c[1] && c[1] >= c[2] { neutro(c) } else { c }
}

/// A cor de uma janela própria pintada pelo GDI (o teclado e a barra por cima de outros programas):
/// a mesma tradução, só com o Matrix valendo.
pub fn da_janela(c: [u8; 3]) -> [u8; 3] {
    if !crate::temas::no_matrix() {
        return c;
    }
    let v = cor([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]);
    std::array::from_fn(|k| (v[k] * 255.0).round() as u8)
}

/// Troca a cor e o material de um retângulo. Devolve a luz que vai por baixo dele, se ele é o
/// foco. `s` é a escala da tela.
pub fn vestir(quad: &mut Quad, s: f32) -> Option<Quad> {
    let [_, _, w, h] = quad.rect;
    let modo = quad.params[2];
    if modo == mode::RAMP && h <= 14.0 * s {
        (quad.fill, quad.border) = (aquecido(quad.fill), aquecido(quad.border));
        return None;
    }
    if !(modo == mode::SOLID || modo == mode::GLYPH || modo == mode::SHADE || modo == mode::RAMP || modo == mode::GLASS || modo == mode::GLOW || modo == mode::BACKDROP) {
        return None;
    }
    let brasa = crate::temas::da_brasa(quad.fill);
    let (antes, antes_borda) = (quad.fill, quad.border);
    quad.fill = cor(quad.fill);
    quad.border = cor(quad.border);
    if modo == mode::BACKDROP && quad.params[3] == 0.0 {
        quad.params[3] = 5.0;
        quad.border = [0.0, 0.0, 0.0, 1.0];
        return None;
    }
    // O traço que marca o que está escolhido (a aba, a capa em destaque): um fio de células.
    if modo == mode::SOLID && quad.params[3] == 0.0 && brasa && antes[0] > 0.9 && (3.0 * s..7.0 * s).contains(&h) && w > 30.0 * s {
        let alto = h.round().max(2.0);
        quad.rect = [quad.rect[0].round(), quad.rect[1].round(), w, alto];
        quad.params[3] = 12.0;
        return None;
    }
    let grande = w > 40.0 * s && h > 30.0 * s;
    if modo != mode::SOLID || quad.params[3] != 0.0 || !grande {
        return None;
    }
    let halo = |quad: &Quad, raio: f32, forca: f32| {
        let e = 34.0 * s;
        let [x, y, w, h] = quad.rect;
        Quad { rect: [x - e, y - e, w + e * 2.0, h + e * 2.0], fill: alpha(LUZ, forca), border: [0.0; 4], params: [raio, e, mode::GLOW, 1.0], uv: [0.0; 4] }
    };
    if brasa && antes[0] > 0.2 && antes[3] > 0.02 {
        // O quanto a chapa já esquentou: do aberto (0) ao foco (1).
        let vivo = ((antes[0] - 0.278) / 0.722).clamp(0.0, 1.0);
        quad.params[3] = if vivo > 0.02 { 8.0 } else { 7.0 };
        quad.uv = [s, vivo, s, vivo];
        return (vivo > 0.02).then(|| halo(quad, quad.params[0], 0.34 * vivo * antes[3]));
    }
    // A moldura do foco por cima de uma capa: só a linha, e a luz em volta dela.
    if antes[3] <= 0.02 && antes_borda[3] > 0.02 && quad.params[1] > 2.0 * s && crate::temas::da_brasa(antes_borda) && antes_borda[0] > 0.9 {
        return Some(halo(quad, quad.params[0], 0.46 * antes_borda[3]));
    }
    // As chapas: o grafite claro o bastante para não ser o fundo, e que não é um véu.
    let v = (antes[0] + antes[1] + antes[2]) / 3.0;
    if !brasa && (0.075..0.22).contains(&v) && antes[0] - antes[2] <= 0.075 && antes[0] >= antes[2] && antes[3] > 0.5 && quad.params[0] > 0.0 {
        quad.params[3] = 7.0;
        quad.uv = [s, 0.0, s, 0.0];
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass;

    fn chapa(fill: Color, w: f32, h: f32) -> Quad {
        Quad { rect: [10.0, 10.0, w, h], fill, border: [0.0; 4], params: [10.0, 0.0, mode::SOLID, 0.0], uv: [0.0; 4] }
    }
    fn claro(c: Color) -> f32 { c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722 }
    fn contraste(a: Color, b: Color) -> f32 {
        let l = |c: Color| { let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; claro([f(c[0]), f(c[1]), f(c[2]), 1.0]) };
        let (a, b) = (l(a), l(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn a_brasa_vira_luz_e_o_estado_nao_muda() {
        let perto = |a: Color, b: Color| (0..4).all(|k| (a[k] - b[k]).abs() < 0.01);
        assert!(perto(cor(glass::BRASA), LUZ) && perto(cor(glass::MORNO), MORNO) && perto(cor(glass::TINTA), TINTA));
        for c in [0x6fca8a, 0xf2c84b, 0xff6f5c, 0x25d366, 0x5865f2] {
            assert_eq!(cor(rgb(c)), rgb(c), "{c:06x}");
        }
        assert_eq!(cor(glass::DANGER), glass::DANGER);
        let fundo = cor(glass::INK);
        assert!(fundo[1] > fundo[2] && fundo[2] > fundo[0] && claro(fundo) < 0.035, "{fundo:?}");
        // Da tinta à brasa, sem salto para trás.
        let mut antes = 0.0;
        for k in 0..=40 {
            let v = claro(cor(crate::motion::mix_color(glass::MORNO, glass::BRASA, k as f32 / 40.0)));
            assert!(v >= antes);
            antes = v;
        }
    }

    /// Do sofá: o texto e as chapas se separam do fundo, e a letra se lê no foco.
    #[test]
    fn le_se_de_longe() {
        let fundo = cor(glass::INK);
        let chapa = cor(glass::CHAPA);
        for (nome, texto, minimo) in [("texto", glass::TEXT, 14.0), ("apoio", glass::SOFT, 8.0), ("apagado", glass::FAINT, 4.6)] {
            for f in [fundo, chapa, cor(glass::CHAPA_ALTA)] {
                assert!(contraste(cor(texto), f) > if f == fundo { minimo } else { minimo * 0.72 }, "{nome}: {}", contraste(cor(texto), f));
            }
        }
        assert!(contraste(cor(glass::TINTA), LUZ) > 9.0);
        assert!(contraste(cor(glass::TEXT), MORNO) > 9.0);
    }

    #[test]
    fn o_foco_acende_a_chapa_repousa_e_o_pequeno_fica_liso() {
        let mut q = chapa(glass::BRASA, 300.0, 60.0);
        let halo = vestir(&mut q, 1.0).expect("o foco joga luz");
        assert!(q.params[3] == 8.0 && halo.params[2] == mode::GLOW && halo.rect[0] < q.rect[0]);
        let mut q = chapa(glass::MORNO, 300.0, 60.0);
        assert!(vestir(&mut q, 1.0).is_none() && q.params[3] == 7.0);
        let mut q = chapa(glass::CHAPA, 300.0, 60.0);
        assert!(vestir(&mut q, 1.0).is_none() && q.params[3] == 7.0);
        let mut q = chapa(glass::BRASA, 200.0, 4.0);
        assert!(vestir(&mut q, 1.0).is_none() && q.params[3] == 12.0, "o traço da aba é um fio de células");
        let mut q = chapa(glass::BRASA, 24.0, 24.0);
        assert!(vestir(&mut q, 1.0).is_none() && q.params[3] == 0.0);
        // Um véu escuro por cima da tela não ganha beira.
        let mut q = chapa(alpha(glass::INK, 0.6), 1920.0, 1080.0);
        assert!(vestir(&mut q, 1.0).is_none() && q.params[3] == 0.0);
    }

    #[test]
    fn a_barra_de_progresso_clareia_do_comeco_ao_fim() {
        let mut antes = 0.0;
        for k in 0..=20 {
            let v = claro(aquecido(glass::calor(k as f32 / 20.0)));
            assert!(v >= antes - 0.002, "{k}: {v} < {antes}");
            antes = v;
        }
    }

    #[test]
    fn a_marca_tem_treze_luzes_e_e_simetrica() {
        assert_eq!(MARCA.iter().flatten().filter(|a| **a).count(), 13);
        assert!(MARCA.iter().all(|l| (0..5).all(|i| l[i] == l[4 - i])));
    }
}
