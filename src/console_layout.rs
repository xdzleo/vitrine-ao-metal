//! Console surfaces use the existing resident BC7 atlas and DX12 instance list.
//! No image decode, system calls, collection allocation or background grid here.
use crate::{
    console_model::{Page, PowerAction},
    layout::{Fonts, Quad, QuadList, UiState},
    library::{Library, Source},
    text::{Atlas, Font},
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
    list.bordered(
        x,
        y,
        w,
        h,
        if selected {
            alpha(t.accent, 0.17)
        } else {
            alpha(t.lighter_background, 0.65)
        },
        if selected {
            t.accent
        } else {
            alpha(t.foreground, 0.10)
        },
        if selected { 2.5 } else { 1. },
        h * 0.18,
    );
    text(
        list,
        f,
        x + h * 0.30,
        y + (h - f.line_height) * 0.5,
        label,
        w - h * 0.6,
        if enabled { t.foreground } else { t.muted },
    );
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
    list.rect(0., 0., w, h, t.darker_background, 0.);
    if ui.console_art {
        list.console_image(0., 0., w, h, None, 0.58);
    }
    list.ramp(
        0.,
        0.,
        w,
        h,
        alpha(t.background, 0.10),
        alpha(t.background, 0.92),
        0.,
    );
    if ui.console_art {
        list.push(Quad {
            rect: [x, s(46.), s(54.), s(54.)],
            fill: [1.; 4],
            params: [0., 0., 8., 0.],
            uv: [0., 0., 1., 1.],
            ..Default::default()
        });
    }
    list.text(
        atlas.font(fonts.brand),
        x + s(74.),
        s(52.),
        "VITRINE",
        t.foreground,
    );
    text(
        list,
        small,
        w - x - s(480.),
        s(55.),
        ui.gamertag.as_deref().unwrap_or("Seu console. Seus jogos."),
        s(325.),
        t.muted_text,
    );
    list.text(
        body,
        w - x - s(100.),
        s(51.),
        &ui.console_clock,
        t.foreground,
    );
    if ui.avatar >= 0 {
        list.icon(
            w - x - s(155.),
            s(45.),
            s(46.),
            s(46.),
            ui.avatar as u32,
            s(23.),
        );
    }
    match ui.console.page {
        Page::Home => {
            let labels = [
                "Biblioteca",
                "Catálogo",
                "Downloads",
                "Aplicativos",
                "Configurações",
                "Energia",
            ];
            let gap = s(16.);
            let bw = (s(1760.) - gap * 5.) / 6.;
            let nav_y = s(128.);
            for (i, label) in labels.iter().enumerate() {
                button(
                    list,
                    t,
                    body,
                    x + i as f32 * (bw + gap),
                    nav_y,
                    bw,
                    s(64.),
                    label,
                    ui.console.row == 0 && ui.console.selected == i,
                    true,
                );
            }
            let hero_y = s(230.);
            let hero_h = s(420.);
            let hero_w = s(1760.);
            list.bordered(
                x,
                hero_y,
                hero_w,
                hero_h,
                alpha(t.background, 0.72),
                if ui.console.row == 1 {
                    t.accent
                } else {
                    alpha(t.foreground, 0.12)
                },
                if ui.console.row == 1 { 3. } else { 1. },
                s(24.),
            );
            let current = if ui.running_name.is_empty() {
                ui.home_games[0]
            } else {
                ui.home_running
            } as usize;
            let game = (current < lib.len()).then_some(current);
            if let Some(i) = game {
                let cw = s(235.);
                let cx = x + hero_w - cw - s(44.);
                let cy = hero_y + s(34.);
                if lib.cover[i] >= 0 {
                    list.cover(cx, cy, cw, s(352.), lib.cover[i] as u32, s(14.));
                } else {
                    list.ramp(cx, cy, cw, s(352.), t.selection, t.dark_background, s(14.));
                }
            }
            let tx = x + s(48.);
            let limit = hero_w - s(430.);
            list.text(
                small,
                tx,
                hero_y + s(38.),
                if !ui.running_name.is_empty() {
                    "CONTINUE JOGANDO"
                } else if game.is_some() {
                    "PRONTO PARA JOGAR"
                } else {
                    "BEM-VINDO AO SEU CONSOLE"
                },
                t.accent,
            );
            let name = if !ui.running_name.is_empty() {
                ui.running_name.as_str()
            } else {
                game.map(|i| lib.title(i))
                    .unwrap_or("Seu próximo jogo começa aqui")
            };
            text(list, title, tx, hero_y + s(100.), name, limit, t.foreground);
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
                t.muted_text,
            );
            list.prompt(
                body,
                ui,
                tx,
                hero_y + s(305.),
                if !ui.running_name.is_empty() {
                    "[A] Retomar jogo"
                } else if game.is_some() {
                    "[A] Ver jogo"
                } else {
                    "[A] Abrir biblioteca"
                },
                t.foreground,
            );
            list.text(small, x, s(682.), "NA SUA BIBLIOTECA", t.muted_text);
            let cards_y = s(725.);
            let card_w = (s(1760.) - s(20.) * 5.) / 6.;
            let card_h = s(250.);
            for (pos, &id) in ui.home_games[..ui.home_count].iter().enumerate() {
                let i = id as usize;
                if i >= lib.len() {
                    continue;
                }
                let cx = x + pos as f32 * (card_w + s(20.));
                let focused = ui.console.row == 2 && ui.console.selected == pos;
                list.bordered(
                    cx,
                    cards_y,
                    card_w,
                    card_h,
                    alpha(t.lighter_background, 0.75),
                    if focused {
                        t.accent
                    } else {
                        alpha(t.foreground, 0.14)
                    },
                    if focused { 3. } else { 1. },
                    s(16.),
                );
                let cw = s(116.);
                let ch = s(174.);
                if lib.cover[i] >= 0 {
                    list.cover(
                        cx + (card_w - cw) * 0.5,
                        cards_y + s(14.),
                        cw,
                        ch,
                        lib.cover[i] as u32,
                        s(9.),
                    );
                } else {
                    list.ramp(
                        cx + (card_w - cw) * 0.5,
                        cards_y + s(14.),
                        cw,
                        ch,
                        t.selection,
                        t.dark_background,
                        s(9.),
                    );
                }
                text(
                    list,
                    small,
                    cx + s(14.),
                    cards_y + s(205.),
                    lib.title(i),
                    card_w - s(28.),
                    t.foreground,
                );
            }
            if ui.home_count == 0 {
                text(
                    list,
                    body,
                    x,
                    cards_y,
                    "Nenhum jogo instalado. Acesse o catálogo para encontrar seus jogos.",
                    s(1650.),
                    t.muted_text,
                );
            }
        }
        Page::Quick => {
            list.text(small, x, s(190.), "MENU RÁPIDO", t.accent);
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
                t.foreground,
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
                t.muted_text,
            );
            text(
                list,
                small,
                x,
                s(453.),
                &ui.audio.device,
                s(720.),
                t.muted_text,
            );
            text(
                list,
                small,
                x,
                s(500.),
                &ui.audio.message,
                s(760.),
                t.yellow,
            );
            text(
                list,
                small,
                x,
                s(550.),
                &ui.console.message,
                s(760.),
                t.yellow,
            );
            text(list,small,x,s(610.),&ui.capture.message,s(760.),if ui.capture.recording{t.red}else{t.muted_text});
            let bx = x + s(900.);
            let by = s(185.);
            let bw = s(860.);
            let bh = s(92.);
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
            ];
            let first=ui.console.selected.saturating_sub(6);
            for (i, label) in labels.iter().enumerate().skip(first).take(7) {
                let y = by + (i-first) as f32 * s(110.);
                let enabled = match i {
                    0 | 5 | 7 | 8 => !ui.running_name.is_empty()&&!ui.capture.busy,
                    2 | 3 => ui.audio.available,
                    _ => true,
                };
                button(
                    list,
                    t,
                    body,
                    bx,
                    y,
                    bw,
                    bh,
                    if i == 3 && ui.audio.muted {
                        "Reativar áudio"
                    } else {
                        label
                    },
                    ui.console.selected == i,
                    enabled,
                );
                if i == 2 {
                    let track_x = bx + s(270.);
                    let track_w = s(380.);
                    list.rect(track_x, y + s(42.), track_w, s(8.), t.muted, s(4.));
                    list.rect(
                        track_x,
                        y + s(42.),
                        track_w * ui.audio.percent as f32 / 100.,
                        s(8.),
                        if ui.audio.muted {
                            t.muted_text
                        } else {
                            t.accent
                        },
                        s(4.),
                    );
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
                        t.foreground,
                    );
                    list.controller_icon(
                        ui,
                        crate::controller_glyphs::Button::Dpad,
                        bx + bw - s(68.),
                        y + s(28.),
                        s(35.),
                        t.foreground,
                    );
                }
            }
        }
        Page::Performance=>{
            list.text(small,x,s(195.),"DESEMPENHO DO JOGO",t.accent);
            text(list,title,x,s(270.),&ui.running_name,s(1720.),t.foreground);
            for (i,(label,value)) in [("CPU · capacidade total do PC",ui.metrics.cpu.as_str()),("RAM · conjunto de trabalho",ui.metrics.memory.as_str()),("Sessão acompanhada",ui.metrics.processes.as_str())].iter().enumerate(){
                let cy=s(440.+i as f32*145.);
                list.bordered(x,cy,s(1760.),s(120.),alpha(t.background,0.72),alpha(t.foreground,0.12),1.,s(18.));
                text(list,body,x+s(30.),cy+s(38.),label,s(1050.),t.muted_text);
                text(list,body,x+s(1160.),cy+s(38.),value,s(550.),t.foreground);
            }
            text(list,small,x,s(920.),"Atualizado uma vez por segundo enquanto esta tela está aberta.",s(1700.),t.muted_text);
        }
        Page::Power | Page::Confirm(_) => {
            list.text(small, x, s(210.), "SEU CONSOLE", t.accent);
            let heading = if let Page::Confirm(action) = ui.console.page {
                action.label()
            } else {
                "Energia e sessão"
            };
            text(list, title, x, s(280.), heading, s(1550.), t.foreground);
            if let Page::Confirm(action) = ui.console.page {
                let note = match action {
                    PowerAction::Exit => "O painel será encerrado. Seu jogo permanece aberto.",
                    PowerAction::CloseGame => "Salve seu progresso antes de fechar o jogo.",
                    _ => "Salve seu progresso. Os aplicativos receberão o pedido de encerramento.",
                };
                text(list, body, x, s(422.), note, s(1660.), t.muted_text);
                button(
                    list,
                    t,
                    body,
                    x,
                    s(570.),
                    s(500.),
                    s(100.),
                    "Cancelar",
                    !ui.console.confirm_yes,
                    true,
                );
                button(
                    list,
                    t,
                    body,
                    x + s(525.),
                    s(570.),
                    s(500.),
                    s(100.),
                    if ui.console.busy {
                        "Aguarde…"
                    } else {
                        "Confirmar"
                    },
                    ui.console.confirm_yes,
                    !ui.console.busy,
                );
            } else {
                for (i, action) in [
                    PowerAction::Shutdown,
                    PowerAction::Restart,
                    PowerAction::Exit,
                ]
                .iter()
                .enumerate()
                {
                    button(
                        list,
                        t,
                        body,
                        x,
                        s(435.) + i as f32 * s(126.),
                        s(1050.),
                        s(102.),
                        action.label(),
                        ui.console.selected == i,
                        true,
                    );
                }
            }
            text(
                list,
                small,
                x,
                s(865.),
                &ui.console.message,
                s(1640.),
                t.yellow,
            );
        }
    }
    list.prompt(
        small,
        ui,
        x,
        h - s(48.),
        "[DPAD] Navegar   [A] Confirmar   [B] Voltar   PS / Xbox: menu rápido",
        t.muted_text,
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
