//! O tema Xbox Series: a dash do Xbox Series X|S como ela é hoje, desenhada do zero aqui.
//!
//! A REFERÊNCIA É O CONSOLE, e não um tema: o Início de 2023 em diante (a arte na tela
//! inteira, os atalhos no alto, a fileira de jogos baixa e os cartões embaixo dela), "Meus
//! jogos e apps" com a lista à esquerda, a página do jogo que abre por cima da arte, e o
//! guia do botão Xbox. As medidas do Início foram lidas, pixel a pixel, das imagens de
//! 1920×1080 que a Microsoft publicou dele; as das outras telas, de fotos.
//! NENHUM ARQUIVO DA MICROSOFT NEM DE OUTRO TEMA está aqui: as ondas do fundo são uma conta
//! (`ondas`), os ícones são os da casa ou os do Windows da pessoa, e a letra é a Segoe UI.
//!
//! O que é daqui: o Início, a Biblioteca, a página do jogo e o guia. O resto do Tungsten usa
//! as telas de sempre nas cores do tema (ver `temas::cor`). As peças de desenho (`Tela`) são
//! as do `ps5ish.rs`.
//!
//! O GUIA (`xbox_guia.rs`) troca só a forma do menu rápido: tudo o que o menu tem está nele,
//! dividido nas abas do console, e cada item devolve a mesma `Action` de antes.

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    layout::{self, Focus, Fonts, Grid, QuadList, Screen, UiState, SOURCES},
    library::{Library, Source},
    listas::Prateleira,
    motion::mix,
    ps5ish::{argb, mistura, regua, trecho, video_aparece, Corrida, Tela, BRANCO, C25, FAZ_TEMPO, L40, R20, R26, S22, S26},
    recomp_screen,
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color, Theme},
};

#[path = "xbox_guia.rs"]
mod guia;
#[path = "xbox_vitrine.rs"]
mod vitrine;
#[path = "xbox_avisos.rs"]
mod avisos;
pub use avisos::{aviso_do_windows, codigo_do_login, entrada_da_pergunta, perguntando, por_cima, responder, seletor, Tecla};
#[path = "xbox_troca.rs"]
mod troca;
pub use troca::{alternar, apps, desempenho, dlss5, ponte, previas, tarefas, ventoinhas};
#[path = "xbox_listas.rs"]
mod listas;
pub use listas::os_mods;
#[path = "xbox_biblioteca.rs"]
mod acervo;
#[path = "xbox_fila.rs"]
mod gerenciar;
pub use gerenciar::{acoes_da_fila, arrumar_fila, fila, fila_por_captura, jogo_da_fila, passo_da_fila, voltar_na_fila};
#[path = "xbox_amigos.rs"]
mod gente;
pub use gente::{amigos, para_os_jogos};
#[path = "xbox_conversas.rs"]
mod pilha;
pub use pilha::{amigos_de_exemplo, conversas, na_pilha, por_captura as conversas_por_captura};
#[path = "xbox_teclado.rs"]
mod escrita;
pub use escrita::{onde_esta, tecla, teclado, DO_TECLADO};
#[path = "xbox_ficha.rs"]
mod centro;
pub use centro::{andar_nos_ajustes as andar_nos_ajustes_do_jogo, passo as passo_da_ficha, passo_nas_conquistas, por_captura as ficha_por_captura};
#[path = "xbox_perfil.rs"]
mod conta;
pub use conta::{capas as capas_do_perfil, entrada as entrada_do_perfil, perfil, vaga as vaga_da_capa};
#[path = "xbox_sons.rs"]
mod sons;
pub use sons::ouvido;
#[path = "xbox_ajustes.rs"]
mod config;
pub use config::{ajustes, ajustes_por_captura, andar_no_sistema, extra_do_sistema, ligacao as ligacao_dos_ajustes, navegar as navegar_nos_ajustes, sair_da_busca as sair_da_busca_dos_ajustes, seguir_extra, sistema, Extra};
pub use acervo::{arrumar as arrumar_biblioteca, buscar_em_tudo, contar as contar_biblioteca, escolha as escolha_da_biblioteca, modo as modo_da_biblioteca, ordem as ordem_da_biblioteca, passo as passo_da_biblioteca, por_captura as biblioteca_por_captura, usar_ordem, Ordem as OrdemDaBiblioteca};
pub use vitrine::{artes as artes_da_loja, capas as capas_da_loja, capturas as capturas_da_loja, montada as loja_montada, montar as montar_loja, na_casa, na_loja, parte_de_captura, passo as passo_da_loja, passo_da_ficha as passo_da_ficha_da_loja, por_captura, quer_midia as a_loja_quer_midia};
pub use guia::{abrir_no_som, andar_nas_conquistas, entrada_da_pagina, guia, mostra_amigos, no_painel, pagina, passo_do_guia, ARQUIVO, DA_CASA, DA_HORA, DA_LOJA, DO_TITULO, DO_WINDOWS, FONTE, FONTE_GRANDE, HORA, LOJA_LISA, LOJA_MEIA, MARCAS, MEIA_GRANDE, NUMEROS, TITULO};
use guia::{com_pontos, Aba, CONTROLE, ENGRENAGEM, FONE, LIVROS, LOJA, LUPA, PASSE, PINCEL, SELO_G};

/// Quantos jogos a fileira mostra; a nona vaga é "Meus jogos e apps".
pub const VAGAS: usize = 8;
/// Quantos jogos cada grupo de baixo mostra.
const NO_GRUPO: usize = 7;
/// As listas que viram grupos abaixo da fileira.
const GRUPOS: [Prateleira; 3] = [Prateleira::Jogados, Prateleira::Lancamentos, Prateleira::Melhores];

// As fileiras do Início. 0 e 2 são os mesmos números das outras dashes.
pub const TOPO: usize = 0;
pub const FILEIRA: usize = 2;
pub const MAIS: usize = 4;
pub const CARTOES: usize = 6;
/// O primeiro grupo; os outros vêm em seguida.
pub const GRUPO: usize = 7;

const FOCO: Color = argb(0xff429342);
const VERDE: Color = argb(0xff107c10);
const FUNDO: Color = argb(0xff1f1f1f);
const CHAPA: Color = argb(0xff2b2b2b);
const VAZIO: Color = argb(0xff1a1a1a);
const APAGADO: Color = argb(0xffa6a6a6);
const PRETO: Color = [0.0, 0.0, 0.0, 1.0];

const ANDAR: f32 = 0.16;
const ROLAR: f32 = 0.28;

/* ------------------------------------------------------------------ */
/* Estado e tempo                                                      */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug)]
pub struct Estado {
    entrou: bool,
    /// Onde o foco estava ao sair do Início (fileira, posição, jogo da fileira).
    volta: (usize, usize, usize),
    aba: Aba,
    sel: usize,
    /// O guia está na tela, ou uma página que se abre dele (energia, ventoinhas...).
    no_guia: bool,
    /// O som abriu do rodapé do guia: o B volta para lá, e não fecha.
    som_do_rodape: bool,
    /// A página do painel do guia (o conteúdo novo acende).
    pagina: u8,
    foco_id: u64,
    foco_t: f32,
    tela_id: u64,
    tela_t: f32,
    aba_t: f32,
    video_t: f32,
    pos: Corrida,
    rolagem: Corrida,
    zoom_c: Corrida,
    ficha_id: (usize, u32),
    /// O Catálogo: a loja do console (`xbox_vitrine.rs`).
    loja: vitrine::Loja,
    /// Meus jogos e apps (`xbox_biblioteca.rs`).
    bib: acervo::Biblioteca,
    /// As Configurações (`xbox_ajustes.rs`).
    ajustes: config::Ajustes,
    /// A fila de downloads (`xbox_fila.rs`).
    fila: gerenciar::Fila,
    /// O perfil (`xbox_perfil.rs`).
    perfil: conta::Conta,
    /// A página de um jogo da pessoa (`xbox_ficha.rs`).
    centro: centro::Centro,
    /// Os painéis das conversas por cima do guia (`xbox_conversas.rs`).
    pilha: pilha::Pilha,
    /// A resposta em foco na pergunta aberta (`xbox_avisos.rs`).
    pergunta: avisos::Escolha,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            entrou: false, volta: (FILEIRA, 0, 0), aba: Aba::Guia, sel: 0, no_guia: false, som_do_rodape: false, pagina: 0,
            foco_id: 0, foco_t: FAZ_TEMPO, tela_id: 0, tela_t: FAZ_TEMPO, aba_t: FAZ_TEMPO, video_t: 0.0,
            pos: Corrida::em(0.0), rolagem: Corrida::em(0.0), zoom_c: Corrida::em(0.0), ficha_id: (usize::MAX, 0), loja: Default::default(), bib: Default::default(), ajustes: Default::default(), fila: Default::default(), perfil: Default::default(), centro: Default::default(), pilha: Default::default(), pergunta: Default::default(),
        }
    }
}

