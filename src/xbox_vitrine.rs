//! A loja do tema Xbox Series: o Catálogo com a cara da Microsoft Store do console.
//!
//! São quatro telas. A CASA (o destaque grande, os quatro blocos, os três botões e as
//! prateleiras que rolam embaixo), a LISTA (o painel do jogo em foco no alto e seis capas por
//! fileira), a LATERAL (a coluna de ícones que se abre em nomes, com o menu das ordens) e a
//! FICHA (a página do jogo, em partes que rolam na vertical: trailer, o jogo, detalhes,
//! capturas e avaliações).
//!
//! AS MEDIDAS são de 1920×1080, lidas das imagens que a Microsoft publicou da loja: a casa e a
//! lateral, da apresentação dela; a prateleira aberta e a lista, de telas inteiras em 1080p; a
//! ficha, da página da loja no site do Xbox.
//!
//! O que a tela mostra é do Tungsten: as listas são as ordens do Catálogo, o preço é o da
//! Steam, "Na biblioteca" é o jogo que a pessoa já tem, e o botão grande da ficha baixa.
//!
//! A NAVEGAÇÃO passa por `passo` antes do resto da biblioteca: ele gasta o que é da loja e
//! deixa seguir o que o laço já sabe fazer (abrir a ficha, a busca, os Downloads, o B que sai).

use super::{
    guia::{CONTROLE, ENGRENAGEM, ESTRELA, FECHAR, LIVROS, LUPA_LOJA, MEIA, PASSE, SACOLA, TACA, VAZIA},
    *,
};
use crate::{
    layout::{DetailAction, SettingsSection, HEADER_ITEMS},
    listas::Ordem,
    ps5ish::{D48, D80, M24, M26, M32, M40, N18},
    sources::GameInfo,
};
use std::cell::Cell;

/// Quantos jogos cada prateleira da casa mostra, e quantos se revezam no destaque.
const NA_PRATELEIRA: usize = 12;
const DESTAQUES: usize = 4;
/// As prateleiras da casa: a ordem, o nome grande e a linha em cima dele.
const PRATELEIRAS: [(Ordem, &str, &str); 5] = [
    (Ordem::Jogados, "Mais jogados agora", "O que estão jogando na Steam"),
    (Ordem::Lancamentos, "Jogos novos", "Acabaram de sair"),
    (Ordem::Populares, "Mais populares", "Os preferidos do público"),
    (Ordem::Metacritic, "Melhores notas", "Escolha da crítica"),
    (Ordem::Avaliacoes, "Mais bem avaliados", "Pela nota de quem jogou"),
];

const ABRIR: f32 = 0.18;
const VIRAR: f32 = 0.30;

