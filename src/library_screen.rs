//! A Biblioteca, o Catálogo e a fila de downloads com a cara do console.
//!
//! A MESMA MOLDURA DA HOME: 1760 de largura em 1920×1080, centrada e escalada
//! pela menor proporção, marca à esquerda, perfil e relógio numa cápsula à
//! direita, a barra de abas de vidro com a lente que desliza e a barra de
//! legendas no pé. Quem entra na Biblioteca pela Home não troca de aparelho.
//!
//! A GRADE É DE CAPAS, sem texto embaixo, como num console: o nome do jogo em
//! foco aparece grande no destaque acima dela. O foco é um ANEL que anda de
//! capa em capa (dois canais `Follow`), e não uma borda que apaga numa e acende
//! na outra. Trocar de aba ou de filtro faz as capas entrarem em cascata, do
//! lado para onde a aba andou.
//!
//! O CUSTO É O DE ANTES OU MENOS: nada aqui aloca por cartão. Números vão para
//! um buffer na pilha, títulos longos são cortados sobre o próprio `&str`, e a
//! quebra de linha da capa provisória guarda os cortes num vetor fixo. Só as
//! linhas visíveis da grade são montadas, e o anel, a cascata e a lente são
//! aritmética sobre os mesmos quadriláteros, na mesma chamada de desenho.

use crate::{
    console_layout::text,
    glass,
    layout::{
        self, Focus, Fonts, Grid, QuadList, Screen, UiState, H_BUSCA, H_CONTA, H_DOWNLOADS,
        H_SETTINGS, SOURCES,
    },
    library::{Completion, Library, Mode, Source},
    motion::{self, mix, mix_color},
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font},
    theme::{alpha, Color, Theme},
};

/// A moldura da tela: escala, borda esquerda e largura útil.
#[derive(Clone, Copy)]
pub struct Frame {
    pub s: f32,
    pub x: f32,
    pub w: f32,
}

pub fn frame(width: f32, height: f32) -> Frame {
    let s = (width / 1920.0).min(height / 1080.0);
    let w = 1760.0 * s;
    Frame { s, x: (width - w) * 0.5, w }
}

/* As faixas da página, em pixels de 1080p. */
const TOP_Y: f32 = 38.0;
const TOP_H: f32 = 70.0;
const TABS_Y: f32 = 130.0;
const TABS_H: f32 = 76.0;
const BAR_Y: f32 = 232.0;
const GRID_Y: f32 = 344.0;
pub(crate) const FOOT_H: f32 = 56.0;
pub(crate) const FOOT_GAP: f32 = 26.0;
/// Calha da barra de rolagem, à direita da grade.
const GUTTER: f32 = 26.0;
/// Largura-alvo de uma coluna: oito capas em 1760.
const TILE: f32 = 216.0;
/// Recuo da capa dentro da célula.
const PAD_X: f32 = 10.0;
const PAD_Y: f32 = 12.0;
const ROW_GAP: f32 = 24.0;
/// Quanto a capa em foco cresce.
const LIFT: f32 = 0.06;
/// Folga do recorte acima e abaixo da grade: o anel e a capa ampliada da
/// primeira linha não podem ser cortados rente.
const CLIP_SLACK: f32 = 18.0;
/// Quanto a grade leva para sumir sob o cabeçalho e o rodapé quando há mais dela ali.
const FEATHER: f32 = 96.0;
/// Encostada numa ponta da lista, só o bastante para não ter fio duro.
const FEATHER_REST: f32 = 10.0;
const FEATHER_START: f32 = 36.0;
/// Quanto a capa encolhe ao sair pela borda: ela recua, em vez de ser cortada.
const EDGE_SHRINK: f32 = 0.07;
/// Quanto a grade inteira recua em plena velocidade, como uma câmera puxando.
const SPEED_SHRINK: f32 = 0.022;
/// A onda: as colunas longe do foco vão até este tempo atrás na rolagem.
const WAVE_SECONDS: f32 = 0.012;
const WAVE_MAX: f32 = 18.0;
/// A cascata: atraso por capa, e quantas capas atrasam antes de entrarem todas juntas.
pub const CASCADE_STEP: f32 = 0.016;
pub const CASCADE_MAX: f32 = 14.0;

/// A geometria da grade. A entrada, a rolagem e o desenho leem daqui.
pub fn grid(width: f32, height: f32, count: usize) -> Grid {
    let f = frame(width, height);
    let s = f.s;
    let y = GRID_Y * s;
    let bottom = height - (FOOT_GAP + FOOT_H + 14.0) * s;
    let w = f.w - GUTTER * s;
    let columns = ((w / (TILE * s)).floor() as u32).clamp(5, 9);
    let cell_w = w / columns as f32;
    let cover_w = cell_w - PAD_X * 2.0 * s;
    let cell_h = (cover_w * 1.5).round() + ROW_GAP * s;
    Grid {
        x: f.x,
        y,
        width: w,
        height: (bottom - y).max(cell_h),
        columns,
        cell_w,
        cell_h,
        rows: (count as u32).div_ceil(columns),
    }
}

/// Onde a capa `index` está na tela, com a rolagem `view`, já do tamanho que o foco
/// dá a ela: é de onde ela sai voando quando a ficha abre.
pub fn tile_rect(width: f32, height: f32, count: usize, index: usize, view: f32) -> [f32; 4] {
    let s = frame(width, height).s;
    let g = grid(width, height, count);
    let columns = g.columns.max(1) as usize;
    let (col, row) = ((index % columns) as f32, (index / columns) as f32);
    let w = g.cell_w - PAD_X * 2.0 * s;
    let h = (w * 1.5).round();
    let (x, y) = (g.x + col * g.cell_w + PAD_X * s, g.y + row * g.cell_h - view + PAD_Y * s);
    let k = 1.0 + LIFT;
    [x + w * 0.5 * (1.0 - k), y + h * 0.5 * (1.0 - k), w * k, h * k]
}

/// A largura de uma capa, para escolher o tamanho do título da capa provisória
/// antes de o atlas existir.
pub fn cover_width(width: f32, height: f32) -> f32 {
    let g = grid(width, height, 1);
    g.cell_w - PAD_X * 2.0 * frame(width, height).s
}

/// A cor da aba numa posição animada: atravessa de uma para a vizinha.
fn tint_at(at: f32) -> Color {
    let last = SOURCES.len() - 1;
    let at = at.clamp(0.0, last as f32);
    let i = at.floor() as usize;
    let j = (i + 1).min(last);
    mix_color(layout::source_tint(i), layout::source_tint(j), at - i as f32)
}

/// Um número na pilha, sem `format!`.
fn digits(buf: &mut [u8; 10], mut n: u32) -> &str {
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 || i == 0 {
            break;
        }
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("")
}

/// Pedaços de texto em sequência, separados por " · ". Devolve a largura.
fn run(list: &mut QuadList, font: &Font, x: f32, y: f32, max: f32, parts: &[&str], color: Color) -> f32 {
    let mut pen = x;
    let mut first = true;
    for part in parts.iter().filter(|p| !p.is_empty()) {
        if !first {
            let sep = "  ·  ";
            if pen + font.measure(sep) > x + max {
                break;
            }
            pen += list.text(font, pen, y, sep, alpha(color, color[3] * 0.6));
        }
        first = false;
        let room = x + max - pen;
        if room <= 0.0 {
            break;
        }
        let w = font.measure(part).min(room);
        text(list, font, pen, y, part, room, color);
        pen += w;
    }
    pen - x
}

fn source_word(source: Source) -> &'static str {
    match source {
        Source::Xbox => "XBOX",
        Source::Steam => "STEAM",
        Source::Local => "NESTE PC",
        Source::Classics => "CLÁSSICO",
        Source::Catalogue => "CATÁLOGO",
        Source::Recomp => "RECOMP",
    }
}

fn source_glyph(index: usize) -> char {
    match index {
        0 => icon::LIBRARY,
        1 => icon::GAME,
        2 => icon::CLOUD,
        3 => icon::SHOP,
        5 => icon::GAME,
        _ => icon::RESTORE,
    }
}

/// O estado do jogo em português, na pílula do canto da capa.
fn completion_word(c: Completion) -> &'static str {
    match c {
        Completion::Completed => "ZERADO",
        Completion::Playing => "JOGANDO",
        Completion::Backlog => "NA FILA",
        Completion::Abandoned => "PAUSADO",
        Completion::None => "",
    }
}

/// Uma pílula de vidro tingida com um rótulo curto. Devolve a largura.
fn pill(list: &mut QuadList, font: &Font, x: f32, y: f32, h: f32, label: &str, color: Color, s: f32) -> f32 {
    let w = font.measure(label) + h * 0.9;
    list.glass(x, y, w, h, alpha(color, 0.80), alpha(glass::WHITE, 0.45), 1.0 * s, h * 0.5);
    list.text(font, x + h * 0.45, y + (h - font.line_height) * 0.5, label, glass::TEXT);
    w
}

/* ------------------------------------------------------------------ */
/* Barra do alto: marca, downloads, ajustes, conta e relógio          */
/* ------------------------------------------------------------------ */

