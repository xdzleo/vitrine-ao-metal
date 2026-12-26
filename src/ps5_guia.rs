//! O CENTRO DE CONTROLE do tema PS5ish: o botão PS, nas medidas, nas cores e no tempo da tela
//! do console (lidas quadro a quadro em 1920×1080, ver `ps5ish.rs` para a régua).
//!
//! São três andares: os CARTÕES, onde o foco começa (o que está em foco cresce); a BARRA de
//! ícones no pé, que a pessoa arruma como quiser (Opções); e o PAINEL do ícone escolhido, por
//! cima dele, com o menu curto ao lado da linha (Opções de novo). Os painéis que leem o PC
//! (saída de som, microfone, música) usam o retrato de `guia_pc.rs`.

use crate::{
    console_model::{Action, DoGuia, Input, Page, PowerAction},
    controller_glyphs::Button,
    layout::{self, Fonts, Gesto, QuadList, Screen, SettingsSection, UiState},
    library::Library,
    listas::Prateleira,
    ps5_icones as ic,
    ps5ish::*,
    ps5ish_folha::{self as folha, Img},
    text::Atlas,
    theme::{alpha, Color},
    xbox_social::{ABA_DISCORD, ABA_WHATSAPP},
};
use std::cell::Cell;

/// O número da captura entre as capas pedidas (`ui.ps5_capas`): não é o de jogo nenhum.
pub const FOTO: u32 = u32::MAX - 1;

/* ------------------------------------------------------------------ */
/* A barra                                                             */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Botao { Inicio, Seletor, Avisos, GameBase, Musica, Downloads, Som, Mic, Acessorios, Perfil, Energia, Trofeus, Captura, Desempenho }

/// Cada controle: a chave em `preferencias.txt`, o nome e o ícone. Os onze primeiros são os do
/// console, na ordem de fábrica; os três últimos são do Tungsten e começam guardados.
const TODOS: [(Botao, &str, &str, char); 14] = [
    (Botao::Inicio, "inicio", "Início", ic::CASA),
    (Botao::Seletor, "seletor", "Seletor", ic::PILHA),
    (Botao::Avisos, "avisos", "Notificações", ic::SINO),
    (Botao::GameBase, "gamebase", "Game Base", ic::BASE),
    (Botao::Musica, "musica", "Música", ic::NOTA),
    (Botao::Downloads, "downloads", "Downloads", ic::BAIXAR),
    (Botao::Som, "som", "Som", ic::SOM),
    (Botao::Mic, "mic", "Mic", ic::MIC),
    (Botao::Acessorios, "acessorios", "Acessórios", ic::CONTROLE),
    (Botao::Perfil, "perfil", "Perfil", ic::ROSTO),
    (Botao::Energia, "energia", "Energia", ic::ENERGIA),
    (Botao::Trofeus, "trofeus", "Troféus", ic::TROFEU),
    (Botao::Captura, "captura", "Captura", ic::CAPTURA),
    (Botao::Desempenho, "desempenho", "Desempenho", ic::MEDIDOR),
];
const DE_FABRICA: usize = 11;
fn nome_de(b: Botao) -> &'static str { TODOS[b as usize].2 }
/// Os que não saem da barra: sem eles não há como voltar ao Início, ao jogo ou desligar.
fn fixo(b: Botao) -> bool { matches!(b, Botao::Inicio | Botao::Seletor | Botao::Energia) }

/// A barra na ordem da pessoa, e o que ela guardou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Barra { pub(crate) vista: Vec<Botao>, pub(crate) guardados: Vec<Botao> }

impl Default for Barra {
    fn default() -> Self {
        let de = |r: std::ops::Range<usize>| TODOS[r].iter().map(|b| b.0).collect();
        Barra { vista: de(0..DE_FABRICA), guardados: de(DE_FABRICA..TODOS.len()) }
    }
}

impl Barra {
    /// "inicio,som,...;captura,...": a barra, e os guardados depois do ponto e vírgula. Vazio (ou
    /// só com nomes que não existem) é a de fábrica; o que faltar volta para o lugar de origem.
    pub fn ler(texto: &str) -> Barra {
        let mut visto: Vec<Botao> = Vec::new();
        let mut parte = |t: &str| -> Vec<Botao> {
            let mut v = Vec::new();
            for b in t.split(',').filter_map(|n| TODOS.iter().find(|b| b.1 == n.trim())).map(|b| b.0) {
                if !visto.contains(&b) { visto.push(b); v.push(b); }
            }
            v
        };
        let (a, b) = texto.split_once(';').unwrap_or((texto, ""));
        let (mut vista, mut guardados) = (parte(a), parte(b));
        if vista.is_empty() { return Barra::default(); }
        for (n, b) in TODOS.iter().enumerate() {
            if !vista.contains(&b.0) && !guardados.contains(&b.0) { if n < DE_FABRICA { vista.push(b.0); } else { guardados.push(b.0); } }
        }
        // Um que não sai da barra, guardado à mão no arquivo.
        vista.extend(guardados.iter().copied().filter(|b| fixo(*b)));
        guardados.retain(|b| !fixo(*b));
        Barra { vista, guardados }
    }
    pub fn texto(&self) -> String {
        let junta = |v: &[Botao]| v.iter().map(|b| TODOS[*b as usize].1).collect::<Vec<_>>().join(",");
        if *self == Barra::default() { String::new() } else { format!("{};{}", junta(&self.vista), junta(&self.guardados)) }
    }
    fn onde(&self, b: Botao) -> usize { self.vista.iter().position(|x| *x == b).unwrap_or(0) }
}

/* ------------------------------------------------------------------ */
/* Os avisos                                                           */
/* ------------------------------------------------------------------ */

/// Um aviso desta sessão, no painel Notificações.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aviso { pub icone: char, pub titulo: String, pub texto: String, pub hora: String, pub novo: bool }

/// Guarda um aviso, o mais novo primeiro.
pub fn avisar(ui: &mut UiState, icone: char, titulo: &str, texto: &str) {
    let aviso = Aviso { icone, titulo: titulo.into(), texto: texto.into(), hora: ui.console_clock.clone(), novo: true };
    ui.ps5_avisos.insert(0, aviso);
    ui.ps5_avisos.truncate(30);
}

/// O "Não perturbe" está valendo: ele mora no centro de controle deste tema, e só nele.
pub fn quieto(ui: &UiState) -> bool { ui.ps5_quieto && ui.tema == crate::temas::Tema::Ps5ish }

/* ------------------------------------------------------------------ */
/* O estado                                                            */
/* ------------------------------------------------------------------ */

/// A barra sendo arrumada: em que fileira o foco está, em qual, e se o ícone está na mão.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Arruma { guardados: bool, sel: usize, segura: bool }

const CARTOES_MAX: usize = 8;

/// Onde o foco está no centro de controle, e o que nele se mexe.
#[derive(Clone, Debug, Default)]
pub struct Controle {
    /// Já foi aberto nesta visita (o foco começa sempre no primeiro cartão).
    visto: bool,
    botao: usize,
    na_barra: bool,
    cartao: usize,
    painel: Option<Botao>,
    sel: usize,
    /// O menu curto ao lado da linha (ou do cartão) em foco, e a frase dele.
    lateral: Option<usize>,
    arruma: Option<Arruma>,
    /// A Game Base: a lista aberta (ver `BASES`), e o foco nos ícones dela.
    base: usize,
    no_trilho: bool,
    /// Os troféus do jogo aberto (ouro, prata, bronze), contados ao abrir.
    tacas: Option<[u32; 3]>,

    /* o que se mexe */
    idade: f32,
    abre: f32,
    cresce: [f32; CARTOES_MAX],
    brilho: f32,
    disco: [f32; TODOS.len()],
    /// De 0 (os cartões) a 1 (o painel).
    troca: f32,
    ao_lado: f32,
    /// Quanto a fileira de cartões correu para a esquerda, e para onde vai.
    lado: Cell<(f32, f32)>,
    rola: Cell<(f32, f32)>,
}

impl Controle {
    pub(crate) fn foco(&self) -> u64 {
        let a = self.arruma.map_or(0, |a| 1 + a.sel as u64 * 4 + a.guardados as u64 * 2 + a.segura as u64);
        mistura(&[self.botao as u64, self.na_barra as u64, self.cartao as u64, self.painel.map_or(0, |p| 1 + p as u64), self.sel as u64, self.lateral.map_or(0, |l| 1 + l as u64), a, self.base as u64 * 2 + self.no_trilho as u64])
    }
    fn aberto_em(botao: usize) -> Controle { Controle { visto: true, botao, ..Default::default() } }
}

fn jogando(ui: &UiState) -> bool { !ui.running_name.is_empty() }

/// O centro de controle (ou uma página dele) está na tela do tema.
pub fn no_controle(ui: &UiState) -> bool {
    ui.tema == crate::temas::Tema::Ps5ish && ui.screen == Screen::Console && matches!(ui.console.page, Page::Quick | Page::Power | Page::Confirm(_))
}
/// O Seletor está aberto: a lista de janelas que chegar é dele.
pub fn no_seletor(ui: &UiState) -> bool { no_controle(ui) && ui.ps5.controle.painel == Some(Botao::Seletor) }

/// A cada quadro: abrindo agora, o foco vai para o primeiro cartão. A página da energia (o
/// menu da foto a abre, e o "não" das confirmações volta a ela) é o painel Energia.
pub(crate) fn chegar(ui: &mut UiState) {
    if !no_controle(ui) {
        ui.ps5.controle.visto = false;
        return;
    }
    if !ui.ps5.controle.visto {
        ui.ps5.controle = Controle::aberto_em(ui.ps5_barra.onde(Botao::Seletor));
        ui.ps5.controle.tacas = tacas_do_aberto(ui);
    }
    if ui.console.page == Page::Power {
        let (do_inicio, sel, recado) = (ui.console.energia_do_inicio, ui.console.selected, std::mem::take(&mut ui.console.message));
        ui.console.open(Page::Quick);
        (ui.console.energia_do_inicio, ui.console.message) = (do_inicio, recado);
        // O "não" volta à linha de onde a pergunta saiu, seja qual for o painel.
        if ui.ps5.controle.painel.is_none() {
            abrir(ui, Botao::Energia);
            ui.ps5.controle.sel = if do_inicio && sel == 0 { 0 } else { (sel + 1).min(ENERGIA.len() - 1) };
        }
    }
}

/// Os troféus do jogo aberto pelo perfil baixado: ouro, prata e bronze.
fn tacas_do_aberto(ui: &UiState) -> Option<[u32; 3]> {
    let p = ui.perfil.dados.as_ref()?;
    let j = p.jogos.iter().find(|j| !j.nome.is_empty() && j.nome.eq_ignore_ascii_case(&ui.running_name))?;
    crate::ps5_trofeus::tacas_do_jogo(j)
}

fn abrir(ui: &mut UiState, qual: Botao) {
    let botao = ui.ps5_barra.vista.iter().position(|b| *b == qual).unwrap_or(ui.ps5.controle.botao);
    let c = &mut ui.ps5.controle;
    (c.na_barra, c.botao, c.painel, c.sel, c.lateral, c.rola) = (true, botao, Some(qual), 0, None, Cell::new((0.0, 0.0)));
    (c.base, c.no_trilho) = (0, false);
}

/// O painel do som já aberto (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    ui.ps5.controle = Controle::aberto_em(0);
    abrir(ui, Botao::Som);
}

/// As listas da Game Base: a aba da página, o ícone e o nome.
const BASES: [(usize, char, &str); 3] = [(0, ic::AMIGOS, "Amigos"), (ABA_DISCORD, ic::FONE, "Discord"), (ABA_WHATSAPP, ic::BALOES, "WhatsApp")];