fn no_inicio(ui: &UiState) -> bool { ui.screen == Screen::Console && ui.console.page == Page::Home }
/// O guia aberto: o menu rápido deste tema.
pub fn no_guia(ui: &UiState) -> bool { ui.screen == Screen::Console && ui.console.page == Page::Quick }

fn foco_id(ui: &UiState) -> u64 {
    let f = match ui.focus { Focus::Grid => 0, Focus::Header(i) => 100 + i as u64, Focus::Sources(i) => 200 + i as u64, Focus::Modes(i) => 300 + i as u64, Focus::Search => 400 };
    mistura(&[ui.screen as u64, no_guia(ui) as u64, ui.console.row as u64, ui.console.selected as u64, ui.detail_action as u64, ui.ps5.secao as u64, ui.selected as u64, f, ui.xbox.aba as u64, ui.xbox.sel as u64, ui.achievement_row as u64, ui.console.confirm_yes as u64, ui.xbox.loja.marca(), ui.xbox.bib.marca(),
        ui.xbox.ajustes.marca(), ui.xbox.fila.marca(), conta::marca(ui), centro::marca(ui), pilha::marca(ui), ui.xbox.pergunta.marca(), ui.download_sel as u64, ui.settings_section as u64, ui.settings_action as u64, ui.settings_focus as u64, ui.system.selected as u64, ui.system.approve as u64])
}

/// Quanto o Início rolou para a fileira `linha` ficar à vista.
fn rola_ate(linha: usize, grupos: usize) -> f32 {
    if linha < GRUPO || grupos == 0 { return 0.0; }
    1080.0 + (linha - GRUPO).min(grupos.saturating_sub(2)) as f32 * PASSO_GRUPO
}

/// Avança os tempos. Devolve se algo ainda anda.
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    avisos::arrumar(ui);
    let (inicio, guia, reduzido) = (no_inicio(ui), no_guia(ui), ui.motion.reduced);
    let painel = no_painel(ui);
    // Os painéis das conversas têm o guia atrás: para ele a tela não mudou.
    let tela = mistura(&[if na_pilha(ui) { Screen::Console } else { ui.screen } as u64, painel as u64, na_loja(ui) as u64 + na_casa(ui) as u64, config::pagina(ui)]);
    let pagina = match ui.console.page { Page::Achievements => 1, Page::Power => 2, Page::Confirm(_) => 3, _ => 0 };
    let pos = ui.console.pick.min(ui.home_count) as f32;
    let rola = rola_ate(if inicio { ui.console.row } else { FILEIRA }, ui.xbox_grupos.len());
    let video = inicio && ui.media_ready;
    // Pelo número da Steam, e não pelo lugar: a lista reordena com a ficha aberta, e a página
    // voltaria ao começo na mão de quem está lendo.
    let ficha = if matches!(ui.detail_appid, 0 | u32::MAX) { (ui.detail, ui.detail_appid) } else { (0, ui.detail_appid) };
    let na_ficha = ui.screen == Screen::Detail;
    if ui.screen == Screen::Library || inicio { ui.xbox.ficha_id = (usize::MAX, 0); }
    let dentro = guia || (ui.screen == Screen::Console && !matches!(ui.console.page, Page::Home | Page::Switcher | Page::Tarefas | Page::Apps));
    if guia && !ui.xbox.no_guia { (ui.xbox.aba, ui.xbox.sel) = (Aba::Guia, 0); }
    ui.xbox.no_guia = dentro || (ui.xbox.no_guia && ui.screen != Screen::Console && ui.xbox.aba != Aba::Guia);
    let nova_ficha = na_ficha && ficha != ui.xbox.ficha_id;
    if nova_ficha {
        ui.xbox.ficha_id = ficha;
        (ui.ps5.secao, ui.ps5.zoom) = (0, false);
        ui.xbox.zoom_c = Corrida::em(0.0);
    }
    if inicio && ui.xbox.entrou { ui.xbox.volta = (ui.console.row, ui.console.selected, ui.console.pick); }
    let da_loja = vitrine::animar(ui, dt, nova_ficha);
    let do_acervo = acervo::animar(ui) | config::animar(ui, dt) | gerenciar::animar(ui, dt) | conta::animar(ui, dt) | centro::animar(ui, dt, nova_ficha) | pilha::animar(ui, dt);
    let zoom = ui.ps5.zoom as u8 as f32;
    let foco = foco_id(ui);
    let e = &mut ui.xbox;
    e.video_t = if video { e.video_t + dt } else { 0.0 };
    if reduzido {
        (e.foco_t, e.tela_t, e.aba_t) = (FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO);
        (e.foco_id, e.tela_id) = (foco, tela);
        (e.pos, e.rolagem, e.zoom_c) = (Corrida::em(pos), Corrida::em(rola), Corrida::em(zoom));
        return do_acervo;
    }
    if e.foco_id != foco { (e.foco_id, e.foco_t) = (foco, 0.0); } else { e.foco_t = (e.foco_t + dt).min(FAZ_TEMPO); }
    if e.tela_id != tela { (e.tela_id, e.tela_t) = (tela, 0.0); } else { e.tela_t = (e.tela_t + dt).min(FAZ_TEMPO); }
    e.aba_t = (e.aba_t + dt).min(FAZ_TEMPO);
    if painel && e.pagina != pagina { (e.pagina, e.aba_t) = (pagina, 0.0); }
    let mut anda = da_loja | do_acervo | e.pos.ir(pos, dt, ANDAR);
    anda |= e.rolagem.ir(rola, dt, ROLAR);
    anda |= e.zoom_c.ir(zoom, dt, 0.2);
    anda || e.foco_t < 0.3 || e.tela_t < 0.4 || e.aba_t < 0.3 || (video && e.video_t < 0.6)
}

/// O vídeo de fundo pode tocar: o foco está na fileira ou nos cartões, num jogo.
pub fn pede_video(ui: &UiState) -> bool {
    use crate::temas::VideoFundo;
    no_inicio(ui) && ui.console.row < GRUPO && ui.console.row != MAIS && ui.home_count > 0
        && match ui.ps5_video { VideoFundo::Nenhum => false, VideoFundo::Micro => true, VideoFundo::Trailer => !ui.ps5_video_parado }
}

/// Os jogos de que vale ter a capa quadrada na grade.
pub fn grade_perto(ui: &UiState, w: f32, h: f32, total: usize) -> std::ops::Range<usize> {
    let (r, g) = (regua(w, h), grade(w, h, total));
    let (col, passo, vista) = (g.columns as usize, g.cell_h / r.s, ui.scroll / r.s);
    let a = ((vista / passo).floor() as i32 - 1).max(0) as usize * col;
    let z = ((vista + r.h) / passo).ceil().max(0.0) as usize * col + col;
    a.min(total)..z.min(total)
}

