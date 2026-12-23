//! As notificações de conquista dos consoles (Xbox 360, Xbox Series, PlayStation 5, Steam) e as
//! novas da casa, escolhidas em Configurações → Notificações. Ver `toast_estilos`.
//!
//! As medidas do Xbox Series vêm de capturas do console em 1080p: a pílula tem 580×100, a 60 da
//! borda de baixo, no centro da tela; o círculo da esquerda é mais claro que o corpo. As figuras
//! (a taça, o diamante, os louros, a esfera e o anel do 360) são desenhadas por
//! `scripts/prancha-notificacoes.py`.
use crate::{
    achievement_overlay::{art, art_de, clipped_text, entre, liso, mola, ALTURA, LARGURA},
    achievement_watch::Earned,
    layout::{Fonts, Quad, QuadList},
    motion::mix_color,
    text::{Atlas, Font},
    theme::{alpha, rgb, Color},
    toast_estilos::Estilo,
};

/// As casas da prancha (`assets/notifications/notification-art.png`).
mod casa {
    pub const TROFEU: u32 = 0;
    pub const XBOX: u32 = 2;
    pub const TACA: u32 = 3;
    pub const DIAMANTE: u32 = 5;
    pub const LOUROS: u32 = 6;
    pub const LOUROS_VIOLETA: u32 = 7;
    pub const ESFERA_360: u32 = 8;
    pub const LED_ACESO: u32 = 9;
    pub const LED_APAGADO: u32 = 10;
    pub const TACA_DE_OURO: u32 = 11;
    pub const BRILHO: u32 = 12;
    pub const CONFETES: u32 = 13;
    pub const FACHO: u32 = 14;
}

const BRANCO: Color = [1.0, 1.0, 1.0, 1.0];
const TITULO: &str = "Conquista desbloqueada";
const PI: f32 = std::f32::consts::PI;

/// Um número entre 0 e 1 que é sempre o mesmo para o mesmo `n`.
fn sorte(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}

/// Sai rápido e chega devagar.
fn freia(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// A letra dos consoles: a Segoe UI (a do Xbox), normal e meio negrito.
fn segoe<'a>(atlas: &'a Atlas, fonts: &Fonts) -> (&'a Font, &'a Font) {
    let f = fonts.do_tema(crate::temas::Tema::Xbox);
    (atlas.font(f.sub), atlas.font(f.chip_bold))
}

/// Uma linha com o meio em `cy`, do tamanho `px`, cortada em `clip` e com reticências em `max`.
#[allow(clippy::too_many_arguments)]
fn linha(list: &mut QuadList, font: &Font, x: f32, cy: f32, texto: &str, cor: Color, px: f32, max: f32, clip: [f32; 4]) {
    if cor[3] <= 0.0 || max <= 0.0 { return; }
    let k = px / font.px as f32;
    let texto = font.elide(texto, max / k);
    clipped_text(list, font, x, cy - px * 0.68, &texto, cor, clip, k);
}

fn figura(list: &mut QuadList, slot: u32, cx: f32, cy: f32, lado: f32, a: f32) {
    if a > 0.0 && lado > 0.0 { art(list, slot, [cx - lado * 0.5, cy - lado * 0.5, lado, lado], a); }
}

/// A imagem da conquista num quadrado de canto `raio`; sem ela, a figura `sem`.
#[allow(clippy::too_many_arguments)]
fn imagem(list: &mut QuadList, icon: i32, sem: u32, x: f32, y: f32, lado: f32, raio: f32, a: f32) {
    if a <= 0.0 || lado <= 0.0 { return; }
    if icon < 0 { return figura(list, sem, x + lado * 0.5, y + lado * 0.5, lado, a); }
    list.push(Quad { rect: [x, y, lado, lado], fill: [1.0, 1.0, 1.0, a], params: [raio, 0.0, crate::layout::mode::ICON, icon as f32],
        uv: [0.0, 0.0, 1.0, 1.0], ..Default::default() });
}

/// Uma faixa de luz macia que atravessa de `x0` a `x1`, sem passar das pontas.
#[allow(clippy::too_many_arguments)]
fn reflexo(list: &mut QuadList, x0: f32, x1: f32, y: f32, h: f32, p: f32, meia: f32, cor: Color, forca: f32) {
    if p <= 0.0 || p >= 1.0 || x1 <= x0 { return; }
    let forca = forca * (p * PI).sin();
    let meio = x0 - meia + (x1 - x0 + 2.0 * meia) * p;
    // Perto das pontas ela some, para não acabar num corte reto.
    let ponta = |x: f32| liso((x - x0).min(x1 - x) / (meia * 0.4));
    let luz = |x: f32| forca * liso(1.0 - ((x - meio) / meia).abs()) * ponta(x);
    let (a, b) = ((meio - meia).max(x0).round(), (meio + meia).min(x1).round());
    const N: usize = 12;
    let corte = |i: usize| (a + (b - a) * i as f32 / N as f32).round();
    for i in 0..N {
        let (de, ate) = (corte(i), corte(i + 1));
        if ate > de { list.ramp(de, y, ate - de, h, alpha(cor, luz(de)), alpha(cor, luz(ate)), 0.0); }
    }
}

/// A sombra macia de uma chapa, na forma dela.
#[allow(clippy::too_many_arguments)]
fn sombra(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, r: f32, a: f32, scale: f32) {
    for i in (1..=9).rev() {
        let e = i as f32 * 2.2 * scale;
        list.rect(x - e, y + 5.0 * scale - e, w + 2.0 * e, h + 2.0 * e, alpha(rgb(0), a * 0.048), r + e);
    }
}

/// Sem descrição, as duas linhas que sobram descem para o meio do cartão.
fn folga(earned: &Earned, scale: f32) -> f32 {
    if earned.description.trim().is_empty() { 13.0 * scale } else { 0.0 }
}

fn pontos(earned: &Earned) -> Option<u32> {
    (earned.xbox_confirmed && earned.gamerscore > 0).then_some(earned.gamerscore as u32)
}

/* ------------------------------------------------------------------------ */
/* Xbox Series: a de hoje, a rara e a de antes de 2026                       */
/* ------------------------------------------------------------------------ */

struct Pilula {
    circulo: Color,
    corpo: Color,
    /// O corpo do lado esquerdo e o halo em volta (o desenho de 2026).
    clara: Color,
    figura: u32,
    louros: Option<u32>,
    raro: bool,
}

