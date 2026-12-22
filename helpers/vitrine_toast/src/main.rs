//! vitrine_toast: a notificação de conquista feita com o Rune.
//!
//!     vitrine_toast --estilo metal|neon|faiscas --titulo "..." --descricao "..."
//!                   --pontos 25 --xbox 1 --icone https://...jpg
//!
//! Abre um overlay de borda do Rune (transparente, por cima de tudo, sem foco e sem
//! clique) no canto de baixo à direita, anima e sai sozinho. Os efeitos são camadas do
//! rune-fx desenhadas pelo compositor em `gfx.rs`.
// Sem console: a Vitrine chama o ajudante a cada conquista, e um console piscaria por cima do jogo.
#![windows_subsystem = "windows"]
mod gfx;

use gfx::*;
use rune::tok::TextStyle;
use rune::{Color, Cx, El, el, text};

const LARGURA: f32 = 440.0;
const ALTURA: f32 = 170.0;
const DURACAO: f32 = 5.2;
const SAIDA: f32 = 4.35;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Estilo {
    #[default]
    Metal,
    Neon,
    Faiscas,
    Lava,
    Ouro,
    Vitral,
    Mare,
    Chamas,
}

#[derive(Default)]
pub struct Toast {
    t: f64,
    estilo: Estilo,
    titulo: String,
    descricao: String,
    pontos: u32,
    xbox: bool,
    bytes: Option<Vec<u8>>,
    icone: Option<rune::Image>,
    /// `--fundo x.png`: o que fica atrás, só nas gravações (scripts/gravar-galeria.py).
    bytes_fundo: Option<Vec<u8>>,
    fundo: Option<rune::Image>,
}

fn arg(nome: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2).find(|p| p[0] == nome).map(|p| p[1].clone())
}

fn baixar(endereco: &str) -> Option<Vec<u8>> {
    if !endereco.starts_with("http") {
        return std::fs::read(endereco).ok();
    }
    let resposta = ureq::get(endereco).timeout(std::time::Duration::from_secs(4)).call().ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resposta.into_reader(), &mut bytes).ok()?;
    Some(bytes)
}

/* ------------------------------------------------------------------ */
/* Curvas                                                              */
/* ------------------------------------------------------------------ */

