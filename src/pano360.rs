//! A prancheta das duas dashes do Xbox 360 (`x360.rs`, a Metro, e `blades.rs`, a das lâminas):
//! as letras, os tempos e o desenho nas medidas do DashX360, de zivvoz.
//!
//! O DashX360 desenha numa tela de 1280×720 e a amplia inteira. Aqui as medidas são as mesmas,
//! e cada coisa é desenhada já no tamanho da tela: a letra sai do atlas no tamanho mais próximo
//! e, em repouso, sem ampliar.

use crate::{
    controller_family::Family,
    controller_glyphs::Button,
    layout::{Fonts, QuadList, UiState},
    library::Library,
    ps5ish::{self, argb, regua, Tela, BRANCO},
    ps5ish_folha::Lugar,
    settings_screen::symbol,
    text::{Atlas, Weight},
    theme::{alpha, Color},
};

/* ------------------------------------------------------------------ */
/* Letras                                                             */
/* ------------------------------------------------------------------ */

/// A Segoe MDL2 do Windows, só com `ICONES`: os desenhos dos blocos quando o pacote não está.
/// Em minúsculas para não se confundir com a dos ícones da casa: para o Windows é a mesma.
pub const GLIFOS: &str = "segoe mdl2 assets";
/// Os desenhos do guia, da fonte da casa (`tungsten-guia.ttf`): o nome dela em caixa alta, para
/// só estes entrarem no tamanho do guia.
pub const DESENHOS: &str = "TUNGSTEN GUIA";
pub(crate) const PESSOA: char = '\u{e020}';
pub(crate) const PESSOAS: char = '\u{e021}';
pub(crate) const CARTA: char = '\u{e022}';
pub(crate) const SINAL: char = '\u{e023}';
pub(crate) const BALAO: char = '\u{e024}';
pub(crate) const ANEL: char = '\u{e025}';
pub(crate) const ANEL_ACESO: char = '\u{e026}';
/// O controle cheio das abas de jogadores, a taça trancada do cartão e a estrela da reputação.
pub(crate) const CONTROLE: char = '\u{e027}';
pub(crate) const TROFEU: char = '\u{e028}';
pub(crate) const ESTRELA: char = '\u{e010}';
/// O disco com o G do gamerscore (o mesmo do tema Xbox).
pub(crate) const G: char = '\u{e00d}';
pub const DO_GUIA: &[char] = &[PESSOA, PESSOAS, CARTA, SINAL, BALAO, ANEL, ANEL_ACESO, CONTROLE, TROFEU, ESTRELA, G];
const NORMAL: &str = "Segoe UI";
const MEIA: &str = "Segoe UI Semibold";
const LEVE: &str = "Segoe UI Light";

/// Os tamanhos que faltam nas do PS5ish, em 1080p. Entram no atlas logo depois delas
/// (`ps5ish::fontes`).
pub(crate) const LETRAS: [(f32, Weight, &str); 15 + DO_METRO] = [
    (23.0, Weight::Normal, NORMAL),
    (28.0, Weight::Normal, NORMAL),
    (30.0, Weight::Normal, NORMAL),
    (33.0, Weight::Normal, NORMAL),
    (36.0, Weight::Normal, NORMAL),
    (40.0, Weight::Normal, NORMAL),
    (30.0, Weight::DemiBold, MEIA),
    (48.0, Weight::DemiBold, MEIA),
    (66.0, Weight::Light, LEVE),
    (84.0, Weight::Normal, GLIFOS),
    (51.0, Weight::Normal, DESENHOS),
    (28.0, Weight::Light, LEVE),
    (30.0, Weight::Light, LEVE),
    (32.0, Weight::Light, LEVE),
    (36.0, Weight::Light, LEVE),
    /* só do Metro (`Fam::Dash` e `Fam::DashLeve`): as medidas do console */
    (28.0, Weight::Normal, NORMAL),
    (30.0, Weight::Normal, NORMAL),
    (35.0, Weight::Normal, NORMAL),
    (44.0, Weight::Normal, NORMAL),
    (48.0, Weight::Normal, NORMAL),
    (51.0, Weight::Normal, NORMAL),
    (38.0, Weight::Light, LEVE),
    (42.0, Weight::Light, LEVE),
    (48.0, Weight::Light, LEVE),
    (36.0, Weight::DemiBold, MEIA),
    (49.0, Weight::DemiBold, MEIA),
];
/// Quantas das de cima são só do Metro: as outras telas não as escolhem, e nada nelas muda.
const DO_METRO: usize = 11;
const ICONE84: usize = ps5ish::QUANTAS + 9;
const DESENHO51: usize = ps5ish::QUANTAS + 10;
const SO_METRO: usize = ps5ish::QUANTAS + LETRAS.len() - DO_METRO;