/// A barra do alto, igual à da Home. Biblioteca e Downloads usam a mesma.
pub fn top_bar(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame) {
    let s = f.s;
    if ui.console_art {
        list.push(layout::Quad {
            rect: [f.x, 46.0 * s, 54.0 * s, 54.0 * s],
            fill: [1.0; 4],
            params: [12.0 * s, 0.0, 8.0, 0.0],
            uv: [0.0, 0.0, 1.0, 1.0],
            ..Default::default()
        });
    }
    list.tracked_text(atlas.font(fonts.brand), f.x + 74.0 * s, 52.0 * s, "TUNGSTEN", glass::TEXT, 3.0 * s);

    let y = TOP_Y * s;
    let h = TOP_H * s;
    let gap = 12.0 * s;
    let account_w = 430.0 * s;
    let settings_w = 196.0 * s;
    let downloads_w = 236.0 * s;
    let tint = layout::source_tint(ui.source_filter);
    let mut x = f.x + f.w - account_w - settings_w - downloads_w - gap * 2.0;

    let badge = ui.downloads_ativos as u32;
    action(list, theme, atlas, fonts, ui, x, y, downloads_w, h, icon::DOWNLOAD, "Downloads",
        ui.screen == Screen::Downloads, ui.focus == Focus::Header(H_DOWNLOADS), badge, glass::tint(2), s);
    // Para o mouse: cada coisa do cabeçalho recebe o foco, e o clique é o A nela.
    let ao_cabecalho: fn(&mut UiState, usize) = |ui, i| ui.focus = Focus::Header(i);
    list.alvo_foco(x, y, downloads_w, h, ui.focus == Focus::Header(H_DOWNLOADS), ao_cabecalho, H_DOWNLOADS);
    x += downloads_w + gap;
    action(list, theme, atlas, fonts, ui, x, y, settings_w, h, icon::SETTINGS, "Ajustes",
        ui.screen == Screen::Settings, ui.focus == Focus::Header(H_SETTINGS), 0, tint, s);
    list.alvo_foco(x, y, settings_w, h, ui.focus == Focus::Header(H_SETTINGS), ao_cabecalho, H_SETTINGS);
    x += settings_w + gap;

    // A conta e o relógio na cápsula da Home. Em foco, ela vira a lente.
    let focused = ui.focus == Focus::Header(H_CONTA);
    list.alvo_foco(x, y, account_w, h, focused, ao_cabecalho, H_CONTA);
    if focused {
        glass::lens(list, x, y, account_w, h, h * 0.5, 1.0, glass::tint(6), s);
    } else {
        glass::panel(list, x, y, account_w, h, h * 0.5, s);
    }
    let photo = 54.0 * s;
    let py = y + (h - photo) * 0.5;
    if ui.avatar >= 0 {
        list.icon(x + 8.0 * s, py, photo, photo, ui.avatar as u32, photo * 0.5);
    } else {
        glass::orb(list, x + 8.0 * s, py, photo, glass::tint(6), s);
        symbol(list, atlas.font(fonts.system_icons), icon::ACCOUNT, x + 8.0 * s + photo * 0.25, py + photo * 0.25, photo * 0.5, glass::TEXT);
    }
    let small = atlas.font(fonts.micro);
    let bold = atlas.font(fonts.micro_bold);
    let left = x + 8.0 * s + photo + 14.0 * s;
    let name_w = 220.0 * s;
    let ink = if focused { glass::TEXT } else { glass::SOFT };
    match ui.gamertag.as_deref() {
        Some(tag) => {
            let top = y + h * 0.5 - (bold.line_height + small.line_height) * 0.5;
            text(list, bold, left, top, tag, name_w, glass::TEXT);
            let line = top + bold.line_height;
            if ui.gamerscore.is_empty() {
                text(list, small, left, line, "Xbox conectado", name_w, ink);
            } else {
                let w = small.measure(&ui.gamerscore).min(name_w - 20.0 * s);
                text(list, small, left, line, &ui.gamerscore, name_w - 20.0 * s, ink);
                list.text(small, left + w + 4.0 * s, line, "G", ink);
            }
        }
        None => {
            let label = if ui.connecting { "Conectando…" } else { "Entrar no Xbox" };
            text(list, small, left, y + (h - small.line_height) * 0.5, label, name_w, ink);
        }
    }
    if !ui.console_clock.is_empty() {
        let body = atlas.font(fonts.sub);
        list.rect(x + 318.0 * s, y + 18.0 * s, 1.0 * s.max(1.0), 34.0 * s, alpha(glass::WHITE, 0.16), 0.0);
        list.text_centered_y(body, x + 336.0 * s, y, h, &ui.console_clock, glass::TEXT);
    }
}

/// Uma ação do alto: ícone, rótulo e, quando há, um contador numa bolinha.
#[allow(clippy::too_many_arguments)]
fn action(
    list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState,
    x: f32, y: f32, w: f32, h: f32, glyph: char, label: &str,
    active: bool, focused: bool, badge: u32, color: Color, s: f32,
) {
    // Como na Home: no foco a pílula fica branca, com texto escuro, e afunda no toque.
    let _ = color;
    if focused {
        let press = motion::bump(ui.motion.press.linear(0.0, motion::PRESS));
        let inset = 4.0 * s * press;
        list.glow(x + w * 0.5, y + h * 0.5, w * 0.6, h * 1.3, alpha(glass::WHITE, 0.14));
        list.glass(x + inset, y + inset, w - inset * 2.0, h - inset * 2.0, alpha(glass::WHITE, 0.96), glass::WHITE, 1.2 * s, h * 0.5 - inset);
    } else if active {
        glass::lens(list, x, y, w, h, h * 0.5, 0.45, layout::HOME_ACCENT, s);
    } else {
        glass::panel(list, x, y, w, h, h * 0.5, s);
    }
    let ink = if focused { glass::INK } else if active { glass::TEXT } else { glass::SOFT };
    let size = 26.0 * s;
    symbol(list, atlas.font(fonts.system_icons), glyph, x + h * 0.40, y + (h - size) * 0.5, size, ink);
    let body = atlas.font(fonts.sub);
    let tx = x + h * 0.40 + size + 12.0 * s;
    let room = w - (tx - x) - h * 0.3;
    text(list, body, tx, y + (h - body.line_height) * 0.5, label, room, ink);
    if badge > 0 {
        // Logo depois do rótulo, nunca por cima dele.
        let d = 30.0 * s;
        let bx = (tx + body.measure(label).min(room) + 10.0 * s).min(x + w - d - 10.0 * s);
        let by = y + (h - d) * 0.5;
        list.glass(bx, by, d, d, alpha(color, 0.92), alpha(glass::WHITE, 0.6), 1.0 * s, d * 0.5);
        let mut buf = [0u8; 10];
        let n = digits(&mut buf, badge.min(99));
        let micro = atlas.font(fonts.micro_bold);
        list.text(micro, bx + (d - micro.measure(n)) * 0.5, by + (d - micro.line_height) * 0.5, n, glass::INK);
    }
}

/* ------------------------------------------------------------------ */
/* Biblioteca e Catálogo                                              */
/* ------------------------------------------------------------------ */

/// A tela inteira da Biblioteca (todas as abas, inclusive o Catálogo).
#[allow(clippy::too_many_arguments)]
pub fn draw_library(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    visible: &[u32],
    ui: &UiState,
    width: f32,
    height: f32,
) {
    let f = frame(width, height);
    let s = f.s;
    let m = &ui.motion;
    let last = (SOURCES.len() - 1) as f32;
    // A cor de destaque é a da Home; as luzes do fundo ainda andam com a troca de aba.
    let color_at = m.tab_color.get(ui.source_filter as f32);
    let light = layout::HOME_ACCENT;
    glass::backdrop_with_art(list, width, height, light, color_at / last, if ui.console_art { 0.10 } else { 0.0 });
    /* A ARTE DO JOGO EM FOCO NO FUNDO, como na Home: ocupa o alto da tela, apagada e
     * fundindo no preto antes da grade, e troca (com o fade) a cada capa em que o foco para. */
    if ui.home_hero || ui.hero_prev_slice >= 0 {
        let art_h = (height * 0.62).round();
        // A arte anterior sumindo e a do jogo em foco acendendo, cada uma na sua vaga.
        let _ = list.hero_art(ui, 0.0, 0.0, width, art_h, 0.55, 0.70, 0.0);
        let ink = glass::INK;
        list.ramp(0.0, 0.0, (width * 0.55).round(), art_h, alpha(ink, 0.80), alpha(ink, 0.0), 0.0);
        list.shade(0.0, art_h * 0.30, width, art_h * 0.70 + 1.0, ink, 0.0);
        // Abaixo da arte, o mesmo preto em que ela funde: sem isso a borda dela virava
        // uma linha contra as luzes do fundo.
        list.rect(0.0, art_h, width, height - art_h, ink, 0.0);
    }

    top_bar(list, theme, atlas, fonts, ui, f);
    tabs(list, atlas, fonts, ui, f);

    /* A ABA RECOMP não é grade: é a lista dos ports e o painel do que está em foco. */
    if ui.source_filter == crate::recomp_screen::ABA {
        crate::recomp_screen::draw(list, atlas, fonts, ui, f, height, light);
        let legendas = crate::recomp_screen::legendas(ui);
        footer(list, atlas, fonts, ui, f, height, light, &legendas);
        return;
    }

    let g = grid(width, height, visible.len());
    list.set_clip_band(g.y - CLIP_SLACK * s, g.y + g.height + CLIP_SLACK * s);
    if visible.is_empty() {
        empty_state(list, atlas, fonts, ui, &g, light, s);
    } else {
        let view = m.scroll.get(ui.scroll);
        let above = (view / (g.cell_h * 0.5)).clamp(0.0, 1.0);
        let below = ((g.max_scroll() - view) / (g.cell_h * 0.5)).clamp(0.0, 1.0);
        // No topo da lista a segunda fileira cabe inteira: só a ponta da terceira some.
        let under = mix(FEATHER_START, FEATHER, above);
        list.set_clip_feather(mix(FEATHER_REST, FEATHER, above) * s, mix(FEATHER_REST, under, below) * s);
        list.clipped(|list| tiles(list, theme, atlas, fonts, library, visible, ui, &g, view, light, s));
        scrollbar(list, &g, view, f, light);
    }

    spotlight(list, theme, atlas, fonts, library, visible, ui, f, light);
    toolbar(list, theme, atlas, fonts, ui, f, light);
    footer(list, atlas, fonts, ui, f, height, light,
        "[A] Abrir   [X] Favoritar   [Y] Buscar   [LB] [RB] Abas   [MENU] Ajustes");
}