/// A ordem do console: o círculo nasce no meio da tela com a marca, a marca dá lugar à figura, a
/// pílula abre para os dois lados, o título e o nome ficam metade do tempo e sobem para a
/// descrição; no fim tudo volta para o círculo, que encolhe.
#[allow(clippy::too_many_arguments)]
fn pilula(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32, v: Pilula) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let novo = v.louros.is_some();
    let h = s(100.0);
    let cheia = s(580.0);
    let y = s(ALTURA - 160.0);
    let cy = y + h * 0.5;
    let abre = freia(entre(t, 1.05, 1.50)) * (1.0 - liso(entre(t, 6.10, 6.45)));
    let nasce = if t < 5.0 { mola(t / 0.55).max(0.0) } else { 1.0 - liso(entre(t, 6.55, 6.85)) };
    if nasce <= 0.0 { return; }
    let w = h + (cheia - h) * abre;
    let x = s(LARGURA) * 0.5 - w * 0.5;
    let cx = x + h * 0.5;
    let inicio = list.mark();
    // A sombra curta que separa do jogo, e o halo do desenho novo.
    sombra(list, x, y, w, h, h * 0.5, 0.75, scale);
    if novo {
        let pulso = 0.85 + 0.15 * (t * 2.4).sin();
        list.glow(cx, cy, h * 0.95, h * 0.80, alpha(v.clara, 0.45 * pulso));
        list.glow(x + w * 0.5, cy, w * 0.60, h * 0.88, alpha(v.clara, 0.30 * pulso * abre));
    }
    if w > h + 1.0 {
        list.rect(x, y, w, h, v.corpo, h * 0.5);
        if novo { list.ramp(x, y, w, h, alpha(v.clara, 0.55), alpha(v.clara, 0.0), h * 0.5); }
        let (a, b) = (x + h * 0.5, x + w - h * 0.5);
        // Duas passadas de luz, uma em cada metade; a rara brilha mais.
        let forca = if v.raro { 0.42 } else { 0.26 };
        for de in [1.55, 4.15] {
            let p = entre(t, de, de + 1.35);
            reflexo(list, a, b, y, h, p, s(150.0), BRANCO, forca);
            if novo {
                reflexo(list, a, b, y, s(1.6), p, s(190.0), BRANCO, 0.9);
                reflexo(list, a, b, y + h - s(1.6), s(1.6), p, s(190.0), BRANCO, 0.9);
            }
        }
    }
    // O círculo, por cima da ponta esquerda.
    list.rect(x, y, h, h, v.circulo, h * 0.5);
    if novo { list.glow(cx - h * 0.12, y + h * 0.22, h * 0.42, h * 0.26, alpha(BRANCO, 0.16)); }
    let marca = 1.0 - liso(entre(t, 0.78, 1.0));
    figura(list, casa::XBOX, cx, cy, h * 0.56, marca);
    let chega = entre(t, 0.90, 1.35);
    if chega > 0.0 {
        let k = mola(chega * 1.3);
        // Na antiga, a imagem da conquista toma o lugar da figura junto com a descrição.
        let troca = if novo || icon < 0 { 0.0 } else { liso(entre(t, 3.95, 4.25)) * (1.0 - liso(entre(t, 5.95, 6.15))) };
        let sobe = if novo { h * 0.05 } else { 0.0 };
        if v.raro { list.glow(cx, cy - sobe, h * 0.46, h * 0.40, alpha(BRANCO, 0.35 * (0.7 + 0.3 * (t * 5.0).sin()))); }
        figura(list, v.figura, cx, cy - sobe, h * if v.raro { 0.80 } else { 0.86 } * k, liso(chega * 3.0) * (1.0 - troca));
        if troca > 0.0 {
            let d = h * 0.66;
            imagem(list, icon, v.figura, cx - d * 0.5, cy - d * 0.5, d, d * 0.5, troca);
        }
        if let Some(l) = v.louros {
            // Os louros abrem de baixo para cima, pousados na borda do círculo.
            let q = liso(entre(t, 1.10, 1.60));
            figura(list, l, cx, cy + s(3.0) + s(10.0) * (1.0 - q), h * 1.22 * (0.8 + 0.2 * q), q);
        }
    }
    if v.raro {
        // As cintilações em volta do diamante e ao longo da pílula.
        for i in 0..9u32 {
            let ciclo = 1.5 + sorte(i + 7) * 0.9;
            let f = ((t - 1.2 - sorte(i) * 1.6) / ciclo).rem_euclid(1.0);
            let perto = i < 4;
            let onde = if perto { cx + (sorte(i + 20) - 0.5) * h * 0.86 } else { x + h + (w - h * 1.4) * sorte(i + 20) };
            let alto = y + h * (0.12 + 0.76 * sorte(i + 40));
            let brilho = (f * PI).sin().powi(4) * liso(entre(t, 1.3, 1.6)) * (1.0 - liso(entre(t, 5.7, 6.0)));
            figura(list, casa::BRILHO, onde, alto, s(if perto { 26.0 } else { 15.0 }) * (0.6 + 0.4 * brilho), brilho * if perto { 0.95 } else { 0.55 });
        }
    }
    /* O texto. A segunda linha é o selo do G, os pontos e o nome. */
    let tx = x + s(118.0);
    let clip = [x + h, y, x + w - s(26.0), y + h];
    let max = cheia - s(118.0 + 34.0);
    let some = 1.0 - liso(entre(t, 5.95, 6.12));
    let descreve = !earned.description.trim().is_empty();
    let vira = if descreve { liso(entre(t, 3.85, 4.25)) } else { 0.0 };
    let a = liso(entre(t, 1.48, 1.78)) * some * (1.0 - liso(vira * 1.4));
    let dy = -h * 0.55 * vira;
    linha(list, if novo { forte } else { normal }, tx, y + s(33.0) + dy, TITULO, alpha(BRANCO, a), s(23.5), max, clip);
    let mut nx = tx;
    let cy2 = y + s(68.0) + dy;
    let nome = match pontos(earned) {
        Some(g) => {
            let d = s(27.0);
            list.rect(tx, cy2 - d * 0.5, d, d, alpha(BRANCO, a), d * 0.5);
            let kg = s(17.0) / forte.px as f32;
            clipped_text(list, forte, tx + d * 0.5 - forte.measure("G") * kg * 0.5, cy2 - s(17.0) * 0.68, "G", alpha(v.corpo, a), clip, kg);
            nx += d + s(8.0);
            format!("{g} - {}", earned.title)
        }
        None => earned.title.clone(),
    };
    linha(list, normal, nx, cy2, &nome, alpha(BRANCO, a), s(23.0), max - (nx - tx), clip);
    if vira > 0.0 {
        let px = s(21.0);
        let linhas = normal.wrap(&earned.description, max * normal.px as f32 / px, 2);
        let alto = s(29.0);
        let base = cy - alto * (linhas.len().max(1) - 1) as f32 * 0.5 + h * 0.55 * (1.0 - vira);
        for (i, l) in linhas.iter().enumerate() {
            linha(list, normal, tx, base + alto * i as f32, l, alpha(BRANCO, liso(vira * 1.4 - 0.4) * some), px, max * 1.02, clip);
        }
    }
    list.scale_from(inicio, s(LARGURA) * 0.5, cy, nasce);
    list.shift_fade(inicio, 0.0, 0.0, liso(entre(t, 0.0, 0.12)) * (1.0 - liso(entre(t, 6.72, 6.88))));
}

