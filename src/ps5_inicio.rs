//! O Início do tema PS5ish, como a dash do console é hoje: as abas Jogos e Mídia, a faixa de
//! blocos, a página de boas-vindas com os cartões, a página do jogo embaixo da faixa, o menu
//! do perfil e o das opções do bloco.
//!
//! AS MEDIDAS saíram da tela do console em 1920×1080 (a régua do `ps5ish.rs`). O que lá é da
//! rede da Sony aqui é o que o Tungsten sabe de verdade: os amigos do Xbox, os troféus do
//! perfil, o disco, a bateria do controle, os downloads. Cartão sem dado diz que não tem, e
//! não inventa.
//!
//! AS FILEIRAS do `console_model::State` (o `row`): 0 o alto, 1 os botões da página (só o
//! mouse chega neles; o controle desce para a página do jogo), 2 os jogos, e as daqui em
//! diante. O A no bloco abre o jogo, como no console; para baixo, a página dele.

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    layout::{self, Fonts, QuadList, Screen, SettingsSection, UiState},
    library::{Library, Source},
    listas::Prateleira,
    motion::mix,
    ps5_icones as ic,
    ps5ish::*,
    temas::VideoFundo,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

/// O menu que a foto do perfil abre.
const ITENS_DO_MENU: [(&str, char); 5] = [
    ("Ver perfil", ic::ROSTO),
    ("Amigos", ic::AMIGOS),
    ("Downloads", ic::BAIXAR),
    ("Todos os apps", ic::APPS),
    ("Energia", ic::ENERGIA),
];

/// As posições do alto.
const ABA_JOGOS: usize = 0;
const ABA_MIDIA: usize = 1;
const BUSCA: usize = 2;
const AJUSTES: usize = 3;
const PERFIL: usize = 4;

/* ------------------------------------------------------------------ */
/* Os cartões das boas-vindas                                          */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cartao { Amigos, Trofeus, Novidades, Loja, Controle, Biblioteca, Downloads, Disco, EmAlta, Recente }

/// (o cartão, a coluna, a linha, quantas linhas ocupa).
const CARTOES: [(Cartao, usize, usize, usize); 10] = [
    (Cartao::Amigos, 0, 0, 1),
    (Cartao::Trofeus, 0, 1, 1),
    (Cartao::Novidades, 0, 2, 1),
    (Cartao::Loja, 1, 0, 2),
    (Cartao::Controle, 1, 2, 1),
    (Cartao::Biblioteca, 2, 0, 1),
    (Cartao::Downloads, 2, 1, 1),
    (Cartao::Disco, 2, 2, 1),
    (Cartao::EmAlta, 3, 0, 2),
    (Cartao::Recente, 3, 2, 1),
];
/// A pílula de cima dos cartões, na mesma numeração.
const PILULA: usize = CARTOES.len();

/// A coluna de um cartão (a pílula fica com a primeira).
pub(crate) fn coluna_do_cartao(k: usize) -> usize { CARTOES.get(k).map_or(0, |c| c.1) }
/// O cartão que cobre a coluna e a linha.
fn cartao_em(col: usize, linha: usize) -> Option<usize> {
    CARTOES.iter().position(|c| c.1 == col && linha >= c.2 && linha < c.2 + c.3)
}

/// O primeiro jogo da lista que tem capa: o destaque da loja, a novidade, o em alta.
fn da_lista(ui: &UiState, qual: Prateleira) -> Option<u32> {
    ui.xbox_grupos.iter().find(|g| g.0 == qual).and_then(|g| g.1.first().copied())
}
/// O disco da pasta dos downloads (sem ela, o do sistema): (livre, total).
pub fn medir_disco(pasta: &str) -> Option<(u64, u64)> {
    let raiz = if pasta.is_empty() { "C:\\" } else { pasta };
    let (mut livre, mut total) = (0u64, 0u64);
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(raiz), Some(&mut livre), Some(&mut total), None) }.ok()?;
    Some((livre, total))
}
/// O destaque da loja: o primeiro das melhores notas que a pessoa não tem; sem nenhum, o
/// primeiro da lista.
pub fn destaque_da_loja(ui: &UiState, lib: Option<&Library>) -> Option<u32> {
    let grupo = &ui.xbox_grupos.iter().find(|g| g.0 == Prateleira::Melhores)?.1;
    lib.and_then(|l| grupo.iter().copied().find(|&i| (i as usize) < l.len() && l.source[i as usize] == Source::Catalogue)).or_else(|| grupo.first().copied())
}

/* ------------------------------------------------------------------ */
/* Navegação                                                           */
/* ------------------------------------------------------------------ */

/// O que o menu do bloco (Options no console, Start aqui) oferece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opcao { Abrir, Pagina, Fechar, Lista, Video, Som }

fn opcoes(ui: &UiState, aberto: bool) -> Vec<(Opcao, String)> {
    let mut v = vec![(Opcao::Abrir, if aberto { "Retomar jogo".to_string() } else { "Jogar".into() }), (Opcao::Pagina, "Ir para a página do jogo".into())];
    if aberto { v.push((Opcao::Fechar, "Fechar jogo".into())); }
    v.push((Opcao::Lista, format!("Mostrar: {}", ui.prateleira.andar(1).nome())));
    if ui.ps5_video == VideoFundo::Trailer {
        v.push((Opcao::Video, if ui.ps5_video_parado { "Tocar o trailer" } else { "Parar o trailer" }.into()));
        v.push((Opcao::Som, if ui.ps5_video_som { "Tirar o som do trailer" } else { "Ouvir o trailer" }.into()));
    }
    v
}

/// Os apps do PC que são de vídeo, música e navegação, na ordem desta lista.
const DE_MIDIA: [&str; 24] = [
    "netflix", "prime video", "disney+", "youtube", "spotify", "globoplay", "max", "hbo max", "crunchyroll", "apple tv", "apple music", "paramount+",
    "pluto tv", "twitch", "deezer", "tidal", "plex", "kodi", "stremio", "vlc media player", "google chrome", "microsoft edge", "firefox", "brave",
];
pub(crate) fn apps_de_midia(apps: &[crate::painel_pc::App]) -> Vec<usize> {
    let nomes: Vec<String> = apps.iter().map(|a| a.nome.to_lowercase()).collect();
    DE_MIDIA.iter().filter_map(|m| nomes.iter().position(|n| n == m || (m.len() > 4 && n.starts_with(m)))).collect()
}

/// O foco de volta à faixa, no bloco em que ela está.
fn a_faixa(ui: &mut UiState) {
    let (n, base, midia) = (ui.home_count, ui.ps5.base, ui.ps5.midia);
    let c = &mut ui.console;
    (c.row, c.selected) = if midia { (MIDIA, ui.ps5.midia_sel.min(ui.ps5.midia_apps.len())) } else {
        match base {
            FILEIRA if n > 0 => (FILEIRA, c.pick.min(n - 1)),
            LOJA | MAIS => (base, 0),
            _ => (BEMVINDO, 0),
        }
    };
}

/// De que jogo é a página: o da fileira (nos outros blocos, o último dela, que fica por baixo).
/// Com o centro de controle por cima, o de onde a pessoa saiu.
pub fn destaque(ui: &UiState) -> u32 {
    let c = &ui.console;
    if c.page != Page::Home && !ui.running_name.is_empty() && ui.home_running != u32::MAX { return ui.home_running; }
    let n = if c.page != Page::Home { ui.ps5.volta_sel } else if c.row == FILEIRA { c.selected } else { c.pick };
    ui.home_games[n.min(ui.home_count.saturating_sub(1))]
}

/// Saiu do Início: a próxima visita põe o foco de novo onde ele estava.
pub fn sair(ui: &mut UiState) {
    ui.ps5.entrou = false;
}

