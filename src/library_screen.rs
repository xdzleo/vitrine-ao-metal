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
        self, Focus, Fonts, Grid, QuadList, Screen, UiState, H_BUSCA, H_DOWNLOADS,
        H_SETTINGS, SOURCES,
    },
    library::{Completion, Library, Mode},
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
/* A PÁGINA LIMPA: uma faixa no alto (marca, busca, downloads, ajustes e a hora), as abas
 * logo abaixo, e o resto é a grade, com TRÊS FILEIRAS INTEIRAS à vista. Antes eram três
 * faixas de botões (o alto com a conta, as abas e os filtros com o nome do jogo em foco)
 * e só duas fileiras de jogos. */
const TOP_Y: f32 = 34.0;
const TOP_H: f32 = 64.0;
const TABS_Y: f32 = 114.0;
const TABS_H: f32 = 60.0;
const GRID_Y: f32 = 194.0;
/// Quantas fileiras de capas cabem inteiras na tela.
const FILEIRAS: f32 = 3.0;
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
    if crate::temas::atual() == crate::temas::Tema::Ps5ish { return crate::ps5ish::grade(width, height, count); }
    if crate::temas::atual() == crate::temas::Tema::Xbox { return crate::xboxish::grade(width, height, count); }
    if crate::temas::atual() == crate::temas::Tema::Xbox360 { return crate::m360_biblioteca::grade(width, height, count); }
    grade_da_tungsten(width, height, count)
}