fn mola(x: f32) -> f32 {
    if x <= 0.0 { 0.0 } else if x >= 1.8 { 1.0 } else { 1.0 - (-6.5 * x).exp() * (9.5 * x).cos() }
}
fn liso(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn entre(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
/// Cor em hexadecimal sRGB, convertida para a luz linear em que o Rune mistura.
fn c(hex: u32, a: f32) -> Color {
    let lin = |v: u32| {
        let x = v as f32 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    Color { r: lin((hex >> 16) & 255), g: lin((hex >> 8) & 255), b: lin(hex & 255), a }
}
fn fx(tipo: u32, d: [f32; 4]) -> El {
    rune::effect(tipo).effect_data(d)
}

/* ------------------------------------------------------------------ */
/* Peças comuns                                                        */
/* ------------------------------------------------------------------ */

/// O ícone redondo. Entra por escala (`d`), nunca por transparência: uma imagem
/// semitransparente perde o recorte redondo e aparece quadrada.
fn icone(s: &Toast, x: f32, y: f32, d: f32, a: f32) -> El {
    let d = if a < 0.5 { 0.0 } else { d };
    let base = el().key("icone").absolute(x, y).size(d, d).radius(d * 0.5);
    match &s.icone {
        Some(img) => base.pixels(img.pixels()),
        None => base.fill(c(0x0b0f17, 1.0)).child(
            text("★").font(TextStyle::new(d * 0.42, 700.0)).color(c(0xffc857, 1.0)).absolute(d * 0.29, d * 0.2),
        ),
    }
}

/// Rótulo, nome e descrição, cada um subindo com seu atraso.
fn textos(s: &Toast, x: f32, y: f32, largura: f32, p: [f32; 3], rotulo: Color) -> Vec<El> {
    textos_cores(s, x, y, largura, p, [rotulo, c(0xf4f6fb, 1.0), c(0xc9d1dc, 1.0)])
}

/// O mesmo bloco, com as três cores escolhidas (texto escuro sobre o ouro, por exemplo).
fn textos_cores(s: &Toast, x: f32, y: f32, largura: f32, p: [f32; 3], cores: [Color; 3]) -> Vec<El> {
    let [rotulo, titulo, corpo] = cores;
    vec![
        text("CONQUISTA DESBLOQUEADA").font(TextStyle::new(10.5, 700.0)).color(rotulo)
            .absolute(x, y + 8.0 * (1.0 - p[0])).opacity(p[0]),
        text(s.titulo.clone()).font(TextStyle::new(16.0, 700.0)).color(titulo)
            .single_line().truncate().w(largura)
            .absolute(x, y + 15.0 + 10.0 * (1.0 - p[1])).opacity(p[1]),
        text(s.descricao.clone()).font(TextStyle::new(13.5, 400.0)).color(corpo)
            .single_line().truncate().w(largura)
            .absolute(x, y + 37.0 + 12.0 * (1.0 - p[2])).opacity(p[2]),
    ]
}

fn selo(s: &Toast, direita: f32, y: f32, p: f32, cor: u32, contar: f32) -> Option<El> {
    if !s.xbox {
        return None;
    }
    let n = (s.pontos as f32 * contar).round() as u32;
    let w = 30.0 + 9.0 * format!("{}G", s.pontos).len() as f32;
    Some(
        el().key("selo").absolute(direita - w, y).size(w, 24.0).radius(12.0).fill(c(cor, 1.0)).scale(mola(p * 1.6).max(0.01)).opacity(liso(p * 3.0))
            .child(text(format!("{n}G")).font(TextStyle::new(13.0, 700.0)).color(c(0xffffff, 1.0)).absolute(12.0, 4.0)),
    )
}

/* ------------------------------------------------------------------ */
/* Metal líquido                                                       */
/* ------------------------------------------------------------------ */

fn metal(s: &Toast, t: f32) -> El {
    let d = 84.0;
    let cheia = 372.0;
    let direita = LARGURA - 28.0;
    let topo = ALTURA - 30.0 - d;
    let sai = liso(entre(t, SAIDA, SAIDA + 0.45));
    let some = liso(entre(t, SAIDA + 0.45, DURACAO));
    let abre = if t < SAIDA { mola((t - 0.65) / 0.85).max(0.0) } else { 1.0 - sai };
    let w = d + (cheia - d) * abre;
    let x0 = direita - w;
    // Na saída a gota encolhe até sumir: efeito não recebe opacidade (vira um quadrado).
    let k = mola(t / 0.6).max(0.0) * (1.0 - some);
    let op = 1.0 - some;
    let mut raiz = el().w(LARGURA).h(ALTURA);
    {
        let corpo = liso((w - d) / 40.0) * op;
        // O contorno de metal líquido, escorrendo, e o vidro escuro dentro.
        raiz = raiz
            .child({
                let aro = if corpo > 0.01 { 1.0 } else { 0.0 };
                fx(METAL, [3.0, 1.2, 0.0, 0.0]).key("aro").absolute(x0 - 3.0, topo - 3.0).size((w + 6.0) * aro, (d + 6.0) * aro).radius((d + 6.0) * 0.5)
            })
            .child(el().absolute(x0, topo).size(w, d).radius(d * 0.5).fill(c(0x0b0f17, 0.93 * corpo)));
        let brilha = if t > 1.4 && t < SAIDA { 0.22 } else { 0.0 };
        raiz = raiz.child(fx(REFLEXO, [brilha, 2.8, 1.8, 0.0]).key("reflexo").absolute(x0, topo).size(w, d).radius(d * 0.5));
        let p = [liso(entre(t, 1.1, 1.5)), liso(entre(t, 1.18, 1.58)), liso(entre(t, 1.26, 1.66))];
        let fade = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.25));
        for e in textos(s, x0 + d + 14.0, topo + 15.0, cheia - d - 70.0, p.map(|v| v * fade * corpo), c(0xdfe6ef, 1.0)) {
            raiz = raiz.child(e);
        }
        if let Some(e) = selo(s, direita - 18.0, topo - 12.0, entre(t, 1.35, 1.9) * fade, 0x107c10, liso(entre(t, 1.45, 2.05))) {
            raiz = raiz.child(e);
        }
    }
    // A gota de metal com o ícone.
    let dk = d * k;
    let gx = x0 + d * 0.5 - dk * 0.5;
    let gy = topo + d * 0.5 - dk * 0.5 - 14.0 * some;
    raiz = raiz
        // Brilho suave e curto: o "aura" passava da borda da janela e aparecia cortado.
        .child(fx(BRILHO, [0.0, 0.0, 0.55 * op * k.min(1.0), 10.0]).key("brilho-gota").absolute(gx, gy).size(dk, dk).radius(dk * 0.5))
        .child(fx(METAL, [0.0, 1.6, 0.0, 0.0]).absolute(gx, gy).size(dk, dk).radius(dk * 0.5))
        .child(icone(s, gx + 7.0 * k, gy + 7.0 * k, (dk - 14.0 * k).max(0.0) * liso(entre(t, 0.3, 0.6)), op));
    raiz.child(fx(FAISCAS, [0.5, 26.0, 3.2, 0.0]).key("faiscas").absolute(gx, gy).size(dk, dk).radius(dk * 0.5))
}

/* ------------------------------------------------------------------ */
/* Neon elétrico                                                       */
/* ------------------------------------------------------------------ */

fn neon(s: &Toast, t: f32) -> El {
    let (w, h, r) = (364.0, 90.0, 22.0);
    let x = LARGURA - 28.0 - w;
    let y = ALTURA - 30.0 - h;
    // Liga como um letreiro: pisca, apaga, firma.
    let liga = if t < 0.08 { 0.0 } else if t < 0.14 { 1.0 } else if t < 0.22 { 0.15 } else if t < 0.3 { 1.0 } else if t < 0.36 { 0.4 } else { 1.0 };
    let some = liso(entre(t, SAIDA + 0.2, DURACAO));
    let op = liga * (1.0 - some);
    let carga = 1.0 - liso(entre(t, 0.4, 1.8));
    let cor = 2.0; // ciano
    let mut raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(BRILHO, [1.0, cor, (0.9 + 0.1 * (t * 3.0).sin()) * op, 16.0]).absolute(x, y).size(w, h).radius(r))
        .child(el().absolute(x, y).size(w, h).radius(r).fill(c(0x070b14, 0.94 * op)))
        .child(fx(ELETRICO, [(0.4 + 1.1 * carga) * op, 0.0, if carga > 0.2 { 1.0 } else { 0.0 }, cor]).absolute(x, y).size(w, h).radius(r));
    let di = 62.0;
    let ix = x + 14.0;
    let iy = y + (h - di) * 0.5;
    raiz = raiz
        .child({
            let f = (1.0 - some) * liso(entre(t, 0.3, 0.6));
            let dp = if f > 0.02 { di * f } else { 0.0 };
            fx(PULSO, [0.0, cor, 1.6, if f > 0.02 { 46.0 * f } else { 0.0 }]).key("radar").absolute(ix + (di - dp) * 0.5, iy + (di - dp) * 0.5).size(dp, dp).radius(dp * 0.5)
        })
        .child({
            let f = (1.0 - some) * liso(entre(t, 0.3, 0.6));
            let dp = if f > 0.02 { di * f } else { 0.0 };
            fx(PULSO, [1.0, 4.0, 2.2, if f > 0.02 { 10.0 * f } else { 0.0 }]).key("respira").absolute(ix + (di - dp) * 0.5, iy + (di - dp) * 0.5).size(dp, dp).radius(dp * 0.5)
        })
        .child({
            let k = mola((t - 0.3) / 0.55).max(0.0);
            let dk = di * k;
            icone(s, ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5, dk, op)
        });
    let fade = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.3));
    let p = [liso(entre(t, 0.55, 0.9)), liso(entre(t, 0.63, 0.98)), liso(entre(t, 0.71, 1.06))];
    for e in textos(s, ix + di + 16.0, y + 18.0, w - di - 100.0, p.map(|v| v * fade * op), c(0x22d3ee, 1.0)) {
        raiz = raiz.child(e);
    }
    if let Some(e) = selo(s, x + w - 14.0, y + 12.0, entre(t, 1.0, 1.5) * fade, 0x107c10, liso(entre(t, 1.1, 1.7))) {
        raiz = raiz.child(e);
    }
    raiz
}