/// O Início acabou de aparecer: o foco vai para o bloco de onde a pessoa saiu. Na primeira vez
/// da sessão, as boas-vindas, como o console ao ligar (ou o jogo, se há um aberto). Espera a
/// biblioteca chegar, mas não tira o foco de quem já apertou alguma coisa.
pub fn chegar(ui: &mut UiState, apertou: bool) {
    crate::ps5ish::conferir_midia(ui);
    let n = ui.home_count;
    if !ui.ps5.entrou {
        if n > 0 || apertou {
            if matches!(ui.console.row, TOPO | BEMVINDO) {
                if ui.ps5.volta == NENHUMA && ui.home_running != u32::MAX { (ui.ps5.volta, ui.ps5.volta_sel) = (FILEIRA, 0); }
                ui.ps5.base = match ui.ps5.volta { NENHUMA => BEMVINDO, v => v };
                if n > 0 { ui.console.pick = ui.ps5.volta_sel.min(n - 1); }
                a_faixa(ui);
            }
            ui.ps5.entrou = true;
        } else if ui.console.row == TOPO {
            (ui.console.row, ui.console.selected) = (BEMVINDO, 0);
        }
    }
    if n == 0 && matches!(ui.console.row, FILEIRA | BOTOES | OPCOES) { (ui.console.row, ui.console.selected) = (BEMVINDO, 0); }
}

/// Um passo do controle no Início. `menu`: o Start. `aberto`: o jogo da página é o que está
/// rodando.
pub fn passo(ui: &mut UiState, i: Input, menu: bool, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    ui.console.cheia = false;
    let n = ui.home_count;
    // A lista pode ter mudado de tamanho desde o último aperto: o foco fica num bloco que existe.
    match ui.console.row {
        FILEIRA | BOTOES | OPCOES if n == 0 => (ui.console.row, ui.console.selected) = (BEMVINDO, 0),
        FILEIRA => ui.console.selected = ui.console.selected.min(n - 1),
        BOTOES | OPCOES => ui.console.pick = ui.console.pick.min(n - 1),
        MIDIA => ui.console.selected = ui.console.selected.min(ui.ps5.midia_apps.len()),
        TOPO => ui.console.selected = ui.console.selected.min(PERFIL),
        _ => {}
    }
    // O mouse trocou para a Mídia sem a lista dos apps: ela é pedida uma vez.
    if ui.ps5.midia && ui.pc.apps.is_empty() && !ui.ps5.pediu_apps {
        ui.ps5.pediu_apps = true;
        return Action::ListaDeApps;
    }
    if menu {
        if matches!(ui.console.row, OPCOES | MENU) { return voltar(ui); }
        if ui.console.row != FILEIRA { return Action::Settings; }
        (ui.console.pick, ui.console.row, ui.console.selected) = (ui.console.selected, OPCOES, 0);
        return Action::None;
    }
    if i.back { return voltar(ui); }
    let linha = ui.console.row;
    if !matches!(linha, MENU | OPCOES) {
        // LB e RB trocam de aba; LT e RT, a lista que a faixa mostra.
        if i.tab_prev || i.tab_next { return trocar_de_aba(ui, i.tab_next); }
        let lista = i.filter_next as i8 - i.filter_prev as i8;
        if lista != 0 && !ui.ps5.midia {
            ui.console.pick = 0;
            (ui.console.row, ui.console.selected) = if n > 0 { (FILEIRA, 0) } else { (BEMVINDO, 0) };
            return Action::Prateleira(lista);
        }
    }
    let anda = |sel: usize, fim: usize| sel.saturating_add(i.right as usize).min(fim).saturating_sub(i.left as usize);
    let desce = |sel: usize, fim: usize| sel.saturating_add(i.down as usize).min(fim).saturating_sub(i.up as usize);
    match linha {
        TOPO => {
            ui.console.selected = anda(ui.console.selected, PERFIL);
            if i.down > 0 {
                a_faixa(ui);
            } else if i.accept {
                match ui.console.selected {
                    ABA_JOGOS => return trocar_de_aba(ui, false),
                    ABA_MIDIA => return trocar_de_aba(ui, true),
                    BUSCA => return Action::Buscar,
                    AJUSTES => return Action::Settings,
                    _ => (ui.console.row, ui.console.selected) = (MENU, 0),
                }
            }
        }
        MENU => {
            ui.console.selected = desce(ui.console.selected, ITENS_DO_MENU.len() - 1);
            if i.accept {
                let qual = ui.console.selected;
                (ui.console.row, ui.console.selected) = (TOPO, PERFIL);
                return match qual {
                    0 => Action::Profile,
                    1 => Action::Friends,
                    2 => Action::Downloads,
                    3 => todos_os_apps(ui),
                    _ => {
                        ui.console.open(Page::Power);
                        ui.console.energia_do_inicio = true;
                        Action::None
                    }
                };
            }
        }
        OPCOES => {
            let lista = opcoes(ui, aberto);
            ui.console.selected = desce(ui.console.selected, lista.len() - 1);
            if i.accept {
                let (qual, pick) = (lista[ui.console.selected].0, ui.console.pick);
                (ui.console.row, ui.console.selected) = (FILEIRA, pick);
                return match qual {
                    Opcao::Abrir if aberto => Action::Resume,
                    Opcao::Abrir => Action::Jogar(pick),
                    Opcao::Pagina => Action::Game(pick),
                    Opcao::Fechar => {
                        ui.console.open(Page::Confirm(PowerAction::CloseGame));
                        ui.console.direto_do_inicio = true;
                        Action::None
                    }
                    Opcao::Lista => Action::Prateleira(1),
                    Opcao::Video => Action::VideoTocar,
                    Opcao::Som => Action::VideoSom,
                };
            }
        }
        BOTOES => {
            ui.console.selected = anda(ui.console.selected, 1);
            let pick = ui.console.pick;
            if i.up > 0 {
                (ui.console.row, ui.console.selected) = (FILEIRA, pick);
            } else if i.down > 0 {
                return Action::Game(pick);
            } else if i.accept {
                match ui.console.selected {
                    0 if aberto => return Action::Resume,
                    0 => return Action::Jogar(pick),
                    _ => (ui.console.row, ui.console.selected) = (OPCOES, 0),
                }
            }
        }
        WIDGETS => return passo_dos_cartoes(ui, i),
        MIDIA => {
            let fim = ui.ps5.midia_apps.len();
            let sel = anda(ui.console.selected, fim);
            (ui.console.selected, ui.ps5.midia_sel) = (sel, sel);
            if i.up > 0 {
                (ui.console.row, ui.console.selected) = (TOPO, ABA_MIDIA);
            } else if i.accept {
                let Some(&app) = ui.ps5.midia_apps.get(sel) else { return todos_os_apps(ui) };
                // O app nasce por cima, e o Tungsten volta para esta aba.
                ui.console_previous = Screen::Console;
                return Action::AbrirApp(app);
            }
        }
        _ => {
            /* A FAIXA INTEIRA É UMA LINHA SÓ: a loja, as boas-vindas, os jogos e a biblioteca. */
            let fim = n + JOGO_0;
            let aqui = match linha { LOJA => 0, MAIS => fim, FILEIRA => ui.console.selected + JOGO_0, _ => 1 };
            let aqui = anda(aqui, fim);
            na_vaga(ui, aqui);
            let c = &mut ui.console;
            if i.up > 0 {
                (c.row, c.selected) = (TOPO, ABA_JOGOS);
            } else if i.down > 0 || i.accept || i.alternate {
                match c.row {
                    FILEIRA if i.accept && aberto => return Action::Resume,
                    FILEIRA if i.accept => return Action::Jogar(c.selected),
                    FILEIRA => return Action::Game(c.selected),
                    MAIS => return Action::Library,
                    LOJA => return Action::Catalogue,
                    _ => (c.row, c.selected) = (WIDGETS, if i.accept || i.down > 0 { 0 } else { PILULA }),
                }
            }
        }
    }
    Action::None
}

