//! "Meus jogos e apps" do tema Xbox Series: a coluna da esquerda, as abas por origem, a ordem,
//! os filtros e a grade de quadradas.
//!
//! AS MEDIDAS são de 1920×1080, lidas da imagem que a Microsoft publicou da "Full library" do
//! console. "Jogos" e "Favoritos" não têm as abas, e a página deles sobe uma linha.
//!
//! O QUE É DAQUI E O QUE É DO LAÇO: `passo` roda antes do resto da biblioteca, com a entrada
//! ainda inteira. A coluna, as abas e as caixas gastam o gesto; com o foco na grade, quem anda,
//! abre e rola é o laço, como nos outros temas. O `Focus` fica sempre na grade: o lugar de
//! verdade é `zona`.

use super::{
    guia::{APPS, BAIXO, FUNIL, LISTA},
    vitrine::{gastar, pelo_cabecalho},
    *,
};
use crate::{
    layout::SettingsSection,
    library::Mode,
    ps5ish::{D48, M24},
};
use std::{cell::Cell, sync::Mutex, time::Instant};

/// A grade: o canto, o passo e o lado dos blocos.
const GX: f32 = 524.0;
const GY: f32 = 395.0;
const PASSO: f32 = 222.0;
const LADO: f32 = 206.0;
/// Quanto a página sobe sem a fileira das abas.
const SEM_ABAS: f32 = 96.0;
/// A margem da direita.
const FIM: f32 = 80.0;
/// A caixa da ordem, a dos filtros e a altura das duas.
const ORDEM_W: f32 = 428.0;
const FILTRO_W: f32 = 206.0;
const CAIXA_H: f32 = 56.0;
/// Quantas linhas uma caixa aberta mostra de uma vez.
const LINHAS: usize = 10;

const FUNDO_B: Color = argb(0xff101010);
const CAIXA: Color = argb(0xff303030);
const FIO: Color = argb(0xff2d2d2d);
const CINZA: Color = argb(0xff9b9b9b);
const VIVO: Color = argb(0xff107910);