fn grade_da_tungsten(width: f32, height: f32, count: usize) -> Grid {
    let f = frame(width, height);
    let s = f.s;
    let y = GRID_Y * s;
    let bottom = height - (FOOT_GAP + FOOT_H + 14.0) * s;
    let w = f.w - GUTTER * s;
    /* AS COLUNAS SAEM DA ALTURA: a capa é a maior que deixa `FILEIRAS` fileiras inteiras
     * no espaço, e cabem tantas colunas quantas essa capa permite (arredondando para mais,
     * para a capa nunca passar da altura). */
    let espaco = bottom - y;
    let capa_h = espaco / FILEIRAS - ROW_GAP * s;
    let celula_alvo = capa_h / 1.5 + PAD_X * 2.0 * s;
    let columns = ((w / celula_alvo.max(TILE * s * 0.5)).ceil() as u32).clamp(5, 12);
    let cell_w = w / columns as f32;
    let cover_w = cell_w - PAD_X * 2.0 * s;
    let cell_h = (cover_w * 1.5).round() + ROW_GAP * s;
    Grid {
        x: f.x,
        y,
        width: w,
        height: (cell_h * FILEIRAS).min(bottom - y).max(cell_h),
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
    // O atlas é um só para todos os temas: a medida é sempre a da Tungsten.
    let g = grade_da_tungsten(width, height, 1);
    g.cell_w - PAD_X * 2.0 * frame(width, height).s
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

/// O estado do jogo em português, na etiqueta do canto da capa.
fn completion_word(c: Completion) -> &'static str {
    match c {
        Completion::Completed => "Zerado",
        Completion::Playing => "Aberto",
        Completion::Backlog => "Na fila",
        Completion::Abandoned => "Pausado",
        Completion::None => "",
    }
}

/// Uma etiqueta por cima da arte: fundo escuro, um quadradinho na cor do estado e a
/// palavra. A letra é sempre clara no escuro: lê em qualquer capa. Devolve a largura.
fn etiqueta(list: &mut QuadList, font: &Font, x: f32, y: f32, h: f32, label: &str, color: Color, s: f32) -> f32 {
    let q = 10.0 * s;
    let w = 10.0 * s + q + 8.0 * s + font.measure(label) + 12.0 * s;
    list.rect(x, y, w, h, alpha(glass::INK, 0.90), 6.0 * s);
    list.rect(x + 10.0 * s, y + (h - q) * 0.5, q, q, color, 2.0 * s);
    list.text(font, x + 18.0 * s + q, y + (h - font.line_height) * 0.5, label, glass::TEXT);
    w
}

/* ------------------------------------------------------------------ */
/* Barra do alto: marca, downloads, ajustes, conta e relógio          */
/* ------------------------------------------------------------------ */

/// A barra do alto, igual à da Home. Biblioteca e Downloads usam a mesma.
pub fn top_bar(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame) {
    let s = f.s;
    let y = TOP_Y * s;
    let h = TOP_H * s;
    if ui.console_art {
        list.push(layout::Quad {
            rect: [f.x, y + (h - 50.0 * s) * 0.5, 50.0 * s, 50.0 * s],
            fill: [1.0; 4],
            params: [12.0 * s, 0.0, 8.0, 0.0],
            uv: [0.0, 0.0, 1.0, 1.0],
            ..Default::default()
        });
    }
    let brand = atlas.font(fonts.brand);
    list.text(brand, f.x + 66.0 * s, y + (h - brand.line_height) * 0.5, "Matrix", glass::TEXT);

    /* DA DIREITA PARA A ESQUERDA: a hora, e os botões redondos só com o ícone. Sem a
     * conta: o nome e o gamerscore ocupavam o alto inteiro e a conta já está na Home. */
    let gap = 14.0 * s;
    let mut right = f.x + f.w;
    if !ui.console_clock.is_empty() {
        let body = atlas.font(fonts.sub);
        let cw = body.measure(&ui.console_clock);
        list.text_centered_y(body, right - cw - 6.0 * s, y, h, &ui.console_clock, glass::TEXT);
        right -= cw + 34.0 * s;
    }
    let ao_cabecalho: fn(&mut UiState, usize) = |ui, i| ui.focus = Focus::Header(i);
    right -= h;
    redondo(list, atlas, fonts, ui, right, y, h, icon::SETTINGS, ui.screen == Screen::Settings,
        ui.focus == Focus::Header(H_SETTINGS), 0, s);
    list.alvo_foco(right, y, h, h, ui.focus == Focus::Header(H_SETTINGS), ao_cabecalho, H_SETTINGS);
    right -= gap + h;
    redondo(list, atlas, fonts, ui, right, y, h, icon::DOWNLOAD, ui.screen == Screen::Downloads,
        ui.focus == Focus::Header(H_DOWNLOADS), ui.downloads_ativos as u32, s);
    list.alvo_foco(right, y, h, h, ui.focus == Focus::Header(H_DOWNLOADS), ao_cabecalho, H_DOWNLOADS);
    // A busca só na Biblioteca, onde ela filtra a grade.
    if ui.screen == Screen::Library && ui.source_filter != crate::recomp_screen::ABA {
        let w = 380.0 * s;
        right -= gap + w;
        busca(list, atlas, fonts, ui, right, y, w, h, s);
    }
    // Nos Clássicos, o console escolhido, ao lado da busca: LT e RT trocam.
    if ui.screen == Screen::Library && ui.source_filter == layout::ABA_CLASSICOS {
        let body = atlas.font(fonts.sub);
        let nome = ui.console_classicos.unwrap_or("Todos os consoles");
        let prova = list.mark();
        let dica = list.prompt(atlas.font(fonts.micro), ui, 0.0, 0.0, "[X]", glass::SOFT);
        list.truncate(prova);
        let glyph = 24.0 * s;
        let w = h * 0.38 + glyph + 14.0 * s + body.measure(nome).min(360.0 * s) + 20.0 * s + dica + 24.0 * s;
        right -= gap + w;
        let ligado = ui.console_classicos.is_some() || ui.seletor_console;
        // O clique abre a lista de consoles (o laço a monta).
        list.alvo_agir(right, y, w, h, |ui, _| ui.seletor_pedido = true, 0);
        glass::panel(list, right, y, w, h, h * 0.5, s);
        glass::lens(list, right, y, w, h, h * 0.5, if ligado { 0.5 } else { 0.0 });
        symbol(list, atlas.font(fonts.system_icons), icon::GAME, right + h * 0.38, y + (h - glyph) * 0.5, glyph, glass::TEXT);
        let tx = right + h * 0.38 + glyph + 14.0 * s;
        text(list, body, tx, y + (h - body.line_height) * 0.5, nome, 360.0 * s, glass::TEXT);
        let micro = atlas.font(fonts.micro);
        list.prompt(micro, ui, right + w - dica - 22.0 * s, y + (h - micro.line_height) * 0.5, "[X]", glass::SOFT);
    }
    // No Catálogo, a ordem escolhida, no mesmo lugar: X ou o clique abre a lista.
    if ui.screen == Screen::Library && ui.source_filter == layout::ABA_CATALOGO {
        let body = atlas.font(fonts.sub);
        let micro = atlas.font(fonts.micro);
        let nome = ui.ordem_catalogo.nome();
        let dica = 30.0 * s;
        let w = h * 0.42 + body.measure(nome) + 18.0 * s + dica + 22.0 * s;
        right -= gap + w;
        list.alvo_agir(right, y, w, h, |ui, _| ui.seletor_pedido = true, 0);
        glass::panel(list, right, y, w, h, h * 0.5, s);
        glass::lens(list, right, y, w, h, h * 0.5, if ui.seletor_console { 0.5 } else { 0.0 });
        list.text(body, right + h * 0.42, y + (h - body.line_height) * 0.5, nome, glass::TEXT);
        list.prompt(micro, ui, right + w - dica - 22.0 * s, y + (h - micro.line_height) * 0.5, "[X]", glass::SOFT);
    }
    let _ = theme;
}

/// Um botão do alto, só com o ícone: nada em repouso, morno na tela aberta, aceso no
/// foco. O contador (downloads andando) vai num quadradinho no canto.
#[allow(clippy::too_many_arguments)]
fn redondo(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, x: f32, y: f32, d: f32, glyph: char,
    active: bool, focused: bool, badge: u32, s: f32) {
    let calor = if focused { 1.0 } else if active { 0.5 } else { 0.0 };
    let inset = if focused { 4.0 * s * motion::bump(ui.motion.press.linear(0.0, motion::PRESS)) } else { 0.0 };
    glass::lens(list, x + inset, y + inset, d - inset * 2.0, d - inset * 2.0, 10.0 * s, calor);
    let size = 28.0 * s;
    symbol(list, atlas.font(fonts.system_icons), glyph, x + (d - size) * 0.5, y + (d - size) * 0.5, size, glass::letra(glass::TEXT, calor));
    if badge > 0 {
        let b = 24.0 * s;
        let (bx, by) = (x + d - b * 0.9, y - b * 0.1);
        let (fundo, tinta) = if focused { (glass::TINTA, glass::BRASA) } else { (glass::BRASA, glass::TINTA) };
        list.rect(bx, by, b, b, fundo, 6.0 * s);
        let mut buf = [0u8; 10];
        let n = digits(&mut buf, badge.min(99));
        let micro = atlas.font(fonts.micro_bold);
        list.text(micro, bx + (b - micro.measure(n)) * 0.5, by + (b - micro.line_height) * 0.5, n, tinta);
    }
}

/// A caixa de busca do alto.
#[allow(clippy::too_many_arguments)]
fn busca(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, x: f32, y: f32, w: f32, h: f32, s: f32) {
    let body = atlas.font(fonts.sub);
    let focused = ui.focus == Focus::Search || ui.focus == Focus::Header(H_BUSCA);
    list.alvo_foco(x, y, w, h, focused, |ui, i| ui.focus = Focus::Header(i), H_BUSCA);
    let calor = if focused { 1.0 } else { 0.0 };
    glass::panel(list, x, y, w, h, h * 0.5, s);
    glass::lens(list, x, y, w, h, h * 0.5, calor);
    let glyph = 26.0 * s;
    symbol(list, atlas.font(fonts.system_icons), icon::SEARCH, x + 20.0 * s, y + (h - glyph) * 0.5, glyph, glass::letra(glass::SOFT, calor));
    let tx = x + 20.0 * s + glyph + 14.0 * s;
    let room = w - (tx - x) - 24.0 * s;
    let (shown, color) = if ui.query.is_empty() { ("Buscar jogos", glass::SOFT) } else { (ui.query.as_str(), glass::TEXT) };
    text(list, body, tx, y + (h - body.line_height) * 0.5, shown, room, glass::letra(color, calor));
    if focused {
        let caret = (tx + body.measure(&ui.query) + 2.0 * s).min(x + w - 22.0 * s);
        list.rect(caret, y + 16.0 * s, 3.0 * s, h - 32.0 * s, glass::TINTA, 0.0);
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
    let light = glass::BRASA;
    glass::backdrop(list, width, height);
    /* A ARTE DO JOGO EM FOCO NO FUNDO, como na Home: ocupa o alto da tela, apagada e
     * fundindo no preto antes da grade, e troca (com o fade) a cada capa em que o foco para. */
    if ui.home_hero || ui.hero_prev_slice >= 0 {
        let art_h = (height * 0.62).round();
        // A arte anterior sumindo e a do jogo em foco acendendo, cada uma na sua vaga.
        let _ = list.hero_art(ui, 0.0, 0.0, width, art_h, 0.55, 0.70, 0.0);
        let ink = glass::INK;
        list.ramp(0.0, 0.0, (width * 0.60).round(), art_h, alpha(ink, 0.82), alpha(ink, 0.0), 0.0);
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
        empty_state(list, atlas, fonts, ui, &g, s);
    } else {
        let view = m.scroll.get(ui.scroll);
        let above = (view / (g.cell_h * 0.5)).clamp(0.0, 1.0);
        let below = ((g.max_scroll() - view) / (g.cell_h * 0.5)).clamp(0.0, 1.0);
        // No topo da lista a segunda fileira cabe inteira: só a ponta da terceira some.
        let under = mix(FEATHER_START, FEATHER, above);
        list.set_clip_feather(mix(FEATHER_REST, FEATHER, above) * s, mix(FEATHER_REST, under, below) * s);
        list.clipped(|list| tiles(list, theme, atlas, fonts, library, visible, ui, &g, view, s));
        scrollbar(list, &g, view, f);
    }

    if ui.seletor_console && layout::seletor_e_da_aba(ui) {
        seletor_de_console(list, atlas, fonts, ui, width, height, light, s);
        footer(list, atlas, fonts, ui, f, height, light, "[A] Escolher   [B] Fechar   [DPAD] Andar");
        return;
    }
    let legendas = if ui.source_filter == layout::ABA_CLASSICOS {
        "[A] Abrir   [X] Escolher console   [Y] Buscar   [LB] [RB] Abas   [LT] [RT] Página   [MENU] Ajustes"
    } else if ui.source_filter == layout::ABA_CATALOGO {
        "[A] Abrir   [X] Ordenar   [Y] Buscar   [LB] [RB] Abas   [LT] [RT] Página   [MENU] Ajustes"
    } else {
        "[A] Abrir   [Y] Buscar   [LB] [RB] Abas   [LT] [RT] Página   [MENU] Ajustes"
    };
    footer(list, atlas, fonts, ui, f, height, light, legendas);
    if list.no_matrix() && ui.focus == Focus::Grid {
        if let Some(&game) = visible.get(ui.selected) {
            crate::matrix::legenda_da_capa(list, atlas, fonts, library, game as usize, f.x, g.y + g.height - 8.0 * s, f.w - GUTTER * s, m.card_focus.ease(0.0, motion::CARD_FOCUS), s);
        }
    }
}

/// A lista de consoles da aba Clássicos (ou a das ordens, no Catálogo), por cima da grade: o console e quantos jogos
/// tem, com a lente na linha em foco. Doze linhas à vista; a janela anda com o foco.
#[allow(clippy::too_many_arguments)]
pub(crate) fn seletor_de_console(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32, light: Color, s: f32) {
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let n = ui.seletor_lista.len();
    let linhas = 12usize.min(n.max(1));
    let (row_h, pitch) = (54.0 * s, 58.0 * s);
    let w = 720.0 * s;
    let top_h = 40.0 * s + title.line_height + 8.0 * s + micro.line_height + 24.0 * s;
    let h = top_h + pitch * linhas as f32 + 28.0 * s;
    let (x, y) = ((width - w) * 0.5, ((height - h) * 0.5).max(110.0 * s));
    // A grade apaga por trás, e o painel acende com a luz da casa.
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.72), 0.0);
    list.rect(x, y, w, h, glass::CHAPA, 30.0 * s);
    let ordens = ui.source_filter == layout::ABA_CATALOGO;
    list.text(title, x + 40.0 * s, y + 36.0 * s, if ordens { "Ordenar por" } else { "Escolher console" }, glass::TEXT);
    let sub = if ordens {
        "A ordem fica guardada e vale para o Catálogo inteiro".to_string()
    } else {
        format!("{} consoles · a aba mostra só os jogos do escolhido", n.saturating_sub(1))
    };
    text(list, micro, x + 40.0 * s, y + 36.0 * s + title.line_height + 6.0 * s, &sub, w - 80.0 * s, glass::SOFT);
    let sel = ui.seletor_sel.min(n.saturating_sub(1));
    let primeira = sel.saturating_sub(linhas / 2).min(n.saturating_sub(linhas));
    let ly0 = y + top_h;
    for (k, (console, quantos)) in ui.seletor_lista.iter().enumerate().skip(primeira).take(linhas) {
        let ly = ly0 + (k - primeira) as f32 * pitch;
        let foco = k == sel;
        let (rx, rw) = (x + 20.0 * s, w - 40.0 * s);
        if foco {
            glass::lens(list, rx, ly, rw, row_h, row_h * 0.5, 1.0);
        }
        list.alvo_agir(rx, ly, rw, row_h, layout::escolher_no_seletor, k);
        let ordem = crate::listas::Ordem::TODAS.get(k).copied().filter(|_| ordens);
        let marcado = if ordens { ordem == Some(ui.ordem_catalogo) } else { *console == ui.console_classicos };
        let tinta = if foco { glass::TINTA } else if marcado { glass::TEXT } else { glass::SOFT };
        let nome = console.unwrap_or("Todos os consoles");
        let glyph = 22.0 * s;
        let icone = if marcado { icon::CHECK } else { icon::GAME };
        if marcado || !ordens { symbol(list, atlas.font(fonts.system_icons), icone, rx + 24.0 * s, ly + (row_h - glyph) * 0.5, glyph,
            if foco { glass::TINTA } else if marcado { light } else { glass::FAINT }); }
        text(list, body, rx + 24.0 * s + glyph + 16.0 * s, ly + (row_h - body.line_height) * 0.5, nome, rw - 220.0 * s, tinta);
        let numero = ordem.map_or_else(|| layout::thousands(*quantos as u32), |o| o.explica().to_string());
        let nw = micro.measure(&numero);
        list.text(micro, rx + rw - 28.0 * s - nw, ly + (row_h - micro.line_height) * 0.5, &numero, if foco { glass::TINTA } else { glass::FAINT });
    }
    // Há mais linhas do que cabem: um trilho fino diz onde a janela está.
    if n > linhas {
        let trilho_h = pitch * linhas as f32 - 6.0 * s;
        let barra_h = (trilho_h * linhas as f32 / n as f32).max(24.0 * s);
        let by = ly0 + (trilho_h - barra_h) * (primeira as f32 / (n - linhas) as f32);
        list.rect(x + w - 12.0 * s, ly0, 3.0 * s, trilho_h, alpha(glass::WHITE, 0.10), 1.5 * s);
        list.rect(x + w - 12.0 * s, by, 3.0 * s, barra_h, alpha(light, 0.9), 1.5 * s);
    }
}

