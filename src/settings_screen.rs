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
    if ui.tema == crate::temas::Tema::Xbox {
        return crate::xboxish::navegar_nos_ajustes(ui, up, down, left, right, accept, previous, next);
    }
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
            // Um atalho abre a seção sem passar por aqui: a linha de antes pode nem existir nela.
            ui.settings_action = ui.settings_action.min(action_count(Section::ALL[ui.settings_section], ui).saturating_sub(1));
        }
        return None;
    }
    let section = Section::ALL[ui.settings_section];
    // Notificações é uma vitrine em colunas, e não uma lista. (No Metro ela é uma lista.)
    if section == Section::Notificacoes && ui.tema != crate::temas::Tema::Xbox360 {
        match crate::galeria_avisos::navegar(ui.settings_action, up, down, left, right) {
            Some(i) => ui.settings_action = i,
            None => {
                ui.settings_focus = Focus::Categories;
                return None;
            }
        }
        return accept.then_some(ui.settings_action);
    }
    if left > 0 {
        ui.settings_focus = Focus::Categories;
        return None;
    }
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
    } else if alternate && count > 1 && !matches!(section, Section::Fontes | Section::Tela) {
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
        // No tema Xbox a entrada tem uma busca: o B a limpa primeiro.
        crate::xboxish::sair_da_busca_dos_ajustes(ui)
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
    /// O que não cabe é cortado numa fronteira de letra (a linha ainda põe as reticências).
    /// Recusar o pedaço inteiro deixava "Falhou: " sem o motivo quando o erro era comprido.
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let livre = self.data.len() - self.len;
        let mut n = s.len().min(livre);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        self.data[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        if n < s.len() { Err(std::fmt::Error) } else { Ok(()) }
    }
}

fn section_icon(section: Section) -> char {
    match section {
        Section::Fontes => icon::LINK,
        Section::Debrid => icon::CLOUD,
        Section::Downloads => icon::DOWNLOAD,
        Section::Som => icon::VOLUME,
        Section::Notificacoes => icon::STAR,
        Section::Controle => icon::GAME,
        Section::Aplicativos => icon::APPS,
        Section::Xbox => icon::ACCOUNT,
        Section::Nuvem => icon::CLOUD,
        Section::Celular => icon::PHONE,
        Section::Sistema => icon::SETTINGS,
        Section::Emulators => icon::LIBRARY,
        Section::Tela => icon::MONITOR,
        Section::Seguranca => icon::KEY,
        Section::Temas => icon::APPS,
    }
}

