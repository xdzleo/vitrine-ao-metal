//! O tema Xbox 360: a NXE, a dash do Xbox 360 de 2008, como o tema "Xbox 360 NXE Dashboard"
//! (de Neon Silicon, versão 1.0.2) a refez para o Playnite.
//!
//! A REFERÊNCIA É O TEMA DO PLAYNITE, peça por peça: o carrossel de cartões que encolhem para a
//! direita (`GameCarouselControl.xaml`), os filtros em cima dele (o "Menu" primeiro, com os
//! atalhos em cartões verdes), as barras do alto e de baixo, a página do jogo
//! (`GameDetails.xaml`), o menu "Opções do jogo" (`GameMenu.xaml`) e o guia (`MainMenu.xaml`).
//! As medidas são as do XAML dele, na régua de 1920×1080; o carrossel, como lá, não anima: os
//! cartões trocam de lugar no aperto.
//!
//! A LETRA é a do tema: a Titillium Web (licença OFL, a mesma cópia que ele traz, ver
//! `assets/console/fontes`) e a Segoe UI do Windows. Os ícones dos cartões do menu são os
//! emoji que o tema escreve, da Segoe UI Emoji: o WPF os desenha numa cor só, como aqui.
//!
//! NADA DA MICROSOFT VEM EMBUTIDO. O papel de parede da NXE e o logotipo do Xbox que o tema
//! traz são da Microsoft, e o tema não tem licença: sem o pacote, o fundo é uma conta
//! (`fundo_nxe`) e o logotipo é uma esfera prateada (`orbe`). Com o `.pthm` do tema
//! instalado nas Configurações (ver `pacote_tema.rs`), entram os arquivos dele: o fundo, o
//! logotipo, a música e os sons.
//!
//! O que é daqui: o Início, o guia (o menu rápido) e a página do jogo. O resto do Tungsten usa
//! as telas de sempre nas cores do tema (ver `temas::cor`). Cada aperto devolve as mesmas
//! `Action` do console: o laço principal não ganha outro caminho de abrir jogo nem ajustes.

use std::cell::Cell;

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    controller_family::Family,
    controller_glyphs::Button,
    glass,
    layout::{self, DetailAction, Fonts, Gesto, QuadList, Screen, UiState},
    library::{Library, Source},
    ps5ish::{self, argb, regua, Tela, BRANCO},
    ps5ish_folha::{Lugar, X360},
    system_icons as icon,
    text::{Atlas, Weight},
    theme::{alpha, Color, Theme},
};

/// Quantos jogos recentes o Início guarda (`home_games`): o guia não usa, mas a conta é a mesma.
pub const VAGAS: usize = 8;

/* ------------------------------------------------------------------ */
/* Letras                                                             */
/* ------------------------------------------------------------------ */

/// Os ícones dos cartões do menu.
pub const EMOJI: &str = "Segoe UI Emoji";
/// O 🗕 só existe nesta.
pub const SIMBOLO: &str = "Segoe UI Symbol";
const SEGOE: &str = "Segoe UI";
const SEMI: &str = "Segoe UI Semibold";
const TITILLIUM: &str = "Titillium Web";

/// Os tamanhos do tema, em 1080p. Entram no atlas logo depois das do PS5ish
/// (`ps5ish::fontes`).
pub(crate) const LETRAS: [(f32, Weight, &str); 18] = [
    // Os filtros vizinhos e o atual (o ponto verde em negrito, o nome em semibold).
    (24.0, Weight::Normal, SEGOE),
    (32.0, Weight::Bold, SEGOE),
    (32.0, Weight::DemiBold, SEMI),
    // O nome em foco e a conta "1 de 15".
    (24.0, Weight::Bold, SEGOE),
    (22.0, Weight::Normal, SEGOE),
    // O nome na faixa do cartão, e o do cartão do menu.
    (13.0, Weight::DemiBold, SEMI),
    (14.0, Weight::DemiBold, SEMI),
    // A descrição da página do jogo (`HtmlFontSize="16"`).
    (16.0, Weight::Normal, SEGOE),
    // A letra dentro do botão desenhado nas barras.
    (15.0, Weight::Bold, SEGOE),
    // A hora, a carga do controle e as dicas da barra de baixo.
    (18.0, Weight::Light, TITILLIUM),
    (16.0, Weight::Light, TITILLIUM),
    (20.0, Weight::Normal, TITILLIUM),
    // A letra de base do tema (`FontSize` 22, Titillium Web Light) e os títulos em negrito.
    (22.0, Weight::Light, TITILLIUM),
    (22.0, Weight::Bold, TITILLIUM),
    (38.0, Weight::Bold, TITILLIUM),
    (28.0, Weight::Bold, TITILLIUM),
    // Os ícones do menu (`FontSize="64"`).
    (64.0, Weight::Normal, EMOJI),
    (64.0, Weight::Normal, SIMBOLO),
];
const BASE: usize = ps5ish::QUANTAS;
const G24: usize = BASE;
const GB32: usize = BASE + 1;
const GS32: usize = BASE + 2;
const GB24: usize = BASE + 3;
const G22: usize = BASE + 4;
const GS13: usize = BASE + 5;
const GS14: usize = BASE + 6;
const G16: usize = BASE + 7;
const GB15: usize = BASE + 8;
const T18: usize = BASE + 9;
const T16: usize = BASE + 10;
const T20: usize = BASE + 11;
const T22: usize = BASE + 12;
const TB22: usize = BASE + 13;
const TB38: usize = BASE + 14;
const TB28: usize = BASE + 15;
const E64: usize = BASE + 16;

/// As famílias dos ícones: o atlas só rasteriza `ICONES` delas.
pub fn de_icones(familia: &str) -> bool {
    familia == EMOJI || familia == SIMBOLO
}

/// Qual das duas tem o ícone: 0 a Segoe UI Emoji, 1 a Segoe UI Symbol.
pub fn fonte_do_icone(ch: char) -> usize {
    usize::from(ch == '🗕')
}

/// Os emoji dos cartões do menu, os mesmos do tema.
pub const ICONES: &[char] = &['🔀', '🎮', '⚙', '🔍', '🛒', '📥', '👥', '🏆', '🔧', '🔁', '🗕', '✖', '🖥', '⏹'];

/* ------------------------------------------------------------------ */
/* Cores (Constants.xaml e GameCarouselControl.xaml)                  */
/* ------------------------------------------------------------------ */

const VERDE: Color = argb(0xff9bc848);
const SELECAO: Color = argb(0xff00ff00);
const BRILHO: Color = argb(0xff92c83e);
const VEU: Color = argb(0xdd000000);
const CARTAO: Color = argb(0xff333333);
/// A faixa do nome (#DD000000) já assentada no cinza do cartão: opaca, para os dois pedaços
/// dela não se somarem onde se encontram.
const FAIXA: Color = argb(0xff070707);
const VIZINHO: Color = argb(0x66ffffff);
const CONTA: Color = argb(0x99ffffff);
const ICONE: Color = argb(0xddffffff);
const CONTROLE: Color = argb(0xff3a3a3a);
const ESCURO: Color = argb(0xff1a1a1a);
const PRETO: Color = [0.0, 0.0, 0.0, 1.0];
const NADA: Color = [0.0; 4];

/* ------------------------------------------------------------------ */
/* O menu e as listas                                                 */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Atalho { Aleatorio, Biblioteca, Ajustes, Buscar, Catalogo, Downloads, Amigos, Perfil, EasyFps, Reiniciar, Minimizar, Sair, Area, Desligar }

/// Os cartões do filtro "Menu", na ordem do tema (`LoadMenuItems`): o que o Tungsten não tem
/// (atualizar a biblioteca, extensões, suspender) sai, e o que só o Tungsten tem entra no meio.
const MENU: [(Atalho, char, &str); 14] = [
    (Atalho::Aleatorio, '🔀', "Escolher um jogo aleatório"),
    (Atalho::Biblioteca, '🎮', "Biblioteca"),
    (Atalho::Ajustes, '⚙', "Configurações"),
    (Atalho::Buscar, '🔍', "Buscar"),
    (Atalho::Catalogo, '🛒', "Catálogo"),
    (Atalho::Downloads, '📥', "Downloads"),
    (Atalho::Amigos, '👥', "Amigos e chat"),
    (Atalho::Perfil, '🏆', "Meu perfil"),
    (Atalho::EasyFps, '🔧', "EasyFPS"),
    (Atalho::Reiniciar, '🔁', "Reiniciar o PC"),
    (Atalho::Minimizar, '🗕', "Minimizar"),
    (Atalho::Sair, '✖', "Sair do Tungsten"),
    (Atalho::Area, '🖥', "Ir para a área de trabalho"),
    (Atalho::Desligar, '⏹', "Desligar o PC"),
];

const TODOS: &str = "Todos";
const INSTALADOS: &str = "Instalados";

/// As listas dos filtros, refeitas com a biblioteca (`refresh_home`). "Todos" primeiro, como
/// o "All" do tema; as outras em ordem de nome, e só as que têm jogo. Todas em ordem de nome
/// (`order`), menos os jogados recentemente: os cinquenta últimos, do mais recente
/// (`GetFilteredGames`).
pub fn montar_listas(lib: &Library, order: &[u32]) -> Vec<(&'static str, Vec<u32>)> {
    let meus: Vec<u32> = order.iter().copied().filter(|&i| (i as usize) < lib.len() && lib.source[i as usize] != Source::Catalogue).collect();
    let so = |f: &dyn Fn(usize) -> bool| -> Vec<u32> { meus.iter().copied().filter(|&i| f(i as usize)).collect() };
    let mut recentes = so(&|i| lib.last_played[i] > 0);
    recentes.sort_by_key(|&i| std::cmp::Reverse(lib.last_played[i as usize]));
    recentes.truncate(50);
    let mut v: Vec<(&'static str, Vec<u32>)> = vec![(TODOS, meus.clone())];
    for (nome, jogos) in [
        ("Clássicos", so(&|i| lib.source[i] == Source::Classics)),
        ("Favoritos", so(&|i| lib.favorite[i])),
        (INSTALADOS, so(&|i| lib.instalado(i))),
        ("Jogados recentemente", recentes),
        ("Local", so(&|i| lib.source[i] == Source::Local)),
        ("Mais jogados", so(&|i| lib.minutes[i] > 0)),
        ("Recomp", so(&|i| lib.source[i] == Source::Recomp)),
        ("Steam", so(&|i| lib.source[i] == Source::Steam)),
        ("Xbox", so(&|i| lib.source[i] == Source::Xbox)),
    ] {
        if !jogos.is_empty() {
            v.push((nome, jogos));
        }
    }
    v
}

/* ------------------------------------------------------------------ */
/* Estado                                                             */
/* ------------------------------------------------------------------ */

/// O que o guia tem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Retomar, Conquistas, Overlay, Capturar, Gravar, Fechar,
    Inicio, Biblioteca, Catalogo, Downloads, Amigos, Perfil, Volume, Mudo, EasyFps, Ventoinhas, Ajustes, Energia,
}

/// O que o menu "Opções do jogo" tem: os botões da ficha (`DetailAction::visible_com`) e as
/// conquistas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opcao { Acao(usize), Conquistas }

#[derive(Clone, Debug)]
pub struct Estado {
    /// O filtro em cima do carrossel: 0 é o Menu, e os outros são `x360_listas`, em ordem.
    filtro: usize,
    /// O nome dele: refeitas as listas, o filtro é achado de novo por ele.
    nome: &'static str,
    sel: usize,
    /// O jogo em foco: a lista refeita (um jogo novo, um favorito) não tira o foco dele.
    jogo: u32,
    /// O item do guia, e se o guia (ou uma página aberta dele) está na tela.
    guia: usize,
    no_guia: bool,
    rolagem: Cell<f32>,
    /// A página do jogo: o botão em foco (0 o principal, 1 "Opções do jogo").
    botao: usize,
    /// O menu "Opções do jogo" aberto, e o item dele em foco.
    opcoes: bool,
    opcao: usize,
    /// O menu veio do Start no Início: o B dele volta direto para o carrossel.
    opcoes_do_inicio: bool,
    pede_opcoes: bool,
    /// Quantas linhas da descrição rolaram, e até onde dá (o desenho sabe).
    descricao: usize,
    descricao_fim: Cell<usize>,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            filtro: 0, nome: "Menu", sel: 0, jogo: u32::MAX, guia: 0, no_guia: false, rolagem: Cell::new(0.0),
            botao: 0, opcoes: false, opcao: 0, opcoes_do_inicio: false, pede_opcoes: false, descricao: 0, descricao_fim: Cell::new(0),
        }
    }
}

