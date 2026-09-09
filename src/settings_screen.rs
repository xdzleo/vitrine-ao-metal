//! Full-screen, two-column settings for a television and a single controller.
//! Native atlas icons and retained GPU resources; layout performs no I/O.
use crate::{
    controller_glyphs::{Button, Preference},
    layout::{Fonts, QuadList, SettingsSection as Section, UiState},
    system_icons as icon,
    text::{Atlas, Font},
    theme::{alpha, rgb, Color, TRANSPARENT},
};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Categories,
    Actions,
}

/// Entering a category never also executes its first action. Up/down follows
/// the visible column; a held stick stops at its end rather than wrapping.
pub fn navigate(
    ui: &mut UiState,
    up: u32,
    down: u32,
    left: u32,
    right: u32,
    accept: bool,
    alternate: bool,
    previous: bool,
    next: bool,
) -> Option<usize> {
    ui.settings_section = ui.settings_section.min(Section::ALL.len() - 1);
    if previous || next {
        let n = Section::ALL.len();
        ui.settings_section = (ui.settings_section + if next { 1 } else { n - 1 }) % n;
        ui.settings_action = 0;
        return None;
    }
    if ui.settings_focus == Focus::Categories {
        let old = ui.settings_section;
        ui.settings_section = old
            .saturating_add(down as usize)
            .saturating_sub(up as usize)
            .min(Section::ALL.len() - 1);
        if old != ui.settings_section {
            ui.settings_action = 0;
        }
        if right > 0 || accept {
            ui.settings_focus = Focus::Actions;
        }
        return None;
    }
    if left > 0 {
        ui.settings_focus = Focus::Categories;
        return None;
    }
    let count = Section::ALL[ui.settings_section].actions();
    ui.settings_action = ui
        .settings_action
        .saturating_add(down as usize)
        .saturating_sub(up as usize)
        .min(count - 1);
    if accept {
        Some(ui.settings_action)
    } else if alternate && count > 1 {
        ui.settings_action = 1;
        Some(1)
    } else {
        None
    }
}

pub fn back(ui: &mut UiState) -> bool {
    if ui.settings_focus == Focus::Actions {
        ui.settings_focus = Focus::Categories;
        true
    } else {
        false
    }
}

const WHITE: Color = [0.953, 0.969, 0.992, 1.0];
const MUTED: Color = [0.659, 0.710, 0.788, 1.0];
const ACCENT: Color = [0.631, 0.780, 1.0, 1.0];

pub fn symbol(
    list: &mut QuadList,
    font: &Font,
    glyph: char,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
) {
    let mut utf8 = [0; 4];
    let text = glyph.encode_utf8(&mut utf8);
    let scale = size / font.px as f32;
    list.text_scaled(
        font,
        x + (size - font.measure(text) * scale) * 0.5,
        y + (size - font.line_height * scale) * 0.5,
        text,
        color,
        scale,
    );
}

/// Elision on a borrowed UTF-8 prefix: long paths/messages never allocate or
/// cross a column boundary, including surrogate/combining input from services.
fn line(list: &mut QuadList, font: &Font, x: f32, y: f32, text: &str, width: f32, color: Color) {
    if font.measure(text) <= width {
        list.text(font, x, y, text, color);
        return;
    }
    let limit = (width - font.glyph('…').advance).max(0.0);
    let mut w = 0.0;
    let mut end = 0;
    for (at, ch) in text.char_indices() {
        let advance = font.glyph(ch).advance;
        if w + advance > limit {
            break;
        }
        w += advance;
        end = at + ch.len_utf8();
    }
    list.text(font, x, y, &text[..end], color);
    list.text(font, x + w, y, "…", color);
}

struct Label {
    data: [u8; 256],
    len: usize,
}
impl Label {
    fn new() -> Self {
        Self {
            data: [0; 256],
            len: 0,
        }
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.data[..self.len]).unwrap_or("")
    }
}
impl Write for Label {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        if s.len() > self.data.len() - self.len {
            return Err(std::fmt::Error);
        }
        self.data[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
        Ok(())
    }
}