/* ------------------------------------------------------------------ */
/* Estado                                                              */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pagina { #[default] Casa, Lista }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zona { #[default] Corpo, Lateral, Menu }

/// As partes da ficha, na ordem em que rolam.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Parte { Trailer, #[default] Jogo, Detalhes, Capturas, Avaliacoes }

#[derive(Clone, Debug)]
pub struct Loja {
    pagina: Pagina,
    zona: Zona,
    lateral: usize,
    menu: usize,
    /// 0 é o alto da casa; daí em diante, as prateleiras.
    linha: usize,
    /// O item do alto: 0 o destaque, 1 a 4 os blocos, 5 a 7 os botões.
    bloco: usize,
    colunas: [usize; PRATELEIRAS.len()],
    destaque: usize,
    roda: f32,
    /// Os jogos de cada lugar da casa (posições na biblioteca).
    destaques: Vec<u32>,
    blocos: Vec<u32>,
    prateleiras: Vec<(usize, Vec<u32>)>,
    /// Os números da Steam que a pessoa já tem.
    tenho: std::collections::HashSet<u32>,
    abre: Corrida,
    abre_menu: Corrida,
    rolagem: Corrida,
    pos: [Corrida; PRATELEIRAS.len()],
    /// A ficha.
    parte: Parte,
    botao: usize,
    foto: usize,
    parte_c: Corrida,
    foto_c: Corrida,
    partes: usize,
}

impl Default for Loja {
    fn default() -> Self {
        let zero = Corrida::em(0.0);
        Loja {
            pagina: Pagina::Casa, zona: Zona::Corpo, lateral: 1, menu: 0, linha: 0, bloco: 0, colunas: [0; PRATELEIRAS.len()], destaque: 0, roda: 0.0,
            destaques: Vec::new(), blocos: Vec::new(), prateleiras: Vec::new(), tenho: Default::default(),
            abre: zero, abre_menu: zero, rolagem: zero, pos: [zero; PRATELEIRAS.len()],
            parte: Parte::Jogo, botao: 0, foto: 0, parte_c: zero, foto_c: zero, partes: 0,
        }
    }
}

impl Loja {
    /// Muda quando o foco muda de lugar.
    pub(super) fn marca(&self) -> u64 {
        mistura(&[self.pagina as u64, self.zona as u64, self.lateral as u64, self.menu as u64, self.linha as u64, self.bloco as u64, self.destaque as u64,
            self.linha.checked_sub(1).and_then(|k| self.colunas.get(k)).copied().unwrap_or(0) as u64, self.parte as u64, self.botao as u64, self.foto as u64])
    }
    /// De volta ao começo, para a próxima visita.
    fn recomecar(&mut self) {
        (self.pagina, self.zona, self.linha, self.bloco, self.destaque, self.colunas) = (Pagina::Casa, Zona::Corpo, 0, 0, 0, [0; PRATELEIRAS.len()]);
        self.rolagem = Corrida::em(0.0);
        self.pos = [Corrida::em(0.0); PRATELEIRAS.len()];
    }
}

thread_local! {
    /// A grade é a da loja: quem pede a geometria (`xboxish::grade`) não tem o estado à mão.
    static GRADE: Cell<bool> = const { Cell::new(false) };
}
pub(super) fn grade_da_loja() -> bool { GRADE.with(Cell::get) }
pub(super) fn marcar_grade(ui: &UiState) { let v = na_loja(ui); GRADE.with(|g| g.set(v)); }

/// O Catálogo deste tema está na tela.
pub fn na_loja(ui: &UiState) -> bool {
    ui.tema == crate::temas::Tema::Xbox && ui.screen == Screen::Library && ui.source_filter == layout::ABA_CATALOGO
}
/// ...na casa, e não na lista (uma busca é sempre lista).
pub fn na_casa(ui: &UiState) -> bool { na_loja(ui) && ui.xbox.loja.pagina == Pagina::Casa && ui.query.is_empty() }

/// O jogo em foco na casa.
fn jogo_em_foco(l: &Loja) -> Option<u32> {
    match (l.linha, l.bloco) {
        (0, 0) => l.destaques.get(l.destaque).copied(),
        (0, b @ 1..=4) => l.blocos.get(b - 1).copied(),
        (0, _) => None,
        (k, _) => l.prateleiras.get(k - 1).and_then(|p| p.1.get(l.colunas[k - 1])).copied(),
    }
}

/// Os lugares da casa, refeitos com as listas e com a biblioteca.
pub fn montar(ui: &mut UiState, lib: &Library) {
    let hoje = crate::listas::hoje();
    let mut tenho = std::collections::HashSet::new();
    let mut vistos = std::collections::HashSet::new();
    let mut do_catalogo: Vec<(u32, u32)> = Vec::new();
    for i in 0..lib.len() {
        let id = lib.appid[i];
        if id == 0 { continue; }
        if lib.source[i] != Source::Catalogue { tenho.insert(id); continue; }
        if lib.cover_key(i).is_empty() || ui.listas.notas.get(&id).is_some_and(|n| n.adulto) || !vistos.insert(id) { continue; }
        do_catalogo.push((i as u32, id));
    }
    let melhores = |ordem: Ordem, n: usize| -> Vec<u32> {
        let mut v: Vec<(u32, u32)> = do_catalogo.iter().map(|&(i, id)| (ui.listas.valor(ordem, id, hoje), i)).filter(|p| p.0 > 0).collect();
        // O maior valor primeiro; no empate, a ordem da biblioteca.
        let chave = |p: &(u32, u32)| (std::cmp::Reverse(p.0), p.1);
        if v.len() > n { v.select_nth_unstable_by_key(n, chave); v.truncate(n); }
        v.sort_unstable_by_key(chave);
        v.into_iter().map(|p| p.1).collect()
    };
    let prateleiras: Vec<(usize, Vec<u32>)> = PRATELEIRAS.iter().enumerate().map(|(k, p)| (k, melhores(p.0, NA_PRATELEIRA))).filter(|p| !p.1.is_empty()).collect();
    // O destaque são os lançamentos comentados; os blocos, os mais jogados que não estão nele.
    // Sem as listas, os primeiros do catálogo: a casa nunca abre vazia com jogos nele.
    let resto = || do_catalogo.iter().map(|p| p.0);
    let mut destaques: Vec<u32> = Vec::new();
    for i in crate::console_layout::lista_da(ui, lib, Prateleira::Lancamentos, DESTAQUES * 2).into_iter().filter(|&i| lib.source[i as usize] == Source::Catalogue).chain(melhores(Ordem::Populares, DESTAQUES)).chain(resto()) {
        if destaques.len() == DESTAQUES { break; }
        if !destaques.contains(&i) { destaques.push(i); }
    }
    let mut blocos: Vec<u32> = Vec::new();
    for i in melhores(Ordem::Jogados, 12).into_iter().chain(melhores(Ordem::Metacritic, 12)).chain(resto()) {
        if blocos.len() == 4 { break; }
        if !blocos.contains(&i) && !destaques.contains(&i) { blocos.push(i); }
    }
    let l = &mut ui.xbox.loja;
    (l.prateleiras, l.destaques, l.blocos, l.tenho) = (prateleiras, destaques, blocos, tenho);
    arrumar(l);
}

/// O foco nunca num lugar que sumiu.
fn arrumar(l: &mut Loja) {
    l.linha = l.linha.min(l.prateleiras.len());
    l.destaque = l.destaque.min(l.destaques.len().saturating_sub(1));
    for (k, p) in l.prateleiras.iter().enumerate() { l.colunas[k] = l.colunas[k].min(p.1.len() - 1); }
}

/// Os jogos cuja capa a casa mostra perto de onde o foco está, para pedir à placa.
pub fn capas(ui: &UiState) -> Vec<u32> {
    if !na_casa(ui) { return Vec::new(); }
    let l = &ui.xbox.loja;
    let mut v: Vec<u32> = Vec::new();
    if l.linha == 0 { v.extend(l.destaques.iter().chain(&l.blocos)); }
    for p in l.prateleiras.iter().skip(l.linha.saturating_sub(1)).take(3) { v.extend(&p.1); }
    v
}

/// Os jogos cuja arte larga está à vista na casa.
pub fn artes(ui: &UiState) -> Vec<u32> {
    if !na_casa(ui) { return Vec::new(); }
    let l = &ui.xbox.loja;
    let mut v: Vec<u32> = Vec::new();
    let n = l.destaques.len();
    if l.linha <= 1 && n > 0 {
        v.extend([l.destaque, (l.destaque + 1) % n, (l.destaque + n - 1) % n].map(|k| l.destaques[k]));
        v.extend(&l.blocos);
    }
    let vizinhas = l.linha.saturating_sub(1)..(l.linha + 2).min(l.prateleiras.len() + 1);
    for k in vizinhas.filter(|&k| k > 0) {
        let (jogos, c) = (&l.prateleiras[k - 1].1, l.colunas[k - 1]);
        v.push(jogos[c]);
        if k == l.linha { v.extend(jogos.get(c + 1)); }
    }
    let mut vistos = std::collections::HashSet::new();
    v.retain(|i| vistos.insert(*i));
    v
}

/// As capturas à vista na ficha, de `info`: (posição, endereço).
pub fn capturas(ui: &UiState) -> Vec<(usize, String)> {
    let l = &ui.xbox.loja;
    if ui.screen != Screen::Detail || l.parte != Parte::Capturas { return Vec::new(); }
    let Some(i) = ui.detail_info.as_ref() else { return Vec::new() };
    (l.foto.saturating_sub(1)..(l.foto + 3).min(i.screenshots.len())).map(|k| (k, i.screenshots[k].clone())).collect()
}

/// A ficha da loja toca o vídeo ou mostra a captura só na parte deles.
pub fn quer_midia(ui: &UiState) -> bool { matches!(ui.xbox.loja.parte, Parte::Trailer | Parte::Capturas) }

/// Avança os tempos da loja. Devolve se algo ainda anda.
pub(super) fn animar(ui: &mut UiState, dt: f32, nova_ficha: bool) -> bool {
    marcar_grade(ui);
    let fora = no_inicio(ui) || (ui.screen == Screen::Library && ui.source_filter != layout::ABA_CATALOGO);
    if fora { ui.xbox.loja.recomecar(); }
    let partes = partes(ui);
    let reduzido = ui.motion.reduced;
    let l = &mut ui.xbox.loja;
    if nova_ficha { (l.parte, l.botao, l.foto, l.partes) = (Parte::Jogo, 0, 0, 0); }
    // A parte aberta sumiu (outra ficha chegou por cima): volta ao jogo.
    if !partes.contains(&l.parte) { l.parte = Parte::Jogo; }
    let parte = partes.iter().position(|p| *p == l.parte).unwrap_or(0) as f32;
    let alvos = [(l.zona != Zona::Corpo) as u8 as f32, (l.zona != Zona::Corpo && LATERAL[l.lateral].3 == Ir::Jogos) as u8 as f32, l.linha as f32 * ALTURA, parte, l.foto as f32];
    // As partes chegaram com as informações: a página não escorrega sozinha.
    let pula = reduzido || l.partes != partes.len();
    l.partes = partes.len();
    if pula { l.parte_c = Corrida::em(parte); l.foto_c = Corrida::em(l.foto as f32); }
    if reduzido {
        (l.abre, l.abre_menu, l.rolagem) = (Corrida::em(alvos[0]), Corrida::em(alvos[1]), Corrida::em(alvos[2]));
        for (c, &v) in l.pos.iter_mut().zip(&l.colunas) { *c = Corrida::em(v as f32); }
        return false;
    }
    let mut anda = l.abre.ir(alvos[0], dt, ABRIR);
    anda |= l.abre_menu.ir(alvos[1], dt, ABRIR);
    anda |= l.rolagem.ir(alvos[2], dt, VIRAR);
    anda |= l.parte_c.ir(alvos[3], dt, VIRAR);
    anda |= l.foto_c.ir(alvos[4], dt, 0.2);
    for (c, &v) in l.pos.iter_mut().zip(&l.colunas) { anda |= c.ir(v as f32, dt, 0.18); }
    anda
}

/* ------------------------------------------------------------------ */
/* Navegação                                                           */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ir { Buscar, Casa, Jogos, Aba(usize), Downloads, Fontes, Ajustes, Fechar }

/// A lateral: o nome, o ícone com a célula dele, a altura na tela e aonde leva.
const LATERAL: [(&str, (char, f32), f32, Ir); 11] = [
    ("Buscar", (LUPA_LOJA, 50.0), 156.0, Ir::Buscar),
    ("Início", (SACOLA, 42.0), 236.0, Ir::Casa),
    ("Jogos", (CONTROLE, 26.0), 315.0, Ir::Jogos),
    ("Clássicos", (icon::RESTORE, 27.0), 395.0, Ir::Aba(layout::ABA_CLASSICOS)),
    ("Recomp", (icon::REFRESH, 27.0), 474.0, Ir::Aba(recomp_screen::ABA)),
    ("Xbox", (PASSE, 34.0), 556.0, Ir::Aba(layout::ABA_XBOX)),
    ("Biblioteca", (LIVROS, 36.0), 652.0, Ir::Aba(0)),
    ("Downloads", (icon::DOWNLOAD, 27.0), 731.0, Ir::Downloads),
    ("Fontes", (icon::LINK, 27.0), 810.0, Ir::Fontes),
    ("Configurações", (ENGRENAGEM, 36.0), 891.0, Ir::Ajustes),
    ("FECHAR", (FECHAR, 42.0), 1000.0, Ir::Fechar),
];

/// Em que item da lateral a página está.
fn aberta(ui: &UiState) -> usize {
    if !ui.query.is_empty() { 0 } else if ui.xbox.loja.pagina == Pagina::Casa { 1 } else { 2 }
}

pub(super) fn gastar(p: &mut crate::Pending) {
    (p.up, p.down, p.left, p.right, p.wheel, p.pagina_cima, p.pagina_baixo) = (0, 0, 0, 0, 0.0, 0, 0);
    (p.accept, p.back, p.favorite, p.toggle_search, p.tab_prev, p.tab_next, p.filter_prev, p.filter_next) = (false, false, false, false, false, false, false, false);
}

/// O A num item do cabeçalho de sempre (Downloads, Configurações): o laço faz o resto.
pub(super) fn pelo_cabecalho(ui: &mut UiState, p: &mut crate::Pending, item: usize) {
    debug_assert!(item < HEADER_ITEMS);
    ui.xbox.loja.zona = Zona::Corpo;
    ui.focus = Focus::Header(item);
    p.accept = true;
}

fn abrir_lista(ui: &mut UiState, ordem: Ordem) {
    ui.ordem_catalogo = ordem;
    ui.query.clear();
    (ui.selected, ui.scroll, ui.foco_do_mouse) = (0, 0.0, false);
    (ui.xbox.loja.pagina, ui.xbox.loja.zona) = (Pagina::Lista, Zona::Corpo);
}

fn para_a_casa(ui: &mut UiState) {
    ui.query.clear();
    (ui.selected, ui.scroll, ui.foco_do_mouse) = (0, 0.0, false);
    (ui.xbox.loja.pagina, ui.xbox.loja.zona) = (Pagina::Casa, Zona::Corpo);
}

fn ir(ui: &mut UiState, p: &mut crate::Pending, onde: Ir) {
    ui.xbox.loja.zona = Zona::Corpo;
    match onde {
        Ir::Buscar => p.toggle_search = true,
        Ir::Casa => { para_a_casa(ui); (ui.xbox.loja.linha, ui.xbox.loja.bloco) = (0, 0); }
        Ir::Jogos => ui.xbox.loja.zona = Zona::Menu,
        Ir::Aba(n) => { ui.query.clear(); (ui.source_filter, ui.selected, ui.scroll, ui.focus) = (n, 0, 0.0, Focus::Grid); }
        Ir::Downloads => pelo_cabecalho(ui, p, layout::H_DOWNLOADS),
        Ir::Fontes => {
            ui.settings_section = SettingsSection::ALL.iter().position(|s| *s == SettingsSection::Fontes).unwrap_or(0);
            ui.settings_action = 0;
            pelo_cabecalho(ui, p, layout::H_SETTINGS);
        }
        Ir::Ajustes => pelo_cabecalho(ui, p, layout::H_SETTINGS),
        Ir::Fechar => { para_a_casa(ui); p.back = true; }
    }
}

/// O que o controle fez na loja. Roda antes do resto da biblioteca e a cada quadro.
pub fn passo(ui: &mut UiState, p: &mut crate::Pending, visiveis: &[u32]) {
    marcar_grade(ui);
    if !na_loja(ui) || ui.keyboard.is_some() || ui.seletor_console { return; }
    // Quem chega de outra aba traz o foco nas abas, que aqui não existem.
    if ui.focus != Focus::Grid { ui.focus = Focus::Grid; }
    let (cima, baixo, esq, dir) = (p.up as usize, p.down as usize, p.left as usize, p.right as usize);
    match ui.xbox.loja.zona {
        Zona::Lateral => {
            let (aceitar, voltar, buscar) = (p.accept, p.back, p.toggle_search);
            gastar(p);
            let l = &mut ui.xbox.loja;
            l.lateral = (l.lateral + baixo).min(LATERAL.len() - 1).saturating_sub(cima);
            let onde = LATERAL[l.lateral].3;
            if voltar { l.zona = Zona::Corpo; }
            else if buscar { ir(ui, p, Ir::Buscar); }
            else if aceitar { ir(ui, p, onde); }
            else if dir > 0 { l.zona = if onde == Ir::Jogos { Zona::Menu } else { Zona::Corpo }; }
            return;
        }
        Zona::Menu => {
            let (aceitar, voltar, buscar) = (p.accept, p.back, p.toggle_search);
            gastar(p);
            let l = &mut ui.xbox.loja;
            l.menu = (l.menu + baixo).min(Ordem::TODAS.len() - 1).saturating_sub(cima);
            let ordem = Ordem::TODAS[l.menu];
            if voltar || esq > 0 { l.zona = Zona::Lateral; }
            else if buscar { ir(ui, p, Ir::Buscar); }
            else if aceitar { abrir_lista(ui, ordem); }
            return;
        }
        Zona::Corpo => {}
    }
    if !na_casa(ui) {
        // A lista: as setas, o A, o X (ordenar), o Y e os gatilhos são os da grade de sempre.
        if p.back { gastar(p); para_a_casa(ui); return; }
        if esq > 0 && ui.selected % COLUNAS == 0 {
            p.left = 0;
            (ui.xbox.loja.zona, ui.xbox.loja.lateral, ui.foco_do_mouse) = (Zona::Lateral, aberta(ui), false);
        }
        // LB e RB passam de uma lista para a outra.
        let lado = p.tab_next as i32 - p.tab_prev as i32;
        (p.tab_next, p.tab_prev) = (false, false);
        if lado != 0 && ui.query.is_empty() {
            let n = Ordem::TODAS.len() as i32;
            let aqui = Ordem::TODAS.iter().position(|o| *o == ui.ordem_catalogo).unwrap_or(0) as i32;
            abrir_lista(ui, Ordem::TODAS[(aqui + lado).rem_euclid(n) as usize]);
        }
        return;
    }
    // A casa. O B e o Y seguem o caminho de sempre.
    let (aceitar, voltar, buscar, xis) = (p.accept, p.back, p.toggle_search, p.favorite);
    let lado = p.tab_next as i32 - p.tab_prev as i32;
    let mut pula = p.filter_next as i32 + p.pagina_baixo as i32 - p.filter_prev as i32 - p.pagina_cima as i32;
    ui.xbox.loja.roda += p.wheel;
    let dentes = ui.xbox.loja.roda.trunc();
    ui.xbox.loja.roda -= dentes;
    pula -= dentes as i32;
    gastar(p);
    (p.back, p.toggle_search) = (voltar, buscar);
    let l = &mut ui.xbox.loja;
    arrumar(l);
    if lado != 0 && l.linha == 0 && !l.destaques.is_empty() { l.destaque = (l.destaque as i32 + lado).rem_euclid(l.destaques.len() as i32) as usize; }
    if pula != 0 { l.linha = (l.linha as i32 + pula).clamp(0, l.prateleiras.len() as i32) as usize; }
    let mut sai = false;
    if l.linha == 0 {
        let desce = !l.prateleiras.is_empty();
        for _ in 0..cima { l.bloco = match l.bloco { 2 => 1, 3 => 2, 4..=6 => 0, 7 => 6, b => b }; }
        for _ in 0..esq { l.bloco = match l.bloco { 0 | 5 => { sai = true; l.bloco } 1 | 2 => 0, 3 => 4, 4 => 6, _ => 5 }; }
        for _ in 0..dir { l.bloco = match l.bloco { 0 => 1, 4 => 3, 5 => 6, 6 | 7 => 4, b => b }; }
        for _ in 0..baixo {
            if l.linha > 0 { l.linha = (l.linha + 1).min(l.prateleiras.len()); continue; }
            match l.bloco { 0 => l.bloco = 5, 1 => l.bloco = 2, 2 => l.bloco = 3, 6 => l.bloco = 7, _ if desce => l.linha = 1, _ => {} }
        }
    } else {
        let k = l.linha - 1;
        sai = esq > l.colunas[k];
        l.colunas[k] = l.colunas[k].saturating_add(dir).min(l.prateleiras[k].1.len() - 1).saturating_sub(esq);
        l.linha = (l.linha + baixo).min(l.prateleiras.len()).saturating_sub(cima);
        if xis && l.linha > 0 { let o = PRATELEIRAS[l.prateleiras[l.linha - 1].0].0; abrir_lista(ui, o); return; }
    }
    if sai { (ui.xbox.loja.zona, ui.xbox.loja.lateral) = (Zona::Lateral, aberta(ui)); return; }
    // O foco da grade acompanha: a ficha, a arte e as informações adiantadas são as dele.
    let l = &ui.xbox.loja;
    let foco = jogo_em_foco(l);
    if let Some(g) = foco {
        if visiveis.get(ui.selected) != Some(&g) { if let Some(at) = visiveis.iter().position(|&v| v == g) { ui.selected = at; } }
    }
    if !aceitar { return; }
    match (foco, l.linha, l.bloco) {
        (Some(g), ..) => p.accept = visiveis.get(ui.selected) == Some(&g),
        (None, 0, 5) => ir(ui, p, Ir::Buscar),
        (None, 0, 6) => ir(ui, p, Ir::Downloads),
        (None, 0, 7) => abrir_lista(ui, Ordem::Lancamentos),
        // Sem jogo nenhum no catálogo, o lugar do destaque leva às fontes.
        _ => ir(ui, p, Ir::Fontes),
    }
}

/// Só nas capturas (`--loja tela,a,b,c`): 0 a casa (linha, item), 1 a lista (ordem, jogo),
/// 2 a lateral (item), 3 o menu (item), 4 a ficha do destaque (parte, botão ou captura).
/// Na ficha, devolve o jogo que se quer ver.
pub fn por_captura(ui: &mut UiState, onde: &str) -> Option<u32> {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    let l = &mut ui.xbox.loja;
    match v(0) {
        0 => { l.linha = v(1); if v(1) == 0 { l.bloco = v(2); } else { l.colunas[(v(1) - 1).min(PRATELEIRAS.len() - 1)] = v(2); } arrumar(l); }
        1 => { abrir_lista(ui, Ordem::TODAS[v(1).min(5)]); ui.selected = v(2); }
        2 => (l.zona, l.lateral) = (Zona::Lateral, v(1).min(LATERAL.len() - 1)),
        3 => (l.zona, l.lateral, l.menu) = (Zona::Menu, 2, v(1).min(5)),
        _ => return l.blocos.get(v(3)).or(l.destaques.first()).copied(),
    }
    None
}
/// A casa já tem jogos para mostrar.
pub fn montada(ui: &UiState) -> bool { !ui.xbox.loja.blocos.is_empty() }
/// Só nas capturas: a parte da ficha e o botão (ou a captura) em foco nela.
pub fn parte_de_captura(ui: &mut UiState, onde: &str) {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    let l = &mut ui.xbox.loja;
    l.parte = [Parte::Jogo, Parte::Detalhes, Parte::Capturas, Parte::Avaliacoes, Parte::Trailer][v(1).min(4)];
    (l.botao, l.foto) = (v(2), if l.parte == Parte::Capturas { v(2) } else { 0 });
    sincronizar_midia(ui);
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

const LETREIRO: Color = argb(0xffc8c8c8);
const AMARELO: Color = argb(0xfffed300);
const PE: Color = argb(0xff2b2b2b);
/// O canto dos blocos da loja.
const R5: f32 = 5.0;
/// Quanto a página desce de uma prateleira para a outra.
const ALTURA: f32 = 888.0;

/// "125K", "1,4 mi": a conta de avaliações como cabe na caixa.
fn curto(n: u32) -> String {
    match n {
        1_000_000.. => format!("{},{} mi", n / 1_000_000, n / 100_000 % 10),
        10_000.. => format!("{}K", n / 1000),
        _ => n.to_string(),
    }
}

/// O console do jogo, ou nada quando ele é de PC. O jogo que também saiu para PC é de PC no
/// Catálogo: é a versão do computador que a loja oferece.
fn de_console(ui: &UiState, lib: &Library, i: usize) -> &'static str {
    if lib.tambem_pc[i] && ui.source_filter == layout::ABA_CATALOGO { "" } else { lib.plataforma[i] }
}

/// O primeiro gênero, em maiúsculas.
fn genero(i: &GameInfo) -> String { i.genres.split([',', ';', '·']).next().unwrap_or("").trim().to_uppercase() }

impl Tela<'_, '_, '_> {
    /// Uma letra desenhada menor do que está no atlas. Devolve a largura.
    pub(super) fn menor(&mut self, k: usize, fator: f32, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
        let (f, s) = (self.letra(k), self.r.s);
        let a = s / self.fonts.ps5_escala.max(0.01) * fator;
        let cabe = f.elide(t, max * self.fonts.ps5_escala / fator);
        self.list.text_scaled(f, (x * s).round(), (cy - guia::sobe(k) * fator) * s - f.line_height * a * 0.5, &cabe, cor, a);
        self.mede(k, &cabe) * fator
    }
    /// O título de uma página ou de uma prateleira aberta: 64.
    fn titulo64(&mut self, x: f32, cy: f32, t: &str, max: f32, cor: Color) { self.menor(D80, 0.8, x, cy, t, max, cor); }
    /// O foco da loja: o vão preto entre o bloco e o anel verde.
    fn foco_da_loja(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        let s = self.r.s;
        self.borda(x, y, w, h, 8.0, raio);
        self.list.bordered((x - 4.0) * s, (y - 4.0) * s, (w + 8.0) * s, (h + 8.0) * s, alpha(PRETO, 0.0), PRETO, 5.0 * s, (raio + 2.0) * s);
    }
    /// A arte larga do jogo no bloco; sem ela na placa, o meio da capa.
    fn cena(&mut self, lib: &Library, g: u32, x: f32, y: f32, w: f32, h: f32, forca: f32) {
        let s = self.r.s;
        let i = g as usize;
        match self.ui.loja_artes.get(&g) {
            Some(&v) if v >= 0 => self.list.hero(x * s, y * s, w * s, h * s, forca, 0.62, R5 * s, v),
            _ if lib.cover[i] >= 0 => {
                let at = self.list.mark();
                self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, R5 * s, 0.34);
                self.list.shift_fade(at, 0.0, 0.0, forca);
            }
            _ => self.ret(x, y, w, h, R5, alpha(argb(0xff24292c), forca)),
        }
    }
    /// As cinco estrelas da nota, com o centro da primeira em `x`.
    fn estrelas(&mut self, x: f32, cy: f32, passo: f32, d: f32, pct: u8, cor: Color) {
        let meias = (pct as f32 / 10.0).round() as i32;
        for k in 0..5 {
            let g = match meias - k * 2 { 2.. => ESTRELA, 1 => MEIA, _ => VAZIA };
            self.fino(g, x + k as f32 * passo, cy, d, cor);
        }
    }
    /// A caixa da nota e a pílula do gênero. `cheia`: o jeito da prateleira (caixa cinza); sem
    /// ela, o da lista (só o fio).
    fn nota_e_genero(&mut self, i: &GameInfo, x: f32, y: f32, cheia: bool) {
        let s = self.r.s;
        let cy = y + 20.0;
        let mut x = x;
        if i.reviews_total > 0 {
            let conta = curto(i.reviews_total);
            let (passo, d, ate) = if cheia { (28.0, 42.0, 161.0) } else { (20.5, 31.0, 118.0) };
            let w = ate + self.mede(M24, &conta) + 10.0;
            if cheia { self.ret(x, y, w, 40.0, 4.0, argb(0xff2b2e30)); } else { self.list.bordered(x * s, y * s, w * s, 40.0 * s, alpha(PRETO, 0.0), alpha(BRANCO, 0.45), (1.2 * s).max(1.0), R5 * s); }
            self.estrelas(x + if cheia { 22.0 } else { 19.5 }, cy, passo, d, i.reviews_pct, BRANCO);
            self.fala(M24, x + ate, cy, &conta, if cheia { BRANCO } else { LETREIRO });
            x += w + 17.0;
        }
        let g = genero(i);
        if g.is_empty() { return; }
        let lado = if cheia { 22.0 } else { 16.0 };
        let w = self.mede(M24, &g) + lado * 2.0;
        self.ret(x, y, w, 40.0, 20.0, if cheia { argb(0xff565a5e) } else { alpha(PRETO, 0.22) });
        self.fala(M24, x + lado, cy, &g, BRANCO);
    }
    /// O que o pé do bloco diz: que a pessoa já tem, o preço (com o desconto) ou o que o jogo é.
    /// Devolve a largura.
    fn valor(&mut self, lib: &Library, g: u32, k: usize, x: f32, cy: f32, max: f32) -> f32 {
        let i = g as usize;
        let id = lib.appid[i];
        if id > 0 && self.ui.xbox.loja.tenho.contains(&id) {
            let d = if k == M24 { 24.0 } else { 30.0 };
            self.fino(icon::CHECK, x + d * 0.42, cy, d, BRANCO);
            return d + 6.0 + self.fala_ate(k, x + d + 6.0, cy, "Na biblioteca", max - d - 6.0, BRANCO);
        }
        if let Some(p) = crate::precos::valendo(&self.ui.precos, id).filter(|p| !p.agora.is_empty()) {
            if p.desconto.is_empty() { return self.fala_ate(k, x, cy, &p.agora, max, BRANCO); }
            let w = self.fala_ate(k, x, cy, &p.agora, max, AMARELO);
            let bw = self.mede(M24, &p.desconto) + 14.0;
            if w + 12.0 + bw > max { return w; }
            self.ret(x + w + 12.0, cy - 14.0, bw, 28.0, 3.0, AMARELO);
            self.fala(M24, x + w + 19.0, cy, &p.desconto, argb(0xff141414));
            return w + 12.0 + bw;
        }
        let ano = self.ui.listas.notas.get(&id).map_or(0, |n| n.data / 10_000);
        let console = de_console(self.ui, lib, i);
        let t = if !console.is_empty() { console.to_string() } else if ano > 0 { ano.to_string() } else { String::new() };
        self.fala_ate(k, x, cy, &t, max, LETREIRO)
    }
    /// Uma captura da loja, inteira, da vaga `v` das artes largas.
    fn foto_da_loja(&mut self, v: i32, x: f32, y: f32, w: f32, h: f32) {
        let s = self.r.s;
        self.ret(x, y, w, h, R5, argb(0xff1c1f21));
        self.list.hero_inteira(x * s, y * s, w * s, h * s, R5 * s, v);
    }
    /// As dicas da loja, sem caixa e de uma cor só, terminando em `fim`. Com o controle do
    /// PlayStation, os desenhos dele.
    fn dicas_da_loja(&mut self, fim: f32, cy: f32, itens: &[(&str, &str)], cor: Color) {
        use crate::controller_glyphs::Family;
        let (ui, s) = (self.ui, self.r.s);
        let do_xbox = ui.controller_icons.resolve(ui.controller) != Family::PlayStation;
        let mut x = fim;
        for (n, (b, t)) in itens.iter().enumerate().rev() {
            x -= self.mede(M26, t);
            self.fala(M26, x, cy, t, cor);
            let direita = x + self.mede(M26, t);
            x -= 21.0;
            if do_xbox {
                self.list.bordered((x - 12.0) * s, (cy - 12.0) * s, 24.0 * s, 24.0 * s, alpha(cor, 0.0), cor, 1.6 * s, 12.0 * s);
                let lw = self.mede(N18, b) * 0.74;
                self.menor(N18, 0.74, x - lw * 0.5, cy, b, 40.0, cor);
            } else {
                let f = self.letra(R20);
                self.list.prompt(f, ui, (x - 13.0) * s, cy * s - f.line_height * 0.5, &format!("[{b}]"), cor);
            }
            let botao = crate::controller_glyphs::Button::parse(b);
            if let Some(b) = botao { self.list.alvo((x - 16.0) * s, (cy - 24.0) * s, (direita - x + 24.0) * s, 48.0 * s, layout::Gesto::Botao(b)); }
            x -= 12.0 + if n > 0 { 33.0 } else { 0.0 };
        }
    }
    /// O fundo: a arte do jogo em foco, desfocada, por baixo de um véu de `veu`.
    fn fundo_borrado(&mut self, w: f32, h: f32, veu: f32, forca: f32) {
        self.list.rect(0.0, 0.0, w, h, alpha(argb(0xff232427), forca), 0.0);
        self.list.hero_borrada(self.ui, 0.0, 0.0, w, h, forca);
        self.list.rect(0.0, 0.0, w, h, alpha(argb(0xff101112), veu * forca), 0.0);
    }
}