/// O login do Xbox pelo código, como num console: o endereço e o código, grandes, no
/// meio da tela. Nada abre sozinho: a pessoa digita no celular ou no PC.
#[allow(clippy::too_many_arguments)]
pub fn login_xbox(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32, s: f32, light: Color) {
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let code = atlas.font(fonts.hero_title);
    let w = 760.0 * s;
    // A altura sai do conteúdo: título, frase, código e a nota de baixo, sem encostar.
    let h = 40.0 * s + title.line_height + 18.0 * s + body.line_height + 34.0 * s + code.line_height + 20.0 * s + 34.0 * s + 52.0 * s;
    let (x, y) = ((width - w) * 0.5, (height - h) * 0.5);
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.78), 0.0);
    list.glow(x + w * 0.5, y + h * 0.5, w * 0.8, h * 0.9, alpha(light, 0.35));
    list.glass(x, y, w, h, alpha(glass::INK, 0.97), alpha(glass::WHITE, 0.30), 1.4 * s, 28.0 * s);
    let centro = |list: &mut QuadList, font: &Font, ty: f32, t: &str, cor: Color| {
        list.text(font, x + (w - font.measure(t)) * 0.5, ty, t, cor);
    };
    centro(list, title, y + 40.0 * s, "Entrar na conta do Xbox", glass::WHITE);
    let link = ui.xbox_link.trim_start_matches("https://").trim_start_matches("www.").to_string();
    centro(list, body, y + 40.0 * s + title.line_height + 18.0 * s, &format!("No celular ou no PC, acesse {link} e digite:"), glass::SOFT);
    let cy = y + 40.0 * s + title.line_height + 18.0 * s + body.line_height + 34.0 * s + 10.0 * s;
    list.glass(x + w * 0.5 - (code.measure(&ui.xbox_codigo) * 0.5 + 34.0 * s), cy - 10.0 * s,
        code.measure(&ui.xbox_codigo) + 68.0 * s, code.line_height + 20.0 * s, alpha(light, 0.22), alpha(glass::WHITE, 0.45), 1.2 * s, 18.0 * s);
    centro(list, code, cy, &ui.xbox_codigo, glass::WHITE);
    centro(list, atlas.font(fonts.micro), y + h - 34.0 * s, "Uma vez só: depois o Tungsten entra sozinho.", glass::FAINT);
}

/// A barra das abas: Biblioteca, Steam, Xbox, Catálogo, Clássicos.
fn tabs(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame) {
    let s = f.s;
    let m = &ui.motion;
    let y = TABS_Y * s;
    let h = TABS_H * s;
    let gap = 8.0 * s;
    let n = SOURCES.len();
    let bw = (f.w - 12.0 * s - gap * (n - 1) as f32) / n as f32;
    let (target, on) = match ui.focus {
        Focus::Sources(i) => (i, 1.0),
        _ => (ui.source_filter, 0.0),
    };
    let at = m.tab_lens.get(target as f32);
    let lens_on = m.tab_on.get(on);
    glass::panel(list, f.x, y, f.w, h, h * 0.5, s);
    let press = if on > 0.5 { motion::bump(m.press.linear(0.0, motion::PRESS)) } else { 0.0 };
    let inset = 5.0 * s * press;
    // A lente branca da Home: sólida com o foco nas abas, um marcador de vidro quando não.
    let (lx, ly, lw, lh) = (f.x + 6.0 * s + at * (bw + gap) + inset, y + 6.0 * s + inset, bw - inset * 2.0, h - 12.0 * s - inset * 2.0);
    // Líquida: estica no caminho e afina, e volta ao tamanho quando chega.
    let (sx, sy) = motion::stretch(target as f32 - at);
    let (lx, ly, lw, lh) = (lx - lw * (sx - 1.0) * 0.5, ly - lh * (sy - 1.0) * 0.5, lw * sx, lh * sy);
    list.glow(lx + lw * 0.5, ly + lh * 0.5, lw * 0.6, lh * 1.3, alpha(glass::WHITE, 0.14 * lens_on));
    list.glass(lx, ly, lw, lh, alpha(glass::WHITE, mix(0.12, 0.96, lens_on)), alpha(glass::WHITE, mix(0.30, 1.0, lens_on)), 1.2 * s, lh * 0.5);

    let body = atlas.font(fonts.sub);
    let icons = atlas.font(fonts.system_icons);
    let glyph = 26.0 * s;
    for (i, (label, _)) in SOURCES.iter().enumerate() {
        let e = (1.0 - (i as f32 - at).abs()).clamp(0.0, 1.0);
        let open = i == ui.source_filter;
        let lx = f.x + 6.0 * s + i as f32 * (bw + gap);
        list.alvo_foco(lx, y, bw, h, ui.focus == Focus::Sources(i), |ui, i| ui.focus = Focus::Sources(i), i);
        let room = bw - 32.0 * s - glyph - 12.0 * s;
        let lw = body.measure(label).min(room);
        let start = lx + (bw - glyph - 12.0 * s - lw) * 0.5;
        let tint = layout::HOME_ACCENT;
        let lit = if open { 1.0 } else { e };
        // Sob a lente branca acesa, as letras escurecem.
        let ink = mix_color(mix_color(glass::SOFT, glass::TEXT, lit), glass::INK, e * lens_on);
        symbol(list, icons, source_glyph(i), start, y + (h - glyph) * 0.5, glyph, ink);
        text(list, body, start + glyph + 12.0 * s, y + (h - body.line_height) * 0.5, label, room, ink);
        // A aba aberta guarda um traço de luz quando o foco anda por outra.
        if open && (at - i as f32).abs() > 0.5 {
            let bar = 36.0 * s;
            list.rect(lx + (bw - bar) * 0.5, y + h - 14.0 * s, bar, 3.0 * s, alpha(tint, 0.95), 1.5 * s);
        }
    }
}