/// A aba da página que a Game Base aberta mostra: é a lista de que ela precisa agora.
pub fn base_aberta(ui: &UiState) -> Option<usize> {
    (no_controle(ui) && ui.ps5.controle.painel == Some(Botao::GameBase)).then(|| BASES[ui.ps5.controle.base.min(2)].0)
}
/// Volta para a Game Base de onde uma conversa saiu.
pub fn voltar_a_base(ui: &mut UiState) {
    let aba = ui.social.aba;
    let sel = ui.social.sel;
    ui.ps5.controle = Controle::aberto_em(0);
    abrir(ui, Botao::GameBase);
    let c = &mut ui.ps5.controle;
    c.base = BASES.iter().position(|b| b.0 == aba).unwrap_or(0);
    // O botão do alto vem antes das conversas.
    c.sel = sel + 1;
}

/// Só nas capturas (`--xbox-foco linha,posição`): 0 a barra, 1 os cartões, de 2 em diante os
/// painéis na ordem de `TODOS`, 20 a barra sendo arrumada; 100 a mais, com o menu ao lado.
pub(crate) fn por_foco(ui: &mut UiState, linha: usize, qual: usize) {
    let (lateral, linha) = ((linha >= 100).then_some(0), linha % 100);
    if ui.ps5_avisos.is_empty() {
        for (g, a, b) in [(ic::BAIXAR, "Download concluído", "Hades"), (ic::TROFEU, "Primeira vitória", "Vença a primeira luta"), (ic::CAPTURA, "Captura salva", "Imagens › Vitrine")] { avisar(ui, g, a, b); }
    }
    ui.ps5.controle = Controle::aberto_em(ui.ps5_barra.onde(Botao::Seletor));
    match linha {
        0 => (ui.ps5.controle.na_barra, ui.ps5.controle.botao) = (true, qual.min(ui.ps5_barra.vista.len() - 1)),
        1 => ui.ps5.controle.cartao = qual,
        20 => ui.ps5.controle.arruma = Some(Arruma { guardados: qual >= 100, sel: qual % 100, segura: false }),
        n => { abrir(ui, TODOS[(n - 2).min(TODOS.len() - 1)].0); ui.ps5.controle.sel = qual; }
    }
    ui.ps5.controle.lateral = lateral;
    ui.ps5.controle.tacas = tacas_do_aberto(ui);
}

/// Avança o que se mexe. Devolve se ainda anda.
pub(crate) fn animar(ui: &mut UiState, dt: f32) -> bool {
    if !no_controle(ui) { return false; }
    let (foco_t, reduzido) = (ui.ps5.foco_t, ui.motion.reduced);
    let dono = ui.ps5_barra.vista.get(ui.ps5.controle.botao).copied();
    let c = &mut ui.ps5.controle;
    let em_painel = c.painel.is_some();
    let na_barra = c.na_barra && !em_painel && c.arruma.is_none();
    // Um quadro longo (o primeiro depois de abrir) não pula a entrada.
    let dt = if reduzido { 9.0 } else { dt.min(0.05) };
    c.idade = (c.idade + dt).min(FAZ_TEMPO);
    let mut anda = perto(&mut c.abre, 1.0, dt, 0.060) | (c.idade < 0.35);
    for (k, v) in c.cresce.iter_mut().enumerate() {
        anda |= perto(v, (!c.na_barra && !em_painel && k == c.cartao) as u8 as f32, dt, RAPIDO);
    }
    // A barra acende três quadros depois de o foco chegar nela.
    let brilho = if em_painel { 0.20 } else if na_barra { 1.0 } else { 0.52 };
    anda |= if na_barra && foco_t < 0.05 && !reduzido { true } else { perto(&mut c.brilho, brilho, dt, RAPIDO) };
    for (k, v) in c.disco.iter_mut().enumerate() {
        let foco = na_barra && dono == Some(TODOS[k].0);
        anda |= if foco && foco_t < 0.08 && !reduzido { true } else { perto(v, foco as u8 as f32, dt, if foco { 0.14 } else { RAPIDO }) };
    }
    // Os cartões somem em 0,08 s, e só então o painel aparece, em 0,13 s.
    let antes = c.troca;
    c.troca = if em_painel { (c.troca + dt / 0.21).min(1.0) } else { (c.troca - dt / 0.15).max(0.0) };
    anda |= c.troca != antes;
    anda |= perto(&mut c.ao_lado, c.lateral.is_some() as u8 as f32, dt, RAPIDO);
    for v in [&c.lado, &c.rola] {
        let (mut agora, alvo) = v.get();
        anda |= perto(&mut agora, alvo, dt, RAPIDO);
        v.set((agora, alvo));
    }
    anda
}

/* ------------------------------------------------------------------ */
/* Os cartões                                                          */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cartao { Voltar, Guardados, Trofeus, Dlss5, Overlay, Ultimo, Downloads, Novidades, Loja, Foto }

/// Com um jogo aberto, primeiro o que é dele; sem jogo, a ordem do console: as dicas (aqui, a
/// loja), a captura nova e as novidades.
fn cartoes(ui: &UiState) -> Vec<Cartao> {
    let foto = ui.ps5.pc.foto.is_some();
    let mut v = Vec::new();
    if jogando(ui) {
        v.push(Cartao::Voltar);
        if matches!(ui.conquistas_estado, Some(Ok(()))) { v.push(Cartao::Trofeus); }
        if crate::retomar::quantos() > 0 { v.push(Cartao::Guardados); }
        if ui.dlss5.is_some() { v.push(Cartao::Dlss5); }
        if ui.overlay_jogo { v.push(Cartao::Overlay); }
        if ui.downloads_ativos > 0 { v.push(Cartao::Downloads); }
        v.push(Cartao::Loja);
        if foto { v.push(Cartao::Foto); }
        return v;
    }
    if crate::retomar::quantos() > 0 { v.push(Cartao::Guardados); }
    v.push(Cartao::Loja);
    if foto { v.push(Cartao::Foto); }
    if novidade(ui).is_some() { v.push(Cartao::Novidades); }
    if ui.home_count > 0 { v.push(Cartao::Ultimo); }
    if ui.downloads_ativos > 0 { v.push(Cartao::Downloads); }
    v
}
fn novidade(ui: &UiState) -> Option<u32> {
    ui.xbox_grupos.iter().find(|g| g.0 == Prateleira::Lancamentos).and_then(|g| g.1.first().copied())
}

/* ------------------------------------------------------------------ */
/* Os painéis                                                          */
/* ------------------------------------------------------------------ */

/// Uma frase do menu curto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op { Voltar, Abrir(u32), Pagina(u32), Fechar, Janela(usize), FecharJanela(usize), Saida(usize), Conversa(usize, usize), NaPagina(usize, usize) }

/// O que o X faz numa linha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Faz {
    Nada,
    Acao(Action),
    Abre(Page),
    Ajustes(SettingsSection),
    Energia(PowerAction),
    Volume,
    Mic,
    Quieto,
    /// Uma conversa: a aba da página e a posição na lista.
    Conversa(usize, usize),
    /// A página da Game Base numa aba.
    Aba(usize),
    /// O menu curto da linha, sem precisar do Opções.
    Menu,
}

struct Item { l: LinhaDoPainel, faz: Faz, ops: Vec<(Op, String)> }

fn item(selo: Selo, nome: &str, faz: Faz) -> Item {
    Item { l: LinhaDoPainel { selo, nome: nome.into(), ..Default::default() }, faz, ops: Vec::new() }
}
/// Uma linha que só diz alguma coisa.
fn nota(texto: &str) -> Item { item(Selo::Nada, texto, Faz::Nada).apagada(true) }
impl Item {
    fn valor(mut self, v: impl Into<String>) -> Self { self.l.valor = v.into(); self }
    fn sub(mut self, v: impl Into<String>) -> Self { self.l.sub = v.into(); self }
    fn secao(mut self, v: &str) -> Self { self.l.secao = v.into(); self }
    fn explica(mut self, v: &str) -> Self { self.l.explica = v.into(); self }
    fn liga(mut self, v: bool) -> Self { self.l.liga = Some(v); self }
    fn distintivo(mut self) -> Self { self.l.nivel_da_conta = !self.l.valor.is_empty(); self }
    fn nivel(mut self, porcento: u8) -> Self {
        let n = porcento.min(100);
        (self.l.nivel, self.l.valor) = (Some(n as f32 / 100.0), n.to_string());
        self
    }
    fn apagada(mut self, v: bool) -> Self { self.l.apagada = v; self }
    fn ops(mut self, v: Vec<(Op, String)>) -> Self { self.ops = v; self }
}

/// As linhas da energia. As do console primeiro, com o que cada uma faz.
const ENERGIA: [(PowerAction, &str, char, &str); 5] = [
    (PowerAction::Repouso, "Entrar no modo de repouso", ic::ENERGIA, "Suspende o PC e gasta pouca energia. O jogo e os apps continuam de onde estavam."),
    (PowerAction::Shutdown, "Desligar o PC", ic::DESLIGAR, "Fecha todos os jogos e apps e desliga o PC. Escolha esta antes de tirar da tomada."),
    (PowerAction::Restart, "Reiniciar o PC", ic::REINICIO, "Fecha todos os jogos e apps e liga o PC de novo."),
    (PowerAction::Exit, "Encerrar o Matrix", ic::SAIR, "Fecha só o Matrix. O jogo aberto continua aberto."),
    (PowerAction::Hide, "Minimizar o Matrix", ic::TELA, "O botão PS traz ele de volta."),
];

fn ops_do_aberto(ui: &UiState) -> Vec<(Op, String)> {
    let mut v = vec![(Op::Voltar, "Voltar ao jogo".to_string())];
    if ui.home_running != u32::MAX { v.push((Op::Pagina(ui.home_running), "Ir para a página do jogo".into())); }
    v.push((Op::Fechar, "Fechar jogo".into()));
    v
}
fn ops_do_jogo(i: u32) -> Vec<(Op, String)> { vec![(Op::Abrir(i), "Jogar".into()), (Op::Pagina(i), "Ir para a página do jogo".into())] }