/// O guia aberto: o menu rápido deste tema.
pub fn no_guia(ui: &UiState) -> bool {
    ui.screen == Screen::Console && ui.console.page == Page::Quick
}

fn filtros(ui: &UiState) -> usize {
    1 + ui.x360_listas.len()
}

fn nome_do_filtro(ui: &UiState, f: usize) -> &'static str {
    if f == 0 { "Menu" } else { ui.x360_listas.get(f - 1).map_or(TODOS, |l| l.0) }
}

fn quantos(ui: &UiState, f: usize) -> usize {
    if f == 0 { MENU.len() } else { ui.x360_listas.get(f - 1).map_or(0, |l| l.1.len()) }
}

fn jogo_em(ui: &UiState, f: usize, sel: usize) -> Option<u32> {
    if f == 0 { None } else { ui.x360_listas.get(f - 1).and_then(|l| l.1.get(sel)).copied() }
}

/// O jogo do cartão em foco (`None` no Menu).
pub fn jogo_em_foco(ui: &UiState) -> Option<u32> {
    jogo_em(ui, ui.x360.filtro, ui.x360.sel)
}

/// O foco num lugar: o filtro, o cartão e o jogo dele, juntos.
fn por(ui: &mut UiState, f: usize, sel: usize) {
    let f = f.min(filtros(ui) - 1);
    let sel = sel.min(quantos(ui, f).saturating_sub(1));
    let (nome, jogo) = (nome_do_filtro(ui, f), jogo_em(ui, f, sel).unwrap_or(u32::MAX));
    let e = &mut ui.x360;
    (e.filtro, e.nome, e.sel, e.jogo) = (f, nome, sel, jogo);
}

/// O clique num cartão do carrossel.
fn ir_para(ui: &mut UiState, sel: usize) {
    let f = ui.x360.filtro;
    por(ui, f, sel);
}

/// Cima e baixo: o filtro de cima ou o de baixo, e o primeiro cartão dele, mesmo na ponta
/// (`SelectNextFilter` recarrega a lista sempre).
fn trocar_filtro(ui: &mut UiState, passo: i32) {
    let f = (ui.x360.filtro as i32 + passo).clamp(0, filtros(ui) as i32 - 1) as usize;
    por(ui, f, 0);
}

/// O Início apareceu (ou as listas foram refeitas): o filtro volta a ser achado pelo nome, e
/// o foco segue o jogo onde ele estiver. Nunca num lugar que sumiu.
pub fn chegar(ui: &mut UiState) {
    let e = &ui.x360;
    let f = if e.filtro == 0 { 0 } else { ui.x360_listas.iter().position(|l| l.0 == e.nome).map_or(e.filtro, |p| p + 1) };
    let mut sel = e.sel;
    if e.jogo != u32::MAX && jogo_em(ui, f, sel) != Some(e.jogo) {
        if let Some(p) = ui.x360_listas.get(f.wrapping_sub(1)).and_then(|l| l.1.iter().position(|&g| g == e.jogo)) {
            sel = p;
        }
    }
    por(ui, f, sel);
}

/// Os jogos de que vale ter o cartão: os nove à vista, dois atrás e três adiante.
pub fn a_vista(ui: &UiState) -> Vec<u32> {
    let f = ui.x360.filtro;
    if f == 0 { return Vec::new(); }
    let Some((_, jogos)) = ui.x360_listas.get(f - 1) else { return Vec::new() };
    let sel = ui.x360.sel.min(jogos.len().saturating_sub(1));
    jogos[sel.saturating_sub(2)..(sel + CX.len() + 3).min(jogos.len())].to_vec()
}

/// Avança o que o tempo muda. O carrossel do tema não anima: só a página do jogo e o guia
/// guardam onde estavam.
pub fn animar(ui: &mut UiState, _dt: f32) -> bool {
    let guia = no_guia(ui);
    let dentro = guia || (ui.screen == Screen::Console && !matches!(ui.console.page, Page::Home | Page::Switcher | Page::Tarefas | Page::Apps));
    let fora = ui.screen != Screen::Console;
    let e = &mut ui.x360;
    if guia && !e.no_guia {
        e.guia = 0;
        e.rolagem.set(0.0);
    }
    e.no_guia = dentro || (e.no_guia && fora);
    if ui.screen != Screen::Detail {
        (e.botao, e.opcoes, e.opcao, e.descricao, e.opcoes_do_inicio) = (0, false, 0, 0, false);
    }
    false
}

/* ------------------------------------------------------------------ */
/* O Início                                                           */
/* ------------------------------------------------------------------ */

/// Um passo do controle no Início. `menu`: o Start (o ≡). `aberto`: o jogo em foco é o que
/// está rodando.
pub fn passo(ui: &mut UiState, i: Input, menu: bool, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    chegar(ui);
    let troca = (i.down > 0 || i.tab_next) as i32 - (i.up > 0 || i.tab_prev) as i32;
    if troca != 0 {
        trocar_filtro(ui, troca);
        return Action::None;
    }
    let (f, sel) = (ui.x360.filtro, ui.x360.sel);
    if i.back {
        por(ui, f, 0);
        return Action::None;
    }
    // Esquerda e direita andam um cartão; os gatilhos, nove (uma tela de cartões).
    let anda = i.right as i64 - i.left as i64 + 9 * (i.filter_next as i64 - i.filter_prev as i64);
    if anda != 0 {
        let fim = quantos(ui, f).saturating_sub(1) as i64;
        por(ui, f, (sel as i64 + anda).clamp(0, fim) as usize);
        return Action::None;
    }
    if quantos(ui, f) == 0 { return if menu { Action::Settings } else { Action::None }; }
    match jogo_em(ui, f, sel) {
        None if menu => Action::Settings,
        None if i.accept => atalho(ui, MENU[sel.min(MENU.len() - 1)].0),
        None => Action::None,
        Some(jogo) if menu => {
            // "Opções do jogo": a página dele, já com o menu aberto.
            ui.x360.pede_opcoes = true;
            Action::Abrir { jogo, jogar: false }
        }
        Some(jogo) if i.accept => Action::Abrir { jogo, jogar: false },
        Some(_) if i.alternate && aberto => Action::Resume,
        Some(jogo) if i.alternate => Action::Abrir { jogo, jogar: true },
        Some(_) => Action::None,
    }
}

fn atalho(ui: &mut UiState, a: Atalho) -> Action {
    // O "não" e o B voltam ao carrossel, sem a lista de energia nem o guia no meio.
    let direto = |ui: &mut UiState, p: Page| {
        ui.console.open(p);
        ui.console.direto_do_inicio = true;
        Action::None
    };
    match a {
        Atalho::Aleatorio => sortear(ui).map_or(Action::None, |jogo| Action::Abrir { jogo, jogar: false }),
        Atalho::Biblioteca => Action::Library,
        Atalho::Ajustes => Action::Settings,
        Atalho::Buscar => Action::Buscar,
        Atalho::Catalogo => Action::Catalogue,
        Atalho::Downloads => Action::Downloads,
        Atalho::Amigos => Action::Friends,
        Atalho::Perfil => Action::Profile,
        Atalho::EasyFps => direto(ui, Page::Performance),
        Atalho::Area => Action::Desktop,
        Atalho::Minimizar => Action::Power(PowerAction::Hide),
        Atalho::Reiniciar => direto(ui, Page::Confirm(PowerAction::Restart)),
        Atalho::Sair => direto(ui, Page::Confirm(PowerAction::Exit)),
        Atalho::Desligar => direto(ui, Page::Confirm(PowerAction::Shutdown)),
    }
}

/// Um jogo ao acaso, dos instalados (ou de todos, sem nenhum instalado).
fn sortear(ui: &UiState) -> Option<u32> {
    let lista = ui.x360_listas.iter().find(|l| l.0 == INSTALADOS).or_else(|| ui.x360_listas.first())?;
    if lista.1.is_empty() { return None; }
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    Some(lista.1[(x % lista.1.len() as u64) as usize])
}

/// Os cartões do carrossel: onde cada um começa antes da escala e a escala dele, do em foco
/// (0) ao nono (`StackIndex`).
const CX: [f32; 9] = [0.0, 300.0, 555.0, 765.0, 945.0, 1095.0, 1222.0, 1335.0, 1432.0];
const CS: [f32; 9] = [1.0, 0.97, 0.94, 0.91, 0.88, 0.85, 0.82, 0.79, 0.76];
const CARTAO_W: f32 = 400.0;
const CARTAO_H: f32 = 225.0;
/// A faixa do nome: Segoe UI Semibold 13 (17,29 de linha) com 6 em cima e embaixo.
const FAIXA_H: f32 = 29.29;
/// O centro da fileira de cartões, na régua de 1080 (a fileira fica no meio da tela).
const MEIO: f32 = 540.0;

/// O cartão `k`: (x, y, largura, altura, escala). `oy` desloca na altura da tela.
fn cartao(k: usize, oy: f32) -> (f32, f32, f32, f32, f32) {
    let e = CS[k];
    (40.0 + CX[k] * e, MEIO - CARTAO_H * 0.5 * e + oy, CARTAO_W * e, CARTAO_H * e, e)
}

fn folha(ui: &UiState) -> Option<X360> {
    ui.ps5_folha.as_ref().and_then(|o| o.x360)
}

fn familia(ui: &UiState) -> Family {
    ui.controller_icons.resolve(ui.controller)
}

/// O recorte de `uv` (uma imagem `aspecto`) que cobre uma tela `tela` sem deformar, no meio.
fn cobrir(uv: [f32; 4], aspecto: f32, tela: f32) -> [f32; 4] {
    let [u0, v0, u1, v1] = uv;
    if tela > aspecto {
        let m = (v1 - v0) * (1.0 - aspecto / tela) * 0.5;
        [u0, v0 + m, u1, v1 - m]
    } else {
        let m = (u1 - u0) * (1.0 - tela / aspecto) * 0.5;
        [u0 + m, v0, u1 - m, v1]
    }
}