/// O destaque acima da grade: o jogo em foco, grande, ou o nome da aba.
#[allow(clippy::too_many_arguments)]
fn spotlight(
    list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &Library,
    visible: &[u32], ui: &UiState, f: Frame, light: Color,
) {
    let s = f.s;
    let title = atlas.font(fonts.settings_title);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let x = f.x + 8.0 * s;
    // À esquerda dos filtros e da busca (que agora têm um lugar para cada filtro).
    let max = f.w - 1120.0 * s;
    let ty = BAR_Y * s + 2.0 * s;
    let my = ty + title.line_height + 6.0 * s;
    let ph = micro_bold.line_height + 8.0 * s;
    let at = list.mark();

    let game = (ui.focus == Focus::Grid)
        .then(|| visible.get(ui.selected).map(|&g| g as usize))
        .flatten()
        .filter(|&g| g < library.len());
    let mut buf_a = [0u8; 10];
    let mut buf_b = [0u8; 10];
    match game {
        Some(g) => {
            text(list, title, x, ty, library.title(g), max, glass::TEXT);
            let source = library.source[g];
            let mut pen = x;
            pen += pill(list, micro_bold, pen, my - 4.0 * s, ph, source_word(source), light, s) + 16.0 * s;
            let playing = !ui.running_target.is_empty() && ui.running_target == library.target(g);
            let baixando = library.baixando.get(g).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
            let hours = library.hours(g);
            let mut parts: [&str; 8] = [""; 8];
            let mut n = 0;
            if playing {
                parts[n] = "Em jogo agora";
                n += 1;
            }
            if baixando <= 100 {
                parts[n] = "Baixando";
                parts[n + 1] = digits(&mut buf_a, baixando as u32);
                n += 2;
            } else if source == Source::Catalogue {
                parts[n] = "Disponível para baixar";
                n += 1;
            } else if hours > 0 {
                parts[n] = digits(&mut buf_a, hours);
                parts[n + 1] = if hours == 1 { "hora jogada" } else { "horas jogadas" };
                n += 2;
            } else {
                parts[n] = "Ainda não jogado";
                n += 1;
            }
            let total = library.total.get(g).copied().unwrap_or(0) as u32;
            if total > 0 {
                parts[n] = digits(&mut buf_b, library.unlocked.get(g).copied().unwrap_or(0) as u32);
                parts[n + 1] = "de";
                n += 2;
            }
            if library.favorite[g] {
                parts[n] = "Favorito";
            }
            meta_line(list, micro, pen, my, x + max - pen, &parts, total, glass::SOFT);
        }
        None => {
            let (label, _) = SOURCES[ui.source_filter];
            text(list, title, x, ty, label, max, glass::TEXT);
            let mut pen = x;
            let kicker = match ui.source_filter {
                0 => "SUA COLEÇÃO",
                3 => "FONTES DO HYDRA",
                4 => "EMULADORES",
                _ => "CONTA",
            };
            pen += pill(list, micro_bold, pen, my - 4.0 * s, ph, kicker, light, s) + 16.0 * s;
            let count = layout::thousands(visible.len() as u32);
            let mode = if ui.mode == Mode::All { "" } else { ui.mode.label() };
            let status = if ui.source_filter == 3 { ui.catalogue_status.as_str() } else { "" };
            let noun = if visible.len() == 1 { "jogo" } else { "jogos" };
            let w = micro.measure(&count) + 6.0 * s;
            list.text(micro, pen, my, &count, glass::SOFT);
            run(list, micro, pen + w, my, x + max - pen - w, &[noun, mode, status], glass::SOFT);
        }
    }
    // O nome novo chega deslizando, junto com o anel; na troca de aba, vem do lado dela.
    let m = &ui.motion;
    if m.grid_in.running() && m.grid_dir != 0.0 {
        let p = m.grid_in.spring(0.0, motion::TAB_SLIDE - 0.10);
        list.shift_fade(at, (1.0 - p) * m.grid_dir * 120.0 * s, 0.0, p);
    } else {
        let p = m.card_focus.spring(0.0, motion::CARD_FOCUS);
        if p < 1.0 {
            list.shift_fade(at, 0.0, (1.0 - p) * 12.0 * s, mix(0.2, 1.0, p));
        }
    }
}

/// A linha de informação do jogo em foco. Números e palavras vêm em pares.
#[allow(clippy::too_many_arguments)]
fn meta_line(list: &mut QuadList, font: &Font, x: f32, y: f32, max: f32, parts: &[&str; 8], total: u32, color: Color) {
    let mut pen = x;
    let end = x + max;
    let mut i = 0;
    let mut first = true;
    let mut buf = [0u8; 10];
    let total_text = digits(&mut buf, total);
    while i < parts.len() {
        let a = parts[i];
        if a.is_empty() {
            i += 1;
            continue;
        }
        if !first {
            if pen + font.measure("  ·  ") > end {
                return;
            }
            pen += list.text(font, pen, y, "  ·  ", alpha(color, 0.6));
        }
        first = false;
        let numeric = a.bytes().all(|b| b.is_ascii_digit());
        if numeric && i + 1 < parts.len() {
            let b = parts[i + 1];
            pen += list.text(font, pen, y, a, glass::TEXT);
            if b == "de" {
                pen += list.text(font, pen, y, " de ", color);
                pen += list.text(font, pen, y, total_text, glass::TEXT);
                pen += list.text(font, pen, y, " conquistas", color);
            } else if b.is_empty() {
                pen += list.text(font, pen, y, "%", glass::TEXT);
            } else {
                pen += list.text(font, pen, y, " ", color);
                let room = end - pen;
                if room <= 0.0 {
                    return;
                }
                let w = font.measure(b).min(room);
                text(list, font, pen, y, b, room, color);
                pen += w;
            }
            i += 2;
        } else {
            let room = end - pen;
            if room <= 0.0 {
                return;
            }
            let w = font.measure(a).min(room);
            text(list, font, pen, y, a, room, color);
            pen += w;
            i += 1;
        }
    }
}

/// Filtros e busca, à direita do destaque.
#[allow(clippy::too_many_arguments)]
fn toolbar(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame, light: Color) {
    let s = f.s;
    let m = &ui.motion;
    let h = 64.0 * s;
    let y = BAR_Y * s + 8.0 * s;
    let search_w = 340.0 * s;
    let body = atlas.font(fonts.sub);
    // Um lugar para CADA filtro: eram três vagas para quatro, e o quarto ("Recentes")
    // caía dentro da busca.
    let modes = Mode::ALL.len();
    let seg_w = Mode::ALL.iter().map(|m| body.measure(m.label())).fold(0.0f32, f32::max) + 44.0 * s;
    let seg_total = seg_w * modes as f32 + 12.0 * s;
    let search_x = f.x + f.w - search_w;
    let seg_x = search_x - 18.0 * s - seg_total;

    // Os filtros num trilho só, com a lente branca que desliza entre eles.
    let mode_index = Mode::ALL.iter().position(|mode| *mode == ui.mode).unwrap_or(0);
    let (target, on) = match ui.focus {
        Focus::Header(i) | Focus::Modes(i) if i < modes => (i, 1.0),
        _ => (mode_index, 0.0),
    };
    let at = m.mode_lens.get(target as f32);
    let lens_on = m.mode_on.get(on);
    glass::panel(list, seg_x, y, seg_total, h, h * 0.5, s);
    let press = if on > 0.5 { motion::bump(m.press.linear(0.0, motion::PRESS)) } else { 0.0 };
    let inset = 4.0 * s * press;
    let (lx, ly, lw, lh) = (seg_x + 6.0 * s + at * seg_w + inset, y + 6.0 * s + inset, seg_w - inset * 2.0, h - 12.0 * s - inset * 2.0);
    let (sx, sy) = motion::stretch(target as f32 - at);
    let (lx, ly, lw, lh) = (lx - lw * (sx - 1.0) * 0.5, ly - lh * (sy - 1.0) * 0.5, lw * sx, lh * sy);
    list.glow(lx + lw * 0.5, ly + lh * 0.5, lw * 0.6, lh * 1.3, alpha(glass::WHITE, 0.14 * lens_on));
    list.glass(lx, ly, lw, lh, alpha(glass::WHITE, mix(0.12, 0.96, lens_on)), alpha(glass::WHITE, mix(0.30, 1.0, lens_on)), 1.2 * s, lh * 0.5);
    for (i, mode) in Mode::ALL.iter().enumerate() {
        let e = (1.0 - (i as f32 - at).abs()).clamp(0.0, 1.0);
        let lit = if i == mode_index { 1.0 } else { e };
        list.alvo_foco(seg_x + 6.0 * s + i as f32 * seg_w, y, seg_w, h,
            matches!(ui.focus, Focus::Header(k) | Focus::Modes(k) if k == i), |ui, i| ui.focus = Focus::Header(i), i);
        let label = mode.label();
        let lw = body.measure(label);
        let ink = mix_color(mix_color(glass::SOFT, glass::TEXT, lit), glass::INK, e * lens_on);
        list.text(body, seg_x + 6.0 * s + i as f32 * seg_w + (seg_w - lw) * 0.5,
            y + (h - body.line_height) * 0.5, label, ink);
    }

    // A busca.
    let focused = ui.focus == Focus::Search || ui.focus == Focus::Header(H_BUSCA);
    list.alvo_foco(search_x, y, search_w, h, focused, |ui, i| ui.focus = Focus::Header(i), H_BUSCA);
    if focused {
        glass::lens(list, search_x, y, search_w, h, h * 0.5, 1.0, light, s);
    } else {
        glass::panel(list, search_x, y, search_w, h, h * 0.5, s);
    }
    let glyph = 26.0 * s;
    symbol(list, atlas.font(fonts.system_icons), icon::SEARCH, search_x + h * 0.40, y + (h - glyph) * 0.5, glyph,
        if focused { glass::TEXT } else { glass::SOFT });
    let tx = search_x + h * 0.40 + glyph + 14.0 * s;
    let room = search_w - (tx - search_x) - 24.0 * s;
    let (shown, color) = if ui.query.is_empty() {
        ("Buscar jogos", glass::FAINT)
    } else {
        (ui.query.as_str(), glass::TEXT)
    };
    text(list, body, tx, y + (h - body.line_height) * 0.5, shown, room, color);
    if focused {
        let caret = (tx + body.measure(&ui.query) + 2.0 * s).min(search_x + search_w - 22.0 * s);
        list.rect(caret, y + 16.0 * s, 2.0 * s, h - 32.0 * s, glass::TEXT, 1.0 * s);
    }
}

