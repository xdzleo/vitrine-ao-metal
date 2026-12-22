//! Os troféus do tema PS5: a lista de um jogo, com os cartões, a ordem e o painel de informações,
//! e a tela com todos os jogos, nas medidas da tela do console (ver `ps5ish.rs` para a régua).
//!
//! UMA LISTA SÓ, três lugares: o jogo aberto (centro de controle e página do jogo), um jogo do
//! perfil e os troféus recentes. Quem muda é de onde ela sai (`De`); o desenho e os botões são os
//! mesmos. `passo` come os botões que são da lista antes de a tela de baixo os ver.
//!
//! O TIPO DA TAÇA sai da raridade (`ps5ish::taca_de`), porque o Xbox e a Steam não têm um. O
//! console põe uma platina em cada jogo; aqui ela é só o sinal de jogo completo, no alto.

use crate::{
    console_model::Page,
    layout::{self, Screen, UiState},
    library::Library,
    perfil::Jogo,
    perfil_screen::ABA_RECENTES,
    ps5_icones as ic,
    ps5ish::*,
    ps5ish_folha::Img,
    theme::alpha,
    Pending,
};
use std::borrow::Cow;

/* ------------------------------------------------------------------ */
/* O estado e os botões                                                */
/* ------------------------------------------------------------------ */

/// As ordens da lista, como o console as escreve.
pub(crate) const ORDENS: [&str; 5] = [
    "Padrão do jogo",
    "Não obtidos",
    "Raridade (ultra raro - comum)",
    "Data em que foi obtido (recente - antigo)",
    "Tipo (platina - bronze)",
];
/// O nome curto, em "Ordenar por:".
const CURTAS: [&str; 5] = ["Padrão do jogo", "Não obtidos", "Raridade", "Data em que foi obtido", "Tipo"];

#[derive(Clone, Debug, Default)]
pub struct Trofeus {
    pub ordem: usize,
    /// O foco está no botão de ordenar, à esquerda da lista.
    pub botao: bool,
    /// O menu da ordem aberto, e a linha dele em foco.
    pub menu: Option<usize>,
    /// O painel de informações do troféu em foco.
    pub detalhe: bool,
    /// O oculto do painel aberto, mostrado a pedido.
    pub revelado: bool,
    /// O menu do botão Opções, e a linha dele em foco.
    pub opcoes: Option<usize>,
    /// Quanto cada um dos três já apareceu: o menu da ordem, o painel e as opções.
    abre: [f32; 3],
    /// A rolagem do painel: a de agora, a que ela persegue e até onde vai.
    rola: (f32, f32),
    fim: std::cell::Cell<f32>,
    /// De que lista é tudo isto: outra lista começa do zero.
    id: u64,
}

impl Trofeus {
    pub(crate) fn foco(&self) -> u64 {
        mistura(&[self.botao as u64, self.menu.map_or(0, |m| m as u64 + 1), self.detalhe as u64, self.opcoes.map_or(0, |m| m as u64 + 1), self.ordem as u64])
    }
}

/// De onde sai a lista na tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum De {
    /// O jogo aberto, ou o da página do jogo.
    Jogo,
    /// O jogo aberto no perfil.
    Perfil,
    /// Os que o Tungsten viu sair, de todos os jogos.
    Recentes,
    /// Não é uma lista de troféus: a dos jogos.
    Jogos,
}

pub(crate) fn onde(ui: &UiState) -> Option<De> {
    if ui.tema != crate::temas::Tema::Ps5ish { return None; }
    match ui.screen {
        Screen::Console if ui.console.page == Page::Achievements => Some(De::Jogo),
        Screen::Detail if ui.detail_tab == 1 && !ui.download_sheet && !ui.jogo_ajustes => Some(De::Jogo),
        Screen::Perfil if !ui.ps5.perfil_geral => Some(if ui.perfil.jogo_aberto().is_some() { De::Perfil } else if ui.perfil.aba == ABA_RECENTES { De::Recentes } else { De::Jogos }),
        _ => None,
    }
}

/// Um troféu, venha de onde vier.
#[derive(Clone, Debug)]
pub(crate) struct Trofeu<'a> {
    slot: i32,
    pub nome: &'a str,
    descricao: &'a str,
    pub obtido: bool,
    quando: Cow<'a, str>,
    /// O dia como número (20261221), para ordenar.
    dia: u64,
    taca: Option<usize>,
    raridade: Option<f32>,
    gs: u32,
    unidade: &'static str,
    /// Ainda escondido: nem o nome aparece.
    pub oculto: bool,
    /// O jogo dele, nos recentes, e de que loja veio.
    jogo: &'a str,
    origem: &'a str,
}

/// "21/12/2026" ou "2026-12-21" → 20261221.
fn dia(data: &str) -> u64 {
    let n = |v: &str| v.trim().parse::<u64>().unwrap_or(0);
    let por = |c: char| data.split(c).map(n).collect::<Vec<_>>();
    match (por('/').as_slice(), por('-').as_slice()) {
        ([d, m, a], _) | (_, [a, m, d]) => a * 10_000 + m * 100 + d,
        _ => 0,
    }
}

/// A lista de `de`, na ordem em que ela veio.
pub(crate) fn itens(ui: &UiState, de: De) -> Vec<Trofeu<'_>> {
    let (p, abertos) = (&ui.perfil, ui.ps5_revelar);
    let mut v: Vec<Trofeu> = match de {
        De::Jogo => ui.achievements.iter().map(|a| Trofeu {
            slot: a.icon, nome: &a.name, descricao: &a.description, obtido: a.unlocked, quando: Cow::Borrowed(if a.unlocked { &a.unlocked_on } else { "" }),
            dia: dia(&a.unlocked_on), taca: None, raridade: a.raridade.filter(|r| *r >= 0.0), gs: a.gamerscore, unidade: "G",
            oculto: a.secret && !a.unlocked && !abertos, jogo: "", origem: "",
        }).collect(),
        De::Perfil => p.jogo_aberto().map_or(&[][..], |j| &j.conquistas).iter().map(|c| Trofeu {
            slot: p.slot(&c.icone), nome: &c.nome, descricao: &c.descricao, obtido: c.obtida,
            quando: if c.obtida && !c.data.is_empty() { Cow::Owned(crate::perfil_screen::data_br(&c.data)) } else { Cow::Borrowed("") },
            dia: dia(&c.data), taca: None, raridade: c.pct(), gs: c.gs, unidade: if p.aba == 1 { "pontos" } else { "G" },
            oculto: c.secreta && !c.obtida && !abertos, jogo: "", origem: "",
        }).collect(),
        De::Recentes => p.recentes.iter().map(|c| Trofeu {
            slot: p.slot(&c.icone), nome: &c.titulo, descricao: &c.descricao, obtido: true, quando: Cow::Owned(crate::perfil_screen::quando_br(c.quando)),
            dia: c.quando, taca: None, raridade: None, gs: c.gamerscore.max(0) as u32, unidade: "G", oculto: false, jogo: &c.jogo, origem: &c.origem,
        }).collect(),
        De::Jogos => Vec::new(),
    };
    // Tudo em zero é o serviço que não mandou a porcentagem, e não uma lista impossível.
    if !v.iter().any(|t| t.raridade.is_some_and(|r| r > 0.0)) { v.iter_mut().for_each(|t| t.raridade = None); }
    v.iter_mut().for_each(|t| t.taca = taca_de(t.raridade));
    v
}

/// A ordem em que a lista aparece: as posições de `itens`.
pub(crate) fn ordenados(v: &[Trofeu], ordem: usize) -> Vec<usize> {
    let mut o: Vec<usize> = (0..v.len()).collect();
    match ordem {
        1 => o.sort_by_key(|&i| v[i].obtido),
        2 => o.sort_by(|&a, &b| v[a].raridade.unwrap_or(f32::MAX).total_cmp(&v[b].raridade.unwrap_or(f32::MAX))),
        3 => o.sort_by_key(|&i| (!v[i].obtido, std::cmp::Reverse(v[i].dia))),
        4 => o.sort_by_key(|&i| v[i].taca.unwrap_or(9)),
        _ => {}
    }
    o
}