/// Os desenhos dos blocos.
pub const ICONES: &[char] = &[
    '\u{e958}', '\u{e718}', '\u{e823}', '\u{e716}', '\u{e77b}', '\u{e790}', '\u{e7f4}', '\u{e713}', '\u{e7fc}', '\u{e72e}', '\u{e902}', '\u{e7e8}',
    '\u{e719}', '\u{e714}', '\u{ec4f}', '\u{e71d}', '\u{e721}', '\u{e896}', '\u{e735}', '\u{e8b2}',
    '\u{e76b}', '\u{e70d}', '\u{e70e}',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fam {
    Leve, Normal, Meia, Negrito, Dash, DashLeve,
    /// As dos painéis de lista: lá o console usa corpos quebrados (23,5), sem descer ao inteiro.
    DashPainel, DashForte,
}

/// Uma letra do original: a família e o `FontSize`, na régua de 1280×720.
pub(crate) type Letra = (Fam, f32);

fn tabela() -> &'static [(Fam, f32, usize)] {
    static T: std::sync::OnceLock<Vec<(Fam, f32, usize)>> = std::sync::OnceLock::new();
    T.get_or_init(|| ps5ish::todas_as_letras().enumerate().filter_map(|(k, (px, peso, familia))| {
        let fam = match (familia, peso) {
            (LEVE, _) if k >= SO_METRO => Fam::DashLeve,
            (NORMAL, _) if k >= SO_METRO => Fam::Dash,
            (MEIA, _) if k >= SO_METRO => Fam::DashForte,
            (LEVE, _) => Fam::Leve,
            (MEIA, _) => Fam::Meia,
            (NORMAL, Weight::Normal) => Fam::Normal,
            (NORMAL, Weight::Bold) => Fam::Negrito,
            _ => return None,
        };
        Some((fam, px, k))
    }).collect())
}

/// A letra do atlas mais próxima de `px` (na régua de 1080) e o tamanho dela.
fn mais_perto(fam: Fam, px: f32) -> (usize, f32) {
    let longe = |a: f32| (a / px.max(1.0)).ln().abs();
    let fam = if fam == Fam::DashPainel { Fam::Dash } else { fam };
    let t = tabela().iter().filter(|t| t.0 == fam).min_by(|a, b| longe(a.1).total_cmp(&longe(b.1)));
    t.map_or((0, 52.0), |t| (t.2, t.1))
}

/* ------------------------------------------------------------------ */
/* Tempos                                                             */
/* ------------------------------------------------------------------ */

/// `CubicEase EaseOut`.
pub(crate) fn sai(x: f32) -> f32 { 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3) }
/// `QuarticEase EaseInOut`.
pub(crate) fn vai_e_vem(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 { 8.0 * x.powi(4) } else { 1.0 - (2.0 - 2.0 * x).powi(4) * 0.5 }
}
/// O que falta de uma entrada: 1 no começo, 0 no fim. `t` e os tempos em segundos.
pub(crate) fn falta(t: f32, dura: f32, espera: f32) -> f32 { 1.0 - sai((t - espera) / dura) }

/// Um valor que anda até outro num tempo certo (`DoubleAnimation`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Anima { de: f32, para: f32, t: f32, dura: f32, curva: fn(f32) -> f32 }

impl Anima {
    pub const fn em(v: f32) -> Self { Anima { de: v, para: v, t: 1.0, dura: 0.0, curva: sai } }
    pub fn alvo(&self) -> f32 { self.para }
    pub fn v(&self) -> f32 {
        if self.t >= self.dura { return self.para; }
        self.de + (self.para - self.de) * (self.curva)(self.t / self.dura)
    }
    /// Um alvo novo parte de onde o valor está agora.
    pub fn ir(&mut self, para: f32, dura: f32, curva: fn(f32) -> f32) {
        if para != self.para { *self = Anima { de: self.v(), para, t: 0.0, dura, curva }; }
    }
    pub fn pular(&mut self, v: f32) { *self = Anima::em(v); }
    /// Avança. Devolve se ainda está andando.
    pub fn passar(&mut self, dt: f32) -> bool {
        if self.t >= self.dura { return false; }
        self.t += dt;
        true
    }
}

/* ------------------------------------------------------------------ */
/* O desenho                                                          */
/* ------------------------------------------------------------------ */

pub(crate) const PRETO: Color = [0.0, 0.0, 0.0, 1.0];
pub(crate) const NADA: Color = [0.0; 4];
/// O espaço a mais entre as letras do guia do 360.
const SOLTA: f32 = 1.0;
/// Uma unidade do original na régua de 1080 linhas.
const K: f32 = 1.5;

/// A tela com a régua de 1280×720 do original no meio dela. `e` amplia em torno de (`px`, `py`):
/// o bloco em foco.
pub(crate) struct Pano<'a, 'b, 'c> {
    pub t: Tela<'a, 'b, 'c>,
    pub ox: f32,
    pub oy: f32,
    pub e: f32,
    pub px: f32,
    pub py: f32,
}