/* ------------------------------------------------------------------ */
/* Estado                                                              */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Vista { #[default] Jogos, Favoritos, Completa }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zona { #[default] Grade, Abas, Ordem, Filtro, Lateral }

/// A ordem da grade. O Catálogo tem as dele.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ordem { #[default] Nome, Recentes, MaisJogados }

impl Ordem {
    const TODAS: [Ordem; 3] = [Ordem::Nome, Ordem::Recentes, Ordem::MaisJogados];
    fn nome(self) -> &'static str {
        match self { Ordem::Nome => "Ordenar de A a Z", Ordem::Recentes => "Ordenar por mais recentes", Ordem::MaisJogados => "Ordenar por mais jogados" }
    }
    pub fn chave(self) -> &'static str { match self { Ordem::Nome => "nome", Ordem::Recentes => "recentes", Ordem::MaisJogados => "jogados" } }
    pub fn de_chave(c: &str) -> Ordem { Ordem::TODAS.into_iter().find(|o| o.chave() == c).unwrap_or_default() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filtro { #[default] Todos, Prontos, Instalar, Favoritos, Nunca }

impl Filtro {
    fn nome(self) -> &'static str {
        match self { Filtro::Todos => "Todos", Filtro::Prontos => "Prontos para jogar", Filtro::Instalar => "Prontos para instalar", Filtro::Favoritos => "Favoritos", Filtro::Nunca => "Nunca jogados" }
    }
    fn passa(self, lib: &Library, i: usize) -> bool {
        match self {
            Filtro::Todos => true,
            Filtro::Prontos => lib.instalado(i),
            Filtro::Instalar => !lib.instalado(i),
            Filtro::Favoritos => lib.favorite[i],
            Filtro::Nunca => lib.last_played[i] == 0 && lib.minutes[i] == 0,
        }
    }
    /// Os que dizem alguma coisa em cada lugar: em "Jogos" tudo já está pronto.
    fn de(v: Vista) -> &'static [Filtro] {
        match v {
            Vista::Jogos => &[Filtro::Todos, Filtro::Favoritos, Filtro::Nunca],
            Vista::Favoritos => &[Filtro::Todos, Filtro::Prontos, Filtro::Instalar],
            Vista::Completa => &[Filtro::Todos, Filtro::Prontos, Filtro::Instalar, Filtro::Favoritos, Filtro::Nunca],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Biblioteca {
    vista: Vista,
    zona: Zona,
    lateral: usize,
    aba: usize,
    /// A caixa em foco está aberta, com a linha marcada.
    aberta: bool,
    linha: usize,
    filtro: Filtro,
    ordem: Ordem,
    /// As linhas da caixa aberta: o nome e quantos jogos.
    linhas: Vec<(String, Option<usize>)>,
    /// Quantos jogos há em "Jogos", em "Favoritos" e na biblioteca completa.
    contas: [usize; 3],
    /// Os discos do PC: livre e total.
    disco: (u64, u64),
}

impl Biblioteca {
    pub(super) fn marca(&self) -> u64 {
        mistura(&[self.vista as u64, self.zona as u64, self.lateral as u64, self.aba as u64, self.aberta as u64, self.linha as u64])
    }
    /// Uma caixa (a ordem, o filtro) está aberta por cima da grade.
    pub(super) fn aberta(&self) -> bool { self.aberta }
    /// De volta ao começo, para a próxima visita. A ordem escolhida fica.
    fn recomecar(&mut self) {
        (self.vista, self.zona, self.aberta, self.filtro) = (Vista::Jogos, Zona::Grade, false, Filtro::Todos);
    }
    fn na_grade(&mut self) { (self.zona, self.aberta) = (Zona::Grade, false); }
}

/// "Meus jogos e apps" está na tela (e não a loja).
fn aqui(ui: &UiState) -> bool { ui.tema == crate::temas::Tema::Xbox && ui.screen == Screen::Library && ui.source_filter != layout::ABA_CATALOGO }
/// Fora da primeira aba, é sempre a biblioteca completa.
fn vista(ui: &UiState) -> Vista { if ui.source_filter != 0 { Vista::Completa } else { ui.xbox.bib.vista } }
fn no_recomp(ui: &UiState) -> bool { ui.source_filter == recomp_screen::ABA }

thread_local! {
    /// Quanto a grade sobe: quem pede a geometria não tem o estado à mão.
    static SOBE: Cell<f32> = const { Cell::new(0.0) };
}
pub(super) fn marcar_grade(ui: &UiState) { SOBE.with(|s| s.set(if vista(ui) == Vista::Completa { 0.0 } else { SEM_ABAS })); }

/// A geometria da grade, para a rolagem e a navegação do laço.
pub(super) fn grade(width: f32, height: f32, count: usize) -> Grid {
    let r = regua(width, height);
    let y = GY - SOBE.with(Cell::get);
    let colunas = (((r.w - GX - FIM + PASSO - LADO) / PASSO + 0.01).floor() as u32).max(4);
    Grid {
        x: GX * r.s,
        y: y * r.s,
        width: PASSO * colunas as f32 * r.s,
        height: (r.h - y - 19.0).max(PASSO) * r.s,
        columns: colunas,
        cell_w: PASSO * r.s,
        cell_h: PASSO * r.s,
        rows: (count as u32).div_ceil(colunas),
    }
}

/* ------------------------------------------------------------------ */
/* Quem aparece                                                        */
/* ------------------------------------------------------------------ */

/// O modo da aba neste tema: a primeira tem três listas.
pub fn modo(ui: &UiState) -> Mode {
    if ui.tema != crate::temas::Tema::Xbox || ui.source_filter != 0 { return layout::modo_da_aba(ui.source_filter); }
    match ui.xbox.bib.vista { Vista::Jogos => Mode::Installed, Vista::Favoritos => Mode::Favorites, Vista::Completa => Mode::All }
}

/// O filtro e a ordem escolhidos aqui, sobre o que a biblioteca já separou.
pub fn arrumar(ui: &UiState, lib: &Library, mut v: Vec<u32>) -> Vec<u32> {
    if ui.tema != crate::temas::Tema::Xbox || ui.source_filter == layout::ABA_CATALOGO || no_recomp(ui) { return v; }
    let b = &ui.xbox.bib;
    if b.filtro != Filtro::Todos { v.retain(|&i| b.filtro.passa(lib, i as usize)); }
    // Estáveis: o empate continua em ordem alfabética.
    match b.ordem {
        Ordem::Nome => {}
        Ordem::Recentes => v.sort_by_key(|&i| std::cmp::Reverse(lib.last_played[i as usize])),
        Ordem::MaisJogados => v.sort_by_key(|&i| std::cmp::Reverse(lib.minutes[i as usize])),
    }
    v
}

/// Muda quando a lista tem de ser refeita.
pub fn escolha(ui: &UiState) -> (u8, u8, u8) {
    let b = &ui.xbox.bib;
    (b.vista as u8, b.filtro as u8, b.ordem as u8)
}
pub fn ordem(ui: &UiState) -> Ordem { ui.xbox.bib.ordem }
pub fn usar_ordem(ui: &mut UiState, o: Ordem) { ui.xbox.bib.ordem = o; }

/// As contas da coluna, quando a biblioteca muda.
pub fn contar(ui: &mut UiState, lib: &Library) {
    let mut c = [0usize; 3];
    for i in (0..lib.len()).filter(|&i| lib.source[i] != Source::Catalogue) {
        c[0] += lib.instalado(i) as usize;
        c[1] += lib.favorite[i] as usize;
        c[2] += 1;
    }
    ui.xbox.bib.contas = c;
}

static DISCO: Mutex<(Option<Instant>, u64, u64)> = Mutex::new((None, 0, 0));

/// Mede os discos fixos numa thread (um disco dormindo segura a resposta), no máximo uma vez
/// por minuto.
fn medir_disco() {
    let Ok(mut d) = DISCO.lock() else { return };
    if d.0.is_some_and(|q| q.elapsed().as_secs() < 60) { return; }
    d.0 = Some(Instant::now());
    drop(d);
    std::thread::spawn(|| {
        let (livre, total) = crate::system_panel::discos_fixos();
        if let Ok(mut d) = DISCO.lock() { (d.1, d.2) = (livre, total); }
    });
}

/// Devolve se o que está na tela mudou.
pub(super) fn animar(ui: &mut UiState) -> bool {
    marcar_grade(ui);
    if no_inicio(ui) { ui.xbox.bib.recomecar(); }
    if !aqui(ui) { return false; }
    medir_disco();
    let novo = match DISCO.lock() { Ok(d) => (d.1, d.2), Err(_) => return false };
    let mudou = novo != ui.xbox.bib.disco;
    ui.xbox.bib.disco = novo;
    mudou
}

/* ------------------------------------------------------------------ */
/* Navegação                                                           */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ir { Buscar, Lista(Vista), Apps, Ajustes, Fila, Fontes }

/// A coluna: o nome, o ícone com a célula dele, a altura na tela e aonde leva.
const COLUNA: [(&str, Option<(char, f32)>, f32, Ir); 8] = [
    ("Buscar", Some((LUPA, 43.0)), 219.0, Ir::Buscar),
    ("Jogos", Some((CONTROLE, 27.5)), 325.0, Ir::Lista(Vista::Jogos)),
    ("Apps", Some((APPS, 33.0)), 397.0, Ir::Apps),
    ("Favoritos", Some((LISTA, 33.0)), 469.0, Ir::Lista(Vista::Favoritos)),
    ("Biblioteca completa", Some((LIVROS, 35.0)), 541.0, Ir::Lista(Vista::Completa)),
    ("Gerenciar", Some((ENGRENAGEM, 34.0)), 649.0, Ir::Ajustes),
    ("Fila", None, 695.0, Ir::Fila),
    ("Fontes", None, 739.0, Ir::Fontes),
];

/// Em que linha da coluna a página está.
fn na_coluna(ui: &UiState) -> usize { match vista(ui) { Vista::Jogos => 1, Vista::Favoritos => 3, Vista::Completa => 4 } }
/// O foco na lista da direita: é por aqui que o Recomp sabe se o anel é dele.
pub(super) fn na_lista(ui: &UiState) -> bool { ui.xbox.bib.zona == Zona::Grade }
pub(super) fn para_a_lista(ui: &mut UiState) { ui.xbox.bib.na_grade(); }
fn para_a_coluna(ui: &mut UiState) { (ui.xbox.bib.zona, ui.xbox.bib.lateral) = (Zona::Lateral, na_coluna(ui)); }

/// Outra lista: do alto, sem o filtro da anterior.
fn trocar(ui: &mut UiState, v: Vista, aba: usize) {
    (ui.source_filter, ui.selected, ui.scroll, ui.foco_do_mouse) = (aba, 0, 0.0, false);
    ui.query.clear();
    let b = &mut ui.xbox.bib;
    (b.vista, b.filtro, b.aba) = (v, Filtro::Todos, aba);
}

/// A busca do Início olha a biblioteca inteira.
pub fn buscar_em_tudo(ui: &mut UiState) { trocar(ui, Vista::Completa, 0); }

fn ajustes(ui: &mut UiState, p: &mut crate::Pending, secao: Option<SettingsSection>) {
    if let Some(qual) = secao {
        ui.settings_section = SettingsSection::ALL.iter().position(|s| *s == qual).unwrap_or(0);
        ui.settings_action = 0;
    }
    pelo_cabecalho(ui, p, layout::H_SETTINGS);
}

/// As linhas da caixa em foco: as ordens, ou os filtros (nos Clássicos, os consoles).
fn abrir_caixa(ui: &mut UiState, lib: &Library) {
    let b = &ui.xbox.bib;
    let (linhas, linha): (Vec<(String, Option<usize>)>, Option<usize>) = if b.zona == Zona::Ordem {
        (Ordem::TODAS.iter().map(|o| (o.nome().to_string(), None)).collect(), Ordem::TODAS.iter().position(|o| *o == b.ordem))
    } else if ui.source_filter == layout::ABA_CLASSICOS {
        let consoles = layout::consoles_dos_classicos(lib);
        let sem_nome = (0..lib.len()).filter(|&i| lib.source[i] == Source::Classics && lib.plataforma[i].is_empty()).count();
        let total = consoles.iter().map(|c| c.1).sum::<usize>() + sem_nome;
        let onde = ui.console_classicos.and_then(|c| consoles.iter().position(|x| x.0 == c)).map(|n| n + 1);
        (std::iter::once(("Todos os consoles".to_string(), Some(total))).chain(consoles.into_iter().map(|(n, c)| (n.to_string(), Some(c)))).collect(), onde)
    } else {
        let v = Filtro::de(vista(ui));
        let tudo: Vec<u32> = (0..lib.len() as u32).collect();
        let base = lib.filtered(&tudo, &ui.query, modo(ui), SOURCES[ui.source_filter].1, None);
        let conta = |f: &Filtro| base.iter().filter(|&&i| f.passa(lib, i as usize)).count();
        (v.iter().map(|f| (f.nome().to_string(), Some(conta(f)))).collect(), v.iter().position(|f| *f == b.filtro))
    };
    let b = &mut ui.xbox.bib;
    (b.linhas, b.linha, b.aberta) = (linhas, linha.unwrap_or(0), true);
}

fn escolher(ui: &mut UiState, lib: &Library) {
    let n = ui.xbox.bib.linha;
    if ui.xbox.bib.zona == Zona::Ordem {
        ui.xbox.bib.ordem = Ordem::TODAS[n.min(Ordem::TODAS.len() - 1)];
    } else if ui.source_filter == layout::ABA_CLASSICOS {
        ui.console_classicos = n.checked_sub(1).and_then(|n| layout::consoles_dos_classicos(lib).get(n).map(|c| c.0));
    } else {
        let f = Filtro::de(vista(ui));
        ui.xbox.bib.filtro = f[n.min(f.len() - 1)];
    }
    ui.xbox.bib.aberta = false;
    (ui.selected, ui.scroll) = (0, 0.0);
}

/// O que o controle fez em "Meus jogos e apps". Roda a cada quadro, antes do resto da
/// biblioteca.
pub fn passo(ui: &mut UiState, p: &mut crate::Pending, lib: &Library, total: usize, colunas: usize) {
    marcar_grade(ui);
    if ui.tema != crate::temas::Tema::Xbox || ui.screen != Screen::Library || ui.keyboard.is_some() { return; }
    if ui.source_filter != 0 { ui.xbox.bib.vista = Vista::Completa; }
    if !aqui(ui) {
        ui.xbox.bib.na_grade();
        return;
    }
    // O laço (ou a lista do Recomp) mandou o foco para as abas, ou ele veio de outra tela.
    match std::mem::replace(&mut ui.focus, Focus::Grid) {
        Focus::Sources(n) if vista(ui) == Vista::Completa => (ui.xbox.bib.zona, ui.xbox.bib.aba) = (Zona::Abas, n.min(SOURCES.len() - 1)),
        _ => {}
    }
    // Os ombros passam pelas abas; de "Jogos" e "Favoritos", entram na biblioteca completa.
    let lado = p.tab_next as i32 - p.tab_prev as i32;
    if lado != 0 {
        let n = SOURCES.len() as i32;
        let aba = if vista(ui) == Vista::Completa { (ui.source_filter as i32 + lado).rem_euclid(n) as usize } else { 0 };
        trocar(ui, Vista::Completa, aba);
        ui.xbox.bib.na_grade();
        gastar(p);
        return;
    }
    // Os gatilhos são da rolagem: de qualquer lugar, voltam para a grade.
    let pagina = p.filter_next || p.filter_prev || p.pagina_cima + p.pagina_baixo > 0;
    if pagina && !ui.xbox.bib.aberta { ui.xbox.bib.na_grade(); }

    let (cima, baixo, esq, dir) = (p.up as usize, p.down as usize, p.left as usize, p.right as usize);
    let (aceitar, voltar, buscar) = (p.accept, p.back, p.toggle_search);
    let completa = vista(ui) == Vista::Completa;
    if ui.xbox.bib.zona == Zona::Grade {
        if no_recomp(ui) { return; }
        // Nos Clássicos o X escolhe o console; favoritar um deles é na ficha.
        if p.favorite && ui.source_filter == layout::ABA_CLASSICOS {
            gastar(p);
            ui.xbox.bib.zona = Zona::Filtro;
            abrir_caixa(ui, lib);
            return;
        }
        let coluna = ui.selected % colunas.max(1);
        if cima > 0 && (total == 0 || ui.selected < colunas) {
            gastar(p);
            ui.xbox.bib.zona = if coluna * 2 < colunas { Zona::Ordem } else { Zona::Filtro };
        } else if esq > 0 && (total == 0 || coluna == 0) {
            gastar(p);
            para_a_coluna(ui);
        }
        return;
    }
    gastar(p);
    if buscar {
        ui.xbox.bib.na_grade();
        p.toggle_search = true;
        return;
    }
    if ui.xbox.bib.aberta {
        let b = &mut ui.xbox.bib;
        b.linha = (b.linha + baixo).min(b.linhas.len().saturating_sub(1)).saturating_sub(cima);
        if voltar { b.aberta = false; } else if aceitar { escolher(ui, lib); }
        return;
    }
    if voltar {
        ui.xbox.bib.na_grade();
        return;
    }
    match ui.xbox.bib.zona {
        Zona::Lateral => {
            let b = &mut ui.xbox.bib;
            b.lateral = (b.lateral + baixo).min(COLUNA.len() - 1).saturating_sub(cima);
            let onde = COLUNA[b.lateral].3;
            if dir > 0 || aceitar { b.zona = Zona::Grade; }
            if !aceitar { return; }
            match onde {
                Ir::Buscar => {
                    buscar_em_tudo(ui);
                    p.toggle_search = true;
                }
                Ir::Lista(v) => trocar(ui, v, 0),
                Ir::Apps => ajustes(ui, p, Some(SettingsSection::Aplicativos)),
                Ir::Ajustes => ajustes(ui, p, None),
                Ir::Fila => pelo_cabecalho(ui, p, layout::H_DOWNLOADS),
                Ir::Fontes => ajustes(ui, p, Some(SettingsSection::Fontes)),
            }
        }
        Zona::Abas => {
            let b = &mut ui.xbox.bib;
            if esq > b.aba {
                para_a_coluna(ui);
                return;
            }
            b.aba = (b.aba + dir).min(SOURCES.len() - 1).saturating_sub(esq);
            let aba = b.aba;
            if aceitar { trocar(ui, Vista::Completa, aba); }
            else if baixo > 0 { ui.xbox.bib.zona = if no_recomp(ui) { Zona::Grade } else { Zona::Ordem }; }
        }
        z @ (Zona::Ordem | Zona::Filtro) => {
            if aceitar { abrir_caixa(ui, lib); }
            else if cima > 0 { if completa { (ui.xbox.bib.zona, ui.xbox.bib.aba) = (Zona::Abas, ui.source_filter); } }
            else if baixo > 0 { ui.xbox.bib.zona = Zona::Grade; }
            else if dir > 0 { ui.xbox.bib.zona = Zona::Filtro; }
            else if esq > 0 { if z == Zona::Ordem { para_a_coluna(ui); } else { ui.xbox.bib.zona = Zona::Ordem; } }
        }
        Zona::Grade => {}
    }
}

/// Só nas capturas (`--bib lista,zona,item,aberta`): 0 Jogos, 1 Favoritos, 2 em diante as abas.
pub fn por_captura(ui: &mut UiState, lib: &Library, onde: &str) {
    let n: Vec<usize> = onde.split(',').filter_map(|v| v.parse().ok()).collect();
    let v = |k: usize| n.get(k).copied().unwrap_or(0);
    trocar(ui, [Vista::Jogos, Vista::Favoritos, Vista::Completa][v(0).min(2)], v(0).saturating_sub(2).min(SOURCES.len() - 1));
    ui.xbox.bib.zona = [Zona::Grade, Zona::Abas, Zona::Ordem, Zona::Filtro, Zona::Lateral][v(1).min(4)];
    match ui.xbox.bib.zona {
        Zona::Grade => ui.selected = v(2),
        Zona::Abas => ui.xbox.bib.aba = v(2).min(SOURCES.len() - 1),
        Zona::Lateral => ui.xbox.bib.lateral = v(2).min(COLUNA.len() - 1),
        _ if v(3) > 0 => {
            abrir_caixa(ui, lib);
            ui.xbox.bib.linha = v(2).min(ui.xbox.bib.linhas.len() - 1);
        }
        _ => {}
    }
}

/* ------------------------------------------------------------------ */
/* Desenho                                                             */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub(super) fn desenhar(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    marcar_grade(ui);
    let r = regua(w, h);
    let recomp = no_recomp(ui);
    let p = if ui.motion.reduced { 1.0 } else { trecho(ui.xbox.tela_t, 0.0, 0.22) };
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_B, 0.0);
        let at = t.list.mark();
        if !recomp { blocos(t, lib, visiveis); }
        cabecalho(t);
        if p < 1.0 { t.list.shift_fade(at, (1.0 - p) * 40.0 * r.s, 0.0, p); }
    });
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        if recomp { listas::recomp(t, na_lista(ui)); } else { caixas(t, visiveis.len()); }
        coluna(t);
        if recomp { listas::por_cima_do_recomp(t, w, h); }
        if ui.xbox.bib.aberta && !recomp { caixa_aberta(t); }
    });
}