/* ------------------------------------------------------------------ */
/* Desenho                                                             */
/* ------------------------------------------------------------------ */

/// A loja inteira: a página, e a lateral por cima dela.
pub(super) fn desenhar(t: &mut Tela, lib: &Library, visiveis: &[u32], w: f32, h: f32) {
    marcar_grade(t.ui);
    let casa = na_casa(t.ui);
    let entra = if t.ui.motion.reduced { 1.0 } else { trecho(t.ui.xbox.tela_t, 0.0, 0.22) };
    if casa {
        t.list.ramp(0.0, 0.0, w, h, argb(0xff032524), argb(0xff090516), 0.0);
        t.list.shade_do_alto(0.0, 0.0, w, h * 0.5, alpha(PRETO, 0.25));
        let q = (t.ui.xbox.loja.rolagem.agora(VIRAR) / ALTURA).clamp(0.0, 1.0);
        if q > 0.0 { t.fundo_borrado(w, h, 0.80, q); }
    } else {
        t.fundo_borrado(w, h, 0.42, 1.0);
    }
    let at = t.list.mark();
    if casa { a_casa(t, lib); } else { lista(t, lib, visiveis); }
    if entra < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - entra) * 24.0 * t.r.s, entra); }
    lateral(t, casa);
}

/// Os retângulos do alto da casa, na ordem de `Loja::bloco`.
const LUGARES: [[f32; 4]; 8] = [
    [256.0, 56.0, 1067.0, 537.0],
    [1340.0, 56.0, 467.0, 260.0],
    [1340.0, 333.0, 467.0, 260.0],
    [1340.0, 609.0, 467.0, 261.0],
    [856.0, 609.0, 467.0, 261.0],
    [256.0, 609.0, 182.0, 261.0],
    [453.0, 609.0, 386.0, 123.0],
    [453.0, 747.0, 386.0, 123.0],
];