/// Quantos o console separa no alto, com o nome do grupo: só na ordem dos não obtidos.
fn grupo(v: &[Trofeu], ordem: usize) -> Option<usize> {
    (ordem == 1 && !v.is_empty()).then(|| v.iter().filter(|t| !t.obtido).count())
}

const CARTAO: f32 = 166.0;
const PASSO: f32 = 190.0;
const TOPO_DA_LISTA: f32 = 236.0;
const JOGO: f32 = 146.0;
const TOPO_DOS_JOGOS: f32 = 184.0;
/// O nome de um grupo ocupa isto antes do primeiro cartão dele.
const GRUPO: f32 = 88.0;

/// O alto do cartão `i`, sem a rolagem.
fn topo_de(i: usize, faltam: Option<usize>, n: usize) -> f32 {
    let nomes = match faltam {
        None => 0,
        Some(f) => (f > 0) as usize + (f < n && i >= f) as usize,
    };
    TOPO_DA_LISTA + PASSO * i as f32 + GRUPO * nomes as f32
}

pub(crate) fn sel(ui: &UiState, de: De) -> usize {
    match de {
        De::Jogo => ui.achievement_row,
        De::Perfil => ui.perfil.sel_conquista,
        De::Recentes => ui.perfil.sel[ABA_RECENTES],
        De::Jogos => ui.perfil.sel[ui.perfil.aba.min(1)],
    }
}
fn quantos(ui: &UiState, de: De) -> usize {
    match de {
        De::Jogo => ui.achievements.len(),
        De::Perfil => ui.perfil.jogo_aberto().map_or(0, |j| j.conquistas.len()),
        De::Recentes => ui.perfil.recentes.len(),
        De::Jogos => ui.perfil.jogos().len(),
    }
}
fn por_sel(ui: &mut UiState, de: De, i: usize) {
    match de {
        De::Jogo => ui.achievement_row = i,
        De::Perfil => ui.perfil.sel_conquista = i,
        De::Recentes => ui.perfil.sel[ABA_RECENTES] = i,
        De::Jogos => { let aba = ui.perfil.aba.min(1); ui.perfil.sel[aba] = i; }
    }
}

/// Até onde a lista rola, em pixels da régua: só o bastante para o foco ficar à vista, com uma
/// linha de folga em cima e outra embaixo. `antes`: onde ela estava.
pub(crate) fn rolagem(ui: &UiState, antes: f32) -> f32 {
    let Some(de) = onde(ui) else { return antes };
    let n = quantos(ui, de);
    if n == 0 { return 0.0; }
    let i = sel(ui, de).min(n - 1);
    // O alto do foco, entre onde ele pode parar, e o fim da lista.
    let (y, de_cima, de_baixo, fim) = if de == De::Jogos {
        (TOPO_DOS_JOGOS + JOGO * i as f32, TOPO_DOS_JOGOS + JOGO, TOPO_DOS_JOGOS + JOGO * 4.0, TOPO_DOS_JOGOS + JOGO * n as f32)
    } else {
        let faltam = (ui.ps5.trofeus.ordem == 1).then(|| grupo(&itens(ui, de), 1)).flatten();
        (topo_de(i, faltam, n), TOPO_DA_LISTA + 100.0, TOPO_DA_LISTA + 520.0, topo_de(n - 1, faltam, n) + CARTAO)
    };
    antes.clamp(y - de_baixo, y - de_cima).clamp(0.0, (fim - 994.0).max(0.0))
}

/// Outra lista: o menu, o painel e a ordem começam do zero, e ela abre no alto.
pub(crate) fn chegar(ui: &mut UiState) {
    let id = onde(ui).map_or(0, |de| mistura(&match de {
        // Sem o índice do jogo: ele anda quando a biblioteca se atualiza, e o menu aberto se
        // fechava sozinho. Para trocar de jogo é preciso sair da lista, e sair já zera.
        De::Jogo => [1, ui.screen as u64, 0, 0],
        De::Perfil => [2, ui.perfil.aba as u64, ui.perfil.jogo_aberto().map_or(0, |j| j.title_id), 0],
        De::Recentes => [3, 0, 0, 0],
        De::Jogos => [4, ui.perfil.aba as u64, 0, 0],
    }));
    if ui.ps5.trofeus.id == id { return; }
    ui.ps5.trofeus = Trofeus { id, ..Default::default() };
    ui.ps5.rola_trofeus = Corrida::em(rolagem(ui, 0.0));
}

/// Os menus e o painel um passo mais perto de abertos ou fechados. Devolve se algo ainda anda.
pub(crate) fn animar(ui: &mut UiState, dt: f32) -> bool {
    chegar(ui);
    let parado = ui.motion.reduced;
    let e = &mut ui.ps5.trofeus;
    let alvos = [e.menu.is_some(), e.detalhe, e.opcoes.is_some()];
    let mut anda = false;
    for (v, alvo) in e.abre.iter_mut().zip(alvos) {
        let alvo = alvo as u8 as f32;
        if parado { *v = alvo; } else { anda |= perto(v, alvo, dt, RAPIDO); if alvo == 0.0 && *v < 0.01 { *v = 0.0; } }
    }
    e.rola.1 = e.rola.1.clamp(0.0, e.fim.get().max(0.0));
    if parado { e.rola.0 = e.rola.1; } else { anda |= perto(&mut e.rola.0, e.rola.1, dt, RAPIDO); }
    anda
}

/// As linhas do botão Opções.
fn opcoes(de: De) -> &'static [&'static str] {
    match de { De::Jogo => &["Revelar tudo"], _ => &["Revelar tudo", "Atualizar os troféus"] }
}

/// O que a lista pede ao laço.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pede { Atualizar, Gravar }

/// Os botões da lista, antes de a tela de baixo vê-los: o que ela usou sai de `p`.
pub(crate) fn passo(ui: &mut UiState, p: &mut Pending) -> Option<Pede> {
    let de = onde(ui)?;
    chegar(ui);
    let n = quantos(ui, de);
    let anda = |i: usize, n: usize, p: &Pending| (i + p.down as usize).saturating_sub(p.up as usize).min(n - 1);
    let mexeu = p.up + p.down + p.left + p.right > 0 || p.accept || p.back || p.settings || p.favorite;
    let comer = |p: &mut Pending| {
        (p.up, p.down, p.left, p.right) = (0, 0, 0, 0);
        (p.accept, p.back, p.settings, p.favorite, p.tab_prev, p.tab_next, p.filter_prev, p.filter_next) = (false, false, false, false, false, false, false, false);
        (p.pagina_cima, p.pagina_baixo) = (0, 0);
    };

    if let Some(i) = ui.ps5.trofeus.opcoes {
        let linhas = opcoes(de);
        let i = anda(i.min(linhas.len() - 1), linhas.len(), p);
        ui.ps5.trofeus.opcoes = (!p.back && !p.settings).then_some(i);
        let pede = match (p.accept, i) {
            (false, _) => None,
            (_, 0) => { ui.ps5_revelar = !ui.ps5_revelar; Some(Pede::Gravar) }
            _ => { ui.ps5.trofeus.opcoes = None; Some(Pede::Atualizar) }
        };
        comer(p);
        return pede;
    }
    if n == 0 { return None; }
    if let Some(i) = ui.ps5.trofeus.menu {
        let i = anda(i, ORDENS.len(), p);
        let e = &mut ui.ps5.trofeus;
        e.menu = (!p.back && !p.accept).then_some(i);
        if p.accept { e.ordem = i; por_sel(ui, de, 0); }
        comer(p);
        return None;
    }
    if ui.ps5.trofeus.detalhe {
        let oculto = foco_oculto(ui, de);
        let e = &mut ui.ps5.trofeus;
        e.rola.1 = (e.rola.1 + 130.0 * (p.down as f32 - p.up as f32)).clamp(0.0, e.fim.get().max(0.0));
        if p.favorite && oculto { e.revelado = !e.revelado; }
        if p.back { (e.detalhe, e.revelado) = (false, false); }
        comer(p);
        return None;
    }
    if p.settings { ui.ps5.trofeus.opcoes = Some(0); comer(p); return None; }
    // A lista dos jogos anda pela navegação do perfil: daqui, só o menu.
    if de == De::Jogos { return None; }
    if ui.ps5.trofeus.botao {
        if p.accept { ui.ps5.trofeus.menu = Some(ui.ps5.trofeus.ordem); }
        else if p.right > 0 { ui.ps5.trofeus.botao = false; }
        (p.up, p.down, p.left, p.right, p.accept) = (0, 0, 0, 0, false);
        return None;
    }
    if !mexeu && !(p.filter_prev || p.filter_next || p.tab_prev || p.tab_next || p.pagina_cima + p.pagina_baixo > 0) { return None; }
    let mut i = anda(sel(ui, de).min(n - 1), n, p);
    // Os gatilhos pulam uma tela, onde eles não trocam de aba nem voltam ao jogo.
    if de == De::Perfil || (de == De::Jogo && ui.screen == Screen::Console) {
        i = (i + 4 * (p.filter_next as usize + p.pagina_baixo as usize)).saturating_sub(4 * (p.filter_prev as usize + p.pagina_cima as usize)).min(n - 1);
        (p.filter_prev, p.filter_next, p.pagina_cima, p.pagina_baixo) = (false, false, 0, 0);
    }
    por_sel(ui, de, i);
    if p.left > 0 && de != De::Recentes { ui.ps5.trofeus.botao = true; }
    if p.accept { let e = &mut ui.ps5.trofeus; (e.detalhe, e.revelado, e.rola) = (true, false, (0.0, 0.0)); }
    if de != De::Recentes { (p.tab_prev, p.tab_next) = (false, false); }
    (p.up, p.down, p.left, p.right, p.accept) = (0, 0, 0, 0, false);
    None
}