/// De que jogo é a arte do fundo.
pub fn destaque(ui: &UiState) -> u32 {
    if no_guia(ui) || na_pilha(ui) {
        return if ui.home_running != u32::MAX { ui.home_running } else { ui.home_games[0] };
    }
    let c = &ui.console;
    if let Some((_, jogos)) = c.row.checked_sub(GRUPO).and_then(|g| ui.xbox_grupos.get(g)) {
        return jogos.get(c.selected).copied().unwrap_or(u32::MAX);
    }
    if ui.home_count == 0 { return u32::MAX; }
    ui.home_games[c.pick.min(ui.home_count - 1)]
}

/* ------------------------------------------------------------------ */
/* Navegação do Início                                                 */
/* ------------------------------------------------------------------ */

const ATALHOS: [(&str, char, Action); 5] = [
    ("Meus jogos e apps", LIVROS, Action::Library),
    ("Catálogo", LOJA, Action::Catalogue),
    ("Game Pass", PASSE, Action::GamePass),
    ("Buscar", LUPA, Action::Buscar),
    ("Configurações", ENGRENAGEM, Action::Settings),
];

/// O jogo do terceiro cartão: um recém-lançado que ainda não está na fileira; sem eles, um
/// dos mais bem avaliados ou dos mais jogados.
fn novidade(ui: &UiState) -> Option<u32> {
    [Prateleira::Lancamentos, Prateleira::Melhores, Prateleira::Jogados].into_iter()
        .filter_map(|q| ui.xbox_grupos.iter().find(|g| g.0 == q))
        .find_map(|g| g.1.iter().copied().find(|i| !ui.home_games[..ui.home_count].contains(i)))
}

/// O foco na fileira, na vaga `p` (a última é "Meus jogos e apps").
fn na_vaga(ui: &mut UiState, p: usize) {
    let p = p.min(ui.home_count);
    ui.console.pick = p;
    (ui.console.row, ui.console.selected) = if p == ui.home_count { (MAIS, 0) } else { (FILEIRA, p) };
}

pub fn sair(ui: &mut UiState) { ui.xbox.entrou = false; }

/// O Início apareceu: o foco volta para onde estava, e nunca num lugar que sumiu.
pub fn chegar(ui: &mut UiState, apertou: bool) {
    let n = ui.home_count;
    if !ui.xbox.entrou && (n > 0 || apertou) {
        let (linha, sel, pick) = ui.xbox.volta;
        ui.console.pick = pick.min(n);
        (ui.console.row, ui.console.selected) = (linha, sel);
        ui.xbox.entrou = true;
    } else if !ui.xbox.entrou {
        na_vaga(ui, 0);
    }
    let c = &mut ui.console;
    c.pick = c.pick.min(n);
    let cabem = match c.row {
        TOPO => ATALHOS.len() + 1,
        CARTOES => 4,
        l if l >= GRUPO => ui.xbox_grupos.get(l - GRUPO).map_or(0, |g| g.1.len()),
        _ => { let p = c.pick; return na_vaga(ui, p); }
    };
    if cabem == 0 { let p = c.pick; na_vaga(ui, p) } else { c.selected = c.selected.min(cabem - 1); }
}