/// O login do Xbox pelo código, como num console: o endereço e o código, grandes, no
/// meio da tela. Nada abre sozinho: a pessoa digita no celular ou no PC.
#[allow(clippy::too_many_arguments)]
pub fn login_xbox(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, width: f32, height: f32, s: f32) {
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let code = atlas.font(fonts.hero_title);
    let w = 760.0 * s;
    // A altura sai do conteúdo: título, frase, código e a nota de baixo, sem encostar.
    let h = 40.0 * s + title.line_height + 18.0 * s + body.line_height + 34.0 * s + code.line_height + 20.0 * s + 34.0 * s + 52.0 * s;
    let (x, y) = ((width - w) * 0.5, (height - h) * 0.5);
    list.rect(0.0, 0.0, width, height, alpha(glass::INK, 0.78), 0.0);
    list.rect(x, y, w, h, glass::CHAPA, 28.0 * s);
    let centro = |list: &mut QuadList, font: &Font, ty: f32, t: &str, cor: Color| {
        list.text(font, x + (w - font.measure(t)) * 0.5, ty, t, cor);
    };
    centro(list, title, y + 40.0 * s, "Entrar na conta do Xbox", glass::WHITE);
    let link = ui.xbox_link.trim_start_matches("https://").trim_start_matches("www.").to_string();
    centro(list, body, y + 40.0 * s + title.line_height + 18.0 * s, &format!("No celular ou no PC, acesse {link} e digite:"), glass::SOFT);
    let cy = y + 40.0 * s + title.line_height + 18.0 * s + body.line_height + 34.0 * s + 10.0 * s;
    list.chapa(x + w * 0.5 - (code.measure(&ui.xbox_codigo) * 0.5 + 34.0 * s), cy - 10.0 * s,
        code.measure(&ui.xbox_codigo) + 68.0 * s, code.line_height + 20.0 * s, glass::INK, glass::INK_CLEAR, 0.0, 18.0 * s);
    centro(list, code, cy, &ui.xbox_codigo, glass::BRASA);
    centro(list, atlas.font(fonts.micro), y + h - 34.0 * s, "Uma vez só: depois o Matrix entra sozinho.", glass::FAINT);
}