/* ------------------------------------------------------------------ */
/* Faíscas                                                             */
/* ------------------------------------------------------------------ */

fn faiscas(s: &Toast, t: f32) -> El {
    let (w, h, r) = (364.0, 92.0, 24.0);
    let x = LARGURA - 28.0 - w;
    let sobe = mola(t / 0.7).max(0.0);
    let some = liso(entre(t, SAIDA + 0.1, DURACAO));
    let y = ALTURA - 30.0 - h + (1.0 - sobe) * 130.0 + 140.0 * some;
    let op = liso(entre(t, 0.0, 0.2)) * (1.0 - some);
    let mut raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(FAISCAS, [-1.0, 18.0, 2.4, 5.0]).absolute(x, y).size(w, h).radius(r))
        .child(fx(MALHA, [2.0, 0.35, 3.0, 0.0]).absolute(x, y).size(w, h).radius(r))
        .child(el().absolute(x, y).size(w, h).radius(r).fill(c(0x050a10, 0.72)));
    let brilha = if t > 1.2 && t < SAIDA { 0.2 } else { 0.0 };
    raiz = raiz.child(fx(REFLEXO, [brilha, 2.8, 1.8, 0.0]).key("reflexo").absolute(x, y).size(w, h).radius(r));
    let di = 64.0;
    let ix = x + 14.0;
    let iy = y + (h - di) * 0.5;
    let ki = mola((t - 0.3) / 0.6).max(0.0);
    let dk = di * ki;
    raiz = raiz
        .child(fx(BRILHO, [2.0, 5.0, 0.8 * op, 20.0]).absolute(ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5).size(dk, dk).radius(dk * 0.5))
        .child(icone(s, ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5, dk, op));
    raiz = raiz.child(fx(FAISCAS, [0.55, 34.0, 3.6, 5.0]).key("estouro").absolute(ix, iy).size(di, di).radius(di * 0.5));
    let fade = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.25));
    let p = [liso(entre(t, 0.6, 0.95)), liso(entre(t, 0.68, 1.03)), liso(entre(t, 0.76, 1.11))];
    for e in textos(s, ix + di + 16.0, y + 19.0, w - di - 100.0, p.map(|v| v * fade * op), c(0xffe29a, 1.0)) {
        raiz = raiz.child(e);
    }
    if let Some(e) = selo(s, x + w - 14.0, y + 12.0, entre(t, 1.0, 1.5) * fade, 0x107c10, liso(entre(t, 1.1, 1.7))) {
        let aparece = liso(entre(t, 1.0, 1.5));
        raiz = raiz.child(fx(BRILHO, [2.0, 5.0, 0.5 * fade * aparece, 10.0]).key("brilho-selo").absolute(x + w - 90.0, y + 12.0).size(76.0, 24.0).radius(12.0)).child(e);
    }
    raiz
}