fn section_icon(section: Section) -> char {
    match section {
        Section::Fontes => icon::LINK,
        Section::Debrid => icon::CLOUD,
        Section::Downloads => icon::DOWNLOAD,
        Section::Som => icon::VOLUME,
        Section::Controle => icon::GAME,
        Section::Aplicativos => icon::APPS,
        Section::Xbox => icon::ACCOUNT,
        Section::Sistema => icon::SETTINGS,
        Section::Emulators => icon::LIBRARY,
    }
}

#[derive(Clone, Copy)]
enum End {
    Arrow,
    Toggle(bool),
    Radio(bool),
    Exit,
}
struct Action {
    label: &'static str,
    detail: &'static str,
    glyph: char,
    end: End,
}
fn action(section: Section, index: usize, ui: &UiState) -> Action {
    let (label, detail, glyph, end) = match (section, index) {
        (Section::Fontes, 0) => (
            "Adicionar fonte",
            "Insira o endereço da lista usando o controle.",
            icon::ADD,
            End::Arrow,
        ),
        (Section::Fontes, _) => (
            "Atualizar fontes",
            "Busque os jogos mais recentes das suas listas.",
            icon::REFRESH,
            End::Arrow,
        ),
        (Section::Debrid, 0) => (
            "Conectar pelo celular",
            "Use um código de acesso para vincular sua conta.",
            icon::PHONE,
            End::Arrow,
        ),
        (Section::Debrid, _) => (
            "Usar chave de API",
            "Digite ou cole sua chave de acesso pessoal.",
            icon::KEY,
            End::Arrow,
        ),
        (Section::Downloads, _) => (
            "Pasta de downloads",
            "Escolha onde salvar os arquivos dos jogos.",
            icon::FOLDER,
            End::Arrow,
        ),
        (Section::Som, 0) => (
            "Sons da interface",
            "Ouça uma confirmação ao navegar e selecionar.",
            icon::VOLUME,
            End::Toggle(ui.sound_on),
        ),
        (Section::Som, _) => (
            "Volume do console",
            "Ajuste o volume da saída de áudio atual.",
            icon::VOLUME,
            End::Arrow,
        ),
        (Section::Controle, 0) => (
            "Detectar automaticamente",
            "Os atalhos acompanham o controle conectado.",
            icon::GAME,
            End::Radio(ui.controller_icons == Preference::Auto),
        ),
        (Section::Controle, 1) => (
            "Xbox",
            "Exibir os símbolos coloridos dos botões Xbox.",
            icon::GAME,
            End::Radio(ui.controller_icons == Preference::Xbox),
        ),
        (Section::Controle, _) => (
            "PlayStation",
            "Exibir os símbolos coloridos dos botões PlayStation.",
            icon::GAME,
            End::Radio(ui.controller_icons == Preference::PlayStation),
        ),
        (Section::Aplicativos, 0) => (
            "Abrir último aplicativo",
            "Controle o launcher usando o assistente da Vitrine.",
            icon::PLAY,
            End::Arrow,
        ),
        (Section::Aplicativos, _) => (
            "Assistente automático",
            "Ativar a navegação por controle ao abrir um launcher.",
            icon::GAME,
            End::Toggle(ui.bridge_auto),
        ),
        (Section::Xbox, 0) => (
            if ui.xbox_session.checking || ui.connecting {
                "Verificando sessão…"
            } else if ui.xbox_session.needs_login() {
                "Conectar ao Xbox"
            } else {
                "Verificar sessão"
            },
            "Confira o acesso ao perfil e às conquistas.",
            icon::ACCOUNT,
            End::Arrow,
        ),
        (Section::Xbox, _) => (
            "Conectar novamente",
            "Renove o acesso usando sua conta Xbox.",
            icon::REFRESH,
            End::Arrow,
        ),
        (Section::Sistema, 0) => (
            "Recuperação do console",
            "Diagnóstico e opções para restaurar o painel.",
            icon::RESTORE,
            End::Arrow,
        ),
        (Section::Sistema, 1) => (
            "Configurações do console",
            "Tela, áudio, rede, armazenamento e atualizações.",
            icon::MONITOR,
            End::Arrow,
        ),
        (Section::Sistema, _) => (
            "Encerrar Vitrine",
            "Sair do console e voltar ao Windows. Requer confirmação.",
            icon::POWER,
            End::Exit,
        ),
        (Section::Emulators, _) => (
            "Configurar Clássicos",
            "Escolha emuladores e pastas de jogos pelo controle.",
            icon::LIBRARY,
            End::Arrow,
        ),
    };
    Action {
        label,
        detail,
        glyph,
        end,
    }
}