/// Só nas capturas: põe o foco e abre o que se quer ver (ver `--trofeus-foco`).
pub(crate) fn por_foco(ui: &mut UiState, v: &str) {
    let Some(de) = onde(ui) else { return };
    chegar(ui);
    let mut n = v.split(',').map(|n| n.trim().parse::<usize>().unwrap_or(0));
    let (linha, aberto, ordem) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    por_sel(ui, de, linha);
    let e = &mut ui.ps5.trofeus;
    e.ordem = ordem.min(ORDENS.len() - 1);
    (e.botao, e.menu, e.detalhe, e.opcoes) = (matches!(aberto, 1 | 2), (aberto == 2).then_some(e.ordem), aberto == 3, (aberto == 4).then_some(0));
}

fn foco_oculto(ui: &UiState, de: De) -> bool {
    let v = itens(ui, de);
    ordenados(&v, ui.ps5.trofeus.ordem).get(sel(ui, de)).is_some_and(|&i| v[i].oculto)
}

/// As artes que a lista do perfil mostra agora, na ordem dela (ver `perfil_screen::artes_visiveis`).
pub(crate) fn artes(ui: &UiState) -> Vec<String> {
    let mut v = ui.perfil.artes_visiveis();
    if let (Some(De::Perfil), Some(j)) = (onde(ui), ui.perfil.jogo_aberto()) {
        let ordem = ordenados(&itens(ui, De::Perfil), ui.ps5.trofeus.ordem);
        for &i in ordem.iter().skip(ui.perfil.sel_conquista.saturating_sub(8)).take(20) {
            let arte = &j.conquistas[i].icone;
            if !arte.is_empty() && !v.contains(arte) { v.push(arte.clone()); }
        }
    }
    v
}

/* ------------------------------------------------------------------ */
/* As peças                                                            */
/* ------------------------------------------------------------------ */

const NOMES: [&str; 4] = ["Platina", "Ouro", "Prata", "Bronze"];
const MINIS: [Img; 4] = [Img::PlatinaMini, Img::OuroMini, Img::PrataMini, Img::BronzeMini];
const DA_LISTA: [Img; 4] = [Img::PlatinaLista, Img::OuroLista, Img::PrataLista, Img::BronzeLista];
const PIRAMIDES: [Img; 4] = [Img::Raridade1, Img::Raridade2, Img::Raridade3, Img::Raridade4];
const PIRAMIDES_GRANDES: [Img; 4] = [Img::RaridadeGrande1, Img::RaridadeGrande2, Img::RaridadeGrande3, Img::RaridadeGrande4];
const CLARO: f32 = 0.75;

/// A faixa da raridade e o nome dela.
pub(crate) fn raro(pct: f32) -> (usize, &'static str) {
    match pct { p if p <= 5.0 => (0, "Ultra raro"), p if p <= 15.0 => (1, "Muito raro"), p if p <= 50.0 => (2, "Raro"), _ => (3, "Comum") }
}
fn jogadores(pct: f32) -> String { format!("{pct:.1}% dos jogadores").replace('.', ",") }

/// Uma imagem da folha no tamanho dela, centrada.
pub(crate) fn no_meio(t: &mut Tela, i: Img, cx: f32, cy: f32, opacidade: f32) {
    let (w, h) = crate::ps5ish_folha::tamanho(i);
    t.img(i, cx - w * 0.5, cy - h * 0.5, w, h, opacidade);
}

/// Duas partes com o fio em pé entre elas, como o console separa. Devolve onde acabou.
fn com_fio(t: &mut Tela, k: usize, x: f32, cy: f32, a: &str, b: &str, cor: crate::theme::Color) -> f32 {
    let mut x = x + t.diz(k, x, cy, a, cor);
    if a.is_empty() || b.is_empty() { return x + t.diz(k, x, cy, b, cor); }
    let alto = if k == F30 { 28.0 } else { 20.0 };
    let folga = if k == F30 { 14.0 } else { 11.0 };
    t.ret(x + folga, cy - alto * 0.5, 2.0, alto, 0.0, alpha(cor, cor[3] * 0.85));
    x += folga * 2.0 + 1.0;
    x + t.diz(k, x, cy, b, cor)
}

/// A tarja preta com os botões, no canto de baixo à direita.
pub(crate) fn dicas(t: &mut Tela, texto: &str) {
    if texto.is_empty() { return; }
    let (f, s, ui) = (t.letra(N23), t.r.s, t.ui);
    let prova = t.list.mark();
    let dw = t.list.prompt(f, ui, 0.0, 0.0, texto, BRANCO);
    t.list.apagar(prova);
    let (fim, cy) = ((t.r.w - 32.0) * s, (t.r.h - 52.0) * s);
    let x = fim - 14.0 * s - dw;
    t.list.rect(x - 8.0 * s, cy - 22.0 * s, dw + 22.0 * s, 44.0 * s, alpha(PRETO, 0.96), 4.0 * s);
    t.list.prompt(f, ui, x, (cy - f.line_height * 0.5).round(), texto, BRANCO);
}

/// De que jogo é o ícone do alto.
pub(crate) enum Capa<'a> { Nada, Jogo(&'a Library, usize), Fatia(i32) }

fn capa(t: &mut Tela, c: &Capa, x: f32, y: f32, d: f32) {
    let s = t.r.s;
    match c {
        Capa::Jogo(lib, i) => t.capa(lib, *i, x, y, d, d, 0.0),
        Capa::Fatia(f) if *f >= 0 => t.list.icon(x * s, y * s, d * s, d * s, *f as u32, 0.0),
        _ => { t.ret(x, y, d, d, 0.0, alpha(BRANCO, 0.10)); t.icone(ic::TROFEU, x + d * 0.5, y + d * 0.5, d * 0.55, alpha(BRANCO, 0.6)); }
    }
}