/// As capas visíveis e o anel de foco.
#[allow(clippy::too_many_arguments)]
fn tiles(
    list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &Library,
    visible: &[u32], ui: &UiState, g: &Grid, view: f32, light: Color, s: f32,
) {
    let m = &ui.motion;
    let velocity = m.scroll.velocity();
    let wave_max = WAVE_MAX * s;
    let reach = (CLIP_SLACK + WAVE_MAX) * s;
    let first_row = (((view - reach) / g.cell_h).floor() as i32).max(0) as u32;
    let last_row = (((view + g.height + reach) / g.cell_h).ceil().max(0.0) as u32).min(g.rows);
    let focus_col = m.grid_col.get((ui.selected % g.columns.max(1) as usize) as f32);
    let pull = 1.0 - SPEED_SHRINK * (velocity.abs() / (g.cell_h * 8.0)).min(1.0);
    let top_row = (view / g.cell_h).floor().max(0.0) as u32;
    let arriving = m.card_focus.ease(0.0, motion::CARD_FOCUS);
    let grid_focus = ui.focus == Focus::Grid;
    let cover_w = g.cell_w - PAD_X * 2.0 * s;
    let cover_h = (cover_w * 1.5).round();
    let cascading = m.grid_in.running();

    for row in first_row..last_row {
        for column in 0..g.columns {
            let slot = (row * g.columns + column) as usize;
            if slot >= visible.len() {
                break;
            }
            let game = visible[slot] as usize;
            let x = g.x + column as f32 * g.cell_w + PAD_X * s;
            let away = (column as f32 - focus_col).abs() / g.columns as f32;
            let wave = (velocity * WAVE_SECONDS * away).clamp(-wave_max, wave_max);
            let y = g.y + row as f32 * g.cell_h - view + PAD_Y * s + wave;
            let focus = if !grid_focus {
                0.0
            } else if slot == ui.selected {
                arriving
            } else if slot == m.card_from {
                1.0 - arriving
            } else {
                0.0
            };
            let at = list.mark();
            let playing = !ui.running_target.is_empty() && ui.running_target == library.target(game);
            let art = (m.arte.opacidade(game as u32), m.arte.antes(game as u32));
            // O trailer no lugar da capa: só na capa em foco, depois dos três segundos.
            let video = (grid_focus && ui.grid_preview == Some(slot) && slot == ui.selected && ui.media_ready)
                .then(|| m.media_in.ease(0.0, motion::MEDIA_IN))
                .unwrap_or(0.0);
            tile(list, theme, atlas, fonts, library, game, x, y, cover_w, cover_h, s, focus, playing, light, art, video);
            // A grade rola para manter o foco no meio: só o clique leva o foco.
            list.alvo_clique(x, y, cover_w, cover_h, grid_focus && slot == ui.selected, |ui, i| { ui.focus = Focus::Grid; ui.selected = i; }, slot);
            // Sem custo guardado: sai da posição, e parada não muda nada.
            let out = ((g.y - y).max(y + cover_h - (g.y + g.height)) / cover_h).clamp(0.0, 1.0);
            let k = (1.0 - EDGE_SHRINK * out) * pull;
            if focus <= 0.001 {
                list.scale_from(at, x + cover_w * 0.5, y + cover_h * 0.5, k);
            }
            if cascading {
                if m.grid_dir != 0.0 {
                    /* TROCA DE ABA: a grade inteira desliza do lado da aba nova, como uma
                     * página, com a curva de mola; cada coluna um tiquinho atrás da outra
                     * dá a leitura de material, sem virar onda. */
                    let lag = column as f32 * 0.012;
                    let p = m.grid_in.spring(lag, motion::TAB_SLIDE - 0.10);
                    if p < 1.0 {
                        list.shift_fade(at, (1.0 - p) * m.grid_dir * 340.0 * s, 0.0, p.min(1.0));
                    }
                } else {
                    let k = (row.saturating_sub(top_row) * g.columns + column) as f32;
                    let p = m.grid_in.ease(k.min(CASCADE_MAX) * CASCADE_STEP, motion::SECTION_IN);
                    if p < 1.0 {
                        list.shift_fade(at, 0.0, (1.0 - p) * 34.0 * s, p);
                    }
                }
            }
        }
    }

    // O anel: anda de capa em capa, e some quando o foco sai da grade.
    if ui.selected < visible.len() {
        let columns = g.columns as usize;
        let col = m.grid_col.get((ui.selected % columns) as f32);
        let row = m.grid_row.get((ui.selected / columns) as f32);
        let on = m.grid_on.get(if grid_focus { 1.0 } else { 0.0 });
        if on > 0.001 {
            let x = g.x + col * g.cell_w + PAD_X * s;
            let y = g.y + row * g.cell_h - view + PAD_Y * s;
            let ex = cover_w * LIFT * 0.5 + 7.0 * s;
            let ey = cover_h * LIFT * 0.5 + 7.0 * s;
            let r = 14.0 * s * (1.0 + LIFT) + 7.0 * s;
            let press = motion::bump(m.press.linear(0.0, motion::PRESS));
            let squeeze = 5.0 * s * press;
            let at = list.mark();
            // Traço sólido e nítido, como o foco de um console; o halo da cor
            // da aba fica por fora, para o anel ler em qualquer capa.
            let (rx, ry) = (x - ex + squeeze, y - ey + squeeze);
            let (rw, rh) = (cover_w + ex * 2.0 - squeeze * 2.0, cover_h + ey * 2.0 - squeeze * 2.0);
            list.bordered(rx - 3.0 * s, ry - 3.0 * s, rw + 6.0 * s, rh + 6.0 * s, [0.0; 4],
                alpha(mix_color(light, glass::WHITE, 0.25), 0.55 * on), 3.0 * s, r + 3.0 * s);
            list.bordered(rx, ry, rw, rh, [0.0; 4], alpha(glass::WHITE, on), 3.5 * s, r);
            if cascading {
                let p = m.grid_in.ease(0.0, motion::SECTION_IN);
                list.shift_fade(at, 0.0, 0.0, p);
            }
        }
    }
}

/// Uma capa. A capa é o cartão: sem moldura, sem texto embaixo.
#[allow(clippy::too_many_arguments)]
fn tile(
    list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &Library, game: usize,
    x: f32, y: f32, w: f32, h: f32, s: f32, focus: f32, playing: bool, light: Color, (art, antes): (f32, i32),
    video: f32,
) {
    let r = 14.0 * s;
    let start = list.mark();
    // Só a capa em foco tem sombra e luz. Uma sombra por capa pintava uma tela e meia de
    // pixels por quadro em 4K, quase invisível sobre o fundo escuro.
    if focus > 0.001 {
        list.glow(x + w * 0.5, y + h * 0.64, w * 0.70, h * 0.56, alpha(glass::INK, 0.60 * focus));
        list.glow(x + w * 0.5, y + h * 0.5, w * 1.15, h * 0.80, alpha(light, 0.62 * focus));
    }
    let has_art = library.cover[game] >= 0;
    if has_art && art < 1.0 && antes >= 0 {
        // A capa foi refeita: a nova se dissolve sobre a velha, sem passar pelo degradê.
        list.cover(x, y, w, h, antes as u32, r);
    } else if !has_art || art < 1.0 {
        placeholder(list, atlas, fonts, library, game, x, y, w, h, r, s);
    }
    if has_art {
        let at = list.mark();
        list.cover(x, y, w, h, library.cover[game] as u32, r);
        list.shift_fade(at, 0.0, 0.0, art);
    }
    // O trailer por cima da capa, recortado no formato dela (o meio do quadro), e o nome
    // do jogo no pé, porque a capa com o título sumiu.
    if video > 0.0 {
        list.media(x, y, w, h, video, 0.5, r);
        list.shade(x, y + h * 0.55, w, h * 0.45, alpha(glass::INK, 0.90 * video), r);
        let font = atlas.font(fonts.micro_bold);
        let at = list.mark();
        wrap_bottom(list, font, x + 12.0 * s, y + h - 12.0 * s, library.title(game), w - 24.0 * s, 2, glass::TEXT);
        list.shift_fade(at, 0.0, 0.0, video);
        // Um selo pequeno de "tocando", no canto.
        let d = 28.0 * s;
        list.glass(x + w - d - 9.0 * s, y + 9.0 * s, d, d, alpha(glass::INK, 0.6 * video), alpha(glass::WHITE, 0.5 * video), 1.0 * s, d * 0.5);
        symbol(list, atlas.font(fonts.system_icons), icon::PLAY, x + w - d - 9.0 * s + d * 0.26, y + 9.0 * s + d * 0.24, d * 0.52, alpha(light, video));
    }
    // Aro fino em repouso; no foco quem desenha a borda é o anel.
    list.glass(x, y, w, h, [0.0; 4], alpha(glass::WHITE, mix(0.18, 0.05, focus)), 1.1 * s, r);

    let baixando = library.baixando.get(game).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let (progress, bar_color) = if baixando <= 100 {
        (baixando as f32 / 100.0, light)
    } else {
        (library.progress(game), glass::WHITE)
    };
    let pad = 12.0 * s;
    if progress > 0.0 || baixando <= 100 {
        list.shade(x, y + h * 0.62, w, h * 0.38, alpha(glass::INK, 0.85), r);
        let by = y + h - pad - 5.0 * s;
        list.rect(x + pad, by, w - pad * 2.0, 5.0 * s, alpha(glass::WHITE, 0.20), 2.5 * s);
        list.rect(x + pad, by, (w - pad * 2.0) * progress.clamp(0.0, 1.0), 5.0 * s, bar_color, 2.5 * s);
    }

    let micro = atlas.font(fonts.micro_bold);
    let ph = micro.line_height + 6.0 * s;
    let completion = if playing { Completion::Playing } else { library.completion[game] };
    if baixando <= 100 {
        pill(list, micro, x + 9.0 * s, y + 9.0 * s, ph, "BAIXANDO", light, s);
    } else if completion != Completion::None {
        let color = match completion {
            Completion::Completed => theme.green,
            Completion::Playing => light,
            Completion::Backlog => theme.yellow,
            _ => glass::INK,
        };
        pill(list, micro, x + 9.0 * s, y + 9.0 * s, ph, completion_word(completion), color, s);
    }
    if library.favorite[game] {
        let d = 34.0 * s;
        let bx = x + w - d - 9.0 * s;
        let by = y + 9.0 * s;
        list.glass(bx, by, d, d, alpha(glass::INK, 0.62), alpha(glass::WHITE, 0.5), 1.0 * s, d * 0.5);
        symbol(list, atlas.font(fonts.system_icons), icon::HEART_FILL, bx + d * 0.22, by + d * 0.24, d * 0.56,
            [1.0, 0.45, 0.62, 1.0]);
    }
    list.scale_from(start, x + w * 0.5, y + h * 0.5, 1.0 + LIFT * focus);
}