/// Quanto a caneta do console anda depois de uma letra: ele arredonda a largura para pixels
/// inteiros das 720 linhas dele, no corpo inteiro de baixo, e soma 1. `larg`: quanto a letra mede
/// no atlas, para as que a tabela não tem.
fn passo_do_console((fam, tam): Letra, c: char, larg: f32) -> f32 {
    type Tabela = std::collections::HashMap<char, f32>;
    static T: std::sync::OnceLock<[Tabela; 3]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| [NORMAL, LEVE, MEIA].map(|f| crate::text::larguras_exatas(f, (' '..='\u{17f}').chain("–—“”‘’…•".chars()))));
    // Os títulos saem no corpo pedido; as letras menores, um pouco abaixo dele.
    let quebrado = matches!(fam, Fam::DashPainel | Fam::DashForte);
    let corpo = if quebrado { tam } else if tam > 33.0 { tam.floor() } else { (tam * 0.99).floor() };
    // Três letras do corpo 18 têm na fonte do console a largura acertada à mão.
    let acerto = match c { 'M' | 'T' if corpo == 18.0 => 1.0, 's' if corpo == 18.0 => -1.0, _ => 0.0 };
    let qual = match fam { Fam::DashLeve => 1, Fam::DashForte => 2, _ => 0 };
    t[qual].get(&c).map_or(larg * corpo / tam, |em| em * corpo).round() + 1.0 + acerto
}