/// Os números do alto da lista de um jogo.
struct Placar { feitos: u32, total: u32, pct: u32, gs: u32, gs_total: u32, unidade: &'static str, estimado: Option<u32>, tacas: Option<[u32; 3]> }

fn placar(ui: &UiState, de: De, v: &[Trofeu]) -> Placar {
    let mut tacas = [0u32; 3];
    for k in v.iter().filter(|t| t.obtido).filter_map(|t| t.taca) { if k > 0 { tacas[k - 1] += 1; } }
    let tacas = v.iter().any(|t| t.taca.is_some()).then_some(tacas);
    let da_lista = || crate::g_estimado::do_jogo(v.iter().map(|t| (t.gs, t.raridade)));
    if let (De::Perfil, Some(j)) = (de, ui.perfil.jogo_aberto()) {
        let retro = ui.perfil.aba == 1;
        return Placar { feitos: j.obtidas, total: j.total, pct: j.porcento(), gs: j.gs, gs_total: j.gs_total, unidade: if retro { "pontos" } else { "G" },
            estimado: if retro { None } else { ui.perfil.estimado(j).or_else(da_lista) }, tacas };
    }
    let (feitos, total) = (v.iter().filter(|t| t.obtido).count() as u32, v.len() as u32);
    let (gs, gs_total) = v.iter().fold((0u32, 0u32), |(a, b), t| (a + if t.obtido { t.gs } else { 0 }, b + t.gs));
    let pct = if gs_total > 0 { (gs as u64 * 100 / gs_total as u64) as u32 } else { feitos * 100 / total.max(1) };
    Placar { feitos, total, pct, gs, gs_total, unidade: "G", estimado: if gs_total > 0 { da_lista() } else { None }, tacas }
}

/// O alto da lista: o ícone e o nome do jogo à esquerda; o andamento e as taças à direita.
fn cabeca(t: &mut Tela, titulo: &str, c: &Capa, p: Option<&Placar>) {
    let rx = t.r.w - 1920.0;
    let mut x = 96.0;
    if !matches!(c, Capa::Nada) { capa(t, c, 96.0, 76.0, 56.0); x = 173.0; }
    let mut esquerda = 1822.0 + rx;
    if let Some(p) = p {
        // Da direita para a esquerda: o número do bronze encosta no fim, e o resto vem atrás.
        if let Some(tacas) = p.tacas {
            let mut cx = esquerda - t.mede(F30, &tacas[2].to_string()) - 32.0;
            for k in [2, 1, 0] {
                no_meio(t, DA_LISTA[k + 1], cx, 124.0, 1.0);
                t.diz(F30, cx + 32.0, 128.0, &tacas[k].to_string(), TEXTO);
                if k > 0 { cx -= 128.0; }
            }
            esquerda = cx - 54.0;
        }
        let conta = format!("{}/{}", p.feitos, p.total);
        let ox = esquerda - t.mede(F30, &conta).max(t.mede(F24, "Obtidos"));
        t.diz(F24, ox, 82.0, "Obtidos", alpha(TEXTO, CLARO));
        t.diz(F30, ox, 128.0, &conta, TEXTO);
        let px = ox - 136.0;
        t.diz(F24, px, 82.0, "Progresso", alpha(TEXTO, CLARO));
        t.diz(F30, px, 128.0, &format!("{}%", p.pct), TEXTO);
        fio_do_andamento(t, px, 152.0, p.pct as f32 / 100.0);
        esquerda = px - 24.0;
        if p.total > 0 && p.feitos >= p.total { no_meio(t, Img::PlatinaLista, px - 64.0, 113.0, 1.0); esquerda -= 80.0; }
    }
    t.diz_ate(F46, x, 105.0, titulo, esquerda - x - 16.0, TEXTO);
}

/// A linha do andamento, de 112 por 4.
fn fio_do_andamento(t: &mut Tela, x: f32, y: f32, f: f32) {
    t.ret(x, y, 112.0, 4.0, 2.0, alpha(BRANCO, 0.25));
    if f > 0.0 { t.ret(x, y, (112.0 * f.min(1.0)).max(4.0), 4.0, 2.0, alpha(BRANCO, 0.70)); }
}

/// O risco da rolagem.
fn risco(t: &mut Tela, x: f32, y: f32, alto: f32, rola: f32, total: f32) {
    if total <= alto + 1.0 { return; }
    let th = (alto * alto / total).max(40.0);
    t.ret(x, y + (alto - th) * (rola / (total - alto)).clamp(0.0, 1.0), 4.0, th, 2.0, alpha(BRANCO, 0.22));
}

/* ------------------------------------------------------------------ */
/* A lista                                                             */
/* ------------------------------------------------------------------ */

/// A lista de troféus inteira, com o que estiver aberto por cima.
pub(crate) fn lista(t: &mut Tela, de: De, titulo: &str, c: Capa, w: f32, h: f32) {
    let ui = t.ui;
    let e = &ui.ps5.trofeus;
    let s = t.r.s;
    let rx = t.r.w - 1920.0;
    let v = itens(ui, de);
    let ordem = ordenados(&v, e.ordem);
    let p = placar(ui, de, &v);
    cabeca(t, titulo, &c, (de != De::Recentes).then_some(&p));
    if v.is_empty() { return; }
    let n = v.len();
    let sel = sel(ui, de).min(n - 1);

    /* ---------------- a linha entre o alto e os cartões ---------------- */
    let ox = 172.0 + t.diz(F24, 172.0, 204.0, &format!("Todos os troféus: {n}"), TEXTO);
    if p.gs_total > 0 && de != De::Recentes {
        let placar = format!("{} de {} {}", milhar(p.gs), milhar(p.gs_total), p.unidade);
        let estimado = p.estimado.map(|g| format!("G estimado: {}", milhar(g))).unwrap_or_default();
        t.ret(ox + 15.0, 194.0, 2.0, 20.0, 0.0, alpha(TEXTO, 0.64));
        com_fio(t, F24, ox + 32.0, 204.0, &placar, &estimado, alpha(TEXTO, CLARO));
    }
    if de != De::Recentes {
        let por = format!("Ordenar por: {}", CURTAS[e.ordem]);
        let pw = t.mede(F24, &por);
        t.diz(F24, 1748.0 + rx - pw, 204.0, &por, alpha(TEXTO, CLARO));
    }

    /* ---------------- os cartões ---------------- */
    let rola = ui.ps5.rola_trofeus.agora(ROLAR);
    let faltam = grupo(&v, e.ordem);
    let na_lista = !e.botao && e.menu.is_none() && !e.detalhe && e.opcoes.is_none();
    if rola > 0.5 { t.list.set_clip_band(229.0 * s, (t.r.h + 200.0) * s); t.list.recorte(true); }
    for (nome, i) in faltam.into_iter().flat_map(|f| [("Não obtidos", 0), ("Obtidos", f)]) {
        // O grupo vazio não tem nome.
        if (i == 0 && faltam == Some(0) && nome == "Não obtidos") || i >= n { continue; }
        let y = topo_de(i, faltam, n) - rola - 32.0;
        if y > 200.0 && y < t.r.h + 30.0 { t.diz(F24, 172.0, y, nome, TEXTO); }
    }
    for (i, &qual) in ordem.iter().enumerate() {
        let y = topo_de(i, faltam, n) - rola;
        if y < 40.0 || y > t.r.h + 10.0 { continue; }
        let foco = i == sel && na_lista;
        cartao(t, &v[qual], y, 1576.0 + rx);
        if foco {
            t.varrida(172.0, y, 1576.0 + rx, CARTAO, 12.0);
            t.anel_do_guia(166.0, y - 6.0, 1588.0 + rx, CARTAO + 12.0, 18.0, 23.0);
        }
        t.list.alvo_foco(172.0 * s, y * s, (1576.0 + rx) * s, CARTAO * s, foco, |ui, i| if let Some(de) = onde(ui) { ui.ps5.trofeus.botao = false; por_sel(ui, de, i); }, i);
    }
    t.list.recorte(false);
    risco(t, 1760.0 + rx, 186.0, t.r.h - 186.0, rola, topo_de(n - 1, faltam, n) + CARTAO + 86.0 - 186.0);

    if de != De::Recentes { botao_da_ordem(t, e.botao && e.menu.is_none()); }
    let dica = match de {
        De::Recentes => "[LB] [RB] Trocar de lista",
        De::Perfil => "[X] Atualizar   [MENU] Opções",
        De::Jogo if ui.screen == Screen::Detail => "[LT] [RT] Voltar ao jogo   [MENU] Opções",
        De::Jogo => "[MENU] Opções",
        De::Jogos => "",
    };
    if !e.detalhe && e.menu.is_none() { dicas(t, dica); }
    if e.abre[0] > 0.0 { menu_da_ordem(t, w, h); }
    if e.abre[1] > 0.0 { informacoes(t, &v[ordem[sel]], titulo, &c, w, h); }
    let y = topo_de(sel, faltam, n) - rola;
    menu_de_opcoes(t, de, y - 6.0, y + CARTAO + 6.0, w, h);
}

/// Um cartão de `w` de largura com o alto em `y`.
fn cartao(t: &mut Tela, f: &Trofeu, y: f32, w: f32) {
    let s = t.r.s;
    let taca = if f.oculto { 8 } else { f.taca.map_or(8, |k| if f.obtido { k } else { k + 4 }) };
    t.list.cartao_de_trofeu(172.0 * s, y * s, w * s, CARTAO * s, 12.0 * s, taca);
    arte(t, f, 204.0, y + 24.0, 118.0, Img::Oculto);
    // O fio que separa a descrição fica a 955 do começo; numa tela mais larga, os dois lados crescem.
    let sobra = (w - 1576.0) * 0.5;
    let fio = 1127.0 + sobra;
    let fraca = alpha(TEXTO, CLARO);
    let fim = fio - 35.0;
    let mut largo = fim - 354.0;
    if !f.quando.is_empty() {
        let dw = t.mede(F24, &f.quando);
        t.diz(F24, fim - dw, y + 46.0, &f.quando, fraca);
        largo -= dw + 24.0;
    }
    t.diz_ate(N29, 354.0, y + 46.0, if f.oculto { "Troféu oculto" } else { f.nome }, largo, BRANCO);
    let gs = if f.gs > 0 { format!("{} {}", f.gs, f.unidade) } else { String::new() };
    if !f.jogo.is_empty() {
        t.diz_ate(F24, 354.0, y + 86.0, f.jogo, fim - 354.0, fraca);
        com_fio(t, F24, 354.0, y + 126.0, f.origem, &gs, fraca);
    } else if !f.oculto {
        match f.taca {
            Some(k) => { no_meio(t, MINIS[k], 367.0, y + 87.0, 1.0); com_fio(t, F24, 391.0, y + 88.0, NOMES[k], &gs, fraca); }
            None => { t.diz(F24, 354.0, y + 88.0, &gs, fraca); }
        }
    }
    if let Some(r) = f.raridade {
        let (k, nome) = raro(r);
        no_meio(t, PIRAMIDES[k], 367.2, y + 125.5, 1.0);
        com_fio(t, F24, 391.0, y + 126.0, nome, &jogadores(r), fraca);
    }
    t.ret(fio - 1.0, y + 24.0, 2.0, 118.0, 0.0, alpha(BRANCO, 0.12));
    if !f.oculto {
        for (n, l) in t.quebra(F24, f.descricao, 556.0 + sobra, 3).iter().enumerate() { t.diz_ate(F24, 1160.0 + sobra, y + 46.0 + 34.0 * n as f32, l, 556.0 + sobra, fraca); }
    }
}

/// A imagem do troféu obtido; a do que falta é a placa com o cadeado, como no console.
fn arte(t: &mut Tela, f: &Trofeu, x: f32, y: f32, d: f32, placa: Img) {
    let s = t.r.s;
    if !f.obtido { return t.img(placa, x, y, d, d, 1.0); }
    if f.slot >= 0 { t.list.icon(x * s, y * s, d * s, d * s, f.slot as u32, 0.0); } else {
        t.ret(x, y, d, d, 0.0, argb(0xff393c45));
        t.icone(ic::TROFEU, x + d * 0.5, y + d * 0.5, d * 0.5, BRANCO);
    }
}

/// O disco à esquerda da lista. Em foco ele é branco, e diz o que faz.
fn botao_da_ordem(t: &mut Tela, foco: bool) {
    let s = t.r.s;
    t.ret(76.0, 236.0, 72.0, 72.0, 36.0, if foco { BRANCO } else { alpha(BRANCO, 0.10) });
    t.icone(ic::ORDEM, 112.0, 272.0, 36.0, if foco { ESCURO } else { BRANCO });
    if foco {
        t.anel_do_guia(71.0, 231.0, 82.0, 82.0, 41.0, 8.0);
        let p = if t.ui.motion.reduced { 1.0 } else { trecho(t.ui.ps5.foco_t, 0.6, 0.15) };
        let at = t.list.mark();
        let tw = t.mede(F24, "Ordenar");
        t.ret(164.0, 248.0, tw + 24.0, 48.0, 4.0, alpha(PRETO, 0.92));
        t.diz(F24, 176.0, 272.0, "Ordenar", TEXTO);
        t.list.shift_fade(at, 0.0, 0.0, p);
    }
    t.list.alvo_foco(76.0 * s, 236.0 * s, 72.0 * s, 72.0 * s, foco, |ui, _| ui.ps5.trofeus.botao = true, 0);
}

fn menu_da_ordem(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    let (e, s) = (&ui.ps5.trofeus, t.r.s);
    let p = e.abre[0];
    layout::alvos_cobrir();
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.45 * p), 0.0);
    let at = t.list.mark();
    t.icone(ic::ORDEM, 112.0, 272.0, 36.0, BRANCO);
    let largo = ORDENS.iter().map(|o| t.mede(F30, o)).fold(0.0, f32::max).max(405.0) + 120.0;
    t.corpo(164.0, 232.0, largo, 429.0, 6.0);
    t.diz(F24, 196.0, 270.0, "Ordenar por", alpha(TEXTO, CLARO));
    for (i, nome) in ORDENS.iter().enumerate() {
        let cy = 329.0 + 72.0 * i as f32;
        let foco = e.menu == Some(i);
        if i == e.ordem { t.icone(ic::CERTO, 216.0, cy, 26.0, BRANCO); }
        t.diz(F30, 252.0, cy, nome, TEXTO);
        if foco {
            t.varrida(166.0, cy - 41.0, largo - 4.0, 83.0, 4.0);
            t.anel_do_guia(166.0, cy - 41.0, largo - 4.0, 83.0, 4.0, 0.0);
        }
        t.list.alvo_foco(164.0 * s, (cy - 36.0) * s, largo * s, 72.0 * s, foco, |ui, i| ui.ps5.trofeus.menu = Some(i), i);
    }
    t.list.shift_fade(at, 0.0, 0.0, p);
}

