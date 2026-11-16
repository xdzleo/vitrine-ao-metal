//! Full-screen, two-column settings for a television and a single controller.
//! Native atlas icons and retained GPU resources; layout performs no I/O.
use crate::{
    controller_glyphs::{Button, Preference},
    layout::{Fonts, QuadList, SettingsSection as Section, UiState},
    system_icons as icon,
    text::{Atlas, Font},
    glass,
    motion::{self, mix_color},
    theme::{alpha, Color},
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
        ui.source_remove_armed.clear();
        ui.seguranca_armada = None;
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
            ui.source_remove_armed.clear();
            ui.seguranca_armada = None;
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
    let section = Section::ALL[ui.settings_section];
    let count = action_count(section, ui);
    let before = ui.settings_action;
    ui.settings_action = ui
        .settings_action
        .saturating_add(down as usize)
        .saturating_sub(up as usize)
        .min(count - 1);
    // Andar desarma a remoção: o segundo X tem de cair na mesma fonte.
    if ui.settings_action != before {
        ui.source_remove_armed.clear();
        ui.seguranca_armada = None;
    }
    if accept {
        Some(ui.settings_action)
    } else if alternate && count > 1 && section != Section::Fontes {
        ui.settings_action = 1;
        Some(1)
    } else {
        None
    }
}