/// Só nas capturas (`--xbox-foco linha,posição[,o quê]`): põe o foco num lugar do Início. O
/// quê: 1 com um jogo aberto de mentira, 2 na aba Mídia. No centro de controle, a linha é 0 a
/// barra, 1 os cartões e 2 em diante os painéis.
pub fn por_foco(ui: &mut UiState, lib: &Library, onde: &str) {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    if v(2) == 1 && ui.home_count > 1 {
        ui.home_running = ui.home_games[1];
        ui.running_target = lib.target(ui.home_running as usize).to_string();
        ui.running_name = lib.title(ui.home_running as usize).to_string();
        ui.conquistas_estado = Some(Ok(()));
    }
    if crate::ps5_guia::no_controle(ui) { return crate::ps5_guia::por_foco(ui, v(0), v(1)); }
    ui.ps5.midia = v(2) == 2;
    (ui.console.row, ui.console.selected, ui.ps5.entrou) = (v(0), v(1), true);
    if v(0) == FILEIRA { ui.console.pick = v(1); }
}

/// O foco no bloco `k` da faixa.
fn na_vaga(ui: &mut UiState, k: usize) {
    let fim = ui.home_count + JOGO_0;
    let c = &mut ui.console;
    (c.row, c.selected) = match k {
        0 => (LOJA, 0),
        1 => (BEMVINDO, 0),
        k if k >= fim => (MAIS, 0),
        k => (FILEIRA, k - JOGO_0),
    };
    if c.row == FILEIRA { c.pick = c.selected; }
}

/// O B: um degrau para trás. Na faixa, ao primeiro jogo.
fn voltar(ui: &mut UiState) -> Action {
    match ui.console.row {
        MENU => (ui.console.row, ui.console.selected) = (TOPO, PERFIL),
        WIDGETS => (ui.console.row, ui.console.selected) = (BEMVINDO, 0),
        OPCOES | BOTOES => (ui.console.row, ui.console.selected) = (FILEIRA, ui.console.pick),
        TOPO => a_faixa(ui),
        MIDIA => (ui.console.selected, ui.ps5.midia_sel) = (0, 0),
        _ => {
            ui.console.pick = 0;
            na_vaga(ui, if ui.home_count > 0 { JOGO_0 } else { 1 });
        }
    }
    Action::None
}

fn trocar_de_aba(ui: &mut UiState, midia: bool) -> Action {
    if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
    ui.ps5.midia = midia;
    a_faixa(ui);
    if midia && ui.pc.apps.is_empty() {
        ui.ps5.pediu_apps = true;
        return Action::ListaDeApps;
    }
    Action::None
}

/// A lista de todos os apps, aberta direto do Início: o B dela volta para cá.
fn todos_os_apps(ui: &mut UiState) -> Action {
    ui.console_previous = Screen::Console;
    ui.console.open(Page::Apps);
    ui.console.direto_do_inicio = true;
    Action::ListaDeApps
}

pub(crate) fn nos_ajustes(ui: &mut UiState, qual: SettingsSection) -> Action {
    ui.settings_section = SettingsSection::ALL.iter().position(|s| *s == qual).unwrap_or(0);
    ui.settings_action = 0;
    Action::Settings
}

fn passo_dos_cartoes(ui: &mut UiState, i: Input) -> Action {
    let sel = ui.console.selected.min(PILULA);
    let mut alvo = sel;
    if sel == PILULA {
        if i.up > 0 {
            (ui.console.row, ui.console.selected) = (BEMVINDO, 0);
            return Action::None;
        }
        if i.down > 0 { alvo = 0; }
    } else {
        let (_, col, linha, alto) = CARTOES[sel];
        if i.up > 0 {
            alvo = if linha == 0 { PILULA } else { cartao_em(col, linha - 1).unwrap_or(sel) };
        } else if i.down > 0 {
            alvo = cartao_em(col, linha + alto).unwrap_or(sel);
        } else if i.right > 0 || i.left > 0 {
            // A linha por onde a pessoa vinha: atravessar um cartão alto não a perde.
            let linha = ui.ps5.linha_dos_cartoes.clamp(linha, linha + alto - 1);
            let col = (col + i.right as usize).min(3).saturating_sub(i.left as usize);
            alvo = cartao_em(col, linha).unwrap_or(sel);
        }
    }
    if alvo != sel && alvo != PILULA && (i.up > 0 || i.down > 0) { ui.ps5.linha_dos_cartoes = CARTOES[alvo].2; }
    ui.console.selected = alvo;
    if !i.accept { return Action::None; }
    if alvo == PILULA { return Action::Catalogue; }
    let abrir = |jogo: Option<u32>| jogo.map_or(Action::Catalogue, |jogo| Action::Abrir { jogo, jogar: false });
    match CARTOES[alvo].0 {
        Cartao::Amigos => Action::Friends,
        Cartao::Trofeus => Action::Profile,
        Cartao::Novidades => abrir(da_lista(ui, Prateleira::Lancamentos)),
        Cartao::Loja => abrir(ui.ps5.loja_em_destaque),
        Cartao::Controle => nos_ajustes(ui, SettingsSection::Controle),
        Cartao::Biblioteca => Action::Library,
        Cartao::Downloads => Action::Downloads,
        Cartao::Disco => nos_ajustes(ui, SettingsSection::Downloads),
        Cartao::EmAlta => abrir(da_lista(ui, Prateleira::Jogados)),
        Cartao::Recente if ui.home_count > 0 => Action::Game(0),
        Cartao::Recente => Action::Library,
    }
}

/// Quantas posições a fileira em foco tem (para os testes).
#[cfg(test)]
pub(crate) fn cabem(ui: &UiState) -> usize {
    match ui.console.row {
        TOPO => 5,
        BOTOES => 2,
        FILEIRA => ui.home_count,
        MENU => ITENS_DO_MENU.len(),
        WIDGETS => PILULA + 1,
        OPCOES => opcoes(ui, false).len(),
        MIDIA => ui.ps5.midia_apps.len() + 1,
        _ => 1,
    }
}

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

/// Onde o bloco `k` da faixa fica com o foco em `foco`: (x, lado). O em foco tem 168 e fica
/// sempre no mesmo lugar; os outros, 105, a cada 114.
pub(crate) fn bloco(k: usize, foco: usize) -> (f32, f32) {
    let d = k as f32 - foco as f32;
    if k == foco { (172.0, 168.0) } else if k < foco { (50.0 + 114.0 * (d + 1.0), 105.0) } else { (358.0 + 114.0 * (d - 1.0), 105.0) }
}

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| inicio_exato(&mut Tela { list, atlas, fonts, ui, r: regua(w, h) }, lib, w, h, false));
}