/* ------------------------------------------------------------------ */
/* Peça comum dos cartões novos: entra subindo de fora, sai descendo     */
/* ------------------------------------------------------------------ */

const CW: f32 = 364.0;
const CH: f32 = 92.0;

/// (x, y, opacidade) do cartão que sobe de fora da janela com mola e desce na saída.
fn sobe_desce(t: f32, h: f32) -> (f32, f32, f32) {
    let x = LARGURA - 28.0 - CW;
    let sobe = mola(t / 0.75).max(0.0);
    let some = liso(entre(t, SAIDA + 0.1, DURACAO));
    let y = ALTURA - 30.0 - h + (1.0 - sobe) * 130.0 + 140.0 * some;
    (x, y, liso(entre(t, 0.0, 0.2)) * (1.0 - some))
}

/// Ícone com brilho, que entra com mola, e o bloco de texto com selo.
fn miolo(mut raiz: El, s: &Toast, t: f32, x: f32, y: f32, h: f32, op: f32, cor_brilho: f32, cores: [Color; 3]) -> El {
    let di = 64.0;
    let ix = x + 14.0;
    let iy = y + (h - di) * 0.5;
    let dk = di * mola((t - 0.3) / 0.6).max(0.0);
    raiz = raiz
        .child(fx(BRILHO, [0.0, cor_brilho, 0.7 * op, 12.0]).key("brilho-icone").absolute(ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5).size(dk, dk).radius(dk * 0.5))
        .child(icone(s, ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5, dk, op));
    let fade = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.25));
    let p = [liso(entre(t, 0.6, 0.95)), liso(entre(t, 0.68, 1.03)), liso(entre(t, 0.76, 1.11))];
    for e in textos_cores(s, ix + di + 16.0, y + (h - 54.0) * 0.5, CW - di - 100.0, p.map(|v| v * fade * op), cores) {
        raiz = raiz.child(e);
    }
    if let Some(e) = selo(s, x + CW - 14.0, y + 12.0, entre(t, 1.0, 1.5) * fade, 0x107c10, liso(entre(t, 1.1, 1.7))) {
        raiz = raiz.child(e);
    }
    raiz
}