pub fn xbox_series(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    pilula(list, atlas, fonts, earned, icon, t, scale, Pilula { circulo: rgb(0x16a01a), corpo: rgb(0x0b560e), clara: rgb(0x35b53a),
        figura: casa::TACA, louros: Some(casa::LOUROS), raro: false });
}

pub fn xbox_diamante(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    pilula(list, atlas, fonts, earned, icon, t, scale, Pilula { circulo: rgb(0x6b4fe0), corpo: rgb(0x34228a), clara: rgb(0x9a83ff),
        figura: casa::DIAMANTE, louros: Some(casa::LOUROS_VIOLETA), raro: true });
}

pub fn xbox_one(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    pilula(list, atlas, fonts, earned, icon, t, scale, Pilula { circulo: rgb(0x107c10), corpo: rgb(0x094509), clara: rgb(0x107c10),
        figura: casa::TACA, louros: None, raro: false });
}

/* ------------------------------------------------------------------------ */
/* Xbox 360                                                                  */
/* ------------------------------------------------------------------------ */

/// O anel de luz: os quatro quadrantes, cada um com a sua luz de 0 a 1.
fn anel_360(list: &mut QuadList, cx: f32, cy: f32, d: f32, luz: [f32; 4]) {
    let rect = [cx - d * 0.5, cy - d * 0.5, d, d];
    // Na ordem do console: cima à esquerda, cima à direita, baixo à direita, baixo à esquerda.
    let voltas = [[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 1.0], [1.0, 1.0, 0.0, 0.0], [0.0, 1.0, 1.0, 0.0]];
    for (uv, l) in voltas.into_iter().zip(luz) {
        art_de(list, casa::LED_APAGADO, uv, rect, 1.0);
        if l > 0.0 { art_de(list, casa::LED_ACESO, uv, rect, l); }
    }
}

pub fn xbox_360(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, _) = segoe(atlas, fonts);
    let h = s(82.0);
    let cheia = s(536.0);
    let y = s(ALTURA - 142.0);
    let cy = y + h * 0.5;
    let nasce = if t < 4.0 { freia(entre(t, 0.0, 0.28)) + 0.10 * (entre(t, 0.12, 0.42) * PI).sin() } else { 1.0 - liso(entre(t, 6.0, 6.25)) };
    if nasce <= 0.0 { return; }
    let abre = freia(entre(t, 0.42, 0.80)) * (1.0 - liso(entre(t, 5.62, 5.98)));
    let w = h + (cheia - h) * abre;
    let x = s(LARGURA) * 0.5 - w * 0.5;
    let inicio = list.mark();
    /* AS MEDIDAS são as do aviso "signed in to Xbox LIVE" da dash 17559, filmado a 1080: a
     * cápsula de 96 de alto, chapada em 0x43 e mais escura na beirada, com um halo claro por
     * fora; o disco preto de 88 com o anel de 80; o texto a 110 da ponta, em duas linhas de 36. */
    let m = h / 96.0;
    for (n, a) in [(6.0, 0.06), (4.5, 0.08), (3.0, 0.10), (1.5, 0.16)] {
        list.rect(x - n * m, y - n * m, w + 2.0 * n * m, h + 2.0 * n * m, alpha(BRANCO, a), h * 0.5 + n * m);
    }
    for (n, cor) in [0x363636, 0x393939, 0x3c3c3c, 0x404040, 0x434343].into_iter().enumerate() {
        let e = n as f32 * 1.6 * m;
        list.rect(x + e, y + e, w - 2.0 * e, h - 2.0 * e, rgb(cor), h * 0.5 - e);
    }
    // O botão do guia: o disco preto, o anel de luz e, no meio, a esfera ou a imagem da conquista.
    let cx = x + 50.3 * m;
    let d = 88.0 * m;
    list.rect(cx - d * 0.5, cy - d * 0.5, d, d, rgb(0x010101), d * 0.5);
    let luz = if t < 1.75 {
        // A luz corre pelo anel...
        let corre = t * 7.0;
        std::array::from_fn(|i| (1.0 - (corre - i as f32).rem_euclid(4.0) / 1.6).clamp(0.0, 1.0))
    } else {
        // ...pisca inteira e fica no quadrante do primeiro controle.
        let pisca = (1.0 - entre(t, 1.75, 2.30)) * (0.6 + 0.4 * ((t - 1.75) * 24.0).cos());
        [1.0, pisca, pisca, pisca]
    };
    anel_360(list, cx, cy, 80.0 * m, luz);
    let di = d * 0.66;
    // A esfera e a imagem se revezam: uma encolhe, a outra cresce.
    let esfera = if t < 2.4 { 1.0 - liso(entre(t, 2.18, 2.4)) } else { liso(entre(t, 4.5, 4.72)) };
    let foto = liso(entre(t, 2.4, 2.62)) * (1.0 - liso(entre(t, 4.28, 4.5)));
    figura(list, casa::ESFERA_360, cx, cy, di * 1.04 * esfera, 1.0);
    let k = di * foto;
    imagem(list, icon, casa::TACA, cx - k * 0.5, cy - k * 0.5, k, k * 0.5, 1.0);
    // O texto: as duas linhas no mesmo tamanho, como no console.
    let tx = x + 110.0 * m;
    let clip = [x + h, y, x + w - s(20.0), y + h];
    let max = cheia - 110.0 * m - s(26.0);
    let cor = alpha(rgb(0xe2e2e2), liso(entre(t, 0.78, 1.05)) * (1.0 - liso(entre(t, 5.42, 5.62))));
    linha(list, normal, tx, y + 31.0 * m, TITULO, cor, 29.0 * m, max, clip);
    let nome = match pontos(earned) { Some(g) => format!("{g}G - {}", earned.title), None => earned.title.clone() };
    linha(list, normal, tx, y + 67.0 * m, &nome, cor, 29.0 * m, max, clip);
    list.scale_from(inicio, s(LARGURA) * 0.5, cy, nasce);
    list.shift_fade(inicio, 0.0, 0.0, liso(entre(t, 0.0, 0.08)) * (1.0 - liso(entre(t, 6.12, 6.26))));
}