/// `fundo`: o Início está atrás do centro de controle, e nada dele tem o foco.
pub(crate) fn inicio_exato(t: &mut Tela, lib: &Library, w: f32, h: f32, fundo: bool) {
    let ui = t.ui;
    let e = &ui.ps5;
    let (linha, n) = if fundo { (usize::MAX, ui.home_count) } else { (ui.console.row, ui.home_count) };
    let (rw, s) = (t.r.w, t.r.s);
    let jogo = Some(ui.home_feature as usize).filter(|&i| i < lib.len());
    let intro = if fundo || (ui.motion.reduced && e.abertura_fixa.is_none()) { FAZ_TEMPO } else { e.intro_t };
    let nova = e.pagina_t;

    /* ---------------- o fundo ---------------- */
    if e.midia {
        t.list.fundo_diagonal(w, h, argb(0xff2a2e37), argb(0xff07080b));
    } else {
        arte(t, w, h);
        match e.base {
            LOJA => t.list.fundo_diagonal(w, h, argb(0xff16181d), argb(0xff020205)),
            // A biblioteca em foco: a foto da grade acende por cima em 0,4 s.
            MAIS => t.fundo_da_grade(trecho(nova, 0.0, 0.4)),
            // Nas boas-vindas a arte fica mais escura, para os cartões.
            BEMVINDO => t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.35), 0.0),
            _ => {}
        }
    }

    /* ---------------- a abertura ---------------- */
    // Até ela sumir, a dash espera.
    if !fundo && e.abertura_t < ABERTURA {
        abertura(t, w, h, e.abertura_t);
        return;
    }

    /* Com o foco nos cartões a página sobe: a faixa sai pelo alto e fica o bloco pequeno, como
     * em toda página do console. */
    let sobe = if e.midia || e.base != BEMVINDO { 0.0 } else { e.desce.agora(ROLAR) };
    let faixa = t.list.mark();
    alto(t, linha);
    if e.midia { faixa_da_midia(t, linha); } else { faixa_dos_jogos(t, lib, linha, intro); }

    /* ---------------- o nome, ao lado do bloco em foco ---------------- */
    let at = t.list.mark();
    let largo = rw - 620.0;
    if e.midia {
        let nome = e.midia_apps.get(e.midia_sel).and_then(|&k| ui.pc.apps.get(k)).map_or("Todos os apps", |a| a.nome.as_str());
        t.diz_ate(F30, 357.0, 264.0, nome, largo, TEXTO);
    } else {
        match e.base {
            LOJA => { t.diz(F30, 357.0, 264.0, "PlayStation Store", TEXTO); }
            MAIS => { t.diz(F30, 357.0, 264.0, "Biblioteca de jogos", TEXTO); }
            BEMVINDO => { t.diz(F30, 357.0, 264.0, "Boas-vindas", TEXTO); }
            _ => if let Some(i) = jogo { t.nome_com_etiqueta(lib, i, 357.0, 264.0, largo); },
        }
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(intro, 0.8, 0.1));
    if sobe > 0.0 {
        // As capas não esmaecem: a faixa sai pelo alto da tela.
        t.list.shift_fade(faixa, 0.0, -320.0 * sobe * s, 1.0 - sobe);
        let at = t.list.mark();
        t.placa(ic::LADRILHOS, 48.0, 48.0, 80.0);
        t.diz(F30, 172.0, 88.0, "Boas-vindas", TEXTO);
        t.list.shift_fade(at, 0.0, 0.0, sobe);
    }

    /* ---------------- a página ---------------- */
    let at = t.list.mark();
    if e.midia {
        pagina_da_midia(t, linha);
    } else {
        match e.base {
            LOJA => fileira_da_loja(t, lib),
            MAIS => previa_de_todos(t, lib),
            BEMVINDO => cartoes(t, lib, linha == WIDGETS, sobe),
            _ => if let Some(i) = jogo { pagina_do_jogo(t, lib, i, linha) },
        }
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(e.tela_t, 0.0, ACENDER) * trecho(intro, 0.6, 0.4));

    if n == 0 && !e.midia && ui.prateleira != Prateleira::Recentes && e.base != MAIS {
        t.diz(F24, 480.0, 178.0, "Esta lista ainda está chegando da Steam.", TEXTO);
    }
    if linha == MENU { menu(t, w, h); }
    if linha == OPCOES { menu_do_bloco(t, w, h); }
}

/// As abas, a busca, os ajustes, a foto e a hora.
fn alto(t: &mut Tela, linha: usize) {
    let ui = t.ui;
    let (rw, s) = (t.r.w, t.r.s);
    let midia = ui.ps5.midia;
    let foco = (linha == TOPO).then_some(ui.console.selected).or((linha == MENU).then_some(PERFIL));
    let cy = 63.0;
    let jogos = if ui.prateleira == Prateleira::Recentes { "Jogos" } else { ui.prateleira.nome() };
    let mut x = 93.0;
    for (n, nome) in [jogos, "Mídia"].into_iter().enumerate() {
        let aberta = (n == 1) == midia;
        let k = if aberta { N35 } else { F38 };
        let tw = t.mede(k, nome);
        let on = foco == Some(n);
        if on {
            t.ret(x - 22.0, cy - 32.0, tw + 44.0, 64.0, 32.0, alpha(BRANCO, 0.10));
            t.anel(x - 22.0, cy - 32.0, tw + 44.0, 64.0, 2.0, 34.0, 3.0);
        }
        t.diz(k, x, cy, nome, if aberta || on { BRANCO } else { alpha(TEXTO, 0.55) });
        t.list.alvo_agir((x - 30.0) * s, (cy - 34.0) * s, (tw + 60.0) * s, 68.0 * s, |ui, n| {
            ui.ps5.midia = n == 1;
            (ui.console.row, ui.console.selected) = (TOPO, n);
        }, n);
        x += tw + 83.0;
    }
    let ir: fn(&mut UiState, usize) = |ui, i| {
        if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
        (ui.console.row, ui.console.selected) = (TOPO, i);
    };
    for (n, cx, g, nome) in [(BUSCA, rw - 549.0, ic::LUPA, "Buscar"), (AJUSTES, rw - 445.0, ic::ENGRENAGEM, "Configurações")] {
        t.botao_do_alto(g, cx, cy, nome, foco == Some(n));
        t.list.alvo_foco((cx - 34.0) * s, (cy - 34.0) * s, 68.0 * s, 68.0 * s, foco == Some(n), ir, n);
    }
    let cx = rw - 341.0;
    t.minha_foto(cx - 24.0, cy - 24.0, 48.0);
    let on = foco == Some(PERFIL);
    if on {
        t.anel(cx - 24.0, cy - 24.0, 48.0, 48.0, 6.0, 30.0, 3.0);
        let nome = ui.gamertag.as_deref().unwrap_or("Menu");
        let tw = t.mede(F21, nome);
        t.diz(F21, cx - tw * 0.5, cy + 50.0, nome, TEXTO);
    }
    t.bolinha_da_conta(cx + 18.0, cy + 18.0);
    t.list.alvo_foco((cx - 34.0) * s, (cy - 34.0) * s, 68.0 * s, 68.0 * s, on, ir, PERFIL);
    t.hora();
}

fn faixa_dos_jogos(t: &mut Tela, lib: &Library, linha: usize, intro: f32) {
    let ui = t.ui;
    let e = &ui.ps5;
    let (rw, s, n) = (t.r.w, t.r.s, ui.home_count);
    let fim = n + JOGO_0;
    let pos = e.pos.agora(ANDAR).clamp(0.0, fim as f32);
    let (a, z) = (pos.floor() as usize, pos.ceil() as usize);
    let f = pos - a as f32;
    let onde = |k: usize| {
        let ((xa, la), (xz, lz)) = (bloco(k, a), bloco(k, z));
        (mix(xa, xz, f), mix(la, lz, f))
    };
    /* A ENTRADA: a faixa inteira chega da direita em meio segundo, e cada bloco cresce de
     * nada ao tamanho dele, um décimo depois do outro. */
    let desliza = 600.0 * (1.0 - seno_entrando(trecho(intro, 0.0, 0.5)));
    let y = 126.0;
    let na_faixa = matches!(linha, FILEIRA | LOJA | MAIS | BEMVINDO);
    let foco = match e.base { LOJA => 0, MAIS => fim, BEMVINDO => 1, _ => (if linha == FILEIRA { ui.console.selected } else if ui.console.page == Page::Home { ui.console.pick } else { e.volta_sel }) + JOGO_0 };
    let ao_bloco: fn(&mut UiState, usize) = |ui, k| { ui.ps5.midia = false; na_vaga(ui, k); };
    for k in 0..=fim {
        let (x, d) = onde(k);
        let x = x + desliza;
        if x + d < -10.0 || x > rw + 10.0 { continue; }
        let at = t.list.mark();
        match k {
            0 => t.placa_da_loja(x, y, d),
            1 => t.placa(ic::LADRILHOS, x, y, d),
            k if k == fim => t.placa(ic::GRADE, x, y, d),
            k => {
                let i = ui.home_games[k - JOGO_0] as usize;
                if i >= lib.len() { continue; }
                t.capa(lib, i, x, y, d, d, d * 25.0 / 168.0);
                let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
                if baixando <= 100 {
                    let (m, th) = (d * 0.12, 5.0);
                    t.ret(x + m, y + d - m - th, d - m * 2.0, th, th * 0.5, argb(0xa0000000));
                    t.ret(x + m, y + d - m - th, ((d - m * 2.0) * baixando as f32 / 100.0).max(th), th, th * 0.5, BRANCO);
                }
                // O jogo aberto leva o ponto verde no canto.
                if ui.home_running as usize == i && !ui.running_name.is_empty() {
                    t.ret(x + d - 23.0, y + 9.0, 14.0, 14.0, 7.0, alpha(PRETO, 0.6));
                    t.ret(x + d - 21.0, y + 11.0, 10.0, 10.0, 5.0, VERDE);
                }
            }
        }
        if k == foco && na_faixa {
            t.clarao(x, y, d, d, d * 25.0 / 168.0);
            t.anel(x, y, d, d, 5.0, (d + 10.0) * 28.0 / 180.0, 3.0);
        }
        t.list.alvo_foco(x * s, y * s, d * s, d * s, k == foco && na_faixa, ao_bloco, k);
        let comeco = 0.06 * k as f32;
        let (cresce, aparece) = (seno(trecho(intro, comeco, 0.6)), trecho(intro, comeco, 0.1));
        if cresce < 1.0 { t.list.scale_from(at, (x + d * 0.5) * s, y * s, cresce); }
        if aparece < 1.0 { t.list.shift_fade(at, 0.0, 0.0, aparece); }
    }
}