fn a_casa(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let (s, rh) = (t.r.s, t.r.h);
    let rola = l.rolagem.agora(VIRAR);
    let no_corpo = l.zona == Zona::Corpo;
    let ao_alto: fn(&mut UiState, usize) = |ui, i| (ui.xbox.loja.linha, ui.xbox.loja.bloco) = (0, i);

    /* ---------------- o alto ---------------- */
    if rola < ALTURA {
        // As prateleiras cobrem o alto ao subir: ele some um pouco antes de sair.
        let at = t.list.mark();
        for (b, &[x, y0, w, h]) in LUGARES.iter().enumerate() {
            let y = y0 - rola;
            let foco = no_corpo && l.linha == 0 && l.bloco == b;
            match b {
                0 => {
                    let g = l.destaques.get(l.destaque).copied().filter(|&g| (g as usize) < lib.len());
                    let meio = x + w * 0.5;
                    if let Some(g) = g {
                        t.ret(x, y, w, h, R5, PRETO);
                        t.cena(lib, g, x, y, w, h, 1.0);
                        t.list.shade(x * s, (y + h * 0.28) * s, w * s, h * 0.72 * s, PRETO, R5 * s);
                        let nome = lib.title(g as usize);
                        let nw = t.mede(D48, nome).min(w - 120.0);
                        t.fala_ate(D48, meio - nw * 0.5, y + 382.0, nome, w - 120.0, BRANCO);
                        let sub = if ui.listas.notas.get(&lib.appid[g as usize]).is_some_and(|n| n.data > 0) { "Chegou agora ao catálogo" } else { "Em destaque" };
                        let sw = t.mede(M26, sub);
                        t.fala(M26, meio - sw * 0.5, y + 436.0, sub, BRANCO);
                        let n = l.destaques.len();
                        if n > 1 {
                            let inicio = meio - (n - 1) as f32 * 8.0;
                            for k in 0..n {
                                let (d, cor) = if k == l.destaque { (8.0, BRANCO) } else { (8.0, alpha(BRANCO, 0.42)) };
                                t.ret(inicio + k as f32 * 16.0 - d * 0.5, y + 493.0 - d * 0.5, d, d, d * 0.5, cor);
                            }
                            for (nome, lado) in [("LB", -1.0), ("RB", 1.0f32)] {
                                let cx = meio + lado * ((n - 1) as f32 * 8.0 + 32.0);
                                t.list.bordered((cx - 12.0) * s, (y + 486.0) * s, 24.0 * s, 14.0 * s, alpha(BRANCO, 0.0), alpha(BRANCO, 0.7), 1.4 * s, 5.0 * s);
                                let lw = t.mede(N18, nome) * 0.5;
                                t.menor(N18, 0.5, cx - lw * 0.5, y + 493.0, nome, 40.0, alpha(BRANCO, 0.85));
                                let botao = if lado < 0.0 { crate::controller_glyphs::Button::LeftShoulder } else { crate::controller_glyphs::Button::RightShoulder };
                                t.list.alvo((cx - 20.0) * s, (y + 475.0) * s, 40.0 * s, 36.0 * s, layout::Gesto::Botao(botao));
                            }
                        }
                    } else {
                        t.ret(x, y, w, h, R5, argb(0xff1c2b30));
                        t.fino(SACOLA, meio, y + 200.0, 84.0, alpha(BRANCO, 0.8));
                        let (a, b) = if ui.catalogue_working { ("Buscando os jogos…", "As fontes estão chegando") } else { ("O catálogo está vazio", "Cadastre uma fonte de jogos para enchê-lo") };
                        let aw = t.mede(D48, a);
                        t.fala(D48, meio - aw * 0.5, y + 330.0, a, BRANCO);
                        let bw = t.mede(M26, b);
                        t.fala(M26, meio - bw * 0.5, y + 384.0, b, LETREIRO);
                    }
                }
                1..=4 => {
                    if let Some(&g) = l.blocos.get(b - 1).filter(|&&g| (g as usize) < lib.len()) {
                        t.ret(x, y, w, h, R5, PRETO);
                        t.cena(lib, g, x, y, w, h, 1.0);
                        t.list.shade(x * s, (y + h * 0.30) * s, w * s, h * 0.70 * s, PRETO, R5 * s);
                        let linhas = t.quebra(M26, lib.title(g as usize), w - 60.0, 2);
                        for (n, linha) in linhas.iter().enumerate() {
                            let lw = t.mede(M26, linha);
                            t.fala(M26, x + (w - lw) * 0.5, y + 214.0 - (linhas.len() - 1 - n) as f32 * 32.0, linha, BRANCO);
                        }
                    } else {
                        t.ret(x, y, w, h, R5, argb(0xff20262b));
                    }
                }
                5 => {
                    t.ret(x, y, w, h, R5, argb(0xff263c42));
                    t.fino(LUPA_LOJA, x + w * 0.5, y + 107.0, 62.0, BRANCO);
                    let lw = t.mede(M26, "BUSCAR");
                    t.fala(M26, x + (w - lw) * 0.5, y + 156.0, "BUSCAR", BRANCO);
                }
                _ => {
                    t.ret(x, y, w, h, R5, argb(0xff243139));
                    let (g, nome) = if b == 6 { (icon::DOWNLOAD, "DOWNLOADS") } else { (icon::TAG, "JOGOS NOVOS") };
                    t.fino(g, x + 47.0, y + 61.5, 32.0, LETREIRO);
                    t.fala(M26, x + 95.0, y + 62.0, nome, LETREIRO);
                    if b == 6 && ui.downloads_ativos > 0 {
                        let n = ui.downloads_ativos.to_string();
                        let nw = t.mede(M24, &n);
                        t.ret(x + w - nw - 46.0, y + 45.0, nw + 22.0, 34.0, 17.0, FOCO);
                        t.fala(M24, x + w - nw - 35.0, y + 62.0, &n, BRANCO);
                    }
                }
            }
            if foco { t.foco_da_loja(x, y, w, h, R5); }
            t.list.alvo_foco(x * s, y * s, w * s, h * s, foco, ao_alto, b);
        }
        let some = trecho(rola, 200.0, 600.0);
        if some > 0.0 { t.list.shift_fade(at, 0.0, 0.0, 1.0 - some); }
    }

    /* ---------------- as prateleiras ---------------- */
    for (j, (qual, jogos)) in l.prateleiras.iter().enumerate() {
        let y = ALTURA * (j + 1) as f32 - rola;
        if y > rh || y < -ALTURA { continue; }
        let p = (1.0 - (rola / ALTURA - (j + 1) as f32).abs()).clamp(0.0, 1.0);
        let (_, nome, sobre) = PRATELEIRAS[*qual];
        if p > 0.0 {
            t.titulo64(254.0, y + 152.0, nome, 1100.0, alpha(BRANCO, p));
            t.fala(M32, 256.0, y + 60.0, sobre, alpha(LETREIRO, 0.85 * p));
            t.dicas_da_loja(1808.0, y + 172.0, &[("X", "VER TUDO")], alpha(LETREIRO, 0.95 * p));
        }
        if p < 1.0 { t.fala(M32, 256.0, y + 55.0, nome, alpha(LETREIRO, 0.85 * (1.0 - p))); }
        let c = l.pos[j].agora(0.18).clamp(0.0, (jogos.len() - 1) as f32);
        let ty = y + mix(110.0, 235.0, p);
        for (k, &g) in jogos.iter().enumerate() {
            if g as usize >= lib.len() { continue; }
            let q = (1.0 - (k as f32 - c).abs()).max(0.0);
            let x = 254.0 + (k as f32 - c) * 288.0 + (k as f32 - c).clamp(0.0, 1.0) * 434.0;
            let (w, h) = (256.0 + 434.0 * q, 256.0 + 132.0 * q);
            if x > t.r.w || x + w < 200.0 { continue; }
            let foco = no_corpo && l.linha == j + 1 && l.colunas[j] == k;
            if q < 1.0 {
                t.ret(x, ty, 256.0, 352.0, R5, alpha(argb(0xff302d2b), 1.0 - q));
                t.valor(lib, g, M24, x + 17.0, ty + 290.0, 224.0);
            }
            if q < 1.0 { t.quadrada(lib, g as usize, x, ty, 256.0); }
            if q > 0.0 {
                t.ret(x, ty, w, h, R5, alpha(argb(0xff16181a), q));
                let da_grade = foco && ui.hero_slice >= 0;
                if da_grade { t.list.hero(x * s, ty * s, w * s, h * s, q, 0.62, R5 * s, ui.hero_slice); } else { t.cena(lib, g, x, ty, w, h, q); }
            }
            if p < 1.0 { t.ret(x, ty, w, mix(352.0, h, q), R5, alpha(argb(0xff101112), 0.45 * (1.0 - p))); }
            if foco { t.foco_da_loja(x, ty, w, h, R5); }
            t.list.alvo_foco(x * s, ty * s, w * s, mix(352.0, h, q) * s, foco, |ui, v| { ui.xbox.loja.linha = v / 100; ui.xbox.loja.colunas[v / 100 - 1] = v % 100; }, (j + 1) * 100 + k);
        }
        // O jogo em foco, embaixo do bloco grande.
        if p > 0.5 {
            let g = jogos[l.colunas[j].min(jogos.len() - 1)];
            if (g as usize) < lib.len() {
                let at = t.list.mark();
                t.menor(D48, 0.8333, 256.0, y + 692.0, lib.title(g as usize), 900.0, BRANCO);
                let info = ui.loja_info.as_ref().filter(|i| i.appid == lib.appid[g as usize] && i.appid > 0);
                if let Some(i) = info { t.nota_e_genero(i, 254.0, y + 735.0, true); }
                let vw = t.valor(lib, g, M32, 256.0, y + 822.0, 500.0);
                if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[g as usize]).filter(|p| !p.antes.is_empty() && !l.tenho.contains(&lib.appid[g as usize])) {
                    let aw = t.fala(M24, 256.0 + vw + 20.0, y + 824.0, &p.antes, alpha(LETREIRO, 0.75));
                    t.ret(256.0 + vw + 18.0, y + 823.0, aw + 4.0, 2.0, 0.0, alpha(LETREIRO, 0.75));
                }
                t.list.shift_fade(at, 0.0, 0.0, trecho(p, 0.5, 0.5));
            }
        }
    }
}