fn cabecalho(t: &mut Tela) {
    let ui = t.ui;
    let (s, b) = (t.r.s, &ui.xbox.bib);
    let v = vista(ui);
    let nome = if !ui.query.is_empty() { format!("Resultados para “{}”", ui.query) }
        else { match v { Vista::Jogos => "Jogos", Vista::Favoritos => "Favoritos", Vista::Completa => "Biblioteca completa" }.to_string() };
    let largo = t.r.w - GX - FIM;
    let nw = t.menor(D48, 0.75, 525.0, 104.0, &nome, largo * 0.6, BRANCO);
    let recado = if ui.running_name.is_empty() { ui.status.clone() } else { format!("Aberto agora: {}", ui.running_name) };
    if !recado.is_empty() {
        let recado = t.letra(R20).elide(&recado, (largo - nw - 60.0).max(0.0) * t.fonts.ps5_escala);
        let rw = t.mede(R20, &recado);
        t.fala(R20, t.r.w - FIM - rw, 107.0, &recado, CINZA);
    }
    if v != Vista::Completa { return; }
    let mut x = 548.0;
    for (n, (nome, _)) in SOURCES.iter().enumerate() {
        let nome = if n == 0 { "Todos os jogos" } else { nome };
        let foco = b.zona == Zona::Abas && b.aba == n;
        let w = t.mede(R26, nome);
        if foco { t.ret(x - 24.0, 195.0, w + 48.0, 52.0, 26.0, CAIXA); }
        t.fala(R26, x, 221.0, nome, BRANCO);
        if ui.source_filter == n && !foco { t.ret(x - 24.0, 247.0, w + 48.0, 7.0, 3.5, VIVO); }
        if foco { t.foco_b(x - 24.0, 195.0, w + 48.0, 52.0, 5.0, 26.0); }
        t.list.alvo_foco((x - 24.0) * s, 195.0 * s, (w + 48.0) * s, 60.0 * s, foco, |ui, n| (ui.xbox.bib.zona, ui.xbox.bib.aba, ui.xbox.bib.aberta) = (Zona::Abas, n, false), n);
        x += w + 81.0;
    }
}