/// A capa enquanto a arte não chegou (ou não existe): degradê estável do
/// título, o ícone da origem e o nome em até três linhas no pé.
#[allow(clippy::too_many_arguments)]
fn placeholder(
    list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, library: &Library, game: usize,
    x: f32, y: f32, w: f32, h: f32, r: f32, s: f32,
) {
    let title = library.title(game);
    let (from, to) = layout::cover_colors(title);
    list.ramp(x, y, w, h, from, to, r);
    list.glow(x + w * 0.3, y + h * 0.2, w * 0.8, h * 0.5, alpha(glass::WHITE, 0.07));
    list.shade(x, y + h * 0.40, w, h * 0.60, alpha(glass::INK, 0.75), r);
    let index = match library.source[game] {
        Source::Steam => 1,
        Source::Xbox => 2,
        Source::Catalogue => 3,
        Source::Classics => 4,
        Source::Recomp => 5,
        Source::Local => 0,
    };
    let size = w * 0.30;
    symbol(list, atlas.font(fonts.system_icons), source_glyph(index), x + (w - size) * 0.5, y + h * 0.26, size,
        alpha(glass::WHITE, 0.30));
    let font = atlas.font(fonts.cover);
    let pad = 14.0 * s;
    wrap_bottom(list, font, x + pad, y + h - pad, title, w - pad * 2.0, 3, glass::TEXT);
}

/// Os cortes de até `max_lines` linhas, sem alocar: cada linha é uma fatia
/// do título, e a última leva o resto (quem desenha põe as reticências).
fn wrap_cuts(value: &str, max: f32, max_lines: usize, advance: impl Fn(char) -> f32) -> ([(usize, usize); 4], usize) {
    let mut out = [(0, 0); 4];
    let max_lines = max_lines.clamp(1, out.len());
    let mut n = 0;
    let mut start = 0;
    while n < max_lines {
        while value[start..].starts_with(' ') {
            start += 1;
        }
        if start >= value.len() {
            break;
        }
        if n == max_lines - 1 {
            out[n] = (start, value.len());
            n += 1;
            break;
        }
        let mut width = 0.0;
        let mut end = value.len();
        let mut last_space = None;
        for (offset, ch) in value[start..].char_indices() {
            let i = start + offset;
            if ch == ' ' {
                last_space = Some(i);
            }
            width += advance(ch);
            if width > max && i > start {
                end = match last_space {
                    Some(p) if p > start => p,
                    _ => i,
                };
                break;
            }
        }
        out[n] = (start, end);
        n += 1;
        start = end;
        if end >= value.len() {
            break;
        }
    }
    (out, n)
}

/// O título em até `max_lines` linhas, alinhado pelo pé da capa.
#[allow(clippy::too_many_arguments)]
fn wrap_bottom(list: &mut QuadList, font: &Font, x: f32, bottom: f32, value: &str, max: f32, max_lines: usize, color: Color) {
    let (lines, count) = wrap_cuts(value, max, max_lines, |c| font.glyph(c).advance);
    let mut y = bottom - count as f32 * font.line_height;
    for &(a, b) in &lines[..count] {
        text(list, font, x, y, value[a..b].trim_end(), max, color);
        y += font.line_height;
    }
}

fn scrollbar(list: &mut QuadList, g: &Grid, view: f32, f: Frame, light: Color) {
    let content = g.content_height();
    if content <= g.height + 1.0 {
        return;
    }
    let s = f.s;
    let w = 6.0 * s;
    let x = f.x + f.w - w - 4.0 * s;
    list.glass(x, g.y, w, g.height, alpha(glass::WHITE, 0.05), alpha(glass::WHITE, 0.12), 1.0 * s, w * 0.5);
    let thumb = (g.height * g.height / content).max(52.0 * s);
    let travel = g.height - thumb;
    let p = if g.max_scroll() > 0.0 { (view / g.max_scroll()).clamp(0.0, 1.0) } else { 0.0 };
    list.glass(x, g.y + travel * p, w, thumb, alpha(mix_color(light, glass::WHITE, 0.4), 0.85),
        alpha(glass::WHITE, 0.6), 1.0 * s, w * 0.5);
}

fn empty_state(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, g: &Grid, light: Color, s: f32) {
    let catalogue = ui.source_filter == 3;
    let searching = !ui.query.is_empty();
    let (glyph, heading, message, hint) = if searching {
        (icon::SEARCH, "Nada com esse nome", "Tente outra palavra ou limpe a busca.", "[Y] Buscar de novo")
    } else if catalogue && (ui.catalogue_working || (ui.catalogue_sources > 0 && ui.sources.is_empty())) {
        // Há fontes: o catálogo está chegando, não vazio.
        let line = if ui.catalogue_status.is_empty() { "Lendo as fontes do Hydra…" } else { ui.catalogue_status.as_str() };
        (icon::REFRESH, "Preparando o catálogo", line, "[LB] [RB] Trocar de aba")
    } else if catalogue && !ui.sources.is_empty() {
        let line = if ui.catalogue_status.is_empty() { "As fontes cadastradas não trouxeram jogos." } else { ui.catalogue_status.as_str() };
        (icon::SHOP, "Nenhum jogo nas fontes", line, "[MENU] Ajustes, depois Fontes")
    } else if catalogue {
        (icon::SHOP, "O catálogo está vazio", "Adicione fontes no formato do Hydra para ver o que dá para baixar.",
            "[MENU] Ajustes, depois Fontes")
    } else if ui.mode == Mode::Favorites {
        (icon::HEART_FILL, "Nenhum favorito ainda", "Aperte X numa capa para guardar o jogo aqui.", "[LT] [RT] Trocar filtro")
    } else {
        (source_glyph(ui.source_filter), "Nenhum jogo aqui", "Os jogos instalados neste PC aparecem sozinhos.",
            "[LB] [RB] Trocar de aba")
    };
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let w = 980.0 * s;
    let h = 330.0 * s;
    let x = g.x + (g.width - w) * 0.5;
    let y = g.y + ((g.height - h) * 0.5).max(0.0) - 10.0 * s;
    let at = list.mark();
    list.glow(x + w * 0.5, y + h * 0.4, w * 0.6, h * 0.8, alpha(light, 0.18));
    glass::panel(list, x, y, w, h, 40.0 * s, s);
    let d = 76.0 * s;
    glass::orb(list, x + (w - d) * 0.5, y + 30.0 * s, d, light, s);
    symbol(list, atlas.font(fonts.system_icons), glyph, x + (w - d * 0.5) * 0.5, y + 30.0 * s + d * 0.25, d * 0.5, glass::TEXT);
    let ty = y + 30.0 * s + d + 18.0 * s;
    list.text(title, x + (w - title.measure(heading)) * 0.5, ty, heading, glass::TEXT);
    let by = ty + title.line_height + 4.0 * s;
    let mw = body.measure(message).min(w - 80.0 * s);
    text(list, body, x + (w - mw) * 0.5, by, message, w - 80.0 * s, glass::SOFT);
    let micro = atlas.font(fonts.micro);
    let cap_h = 48.0 * s;
    let cy = by + body.line_height + 18.0 * s;
    // A legenda mede o próprio desenho: ícones de controle têm largura própria.
    let probe = list.mark();
    let hw = list.prompt(micro, ui, 0.0, -1000.0, hint, glass::TEXT);
    list.truncate(probe);
    let cw = hw + 56.0 * s;
    glass::panel(list, x + (w - cw) * 0.5, cy, cw, cap_h, cap_h * 0.5, s);
    list.prompt(micro, ui, x + (w - hw) * 0.5, cy + (cap_h - micro.line_height) * 0.5, hint, glass::TEXT);
    let p = ui.motion.grid_in.ease(0.0, motion::SECTION_IN);
    if p < 1.0 {
        list.shift_fade(at, 0.0, (1.0 - p) * 30.0 * s, p);
    }
}