/// As linhas do painel. Nunca vazio: o foco sempre tem onde ficar.
fn itens(ui: &UiState, lib: Option<&Library>, qual: Botao) -> Vec<Item> {
    use Selo::Icone as I;
    let guia = |d: DoGuia| Faz::Acao(Action::Guia(d));
    let nome_do = |i: u32| lib.filter(|l| (i as usize) < l.len()).map(|l| l.title(i as usize).to_string()).unwrap_or_default();
    let sem_jogo = !jogando(ui);
    let pc = &ui.ps5.pc;
    let mut v: Vec<Item> = Vec::new();
    match qual {
        Botao::Inicio | Botao::Trofeus => {}
        Botao::Seletor => {
            if !sem_jogo {
                let selo = if ui.home_running != u32::MAX { Selo::Capa(ui.home_running) } else { I(ic::CONTROLE) };
                v.push(item(selo, &ui.running_name, Faz::Acao(Action::Resume)).ops(ops_do_aberto(ui)));
            }
            // A janela do jogo já é a linha de cima.
            for (k, j) in ui.janelas.iter().enumerate().filter(|(_, j)| sem_jogo || j.hwnd != ui.ps5.janela_do_jogo) {
                v.push(item(Selo::App(j.slot), &j.titulo, Faz::Acao(Action::Switch(k + 1))).ops(vec![(Op::Janela(k), "Ir para o app".into()), (Op::FecharJanela(k), "Fechar app".into())]));
            }
            if let Some(p) = v.first_mut() { p.l.secao = "Ativos".into(); }
            for (k, &i) in ui.home_games[..ui.home_count.min(ui.home_games.len())].iter().take(8).enumerate() {
                let secao = if k > 0 { "" } else if ui.prateleira == Prateleira::Recentes { "Jogos recentes" } else { ui.prateleira.nome() };
                v.push(item(Selo::Capa(i), &nome_do(i), Faz::Acao(Action::Abrir { jogo: i, jogar: true })).secao(secao).ops(ops_do_jogo(i)));
            }
            if v.is_empty() { v.push(nota("Nenhum jogo ou app aberto")); }
        }
        Botao::Avisos => {
            v.push(item(I(ic::SILENCIO), "Não perturbe", Faz::Quieto).liga(ui.ps5_quieto).explica("Os avisos chegam aqui sem aparecer por cima do jogo."));
            for (k, a) in ui.ps5_avisos.iter().enumerate() {
                let mut i = item(I(a.icone), &a.titulo, Faz::Nada).sub(a.texto.clone()).valor(a.hora.clone()).secao(if k == 0 { "Recentes" } else { "" });
                if a.novo { i.l.ponto = Some(AZUL); }
                v.push(i);
            }
            if ui.ps5_avisos.is_empty() { v.push(nota("Nenhuma notificação").secao("Recentes")); }
        }
        Botao::GameBase => {
            // A primeira é o botão do alto; as outras, as conversas da lista aberta.
            let (aba, ..) = BASES[ui.ps5.controle.base.min(2)];
            let r = &ui.social;
            let lista = match aba { ABA_DISCORD => &r.discord.lista, ABA_WHATSAPP => &r.whatsapp.lista, _ => &r.retrato.amigos };
            v.push(if aba == 0 { item(Selo::Nada, "Buscar jogadores", Faz::Aba(2)) } else { item(Selo::Nada, "Abrir na Game Base", Faz::Aba(aba)) });
            let mut antes = "";
            for (k, a) in lista.iter().enumerate().filter(|(_, a)| a.xuid != "voltar").take(40) {
                let secao = match aba { 0 if a.nao_lida => "Novas mensagens", 0 if a.online => "Online", 0 => "Offline", ABA_DISCORD if a.xuid.starts_with("g:") => "Servidores", ABA_DISCORD => "Mensagens", _ => "Recentes" };
                let sub = if a.ultima.is_empty() || (aba == 0 && !a.nao_lida) { &a.presenca } else { &a.ultima };
                let mut i = item(Selo::Foto(a.foto.clone()), &a.gamertag, Faz::Conversa(aba, k)).sub(sub.lines().next().unwrap_or("").to_string()).secao(if secao == antes { "" } else { secao })
                    .ops(vec![(Op::Conversa(aba, k), "Abrir a conversa".into()), (Op::NaPagina(aba, k), "Ver na Game Base".into())]);
                i.l.ponto = a.online.then_some(VERDE);
                i.l.novo = a.nao_lida;
                antes = secao;
                v.push(i);
            }
            if v.len() == 1 {
                let entrar = |d: &crate::discord::Retrato, nome: &str| if matches!(d.estado, crate::discord::Estado::Pronto | crate::discord::Estado::Conectando) { "Nenhuma conversa ainda".to_string() } else { format!("Entre no {nome} pela Game Base") };
                v.push(nota(&match aba {
                    ABA_DISCORD => entrar(&r.discord, "Discord"),
                    ABA_WHATSAPP => entrar(&r.whatsapp, "WhatsApp"),
                    _ if ui.gamertag.is_none() => "Entre na sua conta para ver os amigos".into(),
                    _ => "Nenhum amigo ainda".into(),
                }));
            }
        }
        Botao::Musica => {
            match &pc.musica {
                Some(m) => {
                    let mut i = item(Selo::Arte(ui.ps5.disco_da_musica), &m.titulo, guia(DoGuia::Musica(0))).sub(m.artista.clone()).secao(if m.tocando { "Tocando agora" } else { "Em pausa" });
                    i.l.alta = true;
                    v.push(i);
                    v.push(if m.tocando { item(I(ic::PAUSA), "Pausar", guia(DoGuia::Musica(0))) } else { item(I(ic::TOCAR), "Tocar", guia(DoGuia::Musica(0))) });
                    v.push(item(I(ic::PROXIMA), "Próxima", guia(DoGuia::Musica(1))));
                    v.push(item(I(ic::ANTERIOR), "Anterior", guia(DoGuia::Musica(-1))));
                }
                None => v.push(nota("Nada tocando agora").secao("Tocando agora")),
            }
            for (k, (n, app)) in ui.ps5.midia_apps.iter().filter_map(|&a| Some((a, ui.pc.apps.get(a)?))).filter(|(_, a)| de_musica(&a.nome)).enumerate() {
                v.push(item(Selo::App(app.slot), &app.nome, Faz::Acao(Action::AbrirApp(n))).secao(if k == 0 { "Apps de música" } else { "" }));
            }
        }
        Botao::Downloads => {
            for d in ui.downloads.iter().take(8) {
                let mut i = item(I(ic::BAIXAR), &d.titulo, Faz::Acao(Action::Downloads)).valor(d.percentual.clone());
                if d.cor == 0 { i.l.cheio = Some(d.fracao); } else { i.l.sub = d.rotulo.clone(); }
                v.push(i);
            }
            if v.is_empty() { v.push(nota("Nenhum download agora")); }
            v.push(item(I(ic::PASTA), "Ver todos os downloads", Faz::Acao(Action::Downloads)));
        }
        Botao::Som => {
            let sem = !ui.audio.available;
            let saidas = pc.saidas.iter().enumerate().map(|(k, s)| (Op::Saida(k), s.nome.clone())).collect();
            v.push(item(I(ic::ENTRADA), "Saída de áudio", Faz::Menu).valor(ui.audio.device.clone()).ops(saidas));
            v.push(item(I(if ui.audio.muted { ic::MUDO } else { ic::SOM }), "Volume", Faz::Volume).nivel(ui.audio.percent).apagada(sem));
            v.push(item(I(ic::MUDO), "Mudo", Faz::Acao(Action::Mute)).liga(ui.audio.muted).apagada(sem));
        }
        Botao::Mic => {
            let m = &pc.mic;
            v.push(item(I(ic::ENTRADA), "Mic", Faz::Nada).valor(if m.tem { m.nome.as_str() } else { "Nenhum microfone" }));
            v.push(item(I(ic::MIC), "Mudo", guia(DoGuia::MicMudo)).liga(m.mudo).apagada(!m.tem));
            v.push(item(I(ic::NIVEL_DO_MIC), "Ajustar o nível do mic", Faz::Mic).nivel(m.nivel).apagada(!m.tem));
        }
        Botao::Acessorios => {
            let bateria = match ui.controle_bateria { Some(b) if b.carregando => format!("{}% · carregando", b.porcento), Some(b) => format!("{}%", b.porcento), None => String::new() };
            v.push(item(I(ic::CONTROLE), "Controle", Faz::Ajustes(SettingsSection::Controle)).valor(bateria));
            for b in ui.baterias.iter().filter(|b| b.tipo != crate::baterias::Tipo::Controle) {
                let icone = match b.tipo { crate::baterias::Tipo::Fone => ic::FONE, _ => ic::ELO };
                let estado = if b.dormindo { " · dormindo" } else if b.carregando { " · carregando" } else { "" };
                v.push(item(I(icone), &b.nome, Faz::Ajustes(SettingsSection::Controle)).valor(format!("{}{estado}", b.texto())));
            }
            v.push(item(I(ic::ENGRENAGEM), "Configurações dos acessórios", Faz::Ajustes(SettingsSection::Controle)));
        }
        Botao::Perfil => {
            let tem = ui.gamertag.is_some();
            let mut status = item(I(ic::STATUS), "Status on-line", Faz::Acao(Action::Friends)).valor(if tem { "On-line" } else { "Sem conta" });
            status.l.ponto = Some(if tem { VERDE } else { alpha(TEXTO, 0.4) });
            v.push(status);
            v.push(item(I(ic::ROSTO), "Perfil", Faz::Acao(Action::Profile)));
            v.push(item(I(ic::TROFEU), "Troféus", Faz::Acao(Action::Profile)).valor(ui.ps5.resumo.get().filter(|r| r.obtidos > 0).map(|r| milhar(r.obtidos)).unwrap_or_default()).distintivo());
            v.push(item(I(ic::PESSOA), "Trocar de conta", Faz::Ajustes(SettingsSection::Xbox)));
            v.push(item(I(ic::SAIR), "Sair", Faz::Energia(PowerAction::Exit)));
        }
        Botao::Energia => v.extend(ENERGIA.iter().map(|e| item(I(e.2), e.1, Faz::Energia(e.0)).explica(e.3))),
        Botao::Captura => {
            let nao = sem_jogo || ui.capture.busy;
            v.push(item(I(ic::FOTO), "Capturar imagem", Faz::Acao(Action::Screenshot)).apagada(nao));
            let (g, nome) = if ui.capture.recording { (ic::PARAR, "Parar a gravação") } else { (ic::GRAVAR, "Gravar vídeo") };
            v.push(item(I(g), nome, Faz::Acao(Action::Record)).apagada(nao));
            if let Some(f) = &pc.foto { v.push(item(I(ic::CAPTURA), "Ver a última captura", guia(DoGuia::Foto)).valor(f.quando.clone())); }
        }
        Botao::Desempenho => {
            v.push(item(I(ic::MEDIDOR), "FPS e temperaturas", Faz::Acao(Action::EasyFps)).liga(ui.easyfps_on));
            v.push(item(I(ic::TENDENCIA), "Ver as medidas", Faz::Abre(Page::Performance)).valor(if ui.easyfps_on && !ui.easyfps.fps.is_empty() { format!("{} FPS", ui.easyfps.fps) } else { String::new() }));
            v.push(item(I(ic::VENTO), "Ventoinhas", Faz::Abre(Page::Fans)));
            if ui.tem_quick_resume { v.push(item(I(ic::CAMADAS), "Quick resume (experimental)", Faz::Abre(Page::Guardados)).valor(crate::retomar::resumo())); }
            if ui.dlss5.is_some() && !sem_jogo { v.push(item(I(ic::CAMADAS), "DLSS 5", Faz::Abre(Page::Dlss5)).valor(ui.dlss5.as_ref().map(|d| d.resumo().to_string()).unwrap_or_default())); }
            v.push(item(I(ic::CAMADAS), "Overlay do jogo", Faz::Acao(Action::Overlay)).apagada(sem_jogo || !ui.overlay_jogo));
        }
    }
    if v.is_empty() { v.push(nota("Nada aqui")); }
    v
}
fn de_musica(nome: &str) -> bool {
    let n = nome.to_lowercase();
    ["spotify", "deezer", "tidal", "apple music", "youtube music"].iter().any(|m| n.starts_with(m))
}

/* ------------------------------------------------------------------ */
/* A navegação                                                         */
/* ------------------------------------------------------------------ */

/// As frases do menu curto de onde o foco está; vazio, não há menu.
fn ops_do_foco(ui: &UiState) -> Vec<(Op, String)> {
    let c = &ui.ps5.controle;
    match c.painel {
        Some(p) => itens(ui, None, p).into_iter().nth(c.sel).map(|i| i.ops).unwrap_or_default(),
        None if c.na_barra => Vec::new(),
        None => match cartoes(ui).get(c.cartao) {
            Some(Cartao::Voltar) => ops_do_aberto(ui),
            Some(Cartao::Ultimo) => ops_do_jogo(ui.home_games[0]),
            _ => Vec::new(),
        },
    }
}

fn fazer(ui: &mut UiState, faz: Faz, aberto: bool) -> Action {
    match faz {
        Faz::Nada | Faz::Volume | Faz::Mic => {}
        Faz::Acao(Action::Resume) if !aberto => {}
        Faz::Acao(a) => return a,
        Faz::Abre(p) => ui.console.open(p),
        Faz::Ajustes(s) => return crate::ps5_inicio::nos_ajustes(ui, s),
        // Dormir e minimizar não perdem nada: sem pergunta.
        Faz::Energia(a @ (PowerAction::Repouso | PowerAction::Hide)) => return Action::Power(a),
        Faz::Energia(a) => ui.console.open(Page::Confirm(a)),
        Faz::Quieto => ui.ps5_quieto = !ui.ps5_quieto,
        Faz::Conversa(aba, k) => {
            ui.social.trocar_aba(aba);
            ui.social.sel = k.min(ui.social.total().saturating_sub(1));
            (ui.social.na_trilha, ui.ps5.social.direto) = (false, true);
            return Action::Friends;
        }
        Faz::Aba(aba) => {
            ui.social.trocar_aba(aba);
            (ui.social.na_trilha, ui.ps5.social.mais) = (false, false);
            return Action::Friends;
        }
        Faz::Menu => ui.ps5.controle.lateral = Some(0),
    }
    Action::None
}