/// Onde ficam a caixa da ordem e a dos filtros: x, y e largura.
fn onde_caixa(t: &Tela, z: Zona) -> (f32, f32, f32) {
    let y = GY - SOBE.with(Cell::get) - 96.0;
    if z == Zona::Ordem { (GX, y, ORDEM_W) } else { (t.r.w - FIM - FILTRO_W, y, FILTRO_W) }
}

fn caixas(t: &mut Tela, quantos: usize) {
    let ui = t.ui;
    let (s, b) = (t.r.s, &ui.xbox.bib);
    let console = if ui.source_filter == layout::ABA_CLASSICOS { ui.console_classicos } else { None };
    for z in [Zona::Ordem, Zona::Filtro] {
        let (x, y, w) = onde_caixa(t, z);
        let foco = b.zona == z && !b.aberta;
        let cy = y + CAIXA_H * 0.5;
        t.ret(x, y, w, CAIXA_H, 4.0, CAIXA);
        if z == Zona::Ordem {
            t.fala_ate(R26, x + 21.0, cy + 1.0, b.ordem.nome(), w - 90.0, BRANCO);
            t.fino(BAIXO, x + 390.0, cy, 35.0, BRANCO);
        } else {
            t.fino(FUNIL, x + 38.0, cy, 35.0, BRANCO);
            t.fala_ate(R26, x + 70.0, cy + 2.0, "Filtros", w - 80.0, BRANCO);
        }
        if foco { t.foco_b(x, y, w, CAIXA_H, 6.0, 4.0); }
        t.list.alvo_foco(x * s, y * s, w * s, CAIXA_H * s, foco, |ui, n| (ui.xbox.bib.zona, ui.xbox.bib.aberta) = (if n == 0 { Zona::Ordem } else { Zona::Filtro }, false), (z == Zona::Filtro) as usize);
    }
    let (x, y, _) = onde_caixa(t, Zona::Filtro);
    let mut conta = format!("{} {}", com_pontos(&quantos.to_string()), if quantos == 1 { "JOGO" } else { "JOGOS" });
    if let Some(nome) = console.or((b.filtro != Filtro::Todos).then(|| b.filtro.nome())) { conta = format!("{} · {conta}", nome.to_uppercase()); }
    let cw = t.mede(M24, &conta) * 0.82;
    t.menor(M24, 0.82, x - 17.0 - cw, y + 31.0, &conta, 640.0, BRANCO);
}