/// As abas: só os nomes, à esquerda. A aberta tem o filamento embaixo, que corre de uma
/// para a outra; com o foco, a chapa inteira acende.
fn tabs(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame) {
    let s = f.s;
    let m = &ui.motion;
    let y = TABS_Y * s;
    let h = TABS_H * s;
    let body = atlas.font(fonts.sub);
    let pad = 22.0 * s;
    let (target, on) = match ui.focus {
        Focus::Sources(i) => (i, 1.0),
        _ => (ui.source_filter, 0.0),
    };
    let at = m.tab_lens.get(target as f32).clamp(0.0, (SOURCES.len() - 1) as f32);
    let aceso = m.tab_on.get(on);
    let mut xs = [0.0f32; SOURCES.len()];
    let mut ws = [0.0f32; SOURCES.len()];
    let mut pen = f.x - pad + 2.0 * s;
    for (i, (label, _)) in SOURCES.iter().enumerate() {
        xs[i] = pen;
        ws[i] = body.measure(label) + pad * 2.0;
        pen += ws[i] + 4.0 * s;
    }
    let entre = |at: f32| {
        let i = (at.floor() as usize).min(SOURCES.len() - 1);
        let j = (i + 1).min(SOURCES.len() - 1);
        (mix(xs[i], xs[j], at - i as f32), mix(ws[i], ws[j], at - i as f32))
    };
    let (lx, lw) = entre(at);
    if aceso > 0.001 {
        let inset = if on > 0.5 { 4.0 * s * motion::bump(m.press.linear(0.0, motion::PRESS)) } else { 0.0 };
        // Estica no caminho e afina, e volta ao tamanho quando chega.
        let (sx, sy) = motion::stretch(target as f32 - at);
        let (nw, nh) = ((lw - inset * 2.0) * sx, (h - inset * 2.0) * sy);
        glass::lens(list, lx + (lw - nw) * 0.5, y + (h - nh) * 0.5, nw, nh, h * 0.5, aceso);
    }
    // O filamento fica na aba aberta, mesmo com o foco andando por outra.
    let (fx, fw) = if on > 0.5 { (xs[ui.source_filter], ws[ui.source_filter]) } else { (lx, lw) };
    let sob = if on > 0.5 { (1.0 - (ui.source_filter as f32 - at).abs()).clamp(0.0, 1.0) * aceso } else { 0.0 };
    list.rect(fx + pad, y + h - 8.0 * s, fw - pad * 2.0, 4.0 * s, mix_color(glass::BRASA, glass::TINTA, sob), 2.0 * s);
    for (i, (label, _)) in SOURCES.iter().enumerate() {
        let e = (1.0 - (i as f32 - at).abs()).clamp(0.0, 1.0);
        let open = i == ui.source_filter;
        list.alvo_foco(xs[i], y, ws[i], h, ui.focus == Focus::Sources(i), |ui, i| ui.focus = Focus::Sources(i), i);
        let ink = glass::letra(if open { glass::TEXT } else { glass::SOFT }, e * aceso);
        list.text(body, xs[i] + pad, y + (h - body.line_height) * 0.5, label, ink);
    }
}

/// As capas visíveis e o anel de foco.
#[allow(clippy::too_many_arguments)]
fn tiles(
    list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &Library,
    visible: &[u32], ui: &UiState, g: &Grid, view: f32, s: f32,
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
            tile(list, theme, atlas, fonts, library, game, x, y, cover_w, cover_h, s, focus, playing, art, video, ui);
            // O seletor segue o ponteiro pelas capas. Enquanto é o mouse que leva, a
            // grade não rola atrás do foco (`foco_do_mouse`): senão fugiria dele.
            list.alvo_foco(x, y, cover_w, cover_h, grid_focus && slot == ui.selected, |ui, i| { ui.focus = Focus::Grid; ui.selected = i; ui.foco_do_mouse = true; }, slot);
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
            // Traço sólido e nítido, na cor do foco: lê em qualquer capa.
            let (rx, ry) = (x - ex + squeeze, y - ey + squeeze);
            let (rw, rh) = (cover_w + ex * 2.0 - squeeze * 2.0, cover_h + ey * 2.0 - squeeze * 2.0);
            list.bordered(rx, ry, rw, rh, [0.0; 4], alpha(glass::BRASA, on), 5.0 * s, r);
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
    x: f32, y: f32, w: f32, h: f32, s: f32, focus: f32, playing: bool, (art, antes): (f32, i32),
    video: f32, ui: &UiState,
) {
    let r = 14.0 * s;
    let start = list.mark();
    // Só a capa em foco tem sombra e luz. Uma sombra por capa pintava uma tela e meia de
    // pixels por quadro em 4K, quase invisível sobre o fundo escuro.
    if focus > 0.001 {
        list.glow(x + w * 0.5, y + h * 0.64, w * 0.70, h * 0.56, alpha(glass::INK, 0.60 * focus));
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
        let d = 32.0 * s;
        list.rect(x + w - d - 9.0 * s, y + 9.0 * s, d, d, alpha(glass::INK, 0.85 * video), 6.0 * s);
        symbol(list, atlas.font(fonts.system_icons), icon::PLAY, x + w - d - 9.0 * s + d * 0.24, y + 9.0 * s + d * 0.24, d * 0.52, alpha(glass::TEXT, video));
    }

    let baixando = library.baixando.get(game).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let progress = if baixando <= 100 { baixando as f32 / 100.0 } else { library.progress(game) };
    let pad = 12.0 * s;
    if progress > 0.0 || baixando <= 100 {
        list.shade(x, y + h * 0.62, w, h * 0.38, alpha(glass::INK, 0.88), r);
        glass::filamento(list, x + pad, y + h - pad - 6.0 * s, w - pad * 2.0, 6.0 * s, progress);
    }

    let micro = atlas.font(fonts.micro_bold);
    let ph = micro.line_height + 8.0 * s;
    // O preço, no pé da capa. Some com o trailer (o nome do jogo vai ali) e com o download.
    if library.source[game] == crate::library::Source::Catalogue && baixando > 100 && video < 1.0 {
        if let Some(p) = crate::precos::valendo(&ui.precos, library.appid[game]) {
            let at = list.mark();
            preco(list, theme, micro, p, x + 9.0 * s, y + h - 9.0 * s, w - 18.0 * s, s);
            list.shift_fade(at, 0.0, 0.0, 1.0 - video);
        }
    }
    let completion = if playing { Completion::Playing } else { library.completion[game] };
    if baixando <= 100 {
        etiqueta(list, micro, x + 9.0 * s, y + 9.0 * s, ph, "Baixando", glass::BRASA, s);
    } else if completion != Completion::None {
        let color = match completion {
            Completion::Completed => theme.green,
            Completion::Playing => glass::BRASA,
            Completion::Backlog => theme.yellow,
            _ => glass::FAINT,
        };
        etiqueta(list, micro, x + 9.0 * s, y + 9.0 * s, ph, completion_word(completion), color, s);
    } else if library.selo[game] > 0 {
        // A nota por que o Catálogo está ordenado, na cor de boa, média ou ruim.
        let n = library.selo[game];
        let color = match n { 75.. => theme.green, 50.. => theme.yellow, _ => theme.red };
        let mut buf = [0u8; 10];
        let cheio = digits(&mut buf, n as u32).len();
        let mut txt = [0u8; 4];
        txt[..cheio].copy_from_slice(&digits(&mut buf, n as u32).as_bytes()[..cheio]);
        let fim = if ui.ordem_catalogo == crate::listas::Ordem::Avaliacoes { txt[cheio] = b'%'; cheio + 1 } else { cheio };
        etiqueta(list, micro, x + 9.0 * s, y + 9.0 * s, ph, std::str::from_utf8(&txt[..fim]).unwrap_or(""), color, s);
    }
    if library.favorite[game] {
        let d = 34.0 * s;
        let (bx, by) = (x + w - d - 9.0 * s, y + 9.0 * s);
        list.rect(bx, by, d, d, alpha(glass::INK, 0.90), 6.0 * s);
        symbol(list, atlas.font(fonts.system_icons), icon::HEART_FILL, bx + d * 0.22, by + d * 0.22, d * 0.56, theme.red);
    }
    list.scale_from(start, x + w * 0.5, y + h * 0.5, 1.0 + LIFT * focus);
}