impl<'c> Tela<'_, '_, 'c> {
    /// Uma linha centrada em `cy`, na escala `e` (os cartões que encolhem). Devolve a largura.
    fn diz_em(&mut self, k: usize, x: f32, cy: f32, t: &str, e: f32, cor: Color) -> f32 {
        let (f, s) = (self.letra(k), self.r.s);
        let a = s / self.fonts.ps5_escala.max(0.01) * e;
        let (px, py) = ((x * s).round(), (cy * s - f.line_height * a * 0.5).round());
        if (a - 1.0).abs() < 0.002 { self.list.text(f, px, py, t, cor); } else { self.list.text_scaled(f, px, py, t, cor, a); }
        self.mede(k, t) * e
    }
    /// `t` cortado com reticências para caber em `max` (`TextTrimming="CharacterEllipsis"`).
    fn corta(&self, k: usize, t: &str, max: f32) -> String {
        if self.mede(k, t) <= max { return t.to_string(); }
        let (f, esc) = (self.letra(k), self.fonts.ps5_escala.max(0.01));
        let reticencias = f.glyph('…').advance / esc;
        let (mut largura, mut v) = (0.0, String::new());
        for c in t.chars() {
            let a = f.glyph(c).advance / esc;
            if largura + a + reticencias > max { break; }
            largura += a;
            v.push(c);
        }
        v.push('…');
        v
    }
    /// A sombra de um texto (`DropShadowEffect` com `Direction` 315): cópias pretas em volta
    /// do ponto deslocado, que somam a força pedida.
    #[allow(clippy::too_many_arguments)]
    fn sombra_de(&mut self, k: usize, x: f32, cy: f32, t: &str, distancia: f32, forca: f32, borrao: f32) {
        let o = distancia * std::f32::consts::FRAC_1_SQRT_2;
        let b = (borrao * 0.25).max(0.6);
        for (dx, dy, p) in [(0.0, 0.0, 0.40), (-b, 0.0, 0.15), (b, 0.0, 0.15), (0.0, -b, 0.15), (0.0, b, 0.15)] {
            self.diz(k, x + o + dx, cy + o + dy, t, alpha(PRETO, forca * p));
        }
    }
    /// Idem, e o texto por cima. A sombra sai do alfa do texto, como a do WPF: a de um texto
    /// translúcido (o filtro vizinho, a conta) é fraca na mesma medida.
    #[allow(clippy::too_many_arguments)]
    fn diz_com_sombra(&mut self, k: usize, x: f32, cy: f32, t: &str, cor: Color, distancia: f32, forca: f32, borrao: f32) -> f32 {
        self.sombra_de(k, x, cy, t, distancia, forca * cor[3], borrao);
        self.diz(k, x, cy, t, cor)
    }
    /// A sombra de um retângulo: camadas que crescem, mais fortes no meio.
    #[allow(clippy::too_many_arguments)]
    fn sombra(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, distancia: f32, forca: f32, borrao: f32) {
        let o = distancia * std::f32::consts::FRAC_1_SQRT_2;
        let camadas = 4;
        let a = 1.0 - (1.0 - forca).powf(1.0 / camadas as f32);
        for n in 0..camadas {
            let g = borrao * ((n as f32 + 0.5) / camadas as f32 - 0.5);
            self.ret(x + o - g, y + o - g, w + 2.0 * g, h + 2.0 * g, (raio + g).max(0.0), alpha(PRETO, a));
        }
    }
    /// O brilho em volta de um traço (o `DropShadowEffect` sem distância de uma borda):
    /// anéis por fora e por dentro.
    #[allow(clippy::too_many_arguments)]
    fn brilho(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, cor: Color, forca: f32, borrao: f32) {
        let s = self.r.s;
        let passo = borrao / 4.0;
        for (d, p) in [(3.0, 0.18), (2.0, 0.42), (1.0, 0.75), (-1.0, 0.5), (-2.0, 0.2)] {
            let d = d * passo;
            self.list.bordered((x - d) * s, (y - d) * s, (w + 2.0 * d) * s, (h + 2.0 * d) * s, NADA, alpha(cor, forca * p), passo.max(1.0) * s, (raio + d).max(0.5) * s);
        }
    }
    /// O botão do tema (`ButtonEx`): #22FFFFFF com a borda #44FFFFFF de 2; no foco, #44FFFFFF
    /// com a borda verde de 3.
    fn botao(&mut self, x: f32, y: f32, w: f32, h: f32, foco: bool) {
        let s = self.r.s;
        if foco {
            self.list.bordered(x * s, y * s, w * s, h * s, argb(0x44ffffff), VERDE, 3.0 * s, 4.0 * s);
        } else {
            self.list.bordered(x * s, y * s, w * s, h * s, argb(0x22ffffff), argb(0x44ffffff), 2.0 * s, 4.0 * s);
        }
    }
    /// Uma das faixas de degradê do tema (na folha), com o canto arredondado.
    #[allow(clippy::too_many_arguments)]
    fn faixa(&mut self, uv: Option<[f32; 4]>, x: f32, y: f32, w: f32, h: f32, raio: f32, sem: Color) {
        let s = self.r.s;
        match uv {
            Some(uv) => self.list.folha_redonda(x * s, y * s, w * s, h * s, uv, 1.0, raio * s),
            None => self.ret(x, y, w, h, raio, sem),
        }
    }
    /// O logotipo do Xbox (o do pacote, ou a esfera): 28 na barra, 40 no guia.
    fn logo(&mut self, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        let Some(p) = folha(self.ui) else {
            self.ret(x, y, d, d, d * 0.5, argb(0xffc8c8c8));
            return;
        };
        let l: Lugar = p.logo[usize::from(d > 34.0)];
        let exato = (d * s - l.px[0]).abs() < 0.75;
        if exato {
            self.list.folha((x * s).round(), (y * s).round(), l.px[0], l.px[1], l.uv, 1.0);
        } else {
            self.list.folha(x * s, y * s, d * s, d * s, l.uv, 1.0);
        }
    }
    /// A pilha deitada da carga do controle, com o polo à direita.
    fn pilha(&mut self, x: f32, cy: f32, porcento: u8) {
        let s = self.r.s;
        self.list.bordered(x * s, (cy - 5.0) * s, 19.0 * s, 10.0 * s, NADA, BRANCO, 1.4 * s, 1.5 * s);
        self.ret(x + 19.0, cy - 2.5, 2.0, 5.0, 0.5, BRANCO);
        let cheio = porcento.min(100) as f32 / 100.0 * 15.0;
        if cheio > 0.5 { self.ret(x + 2.0, cy - 3.0, cheio, 6.0, 0.5, BRANCO); }
    }
    /// Um botão do controle como o tema o desenha nas barras: o círculo vazado de 28 e a letra.
    fn glifo(&mut self, b: Button, x: f32, cy: f32) {
        let (s, fam) = (self.r.s, familia(self.ui));
        self.list.bordered(x * s, (cy - 14.0) * s, 28.0 * s, 28.0 * s, NADA, BRANCO, 2.2 * s, 14.0 * s);
        let cx = x + 14.0;
        match (b, fam) {
            (Button::Menu, _) | (Button::View, _) => {
                for k in [-4.0, 0.0, 4.0] { self.ret(cx - 6.0, cy + k - 1.0, 12.0, 2.0, 1.0, BRANCO); }
            }
            (Button::Alternate, Family::PlayStation) => self.list.bordered((cx - 5.0) * s, (cy - 5.0) * s, 10.0 * s, 10.0 * s, NADA, BRANCO, 1.8 * s, 1.0 * s),
            (Button::Back, Family::PlayStation) => self.list.bordered((cx - 5.5) * s, (cy - 5.5) * s, 11.0 * s, 11.0 * s, NADA, BRANCO, 1.8 * s, 5.5 * s),
            _ => {
                let l = b.fallback(fam);
                let lw = self.mede(GB15, l);
                self.diz(GB15, cx - lw * 0.5, cy, l, BRANCO);
            }
        }
    }
    /// A barra do alto ou a de baixo: 60 de altura, de #44000000 a #66000000.
    fn barra(&mut self, y: f32, linha: bool) {
        let (w, s) = (self.r.w, self.r.s);
        self.ret(0.0, y, w, 60.0, 0.0, argb(0x44000000));
        self.list.shade(0.0, y * s, w * s, 60.0 * s, alpha(PRETO, 0.181), 0.0);
        if linha { self.ret(0.0, y + 58.0, w, 2.0, 0.0, VERDE); }
    }
    /// As dicas da barra de baixo: o botão, o nome, 46 até o próximo.
    fn dicas_da_barra(&mut self, itens: &[(Button, &str)]) {
        let (s, cy) = (self.r.s, self.r.h - 30.0);
        self.barra(self.r.h - 60.0, false);
        let mut x = 63.0;
        for &(b, nome) in itens {
            self.glifo(b, x, cy);
            let tw = self.diz(T20, x + 36.0, cy, nome, BRANCO);
            self.list.alvo((x - 6.0) * s, (cy - 24.0) * s, (tw + 48.0) * s, 48.0 * s, Gesto::Botao(b));
            x += 36.0 + tw + 46.0;
        }
    }
    /// A barra do alto: a hora, a carga do controle e o logotipo, que abre o guia.
    fn barra_de_cima(&mut self, vivo: bool) {
        let (rw, s) = (self.r.w, self.r.s);
        self.barra(0.0, true);
        self.logo(rw - 76.0, 16.0, 28.0);
        if vivo {
            self.list.alvo_agir((rw - 84.0) * s, 8.0 * s, 44.0 * s, 44.0 * s, |ui, _| {
                ui.console_previous = Screen::Console;
                ui.console.open(Page::Quick);
            }, 0);
        }
        let mut fim = rw - 104.0;
        if let Some(b) = self.ui.controle_bateria {
            let t = format!("{}%", b.porcento);
            let tw = self.mede(T16, &t);
            self.diz(T16, rw - 94.0 - tw, 30.0, &t, BRANCO);
            let px = rw - 94.0 - tw - 10.0 - 21.0;
            self.pilha(px, 30.0, b.porcento);
            fim = px - 20.0;
        }
        let hora = self.ui.console_clock.clone();
        let hw = self.mede(T18, &hora);
        self.diz(T18, fim - hw, 30.0, &hora, BRANCO);
    }
    /// O papel de parede, cobrindo a tela.
    fn papel(&mut self) {
        let (w, h) = (self.r.w * self.r.s, self.r.h * self.r.s);
        match folha(self.ui) {
            Some(p) => self.list.folha(0.0, 0.0, w, h, cobrir(p.fundo, 16.0 / 9.0, w / h.max(1.0)), 1.0),
            None => {
                self.list.rect(0.0, 0.0, w, h * 0.55, argb(0xff7fa61a), 0.0);
                self.list.rect(0.0, h * 0.55, w, h * 0.45, argb(0xffc4c4c4), 0.0);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.papel();
        corpo_do_inicio(t, lib, true);
    });
}

/// O carrossel e as barras. `vivo`: o Início é a tela da frente (no guia, ele fica por baixo).
fn corpo_do_inicio(t: &mut Tela, lib: &Library, vivo: bool) {
    let ui = t.ui;
    let s = t.r.s;
    let oy = (t.r.h - 1080.0) * 0.5;
    t.barra_de_cima(vivo);

    /* ---------------- os filtros ---------------- */
    let (f, nf) = (ui.x360.filtro.min(filtros(ui) - 1), filtros(ui));
    if f > 0 {
        let nome = nome_do_filtro(ui, f - 1);
        let cy = 285.0 + oy + t.alto(G24) * 0.5;
        let tw = t.diz_com_sombra(G24, 40.0, cy, nome, VIZINHO, 1.0, 0.5, 2.0);
        if vivo { t.list.alvo_agir(40.0 * s, (cy - 16.0) * s, tw * s, 32.0 * s, |ui, _| trocar_filtro(ui, -1), 0); }
    }
    let cy = 321.0 + oy + t.alto(GS32) * 0.5;
    let ponto = t.mede(GB32, "• ");
    t.diz_com_sombra(GB32, 40.0, cy, "• ", SELECAO, 1.0, 0.7, 3.0);
    t.diz_com_sombra(GS32, 40.0 + ponto, cy, nome_do_filtro(ui, f), BRANCO, 1.0, 0.7, 3.0);
    if f + 1 < nf {
        let nome = nome_do_filtro(ui, f + 1);
        let cy = 367.6 + oy + t.alto(G24) * 0.5;
        let tw = t.diz_com_sombra(G24, 40.0, cy, nome, VIZINHO, 1.0, 0.5, 2.0);
        if vivo { t.list.alvo_agir(40.0 * s, (cy - 16.0) * s, tw * s, 32.0 * s, |ui, _| trocar_filtro(ui, 1), 0); }
    }

    /* ---------------- os cartões, do fundo para a frente ---------------- */
    let total = quantos(ui, f);
    let sel = ui.x360.sel.min(total.saturating_sub(1));
    for k in (0..CX.len()).rev() {
        let i = sel + k;
        if i >= total { continue; }
        let (x, y, w, h, e) = cartao(k, oy);
        let at = t.list.mark();
        t.sombra(x, y, w, h, 12.0 * e, 3.0, 0.4, 10.0);
        match jogo_em(ui, f, i) {
            None => ladrilho(t, MENU[i], x, y, w, h, e),
            Some(g) => capa_do_jogo(t, lib, g, x, y, w, h, e),
        }
        if k == 0 {
            t.brilho(x, y, w, h, 12.0, BRILHO, 0.5, 10.0);
            t.list.bordered(x * s, y * s, w * s, h * s, NADA, SELECAO, 2.0 * s, 12.0 * s);
        }
        // O último some um pouco (`Opacity="0.9"`).
        if k == CX.len() - 1 { t.list.shift_fade(at, 0.0, 0.0, 0.9); }
        if vivo {
            if k == 0 { t.list.alvo_foco(x * s, y * s, w * s, h * s, true, ir_para, i); } else { t.list.alvo_clique(x * s, y * s, w * s, h * s, false, ir_para, i); }
        }
    }

    /* ---------------- o nome e a conta ---------------- */
    if total > 0 {
        let titulo = match jogo_em(ui, f, sel) {
            Some(g) if (g as usize) < lib.len() => lib.title(g as usize).to_string(),
            Some(_) => String::new(),
            None => MENU[sel.min(MENU.len() - 1)].2.to_string(),
        };
        let (lh, ch) = (t.alto(GB24), t.alto(G22));
        let conta_topo = 740.0 + oy - ch;
        let linhas = t.quebra(GB24, &titulo, 600.0, 4);
        let base = conta_topo - 8.0;
        for (n, l) in linhas.iter().enumerate() {
            let cy = base - (linhas.len() - n) as f32 * lh + lh * 0.5;
            t.diz_com_sombra(GB24, 40.0, cy, l, BRANCO, 2.0, 0.8, 4.0);
        }
        t.diz_com_sombra(G22, 40.0, conta_topo + ch * 0.5, &format!("{} de {}", sel + 1, total), CONTA, 1.0, 0.5, 2.0);
    }

    /* ---------------- a barra de baixo ---------------- */
    let dicas: Vec<(Button, &str)> = match jogo_em(ui, f, sel).map(|g| g as usize).filter(|&g| g < lib.len()) {
        None => vec![(Button::Accept, "Selecionar")],
        Some(g) => {
            let x = if ui.home_running as usize == g && !ui.running_name.is_empty() { "Retomar" } else if lib.instalado(g) { "Jogar" } else { "Instalar" };
            vec![(Button::Accept, "Detalhes"), (Button::Alternate, x), (Button::Menu, "Opções do jogo")]
        }
    };
    if vivo { t.dicas_da_barra(&dicas); } else { t.barra(t.r.h - 60.0, false); }
}

/// Um cartão do filtro Menu: o degradê verde, o emoji no meio e o nome no pé.
#[allow(clippy::too_many_arguments)]
fn ladrilho(t: &mut Tela, (_, g, nome): (Atalho, char, &str), x: f32, y: f32, w: f32, h: f32, e: f32) {
    t.faixa(folha(t.ui).map(|p| p.faixa_menu), x, y, w, h, 12.0 * e, argb(0xff689f38));
    let k = E64 + fonte_do_icone(g);
    let gs = g.to_string();
    let gw = t.mede(k, &gs) * e;
    t.diz_em(k, x + (w - gw) * 0.5, y + (h - 30.0 * e) * 0.5, &gs, e, ICONE);
    // `TextWrapping="Wrap"` com 10 dos lados e 8 embaixo, crescendo para cima.
    let linhas = t.quebra(GS14, nome, (w - 20.0 * e) / e, 3);
    let lh = t.alto(GS14) * e;
    let base = y + h - 8.0 * e;
    for (n, l) in linhas.iter().enumerate() {
        let cy = base - (linhas.len() - n) as f32 * lh + lh * 0.5;
        t.diz_em(GS14, x + 10.0 * e, cy, l, e, BRANCO);
    }
}

/// Um cartão de jogo: o cinza do tema, a arte de fundo do jogo (o cartão de `cartao_360.rs`,
/// que já traz a faixa) e o nome. Enquanto a arte não chega, a capa.
#[allow(clippy::too_many_arguments)]
fn capa_do_jogo(t: &mut Tela, lib: &Library, g: u32, x: f32, y: f32, w: f32, h: f32, e: f32) {
    let s = t.r.s;
    t.ret(x, y, w, h, 12.0 * e, CARTAO);
    let i = g as usize;
    if i >= lib.len() { return; }
    let fh = FAIXA_H * e;
    match t.ui.ps5_capas.get(&g).copied().filter(|&f| f >= 0) {
        Some(f) => t.list.cover_fill_em(x * s, y * s, w * s, h * s, f as u32, 12.0 * e * s, 0.5),
        None => {
            if lib.cover[i] >= 0 { t.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, 12.0 * e * s, 0.3); }
            // A faixa: reta em cima, com o canto do cartão embaixo.
            t.ret(x, y + h - fh, w, fh - 12.0 * e, 0.0, FAIXA);
            t.ret(x, y + h - 24.0 * e, w, 24.0 * e, 12.0 * e, FAIXA);
        }
    }
    let nome = t.corta(GS13, lib.title(i), (w - 16.0 * e) / e);
    t.diz_em(GS13, x + 8.0 * e, y + h - fh * 0.5, &nome, e, BRANCO);
}

