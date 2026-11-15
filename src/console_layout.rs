//! Console surfaces use the existing resident BC7 atlas and DX12 instance list.
//! No image decode, system calls, collection allocation or background grid here.
use crate::{
    console_model::{Page, PowerAction},
    layout::{Fonts, Quad, QuadList, UiState},
    library::{Library, Source},
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font},
    glass,
    motion::{self, mix_color},
    theme::{alpha, Color, Theme},
};

pub fn refresh_home(ui: &mut UiState, lib: &Library, order: &[u32]) {
    ui.home_games.fill(u32::MAX);
    ui.home_count = 0;
    ui.home_installed = 0;
    let active = (!ui.running_target.is_empty())
        .then(|| {
            (0..lib.len())
                .find(|&i| lib.source[i] != Source::Catalogue && lib.target(i) == ui.running_target)
        })
        .flatten();
    ui.home_running = active.map_or(u32::MAX, |i| i as u32);
    if let Some(i) = active {
        ui.home_games[0] = i as u32;
        ui.home_count = 1;
    }
    // Six-element insertion retains recent order without allocating a second library.
    let pinned=ui.home_count;
    for &i in order {
        let index=i as usize;
        if lib.source[index]==Source::Catalogue||lib.target(index).is_empty(){continue;}
        ui.home_installed+=1;
        if Some(index)==active{continue;}
        let mut at=pinned;
        while at<ui.home_count && lib.last_played[ui.home_games[at] as usize]>=lib.last_played[index]{at+=1;}
        if at>=6{continue;}
        let end=ui.home_count.min(5);
        for slot in (at+1..=end).rev(){ui.home_games[slot]=ui.home_games[slot-1];}
        ui.home_games[at]=i;ui.home_count=(ui.home_count+1).min(6);
    }
    if ui.console.row == 2 {
        ui.console.selected = ui.console.selected.min(ui.home_count.saturating_sub(1));
    }
}

// Ellipsis drawn separately keeps the UTF-8 prefix borrowed, even for long names.
pub(crate) fn text(list: &mut QuadList, font: &Font, x: f32, y: f32, value: &str, max: f32, color: Color) {
    if font.measure(value) <= max {
        list.text(font, x, y, value, color);
        return;
    }
    let mut end = 0;
    let mut width = 0.;
    let ellipsis = font.glyph('…').advance;
    for (i, c) in value.char_indices() {
        let step = font.glyph(c).advance;
        if width + step + ellipsis > max {
            break;
        }
        width += step;
        end = i + c.len_utf8();
    }
    list.text(font, x, y, &value[..end], color);
    list.text(font, x + width, y, "…", color);
}
/// Um botão de vidro. Em foco vira a lente; fora dele, lâmina em repouso.
/// As confirmações do painel do sistema usam o mesmo, para nada destoar.
pub(crate) fn button(
    list: &mut QuadList,
    t: &Theme,
    f: &Font,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    selected: bool,
    enabled: bool,
) {
    let unit = h / 64.0;
    if selected {
        glass::lens(list, x, y, w, h, h * 0.5, 1.0, t.accent, unit);
    } else {
        glass::panel(list, x, y, w, h, h * 0.5, unit);
    }
    text(
        list,
        f,
        x + h * 0.42,
        y + (h - f.line_height) * 0.5,
        label,
        w - h * 0.84,
        if enabled { glass::TEXT } else { glass::FAINT },
    );
}

/// Uma etiqueta pequena (Instalado, a loja, a nota). Devolve a largura.
fn chip(list: &mut QuadList, f: &Font, x: f32, y: f32, h: f32, label: &str, fill: Color, rim: Color, ink: Color) -> f32 {
    let w = f.measure(label) + h * 0.9;
    list.glass(x, y, w, h, fill, rim, h * 0.03, h * 0.32);
    list.text(f, x + h * 0.45, y + (h - f.line_height) * 0.5, label, ink);
    w
}