/* ------------------------------------------------------------------------ */
/* PlayStation 5                                                             */
/* ------------------------------------------------------------------------ */

/// No alto à direita, como no console: um cartão escuro e translúcido, a imagem, o nome e o
/// troféu, que chega com uma cintilação.
pub fn playstation(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let fim = Estilo::Playstation.duracao();
    let (w, h, r) = (s(470.0), s(100.0), s(14.0));
    let entra = freia(entre(t, 0.0, 0.50));
    let sai = liso(entre(t, fim - 0.40, fim));
    let x = s(LARGURA - 40.0) - w + s(46.0) * (1.0 - entra) + s(30.0) * sai;
    let y = s(36.0);
    let inicio = list.mark();
    sombra(list, x, y, w, h, r, 0.80, scale);
    list.rect(x, y, w, h, alpha(rgb(0x1b1e24), 0.95), r);
    list.ramp(x, y, w, h, alpha(rgb(0x3b4252), 0.40), alpha(rgb(0x1b1e24), 0.0), r);
    list.bordered(x, y, w, h, alpha(rgb(0), 0.0), alpha(BRANCO, 0.13), s(1.2), r);
    let di = s(72.0);
    let (ix, iy) = (x + s(14.0), y + (h - di) * 0.5);
    let ki = liso(entre(t, 0.18, 0.50));
    list.rect(ix, iy, di, di, alpha(rgb(0x0e1014), ki), s(8.0));
    imagem(list, icon, casa::TROFEU, ix, iy, di, s(8.0), ki);
    // O troféu, à direita.
    let (px, py) = (x + w - s(44.0), y + h * 0.5);
    let kt = mola((t - 0.55) / 0.65).max(0.0);
    list.glow(px, py, s(46.0), s(46.0), alpha(rgb(0xf0c45a), 0.30 * kt.min(1.0) * (0.8 + 0.2 * (t * 3.0).sin())));
    figura(list, casa::TACA_DE_OURO, px, py, s(54.0) * kt, liso(entre(t, 0.55, 0.70)));
    for (de, dx, dy, lado) in [(0.95, 13.0, -17.0, 34.0), (1.35, -15.0, -4.0, 22.0), (3.10, 10.0, -14.0, 28.0)] {
        let p = entre(t, de, de + 0.65);
        figura(list, casa::BRILHO, px + s(dx), py + s(dy), s(lado) * (0.5 + 0.5 * p), (p * PI).sin().powi(2));
    }
    let tx = ix + di + s(16.0);
    let max = px - s(38.0) - tx;
    let clip = [tx - s(2.0), y, px - s(30.0), y + h];
    let passo = |de: f32| liso(entre(t, de, de + 0.35));
    let desce = |p: f32| s(8.0) * (1.0 - p);
    let (a, b, c) = (passo(0.30), passo(0.38), passo(0.46));
    linha(list, normal, tx, y + folga(earned, scale) + s(24.0) + desce(a), "Você conquistou um troféu!", alpha(rgb(0xb9c0cc), a), s(16.0), max, clip);
    linha(list, forte, tx, y + folga(earned, scale) + s(49.0) + desce(b), &earned.title, alpha(BRANCO, b), s(21.0), max, clip);
    linha(list, normal, tx, y + s(75.0) + desce(c), &earned.description, alpha(rgb(0xb9c0cc), c), s(16.0), max, clip);
    list.shift_fade(inicio, 0.0, 0.0, liso(entre(t, 0.0, 0.30)) * (1.0 - sai));
}

/* ------------------------------------------------------------------------ */
/* Steam                                                                     */
/* ------------------------------------------------------------------------ */

/// Sobe da borda de baixo, encostada no canto, no azul da Steam.
pub fn steam(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let fim = Estilo::Steam.duracao();
    let (w, h) = (s(400.0), s(96.0));
    let azul = rgb(0x66c0f4);
    let fora = 1.0 - freia(entre(t, 0.0, 0.45)) + liso(entre(t, fim - 0.40, fim));
    let x = s(LARGURA) - w - s(12.0);
    let y = s(ALTURA) - h - s(12.0) + (h + s(16.0)) * fora;
    sombra(list, x, y, w, h, s(4.0), 0.80, scale);
    list.ramp(x, y, w, h, rgb(0x22364a), rgb(0x141c27), s(4.0));
    list.glow(x + s(52.0), y + h * 0.5, s(50.0), h * 0.5, alpha(azul, 0.20 + 0.08 * (t * 2.2).sin()));
    let (corre, a) = (freia(entre(t, 0.35, 1.0)), 1.0 - 0.45 * liso(entre(t, 1.0, 2.0)));
    list.ramp(x, y, w * corre, s(2.5), alpha(azul, a), alpha(rgb(0x4b8bf5), a), 0.0);
    reflexo(list, x, x + w, y + s(2.5), h - s(2.5), entre(t, 0.75, 1.75), s(90.0), azul, 0.22);
    let di = s(66.0);
    let (ix, iy) = (x + s(15.0), y + (h - di) * 0.5 + s(1.0));
    let k = freia(entre(t, 0.30, 0.65));
    list.bordered(ix - s(2.0), iy - s(2.0), di + s(4.0), di + s(4.0), alpha(rgb(0x0e141b), k), alpha(azul, 0.75 * k), s(1.5), s(3.0));
    imagem(list, icon, casa::TROFEU, ix, iy, di, s(2.0), k);
    let tx = ix + di + s(15.0);
    let max = x + w - s(16.0) - tx;
    let clip = [tx - s(2.0), y, x + w - s(8.0), (y + h).min(s(ALTURA))];
    let (p, q, r) = (liso(entre(t, 0.45, 0.75)), liso(entre(t, 0.55, 0.85)), liso(entre(t, 0.65, 0.95)));
    linha(list, forte, tx, y + folga(earned, scale) + s(24.0), "Conquista desbloqueada!", alpha(azul, p), s(15.0), max, clip);
    linha(list, forte, tx, y + folga(earned, scale) + s(47.0), &earned.title, alpha(BRANCO, q), s(19.5), max, clip);
    linha(list, normal, tx, y + s(71.0), &earned.description, alpha(rgb(0xa9b7c6), r), s(15.0), max, clip);
}