/// Um passo do controle no Início. `aberto`: o jogo da fileira em foco é o que está rodando.
pub fn passo(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    ui.console.cheia = false;
    let (linha, sel, p) = (ui.console.row, ui.console.selected, ui.console.pick.min(ui.home_count));
    let grupos = ui.xbox_grupos.len();
    if i.back {
        // O B volta à fileira; nela, ao primeiro jogo.
        na_vaga(ui, if matches!(linha, FILEIRA | MAIS) { 0 } else { p });
        return Action::None;
    }
    // LB, RB e os gatilhos pulam de seção, como a rolagem do console.
    let desce = i.down > 0 || i.tab_next || i.filter_next;
    let sobe = i.up > 0 || i.tab_prev || i.filter_prev;
    let lado = |sel: usize, fim: usize| sel.saturating_add(i.right as usize).min(fim).saturating_sub(i.left as usize);
    let do_grupo = |ui: &UiState, g: usize, col: usize| (GRUPO + g, col.min(ui.xbox_grupos[g].1.len() - 1));
    match linha {
        TOPO => {
            if desce { na_vaga(ui, p); return Action::None; }
            ui.console.selected = lado(sel, ATALHOS.len());
            if i.accept {
                return ui.console.selected.checked_sub(1).and_then(|k| ATALHOS.get(k)).map_or(Action::Profile, |a| a.2);
            }
        }
        CARTOES => {
            if sobe { na_vaga(ui, p); return Action::None; }
            if desce {
                if grupos > 0 { (ui.console.row, ui.console.selected) = do_grupo(ui, 0, [0, 2, 4, 5][sel.min(3)]); }
                return Action::None;
            }
            ui.console.selected = lado(sel, 3);
            if i.accept {
                return match ui.console.selected {
                    0 => Action::Library,
                    1 => {
                        // Personalizar é escolher o tema: as Configurações já nessa seção.
                        ui.settings_section = layout::SettingsSection::ALL.iter().position(|s| *s == layout::SettingsSection::Temas).unwrap_or(0);
                        ui.settings_action = 0;
                        Action::Settings
                    }
                    2 => novidade(ui).map_or(Action::Catalogue, |jogo| Action::Abrir { jogo, jogar: false }),
                    _ => Action::Friends,
                };
            }
        }
        l if l >= GRUPO && l - GRUPO < grupos => {
            let g = l - GRUPO;
            if sobe {
                (ui.console.row, ui.console.selected) = if g == 0 { (CARTOES, (sel * 4 / NO_GRUPO).min(3)) } else { do_grupo(ui, g - 1, sel) };
                return Action::None;
            }
            if desce {
                if g + 1 < grupos { (ui.console.row, ui.console.selected) = do_grupo(ui, g + 1, sel); }
                return Action::None;
            }
            let jogos = &ui.xbox_grupos[g].1;
            let sel = lado(sel, jogos.len() - 1);
            let jogo = jogos[sel];
            ui.console.selected = sel;
            if i.accept || i.alternate { return Action::Abrir { jogo, jogar: i.alternate }; }
        }
        _ => {
            if sobe {
                (ui.console.row, ui.console.selected) = (TOPO, [0, 0, 1, 1, 3, 5, 5, 5, 5][p.min(VAGAS)]);
                return Action::None;
            }
            if desce {
                (ui.console.row, ui.console.selected) = (CARTOES, [0, 0, 1, 1, 1, 2, 2, 3, 3][p.min(VAGAS)]);
                return Action::None;
            }
            let p = lado(p, ui.home_count);
            na_vaga(ui, p);
            let jogo = p < ui.home_count;
            if i.accept { return if jogo { Action::Game(p) } else { Action::Library }; }
            if i.alternate && jogo { return if aberto { Action::Resume } else { Action::Jogar(p) }; }
        }
    }
    Action::None
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

/// Segundos desde que o foco mudou, ou "faz tempo" com o movimento reduzido.
fn desde_o_foco(ui: &UiState) -> f32 { if ui.motion.reduced { FAZ_TEMPO } else { ui.xbox.foco_t } }

impl Tela<'_, '_, '_> {
    /// O foco do console: o anel verde de 4, solto do bloco, com o brilho para fora e para dentro.
    fn borda(&mut self, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32) { self.borda_de(FOCO, x, y, w, h, folga, raio); }
    #[allow(clippy::too_many_arguments)]
    fn borda_de(&mut self, viva: Color, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32) {
        let (s, p) = (self.r.s, trecho(desde_o_foco(self.ui), 0.0, 0.10));
        let redondo = raio >= w.min(h) * 0.5 - 0.5;
        let mut anel = |f: f32, traco: f32, cor: Color, forca: f32| {
            let r = (raio + if redondo { f } else { f * 0.6 }).max(0.0);
            self.list.bordered((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, alpha(cor, 0.0), alpha(cor, forca * p), traco * s, r * s);
        };
        for k in 0..10 { anel(folga + 1.0 + k as f32, 1.0, VERDE, 0.42 * (1.0 - k as f32 / 10.0)); }
        for k in 0..8 { anel(folga - 4.0 - k as f32, 1.0, VERDE, 0.24 * (1.0 - k as f32 / 8.0)); }
        anel(folga, 4.0, viva, 1.0);
    }
    /// A tarja escura com o nome, no pé do bloco em foco: uma linha ou duas. `cheia` é a
    /// largura do bloco já crescido, para o nome não trocar de quebra enquanto ele cresce.
    #[allow(clippy::too_many_arguments)]
    fn tarja(&mut self, x: f32, y: f32, w: f32, h: f32, cheia: f32, nome: &str, forca: f32) {
        let linhas = self.quebra(R26, nome, cheia - 24.0, 2);
        let alto = if linhas.len() > 1 { 90.0 } else { 54.0 };
        let (fim, cor) = (y + h, alpha(argb(0xff181818), 0.83 * forca));
        let s = self.r.s;
        self.list.pe(x * s, (fim - alto) * s, w * s, alto * s, cor, CANTO * s);
        for (n, l) in linhas.iter().enumerate() {
            self.fala_ate(R26, x + 12.0, fim - 25.0 - (linhas.len() - 1 - n) as f32 * 36.0, l, w - 24.0, alpha(BRANCO, 0.92 * forca));
        }
    }
    /// A capa em pé; sem ela, a quadrada no meio do bloco, ou o nome.
    fn retrato(&mut self, lib: &Library, i: usize, x: f32, y: f32, w: f32, h: f32) {
        let s = self.r.s;
        if lib.cover[i] >= 0 {
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, CANTO * s, 0.5);
        } else if self.ui.ps5_capas.contains_key(&(i as u32)) {
            // Só a quadrada: ela no meio, e ela mesma escurecida no que sobra do bloco.
            self.capa(lib, i, x, y, w, h, CANTO);
            self.ret(x, y, w, h, CANTO, alpha(PRETO, 0.72));
            self.capa(lib, i, x, y + (h - w) * 0.5, w, w, 0.0);
        } else {
            self.sem_capa(lib.title(i), x, y, w, h);
        }
    }
    /// O bloco de quem não tem arte: escuro, com o nome no meio.
    fn sem_capa(&mut self, nome: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ret(x, y, w, h, CANTO, VAZIO);
        let k = if w > 190.0 { R26 } else { R20 };
        let linhas = self.quebra(k, nome, w - 24.0, 3);
        let alto = self.alto(k);
        for (n, l) in linhas.iter().enumerate() {
            let lw = self.mede(k, l);
            self.diz(k, x + (w - lw) * 0.5, y + h * 0.5 + (n as f32 - (linhas.len() - 1) as f32 * 0.5) * alto, l, BRANCO);
        }
    }
    fn quadrada(&mut self, lib: &Library, i: usize, x: f32, y: f32, d: f32) {
        if self.ui.ps5_capas.contains_key(&(i as u32)) || lib.cover[i] >= 0 {
            self.capa(lib, i, x, y, d, d, CANTO);
        } else {
            self.sem_capa(lib.title(i), x, y, d, d);
        }
    }
    /// A barra do que está baixando, e a marca do jogo aberto.
    fn andamento(&mut self, lib: &Library, i: usize, x: f32, y: f32, d: f32) {
        let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
        if baixando <= 100 {
            self.ret(x + 10.0, y + d - 16.0, d - 20.0, 6.0, 3.0, argb(0xb0000000));
            self.ret(x + 10.0, y + d - 16.0, ((d - 20.0) * baixando as f32 / 100.0).max(6.0), 6.0, 3.0, FOCO);
        }
        if self.ui.home_running as usize == i && !self.ui.running_name.is_empty() {
            let w = self.mede(R20, "Aberto") + 36.0;
            self.ret(x + 8.0, y + 8.0, w, 30.0, 15.0, argb(0xd9000000));
            self.ret(x + 18.0, y + 18.0, 10.0, 10.0, 5.0, argb(0xff6ccb5f));
            self.diz(R20, x + 33.0, y + 22.0, "Aberto", BRANCO);
        }
    }
    /// As dicas do controle, na caixa escura do canto de baixo.
    fn dicas(&mut self, texto: &str) {
        self.legendas(self.r.w - 60.0, self.r.h - 115.0, 62.0, argb(0xe60a0a0a), 5.0, texto);
    }
    /// A foto da conta, redonda.
    fn avatar(&mut self, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        if self.ui.avatar >= 0 {
            self.list.icon(x * s, y * s, d * s, d * s, self.ui.avatar as u32, d * 0.5 * s);
        } else {
            self.ret(x, y, d, d, d * 0.5, argb(0xfff2f2f2));
            self.simbolo(icon::ACCOUNT, x + d * 0.5, y + d * 0.5, d * 0.62, argb(0xff8a8a8a));
        }
    }
    /// O canto direito do alto: a hora, a pilha do controle, o som mudo e o que está baixando.
    fn relogio(&mut self, x_fim: f32, cy: f32) {
        let (ui, s) = (self.ui, self.r.s);
        let mut x = x_fim - self.mede(C25, &ui.console_clock);
        self.fala(C25, x, cy + 1.0, &ui.console_clock, BRANCO);
        x -= 24.0;
        if let Some(b) = ui.controle_bateria {
            let cor = if b.porcento <= 20 && !b.carregando { argb(0xffff6b5e) } else { BRANCO };
            self.ret(x - 4.0, cy - 2.7, 4.0, 5.4, 1.5, cor);
            self.list.bordered((x - 26.0) * s, (cy - 8.0) * s, 23.0 * s, 16.0 * s, alpha(cor, 0.0), cor, 2.0 * s, 3.5 * s);
            self.ret(x - 22.5, cy - 4.8, (16.0 * b.porcento.min(100) as f32 / 100.0).max(2.0), 9.6, 1.0, if b.carregando { argb(0xff6ccb5f) } else { cor });
            x -= 26.0 + 27.0;
        }
        if ui.audio.available && ui.audio.muted {
            self.fino(icon::MUTE, x - 13.0, cy, 26.0, BRANCO);
            x -= 26.0 + 27.0;
        }
        if ui.downloads_ativos > 0 {
            let t = ui.downloads_ativos.to_string();
            x -= self.mede(R20, &t);
            self.fala(R20, x, cy, &t, BRANCO);
            self.fino(icon::DOWNLOAD, x - 21.0, cy, 26.0, BRANCO);
        }
    }
    /// Uma nuvem de base reta, do cartão de personalizar.
    fn nuvem(&mut self, x: f32, y: f32, d: f32, cor: Color) {
        self.ret(x, y - 0.16 * d, d, 0.16 * d, 0.08 * d, cor);
        for (cx, r) in [(0.28, 0.17), (0.50, 0.25), (0.72, 0.15)] {
            self.ret(x + (cx - r) * d, y - 2.0 * r * d, 2.0 * r * d, 2.0 * r * d, r * d, cor);
        }
    }
    /// O nome de um cartão, embaixo à esquerda, em até duas linhas.
    fn nome_do_cartao(&mut self, x: f32, y: f32, nome: &str) {
        let linhas = self.quebra(R26, nome, CARTAO.0 - 52.0, 2);
        for (n, l) in linhas.iter().enumerate() {
            self.fala_ate(R26, x + 26.0, y + 191.0 - (linhas.len() - 1 - n) as f32 * 36.0, l, CARTAO.0 - 52.0, BRANCO);
        }
    }
    /// Os quatro cartões: explorar os jogos, personalizar, um lançamento e os amigos.
    fn cartao_do_inicio(&mut self, lib: &Library, k: usize, x: f32, y: f32) {
        let (s, ui, (w, h), r) = (self.r.s, self.ui, CARTAO, 8.0);
        let meio = (x + w * 0.5, y + 88.0);
        match k {
            0 => {
                // As capas de quatro jogos lado a lado. As das pontas passam por baixo das
                // vizinhas: só o canto de fora é redondo.
                let mut capas: Vec<usize> = ui.home_games[..ui.home_count].iter().map(|&i| i as usize).filter(|&i| i < lib.len() && lib.cover[i] >= 0).collect();
                if capas.len() >= 8 { capas = capas.into_iter().skip(1).step_by(2).collect(); }
                capas.truncate(4);
                self.list.ramp(x * s, y * s, w * s, h * s, argb(0xff16402a), argb(0xff0a1f16), r * s);
                let n = capas.len();
                let passo = w / n.max(1) as f32;
                let mut tira = |q: usize, de: f32, larga: f32, raio: f32| self.list.cover_fill_em((x + de) * s, y * s, larga * s, h * s, lib.cover[capas[q]] as u32, raio * s, 0.35);
                if n == 1 { tira(0, 0.0, w, r); }
                if n > 1 {
                    tira(0, 0.0, passo + if n > 2 { 16.0 } else { 0.0 }, r);
                    tira(n - 1, w - passo - if n > 2 { 16.0 } else { 0.0 }, passo + if n > 2 { 16.0 } else { 0.0 }, r);
                }
                for q in 1..n.saturating_sub(1) { tira(q, passo * q as f32, passo, 0.0); }
                self.ret(x, y, w, h, r, alpha(PRETO, 0.30));
                self.list.shade(x * s, (y + h * 0.42) * s, w * s, h * 0.58 * s, alpha(PRETO, 0.86), r * s);
                self.fino(CONTROLE, meio.0, meio.1, 53.5, BRANCO);
                self.nome_do_cartao(x, y, "Explore seus jogos");
            }
            1 => {
                self.list.ramp(x * s, y * s, w * s, h * s, argb(0xff06302f), argb(0xff08162b), r * s);
                self.list.shade(x * s, y * s, w * s, h * s, alpha(argb(0xff051226), 0.80), r * s);
                for (ex, ey, d) in [(306.0, 25.0, 3.0), (107.0, 76.0, 2.0), (345.0, 108.0, 2.0), (42.0, 100.0, 1.6), (252.0, 44.0, 1.6), (375.0, 62.0, 1.6), (120.0, 142.0, 1.6), (290.0, 136.0, 1.6)] {
                    self.ret(x + ex, y + ey, d, d, d * 0.5, alpha(BRANCO, 0.75));
                }
                self.nuvem(x + 46.0, y + 59.0, 62.0, argb(0xff1f5f63));
                self.nuvem(x + 10.0, y + 59.0, 74.0, argb(0xfff2f6f6));
                self.nuvem(x + 296.0, y + 210.0, 78.0, argb(0xff2f7478));
                self.nuvem(x + 20.0, y + 178.0, 52.0, argb(0xff23595e));
                self.fino(PINCEL, meio.0, meio.1, 56.0, BRANCO);
                self.nome_do_cartao(x, y, "Personalize o Início");
            }
            2 => match novidade(ui).map(|i| i as usize).filter(|&i| i < lib.len()) {
                Some(i) => {
                    if lib.cover[i] >= 0 {
                        self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, r * s, 0.30);
                    } else {
                        self.capa(lib, i, x, y, w, h, r);
                    }
                    self.list.shade(x * s, (y + h * 0.42) * s, w * s, h * 0.58 * s, alpha(PRETO, 0.86), r * s);
                    let selo = if lib.source[i] == Source::Catalogue { "CATÁLOGO" } else { "NA BIBLIOTECA" };
                    let sw = self.mede(R20, selo);
                    self.ret(x + 16.0, y + 16.0, sw + 45.0, 31.0, 4.0, argb(0xc0141414));
                    self.fino(LOJA, x + 33.0, y + 31.0, 26.0, BRANCO);
                    self.fala(R20, x + 52.0, y + 32.0, selo, BRANCO);
                    self.nome_do_cartao(x, y, lib.title(i));
                }
                None => {
                    self.list.ramp(x * s, y * s, w * s, h * s, argb(0xff107c10), argb(0xff063a10), r * s);
                    self.fino(LOJA, meio.0, meio.1, 60.0, BRANCO);
                    self.nome_do_cartao(x, y, "Descubra jogos no Catálogo");
                }
            },
            _ => {
                // As barras de luz do cartão de áudio do console, mais altas nas pontas.
                self.ret(x, y, w, h, r, argb(0xff031206));
                for b in 0..40 {
                    let d = (b as f32 - 19.5).abs() / 19.5;
                    let alto = h * (0.30 + 0.62 * d * d);
                    self.ret(x + 9.0 + b as f32 * 9.7, y + (h - alto) * 0.5, 3.0, alto, 1.5, alpha(argb(0xff1f8a2a), 0.10 + 0.42 * d));
                }
                self.list.shade(x * s, (y + h * 0.35) * s, w * s, h * 0.65 * s, alpha(argb(0xff010a03), 0.92), r * s);
                self.fino(FONE, meio.0, meio.1, 54.0, BRANCO);
                self.nome_do_cartao(x, y, "Converse com os amigos");
            }
        }
    }
}