/* ------------------------------------------------------------------ */
/* O guia                                                             */
/* ------------------------------------------------------------------ */

fn jogando(ui: &UiState) -> bool {
    !ui.running_name.is_empty()
}

fn itens(ui: &UiState) -> Vec<Item> {
    use Item::*;
    let mut v = Vec::new();
    if jogando(ui) {
        v.extend([Retomar, Conquistas]);
        if ui.overlay_jogo { v.push(Overlay); }
        v.extend([Capturar, Gravar, Fechar]);
    }
    v.extend([Inicio, Biblioteca, Catalogo, Downloads, Amigos, Perfil, Volume, Mudo, EasyFps, Ventoinhas, Ajustes, Energia]);
    v
}

/// O item responde agora? (O mesmo critério do menu rápido.)
fn pode(ui: &UiState, item: Item) -> bool {
    match item {
        Item::Retomar | Item::Fechar => jogando(ui),
        Item::Capturar | Item::Gravar => jogando(ui) && !ui.capture.busy,
        Item::Volume | Item::Mudo => ui.audio.available,
        Item::Overlay => jogando(ui) && ui.overlay_jogo,
        Item::Conquistas => jogando(ui) && matches!(ui.conquistas_estado, Some(Ok(()))),
        _ => true,
    }
}

fn rotulo(ui: &UiState, item: Item) -> (char, String) {
    let (g, nome): (char, String) = match item {
        Item::Retomar => (icon::PLAY, format!("Voltar a {}", ui.running_name)),
        Item::Conquistas => (icon::STAR, "Conquistas".into()),
        Item::Overlay => (icon::MONITOR, "Overlay do jogo".into()),
        Item::Capturar => (icon::CAMERA, "Capturar imagem".into()),
        Item::Gravar => if ui.capture.recording { (icon::STOP, "Parar a gravação".into()) } else { (icon::VIDEO, "Gravar vídeo".into()) },
        Item::Fechar => (icon::CLOSE, "Fechar o jogo".into()),
        Item::Inicio => (icon::HOME, "Início".into()),
        Item::Biblioteca => (icon::LIBRARY, "Biblioteca".into()),
        Item::Catalogo => (icon::SHOP, "Catálogo".into()),
        Item::Downloads => (icon::DOWNLOAD, match ui.downloads_ativos { 0 => "Downloads".into(), n => format!("Downloads ({n})") }),
        Item::Amigos => (icon::PEOPLE, "Amigos e chat".into()),
        Item::Perfil => (icon::ACCOUNT, "Meu perfil".into()),
        Item::Volume => (icon::VOLUME, if ui.audio.muted { "Volume: mudo".into() } else { format!("Volume: {}%", ui.audio.percent.min(100)) }),
        Item::Mudo => if ui.audio.muted { (icon::VOLUME, "Reativar o som".into()) } else { (icon::MUTE, "Silenciar".into()) },
        Item::EasyFps => (icon::SPEED, if ui.easyfps_on { "EasyFPS (ligado)".into() } else { "EasyFPS".into() }),
        Item::Ventoinhas => (icon::COOL, "Ventoinhas".into()),
        Item::Ajustes => (icon::SETTINGS, "Configurações".into()),
        Item::Energia => (icon::POWER, "Energia".into()),
    };
    (g, nome)
}

/// Um passo do controle no guia.
pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    if i.back { return if aberto { Action::Resume } else { Action::Previous }; }
    let lista = itens(ui);
    let pula = 5 * (i.tab_next as usize + i.filter_next as usize);
    let volta = 5 * (i.tab_prev as usize + i.filter_prev as usize);
    let sel = ui.x360.guia.min(lista.len() - 1);
    let sel = (sel + i.down as usize + pula).min(lista.len() - 1).saturating_sub(i.up as usize + volta);
    ui.x360.guia = sel;
    let item = lista[sel];
    if item == Item::Volume {
        let delta = (i.right.min(20) as i32 - i.left.min(20) as i32) * 5;
        if delta != 0 { return Action::Volume(delta.clamp(-100, 100) as i8); }
    }
    if !i.accept || !pode(ui, item) { return Action::None; }
    let c = &mut ui.console;
    match item {
        Item::Retomar => return Action::Resume,
        Item::Conquistas => { c.open(Page::Achievements); return Action::Achievements; }
        Item::Overlay => return Action::Overlay,
        Item::Capturar => return Action::Screenshot,
        Item::Gravar => return Action::Record,
        Item::Fechar => c.open(Page::Confirm(PowerAction::CloseGame)),
        Item::Inicio => c.open(Page::Home),
        Item::Biblioteca => return Action::Library,
        Item::Catalogo => return Action::Catalogue,
        Item::Downloads => return Action::Downloads,
        Item::Amigos => return Action::Friends,
        Item::Perfil => return Action::Profile,
        Item::Volume | Item::Mudo => return Action::Mute,
        Item::EasyFps => c.open(Page::Performance),
        Item::Ventoinhas => c.open(Page::Fans),
        Item::Ajustes => return Action::Settings,
        Item::Energia => { c.open(Page::Power); c.energia_do_inicio = false; }
    }
    Action::None
}

/// O guia já no volume (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    let k = itens(ui).iter().position(|&i| i == Item::Volume).unwrap_or(0);
    (ui.x360.guia, ui.x360.no_guia) = (k, true);
}

/// O guia (`MainMenu.xaml`), por cima do Início escurecido.
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.papel();
        if !jogando(ui) { corpo_do_inicio(t, lib, false); }
        // `OverlayColor`: o véu de todo menu que abre por cima.
        t.ret(0.0, 0.0, t.r.w, t.r.h, 0.0, VEU);
        layout::alvos_cobrir();
        painel_do_guia(t);
    });
}