/// Embaixo, à esquerda o logotipo e os botões; à direita, quanto já jogou; no pé, os cartões
/// da página do jogo aparecendo pela metade.
fn pagina_do_jogo(t: &mut Tela, lib: &Library, i: usize, linha: usize) {
    let ui = t.ui;
    let (s, nova) = (t.r.s, ui.ps5.pagina_t);
    let aberto = !ui.running_name.is_empty() && ui.home_running as usize == i;
    // O que muda com o foco: o texto troca de uma vez e acende; os botões não saltam.
    let at = t.list.mark();
    corpo_do_jogo(t, lib, i, 0.0, ui.home_info.as_ref().map_or("", |f| f.description.as_str()));
    let y = 845.0 + t.r.h - 1080.0;
    let rotulo = if aberto { "Retomar jogo" } else { layout::acoes_ficha(lib, i, ui).rotulo };
    let (f0, f1) = (linha == BOTOES && ui.console.selected == 0, linha == BOTOES && ui.console.selected == 1);
    let pw = t.pilula(172.0, y, rotulo, f0);
    let ao_botao: fn(&mut UiState, usize) = |ui, i| {
        if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
        (ui.console.row, ui.console.selected) = (BOTOES, i);
    };
    t.list.alvo_foco(172.0 * s, y * s, pw * s, 72.0 * s, f0, ao_botao, 0);
    let bx = 172.0 + pw + 18.0;
    t.bola(bx, y, 72.0, ic::PONTOS, "", f1);
    t.list.alvo_foco(bx * s, y * s, 72.0 * s, 72.0 * s, f1, ao_botao, 1);
    cartoes_do_jogo(t, lib, i, 982.0 + t.r.h - 1080.0, None);
    let p = trecho(nova, 0.25, 0.25);
    t.list.shift_fade(at, 0.0, (1.0 - p) * 24.0 * s, p);
}

/// A loja em foco: os jogos em alta e os lançamentos, já à vista.
fn fileira_da_loja(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let at = t.list.mark();
    let mut y = 402.0;
    for (qual, jogos) in ui.xbox_grupos.iter().take(2) {
        t.diz(F24, 172.0, y, qual.nome(), TEXTO);
        for (k, &g) in jogos.iter().enumerate() {
            let i = g as usize;
            let x = 172.0 + k as f32 * 402.0;
            if x > t.r.w || i >= lib.len() { continue; }
            let (cy, d) = (y + 40.0, 370.0);
            t.capa(lib, i, x, cy, d, d, 0.0);
            t.list.shade(x * t.r.s, (cy + 230.0) * t.r.s, d * t.r.s, 140.0 * t.r.s, argb(0xe0000000), 0.0);
            t.preco_ou_posse(lib, i, x + 24.0, cy + 336.0, d - 48.0);
        }
        y += 500.0;
    }
    if ui.xbox_grupos.is_empty() { t.diz(F24, 172.0, y, "O catálogo ainda está chegando.", alpha(TEXTO, 0.6)); }
    t.list.shift_fade(at, 0.0, 0.0, trecho(ui.ps5.pagina_t, 0.1, 0.4) * 0.85);
}

/// Com a biblioteca em foco, a grade aparece embaixo, já nos últimos jogados.
fn previa_de_todos(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let g = Medidas::de(t.r.w);
    let at = t.list.mark();
    t.diz(F24, 172.0, 390.0, &format!("Instalados: {}", ui.home_installed), TEXTO);
    let ordem = "Ordenar por: Jogados recentemente";
    let ow = t.mede(F24, ordem);
    t.diz(F24, t.r.w - 174.0 - ow, 390.0, ordem, TEXTO);
    for k in 0..ui.home_count.min(15) {
        let i = ui.home_games[k] as usize;
        if i >= lib.len() { continue; }
        t.capa(lib, i, g.x + (k % 5) as f32 * g.passo, 430.0 + (k / 5) as f32 * g.passo, g.lado, g.lado, 0.0);
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(ui.ps5.pagina_t, 0.0, 0.4));
}

/* ---------------- a aba Mídia ---------------- */

fn faixa_da_midia(t: &mut Tela, linha: usize) {
    let ui = t.ui;
    let (rw, s) = (t.r.w, t.r.s);
    let e = &ui.ps5;
    let sel = e.midia_sel.min(e.midia_apps.len());
    for k in 0..=e.midia_apps.len() {
        let (x, d) = bloco(k, sel);
        if x + d < -10.0 || x > rw + 10.0 { continue; }
        let y = 126.0;
        match e.midia_apps.get(k).and_then(|&a| ui.pc.apps.get(a)) {
            Some(a) => {
                t.fundo_da_placa(x, y, d);
                if a.slot >= 0 {
                    let g = d * 0.56;
                    t.list.icon((x + (d - g) * 0.5) * s, (y + (d - g) * 0.5) * s, g * s, g * s, a.slot as u32, 8.0 * s);
                } else {
                    t.icone(ic::TELA, x + d * 0.5, y + d * 0.5, d * 0.45, BRANCO);
                }
            }
            None => t.placa(ic::APPS, x, y, d),
        }
        let foco = k == sel && linha == MIDIA;
        if foco { t.anel(x, y, d, d, 5.0, (d + 10.0) * 28.0 / 180.0, 3.0); }
        t.list.alvo_foco(x * s, y * s, d * s, d * s, foco, |ui, k| { ui.ps5.midia_sel = k; (ui.console.row, ui.console.selected) = (MIDIA, k); }, k);
    }
}

fn pagina_da_midia(t: &mut Tela, linha: usize) {
    let ui = t.ui;
    let e = &ui.ps5;
    let s = t.r.s;
    let app = e.midia_apps.get(e.midia_sel).and_then(|&k| ui.pc.apps.get(k));
    if e.midia_apps.is_empty() {
        let recado = if ui.pc.carregando || ui.pc.apps.is_empty() { "Lendo os apps do PC…" } else { "Nenhum app de vídeo ou música instalado neste PC." };
        t.diz(F30, 172.0, 700.0, recado, TEXTO);
    } else if let Some(a) = app {
        t.diz_ate(F60, 172.0, 716.0, &a.nome, 1100.0, BRANCO);
    } else {
        t.diz(F60, 172.0, 716.0, "Todos os apps", BRANCO);
    }
    let pw = t.pilula(172.0, 845.0 + t.r.h - 1080.0, if app.is_some() { "Abrir" } else { "Ver a lista" }, false);
    t.list.alvo_foco(172.0 * s, (845.0 + t.r.h - 1080.0) * s, pw * s, 72.0 * s, linha == MIDIA, |ui, _| (ui.console.row, ui.console.selected) = (MIDIA, ui.ps5.midia_sel), 0);
}

/* ---------------- as boas-vindas ---------------- */