fn caixa_aberta(t: &mut Tela) {
    let ui = t.ui;
    let (s, b) = (t.r.s, &ui.xbox.bib);
    let (x, y, w) = onde_caixa(t, b.zona);
    let x = x + w - ORDEM_W;
    let n = b.linhas.len().min(LINHAS);
    let primeira = b.linha.saturating_sub(LINHAS / 2).min(b.linhas.len() - n);
    let y = y + CAIXA_H + 8.0;
    t.ret(0.0, 0.0, t.r.w, t.r.h, 0.0, alpha(PRETO, 0.45));
    t.list.alvo_agir(0.0, 0.0, t.r.w * s, t.r.h * s, |ui, _| ui.xbox.bib.aberta = false, 0);
    t.list.bordered(x * s, y * s, ORDEM_W * s, (n as f32 * CAIXA_H + 16.0) * s, argb(0xff262626), argb(0xff4a4a4a), s.max(1.0), 6.0 * s);
    let marcada = |k: usize| match b.zona {
        Zona::Ordem => Ordem::TODAS.get(k) == Some(&b.ordem),
        _ if ui.source_filter == layout::ABA_CLASSICOS => ui.console_classicos.map_or(k == 0, |c| b.linhas[k].0 == c),
        _ => Filtro::de(vista(ui)).get(k) == Some(&b.filtro),
    };
    let mut foco = None;
    for k in primeira..primeira + n {
        let ly = y + 8.0 + (k - primeira) as f32 * CAIXA_H;
        let (nome, conta) = &b.linhas[k];
        let cy = ly + CAIXA_H * 0.5;
        if k == b.linha {
            t.ret(x + 8.0, ly, ORDEM_W - 16.0, CAIXA_H, 4.0, argb(0xff3c3c3c));
            foco = Some(ly);
        }
        if marcada(k) { t.fino(icon::CHECK, x + 32.0, cy, 24.0, BRANCO); }
        let mut cw = 0.0;
        if let Some(c) = conta {
            let c = com_pontos(&c.to_string());
            cw = t.mede(R26, &c);
            t.fala(R26, x + ORDEM_W - 26.0 - cw, cy + 1.0, &c, CINZA);
        }
        t.fala_ate(R26, x + 56.0, cy + 1.0, nome, ORDEM_W - 96.0 - cw, BRANCO);
        t.list.alvo_foco((x + 8.0) * s, ly * s, (ORDEM_W - 16.0) * s, CAIXA_H * s, k == b.linha, |ui, n| ui.xbox.bib.linha = n, k);
    }
    if let Some(ly) = foco { t.foco_b(x + 8.0, ly, ORDEM_W - 16.0, CAIXA_H, 2.0, 4.0); }
}