fn painel_do_guia(t: &mut Tela) {
    let ui = t.ui;
    let s = t.r.s;
    let lista = itens(ui);
    let sel = ui.x360.guia.min(lista.len() - 1);
    let rotulos: Vec<(char, String)> = lista.iter().map(|&i| rotulo(ui, i)).collect();
    // O botão: 8 de folga em cima e embaixo e a borda de 2; 4 de margem entre um e outro.
    let bh = t.alto(T22) + 16.0 + 4.0;
    let passo = bh + 8.0;
    let cabeca = 15.0 + 40.0 + 20.0;
    let texto = rotulos.iter().map(|(_, n)| t.mede(T22, n)).fold(0.0, f32::max);
    let largura = (texto + 2.0 + 15.0 + 25.0 + 10.0 + 15.0 + 2.0 + 2.0 * (2.0 + 10.0 + 10.0)).max(350.0);
    let conteudo = lista.len() as f32 * passo;
    let ph = (2.0 * (2.0 + 10.0) + cabeca + conteudo).min(700.0);
    let (px, py) = (40.0, (t.r.h - ph) * 0.5);
    t.faixa(folha(ui).map(|p| p.faixa_guia), px, py, largura, ph, 8.0, argb(0xee1f1f1f));
    t.list.bordered(px * s, py * s, largura * s, ph * s, NADA, VERDE, 2.0 * s, 8.0 * s);
    let (hx, hy) = (px + 12.0 + 15.0, py + 12.0 + 15.0);
    t.logo(hx, hy, 40.0);
    t.diz(TB28, hx + 40.0 + 15.0, hy + 20.0, "Guia", VERDE);

    // Os botões, rolando dentro do painel para o foco ficar à vista.
    let topo = py + 12.0 + cabeca;
    let area = ph - (topo - py) - 12.0;
    let mut o = ui.x360.rolagem.get();
    let (a, b) = (sel as f32 * passo, (sel + 1) as f32 * passo);
    if a < o { o = a; }
    if b > o + area { o = b - area; }
    o = o.clamp(0.0, (conteudo - area).max(0.0));
    ui.x360.rolagem.set(o);
    t.list.set_clip_band(topo * s, (topo + area) * s);
    t.list.set_clip_feather(1.0, 1.0);
    t.list.recorte(true);
    let (bx, bw) = (px + 22.0, largura - 44.0);
    for (n, (&item, (g, nome))) in lista.iter().zip(&rotulos).enumerate() {
        let by = topo + n as f32 * passo - o + 4.0;
        if by + bh < topo || by > topo + area { continue; }
        let foco = n == sel;
        t.botao(bx, by, bw, bh, foco);
        let cor = if pode(ui, item) { BRANCO } else { alpha(BRANCO, 0.5) };
        let cy = by + bh * 0.5;
        t.simbolo(*g, bx + 2.0 + 15.0 + 12.5, cy, 24.0, cor);
        t.diz_ate(T22, bx + 2.0 + 15.0 + 25.0 + 10.0, cy, nome, bw - 69.0, cor);
        t.list.alvo_foco(bx * s, by * s, bw * s, bh * s, foco, |ui, i| ui.x360.guia = i, n);
    }
    t.list.recorte(false);

    // Os recados (o som ocupado, a captura salva), ao lado do painel.
    let mut y = py + 30.0;
    for (linha, cor) in [(ui.audio.message.as_str(), argb(0xffffd34d)), (ui.console.message.as_str(), argb(0xffffd34d)), (ui.capture.message.as_str(), BRANCO)] {
        if linha.is_empty() { continue; }
        t.diz_ate(T20, px + largura + 40.0, y, linha, t.r.w - px - largura - 80.0, cor);
        y += 32.0;
    }
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                   */
/* ------------------------------------------------------------------ */

fn opcoes(acoes: &[DetailAction]) -> Vec<Opcao> {
    (0..acoes.len()).map(Opcao::Acao).chain([Opcao::Conquistas]).collect()
}

/// O menu "Opções do jogo" está aberto: o B o fecha primeiro.
pub fn opcoes_abertas(ui: &UiState) -> bool {
    ui.x360.opcoes
}

/// Fecha o menu. Devolve se ele veio do Start no Início: aí o B volta direto ao carrossel.
pub fn fechar_opcoes(ui: &mut UiState) -> bool {
    let e = &mut ui.x360;
    e.opcoes = false;
    ui.apagar_armado = false;
    std::mem::take(&mut e.opcoes_do_inicio)
}

/// A página do jogo acabou de abrir pelo Início: do botão principal, com o menu aberto se o
/// Start pediu. `abriu`: o jogo foi achado e a página está na tela.
pub fn abriu_a_ficha(ui: &mut UiState, abriu: bool) {
    let e = &mut ui.x360;
    let pediu = std::mem::take(&mut e.pede_opcoes) && abriu;
    (e.botao, e.descricao, e.opcao, e.opcoes, e.opcoes_do_inicio) = (0, 0, 0, pediu, pediu);
}

/// O direcional e o A na página do jogo. Devolve `true` quando resolveu aqui; `false` quando o
/// A vale a ação `ui.detail_action` dos botões, que o laço executa como sempre.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool) -> bool {
    let acoes = DetailAction::visible_com(ui.detail_ajustavel, ui.detail_apagavel, ui.detail_atualizacao.is_some());
    if ui.x360.opcoes {
        let itens = opcoes(&acoes);
        let antes = ui.x360.opcao.min(itens.len() - 1);
        let o = (antes + baixo as usize).min(itens.len() - 1).saturating_sub(cima as usize);
        if o != antes { ui.apagar_armado = false; }
        ui.x360.opcao = o;
        if !aceitar { return true; }
        return match itens[o] {
            Opcao::Conquistas => {
                fechar_opcoes(ui);
                ui.detail_tab = 1;
                ui.achievement_row = 0;
                true
            }
            Opcao::Acao(k) => {
                ui.detail_action = k;
                // Apagar pede o segundo A com o menu aberto; o resto fecha o menu e vai.
                if !(acoes[k] == DetailAction::Delete && !ui.apagar_armado) {
                    let e = &mut ui.x360;
                    (e.opcoes, e.opcoes_do_inicio) = (false, false);
                }
                false
            }
        };
    }
    if esquerda > 0 { ui.x360.botao = 0; }
    if direita > 0 { ui.x360.botao = 1; }
    let fim = ui.x360.descricao_fim.get();
    ui.x360.descricao = (ui.x360.descricao + baixo as usize).min(fim).saturating_sub(cima as usize);
    if !aceitar { return true; }
    if ui.x360.botao == 1 {
        let e = &mut ui.x360;
        (e.opcoes, e.opcao, e.opcoes_do_inicio) = (true, 0, false);
        return true;
    }
    ui.detail_action = 0;
    false
}

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let pagina = list.mark();
    let r = regua(w, h);
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        fundo_da_ficha(t, w, h);
        let at = t.list.mark();
        pagina_do_jogo(t, lib, jogo, aba < 0.5);
        if aba > 0.0 { t.list.shift_fade(at, 0.0, 0.0, 1.0 - aba); }
    });
    if aba > 0.0 {
        let at = list.mark();
        list.cores_exatas(|list| {
            let t = &mut Tela { list, atlas, fonts, ui, r };
            t.ret(0.0, 0.0, r.w, r.h, 0.0, alpha(ESCURO, 0.9));
            t.diz_ate(TB38, 80.0, 110.0, lib.title(jogo), r.w - 160.0, BRANCO);
            t.diz(T22, 80.0, 165.0, "Conquistas", VERDE);
        });
        let le = lib.source[jogo] != Source::Catalogue || ui.retro == crate::conquistas_retro::Estado::Pronto;
        layout::detail_achievements(list, theme, atlas, fonts, ui, le, 80.0 * r.s, 215.0 * r.s, (r.w - 160.0) * r.s, (r.h - 215.0 - 90.0) * r.s, glass::BRASA, w / 1600.0);
        list.cores_exatas(|list| Tela { list, atlas, fonts, ui, r }.dicas_da_barra(&[(Button::Back, "Voltar"), (Button::Dpad, "Rolar")]));
        list.shift_fade(at, (1.0 - aba) * 60.0 * r.s, 0.0, aba);
    } else if ui.x360.opcoes {
        list.cores_exatas(|list| opcoes_do_jogo(&mut Tela { list, atlas, fonts, ui, r }, lib, jogo));
    }
    layout::folhas_da_ficha(list, atlas, fonts, lib, jogo, ui, w, h, pagina);
}

/// O fundo da página: o degradê verde do tema, a arte do jogo por cima, e o escuro que sobe
/// da metade de baixo (`GameDetailsBackgroundBrush`).
fn fundo_da_ficha(t: &mut Tela, w: f32, h: f32) {
    let (ui, s) = (t.ui, t.r.s);
    match folha(ui) {
        Some(p) => t.list.folha(0.0, 0.0, w, h, p.verde, 1.0),
        None => t.list.rect(0.0, 0.0, w, h, argb(0xff558b2f), 0.0),
    }
    let v = ui.motion.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if v > 0.001 { t.list.arte_cheia(0.0, 0.0, w, h, v); }
    let linha = t.r.h * 3.0 / 7.0;
    let sobe = (t.r.h - linha) * 0.32;
    t.list.shade(0.0, linha * s, w, sobe * s, alpha(ESCURO, 0.933), 0.0);
    t.ret(0.0, linha + sobe, t.r.w, t.r.h - linha - sobe, 0.0, alpha(ESCURO, 0.933));
}