/// O menu do botão Opções, logo abaixo do que está em foco (ou acima, sem lugar embaixo).
fn menu_de_opcoes(t: &mut Tela, de: De, de_cima: f32, de_baixo: f32, w: f32, h: f32) {
    let ui = t.ui;
    let (e, s) = (&ui.ps5.trofeus, t.r.s);
    let p = e.abre[2];
    if p <= 0.0 { return; }
    layout::alvos_cobrir();
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.45 * p), 0.0);
    let at = t.list.mark();
    let linhas = opcoes(de);
    let aberto = e.opcoes == Some(0);
    let explica = if aberto { t.quebra(F24, "Mostra automaticamente as informações de todos os troféus ocultos.", 410.0, 3) } else { Vec::new() };
    let extra = if aberto { 8.0 + 34.0 * explica.len() as f32 } else { 0.0 };
    let alto = 86.0 + 72.0 * (linhas.len() - 1) as f32 + extra;
    let (x, mw) = (1260.0 + t.r.w - 1920.0, 488.0);
    let y = if de_baixo + 18.0 + alto < t.r.h - 90.0 { de_baixo + 18.0 } else { (de_cima - 18.0 - alto).max(60.0) };
    t.corpo(x, y, mw, alto, 6.0);
    let mut cy = y + 43.0;
    for (i, nome) in linhas.iter().enumerate() {
        let foco = e.opcoes == Some(i);
        t.diz(F30, x + 34.0, cy, nome, TEXTO);
        let mut baixo = 36.0;
        if i == 0 {
            chave_clara(t, x + mw - 98.0, cy, ui.ps5_revelar);
            for (k, l) in explica.iter().enumerate() { t.diz(F24, x + 34.0, cy + 46.0 + 34.0 * k as f32, l, alpha(TEXTO, CLARO)); }
            baixo += extra;
        }
        if foco {
            t.varrida(x + 7.0, cy - 36.0, mw - 14.0, 36.0 + baixo, 4.0);
            t.anel_do_guia(x + 7.0, cy - 36.0, mw - 14.0, 36.0 + baixo, 4.0, 0.0);
        }
        t.list.alvo_foco(x * s, (cy - 36.0) * s, mw * s, (36.0 + baixo) * s, foco, |ui, i| ui.ps5.trofeus.opcoes = Some(i), i);
        cy += 36.0 + baixo;
    }
    t.list.shift_fade(at, 0.0, 0.0, p);
}