fn coluna(t: &mut Tela) {
    let ui = t.ui;
    let (s, rh, b) = (t.r.s, t.r.h, &ui.xbox.bib);
    t.ret(0.0, 0.0, 443.0, rh, 0.0, FUNDO_B);
    t.ret(443.0, 13.0, 1.0, rh - 27.0, 0.0, FIO);
    t.avatar(80.0, 76.0, 55.0);
    t.fala_ate(R26, 152.0, 105.0, ui.gamertag.as_deref().unwrap_or("Meus jogos e apps"), 275.0, CINZA);
    t.ret(64.0, 191.0, 332.0, 56.0, 28.0, argb(0xff1f1f1f));
    let pagina = na_coluna(ui);
    for (n, (nome, icone, cy, ir)) in COLUNA.into_iter().enumerate() {
        let foco = b.zona == Zona::Lateral && b.lateral == n;
        let sub = icone.is_none();
        let (y, h) = if sub { (cy - 22.0, 44.0) } else { (cy - 28.0, 56.0) };
        if n == pagina {
            t.ret(0.0, y, 442.0, h, 0.0, CAIXA);
            t.ret(434.0, y, 8.0, h, 3.0, VIVO);
        }
        if let Some((g, d)) = icone { t.fino(g, 98.0, cy, d, BRANCO); }
        let cor = if sub { CINZA } else { BRANCO };
        let conta = match ir {
            Ir::Lista(v) => Some(b.contas[v as usize]),
            Ir::Fila => Some(ui.downloads_ativos as usize).filter(|&n| n > 0),
            Ir::Fontes => Some(ui.catalogue_sources).filter(|&n| n > 0),
            _ => None,
        };
        let mut cabe = 240.0;
        if let Some(c) = conta {
            let c = com_pontos(&c.to_string());
            let cw = t.mede(R26, &c);
            cabe = 241.0 - cw;
            t.fala(R26, if sub { 391.0 } else { 396.0 } - cw, cy + 2.0, &c, cor);
        }
        // O nome comprido aperta um pouco antes de ser cortado: a conta fica sempre inteira.
        let fator = (cabe / t.mede(R26, nome).max(1.0)).clamp(0.78, 1.0);
        if ir == Ir::Buscar { t.menor(D48, 0.545, 143.0, cy - 1.0, nome, 240.0, cor); } else { t.menor(R26, fator, 143.0, cy, nome, cabe, cor); }
        if foco { if ir == Ir::Buscar { t.foco_b(64.0, y, 332.0, h, 5.0, 28.0); } else { t.foco_b(64.0, y, 348.0, h, 2.0, 5.0); } }
        t.list.alvo_foco(0.0, y * s, 442.0 * s, h * s, foco, |ui, n| (ui.xbox.bib.zona, ui.xbox.bib.lateral, ui.xbox.bib.aberta) = (Zona::Lateral, n, false), n);
    }
    t.ret(37.0, 594.0, 374.0, 1.0, 0.0, FIO);

    // O que está baixando agora, em cima do disco.
    if let Some(d) = ui.downloads.iter().find(|d| !d.velocidade.is_empty()) {
        t.fala_ate(R26, 80.0, rh - 262.0, &d.titulo, 330.0, BRANCO);
        t.fala(R26, 80.0, rh - 227.0, "Baixando…", CINZA);
        let vw = t.mede(R26, &d.velocidade);
        t.fala(R26, 391.0 - vw, rh - 227.0, &d.velocidade, CINZA);
        let quanto = if d.percentual.is_empty() { d.tamanho.clone() } else { format!("{}, {}", d.tamanho, d.percentual) };
        t.fala_ate(R26, 80.0, rh - 192.0, &quanto, 330.0, CINZA);
    }
    let (livre, total) = b.disco;
    if total == 0 { return; }
    let usado = (1.0 - livre as f64 / total as f64) as f32;
    t.fala(R26, 80.0, rh - 131.0, "Armazenamento", BRANCO);
    t.fala_ate(R26, 80.0, rh - 90.0, &format!("{} livres", espaco(livre)), 226.0, CINZA);
    let (cx, cy, d) = (351.5, rh - 113.0, 75.0);
    for (quanto, cor) in [(2.0, FIO), (usado, argb(0xff388e3c))] { t.list.arco((cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, 4.0 * s, quanto, cor); }
    let pct = format!("{:.0}%", usado * 100.0);
    let pw = t.mede(R20, &pct);
    t.fala(R20, cx - pw * 0.5, cy + 1.0, &pct, BRANCO);
}

/// "300 GB", "1,4 TB".
fn espaco(b: u64) -> String {
    let gb = b as f64 / (1u64 << 30) as f64;
    if gb >= 1024.0 { format!("{:.1} TB", gb / 1024.0).replace('.', ",") } else { format!("{gb:.0} GB") }
}

fn blocos(t: &mut Tela, lib: &Library, visiveis: &[u32]) {
    let ui = t.ui;
    let m = &ui.motion;
    let (s, rh, total) = (t.r.s, t.r.h, visiveis.len());
    if total == 0 {
        vazio(t);
        return;
    }
    let g = grade(t.r.w * s, rh * s, total);
    let (col, gy) = (g.columns as usize, g.y / s);
    let topo = gy - 26.0;
    let desceu = m.scroll.get(ui.scroll) / s;
    t.list.set_clip_band(topo * s, (rh + 10.0) * s);
    t.list.set_clip_feather(mix(1.0, 24.0, (desceu / 60.0).clamp(0.0, 1.0)) * s, 1.0);
    let primeira = (((desceu - (gy - topo)) / PASSO).floor() as i32).max(0) as usize;
    let ultima = (((desceu + rh - gy) / PASSO).ceil().max(0.0) as usize + 1).min(total.div_ceil(col));
    let entra = m.grid_in.ease(0.0, crate::motion::SECTION_IN);
    let at = t.list.mark();
    let mut focado = None;
    t.list.recorte(true);
    for k in primeira * col..(ultima * col).min(total) {
        let i = visiveis[k] as usize;
        let (x, y) = (GX + (k % col) as f32 * PASSO, gy + (k / col) as f32 * PASSO - desceu);
        let foco = ui.xbox.bib.zona == Zona::Grade && k == ui.selected;
        t.quadrada(lib, i, x, y, LADO);
        if foco && ui.grid_preview == Some(k) && ui.media_ready {
            t.list.media(x * s, y * s, LADO * s, LADO * s, m.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, CANTO * s);
        }
        if !foco { t.marcas(lib, i, x, y); }
        t.list.alvo_foco(x * s, y * s, LADO * s, LADO * s, foco, |ui, i| {
            ui.xbox.bib.na_grade();
            (ui.focus, ui.selected, ui.foco_do_mouse) = (Focus::Grid, i, true);
        }, k);
        if foco { focado = Some((i, x, y)); }
    }
    if let Some((i, x, y)) = focado {
        t.tarja(x, y, LADO, LADO, LADO, lib.title(i), 1.0);
        t.andamento(lib, i, x, y, LADO);
        t.foco_b(x, y, LADO, LADO, 8.0, CANTO);
    }
    if entra < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - entra) * 24.0 * s, entra); }
    t.list.recorte(false);
}