/* ------------------------------------------------------------------------ */
/* 8 bits                                                                    */
/* ------------------------------------------------------------------------ */

const TACA_8BITS: [&str; 12] = [
    "..########..", "############", "#.#oo####.#.", "#.#oo####.#.", "#.#o#####.#.", ".##o####.##.",
    "..#o####....", "...####.....", "....##......", "....##......", "...####.....", "..######....",
];

/// Uma caixa de diálogo de videogame antigo: moldura de pixels, uma moeda que pula e o texto
/// batido letra a letra. O tempo anda em degraus, como num console de 8 bits.
pub fn oito_bits(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| (x * scale).round();
    let (_, forte) = segoe(atlas, fonts);
    let fim = Estilo::OitoBits.duracao();
    let td = (t * 15.0).floor() / 15.0;
    let u = s(4.0);
    let (w, h) = (s(420.0), s(104.0));
    // Abre em quatro degraus do meio para as pontas, e fecha igual.
    let abre = ((entre(t, 0.0, 0.26) * 4.0).ceil() / 4.0).min(1.0 - (entre(t, fim - 0.26, fim) * 4.0).floor() / 4.0);
    if abre <= 0.0 { return; }
    let x = s(LARGURA - 28.0) - w;
    let y = s(ALTURA - 28.0) - h;
    let (ha, ya) = (((h * abre) / u).round() * u, y + (((h - h * abre) * 0.5) / u).round() * u);
    let (fundo, claro, ouro, escuro) = (rgb(0x16123a), rgb(0xf5f3ff), rgb(0xffd23f), rgb(0xe08e1b));
    list.rect(x + u, ya + u * 2.0, w, ha, alpha(rgb(0), 0.45), 0.0);
    // A moldura com os cantos comidos.
    list.rect(x + u, ya, w - 2.0 * u, ha, claro, 0.0);
    list.rect(x, ya + u, w, (ha - 2.0 * u).max(0.0), claro, 0.0);
    list.rect(x + u, ya + u, w - 2.0 * u, (ha - 2.0 * u).max(0.0), fundo, 0.0);
    if abre < 1.0 { return; }
    for (cx, cy) in [(x + u, y + u), (x + w - 2.0 * u, y + u), (x + u, y + h - 2.0 * u), (x + w - 2.0 * u, y + h - 2.0 * u)] {
        list.rect(cx, cy, u, u, claro, 0.0);
    }
    // A imagem da conquista, ou a taça de pixels; ela entra piscando.
    let di = s(68.0);
    let (ix, iy) = (x + s(20.0), y + ((h - di) * 0.5).round());
    if t > 0.8 || (td * 15.0).round() as i32 % 2 == 0 {
        if icon >= 0 {
            list.rect(ix - u, iy - u, di + 2.0 * u, di + 2.0 * u, ouro, 0.0);
            imagem(list, icon, casa::TROFEU, ix, iy, di, 0.0, 1.0);
        } else {
            let p = (di / 12.0).floor();
            for (j, l) in TACA_8BITS.iter().enumerate() {
                for (i, c) in l.bytes().enumerate() {
                    let cor = match c { b'#' => if i > 6 { escuro } else { ouro }, b'o' => claro, _ => continue };
                    list.rect(ix + i as f32 * p, iy + j as f32 * p, p, p, cor, 0.0);
                }
            }
        }
    }
    let tx = ix + di + s(20.0);
    let max = x + w - s(18.0) - tx;
    let clip = [tx - s(2.0), y, x + w - u * 2.0, y + h];
    let mut bate = |de: f32, por_s: f32, texto: &str, cy: f32, px: f32, cor: Color, max: f32| {
        let texto = forte.elide(texto, max * forte.px as f32 / px);
        let parte: String = texto.chars().take(((t - de).max(0.0) * por_s) as usize).collect();
        clipped_text(list, forte, tx, cy - px * 0.68, &parte, cor, clip, px / forte.px as f32);
    };
    bate(0.45, 45.0, "CONQUISTA!", y + folga(earned, scale).round() + s(27.0), s(15.0), ouro, max);
    bate(0.75, 40.0, &earned.title, y + folga(earned, scale).round() + s(52.0), s(20.0), claro, max);
    bate(1.35, 55.0, &earned.description, y + s(78.0), s(15.0), rgb(0xb5aee6), max - s(20.0));
    // A moeda pula do alto da caixa e o valor sobe com ela.
    if let Some(g) = pontos(earned) {
        let p = entre(td, 0.9, 1.7);
        let mx = x + w - s(44.0);
        if p > 0.0 && p < 1.0 {
            let alto = y - s(6.0) - (((p * PI).sin() * s(34.0)) / u).round() * u;
            let giro = [6.0, 4.0, 1.0, 4.0][(td * 15.0).round() as usize % 4];
            let (mw, mh) = (giro * u * 0.9, u * 6.0);
            list.rect(mx - mw * 0.5, alto - mh, mw, mh, ouro, 0.0);
            if giro > 2.0 { list.rect(mx - u * 0.5, alto - mh + u * 1.5, u, u * 3.0, escuro, 0.0); }
        } else if p >= 1.0 {
            let texto = format!("+{g}G");
            let k = s(20.0) / forte.px as f32;
            let lw = forte.measure(&texto) * k;
            let sobe = ((freia(entre(td, 1.7, 2.0)) * s(12.0)) / u).round() * u;
            let a = 1.0 - (entre(t, fim - 1.0, fim - 0.7) * 3.0).floor() / 3.0;
            for (d, cor) in [(u * 0.5, rgb(0)), (0.0, ouro)] {
                list.text_scaled(forte, x + w - s(16.0) - lw + d, y - s(22.0) - sobe + d, &texto, alpha(cor, a), k);
            }
        }
    }
    // A setinha que pisca quando o texto acaba.
    if t > 2.4 && (t * 2.5) as i32 % 2 == 0 {
        for i in 0..3 {
            let l = (5 - 2 * i) as f32 * u * 0.75;
            list.rect(x + w - s(22.0) - l * 0.5, y + h - s(22.0) + i as f32 * u * 0.75, l, u * 0.75, claro, 0.0);
        }
    }
}