/// A arte do jogo na tela inteira; sem ela, as ondas.
fn arte(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    t.list.rect(0.0, 0.0, w, h, argb(0xff050a06), 0.0);
    if let Some(o) = ui.ps5_folha.as_ref().filter(|o| o.fotos == crate::ps5ish_folha::Fotos::Xbox) {
        let uv = o.fundo;
        t.foto(uv, 1.0);
    }
    let m = &ui.motion;
    let v = m.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if v > 0.001 { t.list.arte_cheia(0.0, 0.0, w, h, v); }
    if ui.media_ready && pede_video(ui) {
        let v = if m.reduced { 1.0 } else { video_aparece(ui.ps5_video, ui.xbox.video_t) };
        if v > 0.001 { t.list.media(0.0, 0.0, w, h, v, 0.5, 0.0); }
    }
}

/* ------------------------------------------------------------------ */
/* O Início                                                            */
/* ------------------------------------------------------------------ */

const LADO: f32 = 154.0;
const CRESCE: f32 = 95.0;
const PASSO: f32 = 183.0;
const CHAO: f32 = 789.0;
/// O canto dos blocos.
const CANTO: f32 = 6.0;
/// Um cartão, de quanto em quanto eles vão, e onde começam.
const CARTAO: (f32, f32) = (400.0, 224.0);
const PASSO_CARTAO: f32 = 437.6;
const CHAO_CARTAO: f32 = 821.0;
/// O meio da barra do alto, e os atalhos dela.
const ALTO: f32 = 108.0;
const PASSO_ATALHO: f32 = 88.0;
const PASSO_GRUPO: f32 = 430.0;
/// De um retrato dos grupos ao seguinte: o sétimo acaba na margem da direita.
const PASSO_RETRATO: f32 = 249.3;

/// O bloco `k` da fileira com o foco em `pos`: (x, lado). O em foco cresce 95 e empurra os
/// da direita; todos ficam no mesmo chão.
fn bloco(k: usize, pos: f32) -> (f32, f32) {
    let d = k as f32 - pos;
    (104.0 + PASSO * k as f32 + CRESCE * d.clamp(0.0, 1.0), LADO + CRESCE * (1.0 - d.abs()).max(0.0))
}

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        arte(t, w, h);
        let entra = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.25) };
        let at = t.list.mark();
        corpo_do_inicio(t, lib, w, h, true);
        if entra < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - entra) * 18.0 * t.r.s, entra); }
    });
}