/// A barra de legendas, igual à da Home; à direita, o jogo aberto ou o estado.
#[allow(clippy::too_many_arguments)]
pub(crate) fn footer(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame, height: f32, light: Color, hints: &str) {
    let s = f.s;
    let h = FOOT_H * s;
    let y = height - FOOT_GAP * s - h;
    // Uma faixa escura por baixo esconde a grade que rola até ali.
    list.shade(0.0, y - 46.0 * s, f.x * 2.0 + f.w, h + 46.0 * s + FOOT_GAP * s, alpha(glass::INK, 0.9), 0.0);
    glass::footer(list, f.x, y, f.w, h, s);
    let small = atlas.font(fonts.micro);
    let used = list.prompt(small, ui, f.x + 30.0 * s, y + (h - small.line_height) * 0.5, hints, glass::SOFT);
    let right = f.x + f.w - 30.0 * s;
    let room = f.w - used - 100.0 * s;
    if room < 80.0 * s {
        return;
    }
    let ty = y + (h - small.line_height) * 0.5;
    if !ui.running_name.is_empty() {
        let label = "EM JOGO  ";
        let lw = small.measure(label);
        let nw = small.measure(&ui.running_name).min(room - lw - 24.0 * s);
        let x = right - nw - lw;
        list.glow(x - 14.0 * s, y + h * 0.5, 10.0 * s, 10.0 * s, alpha(light, 0.9));
        list.rect(x - 18.0 * s, y + h * 0.5 - 4.0 * s, 8.0 * s, 8.0 * s, light, 4.0 * s);
        list.text(small, x, ty, label, light);
        text(list, small, x + lw, ty, &ui.running_name, nw + 1.0, glass::TEXT);
    } else if !ui.status.is_empty() {
        let w = small.measure(&ui.status).min(room);
        text(list, small, right - w, ty, &ui.status, room, glass::TEXT);
    }
}

/* ------------------------------------------------------------------ */
/* Downloads                                                          */
/* ------------------------------------------------------------------ */