/// Native-resolution geometry anchored to a 1600×900 TV safe area. On wider
/// displays only the margins grow; on 16:10 displays the columns remain aligned.
pub fn draw(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    width: f32,
    height: f32,
) {
    let scale = (width / 1600.0).min(height / 900.0);
    let s = |v: f32| v * scale;
    let ox = (width - s(1600.0)) * 0.5;
    let x = |v: f32| ox + s(v);
    let label = atlas.font(fonts.micro);
    let body = atlas.font(fonts.chip);
    let bold = atlas.font(fonts.chip_bold);
    let heading = atlas.font(fonts.brand);
    let title = atlas.font(fonts.settings_title);
    let icons = atlas.font(fonts.system_icons);
    let section = Section::ALL[ui.settings_section.min(Section::ALL.len() - 1)];
    let in_actions = ui.settings_focus == Focus::Actions;

    list.ramp(0.0, 0.0, width, height, rgb(0x090f1a), rgb(0x131e30), 0.0);
    list.shade(
        0.0,
        height * 0.4,
        width,
        height * 0.6,
        alpha(rgb(0x060b13), 0.65),
        0.0,
    );
    list.text(title, x(64.0), s(58.0), "Configurações", WHITE);
    list.text(
        label,
        x(66.0),
        s(112.0),
        "Seu console, do seu jeito.",
        MUTED,
    );
    // Profile and clock are useful status, not another un-navigable toolbar.
    let avatar_x = x(1230.0);
    if ui.avatar >= 0 {
        list.icon(
            avatar_x,
            s(63.0),
            s(40.0),
            s(40.0),
            ui.avatar as u32,
            s(20.0),
        );
    } else {
        symbol(
            list,
            icons,
            icon::ACCOUNT,
            avatar_x,
            s(69.0),
            s(28.0),
            MUTED,
        );
    }
    line(
        list,
        body,
        x(1285.0),
        s(67.0),
        ui.gamertag.as_deref().unwrap_or("Perfil local"),
        s(155.0),
        WHITE,
    );
    if !ui.gamerscore.is_empty() {
        let mut score = Label::new();
        let _ = write!(score, "{} G", ui.gamerscore);
        line(
            list,
            label,
            x(1285.0),
            s(100.0),
            score.text(),
            s(155.0),
            MUTED,
        );
    }
    line(
        list,
        label,
        x(1470.0),
        s(72.0),
        &ui.console_clock,
        s(75.0),
        MUTED,
    );
    list.rect(
        x(64.0),
        s(151.0),
        s(1472.0),
        s(1.0),
        alpha(WHITE, 0.10),
        0.0,
    );

    for (index, item) in Section::ALL.iter().enumerate() {
        let y = s(183.0 + index as f32 * 65.0);
        let selected = index == ui.settings_section;
        let focused = selected && !in_actions;
        if selected {
            list.bordered(
                x(62.0),
                y,
                s(316.0),
                s(58.0),
                if focused {
                    rgb(0xe9f0fa)
                } else {
                    rgb(0x24334a)
                },
                if focused { WHITE } else { TRANSPARENT },
                s(1.5),
                s(7.0),
            );
            if in_actions {
                list.rect(x(62.0), y + s(17.0), s(3.0), s(24.0), ACCENT, s(1.5));
            }
        }
        let color = if focused {
            rgb(0x111c2d)
        } else if selected {
            WHITE
        } else {
            MUTED
        };
        symbol(
            list,
            icons,
            section_icon(*item),
            x(83.0),
            y + s(15.0),
            s(28.0),
            color,
        );
        list.text_centered_y(body, x(130.0), y, s(58.0), item.title(), color);
        if focused {
            symbol(
                list,
                icons,
                icon::CHEVRON,
                x(345.0),
                y + s(20.0),
                s(18.0),
                color,
            );
        }
    }
    list.rect(
        x(412.0),
        s(188.0),
        s(1.0),
        s(570.0),
        alpha(WHITE, 0.09),
        0.0,
    );
    list.text(heading, x(461.0), s(188.0), section.title(), WHITE);
    let description = match section {
        Section::Fontes => "Explore catálogos e encontre seu próximo jogo.",
        Section::Debrid => "Conecte sua conta para baixar por links diretos.",
        Section::Downloads => "Organize os arquivos que chegam ao seu console.",
        Section::Som => "Uma experiência que também se sente no som.",
        Section::Controle => "Atalhos familiares, qualquer que seja seu controle.",
        Section::Aplicativos => "Do launcher ao jogo, sem sair do sofá.",
        Section::Xbox => "Seu perfil e suas conquistas, conectados ao console.",
        Section::Sistema => "Tudo pronto para a próxima sessão de jogo.",
        Section::Emulators => "Seus jogos instalados de outras gerações, em um só lugar.",
    };
    line(
        list,
        body,
        x(461.0),
        s(234.0),
        description,
        s(1068.0),
        MUTED,
    );

    let mut value = Label::new();
    let mut meta = Label::new();
    let (eyebrow, status, detail) = match section {
        Section::Fontes => {
            let _ = write!(value, "{} fontes adicionadas", ui.sources.len());
            let _ = write!(
                meta,
                "{} jogos disponíveis nos catálogos",
                ui.sources.iter().map(|v| v.titles).sum::<usize>()
            );
            (
                "SEUS CATÁLOGOS",
                if ui.sources.is_empty() {
                    "Adicione sua primeira fonte"
                } else {
                    value.text()
                },
                if ui.sources.is_empty() {
                    "As listas adicionadas aparecem na aba Catálogo."
                } else {
                    meta.text()
                },
            )
        }
        Section::Debrid => (
            "REAL-DEBRID",
            if !ui.device_code.is_empty() {
                &ui.device_code
            } else if ui.debrid_ok {
                "Conta conectada"
            } else {
                "Conecte sua conta"
            },
            if !ui.device_code.is_empty() {
                "Digite este código em real-debrid.com/device no celular."
            } else if !ui.download_conta.is_empty() {
                &ui.download_conta
            } else {
                "Use o celular ou sua chave de API para conectar."
            },
        ),
        Section::Downloads => (
            "LOCAL DOS ARQUIVOS",
            if ui.download_pasta.is_empty() {
                "Pasta padrão de downloads"
            } else {
                &ui.download_pasta
            },
            if ui.download_livre.is_empty() {
                "Acompanhe as transferências na aba Downloads."
            } else {
                &ui.download_livre
            },
        ),
        Section::Som => (
            "SONS DA INTERFACE",
            if ui.sound_on {
                "Ativados"
            } else {
                "Desativados"
            },
            "Ajuste os sons de navegação e o volume do console.",
        ),
        Section::Controle => (
            "SÍMBOLOS DOS BOTÕES",
            ui.controller_icons.label(),
            "As funções dos botões continuam as mesmas.",
        ),
        Section::Aplicativos => (
            "ASSISTENTE DE CONTROLE",
            if ui.bridge_auto {
                "Ativação automática"
            } else {
                "Ativação manual"
            },
            "O controle também pode navegar nos launchers dos jogos.",
        ),
        Section::Xbox => (
            "CONTA XBOX",
            ui.gamertag.as_deref().unwrap_or("Conecte sua conta"),
            ui.xbox_session.label(),
        ),
        Section::Sistema => (
            "VITRINE",
            concat!("Versão ", env!("CARGO_PKG_VERSION")),
            "Gerencie o console, consulte atualizações ou abra a recuperação.",
        ),
        Section::Emulators => (
            "BIBLIOTECA DE CLÁSSICOS",
            "Uma biblioteca, várias gerações",
            "Somente jogos das pastas instaladas entram na biblioteca.",
        ),
    };
    list.bordered(
        x(461.0),
        s(294.0),
        s(1075.0),
        s(137.0),
        rgb(0x1a293e),
        alpha(WHITE, 0.09),
        s(1.0),
        s(10.0),
    );
    if section == Section::Xbox && ui.avatar >= 0 {
        list.icon(
            x(487.0),
            s(333.0),
            s(56.0),
            s(56.0),
            ui.avatar as u32,
            s(28.0),
        );
    } else {
        symbol(
            list,
            icons,
            section_icon(section),
            x(495.0),
            s(341.0),
            s(40.0),
            ACCENT,
        );
    }
    list.tracked_text(label, x(574.0), s(312.0), eyebrow, MUTED, s(0.7));
    line(list, heading, x(574.0), s(340.0), status, s(932.0), WHITE);
    line(list, label, x(574.0), s(384.0), detail, s(932.0), MUTED);

    for index in 0..section.actions() {
        let row = action(section, index, ui);
        let y = s(457.0 + index as f32 * 96.0);
        let focused = in_actions && index == ui.settings_action;
        let fill = if focused {
            rgb(0x263e5d)
        } else {
            alpha(rgb(0x1b293b), 0.70)
        };
        list.bordered(
            x(461.0),
            y,
            s(1075.0),
            s(84.0),
            fill,
            if focused { WHITE } else { alpha(WHITE, 0.075) },
            if focused { s(2.0) } else { s(1.0) },
            s(7.0),
        );
        let color = if matches!(row.end, End::Exit) {
            rgb(0xffb0ae)
        } else {
            WHITE
        };
        symbol(
            list,
            icons,
            row.glyph,
            x(487.0),
            y + s(27.0),
            s(30.0),
            if focused { color } else { MUTED },
        );
        line(
            list,
            bold,
            x(542.0),
            y + s(14.0),
            row.label,
            s(832.0),
            color,
        );
        line(
            list,
            label,
            x(542.0),
            y + s(49.0),
            row.detail,
            s(832.0),
            MUTED,
        );
        let ex = x(1464.0);
        match row.end {
            End::Toggle(on) => {
                list.bordered(
                    ex - s(13.0),
                    y + s(27.0),
                    s(53.0),
                    s(29.0),
                    if on { ACCENT } else { rgb(0x39485c) },
                    alpha(WHITE, 0.3),
                    s(1.0),
                    s(14.5),
                );
                list.rect(
                    ex + if on { s(15.0) } else { -s(9.0) },
                    y + s(31.0),
                    s(21.0),
                    s(21.0),
                    if on { rgb(0x12213a) } else { WHITE },
                    s(10.5),
                );
            }
            End::Radio(on) => {
                list.bordered(
                    ex + s(3.0),
                    y + s(27.0),
                    s(28.0),
                    s(28.0),
                    if on { ACCENT } else { TRANSPARENT },
                    if on { ACCENT } else { MUTED },
                    s(1.5),
                    s(14.0),
                );
                if on {
                    symbol(
                        list,
                        icons,
                        icon::CHECK,
                        ex + s(8.0),
                        y + s(32.0),
                        s(18.0),
                        rgb(0x12213a),
                    );
                }
            }
            _ => symbol(
                list,
                icons,
                icon::CHEVRON,
                ex + s(5.0),
                y + s(31.0),
                s(21.0),
                if focused { WHITE } else { MUTED },
            ),
        }
    }
    // Account expiry is unknown for memory-scan login; never invent a countdown.
    let message_y = s(457.0 + section.actions() as f32 * 96.0 + 10.0);
    if section == Section::Xbox {
        line(
            list,
            label,
            x(463.0),
            message_y,
            "Validade do token: não informada pelo login atual.",
            s(1068.0),
            MUTED,
        );
        let checked = if ui.xbox_session.validated_at.is_empty() {
            "Última validação: ainda não realizada"
        } else {
            let _ = write!(meta, "Última validação: {}", ui.xbox_session.validated_at);
            meta.text()
        };
        line(
            list,
            label,
            x(463.0),
            message_y + s(29.0),
            checked,
            s(1068.0),
            MUTED,
        );
    } else if section == Section::Controle {
        list.prompt(
            label,
            ui,
            x(463.0),
            message_y,
            "[A] Selecionar     [B] Voltar     [X] Alternativa     [Y] Buscar",
            MUTED,
        );
    }
    let status = match section {
        Section::Fontes => ui.catalogue_status.as_str(),
        Section::Debrid | Section::Downloads => ui.download_status.as_str(),
        Section::Xbox => ui.status.as_str(),
        Section::Sistema | Section::Som => ui.catalogue_status.as_str(),
        _ => "",
    };
    if !status.is_empty() {
        line(
            list,
            label,
            x(463.0),
            height - s(103.0),
            status,
            s(1068.0),
            ACCENT,
        );
    }
    list.rect(
        x(64.0),
        height - s(76.0),
        s(1472.0),
        s(1.0),
        alpha(WHITE, 0.10),
        0.0,
    );
    list.prompt(
        label,
        ui,
        x(66.0),
        height - s(53.0),
        if in_actions {
            "[A] Selecionar     [B] Categorias     [DPAD] Navegar"
        } else {
            "[A] Abrir categoria     [B] Voltar     [DPAD] Navegar"
        },
        WHITE,
    );
    list.prompt(
        label,
        ui,
        x(1255.0),
        height - s(53.0),
        "[LB] [RB] Trocar categoria",
        MUTED,
    );
}