impl<'a, 'b, 'c> Pano<'a, 'b, 'c> {
    pub fn novo(list: &'a mut QuadList<'b>, atlas: &'c Atlas, fonts: &'c Fonts, ui: &'c UiState, w: f32, h: f32) -> Self {
        let r = regua(w, h);
        let (ox, oy) = ((r.w / K - 1280.0) * 0.5, (r.h / K - 720.0) * 0.5);
        Pano { t: Tela { list, atlas, fonts, ui, r }, ox, oy, e: 1.0, px: 0.0, py: 0.0 }
    }
    pub fn ui(&self) -> &'c UiState { self.t.ui }
    /// A borda da esquerda e a da direita da tela, na régua do original.
    pub fn lados(&self) -> (f32, f32) { (-self.ox, 1280.0 + self.ox) }
    pub fn alturas(&self) -> (f32, f32) { (-self.oy, 720.0 + self.oy) }
    pub fn escala(&self) -> f32 { K * self.t.r.s }
    pub fn l(&self, v: f32) -> f32 { v * self.e * self.escala() }
    pub fn x(&self, x: f32) -> f32 { (self.px + (x - self.px) * self.e + self.ox) * self.escala() }
    pub fn y(&self, y: f32) -> f32 { (self.py + (y - self.py) * self.e + self.oy) * self.escala() }
    pub fn marca(&self) -> usize { self.t.list.mark() }
    pub fn apagar(&mut self, de: usize, dx: f32, dy: f32, op: f32) {
        let k = self.escala();
        self.t.list.shift_fade(de, dx * k, dy * k, op);
    }
    pub fn ret(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, cor: Color) {
        if cor[3] <= 0.0 || w <= 0.0 || h <= 0.0 { return; }
        let r = [self.x(x), self.y(y), self.l(w), self.l(h), self.l(raio)];
        self.t.list.rect(r[0], r[1], r[2], r[3], cor, r[4]);
    }
    /// Por dentro da tela inteira, e não só dos 1280×720 do meio.
    pub fn tudo(&mut self, cor: Color) {
        let (w, h) = (self.t.r.w * self.t.r.s, self.t.r.h * self.t.r.s);
        self.t.list.rect(0.0, 0.0, w, h, cor, 0.0);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn borda(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, fundo: Color, cor: Color, traco: f32) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h), self.l(traco).max(1.0), self.l(raio)];
        self.t.list.bordered(r[0], r[1], r[2], r[3], fundo, cor, r[4], r[5]);
    }
    /// De uma cor em cima a outra embaixo.
    pub fn desce(&mut self, x: f32, y: f32, w: f32, h: f32, de: Color, ate: Color) {
        self.ret(x, y, w, h, 0.0, de);
        self.escurece(x, y, w, h, ate);
    }
    /// De nada, em cima, a `cor`, embaixo.
    pub fn escurece(&mut self, x: f32, y: f32, w: f32, h: f32, cor: Color) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.shade(r[0], r[1], r[2], r[3], cor, 0.0);
    }
    pub fn ao_lado(&mut self, x: f32, y: f32, w: f32, h: f32, de: Color, ate: Color) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.ramp(r[0], r[1], r[2], r[3], de, ate, 0.0);
    }
    /// Uma imagem da folha esticada no retângulo.
    pub fn folha(&mut self, uv: [f32; 4], x: f32, y: f32, w: f32, h: f32, op: f32) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.folha(r[0], r[1], r[2], r[3], uv, op);
    }
    /// Uma imagem da folha inteira e no meio da caixa (`Stretch="Uniform"`). No tamanho em que
    /// foi montada, cada pixel dela cai num pixel da tela.
    pub fn imagem(&mut self, l: Lugar, x: f32, y: f32, w: f32, h: f32, op: f32) {
        let (iw, ih) = (l.px[0].max(1.0), l.px[1].max(1.0));
        let (cw, ch) = (self.l(w), self.l(h));
        let f = (cw / iw).min(ch / ih);
        let (cx, cy) = (self.x(x) + cw * 0.5, self.y(y) + ch * 0.5);
        if (f - 1.0).abs() < 0.02 {
            self.t.list.folha((cx - iw * 0.5).round(), (cy - ih * 0.5).round(), iw, ih, l.uv, op);
        } else {
            self.t.list.folha(cx - iw * f * 0.5, cy - ih * f * 0.5, iw * f, ih * f, l.dentro(), op);
        }
    }

    /// A letra do atlas e quanto ampliá-la. Perto de 1 ela sai como está: nítida.
    fn feita(&self, (fam, tam): Letra) -> (usize, f32) {
        let alvo = tam * K * self.e;
        let (k, px) = mais_perto(fam, alvo);
        let m = alvo / px * self.t.r.s / self.t.fonts.ps5_escala.max(0.01);
        (k, if (m - 1.0).abs() < 0.035 { 1.0 } else { m })
    }
    pub fn mede(&self, l: Letra, t: &str) -> f32 {
        let (k, m) = self.feita(l);
        self.t.letra(k).measure(t) * m / self.l(1.0)
    }
    /// A altura de linha da Segoe UI.
    pub fn alto(l: Letra) -> f32 { l.1 * 1.33 }
    /// Uma linha centrada em `cy`. Devolve a largura.
    pub fn diz(&mut self, l: Letra, x: f32, cy: f32, t: &str, cor: Color) -> f32 {
        if t.is_empty() { return 0.0; }
        let (k, m) = self.feita(l);
        let f = self.t.letra(k);
        // A linha de base da WPF: 1,079 do corpo abaixo do topo de uma linha de 1,33.
        let (px, py) = (self.x(x).round(), (self.y(cy) + self.l(l.1 * 0.414) - f.ascent * m).round());
        if m == 1.0 { self.t.list.text(f, px, py, t, cor); } else { self.t.list.text_scaled(f, px, py, t, cor, m); }
        f.measure(t) * m / self.l(1.0)
    }
    pub fn no_meio(&mut self, l: Letra, cx: f32, cy: f32, t: &str, cor: Color) {
        let w = self.mede(l, t);
        self.diz(l, cx - w * 0.5, cy, t, cor);
    }
    pub fn na_direita(&mut self, l: Letra, fim: f32, cy: f32, t: &str, cor: Color) -> f32 {
        let w = self.mede(l, t);
        self.diz(l, fim - w, cy, t, cor)
    }
    /// `t` cortado com reticências para caber em `max` (`TextTrimming="CharacterEllipsis"`).
    pub fn corta(&self, l: Letra, t: &str, max: f32) -> String {
        if self.mede(l, t) <= max { return t.to_string(); }
        let (k, m) = self.feita(l);
        let (f, u) = (self.t.letra(k), m / self.l(1.0));
        let limite = max - f.glyph('…').advance * u;
        let (mut larg, mut v) = (0.0, String::new());
        for c in t.chars() {
            larg += f.glyph(c).advance * u;
            if larg > limite { break; }
            v.push(c);
        }
        v.truncate(v.trim_end().len());
        v.push('…');
        v
    }
    pub fn diz_ate(&mut self, l: Letra, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
        let t = self.corta(l, t, max);
        self.diz(l, x, cy, &t, cor)
    }
    pub fn quebra(&self, l: Letra, t: &str, larg: f32, max: usize) -> Vec<String> {
        let (k, m) = self.feita(l);
        self.t.quebra(k, t, larg * self.l(1.0) / m / self.t.fonts.ps5_escala.max(0.01), max)
    }
    /// Várias linhas a partir de `y`, com `lh` entre elas. Devolve onde a última termina.
    #[allow(clippy::too_many_arguments)]
    pub fn paragrafo(&mut self, l: Letra, x: f32, y: f32, t: &str, larg: f32, lh: f32, max: usize, cor: Color) -> f32 {
        let linhas = self.quebra(l, t, larg, max);
        for (n, li) in linhas.iter().enumerate() { self.diz(l, x, y + lh * (n as f32 + 0.5), li, cor); }
        y + lh * linhas.len() as f32
    }
    /// Um texto de pé, lido de cima para baixo, no meio de (`cx`, `cy`).
    pub fn de_pe(&mut self, l: Letra, cx: f32, cy: f32, t: &str, cor: Color) {
        let (k, m) = self.feita(l);
        let f = self.t.letra(k);
        let larg = f.measure(t) * m;
        let (x, y) = (self.x(cx).round(), (self.y(cy) - larg * 0.5).round());
        self.t.list.texto_de_pe(f, x, y, t, cor, m, false);
    }
    /// No Metro, a letra solta segue a caneta do console (`passo_do_console`), como o resto dele.
    fn no_metro(&self, l: Letra) -> Option<Letra> {
        (l.0 == Fam::Normal && self.ui().tema == crate::temas::Tema::Xbox360).then_some((Fam::Dash, l.1))
    }
    /// Uma linha com as letras espaçadas do guia do 360, com as maiúsculas centradas em `cy`.
    pub fn solto(&mut self, l: Letra, x: f32, cy: f32, t: &str, cor: Color) -> f32 {
        if let Some(d) = self.no_metro(l) { return self.dash(d, x, cy + l.1 * 0.35, t, cor); }
        let (k, m) = self.feita(l);
        let f = self.t.letra(k);
        let (de, passo) = (self.x(x), self.l(SOLTA));
        let py = (self.y(cy) + self.l(l.1 * 0.35) - f.ascent * m).round();
        let (mut pen, mut b) = (0.0, [0; 4]);
        for c in t.chars() {
            self.t.list.text_scaled(f, (de + pen).round(), py, c.encode_utf8(&mut b), cor, m);
            pen += f.glyph(c).advance * m + passo;
        }
        pen / self.l(1.0)
    }
    pub fn mede_solto(&self, l: Letra, t: &str) -> f32 {
        if let Some(d) = self.no_metro(l) { return self.mede_dash(d, t); }
        self.mede(l, t) + t.chars().count() as f32 * SOLTA
    }
    pub fn corta_solto(&self, l: Letra, t: &str, max: f32) -> String {
        if let Some(d) = self.no_metro(l) { return self.corta_dash(d, t, max); }
        if self.mede_solto(l, t) <= max { return t.to_string(); }
        // As letras que cabem dão a conta do espaço a mais.
        let cabem = t.chars().count() as f32 * max / self.mede_solto(l, t).max(1.0);
        self.corta(l, t, max - (cabem + 1.0) * SOLTA)
    }
    pub fn solto_na_direita(&mut self, l: Letra, fim: f32, cy: f32, t: &str, cor: Color) -> f32 {
        // O espaço depois da última letra não conta: ela encosta em `fim`.
        let w = self.mede_solto(l, t) - SOLTA;
        self.solto(l, fim - w, cy, t, cor);
        w
    }
    /// O mesmo, de pé: lido de cima para baixo a partir de `y`, com as maiúsculas centradas em `cx`.
    pub fn solto_de_pe(&mut self, l: Letra, cx: f32, y: f32, t: &str, cor: Color) {
        let (k, m) = self.feita(l);
        let f = self.t.letra(k);
        let (x, de, passo) = ((self.x(cx) + self.l(l.1 * 0.064)).round(), self.y(y), self.l(SOLTA));
        let (mut pen, mut b) = (0.0, [0; 4]);
        for c in t.chars() {
            self.t.list.texto_de_pe(f, x, (de + pen).round(), c.encode_utf8(&mut b), cor, m, false);
            pen += f.glyph(c).advance * m + passo;
        }
    }
    /* ---------------- as letras do Metro ---------------- */

    /// Uma linha como o console a escreve, com a linha de base em `base`. Devolve a largura.
    pub fn dash(&mut self, l: Letra, x: f32, base: f32, t: &str, cor: Color) -> f32 {
        let (k, m) = self.exata(l);
        let f = self.t.letra(k);
        let (de, um) = (self.x(x), self.l(1.0));
        // Quase no tamanho, a letra sai como está no atlas: o passo é que segue o console.
        let feito = if (m - 1.0).abs() < 0.02 { 1.0 } else { m };
        let py = (self.y(base) - f.ascent * feito).round();
        let (mut pen, mut b) = (0.0, [0; 4]);
        for c in t.chars() {
            self.t.list.text_scaled(f, (de + pen).round(), py, c.encode_utf8(&mut b), cor, feito);
            pen += passo_do_console(l, c, f.glyph(c).advance * m / um) * um;
        }
        pen / um
    }
    /// `dash` com a sombra curta de baixo e da direita, a do nome da aba e das dicas.
    pub fn dash_com_sombra(&mut self, l: Letra, x: f32, base: f32, t: &str, cor: Color, sombra: f32) -> f32 {
        self.dash(l, x + 1.0, base + 1.0, t, alpha(PRETO, sombra));
        self.dash(l, x, base, t, cor)
    }
    /// A letra do atlas e quanto falta para o tamanho pedido, sem arredondar.
    fn exata(&self, (fam, tam): Letra) -> (usize, f32) {
        let alvo = tam * K * self.e;
        let (k, px) = mais_perto(fam, alvo);
        // O atlas arredonda o tamanho para pixels inteiros.
        let feito = (px * self.t.fonts.ps5_escala).round().max(1.0);
        (k, alvo * self.t.r.s / feito)
    }
    pub fn mede_dash(&self, l: Letra, t: &str) -> f32 {
        let ((k, m), um) = (self.exata(l), self.l(1.0));
        let f = self.t.letra(k);
        t.chars().map(|c| passo_do_console(l, c, f.glyph(c).advance * m / um)).sum()
    }
    /// O mesmo, com a última letra encostada em `fim`. Devolve onde começa.
    pub fn dash_na_direita(&mut self, l: Letra, fim: f32, base: f32, t: &str, cor: Color) -> f32 {
        let x = fim - self.mede_dash(l, t) + 1.0;
        self.dash(l, x, base, t, cor);
        x
    }
    /// `t` cortado com reticências para caber em `max`.
    pub fn corta_dash(&self, l: Letra, t: &str, max: f32) -> String {
        if self.mede_dash(l, t) <= max { return t.to_string(); }
        let limite = max - self.mede_dash(l, "…");
        let (mut v, mut b, mut larg) = (String::new(), [0; 4], 0.0);
        for c in t.chars() {
            larg += self.mede_dash(l, c.encode_utf8(&mut b));
            if larg > limite { break; }
            v.push(c);
        }
        v.truncate(v.trim_end().len());
        v.push('…');
        v
    }
    /// `t` em até `linhas` linhas de `max`; a última leva as reticências.
    pub fn quebra_dash(&self, l: Letra, t: &str, max: f32, linhas: usize) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        let mut resta = t.split_whitespace().peekable();
        while let Some(p) = resta.next() {
            let mut li = p.to_string();
            while let Some(&q) = resta.peek() {
                let junto = format!("{li} {q}");
                let ultima = v.len() + 1 == linhas;
                if !ultima && self.mede_dash(l, &junto) > max { break; }
                li = junto;
                resta.next();
            }
            v.push(self.corta_dash(l, &li, max));
            if v.len() == linhas { break; }
        }
        v
    }
    /// A sombra de um bloco em foco, medida no console: 0,4 encostada, some em 17 unidades, um
    /// pouco para baixo e para a direita.
    pub fn sombra_do_foco(&mut self, x: f32, y: f32, w: f32, h: f32, forca: f32) {
        // Quanto escurece a cada unidade da borda, de 16 a 0.
        const QUANTO: [f32; 9] = [0.015, 0.035, 0.065, 0.10, 0.145, 0.20, 0.26, 0.32, 0.38];
        if forca <= 0.002 { return; }
        let (px, py, mut antes) = (x + 1.6, y + 2.8, 0.0);
        for (n, q) in QUANTO.iter().enumerate() {
            let g = 16.0 - 2.0 * n as f32;
            let a = 1.0 - (1.0 - q) / (1.0 - antes);
            antes = *q;
            self.ret(px - g, py - g, w + 2.0 * g, h + 2.0 * g, g.max(0.0), alpha(PRETO, a * forca));
        }
    }

    /// Um dos desenhos do guia (`DO_GUIA`), numa célula de `d`.
    pub fn desenho(&mut self, g: char, cx: f32, cy: f32, d: f32, cor: Color) {
        let (x, y, l) = (self.x(cx), self.y(cy), self.l(d));
        let f = self.t.letra(DESENHO51);
        symbol(self.t.list, f, g, x - l * 0.5, y - l * 0.5, l, cor);
    }
    /// Um ícone do Windows com `d` de lado.
    pub fn glifo(&mut self, g: char, cx: f32, cy: f32, d: f32, cor: Color) {
        let (x, y, l) = (self.x(cx), self.y(cy), self.l(d));
        // A paleta, a nota e a seta para a esquerda só existem na letra grande.
        if (d > 26.0 || !crate::system_icons::GLYPHS.contains(&g)) && ICONES.contains(&g) {
            let f = self.t.letra(ICONE84);
            symbol(self.t.list, f, g, x - l * 0.5, y - l * 0.5, l, cor);
        } else {
            let s = self.t.r.s;
            self.t.simbolo(g, x / s, y / s, l / s, cor);
        }
    }
    /// A sombra de um retângulo (`DropShadowEffect`): camadas que crescem, mais fortes no meio.
    #[allow(clippy::too_many_arguments)]
    pub fn sombra(&mut self, x: f32, y: f32, w: f32, h: f32, distancia: f32, borrao: f32, forca: f32) {
        if forca <= 0.002 { return; }
        // `Direction` 315: para baixo e para a direita.
        let o = distancia * std::f32::consts::FRAC_1_SQRT_2;
        const CAMADAS: usize = 6;
        let a = 1.0 - (1.0 - forca).powf(1.0 / CAMADAS as f32);
        for n in 0..CAMADAS {
            let g = borrao * ((n as f32 + 0.5) / CAMADAS as f32 - 0.5);
            self.ret(x + o - g, y + o - g, w + 2.0 * g, h + 2.0 * g, (borrao * 0.5 + g).max(0.0), alpha(PRETO, a));
        }
    }

    /* ---------------- os alvos do mouse ---------------- */

    pub fn alvo_foco(&mut self, x: f32, y: f32, w: f32, h: f32, focado: bool, ir: fn(&mut UiState, usize), i: usize) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.alvo_foco(r[0], r[1], r[2], r[3], focado, ir, i);
    }
    pub fn alvo_agir(&mut self, x: f32, y: f32, w: f32, h: f32, agir: fn(&mut UiState, usize), i: usize) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.alvo_agir(r[0], r[1], r[2], r[3], agir, i);
    }

    /* ---------------- os jogos ---------------- */

    /// A arte deitada de um jogo: o cartão de `cartao_360.rs`; sem ele, a capa cortada; sem
    /// ela, a cor e o nome. Devolve se havia arte.
    pub fn arte(&mut self, lib: &Library, g: u32, x: f32, y: f32, w: f32, h: f32, op: f32) -> bool {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        let i = g as usize;
        if let Some(f) = self.t.ui.ps5_capas.get(&g).copied().filter(|&f| f >= 0) {
            self.t.list.cartaz(r[0], r[1], r[2], r[3], f as u32, op);
        } else if i < lib.len() && lib.cover[i] >= 0 {
            let de = self.marca();
            self.t.list.cover_fill_em(r[0], r[1], r[2], r[3], lib.cover[i] as u32, 0.0, 0.3);
            self.t.list.shift_fade(de, 0.0, 0.0, op);
        } else {
            let cor = if i < lib.len() { crate::layout::cover_colors(lib.title(i)).0 } else { argb(0xff303436) };
            self.t.list.rect(r[0], r[1], r[2], r[3], alpha(cor, op), 0.0);
            return false;
        }
        true
    }
    /// A capa de pé.
    /// Uma capa pela fatia dela na placa.
    pub fn capa_da_fatia(&mut self, fatia: i32, x: f32, y: f32, w: f32, h: f32) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        self.t.list.cover_fill_em(r[0], r[1], r[2], r[3], fatia as u32, 0.0, 0.5);
    }
    pub fn capa(&mut self, lib: &Library, i: usize, x: f32, y: f32, w: f32, h: f32) {
        let r = [self.x(x), self.y(y), self.l(w), self.l(h)];
        if lib.cover[i] >= 0 {
            self.t.list.cover_fill_em(r[0], r[1], r[2], r[3], lib.cover[i] as u32, 0.0, 0.5);
        } else {
            let (k, _) = self.feita((Fam::Meia, 17.0));
            let f = self.t.letra(k);
            crate::library_screen::capa_sem_arte(self.t.list, f, lib.title(i), r[0], r[1], r[2], r[3], 0.0, self.t.r.s);
        }
    }

    /* ---------------- os botões do controle ---------------- */

    /// Um botão do controle: o disco na cor dele, `d` de lado, com a letra em negrito.
    pub fn botao(&mut self, b: Button, x: f32, cy: f32, d: f32) -> f32 {
        let fam = self.t.ui.controller_icons.resolve(self.t.ui.controller);
        let ps = fam == Family::PlayStation;
        let cor = match b {
            Button::Accept => argb(0xff6cb344),
            Button::Back => argb(0xffd73a3a),
            Button::Alternate => argb(0xff277db8),
            Button::Search => argb(0xffe39a2d),
            _ => argb(0xff5a6266),
        };
        let nome = b.fallback(fam);
        let l = (Fam::Negrito, if nome.chars().count() > 1 { d * 0.5 } else { d * 0.66 });
        let w = if nome.chars().count() > 1 { (self.mede(l, nome) + d * 0.7).max(d) } else { d };
        self.ret(x, cy - d * 0.5, w, d, d * 0.5, if ps { argb(0xff33383b) } else { cor });
        if matches!(b, Button::Menu | Button::View) {
            for k in [-0.18, 0.0, 0.18] { self.ret(x + w * 0.5 - d * 0.24, cy + d * k - d * 0.045, d * 0.48, d * 0.09, 0.0, BRANCO); }
        } else if b == Button::Dpad && self.t.ui.tema == crate::temas::Tema::Xbox360 {
            // A letra não tem a cruz: os dois braços dela.
            let (l, g) = (d * 0.54, d * 0.18);
            self.ret(x + (w - l) * 0.5, cy - g * 0.5, l, g, 0.0, BRANCO);
            self.ret(x + (w - g) * 0.5, cy - l * 0.5, g, l, 0.0, BRANCO);
        } else {
            self.no_meio(l, x + w * 0.5, cy, nome, BRANCO);
        }
        w
    }
    /// Um botão de A a Y como a dash o mostra: o disco de 24 com a letra, em (`cx`, `cy`).
    fn disco(&mut self, b: Button, cx: f32, cy: f32) {
        const R: f32 = 12.0;
        let ps = self.t.ui.controller_icons.resolve(self.t.ui.controller) == Family::PlayStation;
        let cor = match b {
            Button::Accept => argb(0xff73b63c),
            Button::Back => argb(0xffaa323a),
            Button::Alternate => argb(0xff2c6692),
            _ => argb(0xffe0a52d),
        };
        self.ret(cx - R, cy - R, R * 2.0, R * 2.0, R, if ps { argb(0xff33383b) } else { cor });
        self.no_meio((Fam::Negrito, 16.4), cx, cy - 1.4, b.fallback(self.t.ui.controller_icons.resolve(self.t.ui.controller)), BRANCO);
    }
    /// As dicas da dash: o disco, o texto com a sombra curta e o próximo, a partir de `x`.
    pub fn dicas_dash(&mut self, x: f32, cy: f32, itens: &[(Button, &str)]) -> f32 {
        const L: Letra = (Fam::Dash, 18.4);
        let mut x = x;
        for &(b, nome) in itens {
            let de = x;
            x += if matches!(b, Button::Accept | Button::Back | Button::Alternate | Button::Search) { self.disco(b, x + 12.0, cy); 24.0 } else { self.botao(b, x, cy, 24.0) };
            if !nome.is_empty() {
                x += 7.3;
                x += self.dash_com_sombra(L, x, cy + 6.9, nome, argb(0xffe4e4e4), 0.26);
            }
            let r = [self.x(de), self.y(cy - 23.0), self.l(x - de), self.l(46.0)];
            self.t.list.alvo(r[0], r[1], r[2], r[3], crate::layout::Gesto::Botao(b));
            // Um botão sem nome divide o do seguinte (LB e RB): os dois ficam juntos.
            x += if nome.is_empty() { 3.0 } else { 17.0 };
        }
        x
    }
    /// As do guia do 360, com as letras espaçadas.
    #[allow(clippy::too_many_arguments)]
    pub fn dicas_soltas(&mut self, x: f32, cy: f32, d: f32, tam: f32, folga: f32, cor: Color, itens: &[(Button, &str)]) {
        let mut x = x;
        for &(b, nome) in itens {
            let (de, l) = (x, (Fam::Normal, tam));
            x += self.botao(b, x, cy, d) + 9.0;
            x += self.solto(l, x, cy, nome, cor);
            let r = [self.x(de), self.y(cy - d), self.l(x - de), self.l(d * 2.0)];
            self.t.list.alvo(r[0], r[1], r[2], r[3], crate::layout::Gesto::Botao(b));
            x += folga;
        }
    }
    /// As dicas de baixo: o disco, o texto, e o próximo. Devolve onde terminam.
    #[allow(clippy::too_many_arguments)]
    pub fn dicas(&mut self, x: f32, cy: f32, d: f32, tam: f32, folga: f32, cor: Color, itens: &[(Button, &str)]) -> f32 {
        let mut x = x;
        for &(b, nome) in itens {
            let (de, l) = (x, (Fam::Normal, tam));
            x += self.botao(b, x, cy, d) + 5.0;
            x += self.diz(l, x, cy, nome, cor);
            let r = [self.x(de), self.y(cy - d), self.l(x - de), self.l(d * 2.0)];
            self.t.list.alvo(r[0], r[1], r[2], r[3], crate::layout::Gesto::Botao(b));
            // Um botão sem nome divide o do seguinte (LB e RB): os dois ficam juntos.
            x += if nome.is_empty() { 0.0 } else { folga };
        }
        x
    }
}