#[derive(Clone, Copy)]
pub(crate) enum End {
    Arrow,
    /// A linha só informa.
    Nada,
    Toggle(bool),
    Radio(bool),
    Exit,
}
struct Action<'a> {
    label: &'static str,
    detail: &'a str,
    glyph: char,
    end: End,
}
fn action(section: Section, index: usize, ui: &UiState) -> Action<'_> {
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
        (Section::Downloads, 0) => (
            "Pasta de downloads",
            "Escolha onde salvar os arquivos dos jogos.",
            icon::FOLDER,
            End::Arrow,
        ),
        // O texto de verdade, com o número, vem de `textos_da_linha`.
        (Section::Downloads, _) => (
            "Jogos baixando ao mesmo tempo",
            "Aperte para mudar.",
            icon::DOWNLOAD,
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
            "A marca do Matrix acendendo ao abrir. Qualquer botão pula.",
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
        (Section::Controle, i) if i >= CONTROLE_FIXAS => (
            "",
            "",
            match (ui.aparelhos.get(i - CONTROLE_FIXAS).map(|a| a.tipo), bateria_da_linha(ui, i).map(|b| b.tipo)) {
                (Some(crate::aparelhos::Tipo::Controle), _) | (None, Some(crate::baterias::Tipo::Controle)) => icon::GAME,
                (Some(crate::aparelhos::Tipo::Mouse), _) | (None, Some(crate::baterias::Tipo::Mouse)) => icon::APPS,
                (None, Some(crate::baterias::Tipo::Fone)) => icon::VOLUME,
                _ => icon::KEY,
            },
            // As linhas só de bateria não têm o que escolher.
            if i - CONTROLE_FIXAS < ui.aparelhos.len() { End::Arrow } else { End::Nada },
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
        (Section::Controle, CONTROLE_ZONA) => (
            "Zona morta do mouse do controle",
            "Quanto o analógico anda antes de o ponteiro se mexer.",
            icon::GAME,
            End::Arrow,
        ),
        (Section::Controle, CONTROLE_TECLADO) => (
            "Opacidade do teclado",
            "Quanto o teclado da área de trabalho cobre o que está atrás.",
            icon::KEY,
            End::Arrow,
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
            "Controle o launcher usando o assistente do Matrix.",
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
        (Section::Aplicativos, 4) => (
            "Direto para o jogo",
            "O launcher do jogo fica escondido e o Jogar dele é apertado sozinho. Só aparece se precisar de você.",
            icon::PLAY,
            End::Toggle(ui.pular_launcher),
        ),
        (Section::Aplicativos, 5) => (
            "Quick resume (experimental)",
            "Ao abrir outro jogo, o anterior vai para o SSD e depois volta de onde parou. Desligar o PC fecha os guardados.",
            icon::REFRESH,
            End::Toggle(ui.quick_resume),
        ),
        (Section::Aplicativos, 6) => (
            "Jogos do Matrix na Steam",
            ui.cartuchos_frases[0].as_str(),
            icon::LIBRARY,
            End::Toggle(ui.cartuchos_steam),
        ),
        (Section::Aplicativos, 7) => (
            ui.cartuchos.nome_do_botao_do_plugin(),
            ui.cartuchos_frases[1].as_str(),
            icon::DOWNLOAD,
            End::Arrow,
        ),
        (Section::Aplicativos, 8) => (
            "Atualizar a Steam agora",
            ui.cartuchos_frases[2].as_str(),
            icon::REFRESH,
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
        (Section::Nuvem, i) if i < NUVEM_AUTOMATICO => {
            let p = crate::nuvem::Provedor::TODOS[i];
            (
                p.nome(),
                if ui.nuvem.entrando == Some(p) { "Entrando… aperte A para cancelar." } else { p.frase() },
                if p == crate::nuvem::Provedor::Pasta { icon::FOLDER } else { icon::CLOUD },
                End::Radio(ui.nuvem.conectado == Some(p)),
            )
        }
        (Section::Nuvem, NUVEM_AUTOMATICO) => (
            "Sincronizar sozinho",
            "Ao abrir o jogo, traz o save mais novo; ao fechar, guarda o da partida.",
            icon::REFRESH,
            End::Toggle(ui.nuvem.automatico),
        ),
        (Section::Nuvem, NUVEM_TODOS) => (
            "Sincronizar todos os jogos agora",
            "Steam, Epic, GOG, repacks e emuladores da biblioteca, sem limite de jogos.",
            icon::DOWNLOAD,
            End::Arrow,
        ),
        (Section::Nuvem, NUVEM_CREDENCIAL) => (
            if ui.nuvem.credencial { "Esquecer a credencial própria do Google" } else { "Usar uma credencial própria do Google" },
            if ui.nuvem.credencial { "O Google Drive está usando a sua." } else { "Opcional: lê o client_secret….json da pasta Downloads. A de todos perde ritmo em abril de 2027." },
            icon::KEY,
            End::Arrow,
        ),
        (Section::Nuvem, _) => (
            "Desconectar",
            "Os saves que já estão na nuvem continuam lá.",
            icon::CLOSE,
            End::Arrow,
        ),
        (Section::Celular, _) => (
            "Acessar pelo celular",
            "No mesmo Wi-Fi. Funciona com o Matrix fechado: liga ele, troca de tela e mexe no som.",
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
            "Abre escondido no login e espera: o botão Xbox/PS traz o Matrix em tela cheia.",
            icon::POWER,
            End::Toggle(ui.inicia_com_windows),
        ),
        (Section::Sistema, _) => (
            "Encerrar Matrix",
            "Sair do console e voltar ao Windows. Requer confirmação.",
            icon::POWER,
            End::Exit,
        ),
        (Section::Notificacoes, i) if i < crate::toast_estilos::Estilo::TODOS.len() => {
            let e = crate::toast_estilos::Estilo::TODOS[i];
            (e.nome(), e.frase(), if e.rune() { icon::SPEED } else { icon::STAR }, End::Radio(ui.notificacao == e))
        }
        (Section::Notificacoes, _) => (
            "Testar notificação",
            "Mostra agora uma conquista de exemplo na tela, no estilo escolhido.",
            icon::PLAY,
            End::Arrow,
        ),
        (Section::Temas, i) if i == crate::temas::Tema::TODOS.len() => (
            "Micro trailer no fundo",
            "PS5ish e Xbox: um vídeo curto e mudo atrás do jogo em destaque, indo e voltando com a arte.",
            icon::VIDEO,
            End::Toggle(ui.ps5_video == crate::temas::VideoFundo::Micro),
        ),
        (Section::Temas, i) if i == crate::temas::Tema::TODOS.len() + 2 => (
            if ui.tema.do_360() { "Baixar o pacote do DashX360" } else { "Baixar intro e sons do link copiado" },
            if ui.pacote.ocupado { "Trabalhando nisso…" } else if !ui.pacote.recado.is_empty() { &ui.pacote.recado }
                else if ui.tema.do_360() { "Os ícones, os sons, os fundos e a abertura do projeto de zivvoz, no GitHub. Uns 90 MB." }
                else { "Copie o link direto de um vídeo, .zip ou pacote do Playnite (.pext, .pthm) e aperte A." },
            icon::DOWNLOAD,
            End::Arrow,
        ),
        (Section::Temas, i) if i == crate::temas::Tema::TODOS.len() + 3 => (
            "Escolher intro e sons do PC",
            if ui.tema.do_360() { "O .zip do DashX360 que você já baixou, ou só um vídeo de abertura e os sons." }
                else { "Um vídeo, os sons ou o pacote inteiro. Valem para o tema ligado agora." },
            icon::LIBRARY,
            End::Arrow,
        ),
        (Section::Temas, i) if i == crate::temas::Tema::TODOS.len() + 4 => (
            if ui.tema.do_360() { "Usar os arquivos baixados" } else { "Usar a intro e os sons baixados" },
            if ui.pacote.frase.is_empty() { "Este tema ainda não tem nenhum." } else { &ui.pacote.frase },
            icon::PLAY,
            End::Toggle(ui.pacote.ligado && ui.pacote.tem_algo()),
        ),
        (Section::Temas, i) if i > crate::temas::Tema::TODOS.len() => (
            "Trailer completo no fundo",
            "PS5ish e Xbox: o trailer inteiro atrás do jogo. No PS5ish, com os botões de parar e de som.",
            icon::VIDEO,
            End::Toggle(ui.ps5_video == crate::temas::VideoFundo::Trailer),
        ),
        (Section::Temas, i) => {
            let t = crate::temas::Tema::TODOS[i.min(crate::temas::Tema::TODOS.len() - 1)];
            (t.nome(), t.frase(), icon::APPS, End::Radio(ui.tema == t))
        }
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
        (Section::Tela, i) if i > screen_choices(ui).len() + 3 => (
            "Controle total das janelas",
            "Com o controle em uso, app novo abre maximizado na sua tela. Na barra, o segundo X força o app a fechar.",
            icon::MONITOR,
            End::Toggle(ui.controle_total),
        ),
        (Section::Tela, i) if i > screen_choices(ui).len() + 2 => (
            "Barra do console em todas as telas",
            "Cada monitor com a barra das janelas dele. Na barra, Y arruma a janela e LB/RB trocam de tela.",
            icon::MONITOR,
            End::Toggle(ui.barras_todas),
        ),
        (Section::Tela, i) if i > screen_choices(ui).len() + 1 => (
            "Barra do console",
            "No lugar da barra do Windows nesta tela: apps abertos e fixados, pelo controle. Fora dos jogos, toque no Xbox/PS para usá-la.",
            icon::MONITOR,
            End::Toggle(ui.esconder_barra),
        ),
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
// 15 categorias cabem no painel de 630: 15 × 42 = 630.
const RAIL_PITCH: f32 = 42.0;

/// Quantas linhas de opção cabem sem rolar.
pub const VISIBLE_ROWS: usize = 5;
/// As ações fixas de Fontes; as fontes salvas vêm depois delas.
pub const FONTES_ACTIONS: usize = 3;

/// A linha da zona morta do mouse do controle.
pub const CONTROLE_ZONA: usize = 4;
/// A linha da opacidade do teclado da área de trabalho.
pub const CONTROLE_TECLADO: usize = 5;
/// A linha de quantos jogos baixam ao mesmo tempo, em Downloads.
pub const DOWNLOADS_JUNTOS: usize = 1;
/// As linhas fixas de Controle e aparelhos; depois delas, uma por aparelho.
pub const CONTROLE_FIXAS: usize = 6;

/// Quantas linhas a categoria tem. Fontes cresce com a lista salva.
/// As linhas fixas da seção Xbox; depois delas, uma por conta da loja e uma por conta Xbox.
pub const XBOX_ACTIONS: usize = 6;
/// A linha do "baixar todos os saves" na seção Xbox.
pub const XBOX_SAVES_TODOS: usize = 5;

/// As linhas de "Saves na nuvem" depois de uma por provedor.
pub const NUVEM_AUTOMATICO: usize = crate::nuvem::Provedor::TODOS.len();
pub const NUVEM_TODOS: usize = NUVEM_AUTOMATICO + 1;
pub const NUVEM_CREDENCIAL: usize = NUVEM_TODOS + 1;
pub const NUVEM_SAIR: usize = NUVEM_CREDENCIAL + 1;

/// Quanto já foi do trabalho longo desta linha (os saves de todos os jogos).
fn barra_da_linha(section: Section, i: usize, ui: &UiState) -> Option<f32> {
    let (terminou, feitos, total) = match (section, i) {
        (Section::Xbox, XBOX_SAVES_TODOS) => ui.saves_lote.as_ref().filter(|l| l.erro.is_empty()).map(|l| (l.terminou, l.feitos, l.total))?,
        (Section::Nuvem, NUVEM_TODOS) => ui.nuvem.lote.as_ref().filter(|l| l.erro.is_empty()).map(|l| (l.terminou, l.feitos, l.total))?,
        _ => return None,
    };
    Some(if terminou { 1.0 } else if total == 0 { 0.0 } else { feitos as f32 / total as f32 })
}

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

/// Como está a tela de uma linha da seção Tela: decide o texto, a legenda e o
/// que o A e o X fazem nela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoTela {
    /// Ligada, e é a do console: não desliga daqui (a pessoa ficaria sem imagem).
    Console,
    /// Ligada: o X desliga.
    Ligada,
    /// No cabo, mas desativada no Windows: o X liga, o A liga e usa no console.
    Desligada,
    /// O Windows não a enxerga agora: nada a fazer daqui, só dizer por quê.
    Ausente,
}

pub fn estado_da_tela(ui: &UiState, i: usize) -> Option<EstadoTela> {
    let tela = screen_choices(ui).get(i)?;
    let console = crate::monitors::index_of(&ui.monitors, &ui.monitor_id).map(|k| ui.monitors[k].id.as_str());
    Some(if tela.ausente {
        EstadoTela::Ausente
    } else if tela.width() == 0 || tela.height() == 0 {
        EstadoTela::Desligada
    } else if console.is_some_and(|c| c.eq_ignore_ascii_case(&tela.id)) {
        EstadoTela::Console
    } else {
        EstadoTela::Ligada
    })
}

/// A legenda do pé da tela com o foco num monitor da seção Tela.
pub fn legenda_da_tela(estado: EstadoTela) -> &'static str {
    match estado {
        EstadoTela::Console => "[A] Tela do console     [B] Categorias     [DPAD] Navegar",
        EstadoTela::Ligada => "[A] Usar no console     [X] Desligar tela     [B] Categorias     [DPAD] Navegar",
        EstadoTela::Desligada => "[A] Ligar e usar no console     [X] Ligar tela     [B] Categorias     [DPAD] Navegar",
        EstadoTela::Ausente => "[B] Categorias     [DPAD] Navegar",
    }
}

/// Troca a lista de telas sem mudar a linha de verdade em foco. Ligadas vêm
/// antes na lista: uma tela que liga, desliga ou aparece muda as outras de
/// lugar, e o foco que ficasse no mesmo número cairia em outra tela (o A ali
/// a faria virar a do console) ou numa opção abaixo delas.
pub fn trocar_telas(ui: &mut UiState, novas: Vec<crate::monitors::Monitor>) {
    let (antes, foco) = (screen_choices(ui).len(), ui.settings_action);
    let id = screen_choices(ui).get(foco).map(|m| m.id.clone());
    ui.monitor_choices = novas;
    // As ligações do tema Xbox não são linhas da lista: ficam onde estão.
    if Section::ALL.get(ui.settings_section) != Some(&Section::Tela) || crate::xboxish::ligacao_dos_ajustes(foco) {
        return;
    }
    let n = screen_choices(ui).len();
    ui.settings_action = match id {
        Some(id) => screen_choices(ui).iter().position(|m| m.id.eq_ignore_ascii_case(&id)).unwrap_or(foco.min(n.saturating_sub(1))),
        None => (foco + n).saturating_sub(antes),
    }
    .min(action_count(Section::Tela, ui) - 1);
}

/// Chegou a lista de aparelhos: o foco fica no mesmo aparelho (ou na mesma linha, se ele saiu).
pub fn trocar_aparelhos(ui: &mut UiState, novos: Vec<crate::aparelhos::Aparelho>) {
    let n = ui.settings_action.checked_sub(CONTROLE_FIXAS).filter(|_| Section::ALL.get(ui.settings_section) == Some(&Section::Controle));
    let (id, antes) = (n.and_then(|n| ui.aparelhos.get(n)).map(|a| a.id.clone()), ui.aparelhos.len());
    ui.aparelhos = novos;
    let Some(n) = n else { return };
    let linha = match id {
        Some(id) => ui.aparelhos.iter().position(|a| a.id == id).unwrap_or(n),
        // As linhas só de bateria vêm depois dos aparelhos.
        None => (n + ui.aparelhos.len()).saturating_sub(antes),
    };
    ui.settings_action = (CONTROLE_FIXAS + linha).min(action_count(Section::Controle, ui) - 1);
}

/// O recado de uma tela que o Windows não enxerga agora (o A e o X sobre ela).
pub fn recado_da_ausente(nome: &str) -> String {
    format!("O Windows não está vendo {nome} agora: ligue a tela no botão dela ou confira o cabo e a entrada")
}

pub fn action_count(section: Section, ui: &UiState) -> usize {
    match section {
        Section::Fontes => FONTES_ACTIONS + ui.sources.len(),
        Section::Xbox => XBOX_ACTIONS + ui.loja_contas.len() + ui.xbox_contas.len(),
        Section::Tela => screen_choices(ui).len() + 5,
        Section::Controle => section.actions() + ui.aparelhos.len() + crate::baterias::sem_linha(&ui.aparelhos, &ui.baterias).count(),
        _ => section.actions(),
    }
}

/// A primeira linha visível para manter `action` na janela.
pub fn scroll_start(action: usize, count: usize) -> usize {
    action
        .saturating_sub(VISIBLE_ROWS - 1)
        .min(count.saturating_sub(VISIBLE_ROWS))
}

/// `scroll_start` da seção: a vitrine das notificações rola por linha de cartões.
pub fn rolagem(section: Section, action: usize, count: usize) -> usize {
    if section == Section::Notificacoes { crate::galeria_avisos::rolagem(action) } else { scroll_start(action, count) }
}

/// O recado que chega enquanto a pessoa está aqui (a fonte baixando, o erro da conta).
fn theme_aviso() -> Color {
    crate::theme::rgb(0xf2c84b)
}

/// Onde a lista de opções começa (na régua de 1600×900).
const LINHAS_Y: f32 = 330.0;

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
    scale: f32,
) {
    let s = |v: f32| v * scale;
    let Some(row) = ui.sources.get(index) else { return };
    let icons = atlas.font(fonts.system_icons);
    let bold = atlas.font(fonts.chip_bold);
    let small = atlas.font(fonts.micro);
    let armed = !ui.source_remove_armed.is_empty() && ui.source_remove_armed == row.url;
    let (name, text, tone) = textos_da_fonte(row, armed);
    let (name, text) = (name.as_str(), text.as_str());
    let glyph = if armed { icon::CLOSE } else { icon::LINK };
    let ink = glass::letra(if armed { glass::DANGER } else { glass::TEXT }, e);
    symbol(list, icons, glyph, x0, y + s(25.0), s(30.0), ink);
    line(list, bold, x0 + s(56.0), y + s(10.0), name, s(800.0), ink);
    line(list, small, x0 + s(56.0), y + s(45.0), text, s(880.0), glass::letra(tone, e));
    symbol(list, icons, icon::CHEVRON, x0 + s(1006.0), y + s(30.0), s(20.0), glass::letra(glass::FAINT, e));
}

/// O nome, o recado e a cor dele de uma fonte salva.
fn textos_da_fonte(row: &crate::layout::SourceRow, armed: bool) -> (String, String, Color) {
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
        (detail.text(), glass::SOFT)
    } else if row.problem == crate::sources::AVISO_COPIA {
        // A fonte funciona: os jogos vieram da cópia. É aviso, não falha.
        let _ = write!(detail, "{} jogos · cópia pública do GitHub, pode estar desatualizada", row.titles);
        (detail.text(), glass::SOFT)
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
    (name.to_string(), text.to_string(), tone)
}
/// O estado de agora de uma categoria, e o que ele quer dizer.
fn estado_da_secao<'a>(section: Section, ui: &'a UiState, in_actions: bool, value: &'a mut Label, meta: &'a mut Label) -> (&'a str, &'a str) {
    match section {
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
            if ui.sound_on {
                "Ativados"
            } else {
                "Desativados"
            },
            "Ajuste os sons de navegação e o volume do console.",
        ),
        // Com o foco num cartão, o texto é o dele; fora, o do estilo em uso.
        Section::Notificacoes => match crate::toast_estilos::Estilo::TODOS.get(ui.settings_action) {
            None if in_actions => ("Testar na tela", "Mostra agora uma conquista de exemplo, no estilo em uso e no lugar em que ela aparece no jogo."),
            Some(e) if in_actions => {
                let _ = write!(value, "{}{}", e.nome(), if *e == ui.notificacao { " · em uso" } else { "" });
                (value.text(), e.frase())
            }
            _ => {
                let _ = write!(value, "Em uso: {}", ui.notificacao.nome());
                (value.text(), ui.notificacao.frase())
            }
        },
        Section::Temas => (
            ui.tema.nome(),
            "Troca na hora, sem fechar o Matrix. Seus jogos e ajustes são os mesmos.",
        ),
        Section::Controle => (
            ui.controller_icons.label(),
            "As funções dos botões continuam as mesmas.",
        ),
        Section::Aplicativos => (
            if ui.bridge_auto {
                "Ativação automática"
            } else {
                "Ativação manual"
            },
            "O controle também pode navegar nos launchers dos jogos.",
        ),
        Section::Xbox => (
            ui.gamertag.as_deref().unwrap_or("Conecte sua conta"),
            if ui.xbox_session.validated_at.is_empty() {
                ui.xbox_session.label()
            } else {
                let _ = write!(meta, "{} · última validação: {}", ui.xbox_session.label(), ui.xbox_session.validated_at);
                meta.text()
            },
        ),
        Section::Nuvem => (
            match (ui.nuvem.entrando, ui.nuvem.conectado) {
                (Some(p), _) => { let _ = write!(value, "Entrando: {}…", p.nome()); value.text() }
                (None, Some(p)) => {
                    let _ = if ui.nuvem.conta.is_empty() { write!(value, "{} conectado", p.nome()) } else { write!(value, "{} · {}", p.nome(), ui.nuvem.conta) };
                    value.text()
                }
                _ => "Escolha onde guardar os seus saves",
            },
            if ui.nuvem.conectado.is_none() {
                "O save de cada jogo vai com você: comece num PC e continue no outro."
            } else if ui.nuvem.automatico {
                "Sincroniza ao abrir e ao fechar cada jogo. Ficam as 10 últimas versões de cada save."
            } else {
                "Só sincroniza quando você mandar. Ficam as 10 últimas versões de cada save."
            },
        ),
        Section::Celular => (
            match (ui.celular_ligado, ui.celular_endereco.is_empty()) {
                (false, _) => "Desligado",
                (true, true) => "Não abriu",
                (true, false) => ui.celular_endereco.as_str(),
            },
            if !ui.celular_ligado {
                "Ligue para comandar o PC pelo celular, até com o Matrix fechado."
            } else if ui.celular_endereco.is_empty() {
                "Não abriu uma porta neste PC. Desligue e ligue para tentar de novo."
            } else {
                let _ = write!(meta, "Abra no navegador do celular, no mesmo Wi-Fi do PC, e digite o código {}", ui.celular_codigo);
                meta.text()
            },
        ),
        Section::Sistema => (
            concat!("Versão ", env!("CARGO_PKG_VERSION")),
            "Gerencie o console, consulte atualizações ou abra a recuperação.",
        ),
        Section::Emulators => (
            "Clássicos na biblioteca",
            "Entram os jogos das pastas instaladas neste PC.",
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
                (screen.name.as_str(), meta.text())
            }
            None => ("Nenhum monitor encontrado", "Ligue um monitor para escolher a tela do console."),
        },
        Section::Seguranca => {
            let s = &ui.seguranca;
            let n = s.desligadas();
            if n > 0 {
                let _ = write!(value, "{n} de 3 proteções desligadas");
            }
            (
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
    }
}
/// A carga da linha `i` de Controle e aparelhos: a do aparelho dela ou, depois do último, a de
/// quem não tem tela para escolher (o fone).
fn bateria_da_linha(ui: &UiState, i: usize) -> Option<&crate::baterias::Item> {
    let n = i.checked_sub(CONTROLE_FIXAS)?;
    match ui.aparelhos.get(n) {
        Some(a) => crate::baterias::do_aparelho(a, &ui.aparelhos, &ui.baterias),
        None => crate::baterias::sem_linha(&ui.aparelhos, &ui.baterias).nth(n - ui.aparelhos.len()),
    }
}