/// Quantas capas cabem numa fileira da lista, e onde ela fica.
pub(super) const COLUNAS: usize = 6;
const LX: f32 = 114.0;
const LY: f32 = 619.0;
const LP: (f32, f32) = (288.0, 344.0);

/// A geometria da lista, para a rolagem e a navegação do laço: a fileira em foco é sempre a de
/// cima, com a seguinte aparecendo embaixo dela.
pub(super) fn grade(width: f32, height: f32, count: usize) -> Grid {
    let s = regua(width, height).s;
    Grid { x: LX * s, y: LY * s, width: LP.0 * COLUNAS as f32 * s, height: LP.1 * s, columns: COLUNAS as u32, cell_w: LP.0 * s, cell_h: LP.1 * s, rows: (count as u32).div_ceil(COLUNAS as u32) }
}

fn lista(t: &mut Tela, lib: &Library, visiveis: &[u32]) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let (s, rh) = (t.r.s, t.r.h);
    let nome = if ui.query.is_empty() { ui.ordem_catalogo.nome().to_string() } else { format!("Resultados para “{}”", ui.query) };
    t.fala_ate(M26, 112.0, 75.5, &nome, 860.0, LETREIRO);
    // O sinal de que a lateral está recolhida.
    t.fino(FECHAR, 77.0, 47.0, 42.0, alpha(BRANCO, 0.72));
    t.ret(72.0, 72.5, 9.0, 1.6, 0.0, alpha(BRANCO, 0.72));
    t.ret(82.0, 68.0, 1.6, 10.0, 0.0, alpha(BRANCO, 0.72));
    t.fino(icon::CHEVRON, 78.4, 73.3, 9.0, alpha(BRANCO, 0.72));
    t.list.alvo_agir(52.0 * s, 24.0 * s, 50.0 * s, 62.0 * s, |ui, _| { ui.xbox.loja.lateral = aberta(ui); ui.xbox.loja.zona = Zona::Lateral; }, 0);

    let Some(&g) = visiveis.get(ui.selected).filter(|&&g| (g as usize) < lib.len()) else {
        let (a, b) = if !ui.query.is_empty() { ("Nada encontrado", "Tente outro nome ou menos letras.") }
            else if ui.catalogue_working { ("Buscando os jogos…", "As fontes estão chegando.") }
            else { ("O catálogo está vazio", "Cadastre uma fonte de jogos na lateral, em Fontes.") };
        t.fala(M40, 112.0, 138.0, a, BRANCO);
        t.fala(R26, 112.0, 200.0, b, LETREIRO);
        t.dicas_da_loja(1818.0, 562.0, &[("Y", "BUSCAR"), ("B", "VOLTAR")], BRANCO);
        return;
    };

    /* ---------------- o jogo em foco ---------------- */
    let i = g as usize;
    t.fala_ate(M40, 112.0, 138.0, lib.title(i), 900.0, BRANCO);
    let info = ui.loja_info.as_ref().filter(|f| f.appid == lib.appid[i] && f.appid > 0);
    if let Some(f) = info {
        t.nota_e_genero(f, 112.0, 192.0, false);
        for (n, linha) in t.quebra(R26, &f.description, 820.0, 4).iter().enumerate() { t.fala(R26, 112.0, 292.0 + n as f32 * 36.0, linha, BRANCO); }
    }
    let vw = t.valor(lib, g, M32, 114.0, 494.0, 560.0);
    if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| !p.antes.is_empty() && !l.tenho.contains(&lib.appid[i])) {
        let aw = t.fala(M24, 114.0 + vw + 18.0, 496.0, &p.antes, LETREIRO);
        t.ret(114.0 + vw + 16.0, 495.0, aw + 4.0, 2.0, 0.0, LETREIRO);
    }
    let [ix, iy, iw, ih] = [1070.0, 100.0, 740.0, 416.0];
    t.ret(ix, iy, iw, ih, R5, alpha(PRETO, 0.35));
    if ui.hero_slice < 0 && lib.cover[i] >= 0 && info.is_none_or(|f| !f.hero) {
        t.list.cover_fill_em(ix * s, iy * s, iw * s, ih * s, lib.cover[i] as u32, R5 * s, 0.34);
    }
    let _ = t.list.hero_art(ui, ix * s, iy * s, iw * s, ih * s, 1.0, 0.62, R5 * s);
    if ui.grid_preview == Some(ui.selected) && ui.media_ready {
        t.list.media(ix * s, iy * s, iw * s, ih * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, R5 * s);
    }
    let dicas: &[(&str, &str)] = if ui.query.is_empty() { &[("Y", "BUSCAR"), ("X", "ORDENAR")] } else { &[("Y", "BUSCAR DE NOVO"), ("B", "VOLTAR")] };
    t.dicas_da_loja(1818.0, 562.0, dicas, BRANCO);

    /* ---------------- as capas ---------------- */
    let total = visiveis.len();
    let vista = ui.motion.scroll.get(ui.scroll) / s;
    // O brilho do anel cabe; a fileira de cima, não.
    t.list.set_clip_band(599.0 * s, (rh + 10.0) * s);
    t.list.set_clip_feather(1.0, 1.0);
    t.list.recorte(true);
    let primeira = ((vista / LP.1).floor() as i32 - 1).max(0) as usize;
    let ultima = (((vista + rh - LY) / LP.1).ceil().max(0.0) as usize + 1).min(total.div_ceil(COLUNAS));
    let mut focado = None;
    for k in primeira * COLUNAS..(ultima * COLUNAS).min(total) {
        let i = visiveis[k] as usize;
        let (x, y) = (LX + (k % COLUNAS) as f32 * LP.0, LY + (k / COLUNAS) as f32 * LP.1 - vista);
        if y + 319.0 < 599.0 || y > rh { continue; }
        let foco = l.zona == Zona::Corpo && ui.focus == Focus::Grid && k == ui.selected;
        t.ret(x, y, 256.0, 319.0, R5, PE);
        t.quadrada(lib, i, x, y, 256.0);
        // O canto da capa é redondo só em cima.
        t.valor(lib, i as u32, M24, x + 17.0, y + 283.0, 222.0);
        t.andamento(lib, i, x, y, 256.0);
        t.list.alvo_foco(x * s, y * s, 256.0 * s, 319.0 * s, foco, |ui, i| { ui.xbox.loja.zona = Zona::Corpo; ui.focus = Focus::Grid; ui.selected = i; ui.foco_do_mouse = true; }, k);
        if foco { focado = Some((x, y)); }
    }
    if let Some((x, y)) = focado { t.foco_da_loja(x, y, 256.0, 319.0, R5); }
    t.list.recorte(false);
}