/// O recorte de `uv` (uma imagem `aspecto`) que cobre uma tela `tela` sem deformar, no meio.
pub(crate) fn cobrir(uv: [f32; 4], aspecto: f32, tela: f32) -> [f32; 4] {
    let [u0, v0, u1, v1] = uv;
    if tela > aspecto {
        let m = (v1 - v0) * (1.0 - aspecto / tela) * 0.5;
        [u0, v0 + m, u1, v1 - m]
    } else {
        let m = (u1 - u0) * (1.0 - tela / aspecto) * 0.5;
        [u0 + m, v0, u1 - m, v1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_letra_do_original_sai_do_atlas_quase_no_tamanho() {
        // As que a tela tem em repouso (na régua de 1280): nenhuma é ampliada mais que 8%.
        for (fam, tams) in [
            (Fam::Normal, &[13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 24.0, 27.0][..]),
            (Fam::Meia, &[17.0, 19.0, 20.0, 21.0, 32.0][..]),
            (Fam::Leve, &[19.0, 20.0, 21.0, 23.0, 25.0, 27.0, 34.0, 44.0][..]),
            (Fam::Negrito, &[12.0][..]),
        ] {
            for &t in tams {
                let (k, px) = mais_perto(fam, t * K);
                assert!(k < ps5ish::QUANTAS + LETRAS.len());
                assert!((t * K / px - 1.0).abs() < 0.08, "{fam:?} {t}: {}", t * K / px);
            }
        }
    }

    #[test]
    fn os_tempos_comecam_e_acabam_no_lugar() {
        for f in [sai as fn(f32) -> f32, vai_e_vem] {
            assert!(f(0.0).abs() < 1e-6 && (f(1.0) - 1.0).abs() < 1e-6 && f(9.0) == 1.0);
        }
        assert!((vai_e_vem(0.5) - 0.5).abs() < 1e-6);
        let mut a = Anima::em(1.0);
        assert!(!a.passar(0.1));
        a.ir(3.0, 0.4, sai);
        assert_eq!(a.v(), 1.0);
        assert!(a.passar(0.2) && a.v() > 1.0 && a.v() < 3.0);
        let meio = a.v();
        a.ir(0.0, 0.4, sai);
        assert_eq!(a.v(), meio, "a volta parte de onde estava");
        a.passar(0.5);
        assert_eq!((a.v(), a.passar(0.1)), (0.0, false));
    }

    #[test]
    fn o_recorte_cobre_a_tela_sem_deformar() {
        let uv = cobrir([0.0, 0.0, 0.5, 0.5], 16.0 / 9.0, 21.0 / 9.0);
        assert!((uv[0], uv[2]) == (0.0, 0.5) && uv[1] > 0.0 && (uv[1] + uv[3] - 0.5).abs() < 1e-6);
        let uv = cobrir([0.0, 0.0, 1.0, 1.0], 16.0 / 9.0, 4.0 / 3.0);
        assert!(uv[0] > 0.0 && (uv[1], uv[3]) == (0.0, 1.0));
        assert_eq!(cobrir([0.0, 0.0, 1.0, 1.0], 16.0 / 9.0, 16.0 / 9.0), [0.0, 0.0, 1.0, 1.0]);
    }
}