fn executar(ui: &mut UiState, op: Op, aberto: bool) -> Action {
    match op {
        Op::Voltar | Op::Fechar if !aberto => {}
        Op::Voltar => return Action::Resume,
        Op::Fechar => ui.console.open(Page::Confirm(PowerAction::CloseGame)),
        Op::Abrir(jogo) => return Action::Abrir { jogo, jogar: true },
        Op::Pagina(jogo) => return Action::Abrir { jogo, jogar: false },
        Op::Janela(k) => return Action::Switch(k + 1),
        Op::FecharJanela(k) => return Action::CloseWindow(k + 1),
        Op::Saida(k) => return Action::Guia(DoGuia::Saida(k)),
        Op::Conversa(aba, k) => return fazer(ui, Faz::Conversa(aba, k), aberto),
        Op::NaPagina(aba, k) => {
            let a = fazer(ui, Faz::Aba(aba), aberto);
            ui.social.sel = k.min(ui.social.total().saturating_sub(1));
            return a;
        }
    }
    Action::None
}

/// O painel fecha: os avisos lidos deixam de ser novos.
fn fechar_painel(ui: &mut UiState) {
    if ui.ps5.controle.painel == Some(Botao::Avisos) { ui.ps5_avisos.iter_mut().for_each(|a| a.novo = false); }
    let c = &mut ui.ps5.controle;
    (c.painel, c.sel, c.lateral) = (None, 0, None);
}

/// Um passo do controle no centro de controle. `opcoes`: o botão Opções (o Start).
pub fn passo_do_guia(ui: &mut UiState, i: Input, opcoes: bool, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    chegar(ui);
    if ui.ps5.controle.arruma.is_some() { return arrumar(ui, i, opcoes); }
    let anda = |sel: usize, mais: u32, menos: u32, fim: usize| sel.saturating_add(mais as usize).min(fim).saturating_sub(menos as usize);

    /* ---------------- o menu ao lado ---------------- */
    if let Some(sel) = ui.ps5.controle.lateral {
        let ops = ops_do_foco(ui);
        // A linha sumiu (a janela fechou, a lista mudou): o menu dela também.
        if ops.is_empty() || i.back || opcoes || i.left > 0 { ui.ps5.controle.lateral = None; return Action::None; }
        let sel = anda(sel, i.down, i.up, ops.len() - 1);
        ui.ps5.controle.lateral = Some(sel);
        if !i.accept { return Action::None; }
        ui.ps5.controle.lateral = None;
        return executar(ui, ops[sel].0, aberto);
    }

    /* ---------------- o painel ---------------- */
    if let Some(p) = ui.ps5.controle.painel {
        let lista = itens(ui, None, p);
        if i.back {
            // A energia aberta pelo menu da foto volta para o Início.
            if p == Botao::Energia && std::mem::take(&mut ui.console.energia_do_inicio) { ui.console.open(Page::Home); return Action::None; }
            fechar_painel(ui);
            return Action::None;
        }
        // Na Game Base, os ícones das listas ficam à esquerda.
        if p == Botao::GameBase {
            let c = &mut ui.ps5.controle;
            if c.no_trilho {
                let nova = anda(c.base, i.down, i.up, BASES.len() - 1);
                if nova != c.base { (c.base, c.sel, c.rola) = (nova, 0, Cell::new((0.0, 0.0))); }
                if i.right > 0 || i.accept { c.no_trilho = false; }
                return Action::None;
            }
            if i.left > 0 { c.no_trilho = true; return Action::None; }
        }
        let sel = anda(ui.ps5.controle.sel.min(lista.len() - 1), i.down, i.up, lista.len() - 1);
        ui.ps5.controle.sel = sel;
        let Item { l, faz, ops } = &lista[sel];
        if l.apagada { return Action::None; }
        let delta = ((i.right.min(20) as i32 - i.left.min(20) as i32) * 5).clamp(-100, 100) as i8;
        match faz {
            Faz::Volume if delta != 0 => return Action::Volume(delta),
            Faz::Mic if delta != 0 => return Action::Guia(DoGuia::MicNivel(delta)),
            Faz::Menu if ops.is_empty() => return Action::None,
            _ => {}
        }
        if opcoes {
            if !ops.is_empty() { ui.ps5.controle.lateral = Some(0); }
            return Action::None;
        }
        return if i.accept { fazer(ui, *faz, aberto) } else { Action::None };
    }

    /* ---------------- os cartões e a barra ---------------- */
    if i.back { return if aberto { Action::Resume } else { Action::Previous }; }
    let lista = cartoes(ui);
    let fim = ui.ps5_barra.vista.len() - 1;
    let c = &mut ui.ps5.controle;
    c.cartao = c.cartao.min(lista.len() - 1);
    if i.up > 0 { c.na_barra = false; } else if i.down > 0 { c.na_barra = true; }
    let (mais, menos) = (i.right.saturating_add(i.tab_next as u32), i.left.saturating_add(i.tab_prev as u32));
    if c.na_barra { c.botao = anda(c.botao.min(fim), mais, menos, fim); } else { c.cartao = anda(c.cartao, mais, menos, lista.len() - 1); }
    let (na_barra, botao, cartao) = (c.na_barra, c.botao, c.cartao);
    if opcoes {
        if na_barra {
            ui.ps5.controle.arruma = Some(Arruma { guardados: false, sel: botao, segura: false });
        } else if !ops_do_foco(ui).is_empty() {
            ui.ps5.controle.lateral = Some(0);
        }
        return Action::None;
    }
    if !i.accept { return Action::None; }
    if na_barra { return no_botao(ui, aberto, botao); }
    match lista[cartao] {
        Cartao::Voltar => if aberto { Action::Resume } else { Action::None },
        Cartao::Trofeus => { ui.console.open(Page::Achievements); Action::Achievements }
        Cartao::Overlay => Action::Overlay,
        Cartao::Dlss5 => { ui.console.open(Page::Dlss5); Action::None }
        Cartao::Guardados => { ui.console.open(Page::Guardados); Action::None }
        Cartao::Ultimo => Action::Game(0),
        Cartao::Downloads => Action::Downloads,
        Cartao::Novidades => novidade(ui).map_or(Action::Catalogue, |jogo| Action::Abrir { jogo, jogar: false }),
        Cartao::Loja => Action::Catalogue,
        Cartao::Foto => Action::Guia(DoGuia::Foto),
    }
}

fn no_botao(ui: &mut UiState, aberto: bool, botao: usize) -> Action {
    let qual = ui.ps5_barra.vista[botao];
    match qual {
        Botao::Inicio => { ui.console.open(Page::Home); return Action::None; }
        // Com um jogo aberto, os dele; sem jogo, os de todos.
        Botao::Trofeus if aberto && matches!(ui.conquistas_estado, Some(Ok(()))) => { ui.console.open(Page::Achievements); return Action::Achievements; }
        Botao::Trofeus => return Action::Profile,
        _ => {}
    }
    ui.console.energia_do_inicio = false;
    abrir(ui, qual);
    match qual {
        // As janelas de agora; e os apps, na primeira vez que a música precisa deles.
        Botao::Seletor => Action::VoltarATroca,
        Botao::Musica if ui.pc.apps.is_empty() => Action::ListaDeApps,
        _ => Action::None,
    }
}

/// A barra sendo arrumada: o X pega o ícone, os lados o levam, para baixo ele é guardado (para
/// cima volta), e o X solta. Opções ou o B terminam e gravam.
fn arrumar(ui: &mut UiState, i: Input, opcoes: bool) -> Action {
    let Some(mut a) = ui.ps5.controle.arruma else { return Action::None };
    if opcoes || i.back {
        // O B com um ícone na mão só o solta.
        if a.segura && !opcoes {
            a.segura = false;
            ui.ps5.controle.arruma = Some(a);
            return Action::None;
        }
        let c = &mut ui.ps5.controle;
        (c.arruma, c.botao) = (None, if a.guardados { 0 } else { a.sel.min(ui.ps5_barra.vista.len() - 1) });
        return Action::Guia(DoGuia::Gravar);
    }
    let b = &mut ui.ps5_barra;
    let fila = if a.guardados { &mut b.guardados } else { &mut b.vista };
    let novo = a.sel.saturating_add(i.right as usize).min(fila.len().saturating_sub(1)).saturating_sub(i.left as usize);
    if a.segura && novo != a.sel {
        let x = fila.remove(a.sel);
        fila.insert(novo, x);
    }
    a.sel = novo;
    if a.segura {
        if i.down > 0 && !a.guardados && !fixo(b.vista[a.sel]) {
            let x = b.vista.remove(a.sel);
            (a.guardados, a.sel) = (true, a.sel.min(b.guardados.len()));
            b.guardados.insert(a.sel, x);
        } else if i.up > 0 && a.guardados {
            let x = b.guardados.remove(a.sel);
            (a.guardados, a.sel) = (false, a.sel.min(b.vista.len()));
            b.vista.insert(a.sel, x);
        }
    } else if (i.down > 0 && !a.guardados && !b.guardados.is_empty()) || (i.up > 0 && a.guardados) {
        a.guardados = !a.guardados;
        a.sel = a.sel.min(if a.guardados { b.guardados.len() } else { b.vista.len() } - 1);
    }
    if i.accept { a.segura = !a.segura; }
    ui.ps5.controle.arruma = Some(a);
    Action::None
}

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

const BARRA_Y: f32 = 1011.0;
/// O pé dos cartões e dos painéis.
const PE: f32 = 890.0;
const PASSO: f32 = 112.0;
const LARGO: f32 = 652.0;

/// O centro de controle e as confirmações que nascem dele.
#[allow(clippy::too_many_arguments)]
pub fn pagina(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let por_cima = crate::jogo_atras::desenhar(t.list, ui, w, h);
        if por_cima {} else if jogando(ui) { arte(t, w, h); } else { crate::ps5_inicio::inicio_exato(t, lib, w, h, true); }
        layout::alvos_cobrir();
        if let Page::Confirm(acao) = ui.console.page { return confirmar(t, acao, w, h); }
        let c = &ui.ps5.controle;
        t.list.veu_de_controle(w, h, if jogando(ui) { 1.0 } else { 0.455 }, c.abre);
        if let Some(a) = c.arruma { arrumando(t, lib, a, w, h); } else { controle(t, lib); }
    });
}

/// A dica com o botão Opções: a tecla cinza do console e a frase, terminando em `fim`.
fn dica_opcoes(t: &mut Tela, k: usize, fim: f32, cy: f32, frase: &str, forca: f32) {
    if forca <= 0.0 { return; }
    let s = t.r.s;
    let x = fim - t.mede(k, frase);
    let gx = x - 42.0;
    t.ret(gx, cy - 14.0, 32.0, 28.0, 7.0, alpha(argb(0xffb4b6b8), forca));
    for n in 0..3 { t.ret(gx + 8.0, cy - 7.0 + 6.0 * n as f32, 16.0, 2.5, 0.0, alpha(argb(0xff17191c), forca)); }
    t.diz(k, x, cy, frase, alpha(BRANCO, forca));
    t.list.alvo((gx - 8.0) * s, (cy - 24.0) * s, (fim - gx + 16.0) * s, 48.0 * s, Gesto::Botao(Button::Menu));
}