const CARTAO: Color = [0.055, 0.071, 0.094, 0.94];

fn cartoes(t: &mut Tela, lib: &Library, foco: bool, sobe: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let at = t.list.mark();
    let lado = ui.ps5.lado.agora(ROLAR);
    // A pílula de cima.
    let texto = "Ver os lançamentos do mês";
    let pw = t.mede(F21, texto) + 86.0;
    t.ret(180.0, 448.0, pw, 55.0, 27.5, argb(0xd010141b));
    t.icone(ic::COMETA, 208.0, 475.5, 28.0, AMARELO);
    t.diz(F21, 236.0, 475.5, texto, AMARELO);
    let na_pilula = foco && ui.console.selected == PILULA;
    if na_pilula { t.anel(180.0, 448.0, pw, 55.0, 5.0, 32.0, 3.0); }
    let ao_cartao: fn(&mut UiState, usize) = |ui, k| {
        if k < PILULA { ui.ps5.linha_dos_cartoes = CARTOES[k].2; }
        (ui.console.row, ui.console.selected) = (WIDGETS, k);
    };
    t.list.alvo_foco(180.0 * s, 448.0 * s, pw * s, 55.0 * s, na_pilula, ao_cartao, PILULA);
    let corre = t.list.mark();
    for (k, (qual, col, linha, alto)) in CARTOES.into_iter().enumerate() {
        let (x, y) = (180.0 + col as f32 * 528.0, 528.0 + linha as f32 * 176.0);
        if x - lado > t.r.w || x + 504.0 - lado < 0.0 { continue; }
        let h = 152.0 + (alto - 1) as f32 * 176.0;
        t.ret(x, y, 504.0, h, 14.0, CARTAO);
        cartao(t, lib, qual, x, y, h);
        let on = foco && ui.console.selected == k;
        if on { t.anel(x, y, 504.0, h, 5.0, 18.0, 3.0); }
        // Fora da tela, o mouse não o alcança.
        if x - lado + 40.0 < t.r.w { t.list.alvo_foco(x * s, y * s, 504.0 * s, h * s, on, ao_cartao, k); }
    }
    t.list.shift_fade(corre, -lado * s, 0.0, 1.0);
    let p = trecho(ui.ps5.pagina_t, 0.1, 0.3);
    t.list.shift_fade(at, 0.0, ((1.0 - p) * 24.0 - 128.0 * sobe + (t.r.h - 1080.0)) * s, p);
}

/// O alto de um cartão: o ícone, o nome e o valor à direita.
fn topo(t: &mut Tela, x: f32, y: f32, g: char, nome: &str, valor: &str) {
    t.icone(g, x + 36.0, y + 36.0, 29.0, BRANCO);
    t.diz(N20, x + 60.0, y + 36.0, nome, BRANCO);
    if !valor.is_empty() {
        let vw = t.mede(N20, valor);
        t.diz(N20, x + 487.0 - vw, y + 36.0, valor, BRANCO);
    }
}

fn cartao(t: &mut Tela, lib: &Library, qual: Cartao, x: f32, y: f32, h: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let fraco = alpha(TEXTO, 0.62);
    match qual {
        Cartao::Amigos => {
            let online: Vec<_> = ui.social.retrato.amigos.iter().filter(|a| a.online).collect();
            topo(t, x, y, ic::AMIGOS, "Amigos online", &if online.is_empty() { String::new() } else { online.len().to_string() });
            if online.is_empty() {
                let recado = if ui.gamertag.is_none() { "Entre na conta do Xbox para ver os amigos" }
                    else if ui.social.retrato.amigos.is_empty() { "A lista de amigos está chegando…" }
                    else { "Ninguém online agora" };
                t.diz_ate(F21, x + 20.0, y + 97.0, recado, 464.0, fraco);
                return;
            }
            let vw = t.mede(N20, &online.len().to_string());
            t.ret(x + 487.0 - vw - 26.0, y + 30.0, 15.0, 15.0, 7.5, VERDE);
            for (k, a) in online.iter().take(5).enumerate() {
                let ax = x + 15.0 + k as f32 * 96.0;
                t.foto_do_amigo(&a.foto, &a.gamertag, ax, y + 64.0, 40.0);
                t.diz_ate(F18, ax, y + 124.0, &a.gamertag, 88.0, fraco);
            }
        }
        Cartao::Trofeus => {
            let r = ui.ps5.resumo.get();
            let total = r.map_or(0, |r| r.obtidos);
            topo(t, x, y, ic::TROFEU, "Troféus", &if total > 0 { format!("Total: {}", milhar(total)) } else { String::new() });
            match r.filter(|r| r.obtidos > 0) {
                Some(r) => t.quatro_tacas(x + 36.0, y + 101.0, 120.0, r.tacas, false),
                None => {
                    // Com a conta entrada e a conta das taças ainda na thread, é só esperar.
                    let contando = r.is_none() && !ui.xbox_xuid.is_empty();
                    t.diz_ate(F21, x + 20.0, y + 97.0, if contando { "Contando os seus troféus…" } else { "Abra o perfil para trazer as suas conquistas" }, 464.0, fraco);
                }
            }
        }
        Cartao::Novidades => {
            topo(t, x, y, ic::MEGAFONE, "Novidades", "");
            match da_lista(ui, Prateleira::Lancamentos).map(|i| i as usize).filter(|&i| i < lib.len()) {
                Some(i) => {
                    t.capa(lib, i, x + 368.0, y + 16.0, 120.0, 120.0, 4.0);
                    t.diz_ate(N20, x + 20.0, y + 91.0, lib.title(i), 336.0, BRANCO);
                    t.diz(F21, x + 20.0, y + 121.0, "Acabou de sair", TEXTO);
                }
                None => { t.diz_ate(F21, x + 20.0, y + 97.0, "Os lançamentos ainda estão chegando", 464.0, fraco); }
            }
        }
        Cartao::Loja | Cartao::EmAlta => {
            let loja = qual == Cartao::Loja;
            let jogo = if loja { destaque_da_loja(ui, Some(lib)) } else { da_lista(ui, Prateleira::Jogados) }.map(|i| i as usize).filter(|&i| i < lib.len());
            if let Some(i) = jogo {
                t.capa(lib, i, x, y, 504.0, h, 14.0);
                t.ret(x, y, 504.0, h, 14.0, alpha(PRETO, 0.18));
                t.list.shade(x * s, (y + h * 0.35) * s, 504.0 * s, h * 0.65 * s, argb(0xf0080b10), 14.0 * s);
                t.list.ramp(x * s, y * s, 504.0 * s, 74.0 * s, argb(0xb0080b10), argb(0x30080b10), 14.0 * s);
                t.diz_ate(if loja { F21 } else { N20 }, x + 20.0, y + 255.0, lib.title(i), 464.0, BRANCO);
                if loja { t.preco_ou_posse(lib, i, x + 20.0, y + 295.0, 464.0); } else { t.diz(F21, x + 20.0, y + 291.0, "O mais jogado na Steam agora", TEXTO); }
            } else {
                t.diz_ate(F21, x + 20.0, y + 97.0, "O catálogo ainda está chegando", 464.0, fraco);
            }
            if loja { topo(t, x, y, ic::PILHA, "PlayStation Store", ""); } else { topo(t, x, y, ic::TENDENCIA, "Em alta", ""); }
        }
        Cartao::Controle => {
            let b = ui.controle_bateria;
            let cor = match b { Some(b) if b.porcento <= 20 && !b.carregando => VERMELHO, Some(_) => argb(0xff16e07a), None => alpha(BRANCO, 0.28) };
            t.list.bordered((x + 16.0) * s, (y + 16.0) * s, 120.0 * s, 120.0 * s, alpha(cor, 0.0), cor, 6.0 * s, 60.0 * s);
            t.icone(ic::CONTROLE, x + 76.0, y + if b.is_some() { 68.0 } else { 76.0 }, 46.0, BRANCO);
            if b.is_some() {
                let tw = t.mede(L18, &ui.controle_bateria_txt);
                t.diz(L18, x + 76.0 - tw * 0.5, y + 106.0, &ui.controle_bateria_txt, BRANCO);
            }
            t.diz_ate(F21, x + 152.0, y + 62.0, "Controle", 336.0, TEXTO);
            t.diz_ate(F18, x + 152.0, y + 92.0, match b { Some(b) if b.carregando => "Carregando", Some(_) => "Na bateria", None => "Sem leitura da bateria" }, 336.0, fraco);
        }
        Cartao::Biblioteca => {
            topo(t, x, y, ic::GRADE, "Biblioteca de jogos", &if ui.home_installed > 0 { ui.home_installed.to_string() } else { String::new() });
            for (k, &g) in ui.home_games[..ui.home_count.min(5)].iter().enumerate() {
                if (g as usize) < lib.len() { t.capa(lib, g as usize, x + 20.0 + k as f32 * 94.0, y + 64.0, 72.0, 72.0, 6.0); }
            }
            if ui.home_count == 0 { t.diz_ate(F21, x + 20.0, y + 97.0, "Nenhum jogo ainda", 464.0, fraco); }
        }
        Cartao::Downloads => {
            topo(t, x, y, ic::BAIXAR, "Downloads", &if ui.downloads_ativos > 0 { ui.downloads_ativos.to_string() } else { String::new() });
            match ui.downloads.iter().find(|d| d.cor == 0) {
                Some(d) => {
                    t.diz_ate(F21, x + 20.0, y + 91.0, &d.titulo, 360.0, TEXTO);
                    let pw = t.mede(N20, &d.percentual);
                    t.diz(N20, x + 487.0 - pw, y + 91.0, &d.percentual, BRANCO);
                    barra(t, x + 16.0, y + 118.0, 472.0, 8.0, d.fracao, BRANCO);
                }
                None => { t.diz(F21, x + 20.0, y + 97.0, "Nada baixando", fraco); }
            }
        }
        Cartao::Disco => {
            topo(t, x, y, ic::DISCO, "Armazenamento", "");
            t.ret(x + 16.0, y + 89.0, 16.0, 16.0, 8.0, alpha(BRANCO, 0.25));
            match ui.ps5.disco {
                Some((livre, total)) if total > 0 => {
                    let texto = tamanho(livre);
                    let vw = t.mede(N20, &texto);
                    t.diz(F21, x + 42.0, y + 97.0, "Espaço livre", TEXTO);
                    t.diz(N20, x + 488.0 - vw, y + 97.0, &texto, BRANCO);
                    let usado = 1.0 - livre as f32 / total as f32;
                    t.ret(x + 16.0, y + 120.0, 472.0, 16.0, 4.0, alpha(BRANCO, 0.20));
                    t.ret(x + 16.0, y + 120.0, (472.0 * usado).max(8.0), 16.0, 4.0, argb(0xffd8dde4));
                    t.ret(x + 16.0, y + 120.0, (472.0 * usado - 10.0).max(8.0), 16.0, 4.0, AZUL);
                }
                _ => { t.diz(F21, x + 42.0, y + 97.0, "Lendo o disco…", fraco); }
            }
        }
        Cartao::Recente => {
            topo(t, x, y, ic::CONTROLE, "Jogado há pouco", "");
            match ui.home_games[..ui.home_count].first().map(|&g| g as usize).filter(|&i| i < lib.len()) {
                Some(i) => {
                    t.capa(lib, i, x + 368.0, y + 16.0, 120.0, 120.0, 4.0);
                    t.diz_ate(F21, x + 20.0, y + 91.0, lib.title(i), 336.0, TEXTO);
                    t.icone(ic::RELOGIO, x + 30.0, y + 121.0, 20.0, fraco);
                    t.diz(F18, x + 48.0, y + 121.0, &horas(lib.minutes[i]), fraco);
                }
                None => { t.diz(F21, x + 20.0, y + 97.0, "Nenhum jogo ainda", fraco); }
            }
        }
    }
}