/// A HOME.
///
/// A arte do jogo em destaque ocupa a tela inteira, e o destaque é sempre o jogo em
/// foco: andar na prateleira troca a arte, o título e a ficha, como num console. O
/// menu é uma barra de pílulas com uma lente branca que desliza; os cartões se erguem,
/// ganham um anel que anda de capa em capa e afundam no toque. A navegação é a de
/// antes (fileira 0 menu, 1 destaque, 2 prateleira): só o desenho mudou.
#[allow(clippy::too_many_arguments)]
fn home(list: &mut QuadList, t: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    use crate::theme::rgb;
    let scale = (w / 1920.).min(h / 1080.);
    let s = |v: f32| v * scale;
    let x0 = (w - s(1760.)) * 0.5;
    let m = &ui.motion;
    let accent = crate::layout::HOME_ACCENT;
    let ink = glass::INK;
    let white = glass::WHITE;
    let body = atlas.font(fonts.sub);
    let small = atlas.font(fonts.micro);
    let small_b = atlas.font(fonts.micro_bold);
    let tiny_b = atlas.font(fonts.tiny_bold);
    let big = atlas.font(fonts.hero_title);
    let mid = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let row = ui.console.row;
    let enter = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(28.);
    let press = motion::bump(m.press.linear(0., motion::PRESS));
    let row_at = m.home_row.get(row as f32);

    let feature = ui.home_feature as usize;
    let game = (feature < lib.len()).then_some(feature);
    let info = ui.home_info.as_ref().filter(|_| game.is_some());

    /* ---------------- fundo: a arte do jogo em destaque ---------------- */
    glass::backdrop(list, w, h, accent, 0.0);
    // A arte larga é 1536×496: cobrindo a tela inteira ela seria ampliada mais de duas
    // vezes e ficaria borrada. Ocupando o alto da tela, a ampliação cai para ~1,5×, e a
    // base funde no preto, onde fica a prateleira.
    let art_h = (h * 0.74).round();
    // Enquanto a arte larga do jogo novo não chegou (ou acende), a capa DELE faz a base:
    // o fundo nunca fica com a arte do jogo anterior parada.
    if !ui.home_hero || m.hero_swap.running() {
        if let Some(i) = game.filter(|&i| lib.cover[i] >= 0) {
            list.cover_fill(w * 0.46, 0., w * 0.54, art_h, lib.cover[i] as u32, 0.);
        }
    }
    // A arte anterior sumindo e a do jogo em destaque acendendo, cada uma na sua vaga.
    let _ = list.hero_art(ui, 0., 0., w, art_h, 1.0, 0.70, 0.);
    // Leitura: escuro à esquerda, desvanecendo até o meio; base fundindo no preto.
    let split = (w * 0.16).round();
    list.rect(0., 0., split, art_h, alpha(ink, 0.88), 0.);
    list.ramp(split, 0., (w * 0.52).round(), art_h, alpha(ink, 0.88), alpha(ink, 0.0), 0.);
    list.shade(0., art_h * 0.42, w, art_h * 0.58 + 1., ink, 0.);
    list.rect(0., art_h, w, h - art_h, ink, 0.);
    list.glow(x0 + s(260.), s(560.), s(760.), s(420.), alpha(accent, 0.10 + 0.06 * (1.0 - row_at.min(1.0))));

    /* ---------------- topo: marca, pílulas, perfil ---------------- */
    let at_top = list.mark();
    let top = s(38.);
    let bar_h = s(64.);
    let brand = atlas.font(fonts.brand);
    if ui.console_art {
        list.push(Quad { rect: [x0, top + s(8.), s(48.), s(48.)], fill: [1.; 4], params: [s(12.), 0., 8., 0.], uv: [0., 0., 1., 1.], ..Default::default() });
    }
    list.tracked_text(brand, x0 + s(64.), top + (bar_h - brand.line_height) * 0.5, "TUNGSTEN", glass::TEXT, s(3.));

    // Perfil e relógio à direita.
    let clock_w = body.measure(&ui.console_clock);
    let tag = ui.gamertag.as_deref().unwrap_or("Convidado");
    let tag_w = small_b.measure(tag).min(s(220.));
    // A bateria do controle vai embaixo do nome: a pílula não cresce e não empurra
    // Configurações e Energia para cima das abas.
    let bat_w = bateria_w(small, ui, scale, 0.8);
    let col_w = tag_w.max(bat_w);
    let pill_w = s(8.) + s(48.) + s(14.) + col_w + s(22.) + s(1.) + s(20.) + clock_w + s(26.);
    let pill_x = x0 + s(1760.) - pill_w;
    list.glass(pill_x, top, pill_w, bar_h, alpha(white, 0.06), alpha(white, 0.18), s(1.2), bar_h * 0.5);

    // As sete entradas do menu: cinco pílulas com rótulo e, junto do perfil, duas
    // redondas só com ícone (Configurações e Energia), como num console.
    let labels = ["Biblioteca", "Catálogo", "Downloads", "Aplicativos", "Amigos", "Configurações", "Energia"];
    let glyphs = [icon::LIBRARY, icon::SHOP, icon::DOWNLOAD, icon::APPS, icon::ACCOUNT, icon::SETTINGS, icon::POWER];
    let glyph = s(24.);
    let pad = s(24.);
    let inner = bar_h - s(12.);
    // A oitava posição é a cápsula do perfil: A nela abre o painel do perfil.
    let mut xs = [0f32; 8];
    let mut ws = [0f32; 8];
    let tabs_x = x0 + s(300.);
    let mut pen = tabs_x + s(6.);
    for i in 0..5 {
        xs[i] = pen;
        ws[i] = pad + glyph + s(10.) + body.measure(labels[i]) + pad;
        pen += ws[i] + s(4.);
    }
    let tabs_w = pen - s(4.) + s(6.) - tabs_x;
    ws[6] = bar_h;
    xs[6] = pill_x - s(14.) - bar_h;
    ws[5] = bar_h;
    xs[5] = xs[6] - s(10.) - bar_h;
    xs[7] = pill_x;
    ws[7] = pill_w;
    list.glass(tabs_x, top, tabs_w, bar_h, alpha(white, 0.06), alpha(white, 0.18), s(1.2), bar_h * 0.5);
    for i in 5..7 {
        list.glass(xs[i], top, bar_h, bar_h, alpha(white, 0.06), alpha(white, 0.18), s(1.2), bar_h * 0.5);
    }
    // A lente: anda entre posições de larguras diferentes e muda de forma no caminho
    // (pílula ↔ círculo). Acesa e branca com o foco no menu; um marcador quando não.
    let nav_on = (1. - row_at).clamp(0., 1.);
    let nav_at = m.nav.get(if row == 0 { ui.console.selected as f32 } else { 0. }).clamp(0., 7.);
    let i0 = (nav_at.floor() as usize).min(7);
    let i1 = (i0 + 1).min(7);
    let f = nav_at - i0 as f32;
    let geo = |i: usize| if i < 5 { (xs[i], top + s(6.), ws[i], inner) } else { (xs[i], top, ws[i], bar_h) };
    let (ax, ay, aw, ah) = geo(i0);
    let (bx, by, bw, bh) = geo(i1);
    let (mut lx, mut ly, mut lw, mut lh) = (motion::mix(ax, bx, f), motion::mix(ay, by, f), motion::mix(aw, bw, f), motion::mix(ah, bh, f));
    if row == 0 {
        let inset = s(3.) * press;
        lx += inset; ly += inset; lw -= inset * 2.; lh -= inset * 2.;
        // Líquida: estica no caminho e afina, e volta ao tamanho quando chega.
        let (sx, sy) = motion::stretch(ui.console.selected as f32 - nav_at);
        let (nw, nh) = (lw * sx, lh * sy);
        lx -= (nw - lw) * 0.5; ly -= (nh - lh) * 0.5; lw = nw; lh = nh;
    }
    list.glow(lx + lw * 0.5, ly + lh * 0.5, lw * 0.7, lh * 1.4, alpha(white, 0.16 * nav_on));
    list.glass(lx, ly, lw, lh, alpha(white, motion::mix(0.12, 0.96, nav_on)), alpha(white, motion::mix(0.30, 1.0, nav_on)), s(1.2), lh * 0.5);
    /* PARA O MOUSE. A Home tem três fileiras (menu, destaque, prateleira) e o estado
     * guarda a fileira e a posição nela; sair da prateleira guarda a capa em destaque,
     * como o direcional faz. */
    let ao_menu: fn(&mut crate::layout::UiState, usize) = |ui, i| {
        if ui.console.row == 2 { ui.console.pick = ui.console.selected; }
        ui.console.row = 0;
        ui.console.selected = i;
    };
    for i in 0..8 {
        let (gx, gy, gw, gh) = geo(i);
        list.alvo_foco(gx, gy, gw, gh, row == 0 && ui.console.selected == i, ao_menu, i);
    }
    for i in 0..7 {
        let e = (1. - (i as f32 - nav_at).abs()).clamp(0., 1.);
        let lit = mix_color(glass::SOFT, glass::TEXT, e);
        let color = mix_color(lit, ink, e * nav_on);
        let (gx, gy, gw, gh) = geo(i);
        if i < 5 {
            symbol(list, icons, glyphs[i], gx + pad, gy + (gh - glyph) * 0.5, glyph, color);
            list.text(body, gx + pad + glyph + s(10.), gy + (gh - body.line_height) * 0.5, labels[i], color);
        } else {
            symbol(list, icons, glyphs[i], gx + (gw - glyph) * 0.5, gy + (gh - glyph) * 0.5, glyph, color);
        }
    }
    // O conteúdo da cápsula do perfil por cima da lente: escuro quando ela está acesa.
    let e7 = (1. - (7. - nav_at).abs()).clamp(0., 1.) * nav_on;
    let pill_text = mix_color(glass::TEXT, ink, e7);
    if ui.avatar >= 0 {
        list.icon(pill_x + s(8.), top + s(8.), s(48.), s(48.), ui.avatar as u32, s(24.));
        list.glass(pill_x + s(8.), top + s(8.), s(48.), s(48.), glass::INK_CLEAR, alpha(accent, 0.9), s(2.), s(24.));
    } else {
        glass::orb(list, pill_x + s(8.), top + s(8.), s(48.), accent, scale);
    }
    let tag_x = pill_x + s(70.);
    if ui.controle_bateria.is_some() {
        text(list, small_b, tag_x, top + s(8.), tag, tag_w, pill_text);
        bateria(list, t, small, ui, tag_x, top + s(32.), s(24.), scale, 0.8, pill_text);
    } else {
        text(list, small_b, tag_x, top + (bar_h - small_b.line_height) * 0.5, tag, tag_w, pill_text);
    }
    let div_x = tag_x + col_w + s(22.);
    list.rect(div_x, top + s(18.), s(1.), bar_h - s(36.), alpha(mix_color(white, ink, e7), 0.18), 0.);
    list.text_centered_y(body, div_x + s(20.), top, bar_h, &ui.console_clock, pill_text);
    let p = m.console_in.ease(0., motion::SECTION_IN);
    list.shift_fade(at_top, 0., -(1.0 - p) * s(16.), p);

    /* ---------------- destaque ---------------- */
    let fp = m.feature_in.ease(0., motion::FEATURE_IN);
    let at = list.mark();
    let tx = x0;
    let mut y = s(196.);
    let running = !ui.running_name.is_empty() && ui.home_feature == ui.home_running;
    let eyebrow = if running {
        "JOGANDO AGORA"
    } else if game.is_none() {
        "BEM-VINDO À VITRINE"
    } else if (if row == 2 { ui.console.selected } else { ui.console.pick }) > 0 {
        "NA SUA BIBLIOTECA"
    } else {
        "CONTINUE DE ONDE PAROU"
    };
    list.glow(tx + s(5.), y + small_b.line_height * 0.5, s(14.), s(14.), alpha(accent, 0.8));
    list.rect(tx, y + small_b.line_height * 0.5 - s(5.), s(10.), s(10.), accent, s(5.));
    list.tracked_text(small_b, tx + s(22.), y, eyebrow, accent, s(2.5));
    y += s(40.);
    let name = if running {
        ui.running_name.as_str()
    } else {
        game.map(|i| lib.title(i)).unwrap_or("Seu próximo jogo começa aqui")
    };
    let limit = s(1060.);
    if big.measure(name) <= limit {
        list.text(big, tx - s(4.), y, name, glass::TEXT);
        y += big.line_height * 0.98;
    } else {
        for line in mid.wrap(name, limit, 2).iter() {
            list.text(mid, tx - s(2.), y, line, glass::TEXT);
            y += mid.line_height;
        }
        y += s(10.);
    }
    // Ano · estúdio · gêneros, quando a loja já respondeu.
    if let Some(info) = info {
        let mut meta = String::new();
        for part in [info.year.as_str(), info.developers.as_str(), info.genres.as_str()] {
            if part.is_empty() { continue; }
            if !meta.is_empty() { meta.push_str("  ·  "); }
            meta.push_str(part);
        }
        if !meta.is_empty() {
            text(list, tiny_b, tx, y, &meta, s(980.), glass::SOFT);
            y += s(44.);
        }
    }
    // Etiquetas.
    if let Some(i) = game {
        let ch = s(36.);
        let mut cx = tx;
        cx += chip(list, small_b, cx, y, ch, if running { "Em execução" } else { "Instalado" }, alpha(accent, 0.18), alpha(accent, 0.55), accent) + s(10.);
        cx += chip(list, small_b, cx, y, ch, lib.source[i].label(), alpha(white, 0.10), alpha(white, 0.22), glass::TEXT) + s(10.);
        if let Some(info) = info {
            if info.metacritic > 0 {
                let mut nota = [0u8; 16];
                let txt = {
                    use std::io::Write;
                    let mut c = std::io::Cursor::new(&mut nota[..]);
                    let _ = write!(c, "Metacritic {}", info.metacritic);
                    let n = c.position() as usize;
                    std::str::from_utf8(&nota[..n]).unwrap_or("")
                };
                let (fill, rim) = match info.metacritic { 75.. => (rgb(0x2fbf71), rgb(0x6fe3a1)), 50.. => (rgb(0xc9a227), rgb(0xf0d06a)), _ => (rgb(0xc8483f), rgb(0xf08a80)) };
                cx += chip(list, small_b, cx, y, ch, txt, alpha(fill, 0.30), alpha(rim, 0.6), glass::TEXT) + s(10.);
            }
            if info.controller == 2 {
                chip(list, small_b, cx, y, ch, "Suporte a controle", alpha(white, 0.10), alpha(white, 0.22), glass::TEXT);
            }
        }
        y += ch + s(22.);
    }
    // A frase da loja, em até duas linhas.
    let blurb = if running {
        "O jogo continua aberto. Volte quando quiser."
    } else if let Some(info) = info.filter(|i| !i.description.is_empty()) {
        info.description.as_str()
    } else if game.is_some() {
        "Instalado neste PC e pronto para jogar."
    } else {
        "Seus jogos instalados aparecem aqui automaticamente."
    };
    for line in body.wrap(blurb, s(860.), 2).iter() {
        list.text(body, tx, y, line, glass::SOFT);
        y += body.line_height;
    }
    let fade_block = list.mark();
    list.shift_fade(at, (1.0 - fp) * s(40.) * m.feature_dir, 0., fp);
    let _ = fade_block;

    // O botão principal: vidro em repouso, sólido e branco com o foco, afunda no toque.
    let at_btn = list.mark();
    let hero_on = m.hero.get(if row == 1 { 1. } else { 0. });
    let action = if running { "[A] Retomar" } else if game.is_some() { "[A] Ver jogo" } else { "[A] Abrir biblioteca" };
    let by = (y + s(26.)).max(s(548.)).min(s(580.));
    let bh = s(64.);
    let bw = s(260.);
    list.glow(tx + bw * 0.5, by + bh * 0.6, bw * 0.75, bh * 1.2, alpha(accent, 0.35 * hero_on));
    list.glass(tx, by, bw, bh, mix_color(alpha(white, 0.10), alpha(white, 0.97), hero_on), alpha(white, motion::mix(0.30, 1.0, hero_on)), s(1.3), bh * 0.5);
    let tc = mix_color(glass::TEXT, ink, hero_on);
    list.prompt(chip_font(atlas, fonts), ui, tx + s(30.), by + (bh - chip_font(atlas, fonts).line_height) * 0.5, action, tc);
    list.alvo_foco(tx, by, bw, bh, row == 1, |ui, _| {
        if ui.console.row == 2 { ui.console.pick = ui.console.selected; }
        ui.console.row = 1;
        ui.console.selected = 0;
    }, 0);
    let k = 1.0 + 0.05 * hero_on - if row == 1 { 0.07 * press } else { 0. };
    list.scale_from(at_btn, tx + bw * 0.5, by + bh * 0.5, k);
    // Ao lado, o que a ficha oferece.
    if game.is_some() && !running {
        let at_hint = list.mark();
        list.text(small, tx + bw + s(28.), by + (bh - small.line_height) * 0.5, "Ficha, conquistas e saves", glass::SOFT);
        list.shift_fade(at_hint, 0., 0., 0.55 + 0.45 * hero_on);
    }
    let p = enter(0);
    list.shift_fade(at, 0., lift(p), p);

    /* ---------------- prateleira ---------------- */
    let at = list.mark();
    let label_y = s(664.);
    list.tracked_text(small_b, x0, label_y, "JOGADOS RECENTEMENTE", alpha(glass::TEXT, 0.72), s(2.5));
    let p = enter(1);
    list.shift_fade(at, 0., lift(p), p);
    let cards_y = s(708.);
    let cw = s(196.);
    let ch = s(294.);
    let gap = s(30.);
    let radius = s(20.);
    let shelf_on = (row_at - 1.0).clamp(0., 1.);
    for (pos, &id) in ui.home_games[..ui.home_count].iter().enumerate() {
        let i = id as usize;
        if i >= lib.len() { continue; }
        let at = list.mark();
        let cx = x0 + pos as f32 * (cw + gap);
        let focused = row == 2 && ui.console.selected == pos;
        list.alvo_foco(cx, cards_y, cw, ch, focused, |ui, i| { ui.console.row = 2; ui.console.selected = i; }, pos);
        let e = m.shelf[pos].get(if focused { 1. } else { 0. });
        list.glow(cx + cw * 0.5, cards_y + ch + s(8.), cw * 0.55, s(26.), alpha(ink, 0.8));
        list.glow(cx + cw * 0.5, cards_y + ch * 0.55, cw * 0.95, ch * 0.70, alpha(accent, 0.26 * e));
        if lib.cover[i] >= 0 {
            list.cover_fill(cx, cards_y, cw, ch, lib.cover[i] as u32, radius);
        } else {
            list.ramp(cx, cards_y, cw, ch, t.selection, t.dark_background, radius);
            for (n, line) in small_b.wrap(lib.title(i), cw - s(28.), 3).iter().enumerate() {
                list.text(small_b, cx + s(14.), cards_y + ch - s(18.) - small_b.line_height * (3 - n) as f32, line, glass::TEXT);
            }
        }
        // Com o foco na prateleira, as outras capas recuam.
        list.rect(cx, cards_y, cw, ch, alpha(ink, 0.42 * shelf_on * (1.0 - e)), radius);
        list.glass(cx, cards_y, cw, ch, glass::INK_CLEAR, alpha(white, 0.14 + 0.30 * e), s(1.2), radius);
        let k = 1.0 + 0.09 * e - if focused { 0.06 * press } else { 0. };
        list.scale_from(at, cx + cw * 0.5, cards_y + ch * 0.5, k);
        let p = enter(2 + pos);
        list.shift_fade(at, 0., lift(p), p);
    }
    // Fora da prateleira, um traço de luz marca de qual capa é o destaque.
    if row != 2 && ui.home_count > 0 && ui.running_name.is_empty() {
        let pick = ui.console.pick.min(ui.home_count - 1) as f32;
        let bx = x0 + pick * (cw + gap) + cw * 0.36;
        let p = enter(2);
        list.glow(bx + cw * 0.14, cards_y + ch + s(14.), cw * 0.30, s(10.), alpha(accent, 0.6 * p));
        list.rect(bx, cards_y + ch + s(12.), cw * 0.28, s(4.), alpha(accent, p), s(2.));
    }
    // O anel de foco anda de capa em capa, por cima do cartão erguido.
    if row == 2 && ui.home_count > 0 {
        let ring = m.shelf_ring.get(ui.console.selected as f32);
        let k = 1.09 - 0.06 * press;
        let rw = cw * k + s(14.);
        let rh = ch * k + s(14.);
        let rx = x0 + ring * (cw + gap) + cw * 0.5 - rw * 0.5;
        let ry = cards_y + ch * 0.5 - rh * 0.5;
        list.bordered(rx, ry, rw, rh, crate::theme::TRANSPARENT, alpha(white, 0.95 * shelf_on), s(3.), radius * k + s(7.));
    }
    // Depois das capas, a entrada da biblioteca inteira.
    let n = ui.home_count;
    if n > 0 {
        let at = list.mark();
        let tile_x = x0 + n as f32 * (cw + gap);
        if tile_x + cw <= x0 + s(1760.) {
            list.glass(tile_x, cards_y, cw, ch, alpha(white, 0.05), alpha(white, 0.16), s(1.2), radius);
            glass::orb(list, tile_x + (cw - s(72.)) * 0.5, cards_y + s(84.), s(72.), accent, scale);
            symbol(list, icons, icon::LIBRARY, tile_x + (cw - s(30.)) * 0.5, cards_y + s(105.), s(30.), glass::TEXT);
            let label = "Biblioteca";
            list.text(body, tile_x + (cw - body.measure(label)) * 0.5, cards_y + s(178.), label, glass::TEXT);
            let mut buf = [0u8; 24];
            let count = {
                use std::io::Write;
                let mut c = std::io::Cursor::new(&mut buf[..]);
                let _ = write!(c, "{} jogos", ui.home_installed);
                let k = c.position() as usize;
                std::str::from_utf8(&buf[..k]).unwrap_or("")
            };
            list.text(small, tile_x + (cw - small.measure(count)) * 0.5, cards_y + s(214.), count, glass::SOFT);
        }
        let p = enter(8);
        list.shift_fade(at, 0., lift(p), p);
    } else {
        text(list, body, x0, cards_y + s(20.), "Nenhum jogo instalado ainda. Abra o Catálogo para encontrar o próximo.", s(1500.), glass::SOFT);
    }

    /* ---------------- legendas ---------------- */
    let at = list.mark();
    let fy = h - s(48.);
    let mut px = x0;
    px += list.prompt(small, ui, px, fy, "[A] Abrir", alpha(glass::TEXT, 0.8)) + s(28.);
    px += list.prompt(small, ui, px, fy, "[B] Voltar", alpha(glass::TEXT, 0.8)) + s(28.);
    list.prompt(small, ui, px, fy, "Menu rápido: botão Xbox / PS", alpha(glass::TEXT, 0.55));
    let p = enter(9);
    list.shift_fade(at, 0., 0., p);
}