/// Os recados de agora: a gravação, o som, o que o PC respondeu. Como o aviso do console, uma
/// placa no alto, à direita, abaixo da hora.
fn recados(t: &mut Tela) {
    let ui = t.ui;
    let mut y = 108.0;
    for (linha, cor) in [(ui.capture.message.as_str(), if ui.capture.recording { VERMELHO } else { TEXTO }), (ui.audio.message.as_str(), AMARELO), (ui.console.message.as_str(), AMARELO)] {
        if linha.is_empty() { continue; }
        let lw = t.mede(F24, linha).min(900.0);
        let x = t.r.w - 84.0 - lw - 56.0;
        t.ret(x, y, lw + 56.0, 68.0, 12.0, PAINEL);
        t.diz_ate(F24, x + 28.0, y + 34.0, linha, lw + 1.0, cor);
        y += 80.0;
    }
}

/// O centro do ícone `k` de uma fileira com `n`.
fn onde(t: &Tela, k: usize, n: usize) -> f32 { t.r.w * 0.5 + PASSO * (k as f32 - (n as f32 - 1.0) * 0.5) }

/// Um ícone da barra, com o que ele conta por cima (os avisos, os amigos, a bateria).
fn icone_da_barra(t: &mut Tela, lib: &Library, qual: Botao, cx: f32, cy: f32, disco: f32, foto: f32) {
    let ui = t.ui;
    // Branco fora do disco, quase preto em cima dele.
    let v = |escuro: f32| 1.0 - (1.0 - escuro) * disco;
    let cor: Color = [v(0.078), v(0.086), v(0.09), 1.0];
    let fraca = alpha(TEXTO, 0.85);
    match qual {
        Botao::Seletor if jogando(ui) && (ui.home_running as usize) < lib.len() => t.capa(lib, ui.home_running as usize, cx - 26.0, cy - 26.0, 52.0, 52.0, 4.0),
        Botao::Perfil => {
            t.minha_foto(cx - foto * 0.5, cy - foto * 0.5, foto);
            t.bolinha_da_conta(cx + foto * 0.36, cy + foto * 0.36);
        }
        Botao::Acessorios if ui.ps5.pc.controles > 0 || ui.controle_bateria.is_some() => {
            t.icone(ic::CONTROLE, cx, cy + 5.0, 34.0, cor);
            t.ret(cx - 3.0, cy + 2.0, 6.0, 2.0, 0.0, [disco, disco, disco, 1.0]);
            let n = ui.ps5.pc.controles.max(1).to_string();
            let tw = t.mede(N15, &n);
            t.diz(N15, cx - tw * 0.5, cy - 12.0, &n, cor);
        }
        Botao::Som if ui.audio.muted => t.icone(ic::MUDO, cx, cy, 36.0, cor),
        _ => t.icone(TODOS[qual as usize].3, cx, cy, 36.0, cor),
    }
    let ponto = |t: &mut Tela, cor: Color| t.ret(cx + 16.0, cy - 26.0, 10.0, 10.0, 5.0, cor);
    match qual {
        Botao::Avisos if ui.ps5_avisos.iter().any(|a| a.novo) => ponto(t, AZUL),
        Botao::Downloads if ui.downloads_ativos > 0 => ponto(t, AZUL),
        Botao::Captura if ui.capture.recording => ponto(t, VERMELHO),
        Botao::Mic if ui.ps5.pc.mic.mudo => ponto(t, VERMELHO),
        Botao::GameBase => {
            let n = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
            if n > 0 {
                t.ret(cx + 17.0, cy + 17.0, 9.0, 9.0, 4.5, VERDE);
                t.diz(F18, cx + 33.0, cy + 21.0, &n.to_string(), fraca);
            }
        }
        Botao::Acessorios => {
            let Some(b) = ui.controle_bateria else { return };
            let (x, y, s) = (cx + 24.0, cy + 13.0, t.r.s);
            t.list.bordered(x * s, y * s, 25.0 * s, 16.0 * s, [0.0; 4], fraca, 2.0 * s, 1.0 * s);
            t.ret(x - 3.0, y + 5.0, 3.0, 6.0, 0.0, fraca);
            for k in 0..(b.porcento as usize).div_ceil(34).min(3) { t.ret(x + 16.5 - 6.0 * k as f32, y + 4.0, 4.5, 8.0, 0.0, if b.carregando { VERDE } else { fraca }); }
        }
        _ => {}
    }
}

fn controle(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let c = &ui.ps5.controle;
    let (rw, s, desce) = (t.r.w, t.r.s, t.r.h - 1080.0);
    let pe = PE + desce;
    // Com o menu curto aberto, o resto da tela recua.
    let recua = 1.0 - 0.55 * c.ao_lado;
    let at = t.list.mark();
    t.hora();
    t.list.shift_fade(at, 0.0, 0.0, c.abre * recua);
    recados(t);

    /* ---------------- os cartões ---------------- */
    // A borda direita, a esquerda e o topo de quem abriu o menu curto.
    let mut dono_do_menu = None;
    let some = 1.0 - trecho(c.troca, 0.0, 0.38);
    if some > 0.0 {
        let lista = cartoes(ui);
        let sel = c.cartao.min(lista.len() - 1);
        let entra = if ui.motion.reduced { 1.0 } else { trecho(c.idade, 0.0, 0.1) };
        let g = |k: usize| c.cresce.get(k).copied().unwrap_or(0.0);
        // Os que não cabem à direita correm quando o foco chega neles.
        let fim = 84.0 + 376.0 * sel as f32 + if c.na_barra { 360.0 } else { 432.0 };
        let alvo = (fim - (rw - 84.0)).max(0.0);
        c.lado.set((if ui.motion.reduced { alvo } else { c.lado.get().0 }, alvo));
        let mut x = 84.0 - c.lado.get().0;
        let at = t.list.mark();
        for (k, qual) in lista.iter().enumerate() {
            let (cw, ch) = (360.0 + 72.0 * g(k), 400.0 + 120.0 * g(k));
            let y = pe - ch;
            if x < rw && x + cw > 0.0 {
                let foco = !c.na_barra && c.painel.is_none() && k == sel;
                let marca = t.list.mark();
                cartao(t, lib, *qual, x, y, cw, ch, g(k));
                if !foco {
                    t.list.shift_fade(marca, 0.0, 0.0, recua);
                } else {
                    dono_do_menu = Some((x + cw, x, y));
                    if c.lateral.is_none() {
                        t.varrida(x, y, cw, ch, 14.0);
                        t.anel_do_guia(x - 6.0, y - 6.0, cw + 12.0, ch + 12.0, 19.0, 23.0);
                        if !ops_do_foco(ui).is_empty() { dica_opcoes(t, N20, x + cw - 13.0, 929.0 + desce, "Opções", trecho(ui.ps5.foco_t, 0.2, 0.1)); }
                    }
                }
                if c.painel.is_none() {
                    t.list.alvo_foco(x * s, y * s, cw * s, ch * s, foco, |ui, k| { let c = &mut ui.ps5.controle; (c.na_barra, c.cartao, c.lateral) = (false, k, None); }, k);
                }
            }
            x += cw + 16.0;
        }
        t.list.shift_fade(at, 0.0, 0.0, entra * some);
    }

    /* ---------------- a barra ---------------- */
    let barra = &ui.ps5_barra.vista;
    let botao = c.botao.min(barra.len() - 1);
    let na_barra = c.na_barra && c.painel.is_none();
    for (k, &qual) in barra.iter().enumerate() {
        let (cx, cy) = (onde(t, k, barra.len()), BARRA_Y + desce);
        let foco = na_barra && k == botao;
        let do_painel = c.painel == Some(qual);
        // A capa do jogo e a foto não ganham o disco branco.
        let ladrilho = qual == Botao::Perfil || (qual == Botao::Seletor && jogando(ui));
        let d = if ladrilho { 0.0 } else { c.disco[qual as usize] };
        let at = t.list.mark();
        if d > 0.0 { t.ret(cx - 28.0, cy - 28.0, 56.0, 56.0, 28.0, alpha(BRANCO, d)); }
        icone_da_barra(t, lib, qual, cx, cy, d, if foco || do_painel { 56.0 } else { 48.0 });
        // O do painel aberto fica cheio, e os outros recuam.
        t.list.shift_fade(at, 0.0, 0.0, c.abre * if do_painel { 1.0 } else { c.brilho * recua });
        if foco {
            let (d, raio) = if qual == Botao::Perfil { (64.0, 32.0) } else if ladrilho { (66.0, 10.0) } else { (68.0, 34.0) };
            t.anel_do_guia(cx - d * 0.5, cy - d * 0.5, d, d, raio, 23.0);
            let nome = nome_de(qual);
            let tw = t.mede(F24, nome);
            t.diz(F24, cx - tw * 0.5, 950.0 + desce, nome, alpha(TEXTO, trecho(ui.ps5.foco_t, 0.2, 0.1)));
        }
        t.list.alvo_foco((cx - 50.0) * s, (cy - 40.0) * s, 100.0 * s, 80.0 * s, foco, |ui, k| {
            if ui.ps5.controle.painel.is_some() { fechar_painel(ui); }
            let c = &mut ui.ps5.controle;
            (c.na_barra, c.botao) = (true, k);
        }, k);
    }
    if na_barra { dica_opcoes(t, N23, rw - 46.0, 1028.0 + desce, "Personalizar", trecho(c.brilho, 0.6, 0.4)); }

    /* ---------------- o painel ---------------- */
    if let Some(qual) = c.painel {
        let lista = itens(ui, Some(lib), qual);
        let sel = c.sel.min(lista.len() - 1);
        let linhas: Vec<LinhaDoPainel> = lista.into_iter().map(|i| i.l).collect();
        let largo = if qual == Botao::GameBase { BASE_W } else { LARGO };
        let x = (onde(t, botao, barra.len()) - largo * 0.5).clamp(74.0, rw - largo - 74.0);
        let titulo = match (qual, ui.gamertag.as_deref()) { (Botao::Perfil, Some(n)) if !n.is_empty() => n, _ => nome_de(qual) };
        let at = t.list.mark();
        let [y, alto, ly, la] = if qual == Botao::GameBase { game_base(t, x, pe - BASE_H, &linhas, sel) } else {
            let p = Painel { x, w: LARGO, onde: Onde::Pe(pe), max: if qual == Botao::Seletor { 498.0 } else { 810.0 }, titulo, linhas: &linhas, sel, rola: &c.rola, lib: Some(lib), quieto: c.lateral.is_some() };
            t.painel(p, |ui, i| { let c = &mut ui.ps5.controle; (c.sel, c.lateral) = (i, None); })
        };
        // O menu curto aberto: só a linha dele continua acesa.
        if c.ao_lado > 0.01 {
            let v = alpha(argb(0xff16191d), 0.62 * c.ao_lado);
            t.ret(x, y, largo, (ly - y).max(0.0), 10.0, v);
            t.ret(x, ly + la, largo, (y + alto - ly - la).max(0.0), 10.0, v);
        }
        if c.lateral.is_none() && !c.no_trilho && !ops_do_foco(ui).is_empty() { dica_opcoes(t, N20, x + largo - 13.0, 929.0 + desce, "Opções", trecho(ui.ps5.foco_t, 0.2, 0.1)); }
        t.list.shift_fade(at, 0.0, 0.0, trecho(c.troca, 0.38, 0.62));
        dono_do_menu = Some((x + largo, x, ly - 5.0));
    }

    /* ---------------- o menu ao lado ---------------- */
    if let (Some(sel), Some((direita, esquerda, y))) = (c.lateral, dono_do_menu) {
        let nomes: Vec<String> = ops_do_foco(ui).into_iter().map(|o| o.1).collect();
        if nomes.is_empty() { return; }
        let mw = t.largo_do_menu(&nomes);
        // Sem lugar à direita (os painéis da ponta), ele sai pela esquerda.
        let x = if direita + 8.0 + mw <= rw - 24.0 { direita + 8.0 } else { (esquerda - 8.0 - mw).max(24.0) };
        let y = y.min(t.r.h - alto_do_menu(nomes.len()) - 40.0).max(40.0);
        let at = t.list.mark();
        t.menu_curto(x, y, &nomes, sel.min(nomes.len() - 1), |ui, i| ui.ps5.controle.lateral = Some(i));
        t.list.shift_fade(at, 0.0, 0.0, c.ao_lado);
    }
}