/// A chave das telas de troféus: cinza, com o botão branco.
fn chave_clara(t: &mut Tela, x: f32, cy: f32, ligada: bool) {
    t.ret(x, cy - 16.0, 64.0, 32.0, 16.0, alpha(BRANCO, if ligada { 0.45 } else { 0.18 }));
    t.ret(if ligada { x + 22.0 } else { x }, cy - 16.0, if ligada { 34.0 } else { 32.0 }, 32.0, 16.0, if ligada { BRANCO } else { argb(0xff9a9ca0) });
}

/* ------------------------------------------------------------------ */
/* O painel de informações                                             */
/* ------------------------------------------------------------------ */

/// Uma linha do painel: o desenho, o texto e, embaixo, o que ele é.
fn informacoes(t: &mut Tela, f: &Trofeu, jogo: &str, c: &Capa, w: f32, h: f32) {
    let ui = t.ui;
    let e = &ui.ps5.trofeus;
    let s = t.r.s;
    let p = e.abre[1];
    layout::alvos_cobrir();
    t.list.veu_de_controle(w, h, 0.455, p);
    let at = t.list.mark();
    let oculto = f.oculto && !e.revelado;
    let (x, y, pw, ph) = (84.0, 186.0, 652.0, t.r.h - 270.0);
    t.corpo(x, y, pw, ph, 14.0);
    t.diz(F24, 108.0, 235.0, "Informações", alpha(TEXTO, CLARO));

    // Cada peça some perto das bordas do painel, em vez de ser cortada.
    let rola = e.rola.0;
    let (de_cima, de_baixo) = (264.0, y + ph - 8.0);
    let vista = |de: f32, ate: f32| (((de - de_cima) / 26.0 + 1.0).clamp(0.0, 1.0)).min(((de_baixo - ate) / 26.0 + 1.0).clamp(0.0, 1.0));
    let meio = |t: &mut Tela, k: usize, cy: f32, v: &str, cor: crate::theme::Color| {
        let vw = t.mede(k, v).min(600.0);
        t.diz_ate(k, 410.0 - vw * 0.5, cy, v, 601.0, cor);
    };
    let at_arte = t.list.mark();
    arte(t, f, 318.0, 298.0 - rola, 184.0, Img::OcultoGrande);
    t.list.shift_fade(at_arte, 0.0, 0.0, vista(298.0 - rola + 60.0, 300.0));
    let mut cy = 535.0;
    let nome = if oculto { "Troféu oculto" } else { f.nome };
    meio(t, F30, cy - rola, nome, alpha(TEXTO, vista(cy - rola - 18.0, cy - rola + 18.0)));
    let descricao = if oculto { "" } else if f.descricao.is_empty() && f.oculto { "O jogo não conta como se consegue este troféu." } else { f.descricao };
    for l in t.quebra(F24, descricao, 580.0, 5) {
        cy += if cy == 535.0 { 54.0 } else { 34.0 };
        meio(t, F24, cy - rola, &l, alpha(TEXTO, CLARO * vista(cy - rola - 14.0, cy - rola + 14.0)));
    }
    cy += if cy == 535.0 { 96.0 } else { 75.0 };

    let status = if f.obtido { if f.quando.is_empty() { ("Obtido", "") } else { ("Obtido", f.quando.as_ref()) } } else { ("Não obtido", "") };
    let gs = if f.gs > 0 { format!("{} {}", f.gs, f.unidade) } else { String::new() };
    let mut linhas: Vec<(u8, &str, String, &str)> = vec![(0, status.0, status.1.to_string(), "Status")];
    match (f.taca, oculto) {
        (Some(_), true) => linhas.push((1, "Troféu oculto", String::new(), "Tipo")),
        (Some(k), _) => linhas.push((1, NOMES[k], gs, "Tipo")),
        _ if !gs.is_empty() && !oculto => linhas.push((4, "", gs, "Valor")),
        _ => {}
    }
    if let Some(r) = f.raridade { linhas.push((2, raro(r).1, jogadores(r), "Raridade")); }
    let de_onde = if f.jogo.is_empty() { jogo } else { f.jogo };
    if !de_onde.is_empty() { linhas.push((3, de_onde, String::new(), "Conjunto de troféus")); }
    if !f.origem.is_empty() { linhas.push((4, f.origem, String::new(), "Origem")); }
    let quantas = linhas.len();
    for (n, (qual, a, b, rotulo)) in linhas.iter().enumerate() {
        let ly = cy + 130.0 * n as f32 - rola;
        let v = vista(ly - 20.0, ly + 62.0);
        if v <= 0.0 { continue; }
        let at = t.list.mark();
        match *qual {
            1 => {
                let k = f.taca.unwrap_or(3);
                if oculto { no_meio(t, Img::PrataLista, 140.0, ly + 21.0, 0.35); } else { no_meio(t, DA_LISTA[k], 140.0, ly + 21.0, 1.0); }
            }
            2 => no_meio(t, PIRAMIDES_GRANDES[f.raridade.map_or(3, |r| raro(r).0)], 140.0, ly + 21.0, 1.0),
            3 if f.jogo.is_empty() => capa(t, c, 116.0, ly - 3.0, 48.0),
            _ => {}
        }
        if b.is_empty() { t.diz_ate(F30, 192.0, ly, a, 516.0, TEXTO); } else { com_fio(t, F30, 192.0, ly, a, b, TEXTO); }
        t.diz(F24, 192.0, ly + 46.0, rotulo, alpha(TEXTO, CLARO));
        t.list.shift_fade(at, 0.0, 0.0, v);
        if n + 1 < quantas { t.ret(192.0, ly + 85.0, 520.0, 2.0, 0.0, alpha(BRANCO, 0.10 * vista(ly + 60.0, ly + 90.0))); }
    }
    let fim = cy + 130.0 * (quantas - 1) as f32 + 78.0;
    e.fim.set((fim - de_baixo).max(0.0));
    risco(t, 721.0, 285.0, de_baixo - 285.0, rola, de_baixo - 285.0 + e.fim.get());
    if f.oculto {
        let (letra, dica) = (t.letra(N23), if e.revelado { "[X] Ocultar informações" } else { "[X] Mostrar informações ocultas" });
        let prova = t.list.mark();
        let dw = t.list.prompt(letra, ui, 0.0, 0.0, dica, BRANCO);
        t.list.apagar(prova);
        t.list.prompt(letra, ui, 723.0 * s - dw, ((t.r.h - 46.0) * s - letra.line_height * 0.5).round(), dica, BRANCO);
    }
    t.list.shift_fade(at, 0.0, 0.0, p);
}

/* ------------------------------------------------------------------ */
/* Todos os jogos                                                      */
/* ------------------------------------------------------------------ */

/// Os troféus obtidos de um jogo por taça, quando o serviço diz a raridade deles.
pub(crate) fn tacas_do_jogo(j: &Jogo) -> Option<[u32; 3]> {
    if !j.conquistas.iter().any(|c| c.raridade > 0.0) { return None; }
    let mut n = [0u32; 3];
    for k in j.conquistas.iter().filter(|c| c.obtida).filter_map(|c| taca_de(c.pct())) { if k > 0 { n[k - 1] += 1; } }
    Some(n)
}