/// Tudo por cima da arte. `vivo`: o Início é a tela da frente (no guia, ele fica por baixo).
fn corpo_do_inicio(t: &mut Tela, lib: &Library, w: f32, h: f32, vivo: bool) {
    let ui = t.ui;
    let (s, rw, n) = (t.r.s, t.r.w, ui.home_count);
    let (linha, sel) = if vivo { (ui.console.row, ui.console.selected) } else { (usize::MAX, 0) };
    let rola = if vivo { ui.xbox.rolagem.agora(ROLAR) } else { 0.0 };
    let ox = ((rw - 1920.0) * 0.5).max(0.0);
    // O alto e o pé escurecem, como no console; rolando, a tela inteira.
    if vivo { t.list.shade_do_alto(0.0, 0.0, w, 300.0 * s, alpha(PRETO, 0.62)); }
    t.list.shade(0.0, h * 0.40, w, h * 0.60, alpha(PRETO, 0.60), 0.0);
    if rola > 0.0 { t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.5 * (rola / 1080.0).min(1.0)), 0.0); }

    if rola < 1060.0 {
        /* ---------------- o alto (no guia, a hora é a dele) ---------------- */
        let cy = if vivo { ALTO - rola } else { -300.0 };
        let ao_alto: fn(&mut UiState, usize) = |ui, i| (ui.console.row, ui.console.selected) = (TOPO, i);
        let nome = ui.gamertag.as_deref().unwrap_or("Entrar no Xbox");
        let pontos = if ui.gamertag.is_some() { com_pontos(&ui.gamerscore) } else { String::new() };
        let nw = t.mede(R20, nome).min(420.0).max(26.0 + t.mede(R20, &pontos));
        let foco = linha == TOPO && sel == 0;
        if foco {
            t.ret(95.0, cy - 36.0, nw + 108.0, 72.0, 36.0, alpha(PRETO, 0.45));
            t.borda(95.0, cy - 36.0, nw + 108.0, 72.0, 4.0, 36.0);
        }
        t.avatar(103.0, cy - 28.0, 56.0);
        if pontos.is_empty() {
            t.fala_ate(R20, 179.0, cy, nome, 420.0, BRANCO);
        } else {
            t.fala_ate(R20, 179.0, cy - 16.0, nome, 420.0, BRANCO);
            t.fino(SELO_G, 189.0, cy + 17.0, 18.0, BRANCO);
            t.fala(R20, 205.0, cy + 17.0, &pontos, BRANCO);
        }
        t.list.alvo_foco(95.0 * s, (cy - 36.0) * s, (nw + 108.0) * s, 72.0 * s, foco, ao_alto, 0);
        for (k, (nome, g, _)) in ATALHOS.into_iter().enumerate() {
            let cx = rw * 0.5 + (k as f32 - 2.0) * PASSO_ATALHO;
            let foco = linha == TOPO && sel == k + 1;
            t.ret(cx - 28.0, cy - 28.0, 56.0, 56.0, 28.0, if foco { BRANCO } else { alpha(PRETO, 0.30) });
            t.fino(g, cx, cy, 42.0, if foco { argb(0xff141414) } else { alpha(BRANCO, 0.93) });
            if foco {
                t.borda(cx - 28.0, cy - 28.0, 56.0, 56.0, 8.0, 28.0);
                let tw = t.mede(R20, nome);
                t.fala(R20, cx - tw * 0.5, cy + 60.0, nome, BRANCO);
            }
            t.list.alvo_foco((cx - 42.0) * s, (cy - 42.0) * s, 84.0 * s, 84.0 * s, foco, ao_alto, k + 1);
        }
        t.relogio(rw - 105.0, cy);

        /* ---------------- a fileira ---------------- */
        let pos = ui.xbox.pos.agora(ANDAR).clamp(0.0, n as f32);
        let na_fileira = matches!(linha, FILEIRA | MAIS);
        for k in 0..=n {
            let (x, d) = bloco(k, pos);
            let (x, y) = (x + ox, CHAO - d - rola);
            let perto = (1.0 - (k as f32 - pos).abs()).max(0.0);
            let foco = na_fileira && k == ui.console.pick.min(n);
            let nome = if k == n {
                // As quatro últimas da fileira, soltas, no lugar de um bloco.
                t.ret(x, y, d, d, CANTO, alpha(PRETO, 0.40));
                let m = (d - 22.0) * 0.5;
                for (q, &g) in ui.home_games[n.saturating_sub(4)..n].iter().enumerate() {
                    if (g as usize) < lib.len() { t.quadrada(lib, g as usize, x + 7.0 + (q % 2) as f32 * (m + 8.0), y + 7.0 + (q / 2) as f32 * (m + 8.0), m); }
                }
                if n == 0 { t.fino(LIVROS, x + d * 0.5, y + d * 0.5, d * 0.35, BRANCO); }
                "Meus jogos e apps"
            } else {
                let i = ui.home_games[k] as usize;
                if i >= lib.len() { continue; }
                t.quadrada(lib, i, x, y, d);
                if perto < 0.5 { t.andamento(lib, i, x, y, d); }
                lib.title(i)
            };
            if perto > 0.05 && (na_fileira || !vivo || k == n) { t.tarja(x, y, d, d, LADO + CRESCE, nome, perto); }
            if foco { t.borda(x, y, d, d, 8.0, CANTO); }
            t.list.alvo_foco(x * s, y * s, d * s, d * s, foco, na_vaga, k);
        }

        /* ---------------- os cartões ---------------- */
        for k in 0..4 {
            let (x, y) = (103.0 + ox + PASSO_CARTAO * k as f32, CHAO_CARTAO - rola);
            let foco = linha == CARTOES && sel == k;
            t.cartao_do_inicio(lib, k, x, y);
            if foco { t.borda(x, y, CARTAO.0, CARTAO.1, 8.0, 8.0); }
            t.list.alvo_foco(x * s, y * s, CARTAO.0 * s, CARTAO.1 * s, foco, |ui, i| (ui.console.row, ui.console.selected) = (CARTOES, i), k);
        }
    }

    /* ---------------- os grupos, rolando ---------------- */
    if rola > 0.0 {
        for (g, (qual, jogos)) in ui.xbox_grupos.iter().enumerate() {
            let y = 1080.0 + g as f32 * PASSO_GRUPO - rola;
            if y > t.r.h || y < -PASSO_GRUPO { continue; }
            t.diz(L40, 103.0 + ox, y + 78.0, qual.nome(), BRANCO);
            for (k, &i) in jogos.iter().enumerate() {
                let i = i as usize;
                if i >= lib.len() { continue; }
                let (x, y) = (104.0 + ox + PASSO_RETRATO * k as f32, y + 120.0);
                let foco = linha == GRUPO + g && sel == k;
                t.retrato(lib, i, x, y, 216.0, 324.0);
                if foco { t.tarja(x, y, 216.0, 324.0, 216.0, lib.title(i), 1.0); t.borda(x, y, 216.0, 324.0, 8.0, CANTO); }
                t.list.alvo_foco(x * s, y * s, 216.0 * s, 324.0 * s, foco, |ui, v| (ui.console.row, ui.console.selected) = (GRUPO + v / 100, v % 100), g * 100 + k);
            }
        }
        if linha != usize::MAX && linha >= GRUPO { t.dicas("[A] Abrir   [X] Jogar   [B] Início"); }
    }
}

/* ------------------------------------------------------------------ */
/* O guia                                                              */
/* ------------------------------------------------------------------ */

fn jogando(ui: &UiState) -> bool { !ui.running_name.is_empty() }