/// A fila de downloads, com a mesma moldura.
///
/// AS COLUNAS NUMÉRICAS SÃO ANCORADAS EM X FIXO, fração do painel: "9,8 MB/s"
/// virando "12,3 MB/s" não empurra a coluna do tempo.
#[allow(clippy::too_many_arguments)]
pub fn draw_downloads(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &crate::library::Library, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    let accent = glass::tint(2);
    glass::backdrop_with_art(list, width, height, accent, 0.35, if ui.console_art { 0.16 } else { 0.0 });
    top_bar(list, theme, atlas, fonts, ui, f);

    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let icons = atlas.font(fonts.system_icons);
    let enter = |k: usize| ui.motion.screen_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);

    // Título e, à direita, a pasta e o espaço livre numa cápsula.
    let at = list.mark();
    let ty = 136.0 * s;
    list.tracked_text(micro, f.x + 8.0 * s, ty, "FILA DE DOWNLOADS", mix_color(accent, glass::WHITE, 0.45), 2.0 * s);
    list.text(title, f.x + 8.0 * s, ty + 30.0 * s, "Downloads", glass::TEXT);
    let line = if !ui.download_conta.is_empty() {
        ui.download_conta.as_str()
    } else {
        ui.download_status.as_str()
    };
    text(list, micro, f.x + 8.0 * s, ty + 30.0 * s + title.line_height + 2.0 * s, line, 900.0 * s, glass::SOFT);
    let cap_w = 620.0 * s;
    let cap_h = 84.0 * s;
    let cx = f.x + f.w - cap_w;
    let cy = 150.0 * s;
    glass::panel(list, cx, cy, cap_w, cap_h, cap_h * 0.5, s);
    let d = 56.0 * s;
    glass::orb(list, cx + 14.0 * s, cy + (cap_h - d) * 0.5, d, accent, s);
    symbol(list, icons, icon::FOLDER, cx + 14.0 * s + d * 0.25, cy + (cap_h - d) * 0.5 + d * 0.25, d * 0.5, glass::TEXT);
    let px = cx + 14.0 * s + d + 16.0 * s;
    let pw = cap_w - (px - cx) - 150.0 * s;
    let folder = if ui.download_pasta.is_empty() { "Pasta padrão" } else { ui.download_pasta.as_str() };
    let top = cy + (cap_h - micro_bold.line_height - micro.line_height) * 0.5;
    text(list, micro_bold, px, top, folder, pw, glass::TEXT);
    text(list, micro, px, top + micro_bold.line_height, &ui.download_livre, pw, glass::SOFT);
    list.prompt(micro, ui, cx + cap_w - 130.0 * s, cy + (cap_h - micro.line_height) * 0.5, "[LB] [RB]", glass::SOFT);
    let p = enter(0);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let y0 = 290.0 * s;
    let foot_y = height - FOOT_GAP * s - FOOT_H * s;
    let at = list.mark();
    if !ui.debrid_ok && ui.downloads.is_empty() {
        debrid_entry(list, atlas, fonts, ui, f, y0, foot_y);
        let p = enter(1);
        list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);
        footer(list, atlas, fonts, ui, f, height, accent, "[A] Entrar com código   [X] Colar chave   [Y] Digitar chave   [B] Voltar");
        return;
    }
    if ui.downloads.is_empty() {
        let w = f.w;
        let h = 220.0 * s;
        glass::panel(list, f.x, y0, w, h, 40.0 * s, s);
        let d = 76.0 * s;
        glass::orb(list, f.x + 48.0 * s, y0 + (h - d) * 0.5, d, accent, s);
        symbol(list, icons, icon::DOWNLOAD, f.x + 48.0 * s + d * 0.25, y0 + (h - d) * 0.5 + d * 0.25, d * 0.5, glass::TEXT);
        let tx = f.x + 48.0 * s + d + 32.0 * s;
        list.text(title, tx, y0 + h * 0.5 - title.line_height + 6.0 * s, "Nada baixando agora", glass::TEXT);
        list.text(body, tx, y0 + h * 0.5 + 10.0 * s, "Escolha um jogo no Catálogo e aperte Baixar.", glass::SOFT);
        let p = enter(1);
        list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);
        footer(list, atlas, fonts, ui, f, height, accent, "[B] Voltar   [LB] [RB] Pasta");
        return;
    }

    let row_h = 116.0 * s;
    let pitch = 130.0 * s;
    let room = (foot_y - 24.0 * s - y0).max(row_h);
    let visible = ((room + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let first = ui.download_sel.saturating_sub(visible.saturating_sub(1));
    let on_list = ui.focus == Focus::Grid;
    let sel_at = ui.motion.dl_row.get(ui.download_sel as f32) - first as f32;
    for i in 0..visible.min(ui.downloads.len() - first) {
        glass::panel(list, f.x, y0 + i as f32 * pitch, f.w, row_h, row_h * 0.5, s);
    }
    if on_list {
        let press = motion::bump(ui.motion.press.linear(0.0, motion::PRESS));
        let inset = 5.0 * s * press;
        let ly = y0 + sel_at.clamp(-0.5, visible as f32 - 0.5) * pitch;
        glass::lens(list, f.x + inset, ly + inset, f.w - inset * 2.0, row_h - inset * 2.0, row_h * 0.5 - inset, 1.0, accent, s);
    }
    for (pos, row) in ui.downloads.iter().enumerate().skip(first).take(visible) {
        let y = y0 + (pos - first) as f32 * pitch;
        list.alvo_clique(f.x, y, f.w, row_h, on_list && pos == ui.download_sel, |ui, i| { ui.focus = Focus::Grid; ui.download_sel = i; if let Some(id) = ui.downloads.get(i).map(|l| l.id) { ui.download_pick = id; } ui.download_confirm = 0; }, pos);
        let e = if on_list { (1.0 - (pos as f32 - first as f32 - sel_at).abs()).clamp(0.0, 1.0) } else { 0.0 };
        let color = match row.cor {
            1 => theme.green,
            2 => theme.yellow,
            3 => glass::FAINT,
            _ => accent,
        };
        let mut d = 64.0 * s;
        let ox = f.x + 30.0 * s;
        // A CAPA DO JOGO no lugar do ícone, quando a biblioteca tem: a pessoa acha
        // o download pela arte, como acha o jogo na grade.
        let capa = (!row.alvo.is_empty())
            .then(|| (0..library.len()).find(|&i| library.target(i) == row.alvo))
            .flatten()
            .map(|i| library.cover[i])
            .filter(|&c| c >= 0);
        if let Some(c) = capa {
            let ch = row_h - 24.0 * s;
            let cw = ch * 0.75;
            list.cover(ox, y + (row_h - ch) * 0.5, cw, ch, c as u32, 12.0 * s);
            if row.cor == 1 {
                let b = 30.0 * s;
                let (bx, by) = (ox + cw - b * 0.6, y + (row_h + ch) * 0.5 - b * 0.6);
                glass::orb(list, bx, by, b, color, s);
                symbol(list, icons, icon::CHECK, bx + b * 0.2, by + b * 0.2, b * 0.6, glass::TEXT);
            }
            d = cw;
        } else {
            glass::orb(list, ox, y + (row_h - d) * 0.5, d, color, s);
            symbol(list, icons, if row.cor == 1 { icon::CHECK } else { icon::DOWNLOAD }, ox + d * 0.25, y + (row_h - d) * 0.5 + d * 0.25, d * 0.5, glass::TEXT);
        }

        let tx = ox + d + 24.0 * s;
        let col_left = f.x + f.w * 0.88;
        let col_speed = f.x + f.w * 0.74;
        let col_label = f.x + f.w * 0.52;
        let ty = y + 18.0 * s;
        text(list, body, tx, ty, &row.titulo, col_label - tx - 24.0 * s, mix_color(glass::SOFT, glass::TEXT, 0.6 + 0.4 * e));
        let ph = micro_bold.line_height + 8.0 * s;
        let pw = pill(list, micro_bold, col_label, ty + (body.line_height - ph) * 0.5, ph, &row.rotulo, alpha(color, 0.9), s);
        if !row.percentual.is_empty() {
            list.text(body, col_label + pw + 14.0 * s, ty, &row.percentual, glass::TEXT);
        }
        if !row.velocidade.is_empty() {
            list.text(body, col_speed, ty, &row.velocidade, glass::TEXT);
        }
        if !row.falta.is_empty() {
            text(list, micro, col_left, ty + (body.line_height - micro.line_height) * 0.5, &row.falta, f.x + f.w - 40.0 * s - col_left, glass::SOFT);
        }

        // A segunda linha: o motivo, ou o caminho, o arquivo da vez e o tamanho.
        let dy = ty + body.line_height + 4.0 * s;
        let max = f.x + f.w - 50.0 * s - tx;
        if !row.motivo.is_empty() {
            text(list, micro, tx, dy, &row.motivo, max, if row.cor == 2 { theme.yellow } else { glass::SOFT });
        } else {
            let mut a = [0u8; 10];
            let mut b = [0u8; 10];
            let mut pen = tx;
            let w = micro.measure(&row.caminho).min(max * 0.6);
            text(list, micro, pen, dy, &row.caminho, max * 0.6, glass::SOFT);
            pen += w;
            if row.arquivos.1 > 1 {
                pen += list.text(micro, pen, dy, "  ·  arquivo ", glass::SOFT);
                pen += list.text(micro, pen, dy, digits(&mut a, row.arquivos.0 as u32), glass::TEXT);
                pen += list.text(micro, pen, dy, " de ", glass::SOFT);
                pen += list.text(micro, pen, dy, digits(&mut b, row.arquivos.1 as u32), glass::TEXT);
            }
            if !row.tamanho.is_empty() {
                // Sem caminho nem arquivo antes (Steam, mod), o tamanho abre a linha.
                if pen > tx { pen += list.text(micro, pen, dy, "  ·  ", glass::SOFT); }
                text(list, micro, pen, dy, &row.tamanho, tx + max - pen, glass::SOFT);
            }
        }

        // A barra existe em todos os estados: só muda de cor e comprimento.
        let bx = tx;
        let bw = f.x + f.w - 50.0 * s - bx;
        let by = y + row_h - 20.0 * s;
        list.rect(bx, by, bw, 6.0 * s, alpha(glass::WHITE, 0.10), 3.0 * s);
        if row.fracao > 0.0 {
            let fw = (bw * row.fracao).max(6.0 * s);
            list.glow(bx + fw, by + 3.0 * s, 18.0 * s, 10.0 * s, alpha(color, 0.5));
            list.rect(bx, by, fw, 6.0 * s, color, 3.0 * s);
        }
    }
    let p = enter(1);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let hints = if ui.download_confirm != 0 {
        "[X] De novo para cancelar   [A] Manter"
    } else {
        "[A] Pausar / retomar   [X] Cancelar   [LB] [RB] Pasta   [B] Voltar"
    };
    footer(list, atlas, fonts, ui, f, height, if ui.download_confirm != 0 { theme.yellow } else { accent }, hints);
}

/// A entrada da conta do Real-Debrid. O código é a coisa grande da tela:
/// quem está aqui está com o telefone na mão, a dois metros da televisão.
fn debrid_entry(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame, y: f32, foot_y: f32) {
    let s = f.s;
    let color = glass::tint(1);
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let code = atlas.font(fonts.hero_title);
    // O painel abraça o conteúdo: título, convite, código e os três botões.
    let content = 44.0 * s + title.line_height + body.line_height + 30.0 * s + code.line_height + 26.0 * s + 56.0 * s + 48.0 * s;
    let h = content.min(foot_y - 30.0 * s - y);
    glass::panel(list, f.x, y, f.w, h, 44.0 * s, s);
    list.glow(f.x + f.w * 0.25, y + h * 0.5, f.w * 0.35, h * 0.7, alpha(color, 0.20));
    let d = 76.0 * s;
    let x = f.x + 56.0 * s;
    glass::orb(list, x, y + 44.0 * s, d, color, s);
    symbol(list, atlas.font(fonts.system_icons), icon::KEY, x + d * 0.25, y + 44.0 * s + d * 0.25, d * 0.5, glass::TEXT);
    let tx = x + d + 28.0 * s;
    list.text(title, tx, y + 44.0 * s, "Conectar o Real-Debrid", glass::TEXT);
    list.text(body, tx, y + 44.0 * s + title.line_height, "No telefone, abra  real-debrid.com/device  e digite o código:", glass::SOFT);
    // O código ou o convite, no mesmo lugar e com a mesma altura.
    let (value, ink) = if ui.device_code.is_empty() {
        ("- - - - - -", alpha(glass::WHITE, 0.28))
    } else {
        (ui.device_code.as_str(), mix_color(color, glass::WHITE, 0.3))
    };
    let cy = y + 44.0 * s + title.line_height + body.line_height + 30.0 * s;
    list.tracked_text(code, tx, cy, value, ink, 10.0 * s);
    let by = (cy + code.line_height + 26.0 * s).min(y + h - 84.0 * s);
    let micro = atlas.font(fonts.micro);
    let labels = ["[A] Entrar com código", "[X] Colar chave", "[Y] Digitar chave"];
    let mut bx = tx;
    for label in labels {
        let probe = list.mark();
        let lw = list.prompt(micro, ui, 0.0, -1000.0, label, glass::TEXT);
        list.truncate(probe);
        let w = lw + 56.0 * s;
        let bh = 56.0 * s;
        glass::panel(list, bx, by, w, bh, bh * 0.5, s);
        list.prompt(micro, ui, bx + 28.0 * s, by + (bh - micro.line_height) * 0.5, label, glass::TEXT);
        bx += w + 16.0 * s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_sem_alocar() {
        let mut buf = [0u8; 10];
        assert_eq!(digits(&mut buf, 0), "0");
        assert_eq!(digits(&mut buf, 42), "42");
        assert_eq!(digits(&mut buf, 4_294_967_295), "4294967295");
    }

    /// A mesma composição em qualquer tela 16:9: oito colunas e duas linhas
    /// inteiras de capas entre o destaque e a barra de legendas.
    #[test]
    fn grade_de_console_em_toda_resolucao() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let g = grid(w, h, 100);
            assert_eq!(g.columns, 8, "{w}x{h}");
            assert!(g.height >= g.cell_h * 2.0 - 1.0, "{w}x{h}: duas linhas cabem");
            let f = frame(w, h);
            assert!(g.x >= f.x && g.x + g.width <= f.x + f.w, "{w}x{h}: dentro da moldura");
            assert!(g.y + g.height <= h - (FOOT_GAP + FOOT_H) * f.s, "{w}x{h}: acima do rodapé");
        }
        // Ultrawide: a moldura centraliza, as capas não esticam.
        let g = grid(3440.0, 1440.0, 10);
        let f = frame(3440.0, 1440.0);
        assert!(f.x > 0.0 && g.columns == 8);
    }

    #[test]
    fn quebra_da_capa_cabe_e_nao_passa_de_tres_linhas() {
        let title = "Um Jogo Com Um Nome Muito Comprido Que Não Cabe Numa Linha Só Nem Em Duas";
        // Sem atlas: a quebra é testada pelos cortes, com largura de 1 por letra.
        let (cuts, count) = wrap_cuts(title, 20.0, 3, |_| 1.0);
        assert_eq!(count, 3);
        for &(a, b) in &cuts[..count - 1] {
            assert!(title[a..b].trim_end().chars().count() <= 20);
        }
        assert_eq!(cuts[count - 1].1, title.len(), "a última linha leva o resto");
        let (_, one) = wrap_cuts("Curto", 20.0, 3, |_| 1.0);
        assert_eq!(one, 1);
    }
}