/// O título e a segunda linha de uma opção: os de sempre, ou os de agora (monitores,
/// aparelhos, contas).
fn textos_da_linha<'a>(section: Section, i: usize, ui: &'a UiState, row: &Action<'a>, aparelho_titulo: &'a mut Label, screen_detail: &'a mut Label) -> (&'a str, &'a str) {
    match (section, screen_choices(ui).get(i)) {
            (Section::Controle, _) if i == CONTROLE_ZONA => {
                let _ = write!(aparelho_titulo, "Zona morta do mouse do controle: {}%", ui.zona_morta);
                let _ = write!(screen_detail, "{} · aperte para mudar", if ui.zona_morta == 0 { "O ponteiro responde ao menor toque" } else { "Aumente se o ponteiro andar sozinho" });
                (aparelho_titulo.text(), screen_detail.text())
            }
            (Section::Downloads, _) if i == DOWNLOADS_JUNTOS => {
                let _ = write!(aparelho_titulo, "Jogos baixando ao mesmo tempo: {}", ui.download_juntos);
                let _ = write!(screen_detail, "{} · aperte para mudar", if ui.download_juntos == 1 { "Um por vez, na ordem da fila" } else { "Eles dividem a velocidade da internet" });
                (aparelho_titulo.text(), screen_detail.text())
            }
            (Section::Controle, _) if i == CONTROLE_TECLADO => {
                let _ = write!(aparelho_titulo, "Opacidade do teclado: {}%", ui.teclado_opacidade);
                let _ = write!(screen_detail, "Na área de trabalho · {} · aperte para mudar", if ui.teclado_opacidade == 100 { "sólido" } else { "deixa ver o que está atrás" });
                (aparelho_titulo.text(), screen_detail.text())
            }
            (Section::Controle, _) if i >= CONTROLE_FIXAS && i - CONTROLE_FIXAS < ui.aparelhos.len() => {
                let a = &ui.aparelhos[i - CONTROLE_FIXAS];
                // "USB Receiver" não diz de quem é: o aparelho que contou a carga contou o nome também.
                let _ = match bateria_da_linha(ui, i).filter(|_| crate::baterias::generico(&a.nome)) {
                    Some(b) => write!(aparelho_titulo, "{}", b.titulo()),
                    None => write!(aparelho_titulo, "{}", crate::baterias::titulo(a.tipo.nome(), &a.nome)),
                };
                let console = crate::monitors::index_of(&ui.monitors, &ui.monitor_id).map(|k| ui.monitors[k].id.clone()).unwrap_or_default();
                if let Some(b) = bateria_da_linha(ui, i) { let _ = write!(screen_detail, "{} · ", b.frase()); }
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
            (Section::Controle, _) if i >= CONTROLE_FIXAS => {
                if let Some(b) = bateria_da_linha(ui, i) {
                    let _ = write!(aparelho_titulo, "{}", b.titulo());
                    let _ = write!(screen_detail, "{}", b.frase());
                }
                (aparelho_titulo.text(), screen_detail.text())
            }
            (Section::Tela, Some(screen)) => {
                match estado_da_tela(ui, i) {
                    Some(EstadoTela::Ausente) => {
                        let _ = write!(screen_detail, "Não detectada agora · ligue a tela no botão dela ou confira o cabo e a entrada");
                    }
                    Some(EstadoTela::Desligada) => {
                        let _ = write!(screen_detail, "Desligada no Windows · X liga · A liga e usa no console");
                    }
                    _ => {
                        let _ = write!(
                            screen_detail,
                            "{} × {} · {} Hz{}",
                            screen.width(),
                            screen.height(),
                            screen.hz,
                            if screen.primary { " · principal do Windows" } else { "" }
                        );
                    }
                }
                (screen.name.as_str(), screen_detail.text())
            }
            (Section::Nuvem, _) if i == NUVEM_TODOS && ui.nuvem.lote.is_some() => {
                let l = ui.nuvem.lote.as_ref().unwrap();
                if !l.erro.is_empty() {
                    let _ = write!(aparelho_titulo, "Sincronizar todos os jogos agora");
                    let _ = write!(screen_detail, "Não terminou: {}", l.erro);
                } else if l.terminou {
                    let _ = write!(aparelho_titulo, "Saves sincronizados: {} jogos conferidos", l.feitos);
                    // O que pede a mão da pessoa vem antes: o fim da linha pode ser cortado.
                    if let Some(j) = l.conflitos.first() {
                        let _ = write!(screen_detail, "Escolha o save na ficha de {j}");
                        if l.conflitos.len() > 1 { let _ = write!(screen_detail, " e de mais {}", l.conflitos.len() - 1); }
                        let _ = write!(screen_detail, " · ");
                    }
                    if l.falhas > 0 { let _ = write!(screen_detail, "{} falharam · ", l.falhas); }
                    if let Some(j) = l.grandes.first() { let _ = write!(screen_detail, "{j} passa de 1 GB: envie pela ficha · "); }
                    let _ = write!(screen_detail, "{} subiram · {} desceram · {} já em dia", l.subiram, l.desceram, l.iguais);
                } else {
                    let _ = write!(aparelho_titulo, "Sincronizando… {} de {}", l.feitos, l.total);
                    let atual: String = l.atual.chars().take(48).collect();
                    let _ = write!(screen_detail, "{} subiram · {} desceram · {}", l.subiram, l.desceram, atual);
                }
                (aparelho_titulo.text(), screen_detail.text())
            }
            // As contas guardadas: o e-mail e o que apertar faz.
            (Section::Xbox, _) if i == XBOX_SAVES_TODOS && ui.saves_lote.is_some() => {
                let l = ui.saves_lote.as_ref().unwrap();
                if !l.erro.is_empty() {
                    let _ = write!(aparelho_titulo, "Baixar todos os saves");
                    let _ = write!(screen_detail, "Não começou: {}", l.erro);
                } else if l.terminou {
                    let _ = write!(aparelho_titulo, "Saves baixados: {} jogos", l.com_save);
                    let _ = write!(screen_detail, "{} vazios · {} sem versão de PC · {} falharam · aperte para conferir de novo", l.vazios, l.pulados, l.falhas);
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
    }
}
/// Uma opção pronta para desenhar noutro tema.
pub(crate) struct LinhaPronta {
    pub titulo: String,
    pub detalhe: String,
    pub glifo: char,
    pub fim: End,
    pub perigo: bool,
    /// Quanto já foi, no "baixar todos os saves".
    pub barra: Option<f32>,
}
pub(crate) fn linha_pronta(section: Section, i: usize, ui: &UiState) -> LinhaPronta {
    if section == Section::Fontes && i >= FONTES_ACTIONS {
        if let Some(row) = ui.sources.get(i - FONTES_ACTIONS) {
            let armada = !ui.source_remove_armed.is_empty() && ui.source_remove_armed == row.url;
            let (titulo, detalhe, tom) = textos_da_fonte(row, armada);
            return LinhaPronta { titulo, detalhe, glifo: if armada { icon::CLOSE } else { icon::LINK }, fim: End::Arrow, perigo: tom == glass::DANGER, barra: None };
        }
    }
    let row = action(section, i, ui);
    let (mut titulo, mut detalhe) = (Label::new(), Label::new());
    let (titulo, detalhe) = textos_da_linha(section, i, ui, &row, &mut titulo, &mut detalhe);
    let barra = barra_da_linha(section, i, ui);
    LinhaPronta { titulo: titulo.to_string(), detalhe: detalhe.to_string(), glifo: row.glyph, perigo: matches!(row.end, End::Exit), fim: row.end, barra }
}
/// O que uma linha tem na ponta, para quem desenha de outro jeito (o tema Xbox).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ponta { Abre, Liga(bool), Escolhe(bool), Sai }

pub(crate) struct Linha { pub titulo: String, pub detalhe: String, pub ponta: Ponta, pub erro: bool }

pub(crate) fn linha(section: Section, i: usize, ui: &UiState) -> Linha {
    if section == Section::Fontes && i >= FONTES_ACTIONS {
        let Some(row) = ui.sources.get(i - FONTES_ACTIONS) else { return Linha { titulo: String::new(), detalhe: String::new(), ponta: Ponta::Abre, erro: false } };
        let armada = !ui.source_remove_armed.is_empty() && ui.source_remove_armed == row.url;
        let (titulo, detalhe, tom) = textos_da_fonte(row, armada);
        return Linha { titulo, detalhe, ponta: Ponta::Abre, erro: tom == glass::DANGER };
    }
    let row = action(section, i, ui);
    let ponta = match row.end { End::Arrow | End::Nada => Ponta::Abre, End::Toggle(v) => Ponta::Liga(v), End::Radio(v) => Ponta::Escolhe(v), End::Exit => Ponta::Sai };
    let (mut a, mut b) = (Label::new(), Label::new());
    let (titulo, detalhe) = textos_da_linha(section, i, ui, &row, &mut a, &mut b);
    Linha { titulo: titulo.into(), detalhe: detalhe.into(), ponta, erro: false }
}

/// O estado de uma categoria, para outro tema.
pub(crate) fn estado(section: Section, ui: &UiState) -> (String, String) {
    let (mut a, mut b) = (Label::new(), Label::new());
    let (estado, detalhe) = estado_da_secao(section, ui, false, &mut a, &mut b);
    (estado.to_string(), detalhe.to_string())
}
/// O recado de agora de uma categoria (a fonte baixando, o erro da conta).
pub(crate) fn recado(section: Section, ui: &UiState) -> &str {
    match section {
        Section::Fontes => ui.catalogue_status.as_str(),
        Section::Debrid | Section::Downloads => ui.download_status.as_str(),
        Section::Xbox => ui.status.as_str(),
        Section::Nuvem => ui.nuvem.recado.as_str(),
        Section::Sistema | Section::Som | Section::Tela | Section::Celular => ui.catalogue_status.as_str(),
        Section::Seguranca => ui.seguranca.mensagem.as_str(),
        _ => "",
    }
}
/// O que os botões fazem nas opções de uma categoria.
pub(crate) fn legenda(section: Section, ui: &UiState) -> &'static str {
    if section == Section::Fontes && ui.settings_action >= FONTES_ACTIONS {
        "[A] Atualizar fonte     [X] Remover     [B] Voltar"
    } else if let Some(estado) = estado_da_tela(ui, ui.settings_action).filter(|_| section == Section::Tela) {
        legenda_da_tela(estado)
    } else {
        "[A] Selecionar     [B] Voltar"
    }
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
    // Bloco k do conteúdo: progresso da entrada e deslocamento no sentido da troca.
    let enter = |k: usize| m.section_in.ease(k as f32 * motion::STAGGER, motion::SECTION_IN);
    let lift = |p: f32| (1.0 - p) * s(30.0) * m.section_dir;

    glass::backdrop(list, width, height);

    /* ---------------- cabeçalho ---------------- */
    list.text(title, x(64.0), s(46.0), "Configurações", glass::TEXT);
    // Quem está jogando e a hora, encostados na margem: informação, não uma barra a navegar.
    let hora_w = body.measure(&ui.console_clock);
    list.text_centered_y(body, x(1536.0) - hora_w, s(46.0), s(52.0), &ui.console_clock, glass::TEXT);
    let mut score = Label::new();
    if !ui.gamerscore.is_empty() {
        let _ = write!(score, "{} G", ui.gamerscore);
    }
    let nome = ui.gamertag.as_deref().unwrap_or("Perfil local");
    let nome_w = body.measure(nome).max(label.measure(score.text())).min(s(240.0));
    let nx = x(1536.0) - hora_w - s(34.0) - nome_w;
    let bloco = body.line_height + if score.text().is_empty() { 0.0 } else { label.line_height };
    let ny = s(72.0) - bloco * 0.5;
    line(list, body, nx, ny, nome, nome_w + 1.0, glass::TEXT);
    line(list, label, nx, ny + body.line_height, score.text(), nome_w + 1.0, glass::SOFT);
    if ui.avatar >= 0 {
        list.icon(nx - s(66.0), s(46.0), s(52.0), s(52.0), ui.avatar as u32, s(26.0));
    }

    /* ---------------- trilho de categorias ---------------- */
    crate::matrix::chapa(list, x(50.0), s(166.0), s(344.0), s(RAIL_PITCH * Section::ALL.len() as f32 + 20.0), scale);
    // A chapa desliza: acesa com o foco no trilho, morna quando ele passa às opções.
    glass::lens(list, x(60.0), s(176.0 + rail_at * RAIL_PITCH), s(324.0), s(RAIL_PITCH), s(RAIL_PITCH * 0.5), motion::mix(1.0, 0.5, column));
    for (i, item) in Section::ALL.iter().enumerate() {
        let y = s(176.0 + i as f32 * RAIL_PITCH);
        // Para o mouse: a categoria recebe o foco, e o clique entra nas opções dela.
        list.alvo_foco(x(60.0), y, s(324.0), s(RAIL_PITCH), i == index && !in_actions,
            |ui, i| { if ui.settings_section != i { ui.settings_action = 0; } ui.settings_section = i; ui.settings_focus = Focus::Categories; }, i);
        let e = m.rail[i].get(if i == index { 1.0 } else { 0.0 });
        let ink = glass::letra(mix_color(glass::SOFT, glass::TEXT, e), e * (1.0 - column * 0.5));
        symbol(list, icons, section_icon(*item), x(82.0), y + s((RAIL_PITCH - 28.0) * 0.5), s(28.0), ink);
        list.text_centered_y(body, x(126.0), y, s(RAIL_PITCH), item.title(), ink);
    }

    /* ---------------- bloco 0: título da categoria ---------------- */
    let at = list.mark();
    list.text(heading, x(462.0), s(168.0), section.title(), glass::TEXT);
    let p = enter(0);
    list.shift_fade(at, 0.0, lift(p), p);

    /* ---------------- bloco 1: o estado agora, e o que ele quer dizer ---------------- */
    let (mut value, mut meta) = (Label::new(), Label::new());
    let (status, detail) = estado_da_secao(section, ui, in_actions, &mut value, &mut meta);
    let at = list.mark();
    let (tx, largura) = (x(462.0), if section == Section::Controle { s(820.0) } else { s(1060.0) });
    line(list, body, tx, s(216.0), status, largura, glass::TEXT);
    line(list, label, tx, s(216.0) + body.line_height + s(2.0), detail, largura, glass::SOFT);
    if section == Section::Controle {
        // Como os botões ficam com os símbolos escolhidos.
        list.prompt(body, ui, x(1330.0), s(222.0), "[A]  [B]  [X]  [Y]", glass::TEXT);
    }
    let p = enter(1);
    list.shift_fade(at, 0.0, lift(p), p);

    /* ---------------- blocos 2..: opções ---------------- */
    /* Em Fontes, depois das três ações vêm as fontes salvas, uma por linha,
     * como a lista do Hydra. Passando de quatro linhas, a janela rola de
     * verdade: começo fracionário durante o deslize, recortado na faixa. */
    let count = action_count(section, ui);
    let scroll = m.action_scroll.get(rolagem(section, ui.settings_action, count) as f32);
    if section == Section::Notificacoes {
        let p = enter(2);
        crate::galeria_avisos::desenhar(list, atlas, fonts, ui, width, height, scroll, lift(p), p, column);
    } else {
    let row_y = |i: f32| s(LINHAS_Y + (i - scroll) * 92.0);
    let first = (scroll.floor() as usize).saturating_sub(1);
    let last = (scroll.ceil() as usize + VISIBLE_ROWS + 1).min(count);
    let enter_row = |i: usize| enter(2 + i.saturating_sub(first));
    let action_at = m.action.get(ui.settings_action as f32);
    let press = if in_actions {
        motion::bump(m.press.linear(0.0, motion::PRESS))
    } else {
        0.0
    };
    // No Matrix a linha acesa joga luz em volta: a faixa abre um pouco para não cortá-la.
    let folga = if list.no_matrix() { 18.0 } else { 0.0 };
    list.set_clip_band(s(LINHAS_Y - 6.0 - folga), s(LINHAS_Y + VISIBLE_ROWS as f32 * 92.0 - 6.0 + folga * 0.5));
    list.clipped(|list| {
        for i in first..last {
            let at = list.mark();
            if !crate::matrix::chapa(list, x(428.0), row_y(i as f32), s(1108.0), s(80.0), scale) {
                list.rect(x(462.0), row_y(i as f32) + s(85.0), s(1040.0), s(1.0).max(1.0), alpha(glass::WHITE, 0.09), 0.0);
            }
            let p = enter_row(i);
            list.shift_fade(at, 0.0, lift(p), p);
        }
        // A lente das opções: desliza entre as linhas e afunda ao confirmar.
        let near = (action_at.round().max(0.0) as usize).min(count - 1);
        let inset = s(6.0) * press;
        let at = list.mark();
        glass::lens(list, x(428.0) + inset, row_y(action_at) + inset, s(1108.0) - inset * 2.0, s(80.0) - inset * 2.0, s(40.0), column);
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
                source_row(list, atlas, fonts, ui, i - FONTES_ACTIONS, x(462.0), y, e, scale);
            } else {
                let row = action(section, i, ui);
                // Monitores: o nome e o modo são de agora, não texto fixo.
                let mut screen_detail = Label::new();
                let mut aparelho_titulo = Label::new();
                let (title, detail) = textos_da_linha(section, i, ui, &row, &mut aparelho_titulo, &mut screen_detail);
                let exit = matches!(row.end, End::Exit);
                let ink = glass::letra(if exit { glass::DANGER } else { glass::TEXT }, e);
                // Uma lista de estilos não ganha nada com o mesmo ícone em toda linha.
                let tx = if section == Section::Temas && matches!(row.end, End::Radio(_)) { x(462.0) } else {
                    symbol(list, icons, row.glyph, x(462.0), y + s(25.0), s(30.0), ink);
                    x(518.0)
                };
                // Com a barrinha à direita, o texto para antes dela.
                let barra = barra_da_linha(section, i, ui);
                let largura = if barra.is_some() { s(620.0) } else { s(800.0) };
                line(list, bold, tx, y + s(10.0), title, largura, ink);
                line(list, label, tx, y + s(45.0), detail, largura, glass::letra(glass::SOFT, e));
                // A barrinha do "baixar todos": quanto já foi, à direita da linha.
                if let Some(feito) = barra {
                    let (bx, by, bw, bh) = (x(1150.0), y + s(36.0), s(280.0), s(8.0));
                    if e > 0.5 { glass::trilho(list, bx, by, bw, bh, feito, glass::TEXT, e); } else { glass::filamento(list, bx, by, bw, bh, feito); }
                }
                let ex = x(1460.0);
                let switch = |on: bool| m.switches.get(i).map_or(if on { 1.0 } else { 0.0 }, |f| f.get(if on { 1.0 } else { 0.0 }));
                match row.end {
                    End::Toggle(on) => {
                        glass::switch(list, ex - s(20.0), y + s(24.0), switch(on), e, scale);
                    }
                    End::Radio(on) => {
                        let v = switch(on);
                        let cor = glass::letra(mix_color(glass::FAINT, glass::BRASA, v), e);
                        list.bordered(ex + s(2.0), y + s(26.0), s(28.0), s(28.0), alpha(cor, v), cor, s(2.0), s(14.0));
                        if v > 0.01 {
                            symbol(list, icons, icon::CHECK, ex + s(7.0), y + s(31.0), s(18.0), alpha(mix_color(glass::TINTA, glass::BRASA, e), v));
                        }
                    }
                    End::Nada => {}
                    _ => symbol(list, icons, icon::CHEVRON, ex + s(8.0), y + s(30.0), s(20.0), glass::letra(glass::FAINT, e)),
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
        list.rect(x(1550.0), s(LINHAS_Y), s(4.0), track, alpha(glass::WHITE, 0.10), s(2.0));
        list.rect(x(1550.0), s(LINHAS_Y) + offset, s(4.0), thumb, alpha(glass::WHITE, 0.45), s(2.0));
    }
    }

    let status = recado(section, ui);
    if !status.is_empty() {
        // No cabeçalho, ao lado do título: a lista de Fontes rola até o pé da tela.
        line(list, label, x(462.0), s(68.0), status, s(560.0), theme_aviso());
    }

    /* ---------------- legendas ---------------- */
    let bar_y = height - s(80.0);
    let text_y = bar_y + (s(54.0) - label.line_height) * 0.5;
    // A legenda vira junto com a coluna: some no meio, volta com o texto novo.
    let flip = (column * 2.0 - 1.0).abs();
    list.prompt(
        label,
        ui,
        x(64.0),
        text_y,
        if column > 0.5 && section == Section::Fontes && ui.settings_action >= FONTES_ACTIONS {
            "[A] Atualizar fonte     [X] Remover     [B] Categorias     [DPAD] Navegar"
        } else if let Some(estado) = estado_da_tela(ui, ui.settings_action).filter(|_| column > 0.5 && section == Section::Tela) {
            legenda_da_tela(estado)
        } else if column > 0.5 && section == Section::Notificacoes {
            if ui.settings_action + 1 == count { "[A] Ver na tela     [B] Categorias     [DPAD] Navegar" } else { "[A] Usar e ver na tela     [B] Categorias     [DPAD] Navegar" }
        } else if column > 0.5 {
            "[A] Selecionar     [B] Categorias     [DPAD] Navegar"
        } else {
            "[A] Abrir categoria     [B] Voltar     [DPAD] Navegar"
        },
        alpha(glass::SOFT, flip),
    );
    let prova = list.mark();
    let lw = list.prompt(label, ui, 0.0, text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
    list.truncate(prova);
    list.prompt(label, ui, x(1536.0) - lw, text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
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
    let m = &ui.motion;
    let page = Page::ALL.iter().position(|p| *p == ui.system.page).unwrap_or(0);
    let tab_at = m.tab.get(page as f32);
    glass::backdrop(list, width, height);

    list.text(title, x(64.0), s(46.0), "Sistema", glass::TEXT);
    let hora_w = body.measure(&ui.console_clock);
    list.text_centered_y(body, x(1536.0) - hora_w, s(46.0), s(52.0), &ui.console_clock, glass::TEXT);

    // As abas trocam com LB e RB e não recebem o foco: a aberta fica morna, com o
    // filamento embaixo, e o que acende é a linha escolhida.
    let mut xs = [0.0f32; Page::ALL.len()];
    let mut ws = [0.0f32; Page::ALL.len()];
    let mut pen = x(48.0);
    let sobra = s(1488.0) - Page::ALL.iter().map(|p| small.measure(p.label()) + s(60.0)).sum::<f32>();
    for (i, p) in Page::ALL.iter().enumerate() {
        xs[i] = pen;
        ws[i] = small.measure(p.label()) + s(60.0);
        pen += ws[i] + (sobra / Page::ALL.len() as f32).clamp(0.0, s(26.0));
    }
    let (a, b) = ((tab_at.max(0.0).floor() as usize).min(Page::ALL.len() - 1), (tab_at.max(0.0).ceil() as usize).min(Page::ALL.len() - 1));
    let (fx, fw) = (motion::mix(xs[a], xs[b], tab_at - a as f32), motion::mix(ws[a], ws[b], tab_at - a as f32));
    glass::lens(list, fx, s(126.0), fw, s(60.0), s(10.0), 0.5);
    list.rect(fx + s(16.0), s(126.0 + 54.0), fw - s(32.0), s(4.0), glass::BRASA, s(2.0));
    for (at, item) in Page::ALL.iter().enumerate() {
        // As abas trocam pelos lados do direcional: o clique anda até a aba.
        list.alvo_andar(xs[at], s(126.0), ws[at], s(60.0), at as i32 - page as i32, 0);
        let e = m.tabs[at].get(if at == page { 1.0 } else { 0.0 });
        let ink = mix_color(glass::SOFT, glass::TEXT, e);
        symbol(list, icons, glyph(*item), xs[at] + s(14.0), s(126.0 + 17.0), s(24.0), ink);
        line(list, small, xs[at] + s(46.0), s(126.0) + (s(58.0) - small.line_height) * 0.5, item.label(), ws[at] - s(44.0), ink);
    }

    let message = if ui.system.busy && ui.system.page != Page::Updates {
        "Consultando o sistema…"
    } else {
        &ui.system.snapshot.message
    };
    line(list, small, x(64.0), s(212.0), message, s(1470.0), glass::SOFT);

    // A lista rola de verdade: o começo da janela é fracionário durante o
    // deslize, e a faixa de recorte esconde o que passa da borda.
    let rows = &ui.system.snapshot.rows;
    let start_at = m.sys_scroll.get(ui.system.selected.saturating_sub(5) as f32);
    let row_at = m.sys_row.get(ui.system.selected as f32);
    let top = s(254.0);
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
            if !crate::matrix::chapa(list, x(48.0), row_y(at as f32), s(1488.0), s(70.0), scale) {
                list.rect(x(64.0), row_y(at as f32) + s(75.0), s(1456.0), s(1.0).max(1.0), alpha(glass::WHITE, 0.09), 0.0);
            }
            let p = enter(at);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
        if !rows.is_empty() {
            let mark = list.mark();
            glass::lens(list, x(48.0), row_y(row_at), s(1488.0), s(70.0), s(35.0), 1.0);
            let p = enter(ui.system.selected);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
        for (at, row) in rows.iter().enumerate().take(last).skip(first) {
            let y = row_y(at as f32);
            list.alvo_clique(x(48.0), y, s(1488.0), s(70.0), at == ui.system.selected, |ui, i| ui.system.selected = i, at);
            let e = (1.0 - (at as f32 - row_at).abs()).clamp(0.0, 1.0);
            let mark = list.mark();
            if ui.system.page == Page::Storage {
                let mark = list.mark();
                linha_de_peso(list, atlas, fonts, ui, at, [x(48.0), y, s(1488.0), s(70.0)], scale, e);
                let p = enter(at);
                list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
                continue;
            }
            symbol(list, icons, glyph(ui.system.page), x(72.0), y + s(21.0), s(28.0), glass::letra(if row.enabled { glass::SOFT } else { glass::FAINT }, e));
            line(list, body, x(122.0), y + s(6.0), &row.label, s(1330.0), glass::letra(if row.enabled { glass::TEXT } else { glass::FAINT }, e));
            line(list, small, x(122.0), y + s(40.0), &row.detail, s(1330.0), glass::letra(glass::SOFT, e));
            if row.enabled {
                symbol(list, icons, icon::CHEVRON, x(1496.0), y + s(25.0), s(20.0), glass::letra(glass::FAINT, e));
            }
            let p = enter(at);
            list.shift_fade(mark, 0.0, (1.0 - p) * s(26.0), p);
        }
    });
    if rows.is_empty() && !ui.system.busy {
        let meio = x(800.0);
        symbol(list, icons, glyph(ui.system.page), meio - s(28.0), s(390.0), s(56.0), glass::FAINT);
        for (k, (fonte, frase, cor)) in [(body, "Nenhuma opção disponível", glass::TEXT), (small, "Atualize a lista ou escolha outra categoria.", glass::SOFT)].into_iter().enumerate() {
            list.text(fonte, meio - fonte.measure(frase) * 0.5, s(466.0 + 40.0 * k as f32), frase, cor);
        }
    }
    if rows.len() > 6 {
        let track = s(480.0);
        let thumb = (track * 6.0 / rows.len() as f32).max(s(24.0));
        let offset = (track - thumb) * (start_at / (rows.len() - 6) as f32).clamp(0.0, 1.0);
        list.rect(x(1550.0), top + s(4.0), s(4.0), track, alpha(glass::WHITE, 0.10), s(2.0));
        list.rect(x(1550.0), top + s(4.0) + offset, s(4.0), thumb, alpha(glass::WHITE, 0.45), s(2.0));
    }
    let bar_y = height - s(80.0);
    let text_y = bar_y + (s(54.0) - small.line_height) * 0.5;
    list.prompt(small, ui, x(64.0), text_y, "[A] Selecionar     [B] Voltar     [X] Atualizar     [DPAD] Navegar", glass::SOFT);
    let prova = list.mark();
    let lw = list.prompt(small, ui, 0.0, text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
    list.truncate(prova);
    list.prompt(small, ui, x(1536.0) - lw, text_y, "[LB] [RB] Trocar categoria", glass::SOFT);
}

/// Uma linha do armazenamento: a capa em pé (ou o disco), o nome, a barra de peso e os gigas.
/// `e`: o quanto o foco está nela.
#[allow(clippy::too_many_arguments)]
fn linha_de_peso(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, at: usize, r: [f32; 4], escala: f32, e: f32) {
    let s = |v: f32| v * escala;
    let (icons, body, small) = (atlas.font(fonts.system_icons), atlas.font(fonts.chip_bold), atlas.font(fonts.micro));
    let snap = &ui.system.snapshot;
    let row = &snap.rows[at];
    let peso = crate::jogos_no_disco::peso(snap, at);
    let [x, y, w, h] = r;
    let cor = glass::letra(if row.enabled { glass::TEXT } else { glass::FAINT }, e);
    let suave = glass::letra(glass::SOFT, e);
    // A capa em pé, na altura da linha.
    let (cw, ch) = (s(42.0), s(62.0));
    let (cx, cy) = (x + s(16.0), y + (h - ch) * 0.5);
    let capa = peso.jogo.and_then(|_| ui.system.capas.get(&crate::jogos_no_disco::id_da_linha(&row.key)).copied()).filter(|c| *c >= 0);
    if let Some(c) = capa {
        list.cover(cx, cy, cw, ch, c as u32, s(6.0));
    } else {
        if peso.jogo.is_some() { list.rect(cx, cy, cw, ch, alpha(glass::letra(glass::WHITE, e), 0.08), s(6.0)); }
        symbol(list, icons, if peso.jogo.is_some() { icon::GAME } else { icon::FOLDER }, cx + (cw - s(26.0)) * 0.5, y + (h - s(26.0)) * 0.5, s(26.0), suave);
    }
    let (numero, resto) = match (peso.jogo, snap.discos.get(at)) {
        (Some(_), _) => row.detail.split_once(" · ").map_or((String::new(), row.detail.as_str()), |(t, r)| (t.to_string(), r)),
        (None, Some(&(livre, _))) => (format!("{} livres", crate::queue::tamanho(livre)), row.detail.split_once(" livres ").map_or(row.detail.as_str(), |(_, r)| r)),
        _ => (String::new(), row.detail.as_str()),
    };
    // À direita: a barra, sempre no mesmo lugar para se comparar uma linha com a outra, e os gigas.
    let fim = x + w - s(28.0);
    let nw = body.measure(&numero);
    list.text(body, fim - nw, y + (h - body.line_height) * 0.5, &numero, cor);
    let (bw, bh) = (s(300.0), s(10.0));
    let (bx, by) = (fim - s(200.0) - bw, y + (h - bh) * 0.5);
    list.rect(bx, by, bw, bh, alpha(glass::letra(glass::WHITE, e), 0.14), bh * 0.5);
    if peso.parte > 0.0 { list.rect(bx, by, (bw * peso.parte.min(1.0)).max(bh), bh, glass::letra(glass::BRASA, e), bh * 0.5); }
    let tx = x + s(76.0);
    let larg = bx - tx - s(30.0);
    line(list, body, tx, y + s(6.0), &row.label, larg, cor);
    line(list, small, tx, y + s(40.0), resto, larg, suave);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotulo_comprido_corta_sem_perder_o_comeco() {
        let mut l = Label::new();
        let motivo = "ç".repeat(200);
        assert!(write!(l, "Falhou: {motivo}").is_err());
        assert!(l.text().starts_with("Falhou: çç"), "{:?}", l.text());
        assert!(l.text().len() <= 256 && l.text().len() > 250);
        let mut curto = Label::new();
        assert!(write!(curto, "{} jogos", 12).is_ok());
        assert_eq!(curto.text(), "12 jogos");
    }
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
                // Na vitrine das notificações, o próximo é o da direita, ou o começo da linha de baixo.
                if at > 0 && Section::ALL[index] == Section::Notificacoes {
                    let volta = at % crate::galeria_avisos::COLUNAS == 0;
                    if volta {
                        navigate(&mut ui, 0, 1, 0, 0, false, false, false, false);
                        navigate(&mut ui, 0, 0, 2, 0, false, false, false, false);
                    } else {
                        navigate(&mut ui, 0, 0, 0, 1, false, false, false, false);
                    }
                } else if at > 0 {
                    navigate(&mut ui, 0, 1, 0, 0, false, false, false, false);
                }
                assert_eq!(
                    navigate(&mut ui, 0, 0, 0, 0, true, false, false, false),
                    Some(at)
                );
                assert!(!action(Section::ALL[index], at, &ui).label.is_empty());
            }
            for _ in 0..3 {
                if ui.settings_focus == Focus::Actions {
                    navigate(&mut ui, 0, 0, 1, 0, false, false, false, false);
                }
            }
            assert_eq!(ui.settings_focus, Focus::Categories);
            navigate(&mut ui, 0, 1, 0, 0, false, false, false, false);
        }
        assert_eq!(ui.settings_section, Section::ALL.len() - 1);
        navigate(&mut ui, 0, 0, 0, 0, false, false, false, true);
        assert_eq!(ui.settings_section, 0);
        assert_eq!(ui.settings_action, 0);
    }

    #[test]
    fn a_lista_de_aparelhos_que_chega_nao_tira_o_foco_do_aparelho() {
        use crate::aparelhos::{Aparelho, Tipo};
        let a = |id: &str| Aparelho { id: id.into(), nome: id.into(), tipo: Tipo::Teclado };
        let mut ui = UiState::default();
        ui.settings_section = Section::ALL.iter().position(|s| *s == Section::Controle).unwrap();
        ui.aparelhos = vec![a("k1"), a("k2")];
        ui.settings_action = CONTROLE_FIXAS + 1;
        trocar_aparelhos(&mut ui, vec![a("k0"), a("k1"), a("k2")]);
        assert_eq!(ui.settings_action, CONTROLE_FIXAS + 2);
        // Saiu: o foco não passa do fim.
        trocar_aparelhos(&mut ui, vec![a("k0")]);
        assert_eq!(ui.settings_action, action_count(Section::Controle, &ui) - 1);
        // Numa linha fixa, ou em outra seção, nada se mexe.
        ui.settings_action = 1;
        trocar_aparelhos(&mut ui, vec![]);
        assert_eq!(ui.settings_action, 1);
        ui.settings_section = 0;
        ui.settings_action = CONTROLE_FIXAS;
        trocar_aparelhos(&mut ui, vec![a("k1")]);
        assert_eq!(ui.settings_action, CONTROLE_FIXAS);
    }

    #[test]
    fn x_na_secao_tela_nao_aciona_outra_linha_e_o_foco_segue_a_tela() {
        use crate::monitors::Monitor;
        use windows::Win32::Foundation::RECT;
        let tela = |id: &str, ligada: bool, ausente: bool| Monitor {
            id: id.into(),
            name: id.into(),
            rect: if ligada { RECT { left: 0, top: 0, right: 1920, bottom: 1080 } } else { RECT::default() },
            primary: id == "TV",
            ausente,
            ..Default::default()
        };
        let mut ui = UiState::default();
        ui.monitors = vec![tela("TV", true, false), tela("PC", true, false)];
        ui.monitor_choices = vec![tela("TV", true, false), tela("PC", true, false), tela("Velha", false, true)];
        ui.monitor_id = "TV".into();
        ui.settings_section = Section::ALL.iter().position(|s| *s == Section::Tela).unwrap();
        ui.settings_focus = Focus::Actions;
        // O X não pula mais para a linha 1: o outro monitor viraria a tela do console.
        assert_eq!(navigate(&mut ui, 0, 0, 0, 0, false, true, false, false), None);
        assert_eq!(ui.settings_action, 0);
        assert_eq!(estado_da_tela(&ui, 0), Some(EstadoTela::Console));
        assert_eq!(estado_da_tela(&ui, 1), Some(EstadoTela::Ligada));
        assert_eq!(estado_da_tela(&ui, 2), Some(EstadoTela::Ausente));
        assert_eq!(estado_da_tela(&ui, 3), None);
        assert!(legenda_da_tela(EstadoTela::Ligada).contains("[X] Desligar"));
        assert!(legenda_da_tela(EstadoTela::Desligada).contains("[X] Ligar"));
        assert!(!legenda_da_tela(EstadoTela::Console).contains("[X]"));
        assert!(!legenda_da_tela(EstadoTela::Ausente).contains("[A]"));
        // O PC desligou e foi para depois das ligadas: o foco vai junto com ele.
        ui.settings_action = 1;
        ui.monitors.truncate(1);
        trocar_telas(&mut ui, vec![tela("TV", true, false), tela("Velha", false, true), tela("PC", false, false)]);
        assert_eq!(ui.settings_action, 2);
        assert_eq!(estado_da_tela(&ui, 2), Some(EstadoTela::Desligada));
        // Numa opção abaixo das telas, o foco continua na mesma opção.
        ui.settings_action = 3;
        assert_eq!(action(Section::Tela, 3, &ui).label, "Jogos sempre nesta tela");
        trocar_telas(&mut ui, vec![tela("TV", true, false), tela("PC", false, false)]);
        assert_eq!(ui.settings_action, 2);
        assert_eq!(action(Section::Tela, 2, &ui).label, "Jogos sempre nesta tela");
        // A tela em foco sumiu: o foco fica entre as telas, sem cair numa opção.
        ui.settings_action = 1;
        trocar_telas(&mut ui, vec![tela("TV", true, false)]);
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
                    (g.v0 * atlas.altura as f32).round() as usize,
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