/// A lista sem jogo nenhum: o porquê e a saída.
fn vazio(t: &mut Tela) {
    let ui = t.ui;
    let b = &ui.xbox.bib;
    let (a, b) = if !ui.query.is_empty() { ("Nada encontrado", "Tente outro nome ou menos letras.") }
        else if b.filtro != Filtro::Todos || (ui.source_filter == layout::ABA_CLASSICOS && ui.console_classicos.is_some()) { ("Nenhum jogo com este filtro", "Escolha a primeira linha em Filtros para ver a lista inteira.") }
        else if vista(ui) == Vista::Favoritos { ("Nenhum favorito ainda", "Aperte X em cima de um jogo para guardar aqui.") }
        else if ui.source_filter == layout::ABA_XBOX { ("Nenhum jogo do Xbox", "Entre na sua conta em Gerenciar, na parte do Xbox.") }
        else if ui.source_filter == layout::ABA_CLASSICOS { ("Nenhum clássico aqui", "Os jogos de console das fontes e as ROMs aparecem sozinhos.") }
        else { ("Nenhum jogo aqui", "Os jogos deste PC aparecem sozinhos.") };
    let meio = GX + (t.r.w - GX - FIM) * 0.5;
    let aw = t.mede(D48, a) * 0.75;
    t.menor(D48, 0.75, meio - aw * 0.5, 610.0, a, 1200.0, BRANCO);
    let bw = t.mede(R26, b);
    t.fala(R26, meio - bw * 0.5, 662.0, b, CINZA);
}