/// A coluna da esquerda, recolhida em ícones ou aberta em nomes, e o menu das ordens.
fn lateral(t: &mut Tela, casa: bool) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let (s, rh) = (t.r.s, t.r.h);
    let p = l.abre.agora(ABRIR);
    // Na lista a coluna não aparece recolhida: ela entra por inteiro.
    if !casa && p <= 0.0 { return; }
    let m = l.abre_menu.agora(ABRIR);
    let w = if casa { mix(216.0, 398.0, p) } else { 398.0 };
    let dx = if casa { 0.0 } else { (p - 1.0) * 398.0 };
    let ao_item: fn(&mut UiState, usize) = |ui, i| (ui.xbox.loja.zona, ui.xbox.loja.lateral) = (Zona::Lateral, i);
    let at = t.list.mark();
    if p > 0.0 { t.list.rect((w + dx) * s, 0.0, (t.r.w - w) * s, rh * s, alpha(PRETO, 0.18 * p), 0.0); }

    if m > 0.0 {
        let mx = w - (1.0 - m) * 120.0;
        let am = t.list.mark();
        t.ret(mx, 0.0, 400.0, rh, 0.0, argb(0xf72b2d32));
        for (k, o) in Ordem::TODAS.iter().enumerate() {
            let y = 123.0 + 80.0 * k as f32;
            let foco = l.zona == Zona::Menu && l.menu == k;
            t.ret(mx + 32.0, y, 336.0, 63.0, 4.0, argb(0xff46484c));
            t.fala_ate(M26, mx + 64.0, y + 31.5, o.nome(), 290.0, if foco { BRANCO } else { LETREIRO });
            if foco { t.foco_da_loja(mx + 32.0, y, 336.0, 63.0, 4.0); }
            t.list.alvo_foco((mx + 32.0) * s, y * s, 336.0 * s, 63.0 * s, foco, |ui, i| (ui.xbox.loja.zona, ui.xbox.loja.menu) = (Zona::Menu, i), k);
        }
        t.list.shift_fade(am, 0.0, 0.0, m);
    }

    t.ret(0.0, 0.0, w, rh, 0.0, argb(0xff222423));
    t.list.ramp(w * s, 0.0, 14.0 * s, rh * s, alpha(PRETO, 0.30), alpha(PRETO, 0.0), 0.0);
    t.avatar(84.0, 52.0, 48.0);
    if p > 0.0 { t.fala_ate(M24, 150.0, 77.0, ui.gamertag.as_deref().unwrap_or("Catálogo"), 225.0, alpha(BRANCO, p)); }
    t.ret(64.0, 602.0, mix(88.0, 288.0, p), 2.0, 0.0, argb(0xff8c8e8e));
    let aqui = if l.zona == Zona::Corpo { aberta(ui) } else { l.lateral };
    for (k, &(nome, (g, d), y, onde)) in LATERAL.iter().enumerate() {
        let foco = l.zona == Zona::Lateral && l.lateral == k;
        let cor = if k == aqui { BRANCO } else { argb(0xffb4b6b6) };
        if k == aqui { t.ret(58.0, y - 23.0, 4.0, 46.0, 2.0, BRANCO); }
        t.fino(g, 107.0, y, d, cor);
        if p > 0.0 {
            t.fala(if onde == Ir::Fechar { M24 } else { M26 }, 137.0, y, nome, alpha(cor, p));
            if onde == Ir::Downloads && ui.downloads_ativos > 0 {
                let ww = t.mede(M26, nome);
                t.fala(M26, 137.0 + ww + 12.0, y, &format!("· {}", ui.downloads_ativos), alpha(cor, p));
            }
        }
        if onde == Ir::Fechar && p < 1.0 {
            t.fino(icon::CHEVRON, 132.0, y, 16.0, alpha(cor, 1.0 - p));
        }
        if foco { t.foco_da_loja(76.0, y - 32.0, 300.0, 64.0, 4.0); }
        t.list.alvo_foco(40.0 * s, (y - 38.0) * s, (w - 60.0) * s, 76.0 * s, foco, ao_item, k);
    }
    if dx != 0.0 { t.list.shift_fade(at, dx * s, 0.0, p.max(0.0)); }
}

/* ------------------------------------------------------------------ */
/* A ficha                                                             */
/* ------------------------------------------------------------------ */

impl Parte {
    fn nome(self) -> &'static str {
        match self { Parte::Trailer => "Trailer", Parte::Jogo => "Visão geral", Parte::Detalhes => "Detalhes", Parte::Capturas => "Capturas de tela", Parte::Avaliacoes => "Notas e avaliações" }
    }
}

/// As partes que esta ficha tem.
fn partes(ui: &UiState) -> Vec<Parte> {
    let mut v = Vec::with_capacity(5);
    let Some(i) = ui.detail_info.as_ref() else { return vec![Parte::Jogo] };
    if !i.trailer.is_empty() { v.push(Parte::Trailer); }
    v.extend([Parte::Jogo, Parte::Detalhes]);
    if !i.screenshots.is_empty() { v.push(Parte::Capturas); }
    if i.reviews_total > 0 || i.metacritic > 0 { v.push(Parte::Avaliacoes); }
    v
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Botao { Acao(usize, DetailAction), Trailer, Conquistas }

/// Os botões da ficha: as ações de sempre e os atalhos dela.
fn botoes(ui: &UiState) -> Vec<Botao> {
    let mut v: Vec<Botao> = DetailAction::visible_com(ui.detail_ajustavel, ui.detail_apagavel, ui.detail_atualizacao.is_some()).into_iter().enumerate().map(|(n, a)| Botao::Acao(n, a)).collect();
    if ui.detail_info.as_ref().is_some_and(|i| !i.trailer.is_empty()) { v.push(Botao::Trailer); }
    if conquistas(ui) > 0 { v.push(Botao::Conquistas); }
    v
}

fn conquistas(ui: &UiState) -> usize {
    if ui.achievements.is_empty() { ui.detail_info.as_ref().map_or(0, |i| i.achievements_total as usize) } else { ui.achievements.len() }
}

/// O item da galeria que o laço busca é o da parte aberta.
fn sincronizar_midia(ui: &mut UiState) {
    let trailer = ui.detail_info.as_ref().is_some_and(|i| !i.trailer.is_empty()) as usize;
    match ui.xbox.loja.parte {
        Parte::Trailer => ui.media_index = 0,
        Parte::Capturas => ui.media_index = trailer + ui.xbox.loja.foto,
        _ => {}
    }
}

/// Os direcionais na ficha da loja. `true`: o gesto foi daqui.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool) -> bool {
    let partes = partes(ui);
    if ui.ps5.zoom && (cima > 0 || baixo > 0) { ui.ps5.zoom = false; }
    let aqui = partes.iter().position(|p| *p == ui.xbox.loja.parte).unwrap_or(0);
    let vai = (aqui + baixo as usize).min(partes.len() - 1).saturating_sub(cima as usize);
    ui.xbox.loja.parte = partes[vai];
    ui.ps5.secao = 0;
    let andou = cima + baixo + esquerda + direita > 0;
    let botoes = botoes(ui);
    let fotos = ui.detail_info.as_ref().map_or(0, |i| i.screenshots.len());
    let l = &mut ui.xbox.loja;
    l.botao = l.botao.min(botoes.len() - 1);
    l.foto = l.foto.min(fotos.saturating_sub(1));
    match l.parte {
        Parte::Jogo => {
            if esquerda + direita > 0 { ui.apagar_armado = false; }
            l.botao = (l.botao + direita as usize).min(botoes.len() - 1).saturating_sub(esquerda as usize);
            match botoes[l.botao] {
                // O A numa ação de sempre segue o caminho dela.
                Botao::Acao(n, _) => { ui.detail_action = n; return andou; }
                _ if !aceitar || andou => return true,
                Botao::Trailer => l.parte = Parte::Trailer,
                Botao::Conquistas => (ui.detail_tab, ui.achievement_row) = (1, 0),
            }
        }
        Parte::Capturas => {
            l.foto = (l.foto + direita as usize).min(fotos.saturating_sub(1)).saturating_sub(esquerda as usize);
            if aceitar { ui.ps5.zoom = !ui.ps5.zoom; }
        }
        Parte::Trailer => if aceitar { ui.ps5.zoom = !ui.ps5.zoom; },
        _ => {}
    }
    sincronizar_midia(ui);
    true
}

/// A página do jogo da loja, com tudo o que rola nela.
pub(super) fn ficha(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let s = t.r.s;
    let partes = partes(ui);
    let aqui = partes.iter().position(|p| *p == l.parte).unwrap_or(0);
    let pos = l.parte_c.agora(VIRAR);
    let no_jogo = partes.iter().position(|p| *p == Parte::Jogo).unwrap_or(0) as f32;
    let longe = (pos - no_jogo).abs().min(1.0);

    /* ---------------- o fundo ---------------- */
    arte(t, w, h);
    if longe < 1.0 {
        // A esquerda e o pé no preto: a arte respira à direita.
        t.list.ramp(0.0, 0.0, w * 0.66, h, alpha(PRETO, 0.90), alpha(PRETO, 0.0), 0.0);
        t.list.shade(0.0, h * 0.42, w, h * 0.58, alpha(PRETO, 0.94), 0.0);
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.20), 0.0);
    }
    if longe > 0.0 { t.fundo_borrado(w, h, 0.74, longe); }
    let zoom = ui.xbox.zoom_c.agora(0.2);
    let video = ui.media_ready && quer_midia(ui);
    let no_trailer = partes.iter().position(|p| *p == Parte::Trailer).map_or(0.0, |k| (1.0 - (pos - k as f32).abs()).max(0.0));
    if no_trailer > 0.0 {
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, no_trailer), 0.0);
        if video && l.parte == Parte::Trailer { t.list.media(0.0, 0.0, w, h, no_trailer * ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 0.0); }
        t.list.shade_do_alto(0.0, 0.0, w, 260.0 * s, alpha(PRETO, 0.7 * no_trailer * (1.0 - zoom)));
        t.list.shade(0.0, h * 0.72, w, h * 0.28, alpha(PRETO, 0.8 * no_trailer * (1.0 - zoom)), 0.0);
    }

    /* ---------------- a parte aberta, e a que está saindo ---------------- */
    let at = t.list.mark();
    for (k, &p) in partes.iter().enumerate() {
        let d = k as f32 - pos;
        if d.abs() >= 0.999 { continue; }
        let m = t.list.mark();
        match p {
            Parte::Jogo => o_jogo(t, lib, jogo),
            Parte::Trailer => t.titulo64(110.0, 150.0, p.nome(), 1200.0, BRANCO),
            Parte::Detalhes => detalhes(t, lib, jogo),
            Parte::Capturas => as_capturas(t),
            Parte::Avaliacoes => avaliacoes(t),
        }
        t.list.shift_fade(m, 0.0, d * 420.0 * s, (1.0 - d.abs() * 1.8).max(0.0));
    }

    /* ---------------- os nomes das vizinhas e os pontos ---------------- */
    let chegou = 1.0 - ((aqui as f32 - pos).abs() * 2.0).min(1.0);
    let na_ficha = l.parte == Parte::Jogo;
    let nome = |t: &mut Tela, k: usize, cy: f32, forca: f32| {
        let cor = alpha(LETREIRO, forca * chegou);
        let nw = if na_ficha { t.menor(D48, 0.75, 99.0, cy, partes[k].nome(), 700.0, cor) } else { t.fala_ate(M32, 112.0, cy, partes[k].nome(), 700.0, cor) };
        t.list.alvo_agir(90.0 * s, (cy - 28.0) * s, (nw + 30.0) * s, 56.0 * s, |ui, k| { if let Some(&p) = self::partes(ui).get(k) { ui.xbox.loja.parte = p; sincronizar_midia(ui); } }, k);
    };
    let [antes, depois, outra] = if na_ficha { [80.0, 964.0, 1025.0] } else { [57.0, 945.0, 1008.0] };
    if aqui > 0 { nome(t, aqui - 1, antes, 0.80); }
    if aqui + 1 < partes.len() { nome(t, aqui + 1, depois, 0.92); }
    if aqui + 2 < partes.len() { nome(t, aqui + 2, outra, 0.62); }
    for k in 0..partes.len() {
        let foco = k == aqui;
        let d = if foco { 7.0 } else { 4.0 };
        t.ret(53.0 - d * 0.5, 52.0 + k as f32 * 14.0 - d * 0.5, d, d, d * 0.5, if foco { BRANCO } else { alpha(BRANCO, 0.45) });
    }
    if !na_ficha {
        // De que jogo é a página: a capa e o nome, no canto do alto.
        let lw = t.mede(M24, lib.title(jogo)).min(640.0);
        t.fala_ate(M24, 1744.0 - lw, 69.0, lib.title(jogo), 640.0, alpha(LETREIRO, longe));
        if longe > 0.5 { t.quadrada(lib, jogo, 1759.0, 43.0, 51.0); }
    }
    if zoom > 0.0 { t.list.shift_fade(at, 0.0, 0.0, 1.0 - zoom); }
    if zoom > 0.001 && video && l.parte == Parte::Capturas {
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, zoom), 0.0);
        t.list.media(0.0, 0.0, w, h, zoom, 0.5, 0.0);
    }
    if zoom > 0.5 { t.dicas(if l.parte == Parte::Capturas { "[A] Sair da tela cheia   [LB] [RB] Trocar" } else { "[A] Sair da tela cheia" }); }
}