/// A tela "Troféus" do console: o nível e os totais no alto, um jogo por linha.
pub(crate) fn jogos(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    let (p, s) = (&ui.perfil, t.r.s);
    let rx = t.r.w - 1920.0;
    let retro = p.aba == 1;
    let todos = p.jogos();
    let resumo = if retro {
        let mut r = Resumo { obtidos: todos.iter().map(|j| j.obtidas).sum(), tacas: [todos.iter().filter(|j| j.total > 0 && j.obtidas >= j.total).count() as u32, 0, 0, 0] };
        for t in todos.iter().filter_map(tacas_do_jogo) { for k in 0..3 { r.tacas[k + 1] += t[k]; } }
        r
    } else { ui.ps5.resumo.get().copied().unwrap_or_default() };

    /* ---------------- o alto, da direita para a esquerda ---------------- */
    let mut esquerda = 1822.0 + rx;
    if !todos.is_empty() {
        let grandes = [Img::PlatinaLista, Img::OuroGrande, Img::PrataGrande, Img::BronzeGrande];
        let mut cx = esquerda - t.mede(F24, &milhar(resumo.tacas[3])) - 39.0;
        for k in [3, 2, 1, 0] {
            no_meio(t, grandes[k], cx, 100.0, 1.0);
            t.diz(F24, cx + 39.0, 120.0, &milhar(resumo.tacas[k]), TEXTO);
            cx -= 168.0;
        }
        // `cx` parou uma coluna antes da platina.
        let meio = cx + 168.0 - 111.0;
        let total = milhar(resumo.obtidos);
        for (k, (cy, v, cor)) in [(82.0, "Total", alpha(TEXTO, CLARO)), (120.0, total.as_str(), TEXTO)].into_iter().enumerate() {
            let vw = t.mede(F24, v);
            t.diz(F24, meio - vw * 0.5, cy, v, cor);
            if k == 1 { esquerda = meio - vw.max(t.mede(F24, "Total")) * 0.5 - 50.0; }
        }
        // No lugar do nível da PSN, o placar da conta (no RetroAchievements, os pontos).
        let da_conta = p.dados.as_deref().map(|d| d.gamerscore.as_str()).filter(|g| !g.is_empty()).unwrap_or(&ui.gamerscore);
        let g = if retro { milhar(todos.iter().map(|j| j.gs).sum()) } else { da_conta.parse::<u32>().map(milhar).unwrap_or_else(|_| da_conta.to_string()) };
        if !g.is_empty() {
            let gx = esquerda - t.mede(F46, &g);
            t.diz(F46, gx, 101.0, &g, TEXTO);
            no_meio(t, Img::Nivel, gx - 50.0, 101.0, 1.0);
            esquerda = gx - 100.0;
        }
    }
    let titulo = if retro { "RetroAchievements" } else { "Troféus" };
    t.diz_ate(F46, 96.0, 105.0, titulo, esquerda - 96.0, TEXTO);
    recado_do_perfil(t, 96.0, 158.0);
    let dica = "[X] Atualizar   [MENU] Opções   [LB] [RB] Trocar de lista";
    if todos.is_empty() {
        let (titulo, frase) = match (retro, p.pct.is_some(), p.dados.as_ref()) {
            (_, true, _) => ("Baixando o seu perfil", "Os jogos aparecem aqui quando terminar."),
            (true, _, Some(d)) if d.retro_usuario.is_empty() => ("Nada para mostrar ainda", "Entre no RetroAchievements em Configurações, Emuladores, e aperte o botão de atualizar."),
            (true, _, _) => ("Nada para mostrar ainda", "Nenhum jogo com conquista no RetroAchievements."),
            (_, _, None) if ui.gamertag.is_none() => ("Nada para mostrar ainda", "Entre na conta do Xbox ou no RetroAchievements para ver os seus troféus."),
            _ => ("Nada para mostrar ainda", "Aperte o botão de atualizar para trazer o seu perfil."),
        };
        crate::ps5_telas::vazio(t, ic::TROFEU, titulo, frase);
        dicas(t, dica);
        return menu_de_opcoes(t, De::Jogos, 0.0, 331.0, w, h);
    }

    /* ---------------- os jogos ---------------- */
    let n = todos.len();
    let sel = sel(ui, De::Jogos).min(n - 1);
    let rola = ui.ps5.rola_trofeus.agora(ROLAR);
    let foco_aqui = ui.ps5.trofeus.opcoes.is_none();
    if rola > 0.5 { t.list.set_clip_band(178.0 * s, (t.r.h + 200.0) * s); t.list.recorte(true); }
    for (i, j) in todos.iter().enumerate() {
        let y = TOPO_DOS_JOGOS + JOGO * i as f32 - rola;
        if y < 20.0 || y > t.r.h { continue; }
        let foco = i == sel;
        um_jogo(t, j, y, rx, retro);
        if !foco && i + 1 != sel { t.ret(304.0, y + JOGO - 1.0, 1427.0 + rx, 2.0, 0.0, alpha(BRANCO, 0.10)); }
        if foco && foco_aqui {
            t.varrida(169.0, y + 2.0, 1582.0 + rx, 142.0, 4.0);
            t.anel_do_guia(166.0, y - 1.0, 1588.0 + rx, 148.0, 6.0, 0.0);
        }
        t.list.alvo_clique(166.0 * s, y * s, (1588.0 + rx) * s, JOGO * s, foco, |ui, i| por_sel(ui, De::Jogos, i), i);
    }
    t.list.recorte(false);
    risco(t, 1760.0 + rx, 186.0, t.r.h - 186.0, rola, JOGO * n as f32 + 86.0);
    dicas(t, dica);
    let y = TOPO_DOS_JOGOS + JOGO * sel as f32 - rola;
    menu_de_opcoes(t, De::Jogos, y, y + JOGO + 1.0, w, h);
}

fn um_jogo(t: &mut Tela, j: &Jogo, y: f32, rx: f32, retro: bool) {
    let p = &t.ui.perfil;
    let fatia = p.slot(&j.imagem);
    capa(t, &Capa::Fatia(fatia), 188.0, y + 26.0, 96.0);
    let completo = j.total > 0 && j.obtidas >= j.total;
    let largo = 1212.0 + rx - 304.0 - if completo { 130.0 } else { 40.0 };
    t.diz_ate(F30, 304.0, y + 51.0, &j.nome, largo, TEXTO);
    // A plaquinha do console, e ao lado o placar.
    let onde = if !j.plataforma.is_empty() { j.plataforma.as_str() } else if retro { "Retro" } else if j.x360 { "Xbox 360" } else { "Xbox" };
    let pw = (t.mede(L18, onde) + 28.0).max(76.0);
    t.ret(305.0, y + 82.0, pw, 32.0, 4.0, BRANCO);
    let tw = t.mede(L18, onde);
    t.diz(L18, 305.0 + (pw - tw) * 0.5, y + 98.0, onde, argb(0xff101114));
    let mut sub = format!("{} de {} {}", milhar(j.gs), milhar(j.gs_total), if retro { "pontos" } else { "G" });
    if let Some(g) = p.estimado(j) { sub += &format!("  ·  G estimado {}", milhar(g)); }
    t.diz_ate(F21, 305.0 + pw + 18.0, y + 98.0, &sub, largo - pw - 20.0, alpha(TEXTO, CLARO));

    if completo { no_meio(t, Img::PlatinaLista, 1140.0 + rx, y + 73.0, 1.0); }
    let pct = format!("{}%", j.porcento());
    let w = t.mede(F46, &pct);
    t.diz(F46, 1322.0 + rx - w, y + 67.0, &pct, TEXTO);
    fio_do_andamento(t, 1212.0 + rx, y + 102.0, j.porcento() as f32 / 100.0);
    match tacas_do_jogo(j) {
        Some(n) => for k in 0..3 {
            let cx = 1388.0 + rx + 128.0 * k as f32;
            no_meio(t, DA_LISTA[k + 1], cx, y + 73.0, 1.0);
            t.diz(F30, cx + 32.0, y + 83.0, &n[k].to_string(), TEXTO);
        },
        // Sem a raridade não há como saber as taças: vai o total.
        None => {
            no_meio(t, Img::OuroLista, 1388.0 + rx, y + 73.0, if j.obtidas > 0 { 1.0 } else { 0.35 });
            t.diz(F30, 1420.0 + rx, y + 83.0, &format!("{}/{}", milhar(j.obtidas), milhar(j.total)), TEXTO);
        }
    }
}