fn tempo(minutos: u32) -> String {
    match minutos {
        0 => "Não jogado".into(),
        m if m < 60 => format!("{m} min"),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

fn pagina_do_jogo(t: &mut Tela, lib: &Library, jogo: usize, vivo: bool) {
    let ui = t.ui;
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    let info = ui.detail_info.as_ref();
    let linha = rh * 3.0 / 7.0;
    // As colunas `*`, `350`, `6*` e `*`.
    let estrela = ((rw - 350.0) / 8.0).max(0.0);
    let c1 = estrela + 350.0;

    /* ---------------- a capa, na moldura verde ---------------- */
    let (cx, cy) = (c1 - 14.0 - 322.0, linha + 14.0);
    t.brilho(cx, cy, 322.0, 479.0, 6.0, VERDE, 0.8, 20.0);
    t.list.bordered(cx * s, cy * s, 322.0 * s, 479.0 * s, ESCURO, VERDE, 4.0 * s, 6.0 * s);
    let (ix, iy) = (cx + 4.0, cy + 4.0);
    if lib.cover[jogo] >= 0 {
        t.list.cover_fill_em(ix * s, iy * s, 314.0 * s, 471.0 * s, lib.cover[jogo] as u32, 0.0, 0.5);
    } else {
        let f = t.letra(GB24);
        crate::library_screen::capa_sem_arte(t.list, f, lib.title(jogo), ix * s, iy * s, 314.0 * s, 471.0 * s, 0.0, s);
    }

    /* ---------------- o nome e os números ---------------- */
    let x = c1 + 20.0;
    let largura = (6.0 * estrela - 40.0).max(400.0);
    let mut y = linha + 20.0;
    let nh = t.alto(TB38);
    t.sombra_de(TB38, x, y + nh * 0.5, lib.title(jogo), 2.0, 1.0, 5.0);
    t.diz_ate(TB38, x, y + nh * 0.5, lib.title(jogo), largura, BRANCO);
    y += nh + 20.0;
    let vez = ui.play_history.get(lib.target(jogo)).map(|p| p.label.clone()).unwrap_or_else(|| "Nunca".into());
    let lancamento = info.map(|i| if i.release.is_empty() { i.year.clone() } else { i.release.clone() }).unwrap_or_default();
    let plataforma = if lib.plataforma[jogo].is_empty() { "PC (Windows)".to_string() } else { lib.plataforma[jogo].to_string() };
    let (th, vh) = (t.alto(TB22), t.alto(T22));
    let mut sx = x;
    for (titulo, valor) in [("Tempo de jogo", tempo(lib.minutes[jogo])), ("Última atividade", vez), ("Data de lançamento", lancamento), ("Plataforma", plataforma)] {
        let a = t.diz(TB22, sx, y + th * 0.5, titulo, BRANCO);
        let b = t.diz(T22, sx, y + th + 10.0 + vh * 0.5, &valor, BRANCO);
        sx += a.max(b) + 50.0;
    }
    y += th + 10.0 + vh + 20.0;

    /* ---------------- os dois botões ---------------- */
    let a = layout::acoes_ficha(lib, jogo, ui);
    let bh = t.alto(T22) + 16.0 + 6.0;
    let rotulos = [a.rotulo.to_string(), "Opções do jogo".to_string()];
    let mut bx = x + 2.0;
    let by = y + 2.0;
    for (n, nome) in rotulos.iter().enumerate() {
        let bw = (t.mede(T22, nome) + 30.0 + 6.0).max(220.0);
        let foco = vivo && !ui.x360.opcoes && ui.x360.botao == n;
        if foco {
            t.list.bordered(bx * s, by * s, bw * s, bh * s, argb(0x44ffffff), VERDE, 3.0 * s, 4.0 * s);
        } else {
            let (borda, grossa) = if n == 0 { (VERDE, 3.0) } else { (CONTROLE, 2.0) };
            t.list.bordered(bx * s, by * s, bw * s, bh * s, argb(0x44000000), borda, grossa * s, 4.0 * s);
        }
        let tw = t.mede(T22, nome);
        t.diz(T22, bx + (bw - tw) * 0.5, by + bh * 0.5, nome, BRANCO);
        if n == 0 {
            if let Some(f) = a.fracao {
                t.ret(bx + 6.0, by + bh - 9.0, bw - 12.0, 4.0, 2.0, argb(0x80000000));
                t.ret(bx + 6.0, by + bh - 9.0, ((bw - 12.0) * f.clamp(0.0, 1.0)).max(4.0), 4.0, 2.0, VERDE);
            }
        }
        if vivo && !ui.x360.opcoes {
            t.list.alvo_foco(bx * s, by * s, bw * s, bh * s, foco, |ui, i| ui.x360.botao = i, n);
        }
        bx += bw + 2.0 + 10.0 + 2.0;
    }
    // O que o botão principal não diz (o download, o preço): ao lado dos botões.
    let instalado = lib.source[jogo] != Source::Catalogue;
    let preco = crate::precos::valendo(&ui.precos, lib.appid[jogo]).filter(|p| !instalado && !p.agora.is_empty());
    let mut lx = bx + 10.0;
    if let Some(p) = preco {
        lx += t.diz(TB22, lx, by + bh * 0.5, &p.agora, BRANCO) + 12.0;
        if !p.desconto.is_empty() { lx += t.diz(TB22, lx, by + bh * 0.5, &p.desconto, VERDE) + 12.0; }
    }
    if !a.legenda.is_empty() { t.diz_ate(T16, lx, by + bh * 0.5, &a.legenda, (x + largura - lx).max(0.0), argb(0xffcccccc)); }
    y = by + bh + 2.0 + 20.0;

    /* ---------------- a descrição, rolando ---------------- */
    let texto = info.map_or("", |i| i.description.as_str());
    let lh = t.alto(G16);
    let cabem = (((rh - 20.0) - y) / lh).floor().max(1.0) as usize;
    let linhas = t.quebra(G16, texto, largura, 400);
    ui.x360.descricao_fim.set(linhas.len().saturating_sub(cabem));
    let de = ui.x360.descricao.min(linhas.len().saturating_sub(cabem));
    for (n, l) in linhas.iter().skip(de).take(cabem).enumerate() {
        t.diz(G16, x, y + lh * (n as f32 + 0.5), l, BRANCO);
    }
}

/// O menu "Opções do jogo" (`GameMenu.xaml`): 400 de largura no meio da tela, o nome em cima.
fn opcoes_do_jogo(t: &mut Tela, lib: &Library, jogo: usize) {
    let ui = t.ui;
    let s = t.r.s;
    t.ret(0.0, 0.0, t.r.w, t.r.h, 0.0, VEU);
    layout::alvos_cobrir();
    let acoes = DetailAction::visible_com(ui.detail_ajustavel, ui.detail_apagavel, ui.detail_atualizacao.is_some());
    let itens = opcoes(&acoes);
    let sel = ui.x360.opcao.min(itens.len() - 1);
    let a = layout::acoes_ficha(lib, jogo, ui);
    let rotulos: Vec<(char, String)> = itens.iter().map(|o| match *o {
        Opcao::Conquistas => (icon::STAR, "Conquistas".to_string()),
        Opcao::Acao(0) => (a.glifo, a.rotulo.to_string()),
        Opcao::Acao(k) => match acoes[k] {
            DetailAction::Favorite if lib.favorite[jogo] => (icon::HEART_FILL, "Remover dos favoritos".into()),
            DetailAction::Favorite => (icon::HEART, "Adicionar aos favoritos".into()),
            DetailAction::Atualizar => (icon::DOWNLOAD, "Atualizar".into()),
            DetailAction::Delete if ui.apagar_armado => (icon::CLOSE, "Aperte de novo para apagar".into()),
            DetailAction::Delete => (icon::CLOSE, "Apagar o jogo".into()),
            DetailAction::Ajustes => (icon::SETTINGS, "Ajustes do jogo".into()),
            _ => (icon::CHEVRON, String::new()),
        },
    }).collect();
    let w = 400.0;
    // O nome: Titillium Light 22, 15 de folga, quebrando, num fundo #AA000000.
    let nomes = t.quebra(T22, lib.title(jogo), w - 30.0, 3);
    let lh = t.alto(T22);
    let cab = nomes.len() as f32 * lh + 30.0;
    let bh = lh + 16.0 + 4.0;
    let ph = cab + itens.len() as f32 * (bh + 10.0) + 5.0;
    let (px, py) = ((t.r.w - w) * 0.5, (t.r.h - ph) * 0.5);
    t.faixa(folha(ui).map(|p| p.faixa_opcoes), px, py, w, ph, 3.0, argb(0xff222222));
    t.ret(px, py, w, cab, 3.0, argb(0xaa000000));
    for (n, l) in nomes.iter().enumerate() {
        t.diz(T22, px + 15.0, py + 15.0 + lh * (n as f32 + 0.5), l, BRANCO);
    }
    for (n, (g, nome)) in rotulos.iter().enumerate() {
        let (bx, by) = (px + 5.0, py + cab + 5.0 + n as f32 * (bh + 10.0));
        let foco = n == sel;
        t.botao(bx, by, w - 10.0, bh, foco);
        let cy = by + bh * 0.5;
        t.simbolo(*g, bx + 2.0 + 15.0 + 12.5, cy, 24.0, BRANCO);
        t.diz_ate(T22, bx + 2.0 + 15.0 + 25.0 + 10.0, cy, nome, w - 10.0 - 69.0, BRANCO);
        t.list.alvo_foco(bx * s, by * s, (w - 10.0) * s, bh * s, foco, |ui, i| ui.x360.opcao = i, n);
    }
}

/* ------------------------------------------------------------------ */
/* As imagens calculadas (ver `ps5ish_folha.rs`)                      */
/* ------------------------------------------------------------------ */

fn liso(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mistura3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Onde o chão branco começa, na altura (fração), em `u`.
fn borda_do_chao(u: f32) -> f32 {
    0.544 + 0.028 * ((u - 0.5) / 0.5).powi(2)
}

/// O céu verde: escuro no alto, claro embaixo, o brilho amarelo no meio e o canto de cima à
/// direita puxando para o cinza.
fn ceu(u: f32, v: f32) -> [f32; 3] {
    const PALETA: [(f32, [f32; 3]); 5] = [
        (0.0, [44.0, 64.0, 3.0]),
        (0.35, [108.0, 144.0, 2.0]),
        (0.62, [160.0, 192.0, 0.0]),
        (0.85, [205.0, 218.0, 2.0]),
        (1.0, [232.0, 230.0, 40.0]),
    ];
    let brilho = (-((u - 0.55) / 0.36).powi(2) - ((v - 0.47) / 0.45).powi(2)).exp();
    let p = (0.38 * liso(v / 0.5) + 0.62 * brilho).clamp(0.0, 1.0);
    let k = PALETA.iter().rposition(|(a, _)| *a <= p).unwrap_or(0).min(PALETA.len() - 2);
    let ((a, ca), (b, cb)) = (PALETA[k], PALETA[k + 1]);
    let cor = mistura3(ca, cb, ((p - a) / (b - a)).clamp(0.0, 1.0));
    let cinza = liso((u - 0.72) / 0.28) * liso((0.42 - v) / 0.42);
    mistura3(cor, [78.0, 80.0, 60.0], cinza * 0.75)
}

/// O chão: cinza claro, com a faixa branca que brilha à esquerda.
fn chao(u: f32, v: f32, borda: f32) -> f32 {
    let fundo = 205.0 - 30.0 * u;
    let base = 165.0 + (fundo - 165.0) * liso((v - 0.6) / 0.4);
    let faixa = (15.0 + 80.0 * (-((u - 0.25) / 0.32).powi(2)).exp()) * (-((v - 0.80) / 0.075).powi(2)).exp();
    let perto = 12.0 * (-((u - 0.5) / 0.3).powi(2)).exp() * (1.0 - liso((v - borda) / 0.15));
    (base + faixa + perto).min(255.0)
}

/// Uma bolha do céu: o centro (u, v), o raio (na altura), quantos anéis (0: um disco) e a força.
struct Bolha { u: f32, v: f32, raio: f32, aneis: u8, forca: f32 }

/// A espessura de um anel, na altura.
const TRACO: f32 = 0.0022;

impl Bolha {
    /// Até onde a bolha pinta, do centro, numa tela de `hf` linhas.
    fn alcance(&self, hf: f32) -> f32 {
        if self.aneis == 0 { self.raio + 1.5 / hf } else { self.raio * (1.0 + 0.65 * (self.aneis - 1) as f32) + TRACO + 1.0 / hf }
    }
}

fn bolhas() -> Vec<Bolha> {
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let mut sorte = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as f32 / (1u64 << 53) as f32 };
    let mut v = Vec::new();
    // Discos claros e macios, espalhados.
    for _ in 0..24 {
        v.push(Bolha { u: sorte(), v: 0.04 + 0.48 * sorte(), raio: 0.008 + 0.024 * sorte(), aneis: 0, forca: 0.10 + 0.16 * sorte() });
    }
    // Os anéis concêntricos, mais à direita, alguns à esquerda.
    for n in 0..11 {
        let u = if n % 3 == 0 { 0.03 + 0.22 * sorte() } else { 0.68 + 0.32 * sorte() };
        v.push(Bolha { u, v: 0.20 + 0.36 * sorte(), raio: 0.012 + 0.03 * sorte(), aneis: 2 + (sorte() * 2.5) as u8, forca: 0.16 + 0.12 * sorte() });
    }
    // Os pontinhos da direita.
    for _ in 0..26 {
        v.push(Bolha { u: 0.74 + 0.26 * sorte(), v: 0.28 + 0.30 * sorte(), raio: 0.0025 + 0.004 * sorte(), aneis: 0, forca: 0.22 + 0.2 * sorte() });
    }
    v
}

/// O fundo sem o pacote: o céu verde da NXE com as bolhas, o chão branco curvo embaixo. Uma
/// conta, e não o papel de parede da Microsoft. BGRA opaco de `w`×`h`.
pub fn fundo_nxe(w: usize, h: usize) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    let (wf, hf) = (w as f32, h as f32);
    let todas = bolhas();
    for y in 0..h {
        let v = (y as f32 + 0.5) / hf;
        // Só as bolhas que passam por esta linha.
        let perto: Vec<&Bolha> = todas.iter().filter(|b| (v - b.v).abs() <= b.alcance(hf)).collect();
        for x in 0..w {
            let u = (x as f32 + 0.5) / wf;
            let borda = borda_do_chao(u);
            let mut cor = ceu(u, v);
            for b in &perto {
                // A distância na altura: as bolhas são redondas em qualquer tela.
                let d = (((u - b.u) * wf / hf).powi(2) + (v - b.v).powi(2)).sqrt();
                let cobre = if b.aneis == 0 {
                    1.0 - liso((d - b.raio * 0.7) / (b.raio * 0.3 + 1.5 / hf))
                } else {
                    let mut c: f32 = 0.0;
                    for n in 0..b.aneis {
                        let r = b.raio * (1.0 + 0.65 * n as f32);
                        c = c.max(1.0 - ((d - r).abs() / (TRACO + 1.0 / hf)).min(1.0));
                    }
                    c
                };
                if cobre > 0.0 { cor = mistura3(cor, [235.0, 245.0, 160.0], cobre * b.forca); }
            }
            // O chão por cima, com a borda suave de um pixel.
            let no_chao = ((v - borda) * hf + 0.5).clamp(0.0, 1.0);
            if no_chao > 0.0 {
                let g = chao(u, v, borda);
                cor = mistura3(cor, [g, g, g], no_chao);
            }
            let o = (y * w + x) * 4;
            let grao = ((x * 13 + y * 7) % 16) as f32 / 16.0 - 0.5;
            for c in 0..3 { px[o + c] = (cor[2 - c] + grao).clamp(0.0, 255.0) as u8; }
            px[o + 3] = 255;
        }
    }
    px
}

/// O logotipo sem o pacote: uma esfera prateada. BGRA com o alfa multiplicado, `d`×`d`.
pub fn orbe(d: usize) -> Vec<u8> {
    let mut px = vec![0u8; d * d * 4];
    let r = d as f32 * 0.5;
    for y in 0..d {
        for x in 0..d {
            let (dx, dy) = ((x as f32 + 0.5 - r) / r, (y as f32 + 0.5 - r) / r);
            let dist = (dx * dx + dy * dy).sqrt();
            let a = ((1.0 - dist) * r + 0.5).clamp(0.0, 1.0);
            if a <= 0.0 { continue; }
            // Mais clara em cima à esquerda, escura na borda.
            let luz = (-((dx + 0.35).powi(2) + (dy + 0.4).powi(2)) / 0.35).exp();
            let g = (150.0 + 95.0 * luz - 60.0 * dist.powi(3)).clamp(0.0, 255.0);
            let o = (y * d + x) * 4;
            for c in 0..3 { px[o + c] = (g * a) as u8; }
            px[o + 3] = (255.0 * a) as u8;
        }
    }
    px
}

/// Um degradê de cima para baixo (`StartPoint="0,0" EndPoint="0,1"`), interpolado em sRGB como
/// o WPF, com o alfa multiplicado: BGRA de `w`×`alto`. `paradas`: (posição, #AARRGGBB).
pub fn degrade(w: usize, alto: usize, paradas: &[(f32, u32)]) -> Vec<u8> {
    let mut px = vec![0u8; w * alto * 4];
    for y in 0..alto {
        let t = (y as f32 + 0.5) / alto as f32;
        let c = parada(paradas, t);
        for x in 0..w {
            let o = (y * w + x) * 4;
            px[o..o + 4].copy_from_slice(&c);
        }
    }
    px
}

/// A cor em `t` de uma lista de paradas, BGRA com o alfa multiplicado.
fn parada(paradas: &[(f32, u32)], t: f32) -> [u8; 4] {
    let canais = |v: u32| [(v >> 24) as f32, ((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32];
    let k = paradas.iter().rposition(|(p, _)| *p <= t).unwrap_or(0);
    let (a, b) = (paradas[k], paradas[(k + 1).min(paradas.len() - 1)]);
    let f = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
    let (ca, cb) = (canais(a.1), canais(b.1));
    let m: Vec<f32> = (0..4).map(|i| ca[i] + (cb[i] - ca[i]) * f).collect();
    let al = m[0] / 255.0;
    [(m[3] * al).round() as u8, (m[2] * al).round() as u8, (m[1] * al).round() as u8, m[0].round() as u8]
}

/// O fundo da página do jogo (`MainBackgourndBrush`): o degradê na diagonal, BGRA de `w`×`h`.
pub fn verde_diagonal(w: usize, h: usize) -> Vec<u8> {
    const PARADAS: [(f32, u32); 4] = [(0.0, 0xff8bc34a), (0.3, 0xff689f38), (0.6, 0xff558b2f), (1.0, 0xff33691e)];
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            // `StartPoint="0,0" EndPoint="1,1"` no retângulo: a reta de 45° no espaço relativo.
            let t = ((x as f32 + 0.5) / w as f32 + (y as f32 + 0.5) / h as f32) * 0.5;
            let o = (y * w + x) * 4;
            px[o..o + 4].copy_from_slice(&parada(&PARADAS, t));
        }
    }
    px
}

/// As faixas da folha: o cartão do menu, o painel do guia e o menu do jogo.
pub const FAIXA_MENU: [(f32, u32); 3] = [(0.0, 0xff8bc34a), (0.5, 0xff689f38), (1.0, 0xff558b2f)];
pub const FAIXA_GUIA: [(f32, u32); 3] = [(0.0, 0xee1a1a1a), (0.5, 0xee252525), (1.0, 0xee1a1a1a)];
pub const FAIXA_OPCOES: [(f32, u32); 2] = [(0.0, 0xff2a2a2a), (1.0, 0xff1a1a1a)];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }

    fn ui(listas: &[(&'static str, usize)]) -> UiState {
        let mut ui = UiState { tema: Tema::Xbox360, ..Default::default() };
        ui.x360_listas = listas.iter().enumerate().map(|(k, &(n, q))| (n, (k as u32 * 100..k as u32 * 100 + q as u32).collect())).collect();
        ui.audio.available = true;
        chegar(&mut ui);
        ui
    }

    #[test]
    fn os_cartoes_tem_as_bordas_medidas_na_tela_do_tema() {
        // As bordas da direita dos cartões nas fotos do tema (readme1 e readme2).
        for (k, borda) in [(0, 440.0), (1, 719.0), (2, 938.0), (3, 1100.0), (4, 1223.0), (5, 1311.0), (8, 1432.0)] {
            let (x, y, w, h, _) = cartao(k, 0.0);
            assert!((x + w - borda).abs() < 1.5, "cartão {k}: {}", x + w);
            assert!(((y + h * 0.5) - 540.0).abs() < 0.01);
        }
        let (x, y, w, h, e) = cartao(0, 0.0);
        assert_eq!((x, y, w, h, e), (40.0, 427.5, 400.0, 225.0, 1.0));
        // Do fundo para a frente, cada um começa à direita do anterior.
        for k in 1..CX.len() { assert!(cartao(k, 0.0).0 > cartao(k - 1, 0.0).0); }
    }

    #[test]
    fn todo_icone_do_menu_esta_no_atlas() {
        for (_, g, nome) in MENU {
            assert!(ICONES.contains(&g), "{nome}: {g} fora de ICONES");
        }
        assert_eq!(fonte_do_icone('🗕'), 1);
        assert_eq!(fonte_do_icone('🔀'), 0);
        assert!(de_icones(EMOJI) && de_icones(SIMBOLO) && !de_icones(SEGOE));
    }

    #[test]
    fn as_listas_seguem_o_tema() {
        let mut lib = Library::default();
        for (nome, fonte, jogou, fav) in [("Bravo", Source::Steam, 30u64, false), ("Alfa", Source::Steam, 10, true), ("Charlie", Source::Catalogue, 0, false), ("Delta", Source::Xbox, 20, false)] {
            let k = lib.push(nome, fonte, jogou as u32, 0);
            lib.last_played[k] = jogou;
            lib.favorite[k] = fav;
        }
        let order = lib.sorted_by_title();
        let listas = montar_listas(&lib, &order);
        let nomes: Vec<&str> = listas.iter().map(|l| l.0).collect();
        assert_eq!(nomes[0], TODOS, "o Todos vem primeiro");
        let todos = &listas[0].1;
        assert_eq!(todos.iter().map(|&g| lib.title(g as usize)).collect::<Vec<_>>(), ["Alfa", "Bravo", "Delta"], "em ordem de nome, sem o catálogo");
        let recentes = &listas.iter().find(|l| l.0 == "Jogados recentemente").unwrap().1;
        assert_eq!(recentes.iter().map(|&g| lib.title(g as usize)).collect::<Vec<_>>(), ["Bravo", "Delta", "Alfa"], "do mais recente");
        assert!(listas.iter().all(|l| !l.1.is_empty()), "lista vazia não vira filtro");
        let mut ordenados = nomes[1..].to_vec();
        ordenados.sort_by_key(|n| n.to_lowercase());
        assert_eq!(nomes[1..], ordenados[..], "os outros em ordem de nome");
    }

    #[test]
    fn cima_e_baixo_trocam_de_filtro_e_voltam_ao_primeiro() {
        let mut u = ui(&[(TODOS, 30), ("Favoritos", 5)]);
        assert_eq!((u.x360.filtro, u.x360.sel), (0, 0));
        passo(&mut u, Input { right: 3, ..i() }, false, false);
        assert_eq!(u.x360.sel, 3);
        passo(&mut u, Input { up: 1, ..i() }, false, false);
        assert_eq!((u.x360.filtro, u.x360.sel), (0, 0), "na ponta o filtro fica, e o foco volta ao primeiro");
        passo(&mut u, Input { down: 1, ..i() }, false, false);
        assert_eq!(u.x360.nome, TODOS);
        passo(&mut u, Input { filter_next: true, ..i() }, false, false);
        assert_eq!(u.x360.sel, 9, "o gatilho anda uma tela de cartões");
        passo(&mut u, Input { right: 100, ..i() }, false, false);
        assert_eq!(u.x360.sel, 29);
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::Abrir { jogo: 29, jogar: false });
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false, false), Action::Abrir { jogo: 29, jogar: true });
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false, true), Action::Resume);
        assert_eq!(passo(&mut u, i(), true, false), Action::Abrir { jogo: 29, jogar: false });
        assert!(u.x360.pede_opcoes, "o Start abre a página com as opções");
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert_eq!(u.x360.sel, 0);
        passo(&mut u, Input { tab_next: true, ..i() }, false, false);
        assert_eq!((u.x360.nome, u.x360.sel), ("Favoritos", 0));
    }

    #[test]
    fn o_menu_leva_a_cada_canto_do_tungsten() {
        let mut acoes = Vec::new();
        let mut paginas = Vec::new();
        for k in 0..MENU.len() {
            let mut u = ui(&[(TODOS, 3), (INSTALADOS, 2)]);
            por(&mut u, 0, k);
            acoes.push(passo(&mut u, Input { accept: true, ..i() }, false, false));
            paginas.push(u.console.page);
            if u.console.page != Page::Home {
                // O B (e o "não" da confirmação) volta ao carrossel, no mesmo cartão.
                assert!(u.console.direto_do_inicio, "{:?}", u.console.page);
                let mut b = u.console.clone();
                b.step(Input { back: true, ..i() }, 0, false);
                assert_eq!(b.page, Page::Home, "B de {:?}", u.console.page);
                if matches!(u.console.page, Page::Confirm(_)) {
                    let mut nao = u.console.clone();
                    nao.step(Input { accept: true, ..i() }, 0, false);
                    assert_eq!(nao.page, Page::Home, "o não de {:?}", u.console.page);
                }
                assert_eq!((u.x360.filtro, u.x360.sel), (0, k), "o carrossel fica no cartão");
            }
        }
        // Pelo guia, a energia continua com a lista e o B dela volta ao guia.
        let mut u = ui(&[(TODOS, 3)]);
        u.console.open(Page::Quick);
        u.x360.guia = itens(&u).iter().position(|&i| i == Item::Energia).unwrap();
        passo_do_guia(&mut u, Input { accept: true, ..i() }, false);
        assert_eq!(u.console.page, Page::Power);
        u.console.step(Input { accept: true, ..i() }, 0, false);
        assert!(matches!(u.console.page, Page::Confirm(_)) && !u.console.direto_do_inicio);
        u.console.step(Input { back: true, ..i() }, 0, false);
        u.console.step(Input { back: true, ..i() }, 0, false);
        assert_eq!(u.console.page, Page::Quick);
        for a in [Action::Library, Action::Settings, Action::Buscar, Action::Catalogue, Action::Downloads, Action::Friends, Action::Profile, Action::Desktop, Action::Power(PowerAction::Hide)] {
            assert!(acoes.contains(&a), "{a:?} sumiu do menu");
        }
        for p in [Page::Performance, Page::Confirm(PowerAction::Exit), Page::Confirm(PowerAction::Restart), Page::Confirm(PowerAction::Shutdown)] {
            assert!(paginas.contains(&p), "{p:?} sumiu do menu");
        }
        assert!(matches!(acoes[0], Action::Abrir { jogo: 100 | 101, jogar: false }), "o aleatório sai dos instalados: {:?}", acoes[0]);
        let mut u = ui(&[(TODOS, 3)]);
        assert_eq!(passo(&mut u, i(), true, false), Action::Settings, "o Start no menu abre as Configurações");
    }

    #[test]
    fn a_lista_refeita_nao_tira_o_foco_do_jogo() {
        let mut u = ui(&[(TODOS, 10), ("Favoritos", 4)]);
        passo(&mut u, Input { down: 1, ..i() }, false, false);
        passo(&mut u, Input { right: 6, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(6));
        // Um jogo novo entra antes dele, e o filtro de favoritos some.
        u.x360_listas = vec![(TODOS, vec![50, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9])];
        chegar(&mut u);
        assert_eq!((u.x360.nome, jogo_em_foco(&u)), (TODOS, Some(6)));
        // O filtro em foco some: o foco fica no que está no lugar dele.
        passo(&mut u, Input { down: 1, ..i() }, false, false);
        assert_eq!(u.x360.filtro, 1);
        u.x360_listas.clear();
        chegar(&mut u);
        assert_eq!((u.x360.filtro, u.x360.sel), (0, 0));
    }

    /// Cem mil apertos ao acaso no Início, no guia e na página do jogo, com as listas e o jogo
    /// aberto mudando.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut u = ui(&[(TODOS, 40), ("Favoritos", 3)]);
        for _ in 0..100_000 {
            if sorte(40) == 0 {
                let n = sorte(4) as usize;
                u.x360_listas = (0..n).map(|k| ([TODOS, "Favoritos", INSTALADOS, "Steam"][k], (0..sorte(30) as u32 + if k == 0 { 0 } else { 1 }).collect())).collect();
                chegar(&mut u);
            }
            if sorte(60) == 0 { u.running_name = if sorte(2) == 0 { String::new() } else { "Jogo".into() }; u.overlay_jogo = sorte(2) == 0; }
            if sorte(50) == 0 { (u.detail_ajustavel, u.detail_apagavel) = (sorte(2) == 0, sorte(2) == 0); }
            let qual = sorte(14);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, tab_next: qual == 7, tab_prev: qual == 8, filter_next: qual == 9, filter_prev: qual == 10, ..i() };
            let aberto = jogando(&u);
            match u.screen {
                Screen::Detail => {
                    if qual == 5 && opcoes_abertas(&u) { fechar_opcoes(&mut u); } else if qual == 5 { u.screen = Screen::Console; }
                    else if !passo_da_ficha(&mut u, e.up, e.down, e.left, e.right, e.accept) {
                        let acoes = DetailAction::visible_com(u.detail_ajustavel, u.detail_apagavel, u.detail_atualizacao.is_some());
                        assert!(u.detail_action < acoes.len(), "ação {} de {}", u.detail_action, acoes.len());
                    }
                    assert!(u.x360.opcao < opcoes(&DetailAction::visible_com(u.detail_ajustavel, u.detail_apagavel, false)).len() + 1);
                    if sorte(30) == 0 { u.screen = Screen::Console; }
                }
                _ if u.console.page == Page::Quick => {
                    let a = passo_do_guia(&mut u, e, aberto);
                    if matches!(a, Action::Resume | Action::Screenshot | Action::Record | Action::Overlay) { assert!(aberto, "{a:?} sem jogo"); }
                    assert!(u.x360.guia < itens(&u).len());
                    if u.console.page != Page::Quick || matches!(a, Action::Resume | Action::Previous) { u.console.open(Page::Home); }
                }
                _ => {
                    u.console.open(Page::Home);
                    let menu = sorte(12) == 0;
                    let a = passo(&mut u, e, menu, aberto);
                    let total = quantos(&u, u.x360.filtro);
                    assert!(u.x360.filtro < filtros(&u));
                    assert!(u.x360.sel < total.max(1), "cartão {} de {total}", u.x360.sel);
                    if let Action::Abrir { jogo, .. } = a {
                        assert!(u.x360_listas.iter().any(|l| l.1.contains(&jogo)), "{jogo} fora das listas");
                        u.screen = Screen::Detail;
                        abriu_a_ficha(&mut u, true);
                    }
                    if sorte(20) == 0 { u.console.open(Page::Quick); }
                    if u.console.page != Page::Quick { u.console.open(Page::Home); }
                }
            }
            animar(&mut u, 0.016);
            let _ = a_vista(&u);
        }
    }

    #[test]
    fn o_guia_tem_tudo_o_que_o_menu_rapido_tem() {
        let mut u = ui(&[(TODOS, 4)]);
        u.running_name = "Jogo".into();
        u.overlay_jogo = true;
        u.conquistas_estado = Some(Ok(()));
        let mut acoes = Vec::new();
        let mut paginas = Vec::new();
        for sel in 0..itens(&u).len() {
            u.console.open(Page::Quick);
            u.x360.guia = sel;
            acoes.push(passo_do_guia(&mut u, Input { accept: true, ..i() }, true));
            paginas.push(u.console.page);
        }
        for a in [Action::Resume, Action::Library, Action::Mute, Action::Friends, Action::Achievements, Action::Overlay, Action::Settings, Action::Screenshot, Action::Record, Action::Profile, Action::Downloads, Action::Catalogue] {
            assert!(acoes.contains(&a), "{a:?} sumiu do guia");
        }
        for p in [Page::Home, Page::Performance, Page::Fans, Page::Power, Page::Achievements, Page::Confirm(PowerAction::CloseGame)] {
            assert!(paginas.contains(&p), "{p:?} sumiu do guia");
        }
        u.console.open(Page::Quick);
        abrir_no_som(&mut u);
        assert_eq!(passo_do_guia(&mut u, Input { right: 2, ..i() }, true), Action::Volume(10));
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::Resume);
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::Previous);
    }

    #[test]
    fn voltar_de_uma_pagina_do_guia_cai_no_mesmo_item_e_abrir_de_novo_comeca_do_alto() {
        let mut u = ui(&[(TODOS, 4)]);
        u.screen = Screen::Console;
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        u.x360.guia = 8;
        u.console.open(Page::Fans);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!(u.x360.guia, 8);
        u.console.open(Page::Home);
        animar(&mut u, 0.016);
        u.console.open(Page::Quick);
        animar(&mut u, 0.016);
        assert_eq!(u.x360.guia, 0);
    }

    #[test]
    fn as_opcoes_do_jogo_executam_os_botoes_da_ficha() {
        let mut u = ui(&[(TODOS, 4)]);
        u.screen = Screen::Detail;
        (u.detail_ajustavel, u.detail_apagavel) = (true, true);
        let acoes = DetailAction::visible_com(true, true, false);
        // O A no botão principal é o Jogar da ficha.
        assert!(!passo_da_ficha(&mut u, 0, 0, 0, 0, true));
        assert_eq!(u.detail_action, 0);
        // "Opções do jogo" abre o menu.
        assert!(passo_da_ficha(&mut u, 0, 0, 0, 1, false));
        assert!(passo_da_ficha(&mut u, 0, 0, 0, 0, true));
        assert!(opcoes_abertas(&u));
        // Apagar pede dois A, e o menu fica aberto entre eles.
        let apagar = acoes.iter().position(|a| *a == DetailAction::Delete).unwrap();
        assert!(passo_da_ficha(&mut u, 0, apagar as u32, 0, 0, false));
        assert!(!passo_da_ficha(&mut u, 0, 0, 0, 0, true));
        assert_eq!(u.detail_action, apagar);
        assert!(opcoes_abertas(&u), "o primeiro A só arma");
        u.apagar_armado = true;
        assert!(!passo_da_ficha(&mut u, 0, 0, 0, 0, true));
        assert!(!opcoes_abertas(&u), "o segundo A apaga e fecha");
        // As conquistas, do menu.
        u.x360.opcoes = true;
        assert!(passo_da_ficha(&mut u, 0, 20, 0, 0, true));
        assert_eq!((u.detail_tab, opcoes_abertas(&u)), (1, false));
        // Aberto pelo Start do Início, o B volta ao carrossel.
        u.x360.pede_opcoes = true;
        abriu_a_ficha(&mut u, true);
        assert!(opcoes_abertas(&u) && fechar_opcoes(&mut u));
        u.x360.opcoes = true;
        assert!(!fechar_opcoes(&mut u), "aberto na página, o B só fecha o menu");
        // Saindo da página, tudo volta ao começo.
        (u.x360.botao, u.x360.opcoes) = (1, true);
        u.screen = Screen::Console;
        animar(&mut u, 0.016);
        assert_eq!((u.x360.botao, u.x360.opcoes), (0, false));
    }

    #[test]
    fn o_recorte_cobre_a_tela_sem_deformar() {
        let uv = cobrir([0.0, 0.0, 0.5, 0.5], 16.0 / 9.0, 21.0 / 9.0);
        assert!((uv[0], uv[2]) == (0.0, 0.5) && uv[1] > 0.0 && (uv[1] + uv[3] - 0.5).abs() < 1e-6);
        let uv = cobrir([0.0, 0.0, 1.0, 1.0], 16.0 / 9.0, 4.0 / 3.0);
        assert!(uv[0] > 0.0 && (uv[1], uv[3]) == (0.0, 1.0));
        assert_eq!(cobrir([0.0, 0.0, 1.0, 1.0], 16.0 / 9.0, 16.0 / 9.0), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn o_fundo_calculado_e_verde_em_cima_e_claro_embaixo() {
        let (w, h) = (192, 108);
        let px = fundo_nxe(w, h);
        let em = |u: f32, v: f32| { let o = (((v * h as f32) as usize) * w + (u * w as f32) as usize) * 4; (px[o + 2] as i32, px[o + 1] as i32, px[o] as i32, px[o + 3]) };
        for p in px.chunks_exact(4) { assert_eq!(p[3], 255); }
        let (r, g, b, _) = em(0.03, 0.03);
        assert!(g > r && r > b && g < 110, "o alto escuro e verde: {r} {g} {b}");
        let (r, g, b, _) = em(0.53, 0.45);
        assert!(r > 180 && g > 180 && b < 120, "o brilho amarelo no meio: {r} {g} {b}");
        let (r, g, b, _) = em(0.25, 0.80);
        assert!(r > 235 && (r - g).abs() <= 2 && (g - b).abs() <= 2, "a faixa branca do chão: {r} {g} {b}");
        let (r, _, _, _) = em(0.9, 0.95);
        assert!((150..220).contains(&r), "o chão cinza: {r}");
    }

    #[test]
    fn as_faixas_tem_as_cores_do_xaml() {
        let f = degrade(8, 256, &FAIXA_MENU);
        assert_eq!(&f[..4], &[0x4a, 0xc3, 0x8b, 0xff], "o alto é #8BC34A");
        let fim = &f[f.len() - 4..];
        assert!(fim[0].abs_diff(0x2f) <= 1 && fim[1].abs_diff(0x8b) <= 1 && fim[2].abs_diff(0x55) <= 1);
        let g = degrade(8, 256, &FAIXA_GUIA);
        assert_eq!(g[3], 0xee);
        assert!(g[0] <= g[3] && g[0].abs_diff((0x1a as f32 * 0xee as f32 / 255.0).round() as u8) <= 1, "alfa multiplicado: {:?}", &g[..4]);
        let v = verde_diagonal(64, 36);
        assert!(v[..3].iter().zip([0x4a, 0xc3, 0x8b]).all(|(&a, b)| a.abs_diff(b) <= 2), "o canto de cima é o #8BC34A: {:?}", &v[..3]);
        let fim = &v[v.len() - 4..];
        assert!(fim[..3].iter().zip([0x1e, 0x69, 0x33]).all(|(&a, b)| a.abs_diff(b) <= 2), "o de baixo é o #33691E: {fim:?}");
        let o = orbe(28);
        assert_eq!(o[3], 0, "fora da esfera é transparente");
        let meio = (14 * 28 + 14) * 4;
        assert_eq!(o[meio + 3], 255);
    }
}