fn chip_font<'a>(atlas: &'a Atlas, fonts: &Fonts) -> &'a Font {
    atlas.font(fonts.chip_bold)
}

/// A cor de cada página do console: a luz do fundo muda junto com ela.
fn page_tint(page: Page) -> Color {
    glass::tint(match page {
        Page::Home => 4,
        Page::Quick => 0,
        Page::Performance => 1,
        Page::Fans => 2,
        Page::Power | Page::Confirm(_) => 8,
        Page::Achievements => 6,
    })
}

pub fn draw(
    list: &mut QuadList,
    t: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    lib: &Library,
    ui: &UiState,
    w: f32,
    h: f32,
) {
    if ui.console.page == Page::Home {
        return home(list, t, atlas, fonts, lib, ui, w, h);
    }
    let scale = (w / 1920.).min(h / 1080.);
    let s = |x: f32| x * scale;
    let x = (w - s(1760.)) * 0.5;
    let body = atlas.font(fonts.sub);
    let small = atlas.font(fonts.micro);
    let title = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let m = &ui.motion;
    let color = page_tint(ui.console.page);
    let bright = mix_color(color, glass::WHITE, 0.45);
    // Bloco k da página: entra subindo, um depois do outro.
    let enter = |k: usize| m.console_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(28.);

    glass::backdrop(list, w, h, color, m.nav.get(0.) / 5.);
    if ui.console_art {
        list.console_image(0., 0., w, h, None, 0.22);
    }
    if ui.console_art {
        list.push(Quad {
            rect: [x, s(46.), s(54.), s(54.)],
            fill: [1.; 4],
            params: [s(12.), 0., 8., 0.],
            uv: [0., 0., 1., 1.],
            ..Default::default()
        });
    }
    list.tracked_text(
        atlas.font(fonts.brand),
        x + s(74.),
        s(52.),
        "VITRINE",
        glass::TEXT,
        s(3.),
    );
    // Perfil e relógio numa cápsula de vidro, como nas configurações.
    let bat_w = if ui.controle_bateria.is_some() { bateria_w(body, ui, scale, 1.) + s(18.) } else { 0. };
    let pill_w = s(430.) + bat_w;
    let pill_x = w - x - pill_w;
    glass::panel(list, pill_x, s(38.), pill_w, s(70.), s(35.), scale);
    if ui.avatar >= 0 {
        list.icon(pill_x + s(10.), s(46.), s(54.), s(54.), ui.avatar as u32, s(27.));
    } else {
        glass::orb(list, pill_x + s(10.), s(46.), s(54.), color, scale);
    }
    text(
        list,
        small,
        pill_x + s(78.),
        s(73.) - small.line_height * 0.5,
        ui.gamertag.as_deref().unwrap_or("Seu console. Seus jogos."),
        s(220.),
        glass::SOFT,
    );
    list.rect(pill_x + s(318.), s(56.), s(1.), s(34.), alpha(glass::WHITE, 0.16), 0.);
    bateria(list, t, body, ui, pill_x + s(336.), s(38.), s(70.), scale, 1., glass::TEXT);
    list.text_centered_y(body, pill_x + s(336.) + bat_w, s(38.), s(70.), &ui.console_clock, glass::TEXT);

    match ui.console.page {
        // A Home tem tela própria: ver home.
        Page::Home => {}
        Page::Quick => {
            let at = list.mark();
            list.tracked_text(small, x, s(190.), "MENU RÁPIDO", bright, s(2.));
            text(
                list,
                title,
                x,
                s(252.),
                if ui.running_name.is_empty() {
                    "Tudo no seu controle"
                } else {
                    &ui.running_name
                },
                s(770.),
                glass::TEXT,
            );
            text(
                list,
                body,
                x,
                s(385.),
                if ui.running_name.is_empty() {
                    "Ajuste o som e acesse seu console."
                } else {
                    "Seu jogo continua aberto."
                },
                s(755.),
                glass::SOFT,
            );
            text(list, small, x, s(453.), &ui.audio.device, s(720.), glass::SOFT);
            text(list, small, x, s(500.), &ui.audio.message, s(760.), t.yellow);
            text(list, small, x, s(550.), &ui.console.message, s(760.), t.yellow);
            text(list,small,x,s(610.),&ui.capture.message,s(760.),if ui.capture.recording{t.red}else{glass::SOFT});
            /* O SEU PERFIL NO XBOX, como os amigos veem: online ou não, e o jogo em que a
             * conta aparece. Vem da API de presença do Xbox (ver `presenca_xbox.rs`). */
            if let Some((online, frase)) = ui.xbox_status.as_ref() {
                let (cy, ch, cw) = (s(680.), s(112.), s(760.));
                glass::panel(list, x, cy, cw, ch, s(26.), scale);
                let d = s(64.);
                let ay = cy + (ch - d) * 0.5;
                if ui.avatar >= 0 {
                    list.icon(x + s(22.), ay, d, d, ui.avatar as u32, d * 0.5);
                } else {
                    glass::orb(list, x + s(22.), ay, d, color, scale);
                }
                let verde = crate::theme::rgb(0x2fbf71);
                let ponto = s(18.);
                let (px, py) = (x + s(22.) + d - ponto * 0.8, ay + d - ponto * 0.8);
                list.rect(px - s(3.), py - s(3.), ponto + s(6.), ponto + s(6.), glass::INK, (ponto + s(6.)) * 0.5);
                list.rect(px, py, ponto, ponto, if *online { verde } else { alpha(glass::WHITE, 0.35) }, ponto * 0.5);
                let tx = x + s(22.) + d + s(22.);
                let tw = x + cw - s(24.) - tx;
                let rotulo = match ui.gamertag.as_deref() { Some(g) => format!("XBOX · {g}"), None => "SEU PERFIL NO XBOX".to_string() };
                list.tracked_text(small, tx, cy + s(26.), &rotulo, if *online { verde } else { glass::SOFT }, s(2.));
                text(list, body, tx, cy + s(26.) + small.line_height + s(8.), frase, tw, glass::TEXT);
            }
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let bx = x + s(900.);
            let by = s(185.);
            let bw = s(860.);
            let bh = s(92.);
            let pitch = s(110.);
            use crate::console_model::{QuickItem, QUICK_ITEMS};
            // Sem conquistas funcionando, o item diz o motivo (e fica apagado).
            let rotulo_conquistas = match &ui.conquistas_estado {
                _ if ui.running_name.is_empty() => "Conquistas do jogo".to_string(),
                Some(Ok(())) => "Conquistas do jogo".to_string(),
                Some(Err(motivo)) => format!("Conquistas não funcionam · {motivo}"),
                None => "Conquistas do jogo · verificando…".to_string(),
            };
            let label_of = |item: QuickItem| match item {
                QuickItem::Resume => "Retomar jogo",
                QuickItem::Overlay => "Overlay do jogo · RenoDX e DLSS",
                QuickItem::Home => "Ir para Home",
                QuickItem::Volume => "Volume",
                QuickItem::Mute => if ui.audio.muted { "Reativar áudio" } else { "Silenciar áudio" },
                QuickItem::EasyFps => "EasyFPS",
                QuickItem::Fans => "Ventoinhas · bomba e fans",
                QuickItem::Social => "Social · amigos, Discord e WhatsApp",
                QuickItem::Achievements => rotulo_conquistas.as_str(),
                QuickItem::Settings => "Configurações",
                QuickItem::CloseGame => "Fechar jogo",
                QuickItem::Power => "Energia",
                QuickItem::Screenshot => "Capturar imagem",
                QuickItem::Record => if ui.capture.recording { "Parar gravação" } else { "Gravar vídeo" },
            };
            // A janela de sete opções rola de verdade, recortada na própria faixa.
            let start_at = m.list_scroll.get(ui.console.selected.saturating_sub(6) as f32);
            let sel_at = m.list.get(ui.console.selected as f32);
            list.set_clip_band(by - s(8.), by + pitch * 7. - s(10.));
            let first = (start_at.floor() as usize).saturating_sub(1);
            let row_y = |i: f32| by + (i - start_at) * pitch;
            let press = motion::bump(m.press.linear(0., motion::PRESS));
            list.clipped(|list| {
                for i in first..QUICK_ITEMS.len().min(first + 9) {
                    glass::panel(list, bx, row_y(i as f32), bw, bh, bh * 0.5, scale);
                }
                let inset = s(5.) * press;
                glass::lens(list, bx + inset, row_y(sel_at) + inset, bw - inset * 2., bh - inset * 2., bh * 0.5, 1., color, scale);
                for (i, &item) in QUICK_ITEMS.iter().enumerate().skip(first).take(9) {
                    let y = row_y(i as f32);
                    list.alvo_clique(bx, y, bw, bh, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                    let enabled = match item {
                        QuickItem::Resume | QuickItem::CloseGame | QuickItem::Screenshot | QuickItem::Record => !ui.running_name.is_empty() && !ui.capture.busy,
                        QuickItem::Volume | QuickItem::Mute => ui.audio.available,
                        // Só com o jogo aberto e o ReShade na pasta dele.
                        QuickItem::Overlay => !ui.running_name.is_empty() && ui.overlay_jogo,
                        QuickItem::Achievements => !ui.running_name.is_empty() && matches!(ui.conquistas_estado, Some(Ok(()))),
                        _ => true,
                    };
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let glyph = match item {
                        QuickItem::Resume => icon::PLAY,
                        QuickItem::Overlay => icon::MONITOR,
                        QuickItem::Home => icon::HOME,
                        QuickItem::Volume => icon::VOLUME,
                        QuickItem::Mute => if ui.audio.muted { icon::VOLUME } else { icon::MUTE },
                        QuickItem::Settings => icon::SETTINGS,
                        QuickItem::CloseGame => icon::CLOSE,
                        QuickItem::Power => icon::POWER,
                        QuickItem::Screenshot => icon::CAMERA,
                        QuickItem::Record => if ui.capture.recording { icon::STOP } else { icon::VIDEO },
                        QuickItem::EasyFps => icon::SPEED,
                        QuickItem::Fans => icon::COOL,
                        QuickItem::Social => icon::ACCOUNT,
                        QuickItem::Achievements => icon::STAR,
                    };
                    let ink = if enabled { mix_color(glass::SOFT, glass::TEXT, e) } else { glass::FAINT };
                    symbol(list, icons, glyph, bx + bh * 0.40 + s(4.) * e, y + (bh - s(30.)) * 0.5, s(30.), ink);
                    text(
                        list,
                        body,
                        bx + bh * 0.40 + s(52.) + s(4.) * e,
                        y + (bh - body.line_height) * 0.5,
                        label_of(item),
                        if item == QuickItem::Volume { s(190.) } else { s(640.) },
                        ink,
                    );
                    if item == QuickItem::Volume {
                        let track_x = bx + s(290.);
                        let track_w = s(360.);
                        list.glass(track_x, y + s(38.), track_w, s(16.), alpha(glass::WHITE, 0.08), alpha(glass::WHITE, 0.25), s(1.), s(8.));
                        let fill = track_w * ui.audio.percent.min(100) as f32 / 100.;
                        if fill > 0. {
                            list.glass(
                                track_x,
                                y + s(38.),
                                fill.max(s(16.)),
                                s(16.),
                                alpha(if ui.audio.muted { glass::FAINT } else { color }, 0.9),
                                alpha(glass::WHITE, 0.55),
                                s(1.),
                                s(8.),
                            );
                        }
                        let p = ui.audio.percent.min(100);
                        let digits = [b'0' + p / 100, b'0' + p / 10 % 10, b'0' + p % 10, b'%'];
                        let start = if p >= 100 {
                            0
                        } else if p >= 10 {
                            1
                        } else {
                            2
                        };
                        list.text(
                            small,
                            bx + s(675.),
                            y + s(32.),
                            std::str::from_utf8(&digits[start..]).unwrap_or(""),
                            glass::TEXT,
                        );
                        list.controller_icon(
                            ui,
                            crate::controller_glyphs::Button::Dpad,
                            bx + bw - s(72.),
                            y + s(28.),
                            s(35.),
                            glass::TEXT,
                        );
                    }
                }
            });
        }
        /* AS CONQUISTAS DO JOGO ABERTO, por cima dele: o mesmo painel da ficha (o anel do
         * progresso e os cartões), sem sair do jogo. B volta ao menu rápido. */
        Page::Achievements => {
            let at = list.mark();
            list.tracked_text(small, x, s(150.), "CONQUISTAS", bright, s(2.));
            text(list, title, x, s(190.), &ui.running_name, s(1720.), glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let (py, ph) = (s(330.), s(640.));
            if ui.achievements.is_empty() {
                let at = list.mark();
                glass::panel(list, x, py, s(1760.), s(150.), s(36.), scale);
                let (msg, hint) = if ui.conquistas_lendo {
                    ("Lendo as conquistas…", "A lista aparece aqui em instantes.")
                } else {
                    ("Nenhuma conquista para mostrar", if ui.conquistas_aviso.is_empty() { "Este jogo não tem conquistas conhecidas." } else { ui.conquistas_aviso.as_str() })
                };
                text(list, body, x + s(40.), py + s(40.), msg, s(1680.), glass::TEXT);
                text(list, small, x + s(40.), py + s(92.), hint, s(1680.), glass::SOFT);
                let p = enter(1);
                list.shift_fade(at, 0., lift(p), p);
            } else {
                crate::layout::detail_achievements(list, t, atlas, fonts, ui, true, x, py, s(1760.), ph, bright, scale);
            }
            text(list, small, x, s(1000.), "Direcional rola a lista · B volta ao menu rápido", s(1700.), glass::FAINT);
        }
        Page::Performance=>{
            let at = list.mark();
            list.tracked_text(small,x,s(195.),"DESEMPENHO DO JOGO",bright,s(2.));
            text(list,title,x,s(270.),&ui.running_name,s(1720.),glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            /* O EASYFPS é a única coisa selecionável aqui: A liga e desliga. As
             * leituras abaixo vêm dele (FPS e temperaturas) e da sessão (CPU e
             * RAM do jogo). O mostrador sobre o jogo aparece quando se volta a ele. */
            let at = list.mark();
            let (ty, th) = (s(400.), s(110.));
            glass::panel(list,x,ty,s(1760.),th,th*0.5,scale);
            let press = motion::bump(m.press.linear(0., motion::PRESS));
            let inset = s(5.) * press;
            glass::lens(list,x+inset,ty+inset,s(1760.)-inset*2.,th-inset*2.,th*0.5,1.,color,scale);
            list.alvo_foco(x,ty,s(1760.),th,true,|_,_|{},0);
            text(list,body,x+s(44.),ty+s(34.),"EasyFPS · FPS e temperaturas sobre o jogo",s(1050.),glass::TEXT);
            let status_ink = if ui.easyfps_on { color } else { glass::SOFT };
            text(list,body,x+s(1160.),ty+s(34.),&ui.easyfps_status,s(560.),status_ink);
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            let game = format!("{} · {}", ui.metrics.cpu, ui.metrics.memory);
            let (fps, temps) = if ui.easyfps_on && !ui.easyfps.fps.is_empty() {
                (format!("{} FPS · {}", ui.easyfps.fps, ui.easyfps.detail), format!("{} · {}", ui.easyfps.gpu, ui.easyfps.cpu))
            } else {
                ("Ligue o EasyFPS".to_string(), "Ligue o EasyFPS".to_string())
            };
            for (i,(label,value)) in [("FPS do jogo",fps.as_str()),("Temperatura e uso",temps.as_str()),("Jogo · CPU do PC e RAM",game.as_str())].iter().enumerate(){
                let at = list.mark();
                let cy=s(530.+i as f32*125.);
                glass::panel(list,x,cy,s(1760.),s(105.),s(36.),scale);
                text(list,body,x+s(36.),cy+s(31.),label,s(1050.),glass::SOFT);
                text(list,body,x+s(760.),cy+s(31.),value,s(960.),glass::TEXT);
                let p = enter(2 + i);
                list.shift_fade(at, 0., lift(p), p);
            }
            text(list,small,x,s(935.),"A liga e desliga. Ligado, o FPS e as temperaturas ficam no canto do jogo quando você volta para ele.",s(1700.),glass::FAINT);
        }
        Page::Fans=>{
            /* AS VENTOINHAS: duas linhas, a bomba e os fans. Os lados mudam de 5 em 5 e o
             * A alterna entre o automático da BIOS e um % fixo. Embaixo, cada canal do
             * chip com a RPM e o % de agora (o que o ajudante leu). */
            let fv = &ui.fans_view;
            let at = list.mark();
            list.tracked_text(small,x,s(195.),"VENTOINHAS",bright,s(2.));
            let heading = if fv.chip.is_empty() { "Bomba e fans" } else { fv.chip.as_str() };
            text(list,title,x,s(270.),heading,s(1720.),glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let sel_at = m.list.get(ui.console.selected as f32);
            let press = motion::bump(m.press.linear(0., motion::PRESS));
            let (ty, th, pitch) = (s(390.), s(104.), s(120.));
            let rows: [(char, &str, u32); 2] = [
                (icon::DROP, "Bomba · Water Pump e AIO Pump", ui.fans_choice.pump),
                (icon::COOL, "Todas as fans", ui.fans_choice.fans),
            ];
            let at = list.mark();
            for i in 0..2 { glass::panel(list,x,ty+i as f32*pitch,s(1760.),th,th*0.5,scale); }
            let inset = s(5.) * press;
            glass::lens(list,x+inset,ty+sel_at*pitch+inset,s(1760.)-inset*2.,th-inset*2.,th*0.5,1.,color,scale);
            for (i,(glyph,label,value)) in rows.iter().enumerate() {
                let y = ty + i as f32 * pitch;
                list.alvo_clique(x,y,s(1760.),th,ui.console.selected==i,|ui,i| ui.console.selected=i,i);
                let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                let ink = mix_color(glass::SOFT, glass::TEXT, e);
                symbol(list,icons,*glyph,x+th*0.40,y+(th-s(30.))*0.5,s(30.),ink);
                text(list,body,x+th*0.40+s(52.),y+(th-body.line_height)*0.5,label,s(700.),ink);
                // A trilha: cheia até o %; no automático, apagada.
                let (track_x, track_w) = (x+s(860.), s(560.));
                list.glass(track_x,y+(th-s(16.))*0.5,track_w,s(16.),alpha(glass::WHITE,0.08),alpha(glass::WHITE,0.25),s(1.),s(8.));
                if *value > 0 {
                    let fill = track_w * (*value).min(100) as f32 / 100.;
                    list.glass(track_x,y+(th-s(16.))*0.5,fill.max(s(16.)),s(16.),alpha(color,0.9),alpha(glass::WHITE,0.55),s(1.),s(8.));
                }
                let v = crate::fans::label(*value);
                text(list,body,x+s(1450.),y+(th-body.line_height)*0.5,&v,s(290.),if *value > 0 { glass::TEXT } else { glass::SOFT });
            }
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            // Os canais do chip, em duas colunas.
            let at = list.mark();
            let (cy0, ch, cpitch, cw) = (s(650.), s(58.), s(66.), s(860.));
            for (k,(name,rpm,pct,pump,ours)) in fv.channels.iter().enumerate() {
                let (col, row) = (k % 2, k / 2);
                let (cx, cy) = (x + col as f32 * (cw + s(40.)), cy0 + row as f32 * cpitch);
                glass::panel(list,cx,cy,cw,ch,ch*0.5,scale);
                symbol(list,icons,if *pump { icon::DROP } else { icon::COOL },cx+s(24.),cy+(ch-s(22.))*0.5,s(22.),if *ours { color } else { glass::FAINT });
                text(list,small,cx+s(62.),cy+(ch-small.line_height)*0.5,name,s(380.),glass::TEXT);
                text(list,small,cx+s(470.),cy+(ch-small.line_height)*0.5,rpm,s(200.),glass::SOFT);
                text(list,small,cx+s(700.),cy+(ch-small.line_height)*0.5,pct,s(140.),if *ours { color } else { glass::SOFT });
            }
            let p = enter(2);
            list.shift_fade(at, 0., lift(p), p);
            let (note, ink) = if fv.note.is_empty() {
                ("Lados: 5% a mais ou a menos · A: automático da BIOS ou fixo · ao fechar o Tungsten, tudo volta ao automático.", glass::FAINT)
            } else { (fv.note.as_str(), t.yellow) };
            text(list,small,x,s(935.),note,s(1700.),ink);
        }
        Page::Power | Page::Confirm(_) => {
            let at = list.mark();
            list.tracked_text(small, x, s(210.), "SEU CONSOLE", bright, s(2.));
            let heading = if let Page::Confirm(action) = ui.console.page {
                action.label()
            } else {
                "Energia e sessão"
            };
            text(list, title, x, s(280.), heading, s(1550.), glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let sel_at = m.list.get(match ui.console.page {
                Page::Confirm(_) => if ui.console.confirm_yes { 1. } else { 0. },
                _ => ui.console.selected as f32,
            });
            let press = motion::bump(m.press.linear(0., motion::PRESS));
            let inset = s(5.) * press;
            let at = list.mark();
            if let Page::Confirm(action) = ui.console.page {
                let note = match action {
                    PowerAction::Exit => "O painel será encerrado. Seu jogo permanece aberto.",
                    PowerAction::CloseGame => "Salve seu progresso antes de fechar o jogo.",
                    _ => "Salve seu progresso. Os aplicativos receberão o pedido de encerramento.",
                };
                text(list, body, x, s(422.), note, s(1660.), glass::SOFT);
                let (bw, bh, pitch) = (s(500.), s(100.), s(525.));
                for i in 0..2 {
                    glass::panel(list, x + i as f32 * pitch, s(570.), bw, bh, bh * 0.5, scale);
                    list.alvo_foco(x + i as f32 * pitch, s(570.), bw, bh, ui.console.confirm_yes == (i == 1), |ui, i| ui.console.confirm_yes = i == 1, i);
                }
                glass::lens(list, x + sel_at * pitch + inset, s(570.) + inset, bw - inset * 2., bh - inset * 2., bh * 0.5, 1., color, scale);
                for (i, label) in ["Cancelar", if ui.console.busy { "Aguarde…" } else { "Confirmar" }].iter().enumerate() {
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let enabled = i == 0 || !ui.console.busy;
                    let ink = if enabled { mix_color(glass::SOFT, glass::TEXT, e) } else { glass::FAINT };
                    symbol(list, icons, [icon::BACK, icon::CHECK][i], x + i as f32 * pitch + bh * 0.40, s(570.) + (bh - s(30.)) * 0.5, s(30.), ink);
                    text(
                        list,
                        body,
                        x + i as f32 * pitch + bh * 0.40 + s(52.),
                        s(570.) + (bh - body.line_height) * 0.5,
                        label,
                        bw - bh * 0.84,
                        if enabled { mix_color(glass::SOFT, glass::TEXT, e) } else { glass::FAINT },
                    );
                }
            } else {
                let actions = [PowerAction::Shutdown, PowerAction::Restart, PowerAction::Exit, PowerAction::Hide];
                // Quatro linhas antes da mensagem (em 865): um pouco mais juntas que as três de antes.
                let (bw, bh, pitch) = (s(1050.), s(92.), s(106.));
                for i in 0..actions.len() {
                    glass::panel(list, x, s(435.) + i as f32 * pitch, bw, bh, bh * 0.5, scale);
                    list.alvo_foco(x, s(435.) + i as f32 * pitch, bw, bh, ui.console.selected == i, |ui, i| ui.console.selected = i, i);
                }
                glass::lens(list, x + inset, s(435.) + sel_at * pitch + inset, bw - inset * 2., bh - inset * 2., bh * 0.5, 1., color, scale);
                for (i, action) in actions.iter().enumerate() {
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let glyph = [icon::POWER, icon::REFRESH, icon::CLOSE, icon::MONITOR][i];
                    let row_top = s(435.) + i as f32 * pitch;
                    // Desligar leva a cor de alerta, sem precisar ser lido.
                    let ink = if i == 0 { mix_color(glass::SOFT, glass::DANGER, e) } else { mix_color(glass::SOFT, glass::TEXT, e) };
                    symbol(list, icons, glyph, x + bh * 0.40 + s(4.) * e, row_top + (bh - s(32.)) * 0.5, s(32.), ink);
                    text(
                        list,
                        body,
                        x + bh * 0.40 + s(56.) + s(4.) * e,
                        s(435.) + i as f32 * pitch + (bh - body.line_height) * 0.5,
                        action.label(),
                        bw - bh * 0.84,
                        mix_color(glass::SOFT, glass::TEXT, e),
                    );
                }
            }
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            text(list, small, x, s(865.), &ui.console.message, s(1640.), t.yellow);
        }
    }
    let bar_h = s(56.);
    let bar_y = h - s(26.) - bar_h;
    glass::footer(list, x, bar_y, s(1760.), bar_h, scale);
    list.prompt(
        small,
        ui,
        x + s(30.),
        bar_y + (bar_h - small.line_height) * 0.5,
        "[DPAD] Navegar   [A] Confirmar   [B] Voltar   PS / Xbox: menu rápido",
        glass::SOFT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_never_includes_account_catalogue_entries() {
        let mut lib = Library::default();
        let a = lib.push("Jogo local", Source::Local, 0, 0);
        lib.set_target(a, "C:\\Games\\game.exe");
        lib.push("Disponível para baixar", Source::Catalogue, 0, 2);
        lib.push("Histórico da conta Xbox sem instalação", Source::Xbox, 0, 3);
        let mut ui = UiState::default();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_count, 1);
        assert_eq!(ui.home_games[0], a as u32);
        assert_eq!(ui.home_installed, 1);
        lib.clear();
        refresh_home(&mut ui, &lib, &[]);
        assert_eq!(ui.home_count, 0);
    }
    #[test]
    fn an_external_game_never_uses_another_games_cover() {
        let mut lib = Library::default();
        let i = lib.push("Instalado", Source::Local, 0, 0);
        lib.set_target(i, "C:\\Games\\a.exe");
        let mut ui = UiState::default();
        ui.running_target = "C:\\Games\\b.exe".into();
        ui.running_name = "Externo".into();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_running, u32::MAX);
        ui.running_target = lib.target(i).into();
        refresh_home(&mut ui, &lib, &lib.sorted_by_title());
        assert_eq!(ui.home_running, i as u32);
    }
}

/// Largura da bateria do controle (pilha e "82%"); 0 sem controle GameSir ligado.
/// `k` é o tamanho da pilha.
fn bateria_w(f: &Font, ui: &UiState, scale: f32, k: f32) -> f32 {
    if ui.controle_bateria.is_none() {
        return 0.;
    }
    ((26. + 3.) * k + 8.) * scale + f.measure(&ui.controle_bateria_txt)
}

/// A pilha desenhada (contorno, polo e carga) e o "82%" ao lado. Verde carregando,
/// vermelha com 20% ou menos.
#[allow(clippy::too_many_arguments)]
fn bateria(list: &mut QuadList, t: &Theme, f: &Font, ui: &UiState, x: f32, top: f32, h: f32, scale: f32, k: f32, ink: Color) {
    let Some(b) = ui.controle_bateria else { return };
    let s = |v: f32| v * scale;
    let (bw, bh) = (s(26. * k), s(13. * k));
    let y = (top + (h - bh) * 0.5).round();
    let x = x.round();
    let l = s(1.6).max(1.);
    let rim = alpha(ink, 0.85);
    list.rect(x, y, bw, l, rim, 0.);
    list.rect(x, y + bh - l, bw, l, rim, 0.);
    list.rect(x, y, l, bh, rim, 0.);
    list.rect(x + bw - l, y, l, bh, rim, 0.);
    list.rect(x + bw, y + bh * 0.3, s(3. * k), bh * 0.4, rim, s(1.));
    let fill = if b.carregando { t.green } else if b.porcento <= 20 { t.red } else { ink };
    let inner = bw - l * 2. - s(2.);
    let cheio = (inner * b.porcento.min(100) as f32 / 100.).max(if b.porcento > 0 { s(2.) } else { 0. });
    if cheio > 0. {
        list.rect(x + l + s(1.), y + l + s(1.), cheio, bh - l * 2. - s(2.), fill, s(1.));
    }
    let cor = if b.carregando { t.green } else if b.porcento <= 20 { t.red } else { ink };
    list.text_centered_y(f, x + bw + s(3. * k) + s(8.), top, h, &ui.controle_bateria_txt, cor);
}