/// O andamento do download do perfil, ou o que deu errado.
pub(crate) fn recado_do_perfil(t: &mut Tela, x: f32, cy: f32) {
    let p = &t.ui.perfil;
    let recado = match p.pct {
        Some(pct) => format!("Baixando o perfil: {pct}%"),
        None if p.etapa.is_empty() => return,
        None => format!("O perfil não foi atualizado: {}", p.etapa),
    };
    t.diz_ate(F21, x, cy, &recado, 700.0, if p.pct.is_some() { alpha(TEXTO, 0.70) } else { AMARELO });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::AchievementRow;

    fn ui(n: usize) -> UiState {
        let mut ui = UiState { screen: Screen::Detail, tema: crate::temas::Tema::Ps5ish, detail_tab: 1, ..Default::default() };
        ui.achievements = (0..n).map(|k| AchievementRow {
            name: format!("T{k}"), description: "Faça.".into(), unlocked: k % 2 == 0, unlocked_on: if k % 2 == 0 { format!("{:02}/12/2026", k + 1) } else { String::new() },
            gamerscore: 10, secret: k == 1, icon: -1, raridade: Some([60.0, 2.0, 20.0, 12.0][k % 4]), ..Default::default()
        }).collect();
        ui
    }
    fn aperta(ui: &mut UiState, f: impl FnOnce(&mut Pending)) -> (Pending, Option<Pede>) {
        let mut p = Pending::default();
        f(&mut p);
        let pede = passo(ui, &mut p);
        (p, pede)
    }
    fn nomes(ui: &UiState, ordem: usize) -> Vec<String> {
        let v = itens(ui, De::Jogo);
        ordenados(&v, ordem).into_iter().map(|i| v[i].nome.to_string()).collect()
    }

    #[test]
    fn cada_ordem_poe_o_que_diz_no_alto() {
        let ui = ui(4);
        assert_eq!(nomes(&ui, 0), ["T0", "T1", "T2", "T3"]);
        assert_eq!(nomes(&ui, 1), ["T1", "T3", "T0", "T2"], "os que faltam primeiro, sem embaralhar");
        assert_eq!(nomes(&ui, 2), ["T1", "T3", "T2", "T0"], "do mais raro ao mais comum");
        assert_eq!(nomes(&ui, 3), ["T2", "T0", "T1", "T3"], "o mais recente primeiro, e os que faltam no fim");
        assert_eq!(nomes(&ui, 4), ["T1", "T2", "T3", "T0"], "ouro, prata, bronze");
        assert_eq!((dia("21/12/2026"), dia("2026-12-21"), dia("")), (20261221, 20261221, 0));
    }

    #[test]
    fn porcentagem_toda_zerada_nao_vira_ouro() {
        let mut ui = ui(4);
        ui.achievements.iter_mut().for_each(|a| a.raridade = Some(0.0));
        assert!(itens(&ui, De::Jogo).iter().all(|t| t.taca.is_none() && t.raridade.is_none()));
        ui.achievements[0].raridade = Some(40.0);
        assert_eq!(itens(&ui, De::Jogo)[1].taca, Some(1), "com a de alguém, o zero é de verdade");
    }

    #[test]
    fn o_oculto_so_mostra_o_nome_a_pedido() {
        let mut ui = ui(4);
        assert!(itens(&ui, De::Jogo)[1].oculto);
        ui.achievements[1].unlocked = true;
        assert!(!itens(&ui, De::Jogo)[1].oculto, "obtido não é oculto");
        ui.achievements[1].unlocked = false;
        ui.achievement_row = 1;
        aperta(&mut ui, |p| p.accept = true);
        assert!(ui.ps5.trofeus.detalhe);
        aperta(&mut ui, |p| p.favorite = true);
        assert!(ui.ps5.trofeus.revelado);
        let (p, _) = aperta(&mut ui, |p| p.back = true);
        assert!(!p.back && !ui.ps5.trofeus.detalhe && !ui.ps5.trofeus.revelado, "o B fecha o painel, e não a lista");
        // Pelo Opções, para todos, e fica gravado.
        aperta(&mut ui, |p| p.settings = true);
        assert_eq!(aperta(&mut ui, |p| p.accept = true).1, Some(Pede::Gravar));
        assert!(ui.ps5_revelar && !itens(&ui, De::Jogo)[1].oculto);
        aperta(&mut ui, |p| p.back = true);
        assert!(ui.ps5.trofeus.opcoes.is_none());
        assert!(aperta(&mut ui, |p| p.back = true).0.back, "sem nada aberto, o B é da tela de baixo");
    }

    #[test]
    fn a_ordem_abre_pelo_botao_da_esquerda() {
        let mut ui = ui(9);
        aperta(&mut ui, |p| p.down = 3);
        assert_eq!(ui.achievement_row, 3);
        aperta(&mut ui, |p| p.left = 1);
        aperta(&mut ui, |p| p.down = 1);
        assert_eq!((ui.ps5.trofeus.botao, ui.achievement_row), (true, 3), "no botão a lista não anda");
        aperta(&mut ui, |p| p.accept = true);
        aperta(&mut ui, |p| p.down = 9);
        assert_eq!(ui.ps5.trofeus.menu, Some(4), "para na última");
        aperta(&mut ui, |p| p.up = 2);
        aperta(&mut ui, |p| p.accept = true);
        assert_eq!((ui.ps5.trofeus.ordem, ui.ps5.trofeus.menu, ui.achievement_row), (2, None, 0));
        aperta(&mut ui, |p| p.right = 1);
        assert!(!ui.ps5.trofeus.botao);
        // A biblioteca se atualizou e o jogo mudou de lugar nela: a lista é a mesma.
        ui.detail = 7;
        chegar(&mut ui);
        assert_eq!(ui.ps5.trofeus.ordem, 2);
        // Sair e voltar começa na ordem do jogo.
        let (tela, aba) = (ui.screen, ui.detail_tab);
        (ui.screen, ui.detail_tab) = (Screen::Library, 0);
        chegar(&mut ui);
        (ui.screen, ui.detail_tab) = (tela, aba);
        chegar(&mut ui);
        assert_eq!(ui.ps5.trofeus.ordem, 0);
    }

    #[test]
    fn a_lista_rola_so_o_que_precisa_e_para_no_fim() {
        let mut ui = ui(20);
        let mut em = 0.0;
        let mut ve = |ui: &mut UiState, i: usize| { ui.achievement_row = i; em = rolagem(ui, em); topo_de(i, grupo(&itens(ui, De::Jogo), ui.ps5.trofeus.ordem), 20) - em };
        assert_eq!([0, 1, 2].map(|i| ve(&mut ui, i)), [236.0, 426.0, 616.0]);
        assert_eq!(ve(&mut ui, 3), 756.0, "daqui a lista rola");
        assert_eq!(ve(&mut ui, 2), 566.0, "voltar um não mexe nela");
        assert_eq!(ve(&mut ui, 19), 994.0 - 166.0, "o último encosta no fim");
        assert_eq!(ve(&mut ui, 0), 236.0);
        // Com os grupos, o primeiro cartão desce para caber o nome.
        ui.ps5.trofeus.ordem = 1;
        assert_eq!(ve(&mut ui, 0), 236.0 + 88.0);
        assert_eq!(topo_de(10, Some(10), 20) - topo_de(9, Some(10), 20), 190.0 + 88.0);
        assert_eq!((topo_de(0, Some(0), 5), topo_de(0, Some(5), 5)), (324.0, 324.0), "um grupo só, um nome só");
    }

    #[test]
    fn a_lista_vazia_deixa_os_botoes_para_a_tela() {
        let mut ui = ui(0);
        let (p, _) = aperta(&mut ui, |p| { p.accept = true; p.down = 1; });
        assert!(p.accept && p.down == 1);
        ui.tema = crate::temas::Tema::Xbox;
        assert_eq!(onde(&ui), None);
    }

    #[test]
    fn as_faixas_da_raridade_sao_as_do_console() {
        assert_eq!([0.1, 11.5, 43.2, 75.1].map(|p| raro(p).1), ["Ultra raro", "Muito raro", "Raro", "Comum"]);
    }
}