/* ---------------- os menus ---------------- */

/// O menu da foto: o painel do console, com os ícones e a moldura que passa dele no foco.
fn menu(t: &mut Tela, w: f32, h: f32) {
    let (rw, ui) = (t.r.w, t.ui);
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.55), 0.0);
    let x = rw - 838.0;
    let linhas: Vec<LinhaDoPainel> = ITENS_DO_MENU.into_iter().map(|(nome, g)| LinhaDoPainel {
        selo: Selo::Icone(g), nome: nome.to_string(),
        valor: match nome {
            "Downloads" if ui.downloads_ativos > 0 => format!("{} em andamento", ui.downloads_ativos),
            _ => String::new(),
        },
        ..Default::default()
    }).collect();
    let nome = ui.gamertag.as_deref().unwrap_or("Menu");
    let p = Painel { x, w: 652.0, onde: Onde::Topo(126.0), max: 900.0, titulo: nome, linhas: &linhas, sel: ui.console.selected, rola: &Default::default(), lib: None, quieto: false };
    t.painel(p, |ui, i| (ui.console.row, ui.console.selected) = (MENU, i));
}

/// O menu do bloco (Start): curto, ao lado dele.
fn menu_do_bloco(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.35), 0.0);
    let aberto = !ui.running_name.is_empty() && ui.home_games.get(ui.console.pick) == Some(&ui.home_running) && ui.home_running != u32::MAX;
    let nomes: Vec<String> = opcoes(ui, aberto).into_iter().map(|o| o.1).collect();
    t.menu_curto(360.0, 126.0, &nomes, ui.console.selected, |ui, i| (ui.console.row, ui.console.selected) = (OPCOES, i));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i() -> Input { Input::default() }
    fn dash(jogos: usize) -> UiState {
        let mut ui = UiState { tema: crate::temas::Tema::Ps5ish, screen: Screen::Console, home_count: jogos, ..Default::default() };
        for k in 0..jogos { ui.home_games[k] = k as u32; }
        (ui.console.row, ui.ps5.entrou, ui.ps5.base) = (FILEIRA, true, FILEIRA);
        ui
    }
    fn anda(ui: &mut UiState, e: Input) -> Action {
        let a = passo(ui, e, false, false);
        crate::ps5ish::animar(ui, 0.016);
        a
    }

    #[test]
    fn a_faixa_e_uma_linha_so_da_loja_a_biblioteca() {
        let mut ui = dash(3);
        for esperado in [(BEMVINDO, 0), (LOJA, 0), (LOJA, 0)] {
            assert_eq!(anda(&mut ui, Input { left: 1, ..i() }), Action::None);
            assert_eq!((ui.console.row, ui.console.selected), esperado);
        }
        for esperado in [(BEMVINDO, 0), (FILEIRA, 0), (FILEIRA, 1), (FILEIRA, 2), (MAIS, 0), (MAIS, 0)] {
            anda(&mut ui, Input { right: 1, ..i() });
            assert_eq!((ui.console.row, ui.console.selected), esperado);
        }
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::Library);
        anda(&mut ui, Input { left: 1, ..i() });
        // Como no console: o A abre o jogo, para baixo é a página dele.
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::Jogar(2));
        assert_eq!(anda(&mut ui, Input { down: 1, ..i() }), Action::Game(2));
        assert_eq!(passo(&mut ui, Input { accept: true, ..i() }, false, true), Action::Resume);
    }

    #[test]
    fn subir_vai_as_abas_e_descer_volta_ao_mesmo_bloco() {
        let mut ui = dash(5);
        anda(&mut ui, Input { right: 2, ..i() });
        anda(&mut ui, Input { up: 1, ..i() });
        assert_eq!((ui.console.row, ui.console.selected), (TOPO, ABA_JOGOS));
        anda(&mut ui, Input { down: 1, ..i() });
        assert_eq!((ui.console.row, ui.console.selected), (FILEIRA, 2));
        for (casas, esperado) in [(2, Action::Buscar), (3, Action::Settings)] {
            anda(&mut ui, Input { up: 1, ..i() });
            anda(&mut ui, Input { right: casas, ..i() });
            assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), esperado);
            anda(&mut ui, Input { down: 1, ..i() });
        }
    }

    #[test]
    fn a_volta_e_no_bloco_de_onde_a_pessoa_saiu() {
        let mut ui = dash(5);
        ui.ps5.entrou = false;
        ui.console.open(Page::Home);
        chegar(&mut ui, false);
        assert_eq!(ui.console.row, BEMVINDO, "a primeira vez é nas boas-vindas");
        crate::ps5ish::animar(&mut ui, 0.016);
        anda(&mut ui, Input { right: 4, ..i() });
        assert_eq!((ui.console.row, ui.console.selected), (FILEIRA, 3));
        ui.screen = Screen::Settings;
        sair(&mut ui);
        ui.screen = Screen::Console;
        ui.console.open(Page::Home);
        chegar(&mut ui, false);
        assert_eq!((ui.console.row, ui.console.selected), (FILEIRA, 3));
    }

    #[test]
    fn os_cartoes_andam_em_grade_e_o_b_volta_a_faixa() {
        let mut ui = dash(3);
        anda(&mut ui, Input { left: 1, ..i() });
        anda(&mut ui, Input { down: 1, ..i() });
        assert_eq!((ui.console.row, CARTOES[ui.console.selected].0), (WIDGETS, Cartao::Amigos));
        anda(&mut ui, Input { down: 1, ..i() });
        // Da segunda linha, atravessando o cartão alto da loja, chega na segunda linha.
        for qual in [Cartao::Loja, Cartao::Downloads, Cartao::EmAlta] {
            anda(&mut ui, Input { right: 1, ..i() });
            assert_eq!(CARTOES[ui.console.selected].0, qual);
        }
        anda(&mut ui, Input { down: 1, ..i() });
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::Game(0));
        for _ in 0..3 { anda(&mut ui, Input { up: 1, ..i() }); }
        assert_eq!(ui.console.row, BEMVINDO);
        anda(&mut ui, Input { down: 1, ..i() });
        anda(&mut ui, Input { back: true, ..i() });
        assert_eq!(ui.console.row, BEMVINDO);
    }

    #[test]
    fn o_menu_do_perfil_chega_em_tudo_e_o_b_fecha() {
        let mut ui = dash(5);
        anda(&mut ui, Input { up: 1, ..i() });
        anda(&mut ui, Input { right: 9, ..i() });
        anda(&mut ui, Input { accept: true, ..i() });
        assert_eq!(ui.console.row, MENU);
        anda(&mut ui, Input { back: true, ..i() });
        assert_eq!((ui.console.row, ui.console.selected), (TOPO, PERFIL));
        for (n, esperado) in [Action::Profile, Action::Friends, Action::Downloads, Action::ListaDeApps].into_iter().enumerate() {
            let mut ui = dash(5);
            (ui.console.row, ui.console.selected) = (MENU, n);
            assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), esperado);
        }
        (ui.console.row, ui.console.selected) = (MENU, 4);
        anda(&mut ui, Input { accept: true, ..i() });
        assert_eq!(ui.console.page, Page::Quick, "a energia é um painel do centro de controle");
        assert!(ui.console.energia_do_inicio);
    }

    #[test]
    fn o_start_no_bloco_abre_as_opcoes_dele_e_fora_dele_os_ajustes() {
        let mut ui = dash(4);
        anda(&mut ui, Input { right: 1, ..i() });
        passo(&mut ui, i(), true, false);
        assert_eq!((ui.console.row, ui.console.pick), (OPCOES, 1));
        anda(&mut ui, Input { down: 1, ..i() });
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::Game(1));
        assert_eq!((ui.console.row, ui.console.selected), (FILEIRA, 1));
        // Com o jogo aberto há o "Fechar jogo", que pergunta antes.
        passo(&mut ui, i(), true, true);
        passo(&mut ui, Input { down: 2, ..i() }, false, true);
        passo(&mut ui, Input { accept: true, ..i() }, false, true);
        assert_eq!(ui.console.page, Page::Confirm(PowerAction::CloseGame));
        let mut ui = dash(0);
        assert_eq!(passo(&mut ui, i(), true, false), Action::Settings);
        // O trailer no fundo traz mais dois.
        let mut ui = dash(2);
        let antes = opcoes(&ui, false).len();
        ui.ps5_video = VideoFundo::Trailer;
        assert_eq!(opcoes(&ui, false).len(), antes + 2);
    }

    #[test]
    fn a_aba_midia_tem_os_apps_de_video_e_a_lista_inteira() {
        let app = |nome: &str| crate::painel_pc::App { nome: nome.into(), id: String::new(), icone: String::new(), slot: -1 };
        let mut ui = dash(3);
        assert_eq!(anda(&mut ui, Input { tab_next: true, ..i() }), Action::ListaDeApps);
        ui.pc.apps = vec![app("Bloco de Notas"), app("Spotify"), app("Netflix"), app("Maxima")];
        crate::ps5ish::animar(&mut ui, 0.016);
        assert_eq!(ui.ps5.midia_apps, [2, 1], "o Maxima não é o Max");
        assert_eq!((ui.console.row, ui.console.selected), (MIDIA, 0));
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::AbrirApp(2));
        anda(&mut ui, Input { right: 9, ..i() });
        assert_eq!(anda(&mut ui, Input { accept: true, ..i() }), Action::ListaDeApps);
        assert!(ui.console.page == Page::Apps && ui.console.direto_do_inicio);
        ui.console.open(Page::Home);
        a_faixa(&mut ui);
        anda(&mut ui, Input { tab_prev: true, ..i() });
        assert!(!ui.ps5.midia && ui.console.row == FILEIRA);
    }

    /// Cem mil apertos ao acaso, com a biblioteca crescendo e encolhendo: o foco nunca fica
    /// num lugar que não existe, e de qualquer um dá para voltar à faixa.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut ui = dash(3);
        for passos in 0..100_000 {
            if sorte(40) == 0 { ui.home_count = sorte(13) as usize; for k in 0..ui.home_count { ui.home_games[k] = k as u32; } }
            if sorte(97) == 0 { ui.pc.apps = (0..sorte(6)).map(|k| crate::painel_pc::App { nome: DE_MIDIA[k as usize].into(), id: String::new(), icone: String::new(), slot: -1 }).collect(); }
            ui.ps5_video = if passos % 2 == 0 { VideoFundo::Trailer } else { VideoFundo::Nenhum };
            chegar(&mut ui, true);
            let qual = sorte(14);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, tab_next: qual == 7, filter_prev: qual == 8, tab_prev: qual == 9, ..i() };
            let n = ui.home_count;
            let acao = passo(&mut ui, e, qual == 10, false);
            crate::ps5ish::animar(&mut ui, 0.016);
            if ui.console.page != Page::Home { sair(&mut ui); ui.console.open(Page::Home); continue; }
            assert!(ui.console.selected < cabem(&ui).max(1), "fileira {} posição {}", ui.console.row, ui.console.selected);
            match acao {
                Action::Game(p) | Action::Jogar(p) => assert!(p < n, "jogo {p} de {n}"),
                Action::AbrirApp(k) => assert!(k < ui.pc.apps.len()),
                _ => {}
            }
            if sorte(50) == 0 {
                for _ in 0..4 { passo(&mut ui, Input { back: true, ..i() }, false, false); }
                assert!(matches!(ui.console.row, FILEIRA | BEMVINDO | MIDIA), "parou na {}", ui.console.row);
            }
        }
    }

    #[test]
    fn os_blocos_ficam_onde_o_console_os_poe() {
        for (k, x, lado) in [(0usize, -64.0f32, 105.0f32), (1, 50.0, 105.0), (2, 172.0, 168.0), (3, 358.0, 105.0), (4, 472.0, 105.0), (13, 1498.0, 105.0)] {
            assert_eq!(bloco(k, 2), (x, lado), "bloco {k}");
        }
        assert_eq!(bloco(0, 0), (172.0, 168.0));
    }
}