/// Só nas capturas (`--xbox-foco linha,posição,aba[,jogo[,página]]`): põe o foco num lugar do
/// Início ou do guia, com um jogo aberto de mentira, ou abre uma página do painel do guia
/// (1: conquistas de exemplo, 2: energia, 3: confirmação).
pub fn por_foco(ui: &mut UiState, lib: &Library, onde: &str) {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    if v(3) > 0 && ui.home_count > 1 {
        ui.home_running = ui.home_games[1];
        ui.running_name = lib.title(ui.home_running as usize).to_string();
        ui.running_target = lib.target(ui.home_running as usize).into();
        ui.conquistas_estado = Some(Ok(()));
    }
    if no_guia(ui) {
        guia::foco_de_captura(ui, v(2), v(1));
        if v(4) > 0 { guia::pagina_de_captura(ui, v(4), v(1)); }
    } else {
        (ui.console.row, ui.console.selected) = (v(0), v(1));
        if v(0) == FILEIRA { na_vaga(ui, v(1)); }
        ui.xbox.entrou = true;
    }
}

/* ------------------------------------------------------------------ */
/* Meus jogos e apps                                                   */
/* ------------------------------------------------------------------ */

/// A geometria da grade, para a rolagem e a navegação do laço.
pub fn grade(width: f32, height: f32, count: usize) -> Grid {
    if vitrine::grade_da_loja() { vitrine::grade(width, height, count) } else { acervo::grade(width, height, count) }
}

#[allow(clippy::too_many_arguments)]
pub fn biblioteca(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    vitrine::marcar_grade(ui);
    if !na_loja(ui) { return acervo::desenhar(list, atlas, fonts, lib, visiveis, ui, w, h); }
    let r = regua(w, h);
    list.cores_exatas(|list| vitrine::desenhar(&mut Tela { list, atlas, fonts, ui, r }, lib, visiveis, w, h));
    if ui.seletor_console && layout::seletor_e_da_aba(ui) { seletor(list, atlas, fonts, ui, w, h); }
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                    */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    let ajustes = ui.jogo_ajustes && lib.source[jogo] != Source::Catalogue;
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        // O jogo do Catálogo tem a página da loja; o que a pessoa tem, a da biblioteca.
        if lib.source[jogo] == Source::Catalogue {
            vitrine::ficha(t, lib, jogo, w, h);
        } else {
            centro::fundo(t, lib, w, h);
            let at = t.list.mark();
            centro::pagina(t, lib, jogo, w, h);
            let p = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.22) };
            if p < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - p) * 36.0 * r.s, p); }
        }
        if aba > 0.0 { centro::conquistas(t, lib, jogo, aba); }
        let aberto = if ui.motion.reduced { 1.0 } else { ui.motion.sheet_in.ease(0.0, crate::motion::SHEET_IN) };
        if ui.download_sheet && lib.source[jogo] == Source::Catalogue { centro::baixar(t, lib, jogo, aberto); }
        if ajustes {
            centro::ajustes(t, lib, jogo, w, h, aberto);
        }
    });
}

/* ------------------------------------------------------------------ */
/* Os grupos e o fundo                                                 */
/* ------------------------------------------------------------------ */

/// Os grupos de baixo do Início, refeitos com a fileira. Uma lista com menos de três não vira grupo.
pub fn montar_grupos(ui: &UiState, lib: &Library) -> Vec<(Prateleira, Vec<u32>)> {
    GRUPOS.into_iter().map(|q| (q, crate::console_layout::lista_da(ui, lib, q, NO_GRUPO))).filter(|g| g.1.len() >= 3).collect()
}

