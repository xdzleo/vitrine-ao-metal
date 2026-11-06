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

/// A cor de cada página do console: a luz do fundo muda junto com ela.
fn page_tint(page: Page) -> Color {
    glass::tint(match page {
        Page::Home => 4,
        Page::Quick => 0,
        Page::Performance => 1,
        Page::Power | Page::Confirm(_) => 8,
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
    let pill_w = s(430.);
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
    list.text_centered_y(body, pill_x + s(336.), s(38.), s(70.), &ui.console_clock, glass::TEXT);

    match ui.console.page {
        Page::Home => {
            let labels = [
                "Biblioteca",
                "Catálogo",
                "Downloads",
                "Aplicativos",
                "Amigos",
                "Configurações",
                "Energia",
            ];
            let row_at = m.home_row.get(ui.console.row as f32);
            let nav_on = (1. - row_at).clamp(0., 1.);
            let nav_at = m.nav.get(if ui.console.row == 0 { ui.console.selected as f32 } else { 0. });
            let gap = s(8.);
            let nav_y = s(130.);
            let bar_h = s(76.);
            let bw = (s(1760.) - s(12.) - gap * 6.) / 7.;
            glass::panel(list, x, nav_y, s(1760.), bar_h, bar_h * 0.5, scale);
            // A lente do menu: acesa com o foco na fileira, um marcador quando não.
            glass::lens(
                list,
                x + s(6.) + nav_at * (bw + gap),
                nav_y + s(6.),
                bw,
                bar_h - s(12.),
                (bar_h - s(12.)) * 0.5,
                motion::mix(0.35, 1.0, nav_on),
                color,
                scale,
            );
            let glyphs = [icon::LIBRARY, icon::SHOP, icon::DOWNLOAD, icon::APPS, icon::ACCOUNT, icon::SETTINGS, icon::POWER];
            for (i, label) in labels.iter().enumerate() {
                let e = (1. - (i as f32 - nav_at).abs()).clamp(0., 1.);
                let lx = x + s(6.) + i as f32 * (bw + gap);
                // Ícone e rótulo centrados juntos; o ícone acende com a lente.
                let glyph = s(26.);
                let room = bw - s(32.) - glyph - s(12.);
                let lw = body.measure(label).min(room);
                let start = lx + (bw - glyph - s(12.) - lw) * 0.5;
                symbol(
                    list,
                    icons,
                    glyphs[i],
                    start,
                    nav_y + (bar_h - glyph) * 0.5,
                    glyph,
                    mix_color(glass::FAINT, mix_color(glass::TEXT, color, 0.25), e),
                );
                text(
                    list,
                    body,
                    start + glyph + s(12.),
                    nav_y + (bar_h - body.line_height) * 0.5,
                    label,
                    room,
                    mix_color(glass::SOFT, glass::TEXT, e),
                );
            }

            /* ---------------- destaque ---------------- */
            let at = list.mark();
            let hero_y = s(236.);
            let hero_h = s(420.);
            let hero_w = s(1760.);
            let hero_on = m.hero.get(if ui.console.row == 1 { 1. } else { 0. });
            list.glow(x + s(380.), hero_y + hero_h * 0.5, s(700.), s(300.), alpha(color, 0.30 + 0.16 * hero_on));
            list.glass(
                x,
                hero_y,
                hero_w,
                hero_h,
                alpha(glass::WHITE, 0.045 + 0.03 * hero_on),
                alpha(glass::WHITE, 0.20 + 0.55 * hero_on),
                s(1.3 + 0.6 * hero_on),
                s(40.),
            );
            let current = if ui.running_name.is_empty() {
                ui.home_games[0]
            } else {
                ui.home_running
            } as usize;
            let game = (current < lib.len()).then_some(current);
            if let Some(i) = game {
                let cw = s(235.);
                let cx = x + hero_w - cw - s(48.);
                let cy = hero_y + s(34.);
                list.glow(cx + cw * 0.5, cy + s(190.), cw * 0.9, s(240.), alpha(glass::INK, 0.6));
                if lib.cover[i] >= 0 {
                    list.cover(cx, cy, cw, s(352.), lib.cover[i] as u32, s(18.));
                } else {
                    list.ramp(cx, cy, cw, s(352.), t.selection, t.dark_background, s(18.));
                }
                list.glass(cx, cy, cw, s(352.), glass::INK_CLEAR, alpha(glass::WHITE, 0.45), s(1.2), s(18.));
            }
            let tx = x + s(56.);
            let limit = hero_w - s(430.);
            list.tracked_text(
                small,
                tx,
                hero_y + s(44.),
                if !ui.running_name.is_empty() {
                    "CONTINUE JOGANDO"
                } else if game.is_some() {
                    "PRONTO PARA JOGAR"
                } else {
                    "BEM-VINDO AO SEU CONSOLE"
                },
                bright,
                s(2.),
            );
            let name = if !ui.running_name.is_empty() {
                ui.running_name.as_str()
            } else {
                game.map(|i| lib.title(i))
                    .unwrap_or("Seu próximo jogo começa aqui")
            };
            text(list, title, tx, hero_y + s(100.), name, limit, glass::TEXT);
            text(
                list,
                body,
                tx,
                hero_y + s(220.),
                if !ui.running_name.is_empty() {
                    "O jogo continua aberto. Volte quando quiser."
                } else if game.is_some() {
                    "Instalado neste PC · abra a ficha para jogar"
                } else {
                    "Seus jogos instalados aparecerão aqui automaticamente."
                },
                limit,
                glass::SOFT,
            );
            // A ação principal é uma cápsula: a lente aparece quando o destaque tem foco.
            let action = if !ui.running_name.is_empty() {
                "[A] Retomar jogo"
            } else if game.is_some() {
                "[A] Ver jogo"
            } else {
                "[A] Abrir biblioteca"
            };
            let cap_y = hero_y + s(292.);
            let cap_w = s(340.);
            let press = if ui.console.row == 1 { motion::bump(m.press.linear(0., motion::PRESS)) } else { 0. };
            let inset = s(5.) * press;
            glass::panel(list, tx, cap_y, cap_w, s(64.), s(32.), scale);
            glass::lens(list, tx + inset, cap_y + inset, cap_w - inset * 2., s(64.) - inset * 2., s(32.), hero_on, color, scale);
            list.prompt(body, ui, tx + s(28.), cap_y + (s(64.) - body.line_height) * 0.5, action, glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);

            /* ---------------- prateleira ---------------- */
            let at = list.mark();
            list.tracked_text(small, x + s(8.), s(688.), "NA SUA BIBLIOTECA", glass::FAINT, s(2.));
            let p = enter(1);
            list.shift_fade(at, 0., lift(p), p);
            let cards_y = s(730.);
            let card_w = (s(1760.) - s(20.) * 5.) / 6.;
            let card_h = s(256.);
            for (pos, &id) in ui.home_games[..ui.home_count].iter().enumerate() {
                let i = id as usize;
                if i >= lib.len() {
                    continue;
                }
                let at = list.mark();
                let cx = x + pos as f32 * (card_w + s(20.));
                let focused = ui.console.row == 2 && ui.console.selected == pos;
                let e = m.shelf[pos].get(if focused { 1. } else { 0. });
                list.glow(cx + card_w * 0.5, cards_y + card_h * 0.5, card_w * 0.75, card_h * 0.7, alpha(color, 0.34 * e));
                list.glass(
                    cx,
                    cards_y,
                    card_w,
                    card_h,
                    alpha(glass::WHITE, 0.05 + 0.07 * e),
                    alpha(glass::WHITE, 0.22 + 0.58 * e),
                    s(1.3 + 0.5 * e),
                    s(28.),
                );
                let cw = s(120.);
                let ch = s(180.);
                if lib.cover[i] >= 0 {
                    list.cover(cx + (card_w - cw) * 0.5, cards_y + s(16.), cw, ch, lib.cover[i] as u32, s(12.));
                } else {
                    list.ramp(cx + (card_w - cw) * 0.5, cards_y + s(16.), cw, ch, t.selection, t.dark_background, s(12.));
                }
                text(
                    list,
                    small,
                    cx + s(18.),
                    cards_y + s(212.),
                    lib.title(i),
                    card_w - s(36.),
                    mix_color(glass::SOFT, glass::TEXT, e),
                );
                // Em foco o cartão se ergue; as letras acompanham sem crescer.
                list.scale_from(at, cx + card_w * 0.5, cards_y + card_h * 0.5, 1. + 0.06 * e);
                let p = enter(2 + pos);
                list.shift_fade(at, 0., lift(p), p);
            }
            if ui.home_count == 0 {
                text(
                    list,
                    body,
                    x + s(8.),
                    cards_y,
                    "Nenhum jogo instalado. Acesse o catálogo para encontrar seus jogos.",
                    s(1650.),
                    glass::SOFT,
                );
            }
        }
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
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            let bx = x + s(900.);
            let by = s(185.);
            let bw = s(860.);
            let bh = s(92.);
            let pitch = s(110.);
            let labels = [
                "Retomar jogo",
                "Ir para Home",
                "Volume",
                "Silenciar áudio",
                "Configurações",
                "Fechar jogo",
                "Energia",
                "Capturar imagem",
                if ui.capture.recording {"Parar gravação"}else{"Gravar vídeo"},
                "Desempenho",
                "Amigos",
            ];
            // A janela de sete opções rola de verdade, recortada na própria faixa.
            let start_at = m.list_scroll.get(ui.console.selected.saturating_sub(6) as f32);
            let sel_at = m.list.get(ui.console.selected as f32);
            list.set_clip_band(by - s(8.), by + pitch * 7. - s(10.));
            let first = (start_at.floor() as usize).saturating_sub(1);
            let row_y = |i: f32| by + (i - start_at) * pitch;
            let press = motion::bump(m.press.linear(0., motion::PRESS));
            list.clipped(|list| {
                for i in first..labels.len().min(first + 9) {
                    glass::panel(list, bx, row_y(i as f32), bw, bh, bh * 0.5, scale);
                }
                let inset = s(5.) * press;
                glass::lens(list, bx + inset, row_y(sel_at) + inset, bw - inset * 2., bh - inset * 2., bh * 0.5, 1., color, scale);
                for (i, label) in labels.iter().enumerate().skip(first).take(9) {
                    let y = row_y(i as f32);
                    let enabled = match i {
                        0 | 5 | 7 | 8 => !ui.running_name.is_empty()&&!ui.capture.busy,
                        2 | 3 => ui.audio.available,
                        _ => true,
                    };
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let glyph = match i {
                        0 => icon::PLAY,
                        1 => icon::HOME,
                        2 => icon::VOLUME,
                        3 => if ui.audio.muted { icon::VOLUME } else { icon::MUTE },
                        4 => icon::SETTINGS,
                        5 => icon::CLOSE,
                        6 => icon::POWER,
                        7 => icon::CAMERA,
                        8 => if ui.capture.recording { icon::STOP } else { icon::VIDEO },
                        9 => icon::SPEED,
                        _ => icon::ACCOUNT,
                    };
                    let ink = if enabled { mix_color(glass::SOFT, glass::TEXT, e) } else { glass::FAINT };
                    symbol(list, icons, glyph, bx + bh * 0.40 + s(4.) * e, y + (bh - s(30.)) * 0.5, s(30.), ink);
                    text(
                        list,
                        body,
                        bx + bh * 0.40 + s(52.) + s(4.) * e,
                        y + (bh - body.line_height) * 0.5,
                        if i == 3 && ui.audio.muted { "Reativar áudio" } else { label },
                        if i == 2 { s(190.) } else { s(640.) },
                        ink,
                    );
                    if i == 2 {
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
        Page::Performance=>{
            let at = list.mark();
            list.tracked_text(small,x,s(195.),"DESEMPENHO DO JOGO",bright,s(2.));
            text(list,title,x,s(270.),&ui.running_name,s(1720.),glass::TEXT);
            let p = enter(0);
            list.shift_fade(at, 0., lift(p), p);
            for (i,(label,value)) in [("CPU · capacidade total do PC",ui.metrics.cpu.as_str()),("RAM · conjunto de trabalho",ui.metrics.memory.as_str()),("Sessão acompanhada",ui.metrics.processes.as_str())].iter().enumerate(){
                let at = list.mark();
                let cy=s(440.+i as f32*145.);
                glass::panel(list,x,cy,s(1760.),s(120.),s(36.),scale);
                text(list,body,x+s(36.),cy+s(38.),label,s(1050.),glass::SOFT);
                text(list,body,x+s(1160.),cy+s(38.),value,s(550.),glass::TEXT);
                let p = enter(1 + i);
                list.shift_fade(at, 0., lift(p), p);
            }
            text(list,small,x,s(920.),"Atualizado uma vez por segundo enquanto esta tela está aberta.",s(1700.),glass::FAINT);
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
                let actions = [PowerAction::Shutdown, PowerAction::Restart, PowerAction::Exit];
                let (bw, bh, pitch) = (s(1050.), s(102.), s(126.));
                for i in 0..actions.len() {
                    glass::panel(list, x, s(435.) + i as f32 * pitch, bw, bh, bh * 0.5, scale);
                }
                glass::lens(list, x + inset, s(435.) + sel_at * pitch + inset, bw - inset * 2., bh - inset * 2., bh * 0.5, 1., color, scale);
                for (i, action) in actions.iter().enumerate() {
                    let e = (1. - (i as f32 - sel_at).abs()).clamp(0., 1.);
                    let glyph = [icon::POWER, icon::REFRESH, icon::CLOSE][i];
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