/// O preço do jogo numa etiqueta que se apoia em `pe`: "-50% R$ 74,95", o desconto em verde.
/// Quando os dois não cabem em `max`, o desconto sobe para a linha de cima.
pub(crate) fn preco(list: &mut QuadList, theme: &Theme, font: &Font, p: &crate::precos::Preco, x: f32, pe: f32, max: f32, s: f32) {
    if p.agora.is_empty() { return; }
    let h = font.line_height + 8.0 * s;
    let y = pe - h;
    let pad = 10.0 * s;
    let dw = if p.desconto.is_empty() { 0.0 } else { font.measure(&p.desconto) + pad * 2.0 };
    let pw = font.measure(&p.agora) + pad * 2.0;
    if dw + pw > max {
        list.rect(x, y - h - 4.0 * s, dw, h, theme.green, 6.0 * s);
        list.text(font, x + pad, y - h, &p.desconto, glass::INK);
        list.rect(x, y, pw, h, alpha(glass::INK, 0.90), 6.0 * s);
        list.text(font, x + pad, y + 4.0 * s, &p.agora, glass::TEXT);
        return;
    }
    list.rect(x, y, dw + pw, h, alpha(glass::INK, 0.90), 6.0 * s);
    if dw > 0.0 {
        list.rect(x, y, dw, h, theme.green, 6.0 * s);
        list.text(font, x + pad, y + 4.0 * s, &p.desconto, glass::INK);
    }
    list.text(font, x + dw + pad, y + 4.0 * s, &p.agora, glass::TEXT);
}

/// A capa enquanto a arte não chegou (ou não existe): o nome, grande, no alto de uma
/// chapa na cor do título, e a origem no pé.
#[allow(clippy::too_many_arguments)]
fn placeholder(
    list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, library: &Library, game: usize,
    x: f32, y: f32, w: f32, h: f32, r: f32, s: f32,
) {
    capa_sem_arte(list, atlas.font(fonts.cover), library.title(game), x, y, w, h, r, s);
    text(list, atlas.font(fonts.micro), x + 14.0 * s, y + h - 14.0 * s - atlas.font(fonts.micro).line_height,
        library.source[game].label(), w - 28.0 * s, alpha(glass::TEXT, 0.62));
}

/// O nome do jogo, grande, no alto de uma chapa na cor do título (ver `cover_colors`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn capa_sem_arte(list: &mut QuadList, font: &Font, title: &str, x: f32, y: f32, w: f32, h: f32, r: f32, s: f32) {
    list.rect(x, y, w, h, layout::cover_colors(title).0, r);
    let pad = 14.0 * s;
    let room = w - pad * 2.0;
    let (lines, count) = wrap_cuts(title, room, 4, |c| font.glyph(c).advance);
    for (n, &(a, b)) in lines[..count].iter().enumerate() {
        text(list, font, x + pad, y + pad + font.line_height * 0.96 * n as f32, title[a..b].trim_end(), room, glass::TEXT);
    }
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

fn scrollbar(list: &mut QuadList, g: &Grid, view: f32, f: Frame) {
    let content = g.content_height();
    if content <= g.height + 1.0 {
        return;
    }
    let s = f.s;
    let w = 5.0 * s;
    let x = f.x + f.w - w - 4.0 * s;
    list.rect(x, g.y, w, g.height, alpha(glass::WHITE, 0.08), w * 0.5);
    let thumb = (g.height * g.height / content).max(52.0 * s);
    let travel = g.height - thumb;
    let p = if g.max_scroll() > 0.0 { (view / g.max_scroll()).clamp(0.0, 1.0) } else { 0.0 };
    list.rect(x, g.y + travel * p, w, thumb, alpha(glass::WHITE, 0.45), w * 0.5);
}