/* ------------------------------------------------------------------------ */
/* Constelação                                                               */
/* ------------------------------------------------------------------------ */

/// As estrelas da taça, no quadrado de 0 a 1, e as linhas entre elas.
const ESTRELAS: [[f32; 2]; 11] = [[0.28, 0.16], [0.72, 0.16], [0.90, 0.24], [0.80, 0.46], [0.63, 0.55], [0.50, 0.64], [0.37, 0.55], [0.20, 0.46], [0.10, 0.24], [0.34, 0.88], [0.66, 0.88]];
const LINHAS: [[usize; 2]; 12] = [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [5, 6], [6, 7], [7, 8], [8, 0], [5, 9], [9, 10], [10, 5]];

/// Um pedaço de céu: as estrelas acendem e se ligam no desenho de uma taça, que vira a imagem.
pub fn constelacao(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let fim = Estilo::Constelacao.duracao();
    let (w, h, r) = (s(460.0), s(112.0), s(26.0));
    let entra = liso(entre(t, 0.0, 0.50));
    let sai = liso(entre(t, fim - 0.60, fim));
    let x = s(LARGURA - 28.0) - w;
    let y = s(ALTURA - 30.0) - h + s(14.0) * (1.0 - entra) - s(8.0) * sai;
    let inicio = list.mark();
    let azul = rgb(0x8fb8ff);
    sombra(list, x, y, w, h, r, 0.85, scale);
    list.rect(x, y, w, h, rgb(0x0a1030), r);
    list.ramp(x, y, w, h, alpha(rgb(0x2b1d5c), 0.85), alpha(rgb(0x07142e), 0.0), r);
    // A nebulosa, devagar.
    for (i, (cor, fx, fy)) in [(rgb(0x7a4dd8), 0.30, 0.45), (rgb(0x2e7fd6), 0.72, 0.55), (rgb(0xd2559c), 0.52, 0.48)].into_iter().enumerate() {
        list.glow(x + w * (fx + 0.05 * (t * 0.5 + i as f32 * 2.0).sin()), y + h * fy, w * 0.20, h * 0.42, alpha(cor, 0.20));
    }
    for i in 0..46u32 {
        let (px, py) = (x + s(12.0) + (w - s(24.0)) * sorte(i * 3 + 1), y + s(9.0) + (h - s(18.0)) * sorte(i * 3 + 2));
        let pisca = 0.35 + 0.65 * (0.5 + 0.5 * (t * (1.2 + 2.0 * sorte(i + 90)) + i as f32).sin());
        let d = s(1.2 + 1.6 * sorte(i * 3 + 3));
        list.rect(px, py, d, d, alpha(BRANCO, 0.55 * pisca * liso(entre(t, sorte(i) * 0.6, sorte(i) * 0.6 + 0.4))), d * 0.5);
    }
    list.glass(x, y, w, h, alpha(rgb(0), 0.0), alpha(azul, 0.55), s(1.2), r);
    // A taça que se liga estrela por estrela.
    let lado = s(84.0);
    let (ox, oy) = (x + s(20.0), y + (h - lado) * 0.5);
    let vira = if icon >= 0 { liso(entre(t, 1.75, 2.15)) } else { 0.0 };
    let ceu = 1.0 - vira;
    let em = |i: usize| (ox + ESTRELAS[i][0] * lado, oy + ESTRELAS[i][1] * lado);
    if ceu > 0.0 {
        for (n, [a, b]) in LINHAS.into_iter().enumerate() {
            let p = entre(t, 0.45 + n as f32 * 0.085, 0.60 + n as f32 * 0.085);
            if p <= 0.0 { continue; }
            let ((ax, ay), (bx, by)) = (em(a), em(b));
            let passos = ((bx - ax).hypot(by - ay) / s(1.6)).ceil().max(1.0);
            for k in 0..=(passos * p) as usize {
                let f = k as f32 / passos;
                let d = s(1.7);
                list.rect(ax + (bx - ax) * f - d * 0.5, ay + (by - ay) * f - d * 0.5, d, d, alpha(azul, 0.62 * ceu), d * 0.5);
            }
        }
        for i in 0..ESTRELAS.len() {
            let (px, py) = em(i);
            let p = mola((t - 0.35 - i as f32 * 0.09) / 0.5).max(0.0);
            figura(list, casa::BRILHO, px, py, s(19.0) * p * (0.85 + 0.15 * (t * 4.0 + i as f32).sin()), ceu);
        }
    }
    if icon >= 0 {
        let luz = (entre(t, 1.60, 2.20) * PI).sin();
        let di = s(76.0) * (0.86 + 0.14 * vira);
        let (cx, cy) = (ox + lado * 0.5, y + h * 0.5);
        list.glow(cx, cy, lado * 0.62, lado * 0.62, alpha(azul, 0.45 * vira + 0.4 * luz));
        imagem(list, icon, casa::TROFEU, cx - di * 0.5, cy - di * 0.5, di, di * 0.5, vira);
        list.bordered(cx - di * 0.5, cy - di * 0.5, di, di, alpha(rgb(0), 0.0), alpha(azul, 0.85 * vira), s(1.6), di * 0.5);
        // Uma estrela em órbita da imagem.
        let g = t * 1.5;
        figura(list, casa::BRILHO, cx + di * 0.53 * g.cos(), cy + di * 0.53 * g.sin(), s(17.0), vira);
    }
    // A estrela cadente.
    let c = entre(t, 2.55, 3.15);
    if c > 0.0 && c < 1.0 {
        let (hx, hy) = (x + w * (0.34 + 0.60 * c), y + s(9.0) + h * 0.30 * c);
        let a = (c * PI).sin();
        let queda = (h * 0.30) / (w * 0.60);
        for k in 0..18 {
            let f = k as f32 / 18.0;
            let d = s(3.2) * (1.0 - f);
            list.rect(hx - s(74.0) * f - d * 0.5, hy - s(74.0) * f * queda - d * 0.5, d, d, alpha(BRANCO, a * (1.0 - f) * 0.8), d * 0.5);
        }
        figura(list, casa::BRILHO, hx, hy, s(20.0), a);
    }
    let tx = ox + lado + s(18.0);
    let max = x + w - s(22.0) - tx;
    let clip = [tx - s(2.0), y, x + w - s(12.0), y + h];
    let (p, q, z) = (liso(entre(t, 1.10, 1.60)), liso(entre(t, 1.25, 1.75)), liso(entre(t, 1.40, 1.90)));
    let rotulo = match pontos(earned) { Some(g) => format!("{TITULO}  ·  {g}G"), None => TITULO.to_string() };
    linha(list, forte, tx, y + folga(earned, scale) + s(30.0), &rotulo, alpha(azul, p), s(15.0), max, clip);
    linha(list, forte, tx, y + folga(earned, scale) + s(56.0), &earned.title, alpha(BRANCO, q), s(21.0), max, clip);
    linha(list, normal, tx, y + s(82.0), &earned.description, alpha(rgb(0xc3cdec), z), s(16.0), max, clip);
    list.shift_fade(inicio, 0.0, 0.0, entra * (1.0 - sai));
}