const BASE_W: f32 = 784.0;
const BASE_H: f32 = 810.0;

/// O cartão da Game Base: os ícones das listas à esquerda, e a lista aberta com o botão no
/// alto. Rolando, o título fica. Devolve o mesmo que `Tela::painel`.
fn game_base(t: &mut Tela, x: f32, y: f32, linhas: &[LinhaDoPainel], sel: usize) -> [f32; 4] {
    const LINHA: f32 = 132.0;
    let (ui, s) = (t.ui, t.r.s);
    let c = &ui.ps5.controle;
    let r = &ui.social;
    t.corpo(x, y, BASE_W, BASE_H, 10.0);
    t.list.recorte(false);
    t.ret(x, y, 128.0, BASE_H, 10.0, alpha(PRETO, 0.13));

    /* ---------------- as listas ---------------- */
    let nao_lidas = |v: &[crate::xbox_social::Pessoa]| v.iter().any(|p| p.nao_lida);
    for (n, (aba, g, _)) in BASES.iter().enumerate() {
        let (cx, cy) = (x + 64.0, y + 64.0 + 104.0 * n as f32);
        let aberta = n == c.base;
        t.icone(*g, cx, cy, 46.0, alpha(BRANCO, if aberta { 1.0 } else { 0.45 }));
        let ponto = match *aba {
            ABA_DISCORD => nao_lidas(&r.discord.lista).then_some(AZUL),
            ABA_WHATSAPP => nao_lidas(&r.whatsapp.lista).then_some(AZUL),
            _ if nao_lidas(&r.retrato.amigos) => Some(AZUL),
            _ => r.retrato.amigos.iter().any(|p| p.online).then_some(VERDE),
        };
        if let Some(cor) = ponto { t.ret(cx + 28.0, cy - 37.0, 14.0, 14.0, 7.0, alpha(cor, if aberta { 1.0 } else { 0.6 })); }
        let foco = aberta && c.no_trilho;
        if foco {
            t.varrida(cx - 48.0, cy - 46.0, 96.0, 92.0, 6.0);
            t.anel_do_guia(cx - 48.0, cy - 46.0, 96.0, 92.0, 6.0, 4.0);
        }
        t.list.alvo_agir((cx - 60.0) * s, (cy - 52.0) * s, 120.0 * s, 104.0 * s, |ui, n| {
            let c = &mut ui.ps5.controle;
            if c.base != n { (c.base, c.sel, c.rola) = (n, 0, Cell::new((0.0, 0.0))); }
            c.no_trilho = false;
        }, n);
    }

    /* ---------------- a lista ---------------- */
    let tx = x + 152.0;
    t.diz(F24, tx, y + 39.0, BASES[c.base.min(2)].2, TEXTO);
    let mut pos = vec![96.0];
    let mut em = 168.0;
    for (n, l) in linhas.iter().enumerate().skip(1) {
        // O nome da seção: 50 abaixo da linha de cima e 23 acima da primeira dela.
        if !l.secao.is_empty() { em += if n == 1 { 81.0 } else { 71.0 }; } else if n == 1 { em += 24.0; }
        pos.push(em);
        em += 130.0;
    }
    let total = em + 18.0;
    let vista = BASE_H - 72.0;
    let fim = (total - BASE_H).max(0.0);
    let alvo = if sel == 0 { 0.0 } else { (pos[sel] + LINHA + 60.0 - BASE_H).max(c.rola.get().1.min(pos[sel] - 72.0 - if linhas[sel].secao.is_empty() { 20.0 } else { 60.0 })).clamp(0.0, fim) };
    c.rola.set((if ui.motion.reduced { alvo } else { c.rola.get().0 }, alvo));
    let rola = c.rola.get().0;
    let quieto = c.no_trilho || c.lateral.is_some();
    t.list.set_clip_band((y + 72.0) * s, (y + BASE_H) * s);
    t.list.recorte(true);
    let ir: fn(&mut UiState, usize) = |ui, i| { let c = &mut ui.ps5.controle; (c.sel, c.lateral, c.no_trilho) = (i, None, false); };
    for (n, l) in linhas.iter().enumerate() {
        let ly = y + pos[n] - rola;
        let foco = n == sel && !quieto;
        if ly > y + BASE_H || ly + LINHA < y { continue; }
        if n == 0 {
            t.ret(tx, ly, 606.0, 72.0, 36.0, if foco { argb(0xfff0f0f0) } else { alpha(BRANCO, 0.09) });
            let w = t.mede(N29, &l.nome);
            t.diz(N29, tx + (606.0 - w) * 0.5, ly + 36.0, &l.nome, if foco { ESCURO } else { BRANCO });
            if foco { t.anel(tx, ly, 606.0, 72.0, 8.0, 44.0, 3.0); }
            t.list.alvo_clique(tx * s, ly * s, 606.0 * s, 72.0 * s, foco, ir, 0);
            continue;
        }
        if !l.secao.is_empty() { t.diz_ate(F24, tx, ly - 23.0, &l.secao, 600.0, TEXTO); }
        let Selo::Foto(foto) = &l.selo else {
            t.diz_ate(F30, tx, ly + 66.0, &l.nome, 606.0, alpha(TEXTO, 0.6));
            continue;
        };
        // O fio some em volta da linha em foco.
        if n + 1 < linhas.len() && linhas[n + 1].secao.is_empty() && !foco && n + 1 != sel { t.ret(x + 219.0, ly + 130.0, 557.0, 2.0, 0.0, alpha(BRANCO, 0.09)); }
        t.foto_do_amigo(foto, &l.nome, x + 160.0, ly + 26.0, 80.0);
        if let Some(cor) = l.ponto { t.ret(x + 221.0, ly + 85.0, 17.0, 17.0, 8.5, cor); }
        let larga = if l.novo { 460.0 } else { 500.0 };
        if l.sub.is_empty() { t.diz_ate(F30, x + 259.0, ly + 66.0, &l.nome, larga, TEXTO); } else {
            t.diz_ate(F30, x + 259.0, ly + 47.0, &l.nome, larga, TEXTO);
            t.diz_ate(F24, x + 259.0, ly + 90.0, &l.sub, 500.0, alpha(TEXTO, 0.80));
        }
        if l.novo { t.ret(x + 741.0, ly + 40.0, 13.0, 13.0, 6.5, AZUL); }
        if foco {
            t.varrida(x + 130.0, ly, 651.0, LINHA, 4.0);
            t.anel_do_guia(x + 130.0, ly, 651.0, LINHA, 4.0, 0.0);
        }
        t.list.alvo_clique((x + 130.0) * s, ly * s, 651.0 * s, 130.0 * s, foco, ir, n);
    }
    t.list.recorte(false);
    if fim > 0.0 {
        let th = (vista * vista / (total - 72.0)).max(40.0);
        t.ret(x + BASE_W - 7.0, y + 72.0 + (vista - 16.0 - th) * (rola / fim).clamp(0.0, 1.0), 4.0, th, 2.0, alpha(BRANCO, 0.45));
    }
    [y, BASE_H, y + pos[sel] - rola, LINHA]
}