pub(crate) fn empty_state(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, g: &Grid, s: f32) {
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
    let micro = atlas.font(fonts.micro);
    let w = 980.0 * s;
    let d = 64.0 * s;
    let x = g.x + (g.width - w) * 0.5;
    let h = d + 22.0 * s + title.line_height + 6.0 * s + body.line_height + 34.0 * s + micro.line_height;
    let y = g.y + ((g.height - h) * 0.42).max(0.0);
    let at = list.mark();
    symbol(list, atlas.font(fonts.system_icons), glyph, x + (w - d) * 0.5, y, d, glass::FAINT);
    let ty = y + d + 22.0 * s;
    list.text(title, x + (w - title.measure(heading)) * 0.5, ty, heading, glass::TEXT);
    let by = ty + title.line_height + 6.0 * s;
    let mw = body.measure(message).min(w);
    text(list, body, x + (w - mw) * 0.5, by, message, w, glass::SOFT);
    // A legenda mede o próprio desenho: ícones de controle têm largura própria.
    let probe = list.mark();
    let hw = list.prompt(micro, ui, 0.0, -1000.0, hint, glass::TEXT);
    list.truncate(probe);
    list.prompt(micro, ui, x + (w - hw) * 0.5, by + body.line_height + 34.0 * s, hint, glass::TEXT);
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
    let small = atlas.font(fonts.micro);
    let used = list.prompt(small, ui, f.x, y + (h - small.line_height) * 0.5, hints, glass::SOFT);
    let right = f.x + f.w;
    let room = f.w - used - 100.0 * s;
    if room < 80.0 * s {
        return;
    }
    let ty = y + (h - small.line_height) * 0.5;
    if !ui.running_name.is_empty() {
        let label = "Aberto agora  ";
        let lw = small.measure(label);
        let nw = small.measure(&ui.running_name).min(room - lw - 24.0 * s);
        let x = right - nw - lw;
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

/// A tela de Downloads: um PALCO à esquerda com o download em foco, grande, e a FILA
/// compacta à direita.
///
/// POR QUE DOIS LADOS: antes eram linhas iguais, e o que a pessoa quer saber (quanto falta
/// do jogo que está descendo) tinha o mesmo tamanho de tudo. Agora o que está em foco
/// ocupa metade da tela, com a porcentagem lida do sofá, e a fila é só a fila.
///
/// NADA É ALOCADO AQUI: os textos vêm prontos do serviço e os números saem de `digits`.
#[allow(clippy::too_many_arguments)]
pub fn draw_downloads(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, library: &crate::library::Library, ui: &UiState, width: f32, height: f32) {
    let f = frame(width, height);
    let s = f.s;
    let accent = glass::BRASA;
    glass::backdrop(list, width, height);
    top_bar(list, theme, atlas, fonts, ui, f);

    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let forte = atlas.font(fonts.chip_bold);
    let grande = atlas.font(fonts.hero_title);
    let icons = atlas.font(fonts.system_icons);
    let enter = |k: usize| ui.motion.screen_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let cor_de = |cor: u8| match cor {
        1 => theme.green,
        2 => theme.yellow,
        3 => glass::FAINT,
        _ => accent,
    };

    // ------------------------------------------------------------ o alto: título e resumo
    let at = list.mark();
    let ty = 124.0 * s;
    list.text(title, f.x, ty, "Downloads", glass::TEXT);
    // O resumo, ao lado do título: quantos em andamento, na fila, prontos e com aviso.
    let mut contagem = [0u32; 4];
    for row in &ui.downloads {
        contagem[(row.cor as usize).min(3)] += 1;
    }
    let mut px = f.x + title.measure("Downloads") + 40.0 * s;
    let base = ty + title.ascent - body.ascent;
    for (indice, rotulo) in [(0usize, "em andamento"), (3, "na fila"), (1, "prontos"), (2, "com aviso")] {
        let n = contagem[indice];
        if n == 0 {
            continue;
        }
        let mut buf = [0u8; 10];
        let numero = digits(&mut buf, n);
        px += list.text(forte, px, base, numero, cor_de(indice as u8)) + 8.0 * s;
        px += list.text(body, px, base, rotulo, glass::SOFT) + 30.0 * s;
    }
    let linha = if !ui.download_conta.is_empty() { ui.download_conta.as_str() } else { ui.download_status.as_str() };
    text(list, micro, f.x, ty + title.line_height + 2.0 * s, linha, 1000.0 * s, glass::SOFT);

    // A pasta e o espaço livre, encostados na margem direita.
    let pasta = if ui.download_pasta.is_empty() { "Pasta padrão" } else { ui.download_pasta.as_str() };
    let fw = body.measure(pasta).min(560.0 * s);
    text(list, body, f.x + f.w - fw, base, pasta, fw + 1.0, glass::TEXT);
    let prova = list.mark();
    let dica = list.prompt(micro, ui, 0.0, 0.0, "[LB] [RB]", glass::SOFT);
    list.truncate(prova);
    let livre_w = micro.measure(&ui.download_livre).min(420.0 * s);
    let ly = ty + title.line_height + 2.0 * s;
    text(list, micro, f.x + f.w - livre_w, ly, &ui.download_livre, livre_w + 1.0, glass::SOFT);
    list.prompt(micro, ui, f.x + f.w - livre_w - dica - 20.0 * s, ly, "[LB] [RB]", glass::SOFT);
    let p = enter(0);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let y0 = 240.0 * s;
    let foot_y = height - FOOT_GAP * s - FOOT_H * s;
    let area_h = foot_y - 26.0 * s - y0;
    let at = list.mark();
    if !ui.debrid_ok && ui.downloads.is_empty() {
        debrid_entry(list, atlas, fonts, ui, f, y0, foot_y);
        let p = enter(1);
        list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);
        footer(list, atlas, fonts, ui, f, height, accent, "[A] Entrar com código   [X] Colar chave   [Y] Digitar chave   [B] Voltar");
        return;
    }
    if ui.downloads.is_empty() {
        // Vazio: o convite no meio da tela.
        let d = 64.0 * s;
        let meio = f.x + f.w * 0.5;
        let y = y0 + (area_h - d - title.line_height - body.line_height - 30.0 * s) * 0.42;
        symbol(list, icons, icon::DOWNLOAD, meio - d * 0.5, y, d, glass::FAINT);
        let frase = "Nada baixando agora";
        list.text(title, meio - title.measure(frase) * 0.5, y + d + 22.0 * s, frase, glass::TEXT);
        let convite = "Escolha um jogo no Catálogo e aperte Baixar: ele aparece aqui.";
        list.text(body, meio - body.measure(convite) * 0.5, y + d + 28.0 * s + title.line_height, convite, glass::SOFT);
        let p = enter(1);
        list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);
        footer(list, atlas, fonts, ui, f, height, accent, "[B] Voltar   [LB] [RB] Pasta");
        return;
    }

    let capa_de = |row: &crate::layout::DownloadRow| {
        ui.fila_capas.get(&row.id).copied().or_else(|| {
            (!row.alvo.is_empty())
                .then(|| (0..library.len()).find(|&i| library.target(i) == row.alvo))
                .flatten()
                .map(|i| library.cover[i])
        }).filter(|&c| c >= 0)
    };
    let on_list = ui.focus == Focus::Grid;
    let sel = ui.download_sel.min(ui.downloads.len() - 1);

    // ------------------------------------------------------------ o palco: o download em foco
    let gap = 28.0 * s;
    let palco_w = (f.w * 0.47).round();
    let (sx, sy, sh) = (f.x, y0, area_h);
    {
        let row = &ui.downloads[sel];
        let cor = cor_de(row.cor);
        glass::panel(list, sx, sy, palco_w, sh, 44.0 * s, s);
        let pad = 40.0 * s;
        // A capa em pé, ou a chapa com o nome, sem capa.
        let ch = (sh * 0.56).min(420.0 * s);
        let cw = ch * 2.0 / 3.0;
        let (ax, ay) = (sx + pad, sy + pad);
        match capa_de(row) {
            Some(c) => list.cover(ax, ay, cw, ch, c as u32, 10.0 * s),
            None => capa_sem_arte(list, title, &row.titulo, ax, ay, cw, ch, 10.0 * s, s),
        }
        // À direita da capa: o estado, o nome e a porcentagem, grande.
        let ix = ax + cw + 32.0 * s;
        let iw = sx + palco_w - pad - ix;
        let mut ny = ay;
        for linha in title.wrap(&row.titulo, iw, 2).iter() {
            list.text(title, ix, ny, linha, glass::TEXT);
            ny += title.line_height;
        }
        list.text(forte, ix, ny + 4.0 * s, em_frase(&mut [0; 64], &row.rotulo), cor);
        let gy = ny + forte.line_height + 14.0 * s;
        // Instalando, o número aparece desde o 0%: "esperando a vez" ali seria mentira.
        let instalando = row.rotulo == "INSTALANDO";
        if !row.percentual.is_empty() && (row.fracao > 0.0 || row.cor == 1 || instalando) {
            let (inteiro, resto) = row.percentual.split_at(row.percentual.find(',').unwrap_or(row.percentual.len().saturating_sub(1)));
            let w = list.text(grande, ix, gy, inteiro, glass::TEXT);
            // As casas depois da vírgula e o sinal, menores, na base do número.
            list.text(title, ix + w + 1.0 * s, gy + (grande.line_height - title.line_height) * 0.78, resto, glass::SOFT);
        } else {
            symbol(list, icons, icon::CLOCK, ix, gy + 14.0 * s, 34.0 * s, glass::SOFT);
            text(list, body, ix + 48.0 * s, gy + 14.0 * s, if row.cor == 2 { "Esperando para continuar" } else if instalando { "Instalando" } else { "Esperando a vez" }, iw - 58.0 * s, glass::SOFT);
        }
        // O caminho, o arquivo da vez.
        let ky = gy + grande.line_height + 6.0 * s;
        let mut pen = ix;
        if !row.caminho.is_empty() {
            let w = micro.measure(&row.caminho).min(iw * 0.7);
            text(list, micro, pen, ky, &row.caminho, iw * 0.7, glass::SOFT);
            pen += w;
        }
        if row.arquivos.1 > 1 {
            let (mut a, mut b) = ([0u8; 10], [0u8; 10]);
            if pen > ix { pen += list.text(micro, pen, ky, "  ·  ", glass::FAINT); }
            pen += list.text(micro, pen, ky, "arquivo ", glass::SOFT);
            pen += list.text(micro, pen, ky, digits(&mut a, row.arquivos.0 as u32), glass::TEXT);
            pen += list.text(micro, pen, ky, " de ", glass::SOFT);
            list.text(micro, pen, ky, digits(&mut b, row.arquivos.1 as u32), glass::TEXT);
        }

        // Embaixo, na largura inteira do palco: a barra larga e os três números.
        let bx = sx + pad;
        let bw = palco_w - pad * 2.0;
        let celulas_h = 104.0 * s;
        let by = (ay + ch + 34.0 * s).min(sy + sh - pad - celulas_h - 54.0 * s);
        let bh = 12.0 * s;
        barra(list, bx, by, bw, bh, row.fracao, row.cor, cor);
        // O motivo (o aviso em amarelo), logo abaixo da barra.
        let my = by + bh + 12.0 * s;
        if !row.motivo.is_empty() {
            text(list, micro, bx, my, &row.motivo, bw, if row.cor == 2 { theme.yellow } else { glass::SOFT });
        }
        let zy = sy + sh - pad - celulas_h;
        let zw = (bw - 2.0 * 14.0 * s) / 3.0;
        for (k, (nome, valor)) in [("Velocidade", row.velocidade.as_str()), (if row.falta.is_empty() || row.falta.starts_with("faltam ") { "Falta" } else { "Situação" }, row.falta.trim_start_matches("faltam ")), ("Tamanho", row.tamanho.as_str())].into_iter().enumerate() {
            let zx = bx + k as f32 * (zw + 14.0 * s);
            list.text(micro, zx, zy + celulas_h - forte.line_height - micro.line_height - 2.0 * s, nome, glass::SOFT);
            let (v, tinta) = if valor.is_empty() { ("—", glass::FAINT) } else { (valor, glass::TEXT) };
            text(list, forte, zx, zy + celulas_h - forte.line_height, v, zw, tinta);
        }
    }
    let p = enter(1);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    // ------------------------------------------------------------ a fila
    let at = list.mark();
    let lx = sx + palco_w + gap;
    let lw = f.x + f.w - lx;
    let row_h = 98.0 * s;
    let pitch = 110.0 * s;
    let visible = ((area_h + (pitch - row_h)) / pitch).floor().max(1.0) as usize;
    let first = ui.download_sel.saturating_sub(visible.saturating_sub(1));
    let sel_at = ui.motion.dl_row.get(ui.download_sel as f32) - first as f32;
    for i in 0..visible.min(ui.downloads.len() - first) {
        glass::panel(list, lx, y0 + i as f32 * pitch, lw, row_h, 30.0 * s, s);
    }
    if on_list {
        let press = motion::bump(ui.motion.press.linear(0.0, motion::PRESS));
        let inset = 5.0 * s * press;
        let ly = y0 + sel_at.clamp(-0.5, visible as f32 - 0.5) * pitch;
        glass::lens(list, lx + inset, ly + inset, lw - inset * 2.0, row_h - inset * 2.0, 30.0 * s - inset, 1.0);
    }
    for (pos, row) in ui.downloads.iter().enumerate().skip(first).take(visible) {
        let y = y0 + (pos - first) as f32 * pitch;
        list.alvo_clique(lx, y, lw, row_h, on_list && pos == ui.download_sel, |ui, i| { ui.focus = Focus::Grid; ui.download_sel = i; if let Some(id) = ui.downloads.get(i).map(|l| l.id) { ui.download_pick = id; } ui.download_confirm = 0; }, pos);
        let e = if on_list { (1.0 - (pos as f32 - first as f32 - sel_at).abs()).clamp(0.0, 1.0) } else { 0.0 };
        let cor = cor_de(row.cor);
        // A miniatura: a capa do jogo, ou o selo do estado.
        let mh = row_h - 22.0 * s;
        let mw = mh * 0.72;
        let (mx, my) = (lx + 16.0 * s, y + 11.0 * s);
        match capa_de(row) {
            Some(c) => list.cover(mx, my, mw, mh, c as u32, 12.0 * s),
            None => {
                list.rect(mx, my, mw, mh, mix_color(glass::CHAPA_ALTA, alpha(glass::TINTA, 0.18), e), 8.0 * s);
                symbol(list, icons, if row.cor == 1 { icon::CHECK } else { icon::DOWNLOAD }, mx + (mw - 26.0 * s) * 0.5, my + (mh - 26.0 * s) * 0.5, 26.0 * s, glass::letra(glass::SOFT, e));
            }
        }
        let tx = mx + mw + 20.0 * s;
        let direita = lx + lw - 26.0 * s;
        // À direita: a porcentagem (ou o selo de pronto) e, embaixo, a pílula do estado.
        let ty = y + 14.0 * s;
        let pw = if row.cor == 1 {
            let d = 28.0 * s;
            symbol(list, icons, icon::CHECK, direita - d, ty + (body.line_height - d) * 0.5, d, glass::letra(theme.green, e));
            d
        } else if !row.percentual.is_empty() && (row.fracao > 0.0 || row.rotulo == "INSTALANDO") {
            let w = body.measure(&row.percentual);
            list.text(body, direita - w, ty, &row.percentual, glass::letra(glass::TEXT, e));
            w
        } else {
            0.0
        };
        text(list, body, tx, ty, &row.titulo, direita - pw - 18.0 * s - tx, glass::letra(glass::TEXT, e));
        // A segunda linha: o estado em cor e o que mais importa dele.
        let dy = ty + body.line_height + 2.0 * s;
        let rw = list.text(micro_bold, tx, dy, em_frase(&mut [0; 64], &row.rotulo), glass::letra(cor, e));
        let detalhe = if !row.velocidade.is_empty() { row.velocidade.as_str() } else if !row.motivo.is_empty() { row.motivo.as_str() } else { row.tamanho.as_str() };
        let dx = tx + rw + 14.0 * s;
        if !detalhe.is_empty() {
            let limite = direita - dx - if row.falta.is_empty() { 0.0 } else { micro.measure(&row.falta) + 18.0 * s };
            text(list, micro, dx, dy, detalhe, limite.max(0.0), glass::letra(if row.cor == 2 && row.velocidade.is_empty() { theme.yellow } else { glass::SOFT }, e));
        }
        if !row.falta.is_empty() {
            list.text(micro, direita - micro.measure(&row.falta), dy, &row.falta, glass::letra(glass::SOFT, e));
        }
        // A barra fina, em todos os estados.
        let bx = tx;
        let bw = direita - bx;
        let by = y + row_h - 16.0 * s;
        if e > 0.5 {
            glass::trilho(list, bx, by, bw, 5.0 * s, row.fracao, cor, 1.0);
        } else {
            barra(list, bx, by, bw, 5.0 * s, row.fracao, row.cor, cor);
        }
    }
    // Há mais linhas do que cabem: o trilho à direita diz onde se está.
    if ui.downloads.len() > visible {
        let trilho_h = visible as f32 * pitch - (pitch - row_h);
        let n = ui.downloads.len() as f32;
        let (kh, ky) = (trilho_h * visible as f32 / n, trilho_h * first as f32 / n);
        list.rect(lx + lw + 8.0 * s, y0, 4.0 * s, trilho_h, alpha(glass::WHITE, 0.06), 2.0 * s);
        list.rect(lx + lw + 8.0 * s, y0 + ky, 4.0 * s, kh, alpha(glass::WHITE, 0.40), 2.0 * s);
    }
    let p = enter(2);
    list.shift_fade(at, 0.0, (1.0 - p) * 28.0 * s, p);

    let com_y;
    let hints = if ui.downloads.get(ui.download_sel).is_some_and(|l| l.na_steam()) {
        "[A] Abrir na Steam   [LB] [RB] Pasta   [B] Voltar"
    } else if ui.download_confirm != 0 {
        "[X] De novo para cancelar   [A] Manter"
    } else {
        com_y = match ui.downloads.get(ui.download_sel).and_then(|l| l.do_y()) {
            Some(y) => format!("[A] Pausar / retomar   [X] Cancelar   [Y] {y}   [LB] [RB] Pasta   [B] Voltar"),
            None => "[A] Pausar / retomar   [X] Cancelar   [LB] [RB] Pasta   [B] Voltar".into(),
        };
        &com_y
    };
    footer(list, atlas, fonts, ui, f, height, if ui.download_confirm != 0 { theme.yellow } else { accent }, hints);
}