impl Tela<'_, '_, '_> {
    /// O foco desta página: o verde do console, mais escuro que o do Início.
    fn foco_b(&mut self, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32) { self.borda_de(argb(0xff1b7319), x, y, w, h, folga, raio); }
    /// As caixinhas dos cantos: a seta de quem falta instalar, o coração dos favoritos, e o
    /// que está baixando ou aberto.
    fn marcas(&mut self, lib: &Library, i: usize, x: f32, y: f32) {
        self.andamento(lib, i, x, y, LADO);
        let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD) <= 100;
        if !lib.instalado(i) && !baixando {
            self.ret(x + 164.0, y + 160.0, 32.0, 32.0, 5.0, argb(0xc8202020));
            self.fino(icon::DOWNLOAD, x + 180.0, y + 176.0, 25.0, BRANCO);
        }
        if lib.favorite[i] && vista(self.ui) != Vista::Favoritos {
            self.ret(x + 164.0, y + 10.0, 32.0, 32.0, 5.0, argb(0xc8202020));
            self.fino(icon::HEART_FILL, x + 180.0, y + 26.0, 20.0, BRANCO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{temas::Tema, Pending};

    fn lib() -> Library {
        let mut l = Library::default();
        for (k, (nome, fonte, alvo)) in [("Beta", Source::Steam, "steam://rungameid/1"), ("Alfa", Source::Local, "C:/a.exe"), ("Gama", Source::Xbox, "xbox:x"), ("Delta", Source::Catalogue, "magnet:?x")].into_iter().enumerate() {
            let i = l.push(nome, fonte, 0, 0);
            l.set_target(i, alvo);
            l.minutes[i] = [5, 90, 0, 0][k];
            l.last_played[i] = [200, 100, 0, 0][k];
        }
        l.favorite[2] = true;
        l
    }
    fn ui() -> UiState { UiState { tema: Tema::Xbox, screen: Screen::Library, focus: Focus::Grid, ..Default::default() } }
    fn nomes(ui: &UiState, l: &Library) -> Vec<String> {
        crate::filtrar(l, &l.sorted_by_title(), ui).into_iter().map(|i| l.title(i as usize).to_string()).collect()
    }
    fn aperta(ui: &mut UiState, l: &Library, mut p: Pending) -> Pending {
        let n = nomes(ui, l).len();
        passo(ui, &mut p, l, n, 6);
        p
    }

    #[test]
    fn as_tres_listas_a_ordem_e_o_filtro() {
        let l = lib();
        let mut u = ui();
        assert!(!nomes(&u, &l).contains(&"Delta".to_string()), "o do catálogo nunca entra");
        u.xbox.bib.vista = Vista::Favoritos;
        assert_eq!(nomes(&u, &l), ["Gama"]);
        u.xbox.bib.vista = Vista::Completa;
        assert_eq!(nomes(&u, &l), ["Alfa", "Beta", "Gama"]);
        u.xbox.bib.ordem = Ordem::Recentes;
        assert_eq!(nomes(&u, &l), ["Beta", "Alfa", "Gama"]);
        u.xbox.bib.ordem = Ordem::MaisJogados;
        assert_eq!(nomes(&u, &l), ["Alfa", "Beta", "Gama"]);
        u.xbox.bib.filtro = Filtro::Nunca;
        assert_eq!(nomes(&u, &l), ["Gama"]);
        // Nos outros temas nada disso vale.
        u.tema = Tema::Tungsten;
        assert!(nomes(&u, &l).contains(&"Alfa".to_string()));
        for o in Ordem::TODAS { assert_eq!(Ordem::de_chave(o.chave()), o); }
    }

    #[test]
    fn da_grade_a_todo_lugar_e_de_volta() {
        let l = lib();
        let mut u = ui();
        // Para a coluna, e dela para a biblioteca completa.
        aperta(&mut u, &l, Pending { left: 1, ..Default::default() });
        assert_eq!((u.xbox.bib.zona, u.xbox.bib.lateral), (Zona::Lateral, 1));
        aperta(&mut u, &l, Pending { down: 3, ..Default::default() });
        aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
        assert_eq!((vista(&u), u.xbox.bib.zona, u.source_filter), (Vista::Completa, Zona::Grade, 0));
        // Para cima: a ordem, e dela as abas.
        aperta(&mut u, &l, Pending { up: 1, ..Default::default() });
        assert_eq!(u.xbox.bib.zona, Zona::Ordem);
        aperta(&mut u, &l, Pending { up: 1, ..Default::default() });
        assert_eq!(u.xbox.bib.zona, Zona::Abas);
        aperta(&mut u, &l, Pending { right: 1, ..Default::default() });
        aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
        assert_eq!(u.source_filter, 1);
        aperta(&mut u, &l, Pending { down: 1, ..Default::default() });
        aperta(&mut u, &l, Pending { right: 1, ..Default::default() });
        assert_eq!(u.xbox.bib.zona, Zona::Filtro);
        // A caixa abre, escolhe e fecha; o B dela só fecha.
        aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
        assert!(u.xbox.bib.aberta);
        let p = aperta(&mut u, &l, Pending { back: true, ..Default::default() });
        assert!(!u.xbox.bib.aberta && !p.back, "o B não sai da biblioteca com a caixa aberta");
        aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
        aperta(&mut u, &l, Pending { down: 4, ..Default::default() });
        aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
        assert_eq!((u.xbox.bib.filtro, u.xbox.bib.aberta), (Filtro::Nunca, false));
        // Trocar de aba larga o filtro; na grade, o B é do laço.
        aperta(&mut u, &l, Pending { tab_next: true, ..Default::default() });
        assert_eq!((u.source_filter, u.xbox.bib.filtro, u.xbox.bib.zona), (2, Filtro::Todos, Zona::Grade));
        assert!(aperta(&mut u, &l, Pending { back: true, ..Default::default() }).back);
        // A volta das abas não cai fora da biblioteca completa.
        aperta(&mut u, &l, Pending { tab_prev: true, ..Default::default() });
        aperta(&mut u, &l, Pending { tab_prev: true, ..Default::default() });
        assert_eq!((u.source_filter, vista(&u)), (0, Vista::Completa));
        aperta(&mut u, &l, Pending { tab_prev: true, ..Default::default() });
        assert_eq!(u.source_filter, SOURCES.len() - 1);
    }

    #[test]
    fn os_atalhos_da_coluna_saem_pelo_cabecalho() {
        let l = lib();
        for (n, foco) in [(2, layout::H_SETTINGS), (5, layout::H_SETTINGS), (6, layout::H_DOWNLOADS), (7, layout::H_SETTINGS)] {
            let mut u = ui();
            (u.xbox.bib.zona, u.xbox.bib.lateral) = (Zona::Lateral, n);
            let p = aperta(&mut u, &l, Pending { accept: true, ..Default::default() });
            assert!(p.accept && u.focus == Focus::Header(foco), "{}", COLUNA[n].0);
        }
        let mut u = ui();
        (u.xbox.bib.zona, u.xbox.bib.lateral) = (Zona::Lateral, 0);
        assert!(aperta(&mut u, &l, Pending { accept: true, ..Default::default() }).toggle_search);
    }

    #[test]
    fn a_grade_da_biblioteca_cabe_em_toda_tela() {
        for sobe in [0.0, SEM_ABAS] {
            SOBE.with(|s| s.set(sobe));
            for (w, h, col) in [(1280.0, 720.0, 6), (1920.0, 1080.0, 6), (3840.0, 2160.0, 6), (2560.0, 1080.0, 8)] {
                let g = grade(w, h, 164);
                assert_eq!(g.columns, col, "{w}x{h}");
                assert!(g.x + g.width <= w && g.height >= g.cell_h);
            }
        }
        SOBE.with(|s| s.set(0.0));
    }
}