/// Um cartão, com o pé em `y + ch`. `g`: quanto ele já cresceu, de 0 a 1.
#[allow(clippy::too_many_arguments)]
fn cartao(t: &mut Tela, lib: &Library, qual: Cartao, x: f32, y: f32, cw: f32, ch: f32, g: f32) {
    let ui = t.ui;
    let s = t.r.s;
    // Quanto o desenho cresce com o cartão, para os lados e para baixo.
    let (ex, ey) = (cw / 360.0, ch / 400.0);
    t.corpo(x, y, cw, ch, 14.0);
    let aberto = Some(ui.home_running as usize).filter(|&i| i < lib.len());
    let jogo = match qual {
        Cartao::Voltar => aberto,
        Cartao::Ultimo => ui.home_games[..ui.home_count.min(ui.home_games.len())].first().map(|&i| i as usize),
        Cartao::Novidades => novidade(ui).map(|i| i as usize),
        _ => None,
    }.filter(|&i| i < lib.len());
    if let Some(i) = jogo {
        t.capa(lib, i, x, y, cw, ch, 14.0);
        t.list.shade(x * s, (y + ch * 0.32) * s, cw * s, ch * 0.68 * s, argb(0xfa0c0e12), 14.0 * s);
    }
    // O canto: o ícone do jogo nos cartões dele; nos outros, o desenho na chapa branca.
    let selo = |t: &mut Tela, g: char| {
        t.ret(x + 16.0, y + 16.0, 48.0, 48.0, 6.0, BRANCO);
        t.icone(g, x + 40.0, y + 40.0, 34.0, argb(0xff16181a));
    };
    let canto = |t: &mut Tela| match jogo { Some(i) => t.capa(lib, i, x + 16.0, y + 16.0, 48.0, 48.0, 6.0), None => selo(t, ic::CONTROLE) };
    let (cx, cy) = (x + cw * 0.5, y + ch * 0.44);
    let nome = |i: Option<usize>| i.map(|i| lib.title(i).to_string()).unwrap_or_default();
    let grande = |t: &mut Tela, g: char| t.icone(g, cx, cy, 110.0 * ex, alpha(BRANCO, 0.85));
    let (sub, titulo, resto): (String, String, String) = match qual {
        Cartao::Voltar => {
            if jogo.is_none() { grande(t, ic::CONTROLE); }
            canto(t);
            ("Em andamento".into(), ui.running_name.clone(), "Voltar ao jogo".into())
        }
        Cartao::Ultimo => {
            canto(t);
            ("Continue de onde parou".into(), nome(jogo), jogo.filter(|&i| lib.minutes[i] > 0).map(|i| format!("{} de jogo", horas(lib.minutes[i]))).unwrap_or_default())
        }
        Cartao::Novidades => { selo(t, ic::MEGAFONE); ("Acabou de sair".into(), nome(jogo), "Ver na loja".into()) }
        Cartao::Trofeus => {
            let (obtidos, total) = aberto.map_or((0, 0), |i| (lib.unlocked[i] as u32, lib.total[i] as u32));
            /* Três fachos do alto, cada um com a taça dele; o ouro, maior, no meio. As medidas são
             * as do cartão crescido (432×520). No pequeno a luz encolhe com a altura; as taças,
             * com a largura, e descem um pouco: os números ficam onde a luz acaba. */
            let k = cw / 432.0;
            let m = ch / 520.0;
            let folga = 1.0 - g;
            let px = |v: f32| (v * s).round();
            t.list.glow(cx * s, (y + 218.0 * m) * s, 190.0 * k * s, 160.0 * m * s, [0.86, 0.64, 0.36, 0.08]);
            t.list.glow((x + 330.0 * k) * s, (y + 222.0 * m) * s, 100.0 * k * s, 130.0 * m * s, [0.80, 0.30, 0.20, 0.07]);
            // O claro das taças acaba num escuro que toma o pé do cartão.
            let pe_escuro = argb(0xff05080b);
            let (de, ate) = (px(y + 236.0 - 30.0 * folga), px(y + 392.0 - 18.0 * folga));
            t.list.shade(x * s, de, cw * s, ate - de, pe_escuro, 0.0);
            t.list.fundo_do_cartao(x * s, ate, cw * s, px(y + ch) - ate, pe_escuro, 14.0 * s);
            // Sem a raridade não há como separar as taças: o total vai no meio.
            let [ouro, prata, bronze] = ui.ps5.controle.tacas.or((obtidos == 0).then_some([0; 3])).map_or([Some(obtidos), None, None], |t| t.map(Some));
            for (img, fx, fw, [de, pico, ate], cor, ix, iy, ncx, ncy, tam, n) in [
                (Img::PrataCartao, 44.0, 66.0, [6.0, 144.0, 216.0], alpha(argb(0xffc9ced6), 0.155 + 0.045 * folga), 45.8, 113.2, 76.5, 237.5, 30.0, prata),
                (Img::OuroCartao, 165.0, 102.0, [0.0, 150.0, 226.0], argb(0x3ad19f3b), 171.0, 88.5, 216.0, 248.5, 46.0, ouro),
                (Img::BronzeCartao, 327.0, 54.0, [24.0, 146.0, 226.0], argb(0x3ad96945), 323.7, 115.0, 354.5, 237.5, 30.0, bronze),
            ] {
                t.list.facho_da_taca(px(x + fx * k), px(fw * k), [de, pico, ate].map(|v| px(y + v * m)), cor);
                let (iw, ih) = folha::tamanho(img);
                t.img(img, x + ix * k, y + iy * k + 15.6 * folga, iw * k, ih * k, 1.0);
                if let Some(n) = n {
                    let n = n.to_string();
                    let (letra, corpo) = (if tam > 40.0 { N46 } else { N29 }, tam * k);
                    let tw = t.mede(letra, &n) * corpo / if letra == N46 { 46.0 } else { 29.0 };
                    t.diz_no_tamanho(letra, corpo, x + ncx * k - tw * 0.5, y + ncy * k + 20.5 * folga, &n, if letra == N46 { BRANCO } else { alpha(TEXTO, 0.8) });
                }
            }
            match aberto { Some(i) => t.capa(lib, i, x + 16.0, y + 16.0, 48.0, 48.0, 6.0), None => selo(t, ic::TROFEU) }
            ("Acompanhe seu progresso".into(), "Troféus".into(), if total > 0 { format!("Obtidos: {obtidos}/{total}") } else { String::new() })
        }
        Cartao::Dlss5 => { selo(t, ic::CAMADAS); grande(t, ic::CAMADAS); ("Imagem do jogo".into(), "DLSS 5".into(), ui.dlss5.as_ref().map(|d| d.resumo().to_string()).unwrap_or_default()) }
        Cartao::Guardados => { selo(t, ic::CAMADAS); grande(t, ic::CAMADAS); ("Volte de onde parou".into(), "Quick resume".into(), crate::retomar::resumo()) }
        Cartao::Overlay => { selo(t, ic::CAMADAS); grande(t, ic::CAMADAS); ("RenoDX e DLSS".into(), "Overlay do jogo".into(), "Abre por cima do jogo".into()) }
        Cartao::Loja => {
            // O azul do cartão de dicas, com as formas de luz.
            t.ret(x, y, cw, ch, 14.0, argb(0xff1f87d8));
            for (fx, fy, d, raio) in [(128.0, 122.0, 150.0, 24.0), (252.0, 214.0, 138.0, 69.0)] {
                let (px, py, d) = (x + fx * ex, y + fy * ey, d * ex);
                t.list.glow(px * s, py * s, d * 0.95 * s, d * 0.95 * s, alpha(argb(0xffbfeaff), 0.60));
                t.list.bordered((px - d * 0.5) * s, (py - d * 0.5) * s, d * s, d * s, [0.0; 4], argb(0xfff4fbff), 24.0 * ex * s, raio * ex * s);
            }
            t.list.shade(x * s, (y + ch * 0.50) * s, cw * s, ch * 0.50 * s, argb(0xff0d6fc0), 14.0 * s);
            t.icone(ic::COMETA, x + 40.0, y + 40.0, 36.0, BRANCO);
            ("Descobrir".into(), "PlayStation Store".into(), "Lançamentos e jogos em alta".into())
        }
        Cartao::Foto => {
            selo(t, ic::CAPTURA);
            let (fw, fy) = (cw - 48.0, y + 78.0);
            let fh = fw * 9.0 / 16.0;
            match ui.ps5_capas.get(&FOTO) {
                Some(&fatia) => t.list.cover((x + 24.0) * s, fy * s, fw * s, fh * s, fatia as u32, 2.0 * s),
                None => t.ret(x + 24.0, fy, fw, fh, 2.0, alpha(BRANCO, 0.06)),
            }
            ("Criada recentemente".into(), "Nova captura de tela".into(), ui.ps5.pc.foto.as_ref().map(|f| f.quando.clone()).unwrap_or_default())
        }
        Cartao::Downloads => {
            selo(t, ic::BAIXAR);
            match ui.downloads.iter().find(|d| d.cor == 0) {
                Some(d) => {
                    let tw = t.mede(F60, &d.percentual);
                    t.diz(F60, cx - tw * 0.5, cy, &d.percentual, BRANCO);
                    barra(t, x + 40.0, cy + 62.0, cw - 80.0, 6.0, d.fracao, BRANCO);
                    (if ui.downloads_ativos > 1 { format!("Mais {} na fila", ui.downloads_ativos - 1) } else { "Baixando".into() }, d.titulo.clone(), d.falta.clone())
                }
                None => { grande(t, ic::BAIXAR); ("Na fila".into(), "Downloads".into(), String::new()) }
            }
        }
    };
    // As duas linhas sobem quando o cartão cresce, e a terceira aparece embaixo delas.
    let (pe, sobe) = (y + ch, 42.0 * g);
    t.diz_ate(F24, x + 26.0, pe - 78.0 - sobe, &sub, cw - 50.0, alpha(TEXTO, 0.72));
    t.diz_ate(N29, x + 24.0, pe - 36.0 - sobe, &titulo, cw - 48.0, BRANCO);
    if g > 0.02 && !resto.is_empty() { t.diz_ate(F24, x + 24.0, pe - 33.0, &resto, cw - 48.0, alpha(TEXTO, 0.72 * g)); }
}

/// A barra sendo arrumada: a frase, a barra em cima e os guardados embaixo.
fn arrumando(t: &mut Tela, lib: &Library, a: Arruma, w: f32, h: f32) {
    let ui = t.ui;
    let (s, desce) = (t.r.s, t.r.h - 1080.0);
    // Do meio para baixo, preto cheio, como no console.
    let topo = (646.0 + desce) * s;
    t.list.rect(0.0, topo, w, h - topo, argb(0xff010207), 0.0);
    t.hora();
    let meio = |t: &mut Tela, k: usize, cy: f32, frase: &str, cor: Color| {
        let tw = t.mede(k, frase);
        t.diz(k, (t.r.w - tw) * 0.5, cy + desce, frase, cor);
    };
    meio(t, F30, 696.0, if a.segura { "Leve o controle para onde quiser e solte." } else { "Você pode personalizar o seu centro de controle." }, TEXTO);
    for (guardados, fila, cy) in [(false, &ui.ps5_barra.vista, 822.0), (true, &ui.ps5_barra.guardados, 968.0)] {
        let cy = cy + desce;
        for (k, &qual) in fila.iter().enumerate() {
            let cx = onde(t, k, fila.len());
            let foco = a.guardados == guardados && a.sel == k;
            let at = t.list.mark();
            if foco {
                t.corpo(cx - 50.0, cy - 50.0, 100.0, 100.0, 8.0);
                t.anel_do_guia(cx - 50.0, cy - 50.0, 100.0, 100.0, 8.0, 0.0);
                let nome = nome_de(qual);
                let tw = t.mede(F24, nome);
                t.diz(F24, cx - tw * 0.5, cy - 72.0, nome, TEXTO);
            }
            icone_da_barra(t, lib, qual, cx, cy, 0.0, 48.0);
            if foco {
                // Na mão, o ícone sai do lugar.
                if a.segura { t.list.shift_fade(at, 0.0, -10.0 * s, 1.0); }
            } else {
                t.list.shift_fade(at, 0.0, 0.0, if guardados || a.segura { 0.45 } else if fixo(qual) { 0.6 } else { 1.0 });
            }
            t.list.alvo_foco((cx - 50.0) * s, (cy - 50.0) * s, 100.0 * s, 100.0 * s, foco, |ui, i| {
                if let Some(a) = ui.ps5.controle.arruma.as_mut().filter(|a| !a.segura) { (a.guardados, a.sel) = (i >= 100, i % 100); }
            }, k + 100 * guardados as usize);
        }
    }
    let vazio = ui.ps5_barra.guardados.is_empty();
    meio(t, F21, if vazio { 968.0 } else { 1042.0 }, if vazio { "Traga para cá os controles que quer esconder" } else { "Controles ocultos" }, alpha(TEXTO, 0.6));
    dica_opcoes(t, N23, t.r.w - 46.0, 1028.0 + desce, "Concluir", 1.0);
}