/// O estado vem do serviço em caixa alta ("BAIXANDO"); na tela ele é uma palavra comum.
/// Sem alocar: cabe na pilha.
fn em_frase<'a>(buf: &'a mut [u8; 64], estado: &str) -> &'a str {
    let mut n = 0;
    for (i, c) in estado.chars().enumerate() {
        let c = if i == 0 { c } else { c.to_lowercase().next().unwrap_or(c) };
        if n + c.len_utf8() > buf.len() { break; }
        n += c.encode_utf8(&mut buf[n..]).len();
    }
    // O nome do serviço continua sendo nome.
    const MARCA: &[u8] = b"real-debrid";
    if let Some(i) = buf[..n].windows(MARCA.len()).position(|p| p == MARCA) {
        buf[i..i + MARCA.len()].copy_from_slice(b"Real-Debrid");
    }
    std::str::from_utf8(&buf[..n]).unwrap_or("")
}

/// A barra de um download: andando, ela esquenta com o quanto já desceu; parada, fica na
/// cor do estado (pronto, com aviso, na fila).
#[allow(clippy::too_many_arguments)]
fn barra(list: &mut QuadList, x: f32, y: f32, w: f32, h: f32, v: f32, estado: u8, cor: Color) {
    if estado == 0 {
        glass::filamento(list, x, y, w, h, v);
    } else {
        glass::trilho(list, x, y, w, h, v, cor, 0.0);
    }
}