fn claro(rotulo: u32) -> [Color; 3] {
    [c(rotulo, 1.0), c(0xf4f6fb, 1.0), c(0xd7dde6, 1.0)]
}

/* ------------------------------------------------------------------ */
/* Lava: bolhas que se fundem, brasas subindo                           */
/* ------------------------------------------------------------------ */

fn lava(s: &Toast, t: f32) -> El {
    let r = 24.0;
    let (x, y, op) = sobe_desce(t, CH);
    let calor = liso(entre(t, 0.2, 0.9)) * (1.0 - liso(entre(t, SAIDA, SAIDA + 0.4)));
    let raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(BRILHO, [0.0, 8.0, 0.4 * calor, 14.0]).key("aura").absolute(x, y).size(CW, CH).radius(r))
        .child(fx(LAVA, [0.0, 0.0, 4.0, 0.0]).key("lava").absolute(x, y).size(CW, CH).radius(r))
        .child(el().key("vidro").absolute(x, y).size(CW, CH).radius(r).fill(c(0x140604, 0.62)))
        .child(fx(FOGO, [3.0, 0.9 * calor, 0.7, 0.0]).key("brasas").absolute(x, y).size(CW, CH).radius(r));
    miolo(raiz, s, t, x, y, CH, op, 8.0, claro(0xffb547))
}

/* ------------------------------------------------------------------ */
/* Troféu de ouro: uma cápsula inteira de ouro líquido                   */
/* ------------------------------------------------------------------ */

fn ouro(s: &Toast, t: f32) -> El {
    let (w, h) = (372.0, 86.0);
    let cx = LARGURA - 28.0 - w * 0.5;
    let cy = ALTURA - 30.0 - h * 0.5;
    // Estoura do centro com mola; na saída, encolhe de volta.
    let k = mola(t / 0.65).max(0.0) * (1.0 - liso(entre(t, SAIDA, SAIDA + 0.6)));
    let (wk, hk) = (w * k, h * k.min(1.0).max(0.0));
    let (x, y) = (cx - wk * 0.5, cy - hk * 0.5);
    let brilha = if t > 1.2 && t < SAIDA { 0.4 } else { 0.0 };
    let mut raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(FAISCAS, [-1.0, 16.0, 2.4, 5.0]).key("poeira").absolute(x, y).size(wk, hk).radius(hk * 0.5))
        .child(fx(BRILHO, [0.0, 5.0, 0.5 * k.min(1.0), 14.0]).key("aura").absolute(x, y).size(wk, hk).radius(hk * 0.5))
        .child(fx(OURO, [1.4, 0.0, 0.0, 0.0]).key("ouro").absolute(x, y).size(wk, hk).radius(hk * 0.5))
        .child(fx(REFLEXO, [brilha, 2.4, 1.6, 0.0]).key("reflexo").absolute(x, y).size(wk, hk).radius(hk * 0.5))
        .child(fx(FAISCAS, [0.45, 40.0, 3.8, 5.0]).key("estouro").absolute(x, y).size(wk, hk).radius(hk * 0.5));
    if k > 0.6 {
        let di = 66.0;
        let ix = x + 10.0;
        let iy = y + (hk - di) * 0.5;
        let dk = di * mola((t - 0.35) / 0.55).max(0.0);
        raiz = raiz
            .child(el().key("moldura").absolute(ix + di * 0.5 - dk * 0.5 - 3.0, iy + di * 0.5 - dk * 0.5 - 3.0).size(dk + 6.0, dk + 6.0).radius((dk + 6.0) * 0.5).fill(c(0x3a2304, 1.0)))
            .child(icone(s, ix + di * 0.5 - dk * 0.5, iy + di * 0.5 - dk * 0.5, dk, 1.0));
        let fade = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.25));
        let p = [liso(entre(t, 0.6, 0.95)), liso(entre(t, 0.68, 1.03)), liso(entre(t, 0.76, 1.11))];
        // Uma placa escura sob o texto: o ouro em movimento por baixo não deixava ler.
        raiz = raiz.child(el().key("placa").absolute(ix + di + 6.0, y + 9.0).size((wk - di - 40.0).max(0.0), hk - 18.0).radius((hk - 18.0) * 0.5).fill(c(0x1a0f02, 0.72 * fade)));
        for e in textos_cores(s, ix + di + 22.0, y + (hk - 54.0) * 0.5, w - di - 120.0, p.map(|v| v * fade), claro(0xffd27a)) {
            raiz = raiz.child(e);
        }
        if let Some(e) = selo(s, x + wk - 22.0, y - 12.0, entre(t, 1.0, 1.5) * fade, 0x107c10, liso(entre(t, 1.1, 1.7))) {
            raiz = raiz.child(e);
        }
    }
    raiz
}