/* ------------------------------------------------------------------------ */
/* Holograma                                                                 */
/* ------------------------------------------------------------------------ */

/// Um projetor acende embaixo e o painel aparece na luz, com linhas de varredura e falhas.
pub fn holograma(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let fim = Estilo::Holograma.duracao();
    let ciano = rgb(0x5cecff);
    let (w, h) = (s(440.0), s(104.0));
    let x = s(LARGURA - 34.0) - w;
    let y = s(16.0);
    let base = s(ALTURA - 14.0);
    let cx = x + w * 0.5;
    let liga = liso(entre(t, 0.0, 0.35)) * (1.0 - liso(entre(t, fim - 0.25, fim)));
    // O sinal falha enquanto firma, e mais uma vez no meio.
    let ruim = t < 0.95 || (3.05..3.20).contains(&t);
    let ruido = sorte((t * 30.0) as u32 + 11);
    let falha = if ruim { 0.50 + 0.50 * ruido } else { 0.95 + 0.05 * (t * 40.0).sin() };
    let treme = if ruim { s(9.0) * (sorte((t * 30.0) as u32 + 57) - 0.5) } else { 0.0 };
    // A fonte de luz.
    list.glow(cx, base, s(120.0), s(13.0), alpha(ciano, 0.55 * liga));
    list.glow(cx, base, s(44.0), s(6.0), alpha(BRANCO, 0.85 * liga));
    let sobe = freia(entre(t, 0.12, 0.55)) * (1.0 - liso(entre(t, fim - 0.55, fim - 0.20)));
    let alto = (base - y - h * 0.35) * sobe;
    art(list, casa::FACHO, [cx - w * 0.62 * sobe, base - alto, w * 1.24 * sobe, alto], 0.55 * falha * liga);
    let abre = freia(entre(t, 0.40, 0.85)) * (1.0 - liso(entre(t, fim - 0.60, fim - 0.30)));
    if abre <= 0.02 { return; }
    let inicio = list.mark();
    let ha = h * abre;
    let ya = y + (h - ha) * 0.5;
    let px = x + treme;
    list.rect(px, ya, w, ha, alpha(rgb(0x04262e), 0.86), s(5.0));
    list.ramp(px, ya, w, ha, alpha(ciano, 0.20), alpha(rgb(0x2b7bff), 0.14), s(5.0));
    list.bordered(px, ya, w, ha, alpha(ciano, 0.0), alpha(ciano, 0.80), s(1.4), s(5.0));
    // Os quatro cantos marcados.
    for (qx, qy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (l, e) = (s(18.0), s(3.0));
        let (bx, by) = (px - e + (w + 2.0 * e) * qx, ya - e + (ha + 2.0 * e) * qy);
        list.rect(bx - l * qx, by - e * qy, l, e, ciano, 0.0);
        list.rect(bx - e * qx, by - l * qy, e, l, ciano, 0.0);
    }
    if abre > 0.8 {
        let di = s(74.0);
        let (ix, iy) = (px + s(16.0), y + (h - di) * 0.5);
        let k = liso(entre(t, 0.75, 1.0));
        imagem(list, icon, casa::TACA, ix, iy, di, s(3.0), 0.92 * k);
        list.rect(ix, iy, di, di, alpha(ciano, 0.20 * k), s(3.0));
        let tx = ix + di + s(18.0);
        let max = px + w - s(18.0) - tx;
        let clip = [tx - s(6.0), y, px + w - s(6.0), y + h];
        let rotulo = match pontos(earned) { Some(g) => format!("CONQUISTA DESBLOQUEADA  +{g}G"), None => "CONQUISTA DESBLOQUEADA".to_string() };
        let (p, q, z) = (entre(t, 0.80, 1.05), entre(t, 0.92, 1.20), entre(t, 1.05, 1.35));
        // As cores separadas nas bordas do nome: a lente do projetor.
        let ab = s(1.5) + s(5.0) * (1.0 - q) + treme.abs() * 0.4;
        linha(list, forte, tx, y + folga(earned, scale) + s(25.0), &rotulo, alpha(ciano, p), s(14.0), max, clip);
        linha(list, forte, tx - ab, y + folga(earned, scale) + s(52.0), &earned.title, alpha(rgb(0xff3b6b), 0.45 * q), s(21.0), max, clip);
        linha(list, forte, tx + ab, y + folga(earned, scale) + s(52.0), &earned.title, alpha(rgb(0x2f7bff), 0.60 * q), s(21.0), max, clip);
        linha(list, forte, tx, y + folga(earned, scale) + s(52.0), &earned.title, alpha(rgb(0xeafdff), q), s(21.0), max, clip);
        linha(list, normal, tx, y + s(79.0), &earned.description, alpha(rgb(0xa5e8f2), z), s(16.0), max, clip);
    }
    // As linhas de varredura e a barra que desce.
    let mut ly = ya + s(2.0);
    while ly < ya + ha - s(2.0) {
        list.rect(px + s(2.0), ly, w - s(4.0), s(1.0), alpha(rgb(0x00141a), 0.34), 0.0);
        ly += s(4.0);
    }
    list.rect(px + s(2.0), ya + (ha - s(12.0)).max(0.0) * (t * 0.55).fract(), w - s(4.0), s(12.0).min(ha), alpha(ciano, 0.10), 0.0);
    list.shift_fade(inicio, 0.0, 0.0, falha * liga);
}