/// A entrada da conta do Real-Debrid. O código é a coisa grande da tela:
/// quem está aqui está com o telefone na mão, a dois metros da televisão.
fn debrid_entry(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, f: Frame, y: f32, foot_y: f32) {
    let s = f.s;
    let color = glass::BRASA;
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.sub);
    let code = atlas.font(fonts.hero_title);
    // O painel abraça o conteúdo: título, convite, código e os três botões.
    let content = 44.0 * s + title.line_height + body.line_height + 30.0 * s + code.line_height + 26.0 * s + 56.0 * s + 48.0 * s;
    let h = content.min(foot_y - 30.0 * s - y);
    glass::panel(list, f.x, y, f.w, h, 44.0 * s, s);
    let d = 64.0 * s;
    let x = f.x + 56.0 * s;
    symbol(list, atlas.font(fonts.system_icons), icon::KEY, x, y + 48.0 * s, d, glass::SOFT);
    let tx = x + d + 28.0 * s;
    list.text(title, tx, y + 44.0 * s, "Conectar o Real-Debrid", glass::TEXT);
    list.text(body, tx, y + 44.0 * s + title.line_height, "No telefone, abra  real-debrid.com/device  e digite o código:", glass::SOFT);
    // O código ou o convite, no mesmo lugar e com a mesma altura.
    let (value, ink) = if ui.device_code.is_empty() {
        ("- - - - - -", alpha(glass::WHITE, 0.28))
    } else {
        (ui.device_code.as_str(), color)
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
        list.rect(bx, by, w, bh, glass::CHAPA_ALTA, bh * 0.5);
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

    /// A mesma composição em qualquer tela 16:9: dez colunas e TRÊS fileiras
    /// inteiras de capas entre as abas e a barra de legendas.
    #[test]
    fn grade_de_console_em_toda_resolucao() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let g = grid(w, h, 100);
            assert_eq!(g.columns, 10, "{w}x{h}");
            assert!(g.height >= g.cell_h * 3.0 - 1.0, "{w}x{h}: tres fileiras cabem");
            let f = frame(w, h);
            assert!(g.x >= f.x && g.x + g.width <= f.x + f.w, "{w}x{h}: dentro da moldura");
            assert!(g.y + g.height <= h - (FOOT_GAP + FOOT_H) * f.s, "{w}x{h}: acima do rodapé");
        }
        // Ultrawide: a moldura centraliza, as capas não esticam.
        let g = grid(3440.0, 1440.0, 10);
        let f = frame(3440.0, 1440.0);
        assert!(f.x > 0.0 && g.columns == 10);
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