/* ------------------------------------------------------------------ */
/* Vitral: o cartão se monta do centro para fora                         */
/* ------------------------------------------------------------------ */

fn vitral(s: &Toast, t: f32) -> El {
    let r = 20.0;
    let cx = LARGURA - 28.0 - CW * 0.5;
    let y = ALTURA - 30.0 - CH;
    let k = mola((t - 0.05) / 0.8).max(0.0) * (1.0 - liso(entre(t, SAIDA, SAIDA + 0.55)));
    let wk = CW * k;
    let x = cx - wk * 0.5;
    let op = liso(k * 3.0).min(1.0);
    let brilha = if t > 1.2 && t < SAIDA { 0.25 } else { 0.0 };
    let raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(BRILHO, [0.0, 3.0, 0.4 * op, 14.0]).key("aura").absolute(x, y).size(wk, CH).radius(r))
        .child(fx(VITRAL, [0.0, 0.0, 0.0, 0.0]).key("vitral").absolute(x, y).size(wk, CH).radius(r))
        .child(el().key("vidro").absolute(x, y).size(wk, CH).radius(r).fill(c(0x07080d, 0.6)))
        .child(fx(REFLEXO, [brilha, 2.8, 1.8, 0.0]).key("reflexo").absolute(x, y).size(wk, CH).radius(r));
    // O texto só quando o vitral já está montado.
    let pronto = if k > 0.85 { 1.0 } else { 0.0 };
    miolo(raiz, s, t, LARGURA - 28.0 - CW, y, CH, op * pronto, 3.0, claro(0xc4b5fd))
}

/* ------------------------------------------------------------------ */
/* Maré: o cartão se enche de água e as ondas assentam embaixo            */
/* ------------------------------------------------------------------ */

fn mare(s: &Toast, t: f32) -> El {
    let r = 24.0;
    let x = LARGURA - 28.0 - CW + (1.0 - mola(t / 0.7).max(0.0)) * 420.0 + 420.0 * liso(entre(t, SAIDA + 0.45, DURACAO));
    let y = ALTURA - 30.0 - CH;
    // Enche quase tudo, assenta numa faixa embaixo, escoa na saída.
    let cheio = liso(entre(t, 0.3, 1.1)) * 0.92;
    let nivel = if t < 1.3 { cheio } else { 0.92 + (0.34 - 0.92) * liso(entre(t, 1.3, 2.2)) };
    let nivel = nivel * (1.0 - liso(entre(t, SAIDA, SAIDA + 0.45)));
    let agua = CH * nivel;
    let raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(BRILHO, [0.0, 2.0, 0.4, 14.0]).key("aura").absolute(x, y).size(CW, CH).radius(r))
        .child(el().key("vidro").absolute(x, y).size(CW, CH).radius(r).fill(c(0x04101a, 0.94)))
        .child(fx(ONDA, [0.0, 0.0, 0.0, 0.0]).key("agua").absolute(x, y + CH - agua).size(CW, agua).radius(r.min(agua * 0.5)));
    miolo(raiz, s, t, x, y - 8.0, CH, 1.0, 2.0, claro(0x67e8f9))
}

/* ------------------------------------------------------------------ */
/* Chamas: fogo nas bordas, que se apaga na saída                         */
/* ------------------------------------------------------------------ */

fn chamas(s: &Toast, t: f32) -> El {
    let r = 20.0;
    let (x, y, op) = sobe_desce(t, CH);
    let fogo = liso(entre(t, 0.25, 0.9)) * (1.0 - liso(entre(t, SAIDA - 0.3, SAIDA + 0.2)));
    let raiz = el().w(LARGURA).h(ALTURA)
        .child(fx(FOGO, [1.0, 1.0 * fogo, 0.45, 0.0]).key("chamas").absolute(x, y).size(CW, CH).radius(r))
        .child(el().key("vidro").absolute(x, y).size(CW, CH).radius(r).fill(c(0x0d0604, 0.95)))
        .child(fx(FOGO, [3.0, 0.7 * fogo, 0.6, 0.0]).key("brasas").absolute(x, y).size(CW, CH).radius(r));
    miolo(raiz, s, t, x, y, CH, op, 8.0, claro(0xff9a3c))
}