/* ------------------------------------------------------------------------ */
/* Festa                                                                     */
/* ------------------------------------------------------------------------ */

/// Os dois canhões de confete nos cantos do cartão (`x`, `y`, `w`, `h`). Um terço das peças cai
/// na frente dele, o resto atrás.
fn confete(list: &mut QuadList, [x, y, w, h]: [f32; 4], t: f32, scale: f32, frente: bool, some: f32) {
    let s = |v: f32| v * scale;
    for i in (0..84u32).filter(|i| (i % 3 == 0) == frente) {
        let v = t - if i % 7 == 0 { 0.9 } else { 0.28 } - sorte(i) * 0.12;
        let a = (1.0 - liso(entre(v, 1.7, 2.6))) * some;
        if v <= 0.0 || a <= 0.0 { continue; }
        let fase = i as f32;
        // O arremesso perde força no ar, e a peça passa a cair devagar.
        let ar = 1.0 - (-2.6 * v).exp();
        let (canto, lado) = if i % 2 == 0 { (x + s(8.0), 1.0) } else { (x + w - s(8.0), -1.0) };
        let px = canto + lado * s(20.0 + 250.0 * sorte(i + 200)) * ar + s(9.0) * (v * 3.0 + fase).sin();
        let py = y + h * 0.75 - s(70.0 + 130.0 * sorte(i + 400)) * ar + s(34.0) * v * v;
        let d = s(17.0 + 7.0 * sorte(i + 800));
        // Virando no ar: a altura encolhe e volta.
        let alto = d * (0.35 + 0.65 * (v * (6.0 + 4.0 * sorte(i + 900)) + fase).cos().abs());
        let (giro, cor) = ((v * (5.0 + 5.0 * sorte(i + 600)) + fase) as usize % 4, i as usize / 2 % 4);
        let (u, z) = (giro as f32 / 4.0, cor as f32 / 4.0);
        art_de(list, casa::CONFETES, [u + 0.005, z + 0.005, u + 0.245, z + 0.245], [px - d * 0.5, py - alto * 0.5, d, alto], a);
    }
}

/// Um cartão claro e dois canhões de confete.
pub fn festa(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |x: f32| x * scale;
    let (normal, forte) = segoe(atlas, fonts);
    let fim = Estilo::Festa.duracao();
    let (w, h, r) = (s(430.0), s(100.0), s(22.0));
    let sai = liso(entre(t, fim - 0.35, fim));
    let k = mola(t / 0.65).max(0.0) * (1.0 - 0.15 * sai);
    let x = s(LARGURA - 56.0) - w;
    let y = s(ALTURA - 34.0) - h;
    confete(list, [x, y, w, h], t, scale, false, 1.0 - sai);
    let inicio = list.mark();
    sombra(list, x, y, w, h, r, 0.70, scale);
    list.rect(x, y, w, h, rgb(0xfdfcf8), r);
    list.ramp(x, y, w, h, alpha(rgb(0xffe08a), 0.55), alpha(rgb(0xffb4c4), 0.35), r);
    // A imagem numa medalha colorida que balança.
    let d = s(76.0) * (1.0 + 0.05 * (t * 7.0).sin() * (-0.9 * t).exp());
    let (mx, my) = (x + s(56.0), y + h * 0.5);
    let cores = [rgb(0xff5a5f), rgb(0xffc83d), rgb(0x3ddc97), rgb(0x4aa8ff)];
    let passo = t * 0.8;
    let aro = mix_color(cores[passo as usize % 4], cores[(passo as usize + 1) % 4], liso(passo.fract()));
    list.rect(mx - d * 0.5, my - d * 0.5, d, d, aro, d * 0.5);
    let di = d - s(9.0);
    list.rect(mx - di * 0.5, my - di * 0.5, di, di, rgb(0xfff6dd), di * 0.5);
    let lado = if icon >= 0 { di } else { di * 0.74 };
    imagem(list, icon, casa::TACA_DE_OURO, mx - lado * 0.5, my - lado * 0.5, lado, lado * 0.5, 1.0);
    let tx = mx + d * 0.5 + s(17.0);
    let max = x + w - s(24.0) - tx;
    let clip = [tx - s(2.0), y, x + w - s(12.0), y + h];
    let pulo = |de: f32| mola((t - de) / 0.55).max(0.0);
    let salta = |p: f32| s(12.0) * (1.0 - p);
    let rotulo = match pontos(earned) { Some(g) => format!("Boa! Conquista de {g}G"), None => "Boa! Conquista nova".to_string() };
    let (p, q, z) = (pulo(0.30), pulo(0.40), pulo(0.50));
    linha(list, forte, tx, y + folga(earned, scale) + s(26.0) + salta(p), &rotulo, alpha(rgb(0xd9344a), p.min(1.0)), s(15.0), max, clip);
    linha(list, forte, tx, y + folga(earned, scale) + s(51.0) + salta(q), &earned.title, alpha(rgb(0x23222b), q.min(1.0)), s(21.0), max, clip);
    linha(list, normal, tx, y + s(76.0) + salta(z), &earned.description, alpha(rgb(0x5a5866), z.min(1.0)), s(16.0), max, clip);
    list.scale_from(inicio, x + w * 0.5, y + h * 0.5, k);
    list.shift_fade(inicio, 0.0, 0.0, liso(entre(t, 0.0, 0.12)) * (1.0 - sai));
    confete(list, [x, y, w, h], t, scale, true, 1.0 - sai);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_desenhos_de_pontos_sao_validos() {
        assert!(ESTRELAS.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
        assert!(LINHAS.iter().flatten().all(|&i| i < ESTRELAS.len()));
        assert!(TACA_8BITS.iter().all(|l| l.len() == 12));
        assert!((0..500).map(sorte).all(|v| (0.0..=1.0).contains(&v)));
    }

    #[test]
    fn os_pontos_so_aparecem_quando_o_xbox_confirmou() {
        let mut e = Earned { key: String::new(), title: String::new(), description: String::new(), icon_url: String::new(),
            xbox_title: None, xbox_account: String::new(), xbox_confirmed: false, gamerscore: 25 };
        assert_eq!(pontos(&e), None);
        e.xbox_confirmed = true;
        assert_eq!(pontos(&e), Some(25));
        e.gamerscore = 0;
        assert_eq!(pontos(&e), None);
    }
}