/// A pergunta na tela inteira, com os dois botões no meio.
fn confirmar(t: &mut Tela, acao: PowerAction, w: f32, h: f32) {
    let ui = t.ui;
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    t.list.rect(0.0, 0.0, w, h, argb(if ui.jogo_atras.is_some() { 0xb8050609 } else { 0xe6050609 }), 0.0);
    let desligar = crate::retomar::nota_ao_desligar();
    let (pergunta, nota) = match acao {
        PowerAction::CloseGame => (format!("Fechar {}?", if jogando(ui) { ui.running_name.as_str() } else { "o jogo" }), "O que não foi salvo vai ser perdido."),
        PowerAction::Shutdown => ("Desligar o PC?".into(), desligar.as_str()),
        PowerAction::Restart => ("Reiniciar o PC?".into(), desligar.as_str()),
        PowerAction::Exit => ("Encerrar o Matrix?".into(), "O jogo aberto continua aberto."),
        PowerAction::Hide => ("Minimizar o Matrix?".into(), "O botão PS traz ele de volta."),
        PowerAction::Repouso => ("Entrar no modo de repouso?".into(), "O jogo e os apps continuam de onde estavam."),
    };
    let mut y = rh * 0.40;
    for l in t.quebra(F46, &pergunta, 1300.0, 2) {
        let lw = t.mede(F46, &l);
        t.diz(F46, (rw - lw) * 0.5, y, &l, BRANCO);
        y += 60.0;
    }
    let nw = t.mede(F24, nota);
    t.diz(F24, (rw - nw) * 0.5, y + 14.0, nota, alpha(TEXTO, 0.75));
    let y = y + 110.0;
    for (i, nome) in ["Cancelar", if ui.console.busy { "Aguarde…" } else { "Sim" }].into_iter().enumerate() {
        let foco = ui.console.confirm_yes == (i == 1);
        let x = rw * 0.5 + if i == 0 { -350.0 } else { 18.0 };
        t.pilula(x, y, nome, foco);
        t.list.alvo_foco(x * s, y * s, 332.0 * s, 72.0 * s, foco, |ui, i| ui.console.confirm_yes = i == 1, i);
    }
    if !ui.console.message.is_empty() {
        let mw = t.mede(F24, &ui.console.message).min(1500.0);
        t.diz_ate(F24, (rw - mw) * 0.5, y + 140.0, &ui.console.message, 1500.0, AMARELO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }
    fn guia(jogando: bool) -> UiState {
        let mut ui = UiState { tema: Tema::Ps5ish, screen: Screen::Console, home_count: 2, ..Default::default() };
        (ui.home_games[0], ui.home_games[1], ui.audio.available) = (5, 6, true);
        if jogando { ui.running_name = "Hades".into(); ui.home_running = 5; }
        ui.console.open(Page::Quick);
        ui
    }
    fn a() -> Input { Input { accept: true, ..i() } }
    fn b() -> Input { Input { back: true, ..i() } }
    fn baixo(n: u32) -> Input { Input { down: n, ..i() } }
    fn p(ui: &mut UiState, e: Input) -> Action { let aberto = jogando(ui); let r = passo_do_guia(ui, e, false, aberto); crate::ps5ish::animar(ui, 0.016); r }
    fn start(ui: &mut UiState) -> Action { let aberto = jogando(ui); passo_do_guia(ui, i(), true, aberto) }
    /// Leva o foco ao ícone e o abre.
    fn no(ui: &mut UiState, qual: Botao) -> Action {
        p(ui, baixo(1));
        p(ui, Input { left: 20, ..i() });
        let k = ui.ps5_barra.vista.iter().position(|b| *b == qual).unwrap() as u32;
        p(ui, Input { right: k, ..i() });
        p(ui, a())
    }

    #[test]
    fn a_tabela_segue_a_ordem_dos_botoes() {
        for (n, b) in TODOS.iter().enumerate() { assert_eq!(b.0 as usize, n, "{:?}", b.0); }
    }

    #[test]
    fn o_foco_comeca_no_primeiro_cartao_e_descer_cai_no_seletor() {
        let mut ui = guia(true);
        assert_eq!(p(&mut ui, i()), Action::None);
        assert!(!ui.ps5.controle.na_barra && ui.ps5.controle.cartao == 0);
        assert_eq!(p(&mut ui, a()), Action::Resume, "o primeiro cartão é o do jogo");
        p(&mut ui, baixo(1));
        assert_eq!(ui.ps5_barra.vista[ui.ps5.controle.botao], Botao::Seletor);
        p(&mut ui, Input { up: 1, ..i() });
        assert!(!ui.ps5.controle.na_barra);
        assert_eq!(p(&mut ui, b()), Action::Resume);
        let mut ui = guia(false);
        assert_eq!(p(&mut ui, a()), Action::Catalogue);
        assert_eq!(p(&mut ui, b()), Action::Previous);
    }

    /// Nenhum ícone joga a pessoa para fora do menu: cada um abre o painel dele, e o B o fecha.
    #[test]
    fn cada_icone_abre_o_painel_dele_e_o_b_volta_a_barra() {
        for qual in Barra::default().vista {
            let mut ui = guia(true);
            let acao = no(&mut ui, qual);
            if qual == Botao::Inicio { assert_eq!((acao, ui.console.page), (Action::None, Page::Home)); continue; }
            assert_eq!(acao, match qual { Botao::Seletor => Action::VoltarATroca, Botao::Musica => Action::ListaDeApps, _ => Action::None }, "{qual:?}");
            assert_eq!((ui.console.page, ui.ps5.controle.painel), (Page::Quick, Some(qual)));
            p(&mut ui, baixo(99));
            assert_eq!(p(&mut ui, b()), Action::None);
            assert!(ui.ps5.controle.painel.is_none() && ui.ps5.controle.na_barra && ui.ps5_barra.vista[ui.ps5.controle.botao] == qual);
        }
    }

    #[test]
    fn o_seletor_troca_fecha_e_nao_repete_a_janela_do_jogo() {
        let janela = |hwnd, titulo: &str| crate::alternar::Janela { hwnd, titulo: titulo.into(), icone: String::new(), slot: -1 };
        let mut ui = guia(true);
        ui.janelas = vec![janela(7, "Hades"), janela(8, "Spotify")];
        ui.ps5.janela_do_jogo = 7;
        no(&mut ui, Botao::Seletor);
        let nomes: Vec<_> = itens(&ui, None, Botao::Seletor).into_iter().map(|i| (i.l.nome, i.l.secao)).collect();
        assert_eq!((nomes[0].0.as_str(), nomes[0].1.as_str(), nomes[1].0.as_str(), nomes[2].1.as_str()), ("Hades", "Ativos", "Spotify", "Jogos recentes"));
        assert_eq!(p(&mut ui, a()), Action::Resume);
        // Opções no jogo: voltar, a página dele e fechar, que pergunta.
        start(&mut ui);
        assert_eq!(ui.ps5.controle.lateral, Some(0));
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Abrir { jogo: 5, jogar: false });
        start(&mut ui);
        p(&mut ui, baixo(9));
        p(&mut ui, a());
        assert_eq!(ui.console.page, Page::Confirm(PowerAction::CloseGame));
        // O "não" devolve ao Seletor, na mesma linha.
        ui.console.step(b(), 0, true);
        crate::ps5ish::animar(&mut ui, 0.016);
        assert_eq!((ui.console.page, ui.ps5.controle.painel), (Page::Quick, Some(Botao::Seletor)));
        // A janela é a segunda da lista do Windows.
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Switch(2));
        start(&mut ui);
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::CloseWindow(2));
        // O jogo recente abre; o B no menu só o fecha.
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Abrir { jogo: 5, jogar: true });
        start(&mut ui);
        p(&mut ui, b());
        assert!(ui.ps5.controle.lateral.is_none() && ui.ps5.controle.painel.is_some());
        // A lista encolheu com o menu aberto: nada de linha que não existe.
        start(&mut ui);
        (ui.janelas, ui.home_count) = (Vec::new(), 0);
        assert_eq!(p(&mut ui, a()), Action::None);
        assert!(ui.ps5.controle.lateral.is_none());
    }

    #[test]
    fn o_som_e_o_mic_mexem_no_nivel_e_a_saida_abre_a_lista() {
        let mut ui = guia(false);
        no(&mut ui, Botao::Som);
        assert_eq!(p(&mut ui, a()), Action::None);
        assert!(ui.ps5.controle.lateral.is_none(), "sem saídas lidas não há lista");
        ui.ps5.pc.saidas = ["TV", "Fone"].map(|n| crate::guia_pc::Saida { nome: n.into(), ..Default::default() }).to_vec();
        p(&mut ui, a());
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Guia(DoGuia::Saida(1)));
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, Input { right: 2, ..i() }), Action::Volume(10));
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Mute);
        let mut ui = guia(false);
        no(&mut ui, Botao::Mic);
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::None, "sem microfone, nada");
        ui.ps5.pc.mic.tem = true;
        assert_eq!(p(&mut ui, a()), Action::Guia(DoGuia::MicMudo));
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, Input { left: 1, ..i() }), Action::Guia(DoGuia::MicNivel(-5)));
    }

    #[test]
    fn a_energia_dorme_sem_perguntar_e_o_resto_pergunta() {
        let mut ui = guia(false);
        no(&mut ui, Botao::Energia);
        assert_eq!(p(&mut ui, a()), Action::Power(PowerAction::Repouso));
        for (n, qual) in [(1, PowerAction::Shutdown), (2, PowerAction::Restart), (3, PowerAction::Exit)] {
            p(&mut ui, baixo(1));
            assert_eq!(p(&mut ui, a()), Action::None);
            assert_eq!(ui.console.page, Page::Confirm(qual));
            assert!(!ui.console.confirm_yes, "a resposta começa no não");
            ui.console.step(b(), 0, false);
            crate::ps5ish::animar(&mut ui, 0.016);
            assert_eq!((ui.console.page, ui.ps5.controle.painel, ui.ps5.controle.sel), (Page::Quick, Some(Botao::Energia), n), "o não volta à mesma linha");
        }
        p(&mut ui, baixo(1));
        assert_eq!(p(&mut ui, a()), Action::Power(PowerAction::Hide));
    }

    #[test]
    fn a_energia_do_menu_da_foto_volta_ao_inicio() {
        let mut ui = guia(false);
        ui.console.open(Page::Power);
        ui.console.energia_do_inicio = true;
        p(&mut ui, i());
        assert_eq!((ui.console.page, ui.ps5.controle.painel, ui.ps5.controle.sel), (Page::Quick, Some(Botao::Energia), 0));
        p(&mut ui, baixo(1));
        p(&mut ui, a());
        ui.console.step(b(), 0, false);
        crate::ps5ish::animar(&mut ui, 0.016);
        assert_eq!(ui.ps5.controle.sel, 1);
        assert_eq!(p(&mut ui, b()), Action::None);
        assert_eq!(ui.console.page, Page::Home);
        assert!(!ui.console.energia_do_inicio);
    }

    #[test]
    fn a_barra_se_arruma_e_volta_igual_do_arquivo() {
        let mut ui = guia(false);
        p(&mut ui, baixo(1));
        p(&mut ui, Input { right: 1, ..i() });
        start(&mut ui);
        // Pega as Notificações, leva duas casas, guarda e solta.
        p(&mut ui, a());
        p(&mut ui, Input { right: 2, ..i() });
        assert_eq!(ui.ps5_barra.vista[4], Botao::Avisos);
        p(&mut ui, baixo(1));
        p(&mut ui, a());
        assert!(!ui.ps5_barra.vista.contains(&Botao::Avisos) && ui.ps5_barra.guardados.contains(&Botao::Avisos));
        assert_eq!(start(&mut ui), Action::Guia(DoGuia::Gravar));
        assert!(ui.ps5.controle.arruma.is_none() && ui.ps5.controle.na_barra);
        assert_eq!(Barra::ler(&ui.ps5_barra.texto()), ui.ps5_barra);
        // O Início não sai da barra.
        p(&mut ui, Input { left: 20, ..i() });
        start(&mut ui);
        p(&mut ui, a());
        p(&mut ui, baixo(1));
        assert_eq!(ui.ps5_barra.vista[0], Botao::Inicio);
    }

    #[test]
    fn a_barra_do_arquivo_nunca_perde_nem_repete_um_controle() {
        assert_eq!(Barra::ler(""), Barra::default());
        assert_eq!(Barra::ler("lixo,;,"), Barra::default());
        assert_eq!(Barra::default().texto(), "");
        for texto in ["som", "som,som;som,energia", "captura,inicio;seletor", "energia;inicio,mic,mic,nada"] {
            let b = Barra::ler(texto);
            let mut todos: Vec<usize> = b.vista.iter().chain(&b.guardados).map(|b| *b as usize).collect();
            todos.sort_unstable();
            assert_eq!(todos, (0..TODOS.len()).collect::<Vec<_>>(), "{texto}");
            assert!(b.guardados.iter().all(|b| !fixo(*b)), "{texto}");
        }
    }

    #[test]
    fn os_avisos_deixam_de_ser_novos_quando_lidos() {
        let mut ui = guia(false);
        for n in 0..40 { avisar(&mut ui, ic::SINO, &n.to_string(), ""); }
        assert_eq!((ui.ps5_avisos.len(), ui.ps5_avisos[0].titulo.as_str()), (30, "39"));
        no(&mut ui, Botao::Avisos);
        assert!(ui.ps5_avisos.iter().all(|a| a.novo));
        p(&mut ui, a());
        assert!(quieto(&ui));
        p(&mut ui, b());
        assert!(ui.ps5_avisos.iter().all(|a| !a.novo));
        ui.tema = Tema::Xbox;
        assert!(!quieto(&ui), "o botão que desliga só existe neste tema");
    }

    /// Cem mil apertos ao acaso, com tudo mudando embaixo: nada sai da lista e o B sempre sai.
    #[test]
    fn nenhuma_sequencia_prende_ou_derruba_o_menu() {
        let mut semente = 0x2545_f491_4f6c_dd1du64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut ui = guia(false);
        for _ in 0..100_000 {
            if sorte(30) == 0 { ui.home_count = sorte(3) as usize; }
            if sorte(30) == 0 { ui.running_name = if sorte(2) == 0 { "Hades".into() } else { String::new() }; }
            if sorte(30) == 0 { ui.janelas = (0..sorte(4)).map(|k| crate::alternar::Janela { hwnd: k as usize, ..Default::default() }).collect(); }
            if sorte(30) == 0 { ui.ps5.pc.musica = (sorte(2) == 0).then(Default::default); ui.ps5.pc.foto = (sorte(2) == 0).then(Default::default); }
            let q = sorte(9);
            let e = Input { up: (q == 0) as u32, down: (q == 1) as u32 * 2, left: (q == 2) as u32 * 3, right: (q == 3) as u32 * 2, accept: q == 4 || q == 5, back: q == 6, tab_next: q == 7, ..i() };
            let aberto = jogando(&ui);
            match passo_do_guia(&mut ui, e, q == 8, aberto) {
                Action::Switch(k) | Action::CloseWindow(k) => assert!(k >= 1 && k <= ui.janelas.len()),
                Action::Resume => assert!(aberto),
                _ => {}
            }
            crate::ps5ish::animar(&mut ui, 0.016);
            if ui.console.page != Page::Quick { ui.console.open(Page::Quick); }
            if sorte(200) == 0 {
                let saiu = (0..6).any(|_| { let r = passo_do_guia(&mut ui, b(), false, aberto); matches!(r, Action::Resume | Action::Previous) });
                assert!(saiu, "{:?}", ui.ps5.controle);
            }
        }
    }
}