pub fn back(ui: &mut UiState) -> bool {
    // B primeiro cancela uma remoção armada; não sai da coluna por engano.
    if !ui.source_remove_armed.is_empty() || ui.seguranca_armada.is_some() {
        ui.source_remove_armed.clear();
        ui.seguranca_armada = None;
        return true;
    }
    if ui.settings_focus == Focus::Actions {
        ui.settings_focus = Focus::Categories;
        true
    } else {
        false
    }
}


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
        Section::Notificacoes => icon::HEART,
        Section::Controle => icon::GAME,
        Section::Aplicativos => icon::APPS,
        Section::Xbox => icon::ACCOUNT,
        Section::Celular => icon::PHONE,
        Section::Sistema => icon::SETTINGS,
        Section::Emulators => icon::LIBRARY,
        Section::Tela => icon::MONITOR,
        Section::Seguranca => icon::KEY,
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
            "Copie o endereço e aperte A: o campo abre preenchido. Ou digite com o controle.",
            icon::ADD,
            End::Arrow,
        ),
        (Section::Fontes, 1) => (
            "Atualizar fontes",
            "Busque os jogos mais recentes das suas listas.",
            icon::REFRESH,
            End::Arrow,
        ),
        (Section::Fontes, _) => (
            "Verificar fontes protegidas",
            "Abre no navegador as fontes com verificação anti-robô e importa o arquivo salvo.",
            icon::SEARCH,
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
        (Section::Som, 1) => (
            "Volume do console",
            "Ajuste o volume da saída de áudio atual.",
            icon::VOLUME,
            End::Arrow,
        ),
        (Section::Som, 3) => (
            "Animação de abertura",
            "O filamento do Tungsten acendendo ao abrir. Qualquer botão pula.",
            icon::SPEED,
            End::Toggle(ui.abertura),
        ),
        (Section::Som, _) => (
            "Animações sempre ligadas",
            "Movimento fluido no console mesmo com as animações do Windows desligadas.",
            icon::SPEED,
            End::Toggle(ui.animations_always),
        ),
        // Um aparelho por linha, depois dos símbolos e da opção de jogo sem foco.
        (Section::Controle, i) if i >= 4 => (
            "",
            "",
            match ui.aparelhos.get(i - 4).map(|a| a.tipo) {
                Some(crate::aparelhos::Tipo::Controle) => icon::GAME,
                Some(crate::aparelhos::Tipo::Mouse) => icon::APPS,
                _ => icon::KEY,
            },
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
        (Section::Controle, 3) => (
            "Jogo da TV sem foco",
            "Jogue na TV com o controle enquanto outra pessoa usa mouse e teclado no monitor.",
            icon::GAME,
            End::Toggle(ui.games_background),
        ),
        (Section::Controle, _) => (
            "PlayStation",
            "Exibir os símbolos coloridos dos botões PlayStation.",
            icon::GAME,
            End::Radio(ui.controller_icons == Preference::PlayStation),
        ),
        (Section::Aplicativos, 0) => (
            "Abrir último aplicativo",
            "Controle o launcher usando o assistente do Tungsten.",
            icon::PLAY,
            End::Arrow,
        ),
        (Section::Aplicativos, 3) => (
            "Conquistas também na Steam",
            "Conquista de repack ou do Xbox é desbloqueada no mesmo jogo da sua conta Steam.",
            icon::GAME,
            End::Toggle(ui.steam_bridge),
        ),
        (Section::Aplicativos, 2) => (
            "Overlay da Steam desligado",
            "Sem Shift+Tab nem avisos da Steam no jogo. Fecha e reabre a Steam para aplicar.",
            icon::GAME,
            End::Toggle(ui.steam_overlay_off),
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
        (Section::Xbox, 2) => (
            if ui.loja_ocupada { "Conta Microsoft…" } else if ui.loja_conta.is_empty() { "Entrar com a conta Microsoft" } else { "Atualizar meus jogos de PC" },
            if ui.loja_conta.is_empty() { "Baixa seus jogos e o Game Pass direto, sem Microsoft Store nem app Xbox." } else { "Conta conectada: seus jogos e o Game Pass aparecem na aba Xbox." },
            icon::SHOP,
            End::Arrow,
        ),
        (Section::Xbox, 4) => (
            "Adicionar conta Xbox",
            "Vale para o perfil (saves, conquistas, amigos) e para a loja: os jogos de PC e o Game Pass de todas entram juntos.",
            icon::ACCOUNT,
            End::Arrow,
        ),
        (Section::Xbox, 5) => (
            "Baixar todos os saves",
            "Copia o save da nuvem de todos os jogos da conta para a pasta Saves da nuvem Xbox, em Documentos.",
            icon::DOWNLOAD,
            End::Arrow,
        ),
        (Section::Xbox, i) if i >= XBOX_ACTIONS => (
            "",
            "",
            if matches!(linha_conta(ui, i), Some(LinhaConta::Loja(_))) { icon::SHOP } else { icon::ACCOUNT },
            End::Arrow,
        ),
        (Section::Xbox, 3) => (
            if ui.steam_ocupada { "Conta Steam…" } else if ui.steam_conta.is_empty() { "Entrar com a Steam" } else { "Atualizar meus jogos da Steam" },
            if ui.steam_conta.is_empty() { "Seus jogos comprados e os da família na aba Steam; a Steam baixa e instala." } else { "Conta Steam conectada: seus jogos aparecem na aba Steam." },
            icon::SHOP,
            End::Arrow,
        ),
        (Section::Xbox, _) => (
            "Conectar novamente",
            "Renove o acesso usando sua conta Xbox.",
            icon::REFRESH,
            End::Arrow,
        ),
        (Section::Celular, _) => (
            "Acessar pelo celular",
            "No mesmo Wi-Fi, abra o endereço no navegador do celular e digite o código.",
            icon::PHONE,
            End::Toggle(ui.celular_ligado),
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
        (Section::Sistema, 3) => (
            "Iniciar com o Windows",
            "Abre escondida no login e espera: o botão Xbox/PS traz a Tungsten em tela cheia.",
            icon::POWER,
            End::Toggle(ui.inicia_com_windows),
        ),
        (Section::Sistema, _) => (
            "Encerrar Tungsten",
            "Sair do console e voltar ao Windows. Requer confirmação.",
            icon::POWER,
            End::Exit,
        ),
        (Section::Notificacoes, i) if i < crate::toast_estilos::Estilo::TODOS.len() => {
            let e = crate::toast_estilos::Estilo::TODOS[i];
            (e.nome(), e.frase(), if e.rune() { icon::SPEED } else { icon::HEART }, End::Radio(ui.notificacao == e))
        }
        (Section::Notificacoes, _) => (
            "Testar notificação",
            "Mostra agora uma conquista de exemplo no canto da tela, no estilo escolhido.",
            icon::PLAY,
            End::Arrow,
        ),
        (Section::Emulators, _) => (
            "Configurar Clássicos",
            "Escolha emuladores e pastas de jogos pelo controle.",
            icon::LIBRARY,
            End::Arrow,
        ),
        // Inclui saídas conectadas que o Windows desativou em "Somente 1".
        (Section::Tela, i) if i < screen_choices(ui).len() => (
            "",
            "",
            icon::MONITOR,
            End::Radio(crate::monitors::index_of(screen_choices(ui), &ui.monitor_id) == Some(i)),
        ),
        (Section::Tela, i) if i == screen_choices(ui).len() => (
            "Jogos sempre nesta tela",
            "Ela vira a tela principal do Windows, e janelas de jogo abertas em outra tela vêm para cá.",
            icon::GAME,
            End::Toggle(ui.games_follow),
        ),
        (Section::Seguranca, i) => {
            let s = &ui.seguranca;
            let armada = ui.seguranca_armada == Some(i);
            match i {
                0 => (
                    "Segurança baseada em virtualização (VBS)",
                    match s.vbs {
                        _ if armada && s.vbs == Some(false) => "Aperte A de novo para religar · o Windows pede permissão e vale ao reiniciar",
                        _ if armada => "Aperte A de novo para desligar · WSL2, Docker e máquinas do Hyper-V param até religar",
                        None if !s.lido => "Lendo…",
                        None => "Não deu para ler o estado",
                        Some(true) => "Ligada. Cracks de hypervisor precisam dela desligada",
                        Some(false) => "Desligada. O hypervisor do Windows não está rodando",
                    },
                    icon::KEY,
                    End::Toggle(s.vbs.unwrap_or(false)),
                ),
                1 => (
                    "Exigir assinatura de drivers",
                    match s.assinatura {
                        _ if armada && s.assinatura == Some(false) => "Aperte A de novo para sair do modo de teste · vale ao reiniciar",
                        _ if armada => "Aperte A de novo para ligar o modo de teste · drivers sem assinatura passam a carregar",
                        None => "Não deu para ler o estado",
                        Some(true) if s.secure_boot == Some(true) => "Exigida. Para liberar, desligue o Secure Boot antes (o Windows bloqueia com ele ligado)",
                        Some(true) => "Exigida. Desligar liga o modo de teste do Windows",
                        Some(false) => "Modo de teste ligado: drivers sem assinatura carregam",
                    },
                    icon::KEY,
                    End::Toggle(s.assinatura.unwrap_or(false)),
                ),
                2 => (
                    "Secure Boot",
                    match s.secure_boot {
                        _ if armada => "Aperte A de novo para reiniciar agora na configuração da placa-mãe",
                        None => "Não deu para ler: o PC pode estar em modo BIOS antigo (sem UEFI)",
                        Some(true) => "Ligado. Só muda na placa-mãe: A reinicia direto na configuração dela",
                        Some(false) => "Desligado. Para religar, A reinicia direto na configuração da placa-mãe",
                    },
                    icon::KEY,
                    End::Toggle(s.secure_boot.unwrap_or(false)),
                ),
                3 => (
                    "Preparar para cracks de hypervisor",
                    if s.crack.is_empty() {
                        "Nenhum jogo com crack de hypervisor (VBS.cmd e o carregador Artifact) nas pastas de jogos"
                    } else if armada && s.crack_preparado {
                        "Aperte A de novo para desfazer tudo o que o script do jogo mudou · vale ao reiniciar"
                    } else if armada {
                        "Aperte A de novo: o Windows pede permissão, o VBS.cmd do jogo roda sozinho e depois é reiniciar"
                    } else if s.crack_preparado {
                        "Preparado pelo VBS.cmd do jogo. A desfaz tudo o que ele mudou (Revert Changes)"
                    } else {
                        "Roda o VBS.cmd do jogo sem perguntas: desliga VBS, hypervisor, KVA Shadow e o que mais ele pede"
                    },
                    icon::GAME,
                    End::Toggle(s.crack_preparado),
                ),
                _ => (
                    "Reiniciar o PC",
                    if armada {
                        "Aperte A de novo para reiniciar agora · salve o que estiver aberto"
                    } else if s.reiniciar {
                        "Há mudança esperando: ela só vale depois de reiniciar"
                    } else {
                        "As mudanças acima valem depois de reiniciar"
                    },
                    icon::POWER,
                    End::Arrow,
                ),
            }
        }
        (Section::Tela, _) => (
            "Jogos sempre em tela cheia",
            "Na resolução da tela e sem cortes da escala do Windows; jogo aberto em janela ocupa o monitor inteiro.",
            icon::MONITOR,
            End::Toggle(ui.fullscreen_always),
        ),
    };
    Action {
        label,
        detail,
        glyph,
        end,
    }
}

/// 0..1 do alternador ou da escolha única desta opção; 0 para as demais.
/// É o alvo do pino animado: o movimento lê daqui, o desenho também.
pub fn switch_state(ui: &UiState, section: usize, index: usize) -> f32 {
    let section = Section::ALL[section.min(Section::ALL.len() - 1)];
    if index >= action_count(section, ui) {
        return 0.0;
    }
    match action(section, index, ui).end {
        End::Toggle(true) | End::Radio(true) => 1.0,
        _ => 0.0,
    }
}

/// O passo entre as categorias do trilho. 64 cabia nove; com a décima (Tela)
/// a última saía do painel de 604 px.
// 13 categorias cabem no painel de 630: 13 × 46 = 598.
const RAIL_PITCH: f32 = 46.0;

/// Quantas linhas de opção cabem sem rolar.
pub const VISIBLE_ROWS: usize = 4;
/// As ações fixas de Fontes; as fontes salvas vêm depois delas.
pub const FONTES_ACTIONS: usize = 3;

/// Quantas linhas a categoria tem. Fontes cresce com a lista salva.
/// As linhas fixas da seção Xbox; depois delas, uma por conta da loja e uma por conta Xbox.
pub const XBOX_ACTIONS: usize = 6;
/// A linha do "baixar todos os saves" na seção Xbox.
pub const XBOX_SAVES_TODOS: usize = 5;

/// O que é a linha `i` da seção Xbox, além das fixas.
pub enum LinhaConta<'a> {
    Loja(&'a str),
    Xbox(&'a str),
}

pub fn linha_conta(ui: &UiState, i: usize) -> Option<LinhaConta<'_>> {
    let k = i.checked_sub(XBOX_ACTIONS)?;
    if let Some(c) = ui.loja_contas.get(k) { return Some(LinhaConta::Loja(c)); }
    ui.xbox_contas.get(k - ui.loja_contas.len()).map(|c| LinhaConta::Xbox(c))
}

pub fn screen_choices(ui: &UiState) -> &[crate::monitors::Monitor] {
    if ui.monitor_choices.is_empty() { &ui.monitors } else { &ui.monitor_choices }
}

pub fn action_count(section: Section, ui: &UiState) -> usize {
    match section {
        Section::Fontes => FONTES_ACTIONS + ui.sources.len(),
        Section::Xbox => XBOX_ACTIONS + ui.loja_contas.len() + ui.xbox_contas.len(),
        Section::Tela => screen_choices(ui).len() + 2,
        Section::Controle => section.actions() + ui.aparelhos.len(),
        _ => section.actions(),
    }
}

/// A primeira linha visível para manter `action` na janela.
pub fn scroll_start(action: usize, count: usize) -> usize {
    action
        .saturating_sub(VISIBLE_ROWS - 1)
        .min(count.saturating_sub(VISIBLE_ROWS))
}

/// Uma fonte salva: nome, jogos, última atualização ou o problema — e o
/// aviso de remoção armada, que espera o segundo aperto de X.
#[allow(clippy::too_many_arguments)]
fn source_row(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    index: usize,
    x0: f32,
    y: f32,
    e: f32,
    color: Color,
    scale: f32,
) {
    let s = |v: f32| v * scale;
    let Some(row) = ui.sources.get(index) else { return };
    let icons = atlas.font(fonts.system_icons);
    let bold = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let armed = !ui.source_remove_armed.is_empty() && ui.source_remove_armed == row.url;
    let short;
    let name = if row.name.is_empty() {
        short = crate::sources::short_name(&row.url);
        short.as_str()
    } else {
        row.name.as_str()
    };
    let mut detail = Label::new();
    let (text, tone) = if armed {
        ("Aperte X de novo para remover esta fonte · B cancela", glass::DANGER)
    } else if row.protected {
        let _ = if row.cached {
            write!(detail, "{} jogos · protegida pelo Cloudflare: use Verificar fontes protegidas", row.titles)
        } else {
            write!(detail, "Protegida pelo Cloudflare: use Verificar fontes protegidas")
        };
        (detail.text(), mix_color(color, glass::WHITE, 0.45))
    } else if row.problem == crate::sources::AVISO_COPIA {
        // A fonte funciona: os jogos vieram da cópia. É aviso, não falha.
        let _ = write!(detail, "{} jogos · cópia pública do GitHub, pode estar desatualizada", row.titles);
        (detail.text(), mix_color(color, glass::WHITE, 0.45))
    } else if !row.problem.is_empty() {
        let _ = write!(detail, "Falhou: {}", row.problem);
        (detail.text(), glass::DANGER)
    } else if row.cached {
        let _ = if row.updated.is_empty() {
            write!(detail, "{} jogos", row.titles)
        } else {
            write!(detail, "{} jogos · atualizada {}", row.titles, row.updated)
        };
        (detail.text(), glass::SOFT)
    } else {
        ("Ainda não baixada: use Atualizar fontes", glass::SOFT)
    };
    let glyph = if armed { icon::CLOSE } else { icon::LINK };
    let ink = if armed { glass::DANGER } else { glass::TEXT };
    symbol(list, icons, glyph, x0 + s(4.0) * e, y + s(25.0), s(30.0), mix_color(glass::SOFT, ink, e));
    line(list, bold, x0 + s(56.0) + s(4.0) * e, y + s(12.0), name, s(800.0), ink);
    line(list, small, x0 + s(56.0) + s(4.0) * e, y + s(46.0), text, s(880.0), tone);
    symbol(
        list,
        icons,
        icon::CHEVRON,
        x0 + s(1002.0) + s(6.0) * e,
        y + s(30.0),
        s(20.0),
        alpha(glass::TEXT, motion::mix(0.45, 1.0, e)),
    );
}

/// A cor da categoria sob um foco fracionário: no meio do deslize, a mistura
/// das duas vizinhas. A luz do fundo atravessa junto com a lente, sem estado.
fn tint_at(position: f32, palette: impl Fn(usize) -> Color) -> Color {
    let base = position.max(0.0).floor();
    mix_color(palette(base as usize), palette(base as usize + 1), position - base)
}

/// Native-resolution geometry anchored to a 1600×900 TV safe area. On wider
/// displays only the margins grow; on 16:10 displays the columns remain aligned.
///
/// Tudo é desenhado no lugar FINAL; o movimento entra depois, empurrando
/// blocos inteiros (`shift_fade`). A entrada nunca espera por ele.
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
    let index = ui.settings_section.min(Section::ALL.len() - 1);
    let section = Section::ALL[index];
    let in_actions = ui.settings_focus == Focus::Actions;
    let m = &ui.motion;
    let column = m.column.get(if in_actions { 1.0 } else { 0.0 });
    let rail_at = m.section.get(index as f32);
    let color = tint_at(rail_at, glass::tint);
    let bright = mix_color(color, glass::WHITE, 0.45);
    // Bloco k do conteúdo: progresso da entrada e deslocamento no sentido da troca.
    let enter = |k: usize| m.section_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(30.0) * m.section_dir;

    glass::backdrop(list, width, height, color, rail_at / (Section::ALL.len() - 1) as f32);

    /* ---------------- cabeçalho ---------------- */
    list.text(title, x(64.0), s(46.0), "Configurações", glass::TEXT);
    let crumb = list.tracked_text(label, x(66.0), s(108.0), "CONSOLE", glass::FAINT, s(1.4));
    symbol(list, icons, icon::CHEVRON, x(74.0) + crumb, s(108.0) + (label.line_height - s(13.0)) * 0.5, s(13.0), glass::FAINT);
    list.text(label, x(98.0) + crumb, s(108.0), section.title(), bright);

    // Perfil e relógio numa cápsula: informação, não mais uma barra a navegar.
    glass::panel(list, x(1168.0), s(46.0), s(368.0), s(68.0), s(34.0), scale);
    if ui.avatar >= 0 {
        list.icon(x(1178.0), s(54.0), s(52.0), s(52.0), ui.avatar as u32, s(26.0));
    } else {
        glass::orb(list, x(1178.0), s(54.0), s(52.0), color, scale);
        symbol(list, icons, icon::ACCOUNT, x(1190.0), s(66.0), s(28.0), glass::TEXT);
    }
    let has_score = !ui.gamerscore.is_empty();
    line(
        list,
        body,
        x(1242.0),
        if has_score { s(54.0) } else { s(80.0) - body.line_height * 0.5 },
        ui.gamertag.as_deref().unwrap_or("Perfil local"),
        s(170.0),
        glass::TEXT,
    );
    if has_score {
        let mut score = Label::new();
        let _ = write!(score, "{} G", ui.gamerscore);
        line(list, label, x(1242.0), s(86.0), score.text(), s(170.0), glass::SOFT);
    }
    list.rect(x(1426.0), s(62.0), s(1.0), s(36.0), alpha(glass::WHITE, 0.16), 0.0);
    list.text_centered_y(body, x(1444.0), s(46.0), s(68.0), &ui.console_clock, glass::TEXT);

    /* ---------------- trilho de categorias ---------------- */
    glass::panel(list, x(48.0), s(164.0), s(348.0), s(630.0), s(32.0), scale);
    // A lente desliza; acesa quando o trilho tem o foco, discreta quando não.
    glass::lens(
        list,
        x(60.0),
        s(176.0 + rail_at * RAIL_PITCH),
        s(324.0),
        s(RAIL_PITCH),
        s(RAIL_PITCH * 0.5),
        motion::mix(1.0, 0.40, column),
        color,
        scale,
    );
    for (i, item) in Section::ALL.iter().enumerate() {
        let y = s(176.0 + i as f32 * RAIL_PITCH);
        // Para o mouse: a categoria recebe o foco, e o clique entra nas opções dela.
        list.alvo_foco(x(60.0), y, s(324.0), s(RAIL_PITCH), i == index && !in_actions,
            |ui, i| { if ui.settings_section != i { ui.settings_action = 0; } ui.settings_section = i; ui.settings_focus = Focus::Categories; }, i);
        let e = m.rail[i].get(if i == index { 1.0 } else { 0.0 });
        let ink = mix_color(glass::SOFT, glass::TEXT, e);
        symbol(
            list,
            icons,
            section_icon(*item),
            x(82.0) + s(4.0) * e,
            y + s((RAIL_PITCH - 28.0) * 0.5),
            s(28.0),
            mix_color(glass::FAINT, mix_color(glass::TEXT, glass::tint(i), 0.30), e),
        );
        list.text_centered_y(body, x(128.0) + s(4.0) * e, y, s(RAIL_PITCH), item.title(), ink);
        let chevron = e * (1.0 - column);
        if chevron > 0.01 {
            symbol(list, icons, icon::CHEVRON, x(344.0) + s(6.0) * (1.0 - chevron), y + s((RAIL_PITCH - 18.0) * 0.5), s(18.0), alpha(glass::TEXT, chevron));
        }
    }

    /* ---------------- bloco 0: título da categoria ---------------- */
    let at = list.mark();
    list.text(heading, x(432.0), s(170.0), section.title(), glass::TEXT);
    let description = match section {
        Section::Fontes => "Explore catálogos e encontre seu próximo jogo.",
        Section::Debrid => "Conecte sua conta para baixar por links diretos.",
        Section::Downloads => "Organize os arquivos que chegam ao seu console.",
        Section::Som => "Uma experiência que também se sente no som.",
        Section::Notificacoes => "Escolha como a conquista aparece por cima do jogo.",
        Section::Controle => "Atalhos familiares, qualquer que seja seu controle.",
        Section::Aplicativos => "Do launcher ao jogo, sem sair do sofá.",
        Section::Xbox => "Seu perfil e suas conquistas, conectados ao console.",
        Section::Celular => "A biblioteca, os downloads e o PC na palma da mão, pela rede de casa.",
        Section::Sistema => "Tudo pronto para a próxima sessão de jogo.",
        Section::Emulators => "Seus jogos instalados de outras gerações, em um só lugar.",
        Section::Tela => "Uma tela para o console e os jogos; a outra fica livre.",
        Section::Seguranca => "As proteções do Windows que cracks de hypervisor pedem desligadas.",
    };
    line(list, body, x(432.0), s(216.0), description, s(1100.0), glass::SOFT);
    let p = enter(0);
    list.shift_fade(at, 0.0, lift(p), p);

    /* ---------------- bloco 1: cartão de estado ---------------- */
    let mut value = Label::new();
    let mut meta = Label::new();
    let (eyebrow, status, detail) = match section {
        Section::Fontes => {
            let _ = write!(value, "{} fontes adicionadas", ui.sources.len());
            if ui.sources_protected > 0 {
                let _ = write!(
                    meta,
                    "{} fonte(s) pedem verificação no navegador: use Verificar fontes protegidas",
                    ui.sources_protected
                );
            } else {
                let _ = write!(
                    meta,
                    "{} jogos disponíveis nos catálogos",
                    ui.sources.iter().map(|v| v.titles).sum::<usize>()
                );
            }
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
        Section::Notificacoes => (
            "NOTIFICAÇÃO DE CONQUISTA",
            ui.notificacao.nome(),
            ui.notificacao.frase(),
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
        Section::Celular => (
            "NO CELULAR",
            match (ui.celular_ligado, ui.celular_endereco.is_empty()) {
                (false, _) => "Desligado",
                (true, true) => "Não abriu",
                (true, false) => ui.celular_endereco.as_str(),
            },
            if !ui.celular_ligado {
                "Ligue para abrir a biblioteca e os downloads no celular."
            } else if ui.celular_endereco.is_empty() {
                "A porta 8370 está ocupada por outro programa. Desligue e ligue para tentar de novo."
            } else {
                let _ = write!(meta, "Código {} · o celular precisa estar no mesmo Wi-Fi do PC", ui.celular_codigo);
                meta.text()
            },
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
        Section::Tela => match crate::monitors::index_of(&ui.monitors, &ui.monitor_id).map(|i| &ui.monitors[i]) {
            Some(screen) => {
                let _ = write!(
                    meta,
                    "{} × {} · {} Hz{}{}",
                    screen.width(),
                    screen.height(),
                    screen.hz,
                    if screen.primary { " · principal do Windows" } else { "" },
                    if ui.games_follow { " · jogos sempre aqui" } else { "" }
                );
                ("TELA DO CONSOLE", screen.name.as_str(), meta.text())
            }
            None => ("TELA DO CONSOLE", "Nenhum monitor encontrado", "Ligue um monitor para escolher a tela do console."),
        },
        Section::Seguranca => {
            let s = &ui.seguranca;
            let n = s.desligadas();
            if n > 0 {
                let _ = write!(value, "{n} de 3 proteções desligadas");
            }
            (
                "SEGURANÇA DO WINDOWS",
                if !s.lido {
                    "Lendo o estado…"
                } else if s.reiniciar {
                    "Reinicie para aplicar"
                } else if n == 0 {
                    "Todas as proteções ligadas"
                } else {
                    value.text()
                },
                if s.ocupado {
                    "Confirme no aviso do Windows."
                } else {
                    "Cada mudança pede A duas vezes e a permissão do Windows. Desligadas, o PC fica mais exposto a malware."
                },
            )
        }
    };
    let at = list.mark();
    // A luz da categoria fica ATRÁS da lâmina: é ela que faz o vidro parecer vidro.
    list.glow(x(540.0), s(346.0), s(360.0), s(150.0), alpha(color, 0.42));
    glass::panel(list, x(428.0), s(270.0), s(1108.0), s(152.0), s(32.0), scale);
    if section == Section::Xbox && ui.avatar >= 0 {
        list.icon(x(458.0), s(308.0), s(76.0), s(76.0), ui.avatar as u32, s(38.0));
    } else {
        glass::orb(list, x(458.0), s(308.0), s(76.0), color, scale);
        symbol(list, icons, section_icon(section), x(478.0), s(328.0), s(36.0), glass::TEXT);
    }
    list.tracked_text(label, x(562.0), s(294.0), eyebrow, bright, s(1.4));
    line(list, heading, x(562.0), s(322.0), status, s(950.0), glass::TEXT);
    line(list, label, x(562.0), s(374.0), detail, s(950.0), glass::SOFT);
    let p = enter(1);
    list.shift_fade(at, 0.0, lift(p), p);

    /* ---------------- blocos 2..: opções ---------------- */
    /* Em Fontes, depois das três ações vêm as fontes salvas, uma por linha,
     * como a lista do Hydra. Passando de quatro linhas, a janela rola de
     * verdade: começo fracionário durante o deslize, recortado na faixa. */
    let count = action_count(section, ui);
    let scroll = m.action_scroll.get(scroll_start(ui.settings_action, count) as f32);
    let row_y = |i: f32| s(446.0 + (i - scroll) * 92.0);
    let first = (scroll.floor() as usize).saturating_sub(1);
    let last = (scroll.ceil() as usize + VISIBLE_ROWS + 1).min(count);
    let enter_row = |i: usize| enter(2 + i.saturating_sub(first));
    let action_at = m.action.get(ui.settings_action as f32);
    let press = if in_actions {
        motion::bump(m.press.linear(0.0, motion::PRESS))
    } else {
        0.0
    };
    list.set_clip_band(s(440.0), s(446.0 + VISIBLE_ROWS as f32 * 92.0 - 6.0));
    list.clipped(|list| {
        for i in first..last {
            let at = list.mark();
            glass::panel(list, x(428.0), row_y(i as f32), s(1108.0), s(80.0), s(40.0), scale);
            let p = enter_row(i);
            list.shift_fade(at, 0.0, lift(p), p);
        }
        // A lente das opções: desliza entre as linhas e afunda ao confirmar.
        let near = (action_at.round().max(0.0) as usize).min(count - 1);
        let inset = s(6.0) * press;
        let at = list.mark();
        glass::lens(
            list,
            x(428.0) + inset,
            row_y(action_at) + inset,
            s(1108.0) - inset * 2.0,
            s(80.0) - inset * 2.0,
            s(40.0),
            column,
            color,
            scale,
        );
        let p = enter_row(near);
        list.shift_fade(at, 0.0, lift(p), p);
        for i in first..last {
            let y = row_y(i as f32);
            // A lista rola: só o clique leva o foco para a opção.
            list.alvo_clique(x(428.0), y, s(1108.0), s(80.0), in_actions && i == ui.settings_action,
                |ui, i| { ui.settings_focus = Focus::Actions; ui.settings_action = i; }, i);
            let e = if in_actions { (1.0 - (i as f32 - action_at).abs()).clamp(0.0, 1.0) } else { 0.0 };
            let at = list.mark();
            if section == Section::Fontes && i >= FONTES_ACTIONS {
                source_row(list, atlas, fonts, ui, i - FONTES_ACTIONS, x(462.0), y, e, color, scale);
            } else {
                let row = action(section, i, ui);
                // Monitores: o nome e o modo são de agora, não texto fixo.
                let mut screen_detail = Label::new();
                let mut aparelho_titulo = Label::new();
                let (title, detail) = match (section, screen_choices(ui).get(i)) {
                    (Section::Controle, _) if i >= 4 && i - 4 < ui.aparelhos.len() => {
                        let a = &ui.aparelhos[i - 4];
                        let _ = write!(aparelho_titulo, "{} · {}", a.tipo.nome(), a.nome);
                        let console = crate::monitors::index_of(&ui.monitors, &ui.monitor_id).map(|k| ui.monitors[k].id.clone()).unwrap_or_default();
                        match ui.aparelho_escolhas.tela_de(a, &ui.monitors, &ui.monitor_id) {
                            _ if ui.monitors.len() < 2 => { let _ = write!(screen_detail, "Ligue uma segunda tela para separar os aparelhos"); }
                            Some(m) if m.id == console && a.tipo != crate::aparelhos::Tipo::Controle && !crate::interception::pronto() => {
                                let _ = write!(screen_detail, "Na tela do console ({}) · precisa do driver de teclado e mouse", m.name);
                            }
                            Some(m) if m.id == console => { let _ = write!(screen_detail, "Na tela do console ({}) · aperte para trocar", m.name); }
                            Some(m) => { let _ = write!(screen_detail, "Na tela {} (Windows) · aperte para trocar", m.name); }
                            None => {}
                        }
                        (aparelho_titulo.text(), screen_detail.text())
                    }
                    (Section::Tela, Some(screen)) => {
                        if screen.width() == 0 || screen.height() == 0 {
                            let _ = write!(screen_detail, "Conectada, mas desativada no Windows · aperte para ativar e usar no console");
                        } else {
                        let _ = write!(
                            screen_detail,
                            "{} × {} · {} Hz{}",
                            screen.width(),
                            screen.height(),
                            screen.hz,
                            if screen.primary { " · principal do Windows" } else { "" }
                        );
                        }
                        (screen.name.as_str(), screen_detail.text())
                    }
                    // As contas guardadas: o e-mail e o que apertar faz.
                    (Section::Xbox, _) if i == XBOX_SAVES_TODOS && ui.saves_lote.is_some() => {
                        let l = ui.saves_lote.as_ref().unwrap();
                        if !l.erro.is_empty() {
                            let _ = write!(aparelho_titulo, "Baixar todos os saves");
                            let _ = write!(screen_detail, "Não começou: {}", l.erro);
                        } else if l.terminou {
                            let _ = write!(aparelho_titulo, "Saves baixados: {} jogos", l.com_save);
                            let _ = write!(screen_detail, "{} vazios · {} sem versão de PC · {} falharam · aperte para tentar o que faltou", l.vazios, l.pulados, l.falhas);
                        } else if l.total == 0 {
                            let _ = write!(aparelho_titulo, "Baixando saves…");
                            let _ = write!(screen_detail, "Lendo a lista de jogos da conta");
                        } else {
                            let _ = write!(aparelho_titulo, "Baixando saves… {} de {} · faltam {}", l.feitos, l.total, l.total - l.feitos.min(l.total));
                            let mut atual: String = l.atual.chars().take(48).collect();
                            if atual.len() < l.atual.len() { atual.push('…'); }
                            let _ = write!(screen_detail, "{} com save · {} falharam · {}", l.com_save, l.falhas, atual);
                        }
                        (aparelho_titulo.text(), screen_detail.text())
                    }
                    (Section::Xbox, _) if i >= XBOX_ACTIONS => match linha_conta(ui, i) {
                        Some(LinhaConta::Loja(c)) => (c, if ui.loja_remover == c {
                            "Aperte de novo para remover esta conta da loja · os jogos dela saem da biblioteca"
                        } else {
                            "Conta da loja · aperte para remover"
                        }),
                        Some(LinhaConta::Xbox(c)) => (c, if ui.xbox_conta_ativa == c {
                            "Conta Xbox ativa · saves, conquistas e amigos"
                        } else {
                            "Conta Xbox guardada · aperte para usar esta"
                        }),
                        None => (row.label, row.detail),
                    },
                    _ => (row.label, row.detail),
                };
                let exit = matches!(row.end, End::Exit);
                let ink = if exit { glass::DANGER } else { glass::TEXT };
                symbol(
                    list,
                    icons,
                    row.glyph,
                    x(462.0) + s(4.0) * e,
                    y + s(25.0),
                    s(30.0),
                    mix_color(glass::SOFT, ink, e),
                );
                // Com a barrinha à direita, o texto para antes dela.
                let largura = if section == Section::Xbox && i == XBOX_SAVES_TODOS && ui.saves_lote.is_some() { s(620.0) } else { s(800.0) };
                line(list, bold, x(518.0) + s(4.0) * e, y + s(12.0), title, largura, ink);
                line(list, label, x(518.0) + s(4.0) * e, y + s(46.0), detail, largura, glass::SOFT);
                // A barrinha do "baixar todos": quanto já foi, à direita da linha.
                if section == Section::Xbox && i == XBOX_SAVES_TODOS {
                    if let Some(l) = ui.saves_lote.as_ref().filter(|l| l.erro.is_empty()) {
                        let feito = if l.terminou { 1.0 } else if l.total == 0 { 0.0 } else { l.feitos as f32 / l.total as f32 };
                        let (bx, by, bw, bh) = (x(1150.0), y + s(36.0), s(280.0), s(8.0));
                        list.rect(bx, by, bw, bh, alpha(glass::WHITE, 0.14), bh * 0.5);
                        if feito > 0.0 {
                            list.rect(bx, by, (bw * feito).max(bh), bh, mix_color(color, glass::WHITE, 0.25), bh * 0.5);
                        }
                    }
                }
                let ex = x(1460.0);
                let switch = |on: bool| m.switches.get(i).map_or(if on { 1.0 } else { 0.0 }, |f| f.get(if on { 1.0 } else { 0.0 }));
                match row.end {
                    End::Toggle(on) => {
                        glass::switch(list, ex - s(16.0), y + s(24.0), switch(on), color, scale);
                    }
                    End::Radio(on) => {
                        let v = switch(on);
                        list.bordered(
                            ex + s(2.0),
                            y + s(26.0),
                            s(28.0),
                            s(28.0),
                            alpha(color, 0.92 * v),
                            mix_color(glass::SOFT, color, v),
                            s(1.6),
                            s(14.0),
                        );
                        if v > 0.01 {
                            symbol(list, icons, icon::CHECK, ex + s(7.0), y + s(31.0), s(18.0), alpha(glass::INK, v));
                        }
                    }
                    _ => symbol(
                        list,
                        icons,
                        icon::CHEVRON,
                        ex + s(4.0) + s(6.0) * e,
                        y + s(30.0),
                        s(20.0),
                        alpha(glass::TEXT, motion::mix(0.45, 1.0, e)),
                    ),
                }
            }
            let p = enter_row(i);
            list.shift_fade(at, 0.0, lift(p), p);
        }
    });
    if count > VISIBLE_ROWS {
        let track = s(VISIBLE_ROWS as f32 * 92.0 - 12.0);
        let thumb = (track * VISIBLE_ROWS as f32 / count as f32).max(s(24.0));
        let offset = (track - thumb) * (scroll / (count - VISIBLE_ROWS) as f32).clamp(0.0, 1.0);
        list.rect(x(1550.0), s(446.0), s(4.0), track, alpha(glass::WHITE, 0.10), s(2.0));
        list.rect(x(1550.0), s(446.0) + offset, s(4.0), thumb, mix_color(color, glass::WHITE, 0.4), s(2.0));
    }

    // Account expiry is unknown for memory-scan login; never invent a countdown.
    let at = list.mark();
    let message_y = s(446.0 + count.min(VISIBLE_ROWS) as f32 * 92.0 + 8.0);
    if section == Section::Xbox {
        line(
            list,
            label,
            x(446.0),
            message_y,
            "Validade do token: não informada pelo login atual.",
            s(1080.0),
            glass::FAINT,
        );
        let checked = if ui.xbox_session.validated_at.is_empty() {
            "Última validação: ainda não realizada"
        } else {
            let _ = write!(meta, "Última validação: {}", ui.xbox_session.validated_at);
            meta.text()
        };
        line(list, label, x(446.0), message_y + s(29.0), checked, s(1080.0), glass::FAINT);
    } else if section == Section::Controle {
        list.prompt(
            label,
            ui,
            x(446.0),
            message_y,
            "[A] Selecionar     [B] Voltar     [X] Alternativa     [Y] Buscar",
            glass::FAINT,
        );
    }
    // Depois da última linha VISÍVEL: contar as de fora da tela atrasava o rodapé
    // (Notificações tem mais estilos do que cabem e assentava em 800 ms).
    let p = enter(2 + count.min(VISIBLE_ROWS));
    list.shift_fade(at, 0.0, lift(p), p);

    let status = match section {
        Section::Fontes => ui.catalogue_status.as_str(),
        Section::Debrid | Section::Downloads => ui.download_status.as_str(),
        Section::Xbox => ui.status.as_str(),
        Section::Sistema | Section::Som | Section::Tela | Section::Celular => ui.catalogue_status.as_str(),
        Section::Seguranca => ui.seguranca.mensagem.as_str(),
        _ => "",
    };
    if !status.is_empty() {
        // No cabeçalho, ao lado do título: a lista de Fontes rola até o pé da tela.
        line(list, label, x(452.0), s(68.0), status, s(690.0), bright);
    }

    /* ---------------- legendas ---------------- */
    let bar_y = height - s(80.0);
    glass::footer(list, x(48.0), bar_y, s(1488.0), s(54.0), scale);
    let text_y = bar_y + (s(54.0) - label.line_height) * 0.5;
    // A legenda vira junto com a coluna: some no meio, volta com o texto novo.
    let flip = (column * 2.0 - 1.0).abs();
    list.prompt(
        label,
        ui,
        x(76.0),
        text_y,
        if column > 0.5 && section == Section::Fontes && ui.settings_action >= FONTES_ACTIONS {
            "[A] Atualizar fonte     [X] Remover     [B] Categorias     [DPAD] Navegar"
        } else if column > 0.5 {
            "[A] Selecionar     [B] Categorias     [DPAD] Navegar"
        } else {
            "[A] Abrir categoria     [B] Voltar     [DPAD] Navegar"
        },
        alpha(glass::TEXT, flip),
    );
    list.prompt(label, ui, x(1262.0), text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
}

/// As páginas nativas do sistema: mesmo vidro, mesma lente, mesma tipografia.
/// Os trabalhadores e confirmações existentes continuam a fonte da verdade.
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
        Page::Remote => icon::GAME,
    };
    let palette = |i: usize| {
        glass::tint(match Page::ALL.get(i).copied().unwrap_or(Page::Emulators) {
            Page::Display => 7,
            Page::Network => 2,
            Page::Storage => 5,
            Page::Boot => 4,
            Page::Updates => 1,
            Page::Audio => 3,
            Page::Emulators => 8,
            Page::Remote => 6,
        })
    };
    let m = &ui.motion;
    let page = Page::ALL.iter().position(|p| *p == ui.system.page).unwrap_or(0);
    let tab_at = m.tab.get(page as f32);
    let color = tint_at(tab_at, palette);
    glass::backdrop(list, width, height, color, tab_at / (Page::ALL.len() - 1) as f32);

    list.text(title, x(64.0), s(46.0), "Configurações do console", glass::TEXT);
    list.text(
        small,
        x(66.0),
        s(108.0),
        "Imagem, conexão e tudo o que faz seu console funcionar.",
        glass::SOFT,
    );

    // Abas numa cápsula de vidro, com a lente deslizando por cima.
    let tab_w = 1488.0 / Page::ALL.len() as f32;
    glass::panel(list, x(48.0), s(154.0), s(1488.0), s(76.0), s(38.0), scale);
    glass::lens(
        list,
        x(48.0 + tab_at * tab_w) + s(6.0),
        s(160.0),
        s(tab_w - 12.0),
        s(64.0),
        s(32.0),
        1.0,
        color,
        scale,
    );
    for (at, item) in Page::ALL.iter().enumerate() {
        let left = x(48.0 + at as f32 * tab_w);
        // As abas trocam pelos lados do direcional: o clique anda até a aba.
        list.alvo_andar(left, s(154.0), s(tab_w), s(76.0), at as i32 - page as i32, 0);
        let e = m.tabs[at].get(if at == page { 1.0 } else { 0.0 });
        let ink = mix_color(glass::SOFT, glass::TEXT, e);
        symbol(list, icons, glyph(*item), left + s(20.0), s(179.0), s(26.0), mix_color(glass::FAINT, ink, e));
        line(list, small, left + s(56.0), s(181.0), item.label(), s(tab_w - 68.0), ink);
    }

    let message = if ui.system.busy && ui.system.page != Page::Updates {
        "Consultando o sistema…"
    } else {
        &ui.system.snapshot.message
    };
    line(list, small, x(66.0), s(250.0), message, s(1470.0), glass::SOFT);

    // A lista rola de verdade: o começo da janela é fracionário durante o
    // deslize, e a faixa de recorte esconde o que passa da borda.
    let rows = &ui.system.snapshot.rows;
    let start_at = m.sys_scroll.get(ui.system.selected.saturating_sub(5) as f32);
    let row_at = m.sys_row.get(ui.system.selected as f32);
    let top = s(292.0);
    list.set_clip_band(top, top + s(6.0 * 82.0) - s(4.0));
    let row_y = |at: f32| top + s(4.0) + s((at - start_at) * 82.0);
    let first = (start_at.floor() as usize).saturating_sub(1);
    let last = (start_at.ceil() as usize + 7).min(rows.len());
    let enter = |at: usize| {
        let k = at.saturating_sub(first) as f32;
        m.page_in.ease(k * motion::STAGGER, motion::SECTION_IN)
    };
    list.clipped(|list| {
        for at in first..last {
            let mark = list.mark();
            glass::panel(list, x(48.0), row_y(at as f32), s(1488.0), s(70.0), s(35.0), scale);
            let p = enter(at);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
        if !rows.is_empty() {
            let mark = list.mark();
            glass::lens(list, x(48.0), row_y(row_at), s(1488.0), s(70.0), s(35.0), 1.0, color, scale);
            let p = enter(ui.system.selected);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
        for (at, row) in rows.iter().enumerate().take(last).skip(first) {
            let y = row_y(at as f32);
            list.alvo_clique(x(48.0), y, s(1488.0), s(70.0), at == ui.system.selected, |ui, i| ui.system.selected = i, at);
            let e = (1.0 - (at as f32 - row_at).abs()).clamp(0.0, 1.0);
            let mark = list.mark();
            symbol(
                list,
                icons,
                glyph(ui.system.page),
                x(76.0) + s(4.0) * e,
                y + s(22.0),
                s(26.0),
                mix_color(glass::FAINT, glass::TEXT, e),
            );
            line(
                list,
                body,
                x(126.0) + s(4.0) * e,
                y + s(9.0),
                &row.label,
                s(1310.0),
                if row.enabled { glass::TEXT } else { glass::FAINT },
            );
            line(list, small, x(126.0) + s(4.0) * e, y + s(42.0), &row.detail, s(1310.0), glass::SOFT);
            if row.enabled {
                symbol(
                    list,
                    icons,
                    icon::CHEVRON,
                    x(1490.0) + s(6.0) * e,
                    y + s(25.0),
                    s(20.0),
                    alpha(glass::TEXT, motion::mix(0.45, 1.0, e)),
                );
            }
            let p = enter(at);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
    });
    if rows.is_empty() && !ui.system.busy {
        glass::orb(list, x(766.0), s(420.0), s(68.0), color, scale);
        symbol(list, icons, glyph(ui.system.page), x(782.0), s(436.0), s(36.0), glass::TEXT);
        list.text(body, x(640.0), s(510.0), "Nenhuma opção disponível", glass::TEXT);
        list.text(
            small,
            x(612.0),
            s(552.0),
            "Atualize a lista ou escolha outra categoria.",
            glass::SOFT,
        );
    }
    if rows.len() > 6 {
        let track = s(480.0);
        let thumb = (track * 6.0 / rows.len() as f32).max(s(24.0));
        let offset = (track - thumb) * (start_at / (rows.len() - 6) as f32).clamp(0.0, 1.0);
        list.rect(x(1550.0), s(300.0), s(4.0), track, alpha(glass::WHITE, 0.10), s(2.0));
        list.rect(x(1550.0), s(300.0) + offset, s(4.0), thumb, mix_color(color, glass::WHITE, 0.4), s(2.0));
    }
    let bar_y = height - s(80.0);
    glass::footer(list, x(48.0), bar_y, s(1488.0), s(54.0), scale);
    let text_y = bar_y + (s(54.0) - small.line_height) * 0.5;
    list.prompt(
        small,
        ui,
        x(76.0),
        text_y,
        "[A] Selecionar     [B] Voltar     [X] Atualizar     [DPAD] Navegar",
        glass::TEXT,
    );
    list.prompt(small, ui, x(1262.0), text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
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
                // Doze fontes salvas: a lista de Fontes rola e cada linha mostra estado.
                sources: (0..12)
                    .map(|i| crate::layout::SourceRow {
                        url: format!("https://exemplo.org/{i}/{}.json", "fonte-longa".repeat(20)),
                        name: if i % 3 == 0 { String::new() } else { "Fonte com nome muito comprido".repeat(8) },
                        titles: 99_999,
                        cached: i % 3 != 0,
                        updated: "20/10 14:32".into(),
                        problem: if i % 4 == 1 { "a fonte nao existe mais nesse endereco (404)".repeat(4) } else { String::new() },
                        protected: i % 5 == 2,
                    })
                    .collect(),
                source_remove_armed: format!("https://exemplo.org/11/{}.json", "fonte-longa".repeat(20)),
                ..Default::default()
            };
            let mut slots = vec![Quad::default(); 4096];
            for index in 0..Section::ALL.len() {
                ui.settings_section = index;
                ui.settings_action = action_count(Section::ALL[index], &ui) - 1;
                let mut list = QuadList::new(&mut slots);
                draw(&mut list, &atlas, &fonts, &ui, width, height);
                assert_eq!(list.dropped(), 0);
                for q in list.as_slice() {
                    // Luz difusa não é conteúdo: o fundo ambiente passa da borda de propósito.
                    if q.params[2] % crate::layout::mode::CLIP_GRID == crate::layout::mode::GLOW {
                        continue;
                    }
                    let [x, y, w, h] = q.rect;
                    // Linhas da lista rolável passam da faixa e são recortadas pelo shader.
                    if q.params[2] >= crate::layout::mode::CLIP_GRID {
                        assert!(x >= -0.1 && x + w <= width + 0.1, "Settings {index} @ {width}: {:?}", q.rect);
                        continue;
                    }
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