fn view(s: &Toast, _: &mut Cx<Toast>) -> El {
    let t = s.t as f32;
    let aviso = match s.estilo {
        Estilo::Metal => metal(s, t),
        Estilo::Neon => neon(s, t),
        Estilo::Faiscas => faiscas(s, t),
        Estilo::Lava => lava(s, t),
        Estilo::Ouro => ouro(s, t),
        Estilo::Vitral => vitral(s, t),
        Estilo::Mare => mare(s, t),
        Estilo::Chamas => chamas(s, t),
    };
    match &s.fundo {
        Some(img) => el().w(LARGURA).h(ALTURA)
            .child(el().key("fundo").absolute(0.0, 0.0).size(LARGURA, ALTURA).pixels(img.pixels()))
            .child(aviso.absolute(0.0, 0.0)),
        None => aviso,
    }
}

#[derive(Default)]
struct Nada;
fn vazio(_: &Nada, _: &mut Cx<Nada>) -> El {
    el()
}

fn construir() -> Toast {
    let estilo = match arg("--estilo").as_deref() {
        Some("neon") => Estilo::Neon,
        Some("faiscas") => Estilo::Faiscas,
        Some("lava") => Estilo::Lava,
        Some("ouro") => Estilo::Ouro,
        Some("vitral") => Estilo::Vitral,
        Some("mare") => Estilo::Mare,
        Some("chamas") => Estilo::Chamas,
        _ => Estilo::Metal,
    };
    Toast {
        estilo,
        titulo: arg("--titulo").unwrap_or_else(|| "Conquista".into()),
        descricao: arg("--descricao").unwrap_or_default(),
        pontos: arg("--pontos").and_then(|v| v.parse().ok()).unwrap_or(0),
        xbox: arg("--xbox").is_some_and(|v| v == "1"),
        bytes: arg("--icone").and_then(|u| baixar(&u)),
        bytes_fundo: arg("--fundo").and_then(|u| std::fs::read(u).ok()),
        ..Default::default()
    }
}

fn relogio(s: &mut Toast, t: f64, _: &mut rune::Tx) -> bool {
    s.t = t;
    true
}

fn carregar_icone(s: &mut Toast, waker: rune::Waker) {
    if let Some(bytes) = s.bytes.take() {
        s.icone = Some(rune::ImageCache::new(waker.clone()).load(bytes));
    }
    if let Some(bytes) = s.bytes_fundo.take() {
        s.fundo = Some(rune::ImageCache::new(waker).load(bytes));
    }
}

fn main() {
    /* PRÉVIA SEM TELA: com as ferramentas headless do Rune (`--snap x.png --at 1.2`), a
     * notificação vira a janela principal e qualquer instante dela sai em PNG, sem abrir
     * nada na tela de ninguém. */
    if std::env::args().any(|a| matches!(a.as_str(), "--snap" | "--frames" | "--strip" | "--tree")) {
        let spec = rune::AppSpec { poll: Some(relogio), setup: Some(carregar_icone), ..rune::AppSpec::new("Conquista", (LARGURA, ALTURA), construir, view) };
        rune::App::new(spec).compositor(Gfx::default()).run();
        return;
    }
    // Sai sozinho quando a animação acaba, aconteça o que acontecer com a janela.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs_f32(DURACAO + 0.3));
        std::process::exit(0);
    });
    let mut app = rune::App::new(rune::AppSpec::new("Vitrine", (10.0, 10.0), Nada::default, vazio)).windowless().keep_running();
    let spec = rune::OverlaySpec {
        name: "Conquista desbloqueada",
        size: (LARGURA, ALTURA),
        edge: rune::ScreenEdge::Bottom,
        margin: 0.0,
        align: rune::Align::End,
        inset: 0.0,
        interactive: false,
        view,
    }
    .options(rune::OverlayOptions::default())
    .compositor(Gfx::default())
    .poll(relogio)
    .setup(carregar_icone);
    let overlay = app.overlay(spec, construir());
    overlay.show();
    app.run();
}