/// The native system pages share the same materials, typography and focus
/// treatment. Existing workers and confirmations remain the source of truth.
pub fn draw_system(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    width: f32,
    height: f32,
) {
    use crate::system_panel::Page;
    let scale = (width / 1600.0).min(height / 900.0);
    let s = |v: f32| v * scale;
    let ox = (width - s(1600.0)) * 0.5;
    let x = |v: f32| ox + s(v);
    let icons = atlas.font(fonts.system_icons);
    let title = atlas.font(fonts.settings_title);
    let body = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let glyph = |page: Page| match page {
        Page::Display => icon::MONITOR,
        Page::Audio => icon::VOLUME,
        Page::Network => icon::WIFI,
        Page::Storage => icon::FOLDER,
        Page::Boot => icon::POWER,
        Page::Updates => icon::REFRESH,
        Page::Emulators => icon::LIBRARY,
    };
    list.ramp(0.0, 0.0, width, height, rgb(0x090f1a), rgb(0x131e30), 0.0);
    list.shade(
        0.0,
        height * 0.4,
        width,
        height * 0.6,
        alpha(rgb(0x060b13), 0.65),
        0.0,
    );
    list.text(title, x(64.0), s(58.0), "Configurações do console", WHITE);
    list.text(
        small,
        x(66.0),
        s(112.0),
        "Imagem, conexão e tudo o que faz seu console funcionar.",
        MUTED,
    );
    let tab_w = 1472.0 / Page::ALL.len() as f32;
    for (at, page) in Page::ALL.iter().enumerate() {
        let left = x(64.0 + at as f32 * tab_w);
        let selected = ui.system.page == *page;
        let color = if selected { WHITE } else { MUTED };
        if selected {
            list.rect(
                left,
                s(167.0),
                s(tab_w - 6.0),
                s(64.0),
                rgb(0x24334a),
                s(6.0),
            );
        }
        symbol(
            list,
            icons,
            glyph(*page),
            left + s(13.0),
            s(186.0),
            s(26.0),
            color,
        );
        line(
            list,
            small,
            left + s(51.0),
            s(188.0),
            page.label(),
            s(tab_w - 62.0),
            color,
        );
        if selected {
            list.rect(
                left + s(12.0),
                s(236.0),
                s(tab_w - 30.0),
                s(3.0),
                ACCENT,
                s(1.5),
            );
        }
    }
    let message = if ui.system.busy && ui.system.page != Page::Updates {
        "Consultando o sistema…"
    } else {
        &ui.system.snapshot.message
    };
    line(list, small, x(66.0), s(263.0), message, s(1470.0), MUTED);
    let rows = &ui.system.snapshot.rows;
    let start = ui.system.selected.saturating_sub(5);
    for (at, row) in rows.iter().enumerate().skip(start).take(6) {
        let y = s(310.0 + (at - start) as f32 * 82.0);
        let focused = at == ui.system.selected;
        list.bordered(
            x(64.0),
            y,
            s(1472.0),
            s(70.0),
            if focused {
                rgb(0x263e5d)
            } else {
                alpha(rgb(0x1b293b), 0.70)
            },
            if focused { WHITE } else { alpha(WHITE, 0.075) },
            if focused { s(2.0) } else { s(1.0) },
            s(7.0),
        );
        symbol(
            list,
            icons,
            glyph(ui.system.page),
            x(87.0),
            y + s(22.0),
            s(26.0),
            MUTED,
        );
        line(
            list,
            body,
            x(138.0),
            y + s(9.0),
            &row.label,
            s(1310.0),
            if row.enabled { WHITE } else { MUTED },
        );
        line(
            list,
            small,
            x(138.0),
            y + s(42.0),
            &row.detail,
            s(1310.0),
            MUTED,
        );
        if row.enabled {
            symbol(
                list,
                icons,
                icon::CHEVRON,
                x(1490.0),
                y + s(25.0),
                s(20.0),
                MUTED,
            );
        }
    }
    if rows.is_empty() && !ui.system.busy {
        symbol(
            list,
            icons,
            glyph(ui.system.page),
            x(756.0),
            s(430.0),
            s(48.0),
            MUTED,
        );
        list.text(body, x(640.0), s(507.0), "Nenhuma opção disponível", WHITE);
        list.text(
            small,
            x(612.0),
            s(552.0),
            "Atualize a lista ou escolha outra categoria.",
            MUTED,
        );
    }
    if rows.len() > 6 {
        let track = s(480.0);
        let thumb = (track * 6.0 / rows.len() as f32).max(s(24.0));
        let offset = (track - thumb) * start as f32 / (rows.len() - 6) as f32;
        list.rect(
            x(1548.0),
            s(310.0),
            s(3.0),
            track,
            alpha(WHITE, 0.1),
            s(1.5),
        );
        list.rect(x(1548.0), s(310.0) + offset, s(3.0), thumb, ACCENT, s(1.5));
    }
    list.rect(
        x(64.0),
        height - s(76.0),
        s(1472.0),
        s(1.0),
        alpha(WHITE, 0.10),
        0.0,
    );
    list.prompt(
        small,
        ui,
        x(66.0),
        height - s(53.0),
        "[A] Selecionar     [B] Voltar     [X] Atualizar     [DPAD] Navegar",
        WHITE,
    );
    list.prompt(
        small,
        ui,
        x(1255.0),
        height - s(53.0),
        "[LB] [RB] Trocar categoria",
        MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn categories_do_not_execute_and_actions_follow_vertical_layout() {
        let mut ui = UiState::default();
        assert_eq!(
            navigate(&mut ui, 0, 1, 0, 0, true, false, false, false),
            None
        );
        assert_eq!(ui.settings_section, 1);
        assert_eq!(ui.settings_focus, Focus::Actions);
        assert_eq!(
            navigate(&mut ui, 0, 1, 0, 0, true, false, false, false),
            Some(1)
        );
        assert_eq!(ui.settings_section, 1);
        assert_eq!(
            navigate(&mut ui, 0, 99, 0, 0, false, false, false, false),
            None
        );
        assert_eq!(ui.settings_action, 1);
        assert!(back(&mut ui));
        assert!(!back(&mut ui));
    }
    #[test]
    fn all_actions_are_reachable_and_focus_survives_category_changes() {
        let mut ui = UiState::default();
        for index in 0..Section::ALL.len() {
            assert_eq!(ui.settings_section, index);
            navigate(&mut ui, 0, 0, 0, 1, false, false, false, false);
            for at in 0..Section::ALL[index].actions() {
                if at > 0 {
                    navigate(&mut ui, 0, 1, 0, 0, false, false, false, false);
                }
                assert_eq!(
                    navigate(&mut ui, 0, 0, 0, 0, true, false, false, false),
                    Some(at)
                );
                assert!(!action(Section::ALL[index], at, &ui).label.is_empty());
            }
            navigate(&mut ui, 0, 0, 1, 0, false, false, false, false);
            assert_eq!(ui.settings_focus, Focus::Categories);
            navigate(&mut ui, 0, 1, 0, 0, false, false, false, false);
        }
        assert_eq!(ui.settings_section, Section::ALL.len() - 1);
        navigate(&mut ui, 0, 0, 0, 0, false, false, false, true);
        assert_eq!(ui.settings_section, 0);
        assert_eq!(ui.settings_action, 0);
    }

    #[test]
    fn native_atlas_icons_and_long_settings_content_fit_hd_through_4k() {
        use crate::layout::Quad;
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (3840.0, 2160.0)] {
            let (atlas, fonts) = crate::build_atlas(width).unwrap();
            let icon_font = atlas.font(fonts.system_icons);
            for ch in icon::GLYPHS {
                let g = icon_font.glyph(*ch);
                assert!(g.advance > 0.0, "Missing icon {ch:?}");
                let side = atlas.side as usize;
                let (x, y) = (
                    (g.u0 * side as f32).round() as usize,
                    (g.v0 * side as f32).round() as usize,
                );
                let lit = (y..y + g.h as usize).any(|row| {
                    atlas.coverage[row * side + x..row * side + x + g.w as usize]
                        .iter()
                        .any(|v| *v > 0)
                });
                assert!(lit, "Blank native icon {ch:?}");
            }
            let mut ui = UiState {
                controller_art: true,
                settings_focus: Focus::Actions,
                gamertag: Some("Perfil de teste com nome extremamente longo".repeat(5)),
                gamerscore: "999999999".into(),
                download_pasta: format!("D:\\{}", "Pasta longa dos jogos\\".repeat(35)),
                download_conta: "Mensagem de acesso com acentos e caminhos".repeat(30),
                download_status: "Mensagem de transferência".repeat(50),
                ..Default::default()
            };
            let mut slots = vec![Quad::default(); 4096];
            for index in 0..Section::ALL.len() {
                ui.settings_section = index;
                ui.settings_action = Section::ALL[index].actions() - 1;
                let mut list = QuadList::new(&mut slots);
                draw(&mut list, &atlas, &fonts, &ui, width, height);
                assert_eq!(list.dropped(), 0);
                for q in list.as_slice() {
                    let [x, y, w, h] = q.rect;
                    assert!(
                        x >= -0.1 && y >= -0.1 && x + w <= width + 0.1 && y + h <= height + 0.1,
                        "Settings {index} @ {width}: {:?}",
                        q.rect
                    );
                    assert!(
                        !matches!(q.params[2] as u32, 6 | 7 | 8),
                        "Old decorative texture in settings"
                    );
                }
            }
        }
    }
}