fn o_jogo(t: &mut Tela, lib: &Library, jogo: usize) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let (s, rw) = (t.r.s, t.r.w);
    let info = ui.detail_info.as_ref();
    let nome = lib.title(jogo);
    // O nome cabe numa linha até 1180; maior que isso, desce para 64 ou 48.
    let cheio = t.mede(D80, nome);
    let (k, f) = if cheio <= 1180.0 { (D80, 1.0) } else if cheio * 0.8 <= 1300.0 { (D80, 0.8) } else { (D48, 1.0) };
    t.menor(k, f, 99.0, 324.0, nome, 1420.0, BRANCO);

    /* ---------------- o estúdio, o gênero e a nota ---------------- */
    let mut x = 99.0;
    let ponto = |t: &mut Tela, x: &mut f32| if *x > 100.0 { t.ret(*x + 21.0, 413.0, 6.0, 6.0, 3.0, LETREIRO); *x += 48.0; };
    if let Some(i) = info {
        let de = if i.publishers.is_empty() { &i.developers } else { &i.publishers };
        let gen = i.genres.split([',', ';', '·']).next().unwrap_or("").trim();
        for parte in [de.as_str(), gen].into_iter().filter(|p| !p.is_empty()) {
            ponto(t, &mut x);
            x += t.fala_ate(M32, x, 416.0, parte, 460.0, LETREIRO);
        }
        if i.reviews_total > 0 {
            ponto(t, &mut x);
            t.estrelas(x + 13.0, 415.0, 33.0, 46.0, i.reviews_pct, LETREIRO);
            t.fala(M32, x + 168.0, 416.0, &curto(i.reviews_total), LETREIRO);
        }
    }

    /* ---------------- os selos ---------------- */
    let mut x = 99.0;
    let mut selo = |t: &mut Tela, verde: bool, g: Option<(char, f32)>, txt: &str, nome: &str| {
        let w = if verde { 73.0 } else { 49.0 };
        t.ret(x, 486.0, w, 47.0, 4.0, if verde { argb(0xff138613) } else { argb(0xff4a4c58) });
        match g {
            Some((g, d)) => t.fino(g, x + w * 0.5, 509.5, d, BRANCO),
            None => { let tw = t.mede(M26, txt); t.fala(M26, x + (w - tw) * 0.5, 510.0, txt, BRANCO); }
        }
        x += w + 9.0 + t.fala_ate(M24, x + w + 9.0, 509.0, nome, 360.0, BRANCO) + 60.0;
    };
    let plataforma = de_console(ui, lib, jogo);
    if plataforma.is_empty() { selo(t, true, None, "PC", "Pronto para o Windows"); } else { selo(t, true, Some((CONTROLE, 34.0)), "", plataforma); }
    if info.is_some_and(|i| i.controller > 0) { selo(t, false, Some((CONTROLE, 28.0)), "", if info.is_some_and(|i| i.controller == 2) { "Feito para o controle" } else { "Aceita controle em parte" }); }
    let n = conquistas(ui);
    if n > 0 { selo(t, false, Some((TACA, 30.0)), "", &format!("{n} conquistas")); }

    let texto = info.map_or("", |i| i.description.as_str());
    for (n, linha) in t.quebra(R26, texto, 1115.0, 2).iter().enumerate() { t.fala(R26, 99.0, 593.0 + n as f32 * 36.0, linha, BRANCO); }

    /* ---------------- os botões ---------------- */
    let a = layout::acoes_ficha(lib, jogo, ui);
    let mut x = 99.0;
    for (n, b) in botoes(ui).into_iter().enumerate() {
        let foco = l.parte == Parte::Jogo && ui.detail_tab == 0 && l.botao == n;
        let y = 736.0;
        let chapa = argb(0xf22a2b30);
        let (bw, dica) = match b {
            Botao::Acao(0, _) => {
                let nome = a.rotulo.to_uppercase();
                let versoes = ui.detail_options.len();
                let sub = if let Some(f) = a.fracao { format!("{}%", (f.clamp(0.0, 1.0) * 100.0).round()) }
                    else if versoes > 0 { format!("{versoes} {}", if versoes == 1 { "versão" } else { "versões" }) }
                    else { String::new() };
                let bw = (t.mede(M26, &nome).max(t.mede(M24, &sub)) + 66.0).max(196.0);
                t.ret(x, y, bw, 100.0, R5, chapa);
                if sub.is_empty() { t.fala(M26, x + 33.0, y + 50.0, &nome, BRANCO); } else {
                    t.fala(M26, x + 33.0, y + 32.0, &nome, BRANCO);
                    t.fala(M24, x + 33.0, y + 68.0, &sub, BRANCO);
                }
                if let Some(f) = a.fracao {
                    t.ret(x + 4.0, y + 91.0, bw - 8.0, 5.0, 2.5, argb(0xff55585f));
                    t.ret(x + 4.0, y + 91.0, ((bw - 8.0) * f.clamp(0.0, 1.0)).max(5.0), 5.0, 2.5, FOCO);
                }
                (bw, "")
            }
            _ => {
                t.ret(x, y, 100.0, 100.0, R5, chapa);
                let (g, d, dica) = match b {
                    Botao::Trailer => (icon::VIDEO, 34.0, "Assistir ao trailer"),
                    Botao::Conquistas => (TACA, 36.0, "Ver as conquistas"),
                    Botao::Acao(_, DetailAction::Favorite) if lib.favorite[jogo] => (icon::HEART_FILL, 34.0, "Tirar dos favoritos"),
                    Botao::Acao(_, DetailAction::Favorite) => (icon::HEART, 34.0, "Pôr nos favoritos"),
                    Botao::Acao(_, DetailAction::Atualizar) => (icon::DOWNLOAD, 34.0, "Atualizar"),
                    Botao::Acao(_, DetailAction::Delete) => (icon::CLOSE, 34.0, if ui.apagar_armado { "Aperte de novo para apagar" } else { "Apagar" }),
                    Botao::Acao(..) => (ENGRENAGEM, 42.0, "Ajustes do jogo"),
                };
                t.fino(g, x + 50.0, y + 50.0, d, BRANCO);
                (100.0, dica)
            }
        };
        if foco {
            t.borda(x, y, bw, 100.0, 8.0, R5);
            if !dica.is_empty() {
                let dw = t.mede(R20, dica) + 40.0;
                let dx = (x + bw * 0.5 - dw * 0.5).max(60.0);
                t.ret(dx, 664.0, dw, 50.0, 2.0, argb(0xfff2f2f2));
                for q in 0..7 { t.ret(x + bw * 0.5 - 7.0 + q as f32, 713.0 + q as f32, 14.0 - 2.0 * q as f32, 1.5, 0.0, argb(0xfff2f2f2)); }
                t.fala(R20, dx + 20.0, 689.0, dica, argb(0xff1a1a1a));
            }
        }
        t.list.alvo_foco(x * s, y * s, bw * s, 100.0 * s, foco, |ui, i| { ui.xbox.loja.parte = Parte::Jogo; ui.xbox.loja.botao = i; }, n);
        x += bw + 17.0;
    }

    /* ---------------- o preço e o que o botão vai fazer ---------------- */
    let mut lx = 100.0;
    if l.tenho.contains(&lib.appid[jogo]) || crate::precos::valendo(&ui.precos, lib.appid[jogo]).is_some_and(|p| !p.agora.is_empty()) {
        lx += t.valor(lib, jogo as u32, M26, lx, 880.0, 400.0) + 24.0;
    }
    t.fala_ate(R20, lx, 880.0, &a.legenda, 900.0, LETREIRO);

    /* ---------------- a nota da crítica, no lugar da classificação ---------------- */
    if let Some(i) = info.filter(|i| i.metacritic > 0) {
        let fim = rw - 176.0;
        let (a, b) = ("METACRITIC", if i.meta_frase.is_empty() { "Nota da crítica".to_string() } else { i.meta_frase.clone() });
        let aw = t.mede(M26, a);
        t.fala(M26, fim - aw, 978.0, a, BRANCO);
        let bw = t.mede(R20, &b);
        t.fala(R20, fim - bw, 1012.0, &b, LETREIRO);
        t.list.bordered((rw - 141.0) * s, 956.0 * s, 80.0 * s, 80.0 * s, PRETO, BRANCO, 3.0 * s, 0.0);
        let nota = i.metacritic.to_string();
        let nw = t.mede(D48, &nota);
        t.fala(D48, rw - 101.0 - nw * 0.5, 996.0, &nota, BRANCO);
    }
}

/// Um rótulo com o valor embaixo. Devolve quanto desceu.
fn campo(t: &mut Tela, x: f32, y: f32, larg: f32, rotulo: &str, valor: &str) -> f32 {
    if valor.is_empty() { return 0.0; }
    t.fala(M24, x, y, rotulo, alpha(LETREIRO, 0.75));
    let linhas = t.quebra(R26, valor, larg, 2);
    for (n, l) in linhas.iter().enumerate() { t.fala(R26, x, y + 36.0 + n as f32 * 34.0, l, BRANCO); }
    52.0 + linhas.len() as f32 * 34.0
}

fn detalhes(t: &mut Tela, lib: &Library, jogo: usize) {
    let ui = t.ui;
    t.titulo64(110.0, 150.0, Parte::Detalhes.nome(), 1200.0, BRANCO);
    let Some(i) = ui.detail_info.as_ref() else { return };
    t.fala(M26, 112.0, 250.0, "Descrição", LETREIRO);
    for (n, l) in t.quebra(R26, &i.description, 840.0, 16).iter().enumerate() { t.fala(R26, 112.0, 300.0 + n as f32 * 36.0, l, BRANCO); }
    let controle = match i.controller { 2 => "Total", 1 => "Parcial", _ => "" };
    let tempo = i.hltb.iter().map(|(nome, horas)| format!("{nome}: {horas}")).collect::<Vec<_>>().join("  ·  ");
    let plataforma = match (de_console(ui, lib, jogo), lib.plataforma[jogo]) { ("", "") => "PC (Windows)".to_string(), ("", outro) => format!("PC (Windows) e {outro}"), (console, _) => console.to_string() };
    let lancamento = if i.release.is_empty() { &i.year } else { &i.release };
    let conquistas = conquistas(ui);
    let conquistas = if conquistas > 0 { conquistas.to_string() } else { String::new() };
    let colunas: [&[(&str, &str)]; 2] = [
        &[("Publicado por", &i.publishers), ("Desenvolvido por", &i.developers), ("Data de lançamento", lancamento), ("Gênero", &i.genres), ("Jogadores", &i.jogadores)],
        &[("Plataforma", &plataforma), ("Controle", controle), ("Conquistas", &conquistas), ("Para zerar", &tempo)],
    ];
    for (c, campos) in colunas.into_iter().enumerate() {
        let mut y = 250.0;
        for (rotulo, valor) in campos {
            if y > 800.0 { break; }
            let desce = campo(t, 1040.0 + c as f32 * 420.0, y, 370.0, rotulo, valor);
            if desce > 0.0 { y += desce + 26.0; }
        }
    }
}