/// O fundo sem arte: ondas verdes, calculadas. BGRA opaco de `w`×`h`.
pub fn ondas(w: usize, h: usize) -> Vec<u8> {
    // (altura, inclinação, amplitude, frequência, fase, espessura, engorda, cor de cima, cor de baixo)
    type Onda = (f32, f32, f32, f32, f32, f32, f32, [f32; 3], [f32; 3]);
    const ONDAS: [Onda; 7] = [
        (-0.30, 0.62, 0.10, 3.1, 0.4, 0.34, 0.25, [10.0, 52.0, 16.0], [22.0, 92.0, 30.0]),
        (-0.42, 0.50, 0.12, 3.4, 0.9, 0.22, 0.30, [40.0, 96.0, 22.0], [86.0, 146.0, 34.0]),
        (-0.30, 0.30, 0.09, 3.9, 1.5, 0.10, 0.26, [78.0, 120.0, 30.0], [132.0, 196.0, 48.0]),
        (0.52, 0.42, 0.10, 3.0, 2.6, 0.22, 0.10, [16.0, 84.0, 26.0], [7.0, 38.0, 14.0]),
        (0.66, 0.50, 0.09, 3.3, 2.9, 0.16, 0.06, [26.0, 104.0, 28.0], [9.0, 44.0, 14.0]),
        (0.74, 0.52, 0.07, 3.5, 3.3, 0.10, 0.02, [92.0, 116.0, 30.0], [38.0, 62.0, 18.0]),
        (0.88, 0.46, 0.06, 3.2, 3.7, 0.30, 0.10, [10.0, 46.0, 16.0], [4.0, 18.0, 8.0]),
    ];
    let mut px = vec![0u8; w * h * 4];
    let hf = h as f32;
    for x in 0..w {
        let u = x as f32 / w as f32;
        let curvas = ONDAS.map(|(a, inclina, amp, freq, fase, grossa, engorda, ..)| {
            let cima = a + inclina * u + amp * (u * freq + fase).sin() + amp * 0.3 * (u * freq * 2.3 + fase * 1.7).sin();
            (cima * hf, (cima + grossa + engorda * u + amp * 0.4 * (u * freq * 1.4 + fase).cos()) * hf)
        });
        for y in 0..h {
            let (v, yf) = (y as f32 / hf, y as f32);
            let mut cor = [5.0 + 4.0 * v, 11.0 + 9.0 * v, 7.0 + 5.0 * v];
            for (k, &(cima, baixo)) in curvas.iter().enumerate() {
                let cobre = (yf - cima + 0.5).clamp(0.0, 1.0) * (baixo - yf + 0.5).clamp(0.0, 1.0);
                // A sombra que a onda joga na de trás, acima dela.
                if yf < cima { let d = (cima - yf) / (0.05 * hf); if d < 1.0 { let e = 1.0 - 0.28 * (1.0 - d) * (1.0 - d); for c in &mut cor { *c *= e; } } }
                if cobre <= 0.0 { continue; }
                let p = ((yf - cima) / (baixo - cima).max(1.0)).clamp(0.0, 1.0);
                let (a, b) = (ONDAS[k].7, ONDAS[k].8);
                for c in 0..3 { cor[c] = mix(cor[c], mix(a[c], b[c], p) * (0.55 + 0.45 * u), cobre); }
            }
            let o = (y * w + x) * 4;
            // Um grão de meio nível, para o degradê não fazer faixas.
            let grao = ((x * 13 + y * 7) % 16) as f32 / 16.0 - 0.5;
            for c in 0..3 { px[o + c] = (cor[2 - c] + grao).clamp(0.0, 255.0) as u8; }
            px[o + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::{guia::{itens, Item, ABAS}, *};
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }
    fn ui(jogos: usize, grupos: &[usize]) -> UiState {
        let mut ui = UiState { tema: Tema::Xbox, home_count: jogos, ..Default::default() };
        for k in 0..jogos { ui.home_games[k] = k as u32; }
        ui.xbox_grupos = grupos.iter().zip(GRUPOS).map(|(&n, q)| (q, (100..100 + n as u32).collect())).collect();
        ui.audio.available = true;
        chegar(&mut ui, true);
        ui
    }

    #[test]
    fn a_fileira_cabe_na_tela_com_o_foco_em_qualquer_bloco() {
        for pos in 0..=VAGAS {
            let mut fim = 0.0;
            for k in 0..=VAGAS {
                let (x, d) = bloco(k, pos as f32);
                assert!(x >= fim, "bloco {k} por cima do anterior com o foco em {pos}");
                assert_eq!(d, if k == pos { 249.0 } else { 154.0 });
                fim = x + d;
            }
            assert!((fim - 1817.0).abs() < 1.0, "a margem da direita é a da esquerda: {fim}");
        }
    }

    #[test]
    fn o_inicio_anda_da_barra_do_alto_ate_os_grupos() {
        let mut u = ui(8, &[7, 3]);
        assert_eq!((u.console.row, u.console.selected), (FILEIRA, 0));
        passo(&mut u, Input { right: 2, ..i() }, false);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Game(2));
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false), Action::Jogar(2));
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, true), Action::Resume);
        passo(&mut u, Input { right: 20, ..i() }, false);
        assert_eq!((u.console.row, passo(&mut u, Input { accept: true, ..i() }, false)), (MAIS, Action::Library));
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (CARTOES, 3));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Friends);
        // O terceiro cartão é um recém-lançado; o segundo abre as Configurações nos temas.
        u.console.selected = 2;
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Abrir { jogo: 100, jogar: false });
        u.console.selected = 1;
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Settings);
        assert_eq!(layout::SettingsSection::ALL[u.settings_section], layout::SettingsSection::Temas);
        u.console.selected = 0;
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Library);
        u.console.selected = 3;
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (GRUPO, 5));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Abrir { jogo: 105, jogar: false });
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (GRUPO + 1, 2), "o grupo menor segura no último");
        passo(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!(u.console.row, GRUPO + 1);
        passo(&mut u, Input { back: true, ..i() }, false);
        assert_eq!(u.console.row, MAIS, "o B volta à fileira, onde ela estava");
        passo(&mut u, Input { back: true, ..i() }, false);
        assert_eq!((u.console.row, u.console.selected), (FILEIRA, 0));
        passo(&mut u, Input { up: 1, ..i() }, false);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), Action::Profile);
        for a in [Action::Library, Action::Catalogue, Action::GamePass, Action::Buscar, Action::Settings] {
            passo(&mut u, Input { right: 1, ..i() }, false);
            assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false), a);
        }
        assert_eq!(SOURCES[layout::ABA_XBOX].1, Some(Source::Xbox));
    }

    /// Cem mil apertos ao acaso no Início e no guia, com a biblioteca e o jogo aberto mudando.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut u = ui(8, &[7, 7, 7]);
        for _ in 0..100_000 {
            if sorte(30) == 0 {
                u.home_count = sorte(9) as usize;
                u.xbox_grupos.truncate(0);
                for q in GRUPOS.into_iter().take(sorte(4) as usize) { u.xbox_grupos.push((q, vec![5; 1 + sorte(7) as usize])); }
            }
            if sorte(60) == 0 { u.running_name = if sorte(2) == 0 { String::new() } else { "Jogo".into() }; u.overlay_jogo = sorte(2) == 0; }
            let qual = sorte(13);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, tab_next: qual == 7, tab_prev: qual == 8, filter_next: qual == 9, ..i() };
            let aberto = jogando(&u);
            if u.console.page == Page::Quick {
                let a = passo_do_guia(&mut u, e, aberto);
                if let Action::Game(k) = a { assert!(k < u.home_count); }
                if matches!(a, Action::Resume | Action::Screenshot | Action::Record | Action::Overlay) { assert!(aberto, "{a:?} sem jogo"); }
                let (lista, _) = itens(&u, u.xbox.aba);
                assert!(u.xbox.sel < lista.len() || e.tab_next, "item {} de {}", u.xbox.sel, lista.len());
                if u.console.page != Page::Quick || matches!(a, Action::Resume | Action::Previous) { u.console.open(Page::Home); sair(&mut u); }
            } else {
                chegar(&mut u, true);
                let a = passo(&mut u, e, aberto);
                chegar(&mut u, true);
                let cabem = match u.console.row { TOPO => 6, FILEIRA => u.home_count, MAIS => 1, CARTOES => 4, l => u.xbox_grupos[l - GRUPO].1.len() };
                assert!(u.console.selected < cabem, "fileira {} posição {} de {cabem}", u.console.row, u.console.selected);
                if let Action::Game(k) | Action::Jogar(k) = a { assert!(k < u.home_count); }
                if sorte(20) == 0 { u.console.open(Page::Quick); }
            }
            let _ = destaque(&u);
            animar(&mut u, 0.016);
        }
    }

    /// O guia só muda a forma: tudo o que o menu rápido faz continua a um caminho de distância.
    #[test]
    fn o_guia_tem_tudo_o_que_o_menu_rapido_tem() {
        let mut u = ui(4, &[]);
        u.running_name = "Jogo".into();
        u.home_running = 2;
        u.overlay_jogo = true;
        u.dlss5 = Some(crate::dlss5::Vista::exemplo());
        u.tem_quick_resume = true;
        u.conquistas_estado = Some(Ok(()));
        let mut acoes = Vec::new();
        let mut paginas = Vec::new();
        for aba in ABAS.into_iter().chain([Aba::Som]) {
            for sel in 0..itens(&u, aba).0.len() {
                u.console.open(Page::Quick);
                (u.xbox.aba, u.xbox.sel) = (aba, sel);
                acoes.push(passo_do_guia(&mut u, Input { accept: true, ..i() }, true));
                paginas.push(u.console.page);
            }
        }
        for a in [Action::Resume, Action::Library, Action::Mute, Action::Friends, Action::Achievements, Action::Overlay, Action::Settings, Action::Screenshot, Action::Record, Action::Profile, Action::Downloads, Action::Catalogue, Action::Buscar] {
            assert!(acoes.contains(&a), "{a:?} sumiu do guia");
        }
        for p in [Page::Home, Page::Performance, Page::Fans, Page::Power, Page::Achievements, Page::Confirm(PowerAction::CloseGame), Page::Dlss5, Page::Guardados] {
            assert!(paginas.contains(&p), "{p:?} sumiu do guia");
        }
        // O jogo aberto não aparece de novo entre os recentes.
        assert!(!itens(&u, Aba::Guia).0.contains(&Item::Recente(2)));
        u.console.open(Page::Quick);
        (u.xbox.aba, u.xbox.sel) = (Aba::Som, 0);
        assert_eq!(passo_do_guia(&mut u, Input { right: 2, ..i() }, true), Action::Volume(10));
        // Do rodapé, o B volta para o botão dele; das Configurações, fecha.
        u.xbox.som_do_rodape = true;
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::None);
        assert_eq!((u.xbox.aba, itens(&u, Aba::Guia).0[u.xbox.sel]), (Aba::Guia, Item::Som));
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::Resume);
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::Previous);
    }

    #[test]
    fn voltar_de_uma_pagina_do_guia_cai_no_mesmo_item_e_abrir_de_novo_comeca_do_alto() {
        let mut u = ui(4, &[]);
        u.screen = Screen::Console;
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        (u.xbox.aba, u.xbox.sel) = (Aba::Jogo, 1);
        animar(&mut u, 0.016);
        u.console.open(Page::Fans);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!((u.xbox.aba, u.xbox.sel), (Aba::Jogo, 1));
        u.console.open(Page::Home);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!((u.xbox.aba, u.xbox.sel), (Aba::Guia, 0));
    }

    #[test]
    fn as_ondas_sao_opacas_e_verdes() {
        let px = ondas(320, 135);
        let (mut b, mut g, mut r) = (0u64, 0u64, 0u64);
        for p in px.chunks_exact(4) { assert_eq!(p[3], 255); b += p[0] as u64; g += p[1] as u64; r += p[2] as u64; }
        assert!(g > r && r > b, "r {r} g {g} b {b}");
    }
}