fn as_capturas(t: &mut Tela) {
    let ui = t.ui;
    let l = &ui.xbox.loja;
    let s = t.r.s;
    t.titulo64(110.0, 150.0, Parte::Capturas.nome(), 1200.0, BRANCO);
    let n = ui.detail_info.as_ref().map_or(0, |i| i.screenshots.len());
    if n == 0 { return; }
    let c = l.foto_c.agora(0.2);
    for k in (c - 1.5).floor().max(0.0) as usize..((c + 4.0) as usize).min(n) {
        let d = k as f32 - c;
        let q = (1.0 - d.abs()).max(0.0);
        let x = 110.0 + d * 721.0 + d.clamp(0.0, 1.0) * 144.0;
        let (w, h) = (690.0 + 148.0 * q, 388.0 + 84.0 * q);
        let v = ui.loja_fotos.get(&k).copied().unwrap_or(-1);
        t.foto_da_loja(v, x, 235.0, w, h);
        let foco = k == l.foto && l.parte == Parte::Capturas;
        // A captura em foco é a inteira, da galeria; a pequena fica por baixo até ela chegar.
        if foco && ui.media_ready && q > 0.98 { t.list.media(x * s, 235.0 * s, w * s, h * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, R5 * s); }
        if foco { t.foco_da_loja(x, 235.0, w, h, R5); }
        t.list.alvo_foco(x * s, 235.0 * s, w * s, h * s, foco, |ui, k| { ui.xbox.loja.foto = k; sincronizar_midia(ui); }, k);
    }
    t.fala(M26, 112.0, 763.0, &format!("{} de {n}", l.foto + 1), LETREIRO);
}

fn avaliacoes(t: &mut Tela) {
    let ui = t.ui;
    t.titulo64(110.0, 150.0, Parte::Avaliacoes.nome(), 1200.0, BRANCO);
    let Some(i) = ui.detail_info.as_ref() else { return };
    let mut x = 110.0;
    let mut cartao = |t: &mut Tela, de: &str, nota: String, frase: &str, conta: String, pct: u8, estrelas: bool| {
        t.ret(x, 235.0, 540.0, 388.0, R5, alpha(argb(0xff3a3d41), 0.55));
        t.fala(M26, x + 36.0, 285.0, de, LETREIRO);
        t.menor(D80, 1.0, x + 34.0, 375.0, &nota, 470.0, BRANCO);
        if estrelas { t.estrelas(x + 50.0, 465.0, 36.0, 50.0, pct, BRANCO); } else {
            t.ret(x + 36.0, 460.0, 468.0, 10.0, 5.0, argb(0xff5a5d62));
            t.ret(x + 36.0, 460.0, 4.68 * pct.min(100) as f32, 10.0, 5.0, match pct { 75.. => argb(0xff5fb04a), 50.. => AMARELO, _ => argb(0xffd8574a) });
        }
        t.fala_ate(M26, x + 36.0, 525.0, frase, 468.0, BRANCO);
        t.fala_ate(R20, x + 36.0, 568.0, &conta, 468.0, LETREIRO);
        x += 566.0;
    };
    if i.reviews_total > 0 {
        let de = if i.fonte_avaliacoes.is_empty() { "Quem jogou, na Steam" } else { "Quem jogou, no LaunchBox" };
        cartao(t, de, format!("{:.1} de 5", i.reviews_pct as f32 / 20.0).replace('.', ","), &i.reviews, format!("{}% positivas em {} avaliações", i.reviews_pct, com_pontos(&i.reviews_total.to_string())), i.reviews_pct, true);
    }
    if i.metacritic > 0 {
        cartao(t, "Metacritic, a crítica", i.metacritic.to_string(), if i.meta_must { "Imperdível, segundo o Metacritic" } else { &i.meta_frase }, if i.meta_criticas > 0 { format!("{} críticas", i.meta_criticas) } else { String::new() }, i.metacritic, false);
    }
    if i.meta_usuarios > 0 {
        cartao(t, "Metacritic, os usuários", format!("{},{}", i.meta_usuarios / 10, i.meta_usuarios % 10), "Nota de zero a dez", if i.meta_avaliacoes > 0 { format!("{} notas", com_pontos(&i.meta_avaliacoes.to_string())) } else { String::new() }, i.meta_usuarios, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loja(jogos: u32, prateleiras: usize) -> UiState {
        let mut ui = UiState { tema: crate::temas::Tema::Xbox, screen: Screen::Library, source_filter: layout::ABA_CATALOGO, focus: Focus::Grid, ..Default::default() };
        let l = &mut ui.xbox.loja;
        l.destaques = (0..jogos.min(4)).collect();
        l.blocos = (4..jogos.min(8)).collect();
        if jogos > 0 { l.prateleiras = (0..prateleiras).map(|k| (k, (0..jogos.min(12)).collect())).collect(); }
        ui
    }
    fn aperta(ui: &mut UiState, visiveis: &[u32], f: impl Fn(&mut crate::Pending)) -> crate::Pending {
        let mut p = crate::Pending::default();
        f(&mut p);
        passo(ui, &mut p, visiveis);
        p
    }

    /// Do destaque dá para chegar em todo lugar da casa, e o foco da grade vai junto.
    #[test]
    fn a_casa_se_anda_inteira() {
        let v: Vec<u32> = (0..30).rev().collect();
        let mut vistos = std::collections::BTreeSet::new();
        let mut fila = vec![(0usize, 0usize)];
        while let Some((linha, bloco)) = fila.pop() {
            if !vistos.insert((linha, bloco)) { continue; }
            for dir in 0..4 {
                let mut ui = loja(30, 3);
                (ui.xbox.loja.linha, ui.xbox.loja.bloco) = (linha, bloco);
                aperta(&mut ui, &v, |p| match dir { 0 => p.up = 1, 1 => p.down = 1, 2 => p.left = 1, _ => p.right = 1 });
                if ui.xbox.loja.zona == Zona::Corpo { fila.push((ui.xbox.loja.linha, if ui.xbox.loja.linha == 0 { ui.xbox.loja.bloco } else { 0 })); }
                if let Some(g) = jogo_em_foco(&ui.xbox.loja) { if ui.xbox.loja.zona == Zona::Corpo { assert_eq!(v[ui.selected], g); } }
            }
        }
        for b in 0..8 { assert!(vistos.contains(&(0, b)), "não se chega no item {b} do alto"); }
        for l in 1..=3 { assert!(vistos.contains(&(l, 0)), "não se chega na prateleira {l}"); }
    }

    /// O A num jogo segue para o laço; nos botões e na lateral, leva aonde eles dizem.
    #[test]
    fn o_a_faz_o_que_o_lugar_diz() {
        let v: Vec<u32> = (0..30).collect();
        let mut ui = loja(30, 2);
        let p = aperta(&mut ui, &v, |p| p.accept = true);
        assert!(p.accept && ui.focus == Focus::Grid && ui.selected == 0);
        ui.xbox.loja.bloco = 5;
        assert!(aperta(&mut ui, &v, |p| p.accept = true).toggle_search);
        ui.xbox.loja.bloco = 6;
        let p = aperta(&mut ui, &v, |p| p.accept = true);
        assert!(p.accept && ui.focus == Focus::Header(layout::H_DOWNLOADS));
        ui.xbox.loja.bloco = 7;
        aperta(&mut ui, &v, |p| p.accept = true);
        assert!(!na_casa(&ui) && ui.ordem_catalogo == Ordem::Lancamentos);
        // Da lista: esquerda abre a lateral, B volta à casa, e o B dela passa para o laço.
        aperta(&mut ui, &v, |p| p.left = 1);
        assert_eq!(ui.xbox.loja.zona, Zona::Lateral);
        assert!(!aperta(&mut ui, &v, |p| p.back = true).back && ui.xbox.loja.zona == Zona::Corpo);
        assert!(!aperta(&mut ui, &v, |p| p.back = true).back && na_casa(&ui));
        assert!(aperta(&mut ui, &v, |p| p.back = true).back);
        // Um jogo que a lista não tem não abre outro no lugar.
        ui.xbox.loja.bloco = 0;
        assert!(!aperta(&mut ui, &[7, 8], |p| p.accept = true).accept);
        // Sem jogos, o destaque leva às fontes.
        let mut vazia = loja(0, 0);
        assert!(aperta(&mut vazia, &[], |p| p.accept = true).accept && vazia.focus == Focus::Header(layout::H_SETTINGS));
    }

    /// Toda ordem do Catálogo se alcança pelo menu, e o LB/RB dá a volta nelas.
    #[test]
    fn o_menu_tem_todas_as_ordens() {
        let v: Vec<u32> = (0..30).collect();
        for k in 0..Ordem::TODAS.len() {
            let mut ui = loja(30, 1);
            aperta(&mut ui, &v, |p| p.left = 1);
            aperta(&mut ui, &v, |p| p.down = 1);
            assert_eq!(LATERAL[ui.xbox.loja.lateral].3, Ir::Jogos);
            aperta(&mut ui, &v, |p| p.right = 1);
            aperta(&mut ui, &v, |p| p.down = k as u32);
            aperta(&mut ui, &v, |p| p.accept = true);
            assert_eq!(ui.ordem_catalogo, Ordem::TODAS[k]);
            for _ in 0..Ordem::TODAS.len() { aperta(&mut ui, &v, |p| p.tab_next = true); }
            assert_eq!(ui.ordem_catalogo, Ordem::TODAS[k]);
        }
    }

    /// Os lugares da casa não se encostam nem saem da tela.
    #[test]
    fn os_lugares_da_casa_nao_se_cobrem() {
        for (a, x) in LUGARES.iter().enumerate() {
            assert!(x[0] >= 216.0 && x[0] + x[2] <= 1920.0);
            for y in &LUGARES[a + 1..] {
                let separa = x[0] + x[2] <= y[0] || y[0] + y[2] <= x[0] || x[1] + x[3] <= y[1] || y[1] + y[3] <= x[1];
                assert!(separa, "{x:?} e {y:?}");
            }
        }
    }

    /// As letras da loja têm o que ela escreve.
    #[test]
    fn as_letras_da_loja_bastam() {
        let mut textos: Vec<String> = LATERAL.iter().map(|l| l.0.to_string()).chain(PRATELEIRAS.iter().flat_map(|p| [p.1.to_string(), p.2.to_string()])).chain(Ordem::TODAS.iter().map(|o| o.nome().to_string())).collect();
        textos.extend([Parte::Trailer, Parte::Jogo, Parte::Detalhes, Parte::Capturas, Parte::Avaliacoes].map(|p| p.nome().to_string()));
        textos.extend(["VER TUDO", "Pronto para o Windows", "R$ 1.299,90", "-50%", "Grátis", "Resultados para “x”", "Buscando os jogos…", "4,7 de 5", "· 2", "Baldur’s Gate™ 3: Pokémon é ñ ü"].map(String::from));
        for t in &textos { for c in t.chars() { assert!(DA_LOJA.contains(c), "{c} de {t}"); } }
    }
}
