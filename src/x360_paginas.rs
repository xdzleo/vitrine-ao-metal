//! As páginas que o guia do tema Xbox 360 Metro abre: a Comunidade (grupo, amigos, mensagens e
//! jogadores), o perfil de uma pessoa, a conversa, a lista de conquistas e a grade de um jogo.
//!
//! São as do console de verdade, lidas em quadros de vídeos dele na régua de 1280×720: o painel
//! claro de 863×525 no meio da tela, o nome da página, a foto e a hora em cima e os botões
//! embaixo. O que o Discord, o WhatsApp e o RetroAchievements têm a mais segue o mesmo painel.
//!
//! Só o desenho e o andar pelas listas moram aqui. O que cada aperto FAZ no mundo (mandar a
//! mensagem, aceitar o pedido, abrir o grupo) continua sendo do laço (`social_acao`).

use std::sync::Arc;

use crate::{
    console_model::Page,
    controller_glyphs::Button,
    discord::Estado as Ligado,
    layout::{self, Fonts, QuadList, Screen, UiState},
    library::Library,
    pano360::{self, sai, Anima, Fam::*, Letra, Pano},
    perfil_screen::{self, data_br, milhar, Entrada, Pedido, ABA_RECENTES},
    ps5ish::{argb, mistura, BRANCO},
    social_screen as casa,
    system_icons as icon,
    temas::Tema,
    text::Atlas,
    theme::{alpha, Color, Theme},
    x360::{corpo_do_inicio, foto},
    redes,
    xbox_social::{self, Acao, Ficha, Mensagem, Menu, Pessoa, ABA_DISCORD, ABA_STEAM, ABA_UBISOFT, ABA_WHATSAPP},
};

/* O painel, na régua de 1280×720. */
const X: f32 = 207.0;
const Y: f32 = 91.0;
const W: f32 = 863.0;
const H: f32 = 525.0;
/// A altura das abas do alto.
const ABA_H: f32 = 44.0;
/// Onde começam as linhas, embaixo das abas.
const LISTA_Y: f32 = 148.0;
const LINHA: f32 = 69.0;
const TEXTO: Letra = (Normal, 23.5);
const EMBAIXO: Letra = (Normal, 22.0);
const FORTE: Letra = (Meia, 23.0);
const PE: Letra = (Normal, 21.5);

const CLARO: Color = argb(0xffe8eaeb);
const ESCURO: Color = argb(0xff1d2225);
const CINZA: Color = argb(0xff6b7074);
const DO_PE: Color = argb(0xff3c4246);
const VERDE: Color = argb(0xff078a06);
const NO_VERDE: Color = argb(0xffbfe3bd);
const FECHADA: Color = argb(0xff4d5c6b);
const NA_FECHADA: Color = argb(0xfff0f3f5);
const FIO: Color = argb(0xffb4bcc1);
const LONGE: Color = argb(0xffdf4a28);
const PERTO: Color = argb(0xff1f9c1f);
const NOVA: Color = argb(0xffe08a1c);

/// As abas da Comunidade, na ordem do console.
pub const GRUPO: usize = 0;
pub const AMIGOS: usize = 1;
pub const MENSAGENS: usize = 2;
pub const JOGADORES: usize = 3;

/// Quantas conquistas cabem numa fileira da grade, e quantas fileiras.
const COLUNAS: usize = 8;
const FILEIRAS: usize = 3;

#[derive(Clone, Debug)]
pub struct Estado {
    /// A aba da Comunidade.
    com: usize,
    /// O foco numa linha que não é uma pessoa da lista (uma ação, um pedido, um convite).
    esp: Option<usize>,
    por_nome: bool,
    /// A segunda aba do perfil de uma pessoa.
    pessoal: bool,
    /// A página do próprio perfil; `pelo_meu`: as conquistas foram abertas dela.
    meu: bool,
    pelo_meu: bool,
    meu_sel: usize,
    /// A conquista em foco na grade do jogo aberto (`Page::Achievements`).
    do_jogo: usize,
    /// O que o Xbox diz da pessoa do perfil aberto, e de quem já foi pedido.
    pub ficha: Option<Arc<Ficha>>,
    pedida: String,
    /// A lista mudou de dona: as fotos dela precisam ser pedidas.
    fotos: bool,

    topo: Anima,
    chave: u64,
    tipo: u8,
    t: f32,
    troca: (f32, f32),
}

const FAZ_TEMPO: f32 = 99.0;

impl Default for Estado {
    fn default() -> Self {
        Estado {
            com: AMIGOS, esp: None, por_nome: false, pessoal: false, meu: false, pelo_meu: false, meu_sel: 0, do_jogo: 0, ficha: None, pedida: String::new(), fotos: false,
            topo: Anima::em(0.0), chave: 0, tipo: 0, t: 0.0, troca: (FAZ_TEMPO, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Qual { Comunidade = 1, Servico, Conversa, Opcoes, Eu, Jogos, Grade }

/// A página deste tema que está na tela, se alguma está.
fn qual(ui: &UiState) -> Option<Qual> {
    if ui.tema != Tema::Xbox360 { return None; }
    let so = &ui.social;
    Some(match ui.screen {
        // O menu de uma mensagem fica por cima da conversa dela.
        Screen::Social if so.menu.is_some() => Qual::Opcoes,
        Screen::Social if so.no_chat => Qual::Conversa,
        Screen::Social if so.aba >= ABA_DISCORD => Qual::Servico,
        Screen::Social => Qual::Comunidade,
        Screen::Perfil if ui.perfil.jogo.is_some() => Qual::Grade,
        Screen::Perfil if ui.x360.pag.meu => Qual::Eu,
        Screen::Perfil => Qual::Jogos,
        Screen::Console if ui.console.page == Page::Achievements => Qual::Grade,
        _ => return None,
    })
}

/// Uma página destas está na tela, com o Início atrás.
pub fn aberta(ui: &UiState) -> bool { qual(ui).is_some() }

/* ------------------------------------------------------------------ */
/* As linhas da Comunidade                                            */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq)]
enum Linha {
    Faz(Acao),
    /// Alguém do grupo que não está entre os amigos.
    Membro,
    Pedido(usize),
    Convite(usize),
    /// Uma pessoa da aba do serviço (`Tela::linhas`).
    Pessoa(usize),
}

/// As linhas da aba aberta. As que não são pessoas vêm sempre antes.
fn linhas(ui: &UiState) -> Vec<Linha> {
    let (so, e) = (&ui.social, &ui.x360.pag);
    let r = &so.retrato;
    match e.com {
        GRUPO => {
            if !ui.party.ativa() { return vec![Linha::Faz(Acao::PartyCriar)]; }
            let achados: Vec<Option<usize>> = ui.party.membros.iter().map(|x| r.amigos.iter().position(|a| &a.xuid == x)).collect();
            let mut v = vec![Linha::Faz(Acao::PartyMudo), Linha::Faz(Acao::PartySair)];
            v.extend(achados.iter().filter(|a| a.is_none()).map(|_| Linha::Membro));
            v.extend(achados.into_iter().flatten().map(Linha::Pessoa));
            v
        }
        MENSAGENS => {
            let quem = |nova: bool| r.amigos.iter().enumerate().filter(move |(_, p)| p.nao_lida == nova && (nova || !p.ultima.is_empty())).map(|(i, _)| Linha::Pessoa(i));
            (0..r.pedidos.len()).map(Linha::Pedido).chain((0..r.convites.len()).map(Linha::Convite)).chain(quem(true)).chain(quem(false)).collect()
        }
        JOGADORES => std::iter::once(Linha::Faz(Acao::BuscarAmigo)).chain((0..if so.aba == 2 { r.busca.len() } else { 0 }).map(Linha::Pessoa)).collect(),
        _ => {
            let mut v: Vec<usize> = (0..r.amigos.len()).collect();
            if e.por_nome { v.sort_by_cached_key(|&i| r.amigos[i].gamertag.to_lowercase()); } else { v.sort_by_key(|&i| !r.amigos[i].online); }
            v.into_iter().map(Linha::Pessoa).collect()
        }
    }
}

/// Onde o foco está na lista.
fn posicao(ui: &UiState, l: &[Linha]) -> usize {
    match ui.x360.pag.esp.filter(|&k| l.get(k).is_some_and(|l| !matches!(l, Linha::Pessoa(_)))) {
        Some(k) => k,
        None => l.iter().position(|&l| l == Linha::Pessoa(ui.social.sel)).unwrap_or(0),
    }
}

fn ir_para(ui: &mut UiState, k: usize) {
    match linhas(ui).get(k) {
        Some(&Linha::Pessoa(i)) => {
            ui.x360.pag.esp = None;
            if ui.social.sel != i {
                (ui.social.sel, ui.x360.pag.fotos) = (i, true);
                ui.social.pedida.clear();
            }
        }
        Some(_) => ui.x360.pag.esp = Some(k),
        None => ui.x360.pag.esp = None,
    }
}

/// Abre uma aba da Comunidade, no alto da lista.
pub fn comunidade(ui: &mut UiState, com: usize) {
    let e = &mut ui.x360.pag;
    let com = com.min(JOGADORES);
    if com != e.com { e.troca = (0.0, if com > e.com { 1.0 } else { -1.0 }); }
    (e.com, e.esp, e.pessoal, e.fotos) = (com, None, false, true);
    let aba = if com == JOGADORES { 2 } else { 0 };
    if ui.social.aba != aba { ui.social.trocar_aba(aba); }
    ir_para(ui, 0);
}

fn trocar_servico(ui: &mut UiState, aba: usize) {
    if ui.social.aba == aba { return; }
    ui.x360.pag.troca = (0.0, if aba > ui.social.aba { 1.0 } else { -1.0 });
    ui.x360.pag.fotos = true;
    ui.social.trocar_aba(aba);
}

/// Outra parte do app troca a aba dos amigos por conta própria (a busca, uma notificação): a
/// Comunidade vai atrás dela.
fn acertar(ui: &mut UiState) {
    ui.social.na_trilha = false;
    let so = &ui.social;
    if so.menu.is_some() || so.no_chat || so.visor.is_some() { return; }
    match (so.aba, ui.x360.pag.com) {
        (2, com) if com != JOGADORES => comunidade(ui, JOGADORES),
        (0, JOGADORES) => comunidade(ui, AMIGOS),
        // Um pedido ou convite aberto pela aba das mensagens volta para ela, na mesma linha.
        (1, _) => {
            ui.social.trocar_aba(0);
            (ui.x360.pag.com, ui.x360.pag.fotos) = (MENSAGENS, true);
        }
        _ => {}
    }
}

/// As fotos da lista precisam ser pedidas outra vez? Pergunta e esquece.
pub fn quer_fotos(ui: &mut UiState) -> bool { std::mem::take(&mut ui.x360.pag.fotos) }

/// As pessoas à vista e em volta, na ordem da tela: as fotos delas são as que sobem.
pub fn a_vista(ui: &UiState) -> Option<Vec<usize>> {
    if qual(ui) != Some(Qual::Comunidade) { return None; }
    let l = linhas(ui);
    let k = posicao(ui, &l);
    Some(l[k.saturating_sub(10)..(k + 12).min(l.len())].iter().filter_map(|l| match l { Linha::Pessoa(i) => Some(*i), _ => None }).collect())
}

/// De quem falta saber o gamerscore e a reputação: a pessoa do perfil aberto.
pub fn ficha_que_falta(ui: &mut UiState) -> Option<String> {
    if !tem_pessoal(ui) || qual(ui) != Some(Qual::Opcoes) { return None; }
    let x = ui.social.selecionada().map(|p| p.xuid.clone())?;
    let e = &mut ui.x360.pag;
    if e.pedida == x || x.is_empty() || !x.bytes().all(|b| b.is_ascii_digit()) { return None; }
    e.pedida.clone_from(&x);
    Some(x)
}

/* ------------------------------------------------------------------ */
/* O controle                                                         */
/* ------------------------------------------------------------------ */

/// O que a tela de amigos pede ao laço.
#[derive(Clone, Debug, PartialEq)]
pub enum Quer {
    Nada,
    /// O aperto segue para `social_input`: a conversa, os menus e os serviços andam por lá.
    Passa,
    /// A conversa com a pessoa em foco, já com o que foi digitado.
    Abrir(String),
    /// O perfil da pessoa (ou o pedido) em foco, com o que dá para fazer.
    Perfil,
    Faz(Acao),
    Buscar(String),
    Sair,
}

/// O que o X faz com um amigo: chama para o grupo, ou abre um com ele.
fn do_grupo(ui: &UiState, xuid: &str) -> (Acao, &'static str) {
    // O grupo é do Xbox: quem é de outra rede é chamado para o jogo, ou para conversar.
    match redes::qual(xuid) {
        redes::Qual::Xbox => {}
        redes::Qual::Steam => return (Acao::ConvidarJogo, "Convidar para o jogo"),
        redes::Qual::Ubisoft => return (Acao::Abrir, "Conversar"),
    }
    if !ui.party.ativa() { return (Acao::PartyCriar, "Iniciar um grupo"); }
    if ui.party.membros.iter().any(|m| m == xuid) { (Acao::PartyMudo, do_microfone(ui)) } else { (Acao::PartyConvidar, "Convidar para o grupo") }
}

fn do_microfone(ui: &UiState) -> &'static str { if ui.party.mudo || ui.party.sem_mic { "Ligar o microfone" } else { "Silenciar o microfone" } }

/// Um passo na tela de amigos.
pub fn passo_social(ui: &mut UiState, p: &crate::Pending) -> Quer {
    acertar(ui);
    let lado = (p.tab_next || p.right > 0) as i32 - (p.tab_prev || p.left > 0) as i32;
    match qual(ui) {
        _ if ui.social.visor.is_some() => return Quer::Passa,
        // As duas abas do perfil de uma pessoa.
        Some(Qual::Opcoes) if lado != 0 && tem_pessoal(ui) => {
            ui.x360.pag.pessoal = lado > 0;
            return Quer::Nada;
        }
        Some(Qual::Servico) if lado != 0 => {
            trocar_servico(ui, (ui.social.aba as i32 + lado).clamp(ABA_DISCORD as i32, ABA_UBISOFT as i32) as usize);
            return Quer::Nada;
        }
        Some(Qual::Comunidade) => {}
        _ => return Quer::Passa,
    }
    if p.back { return Quer::Sair; }
    let com = ui.x360.pag.com;
    if lado != 0 {
        let para = (com as i32 + lado).clamp(0, JOGADORES as i32) as usize;
        if para != com { comunidade(ui, para); }
        return Quer::Nada;
    }
    let l = linhas(ui);
    if !p.typed.is_empty() && com == JOGADORES { return Quer::Buscar(p.typed.clone()); }
    if l.is_empty() { return Quer::Nada; }
    // Os gatilhos pulam uma tela da lista.
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize) * 6;
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize) * 6;
    let k = (posicao(ui, &l) + desce).saturating_sub(sobe).min(l.len() - 1);
    // Sempre, e não só quando anda: a linha com a cor do foco é a que o A abre.
    ir_para(ui, k);
    match l[k] {
        Linha::Pessoa(_) if !p.typed.is_empty() => Quer::Abrir(p.typed.clone()),
        Linha::Pessoa(_) if p.accept && com == MENSAGENS => Quer::Abrir(String::new()),
        Linha::Pessoa(_) if p.accept || (p.favorite && com == MENSAGENS) => {
            ui.x360.pag.pessoal = false;
            Quer::Perfil
        }
        Linha::Pessoa(i) if p.favorite && com == AMIGOS => Quer::Faz(do_grupo(ui, &ui.social.retrato.amigos[i].xuid).0),
        Linha::Pessoa(_) if p.toggle_search && com == JOGADORES => Quer::Faz(Acao::PedirAmizade),
        _ if p.toggle_search && com == AMIGOS => {
            ui.x360.pag.por_nome ^= true;
            Quer::Nada
        }
        Linha::Faz(Acao::BuscarAmigo) if p.accept => Quer::Buscar(String::new()),
        // O grupo sem ninguém escolhido: o laço o abre vazio.
        Linha::Faz(a) if p.accept => {
            ui.social.pedido_da_party = Some(a);
            Quer::Nada
        }
        _ if p.favorite && com == GRUPO && ui.party.ativa() => {
            ui.social.pedido_da_party = Some(Acao::PartyMudo);
            Quer::Nada
        }
        Linha::Pedido(i) if p.accept => abrir_pedido(ui, i),
        Linha::Convite(i) if p.accept => abrir_pedido(ui, ui.social.retrato.pedidos.len() + i),
        _ => Quer::Nada,
    }
}

/// O pedido (ou o convite) é uma linha da aba deles no serviço.
fn abrir_pedido(ui: &mut UiState, i: usize) -> Quer {
    ui.social.trocar_aba(1);
    (ui.social.sel, ui.x360.pag.pessoal, ui.x360.pag.fotos) = (i, false, true);
    Quer::Perfil
}

/// O que há na página do próprio perfil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meu { Conquistas, Retro, Atividade, Amigos, Atualizar }

fn do_meu(ui: &UiState) -> Vec<(Meu, &'static str)> {
    let mut v = vec![(Meu::Conquistas, "Conquistas")];
    if tem_retro(ui) { v.push((Meu::Retro, "RetroAchievements")); }
    v.extend([(Meu::Atividade, "Atividade recente"), (Meu::Amigos, "Amigos"), (Meu::Atualizar, "Atualizar o perfil")]);
    v
}

fn tem_retro(ui: &UiState) -> bool { ui.perfil.dados.as_ref().is_some_and(|p| !p.retro.is_empty()) }

/// O que o perfil abre: a página da pessoa (`meu`), ou direto as conquistas.
pub fn abrir_perfil(ui: &mut UiState, meu: bool) {
    let e = &mut ui.x360.pag;
    (e.meu, e.pelo_meu, e.meu_sel) = (meu, false, 0);
    if meu { ui.perfil.aba = 0; }
}

/// A lista do lado: as conquistas do Xbox, as do RetroAchievements e a atividade.
fn outra_lista(ui: &UiState, passo: i32) -> usize {
    let v: &[usize] = if tem_retro(ui) { &[0, 1, ABA_RECENTES] } else { &[0, ABA_RECENTES] };
    let k = v.iter().position(|&a| a == ui.perfil.aba).unwrap_or(0) as i32;
    v[(k + passo).rem_euclid(v.len() as i32) as usize]
}

/// Um passo na grade de `n` conquistas, a partir de `sel`.
fn andar_na_grade(sel: usize, n: usize, p: &crate::Pending) -> usize {
    if n == 0 { return 0; }
    let k = (sel + p.right as usize).min(n - 1).saturating_sub(p.left as usize);
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize) * FILEIRAS;
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize) * FILEIRAS;
    let (linha, coluna) = (k / COLUNAS, k % COLUNAS);
    let para = (linha + desce).saturating_sub(sobe).min((n - 1) / COLUNAS);
    // A última fileira pode ser mais curta: o foco vai para o fim dela.
    (para * COLUNAS + coluna).min(n - 1)
}

/// As conquistas do jogo aberto (`Page::Achievements`).
pub fn passo_das_conquistas(ui: &mut UiState, p: &crate::Pending) {
    ui.x360.pag.do_jogo = andar_na_grade(ui.x360.pag.do_jogo, ui.achievements.len(), p);
}

/// Um passo no perfil.
pub fn passo_do_perfil(ui: &mut UiState, p: &crate::Pending) -> Pedido {
    let resto = Entrada { accept: p.accept, back: p.back, atualizar: p.favorite, ..Default::default() };
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize + p.right as usize) * 7;
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize + p.left as usize) * 7;
    let andar = |k: usize, n: usize| (k + desce).saturating_sub(sobe).min(n.saturating_sub(1));
    match qual(ui) {
        Some(Qual::Grade) => {
            let n = ui.perfil.jogo_aberto().map_or(0, |j| j.conquistas.len());
            ui.perfil.sel_conquista = andar_na_grade(ui.perfil.sel_conquista, n, p);
            ui.perfil.entrada(Entrada { accept: false, ..resto })
        }
        Some(Qual::Eu) => {
            if p.back { return Pedido::Sair; }
            let v = do_meu(ui);
            let k = andar(ui.x360.pag.meu_sel, v.len());
            ui.x360.pag.meu_sel = k;
            if p.favorite || (p.accept && v[k].0 == Meu::Atualizar) { return ui.perfil.entrada(Entrada { atualizar: true, ..Default::default() }); }
            if !p.accept { return Pedido::Nada; }
            if v[k].0 == Meu::Amigos {
                // O B dos amigos sai para onde o do perfil sairia.
                ui.social.voltar = Some(ui.perfil.voltar.take().unwrap_or((Screen::Console, Page::Home)));
                (ui.social.no_guia, ui.social.no_chat, ui.social.menu) = (None, false, None);
                ui.screen = Screen::Social;
                comunidade(ui, AMIGOS);
                return Pedido::Nada;
            }
            ui.perfil.aba = match v[k].0 { Meu::Retro => 1, Meu::Atividade => ABA_RECENTES, _ => 0 };
            (ui.x360.pag.meu, ui.x360.pag.pelo_meu) = (false, true);
            Pedido::Nada
        }
        _ => {
            if p.back && ui.x360.pag.pelo_meu {
                (ui.x360.pag.meu, ui.x360.pag.pelo_meu) = (true, false);
                return Pedido::Nada;
            }
            let lado = (p.tab_next || p.toggle_search) as i32 - p.tab_prev as i32;
            if lado != 0 {
                ui.perfil.aba = outra_lista(ui, lado);
                ui.x360.pag.troca = (0.0, lado as f32);
                return Pedido::Nada;
            }
            let aba = ui.perfil.aba.min(ABA_RECENTES);
            let n = if aba == ABA_RECENTES { ui.perfil.recentes.len() } else { ui.perfil.jogos().len() };
            // Sem jogos ainda, a posição pedida fica.
            if n > 0 { ui.perfil.sel[aba] = andar(ui.perfil.sel[aba], n); }
            ui.perfil.entrada(resto)
        }
    }
}

/* ------------------------------------------------------------------ */
/* O tempo                                                            */
/* ------------------------------------------------------------------ */

/// A lista da página: qual é, a linha em foco, quantas há e quantas cabem.
fn rolagem(ui: &UiState, q: Qual) -> (u64, usize, usize, usize) {
    let (so, pf, e) = (&ui.social, &ui.perfil, &ui.x360.pag);
    let (qual, sel, n, cabem) = match q {
        Qual::Comunidade => {
            let l = linhas(ui);
            (e.com as u64, posicao(ui, &l), l.len(), 6)
        }
        Qual::Servico => (so.aba as u64, so.sel, so.total(), 6),
        Qual::Conversa => (0, 0, 0, 1),
        Qual::Opcoes => (0, so.menu.as_ref().map_or(0, |m| m.sel), so.menu.as_ref().map_or(0, |m| m.itens.len()), 10),
        Qual::Eu => (0, e.meu_sel, do_meu(ui).len(), 10),
        Qual::Jogos => (pf.aba as u64, pf.sel[pf.aba.min(ABA_RECENTES)], if pf.aba == ABA_RECENTES { pf.recentes.len() } else { pf.jogos().len() }, 7),
        Qual::Grade => {
            let (sel, n) = if ui.screen == Screen::Perfil { (pf.sel_conquista, pf.jogo_aberto().map_or(0, |j| j.conquistas.len())) } else { (e.do_jogo, ui.achievements.len()) };
            (pf.jogo.map_or(0, |j| j as u64 + 1), sel / COLUNAS, n.div_ceil(COLUNAS), FILEIRAS)
        }
    };
    (mistura(&[q as u64, qual]), sel, n, cabem)
}

/// O que muda o foco aqui, para o som.
pub fn marca(ui: &UiState) -> u64 {
    let Some(q) = qual(ui) else { return 0 };
    let e = &ui.x360.pag;
    let (chave, sel, ..) = rolagem(ui, q);
    mistura(&[chave, sel as u64, e.do_jogo as u64, ui.perfil.sel_conquista as u64, e.pessoal as u64, e.por_nome as u64])
}

/// A aba de agora, para o som da troca.
pub fn aba(ui: &UiState) -> Option<(u8, usize)> {
    Some(match qual(ui)? {
        Qual::Comunidade => (13, ui.x360.pag.com),
        Qual::Servico => (14, ui.social.aba),
        Qual::Jogos => (15, ui.perfil.aba),
        _ => return None,
    })
}

/// Quantas páginas há por cima da primeira. (Do menu e da ficha do jogo o som já sabe.)
pub fn camadas(ui: &UiState) -> u8 {
    match qual(ui) {
        Some(Qual::Conversa) => 1,
        Some(Qual::Jogos) => ui.x360.pag.pelo_meu as u8,
        _ => 0,
    }
}

pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    if ui.tema == Tema::Xbox360 && ui.screen == Screen::Social { acertar(ui); }
    let Some(q) = qual(ui) else {
        // De volta ao guia (ou a outra tela): a próxima página entra de novo.
        let e = &mut ui.x360.pag;
        (e.chave, e.tipo, e.t, e.do_jogo) = (0, 0, 0.0, 0);
        return false;
    };
    let (chave, sel, n, cabem) = rolagem(ui, q);
    let dt = if ui.motion.reduced { FAZ_TEMPO } else { dt };
    let e = &mut ui.x360.pag;
    if e.tipo != q as u8 { (e.tipo, e.t) = (q as u8, 0.0); }
    // O foco anda até a ponta antes de a lista rolar.
    let (de, sel, cabe) = (e.topo.alvo(), sel as f32, cabem as f32);
    let para = if e.chave != chave { sel - cabe + 1.0 } else if sel < de { sel } else { de.max(sel - cabe + 1.0) }.clamp(0.0, n.saturating_sub(cabem) as f32);
    if e.chave != chave { (e.chave, e.topo) = (chave, Anima::em(para)); } else { e.topo.ir(para, 0.16, sai); }
    let mut anda = e.topo.passar(dt);
    for t in [&mut e.t, &mut e.troca.0] {
        if *t < 0.2 { *t += dt; anda = true; }
    }
    anda
}

/* ------------------------------------------------------------------ */
/* As peças do painel                                                 */
/* ------------------------------------------------------------------ */

/// O nome da página, a foto e a hora, em cima do painel; e o painel.
fn moldura(p: &mut Pano, titulo: &str) {
    p.solto((Normal, 24.0), 235.0, 72.0, titulo, CLARO);
    foto(p, 616.0, 36.0, 48.0);
    let hora = &p.ui().console_clock;
    p.solto_na_direita((Normal, 22.0), 1040.0, 72.0, hora, CLARO);
    p.desce(X, Y, W, H, argb(0xfff6fbfd), argb(0xffd2dbde));
}

fn dicas(p: &mut Pano, itens: &[(Button, &str)]) { p.dicas_soltas(236.0, 637.0, 21.0, 19.5, 15.0, CLARO, itens); }

/// Uma linha de texto cortada em `max`.
fn diz(p: &mut Pano, l: Letra, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
    let t = p.corta_solto(l, t, max);
    p.solto(l, x, cy, &t, cor)
}

/// O fundo de uma linha: o verde do foco, ou o fio que a separa da de baixo.
fn linha(p: &mut Pano, x: f32, y: f32, w: f32, h: f32, foco: bool) {
    if foco { p.ret(x, y, w, h, 0.0, VERDE); } else { p.ret(x, y + h - 1.0, w, 1.0, 0.0, FIO); }
}

/// As setinhas do pé da lista: há mais em cima, há mais embaixo.
fn setas(p: &mut Pano, cima: f32, baixo: f32, cy: f32, n: usize, cabem: usize) {
    if n <= cabem { return; }
    let (topo, cor) = (p.ui().x360.pag.topo.alvo(), argb(0xff757e83));
    if topo > 0.0 { p.glifo('\u{e70e}', cima, cy, 13.0, cor); }
    if topo + (cabem as f32) < n as f32 { p.glifo('\u{e70d}', baixo, cy, 13.0, cor); }
}

/// Um quadrado com a foto, ou o desenho do que ela seria enquanto não chega.
fn retrato(p: &mut Pano, fatia: i32, x: f32, y: f32, d: f32, falta: char) {
    if fatia >= 0 {
        let r = [p.x(x), p.y(y), p.l(d)];
        p.t.list.icon(r[0], r[1], r[2], r[2], fatia as u32, 0.0);
        return;
    }
    p.desce(x, y, d, d, argb(0xffd3d8db), argb(0xffb9c0c5));
    p.desenho(falta, x + d * 0.5, y + d * 0.5, d * 0.72, argb(0xff8d969c));
}

/// Desenha as linhas à vista de uma lista que rola, recortada na faixa dela.
fn rolar(p: &mut Pano, y0: f32, passo: f32, cabem: usize, n: usize, mut cada: impl FnMut(&mut Pano, usize, f32)) {
    let topo = p.ui().x360.pag.topo.v();
    let (a, b) = (p.y(y0), p.y(y0 + passo * cabem as f32));
    p.t.list.set_clip_band(a, b);
    p.t.list.recorte(true);
    let de = topo.floor() as usize;
    for k in de..(de + cabem + (topo.fract() > 0.0) as usize).min(n) { cada(p, k, y0 + (k as f32 - topo) * passo); }
    p.t.list.recorte(false);
}

/// O alvo do mouse numa linha de lista que rola: só o clique leva o foco.
#[allow(clippy::too_many_arguments)]
fn alvo(p: &mut Pano, x: f32, y: f32, w: f32, h: f32, foco: bool, ir: fn(&mut UiState, usize), i: usize) {
    let r = [p.x(x), p.y(y), p.l(w), p.l(h)];
    p.t.list.alvo_clique(r[0], r[1], r[2], r[3], foco, ir, i);
}

/// Duas abas: a aberta clara, com o nome à esquerda, e a outra fechada.
fn duas_abas(p: &mut Pano, nomes: [&str; 2], aberta: usize, ir: fn(&mut UiState, usize)) {
    let meio = X + 455.0;
    for (k, nome) in nomes.into_iter().enumerate() {
        let (x, w) = if k == 0 { (X, meio - X) } else { (meio, X + W - meio) };
        let l = p.mede_solto(TEXTO, nome);
        let tx = if k == 0 { x + 28.0 } else { x + (w - l) * 0.5 };
        if k == aberta { p.solto(TEXTO, tx, Y + 22.0, nome, ESCURO); continue; }
        p.ret(x, Y, w, ABA_H, 0.0, FECHADA);
        p.ret(if k == 0 { x + w - 1.5 } else { x }, Y, 1.5, ABA_H, 0.0, argb(0xff3c4753));
        p.solto(TEXTO, tx, Y + 22.0, nome, NA_FECHADA);
        p.alvo_agir(x, Y, w, ABA_H, ir, k);
    }
}

/// Um recado no lugar da lista vazia.
fn recado(p: &mut Pano, y: f32, t: &str) { p.paragrafo((Normal, 22.0), 235.0, y, t, 790.0, 32.0, 6, CINZA); }

/// A página entra crescendo um pouco, como o guia.
fn entra(p: &mut Pano, corpo: impl FnOnce(&mut Pano)) {
    let t = p.ui().x360.pag.t;
    let de = p.marca();
    (p.px, p.py) = (X + W * 0.5, Y + H * 0.5);
    p.e = 0.95 + 0.05 * sai(t / 0.17);
    corpo(p);
    p.e = 1.0;
    p.apagar(de, 0.0, 0.0, (t / 0.1).min(1.0));
}

/// O conteúdo de uma aba recém-trocada chega de lado.
fn chega(p: &mut Pano, de: usize) {
    let (t, lado) = p.ui().x360.pag.troca;
    p.apagar(de, 22.0 * lado * (1.0 - sai(t / 0.155)), 0.0, sai(t / 0.15));
}

/// O jogo aberto (ou o Início) escurecido atrás da página.
fn atras(p: &mut Pano, lib: &Library, w: f32, h: f32) {
    let ui = p.ui();
    if crate::jogo_atras::desenhar(p.t.list, ui, w, h) {
        p.tudo(argb(0x94000000));
    } else {
        corpo_do_inicio(p, lib, false);
        p.tudo(argb(0xe6000000));
    }
    layout::alvos_cobrir();
}

/* ------------------------------------------------------------------ */
/* Os amigos                                                          */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn social(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    let q = qual(ui);
    let mut area = [0.0; 5];
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        atras(p, lib, w, h);
        entra(p, |p| match q {
            Some(Qual::Opcoes) => if let Some(m) = &ui.social.menu { opcoes(p, m) },
            Some(Qual::Conversa) => conversa(p),
            Some(Qual::Servico) => servico(p),
            _ => a_comunidade(p),
        });
        area = [p.x(X + 14.0), p.y(150.0), p.l(W - 28.0), p.l(452.0), p.t.r.s];
    });
    // Sem a conta ligada, o painel mostra como entrar (o QR code) no lugar da lista.
    if q == Some(Qual::Servico) && fora(ui) { casa::painel(list, theme, atlas, fonts, ui, area[0], area[1], area[2], area[3], area[4]); }
    casa::por_cima_da_lista(list, atlas, fonts, ui, w, h, area[4], false);
}

/// O serviço de conversa da aba ainda não está ligado.
fn fora(ui: &UiState) -> bool {
    ui.social.servico().is_some_and(|d| d.estado != Ligado::Pronto && !(d.estado == Ligado::Conectando && !d.lista.is_empty()))
}

/// Quantas mensagens, pedidos e convites esperam resposta.
pub(crate) fn por_ler(ui: &UiState) -> usize {
    let r = &ui.social.retrato;
    r.pedidos.len() + r.convites.len() + r.amigos.iter().filter(|a| a.nao_lida).count()
}

fn a_comunidade(p: &mut Pano) {
    let ui = p.ui();
    let (so, e) = (&ui.social, &ui.x360.pag);
    let r = &so.retrato;
    moldura(p, "Comunidade");

    /* ---------------- as abas ---------------- */
    let online = r.amigos.iter().filter(|a| a.online).count();
    let novas = r.pedidos.len() + r.convites.len() + r.amigos.iter().filter(|a| a.nao_lida).count();
    let no_grupo = if ui.party.ativa() { ui.party.membros.len() + 1 } else { 0 };
    let busca = if so.aba == 2 { r.busca.len() } else { 0 };
    let abas = [
        (pano360::PESSOAS, no_grupo, format!("Grupo ({no_grupo})")), (pano360::PESSOA, online, format!("Amigos ({online} online)")),
        (pano360::CARTA, novas, format!("Mensagens ({novas})")), (pano360::CONTROLE, busca, format!("Jogadores ({busca})")),
    ];
    let (aberta, fechada) = (388.0, (W - 388.0) / 3.0);
    let mut x = X;
    for (k, (g, n, nome)) in abas.iter().enumerate() {
        if k == e.com {
            p.desenho(*g, x + 42.0, Y + 22.0, 34.0, ESCURO);
            diz(p, TEXTO, x + 73.0, Y + 22.0, nome, aberta - 84.0, ESCURO);
            x += aberta;
            continue;
        }
        p.ret(x, Y, fechada, ABA_H, 0.0, FECHADA);
        p.ret(x + if k < e.com { fechada - 1.5 } else { 0.0 }, Y, 1.5, ABA_H, 0.0, argb(0xff3c4753));
        let largo = if k == GRUPO { 6.0 } else { 0.0 };
        p.desenho(*g, x + 62.0 + largo, Y + 22.0, 34.0, NA_FECHADA);
        p.solto((Normal, 22.0), x + 81.0 + largo * 1.6, Y + 22.0, &n.to_string(), NA_FECHADA);
        p.alvo_agir(x, Y, fechada, ABA_H, comunidade, k);
        x += fechada;
    }

    /* ---------------- a lista ---------------- */
    let l = linhas(ui);
    let foco = posicao(ui, &l);
    p.ret(X, LISTA_Y - 1.0, W, 1.0, 0.0, FIO);
    let de = p.marca();
    if l.is_empty() {
        recado(p, 172.0, match e.com {
            MENSAGENS => "Nenhuma mensagem. As conversas com os amigos, os pedidos de amizade e os convites aparecem aqui.",
            _ if !r.aviso.is_empty() => &r.aviso,
            _ => casa::vazio(ui),
        });
    }
    rolar(p, LISTA_Y, LINHA, 6, l.len(), |p, k, y| {
        uma_linha(p, l[k], y, k == foco);
        alvo(p, X, y, W, LINHA, k == foco, ir_para, k);
    });
    chega(p, de);

    /* ---------------- o pé ---------------- */
    let pe = match e.com {
        GRUPO if !ui.party.erro.is_empty() => ui.party.erro.as_str(),
        JOGADORES if r.buscando => "Buscando…",
        _ if !r.aviso.is_empty() && !l.is_empty() => &r.aviso,
        AMIGOS if !l.is_empty() => if e.por_nome { "Em ordem alfabética" } else { "Ordenados por status online" },
        _ => "",
    };
    diz(p, PE, 234.0, 583.0, pe, 560.0, DO_PE);
    if e.com == AMIGOS && !l.is_empty() { p.solto_na_direita(PE, 987.0, 583.0, &format!("{} de {}", foco + 1, l.len()), DO_PE); }
    setas(p, 1010.0, 1035.0, 583.0, l.len(), 6);

    let mut d: Vec<(Button, &str)> = Vec::new();
    let aqui = l.get(foco).copied();
    if !matches!(aqui, None | Some(Linha::Membro)) { d.push((Button::Accept, "Selecionar")); }
    d.push((Button::Back, "Voltar"));
    match (e.com, aqui) {
        (AMIGOS, Some(Linha::Pessoa(i))) => d.extend([(Button::Alternate, do_grupo(ui, &r.amigos[i].xuid).1), (Button::Search, "Mudar a ordem")]),
        (GRUPO, _) if ui.party.ativa() => d.push((Button::Alternate, do_microfone(ui))),
        (MENSAGENS, Some(Linha::Pessoa(_))) => d.push((Button::Alternate, "Ver o perfil")),
        (JOGADORES, Some(Linha::Pessoa(_))) => d.push((Button::Search, "Adicionar amigo")),
        _ => {}
    }
    dicas(p, &d);
}

/// Uma linha da Comunidade: a foto, o nome em cima, a frase embaixo e o status à direita.
fn uma_linha(p: &mut Pano, l: Linha, y: f32, foco: bool) {
    let ui = p.ui();
    let so = &ui.social;
    let r = &so.retrato;
    linha(p, X, y, W, LINHA, foco);
    let (cor, fraca) = if foco { (BRANCO, NO_VERDE) } else { (ESCURO, CINZA) };
    // As que não são pessoas da lista: o desenho do que são, o nome e o que fazem.
    let (g, nome, frase): (char, String, String) = match l {
        Linha::Faz(Acao::PartyCriar) => (pano360::PESSOAS, "Iniciar um grupo".into(), "Converse por voz com os amigos do Xbox".into()),
        Linha::Faz(Acao::PartyMudo) => (pano360::BALAO, do_microfone(ui).into(),
            if ui.party.sem_mic { "Nenhum microfone encontrado" } else if ui.party.mudo { "O grupo não ouve você" } else { "O grupo ouve você" }.into()),
        Linha::Faz(Acao::PartySair) => (pano360::PESSOAS, "Sair do grupo".into(), String::new()),
        Linha::Faz(_) => (pano360::CONTROLE, "Encontrar um jogador".into(), "Pelo gamertag, para adicionar aos amigos".into()),
        Linha::Membro => (pano360::PESSOA, "Jogador do grupo".into(), "Não está entre os seus amigos".into()),
        Linha::Pedido(i) => (pano360::PESSOA, r.pedidos.get(i).map(|q| q.gamertag.clone()).unwrap_or_default(), "Quer ser seu amigo".into()),
        Linha::Convite(i) => {
            let Some(c) = r.convites.get(i) else { return };
            let nome = if c.party { "Convite para o grupo".into() } else if c.jogo.is_empty() { "Convite para jogar".into() } else { format!("Convite para {}", c.jogo) };
            (if c.party { pano360::PESSOAS } else { pano360::CONTROLE }, nome, format!("De {}", c.de))
        }
        Linha::Pessoa(i) => {
            let Some(q) = so.linhas().get(i) else { return };
            retrato(p, so.fotos.get(i).copied().unwrap_or(-1), 216.0, y + 4.0, 60.0, pano360::PESSOA);
            let com = ui.x360.pag.com;
            let (g, gx, tx) = match com { JOGADORES => (pano360::CONTROLE, 691.0, 721.0), MENSAGENS => (pano360::CARTA, 605.0, 632.0), _ => (pano360::PESSOA, 603.0, 632.0) };
            let tom = match com {
                MENSAGENS if !q.nao_lida => alpha(cor, 0.45),
                MENSAGENS => if foco { BRANCO } else { NOVA },
                _ if q.online => if foco { BRANCO } else { PERTO },
                _ => LONGE,
            };
            p.desenho(g, gx, y + 21.0, 34.0, tom);
            let falando = com == GRUPO && ui.party.falando_com.contains(&q.xuid);
            diz(p, TEXTO, tx, y + 22.0, if falando { "Com a voz ligada" } else { &q.presenca }, 1052.0 - tx, cor);
            diz(p, TEXTO, 285.0, y + 22.0, &q.gamertag, gx - 24.0 - 285.0, cor);
            // Embaixo do status não há nada: a frase usa a linha inteira.
            diz(p, EMBAIXO, 285.0, y + 52.0, &q.ultima, 1052.0 - 285.0, fraca);
            return;
        }
    };
    p.ret(216.0, y + 4.0, 60.0, 60.0, 0.0, if foco { argb(0xff056604) } else { FECHADA });
    p.desenho(g, 246.0, y + 34.0, 44.0, BRANCO);
    diz(p, TEXTO, 285.0, y + 22.0, &nome, 760.0, cor);
    diz(p, EMBAIXO, 285.0, y + 52.0, &frase, 760.0, fraca);
}

fn servico(p: &mut Pano) {
    let ui = p.ui();
    let so = &ui.social;
    moldura(p, "Chat");
    // Duas por vez, como nas outras páginas; o lado anda pelas quatro.
    if so.aba >= ABA_STEAM { duas_abas(p, ["Steam", "Ubisoft"], so.aba - ABA_STEAM, |ui, k| trocar_servico(ui, ABA_STEAM + k)); }
    else { duas_abas(p, ["Discord", "WhatsApp"], so.aba - ABA_DISCORD, |ui, k| trocar_servico(ui, ABA_DISCORD + k)); }
    if fora(ui) {
        p.ret(X + 14.0, 150.0, W - 28.0, 452.0, 0.0, argb(0xff2a3239));
        let entrar = so.servico().is_some_and(|d| d.estado == Ligado::Desconectado);
        let da_entrada = [(Button::Accept, if so.aba == ABA_UBISOFT { "Entrar" } else { "Mostrar o QR code" }), (Button::Back, "Voltar")];
        dicas(p, if entrar { &da_entrada } else { &da_entrada[1..] });
        return;
    }
    p.ret(X, LISTA_Y - 1.0, W, 1.0, 0.0, FIO);
    let de = p.marca();
    let n = so.total();
    if n == 0 { recado(p, 172.0, casa::vazio(ui)); }
    rolar(p, LISTA_Y, LINHA, 6, n, |p, k, y| {
        let Some(q) = so.linhas().get(k) else { return };
        let foco = k == so.sel;
        linha(p, X, y, W, LINHA, foco);
        let (cor, fraca) = if foco { (BRANCO, NO_VERDE) } else { (ESCURO, CINZA) };
        let falta = if q.xuid == "voltar" || q.xuid.starts_with("g:") || em_grupo(q) { pano360::PESSOAS } else if q.xuid.starts_with("v:") { pano360::BALAO } else { pano360::PESSOA };
        retrato(p, so.fotos.get(k).copied().unwrap_or(-1), 216.0, y + 4.0, 60.0, falta);
        diz(p, TEXTO, 285.0, y + 22.0, &q.gamertag, 700.0, cor);
        diz(p, EMBAIXO, 285.0, y + 52.0, if !q.ultima.is_empty() && (q.nao_lida || so.aba == ABA_WHATSAPP) { &q.ultima } else { &q.presenca }, 700.0, fraca);
        if q.nao_lida { p.desenho(pano360::CARTA, 1034.0, y + 34.0, 36.0, if foco { BRANCO } else { NOVA }); }
        alvo(p, X, y, W, LINHA, foco, |ui, i| (ui.social.sel, ui.x360.pag.fotos) = (i, true), k);
    });
    chega(p, de);
    diz(p, PE, 234.0, 583.0, &casa::resumo(ui).0, 600.0, DO_PE);
    if n > 0 { p.solto_na_direita(PE, 987.0, 583.0, &format!("{} de {n}", so.sel + 1), DO_PE); }
    setas(p, 1010.0, 1035.0, 583.0, n, 6);
    let d = [(Button::Accept, "Selecionar"), (Button::Back, "Voltar"), (Button::Alternate, "Mais opções")];
    dicas(p, &d[(n == 0) as usize..]);
}

/// A conversa é de muita gente: um grupo ou um canal.
fn em_grupo(q: &Pessoa) -> bool { q.xuid.starts_with("c:") || q.presenca.starts_with("Grupo") }

/* ------------------------------------------------------------------ */
/* O perfil de uma pessoa                                             */
/* ------------------------------------------------------------------ */

/// As opções abertas são as de uma pessoa do Xbox: a página dela tem as duas abas.
fn tem_pessoal(ui: &UiState) -> bool { !ui.social.no_chat && ui.social.aba < ABA_DISCORD && ui.social.selecionada().is_some_and(|p| redes::do_xbox(&p.xuid)) }

/// As opções de quem (ou do que) está em foco: no Xbox, o perfil da pessoa.
fn opcoes(p: &mut Pano, m: &Menu) {
    let ui = p.ui();
    let so = &ui.social;
    let pessoa = so.selecionada();
    let xbox = tem_pessoal(ui);
    moldura(p, if xbox { "Perfil" } else { "Opções" });
    if xbox { duas_abas(p, ["Perfil do jogador", "Perfil pessoal"], ui.x360.pag.pessoal as usize, |ui, k| ui.x360.pag.pessoal = k == 1); } else {
        diz(p, TEXTO, X + 28.0, Y + 22.0, &m.titulo, W - 60.0, ESCURO);
    }
    let ficha = pessoa.and_then(|q| ui.x360.pag.ficha.as_ref().filter(|f| f.xuid == q.xuid));
    if let Some(q) = pessoa.filter(|_| xbox && ui.x360.pag.pessoal) {
        let (local, bio) = ficha.map(|f| (f.local.as_str(), f.bio.as_str())).unwrap_or_default();
        let mut y = 150.0;
        for (nome, valor) in [("Nome", q.gamertag.as_str()), ("Status", &q.presenca), ("Local", local), ("Biografia", bio), ("Última mensagem", &q.ultima)] {
            p.solto(TEXTO, 235.0, y + 24.0, nome, CINZA);
            let v = p.quebra(TEXTO, if valor.trim().is_empty() { "Não informado" } else { valor }, 520.0, 3);
            for (n, l) in v.iter().enumerate() { p.solto(TEXTO, 480.0, y + 24.0 + 32.0 * n as f32, l, ESCURO); }
            y += 48.0 + 32.0 * v.len().saturating_sub(1) as f32;
            p.ret(X, y - 1.0, W, 1.0, 0.0, FIO);
        }
        dicas(p, &[(Button::Back, "Voltar")]);
        return;
    }
    acoes(p, &m.itens.iter().map(|i| i.rotulo.as_str()).collect::<Vec<_>>(), m.sel, |ui, i| if let Some(m) = ui.social.menu.as_mut() { (m.sel, m.armado) = (i, false); });
    let (nome, slot) = pessoa.map_or((m.titulo.as_str(), -1), |q| (q.gamertag.as_str(), so.fotos.get(so.sel).copied().unwrap_or(-1)));
    cartao(p, nome, slot, if pessoa.is_some_and(em_grupo) { pano360::PESSOAS } else { pano360::PESSOA }, |p| {
        if !xbox { return; }
        p.solto((Normal, 22.0), 754.0, 204.0, "Rep", NO_CARTAO);
        for n in 0..5 { p.desenho(pano360::ESTRELA, 912.0 + 23.5 * n as f32, 202.0, 28.0, if ficha.is_some_and(|f| n < f.estrelas) { argb(0xfff7941d) } else { argb(0xffb4b8bb) }); }
        dado(p, 232.0, "Gamerscore", &ficha.map_or("—".into(), |f| milhar(f.gamerscore)), true);
        dado(p, 260.0, "Conta", ficha.map_or("—", |f| if f.conta.is_empty() { "—" } else { &f.conta }), false);
    });
    let mut y = 296.0;
    if m.armado {
        p.paragrafo((Normal, 21.0), 664.0, y, "Isto não tem volta. Aperte A de novo para confirmar.", 372.0, 29.0, 3, argb(0xfffff0b8));
    } else if let Some(f) = ficha {
        if !f.local.is_empty() { diz(p, FORTE, 664.0, y + 18.0, &f.local, 372.0, BRANCO); y += 38.0; }
        p.paragrafo((Normal, 21.0), 664.0, y, &f.bio, 372.0, 29.0, 5, BRANCO);
    }
    if xbox { for n in 0..4 { p.desenho(pano360::TROFEU, 691.0 + 68.0 * n as f32, 541.0, 46.0, argb(0xffb5b8bc)); } }
    if let Some(q) = pessoa { diz(p, FORTE, 664.0, 586.0, &q.presenca, 372.0, BRANCO); }
    dicas(p, &[(Button::Accept, "Selecionar"), (Button::Back, "Voltar")]);
}

/// A lista de ações da esquerda, com linhas baixas como as do guia.
fn acoes(p: &mut Pano, nomes: &[&str], sel: usize, ir: fn(&mut UiState, usize)) {
    const L: f32 = 429.0;
    p.ret(X, 149.0, L, 1.0, 0.0, FIO);
    rolar(p, 150.0, 42.0, 10, nomes.len(), |p, k, y| {
        let foco = k == sel;
        linha(p, X, y, L, 42.0, foco);
        diz(p, TEXTO, 234.0, y + 21.0, nomes[k], L - 42.0, if foco { BRANCO } else { ESCURO });
        alvo(p, X, y, L, 42.0, foco, ir, k);
    });
    setas(p, 584.0, 606.0, 590.0, nomes.len(), 10);
}

const NO_CARTAO: Color = argb(0xff33383c);

/// Um dado do cartão: o nome à esquerda e o valor à direita, com o disco do G ou sem.
fn dado(p: &mut Pano, cy: f32, nome: &str, valor: &str, g: bool) {
    let l = p.solto((Normal, 22.0), 754.0, cy, nome, NO_CARTAO);
    let v = p.corta_solto((Normal, 22.0), valor, 1014.0 - 754.0 - l - 10.0);
    p.solto_na_direita((Normal, 22.0), 1014.0, cy, &v, NO_CARTAO);
    if g { p.desenho(pano360::G, 1034.0, cy, 25.0, NO_CARTAO); }
}

/// O cartão da direita: o nome, a foto com os números e o corpo cinza.
fn cartao(p: &mut Pano, nome: &str, slot: i32, falta: char, dados: impl FnOnce(&mut Pano)) {
    p.ret(650.0, 150.0, 406.0, 36.0, 0.0, argb(0xffb3b5b6));
    diz(p, FORTE, 664.0, 169.0, nome, 380.0, BRANCO);
    p.ret(650.0, 186.0, 406.0, 92.0, 0.0, BRANCO);
    retrato(p, slot, 650.0, 186.0, 92.0, falta);
    dados(p);
    p.desce(650.0, 278.0, 406.0, 326.0, argb(0xffa5a9ae), argb(0xff777a81));
}

/* ------------------------------------------------------------------ */
/* A conversa                                                         */
/* ------------------------------------------------------------------ */

const FALA: Letra = (Normal, 21.0);
const FALA_LH: f32 = 28.0;
const QUADRO: f32 = 150.0;
const FALA_MAX: f32 = 540.0;
const HORA: Letra = (Normal, 15.5);
const CITA: Letra = (Normal, 17.0);
const AUTOR: Letra = (Meia, 17.0);

/// Uma mensagem já medida. `quadro`: a foto ou o vídeo; `solta`: a figurinha.
struct Fala<'a> { m: &'a Mensagem, linhas: Vec<String>, arte: Option<i32>, quadro: bool, solta: bool, autor: bool, pe: String, w: f32, h: f32 }

fn medir<'a>(p: &Pano, m: &'a Mensagem, grupo: bool) -> Fala<'a> {
    let arte = p.ui().social.imagens.get(&m.imagem).copied().filter(|f| !m.imagem.is_empty() && *f >= 0);
    let quadro = m.video || (m.foto && arte.is_some());
    let solta = !quadro && arte.is_some();
    let texto = if quadro { m.legenda.as_str() } else if solta { "" } else { m.texto.as_str() };
    // Só emoji, que a letra não tem, não vira um balão vazio.
    let f = p.t.atlas.font(p.t.fonts.sub);
    let texto = if !quadro && !solta && !texto.chars().any(|c| !c.is_whitespace() && f.has(c)) { "(emoji ou figurinha)" } else { texto };
    let linhas = if texto.trim().is_empty() { Vec::new() } else { p.quebra(FALA, texto, if quadro { 260.0 } else { FALA_MAX - 28.0 }, 40) };
    let autor = grupo && !m.minha && !m.autor.is_empty();
    let pe = format!("{}{}", match m.estado { 3 => "Lida  ", 2 => "Entregue  ", 1 => "Enviada  ", _ => "" }, m.hora);
    let cita = !m.cita_texto.is_empty();
    let mut w = linhas.iter().map(|l| p.mede(FALA, l)).fold(p.mede(HORA, &pe), f32::max);
    if autor { w = w.max(p.mede(AUTOR, &m.autor)); }
    if cita { w = w.max(p.mede(CITA, m.cita_texto.lines().next().unwrap_or("")).max(p.mede(AUTOR, &m.cita_autor)) + 20.0); }
    if quadro || solta { w = w.max(QUADRO); }
    let h = 36.0 + FALA_LH * linhas.len() as f32 + if autor { 22.0 } else { 0.0 } + if cita { 52.0 } else { 0.0 } + if quadro || solta { QUADRO + 6.0 } else { 0.0 };
    Fala { m, linhas, arte, quadro, solta, autor, pe, w: w.min(FALA_MAX - 28.0) + 28.0, h }
}

fn uma_fala(p: &mut Pano, f: &Fala, x: f32, y: f32, foco: bool) {
    let m = f.m;
    let acesa = foco || m.minha;
    let (cor, fraca) = if acesa { (BRANCO, argb(0xffd8dfe4)) } else { (ESCURO, CINZA) };
    if acesa { p.ret(x, y, f.w, f.h, 0.0, if foco { VERDE } else { FECHADA }); } else { p.borda(x, y, f.w, f.h, 0.0, BRANCO, FIO, 1.0); }
    let (tx, cabe) = (x + 14.0, f.w - 28.0);
    let mut cy = y + 8.0;
    if f.autor { p.diz_ate(AUTOR, tx, cy + 11.0, &m.autor, cabe, if foco { BRANCO } else { argb(0xff0a7d0a) }); cy += 22.0; }
    if !m.cita_texto.is_empty() {
        p.ret(tx, cy, cabe, 46.0, 0.0, alpha(if acesa { BRANCO } else { FECHADA }, 0.16));
        p.ret(tx, cy, 3.0, 46.0, 0.0, alpha(cor, 0.6));
        p.diz_ate(AUTOR, tx + 11.0, cy + 13.0, &m.cita_autor, cabe - 16.0, cor);
        p.diz_ate(CITA, tx + 11.0, cy + 33.0, m.cita_texto.lines().next().unwrap_or(""), cabe - 16.0, fraca);
        cy += 52.0;
    }
    if f.quadro || f.solta {
        match f.arte { Some(a) => retrato(p, a, tx, cy, QUADRO, pano360::BALAO), None => p.ret(tx, cy, QUADRO, QUADRO, 0.0, argb(0xff2a3239)) }
        if m.video {
            p.ret(tx + QUADRO * 0.5 - 24.0, cy + QUADRO * 0.5 - 24.0, 48.0, 48.0, 24.0, argb(0xd01d2225));
            p.glifo(icon::PLAY, tx + QUADRO * 0.5 + 1.0, cy + QUADRO * 0.5, 20.0, BRANCO);
        }
        cy += QUADRO + 6.0;
    }
    for l in &f.linhas { p.diz(FALA, tx, cy + FALA_LH * 0.5, l, cor); cy += FALA_LH; }
    p.na_direita(HORA, x + f.w - 14.0, y + f.h - 14.0, &f.pe, fraca);
}

fn conversa(p: &mut Pano) {
    let ui = p.ui();
    let so = &ui.social;
    let Some(q) = so.selecionada() else { return };
    moldura(p, if so.aba >= ABA_DISCORD { xbox_social::convida(so.aba).nome } else { "Mensagens" });

    /* ---------------- com quem ---------------- */
    p.desce(X, Y, W, LINHA, argb(0xffa0a4ae), argb(0xff6f757e));
    retrato(p, so.fotos.get(so.sel).copied().unwrap_or(-1), 216.0, Y + 4.5, 60.0, if em_grupo(q) { pano360::PESSOAS } else { pano360::PESSOA });
    diz(p, FORTE, 285.0, Y + 22.0, &q.gamertag, 740.0, BRANCO);
    let zap = &so.whatsapp;
    let presenca = if so.aba == ABA_WHATSAPP && zap.conversa_com == q.xuid && !zap.presenca.is_empty() { &zap.presenca } else { &q.presenca };
    diz(p, (Normal, 21.0), 285.0, Y + 50.0, presenca, 740.0, argb(0xffe3e6ea));

    /* ---------------- a caixa de escrever ---------------- */
    let (com, mensagens, carregando, enviando) = so.conversa();
    let na_caixa = !so.selecionando;
    let mut base = Y + H - 48.0;
    if na_caixa { p.ret(X, base, W, 48.0, 0.0, VERDE); } else { p.ret(X, base, W, 1.0, 0.0, FIO); }
    let cor = if na_caixa { BRANCO } else { ESCURO };
    let (cy, max) = (base + 24.0, 780.0);
    if enviando { p.solto(TEXTO, 235.0, cy, "Enviando…", cor); } else if ui.keyboard.as_ref().is_some_and(|k| k.target == layout::Typing::Chat) {
        // O fim do texto fica à vista, com o cursor depois da última letra.
        let mut t: &str = &so.rascunho;
        while p.mede(TEXTO, t) > max { t = &t[t.chars().next().map_or(0, char::len_utf8)..]; }
        let l = p.diz(TEXTO, 235.0, cy, t, cor);
        p.ret(237.0 + l, cy - 13.0, 2.5, 26.0, 0.0, cor);
    } else if so.rascunho.is_empty() { p.solto(TEXTO, 235.0, cy, "Escrever uma mensagem", cor); } else { p.diz_ate(TEXTO, 235.0, cy, &so.rascunho, max, cor); }
    p.alvo_foco(X, base, W, 48.0, na_caixa, |ui, _| (ui.social.selecionando, ui.social.rolagem) = (false, 0), 0);
    if let Some((_, autor, citado)) = &so.respondendo {
        base -= 52.0;
        p.ret(X, base, W, 52.0, 0.0, argb(0xffc3ccd0));
        p.diz_ate(AUTOR, 235.0, base + 15.0, &format!("Respondendo a {autor}"), max, argb(0xff0a7d0a));
        p.diz_ate(CITA, 235.0, base + 37.0, citado.lines().next().unwrap_or(""), max, CINZA);
    }

    /* ---------------- as mensagens ---------------- */
    let topo = Y + LINHA;
    if com != q.xuid || (carregando && mensagens.is_empty()) { recado(p, base - 60.0, "Carregando a conversa…"); } else if mensagens.is_empty() { recado(p, base - 60.0, "Nenhuma mensagem ainda. Diga oi!"); } else {
        let (a, b) = (p.y(topo), p.y(base));
        p.t.list.set_clip_band(a, b);
        p.t.list.recorte(true);
        // Quantas das mais novas já saíram por baixo, com a fração da que está saindo.
        let mut resto = ui.motion.chat.get(if so.selecionando { so.rolagem.saturating_sub(1) as f32 } else { 0.0 }).max(0.0);
        let mut y = base - 12.0;
        for (k, m) in mensagens.iter().rev().enumerate() {
            if y < topo { break; }
            let f = medir(p, m, em_grupo(q));
            y += resto.min(1.0) * (f.h + 10.0) - f.h;
            resto -= resto.min(1.0);
            if y < base { uma_fala(p, &f, if m.minha { X + W - 20.0 - f.w } else { X + 20.0 }, y, so.selecionando && k == so.rolagem); }
            y -= 10.0;
        }
        p.t.list.recorte(false);
    }

    let zap = so.aba == ABA_WHATSAPP;
    let faz = match so.mensagem_em_foco() {
        Some(m) if zap && !m.arquivo.is_empty() => if m.video { "Ver o vídeo" } else { "Abrir a foto" },
        Some(m) if zap && !m.id.is_empty() => "Responder",
        _ => "Escrever",
    };
    dicas(p, &[(Button::Accept, faz), (Button::Back, if so.selecionando || so.respondendo.is_some() { "Soltar" } else { "Voltar" }), (Button::Alternate, "Mais opções")]);
}

/* ------------------------------------------------------------------ */
/* As conquistas                                                      */
/* ------------------------------------------------------------------ */

/// O perfil e as conquistas, do Xbox inteiro ou do jogo aberto.
pub fn perfil(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        atras(p, lib, w, h);
        entra(p, |p| match qual(ui) {
            Some(Qual::Grade) => grade(p),
            Some(Qual::Eu) => eu(p),
            _ => jogos(p),
        });
    });
}

/// O estado do download do perfil, em uma linha.
fn baixando(ui: &UiState) -> String {
    let t = &ui.perfil;
    match t.pct {
        Some(n) if t.etapa.is_empty() => format!("Baixando o seu perfil: {n}%"),
        Some(n) => format!("Baixando o seu perfil: {n}% · {}", t.etapa),
        None => t.etapa.clone(),
    }
}

fn jogos(p: &mut Pano) {
    const PASSO: f32 = 69.6;
    let ui = p.ui();
    let t = &ui.perfil;
    let aba = t.aba.min(ABA_RECENTES);
    moldura(p, match aba { ABA_RECENTES => "Atividade", 1 => "RetroAchievements", _ => "Conquistas" });
    let n = if aba == ABA_RECENTES { t.recentes.len() } else { t.jogos().len() };
    let sel = t.sel[aba].min(n.saturating_sub(1));
    let estado = baixando(ui);
    let de = p.marca();
    if n == 0 {
        recado(p, Y + 26.0, match aba {
            ABA_RECENTES => "Nenhuma conquista ainda. As que o Tungsten desbloquear aparecem aqui, a mais nova primeiro.",
            _ if !estado.is_empty() => &estado,
            _ if ui.gamertag.is_none() => "Entre com a sua conta do Xbox para ver as conquistas.",
            _ => "Nenhum jogo com conquistas ainda.",
        });
    }
    rolar(p, Y, PASSO, 7, n, |p, k, y| {
        let foco = k == sel;
        linha(p, X, y, W, PASSO, foco);
        let (cor, fraca) = if foco { (BRANCO, BRANCO) } else { (ESCURO, DO_PE) };
        let (arte, nome, embaixo, valor) = if aba == ABA_RECENTES {
            let r = &t.recentes[k];
            (t.slot(&r.icone), r.titulo.as_str(), format!("{} · {}", r.jogo, perfil_screen::quando_br(r.quando)), if r.gamerscore > 0 { milhar(r.gamerscore as u64) } else { String::new() })
        } else {
            let j = &t.jogos()[k];
            let console = if j.plataforma.is_empty() { String::new() } else { format!(" · {}", j.plataforma) };
            (t.slot(&j.imagem), j.nome.as_str(), format!("{} de {} conquistas{console}", j.obtidas, j.total), if aba == 1 { format!("{} pts", milhar(j.gs as u64)) } else { milhar(j.gs as u64) })
        };
        retrato(p, arte, X + 10.0, y + 4.5, 60.0, pano360::CONTROLE);
        let mut fim = 1050.0;
        if !valor.is_empty() {
            if aba != 1 { p.desenho(pano360::G, 1040.0, y + 39.0, 25.0, cor); fim = 1020.0; }
            fim -= p.solto_na_direita(TEXTO, fim, y + 40.0, &valor, cor) + 20.0;
        }
        diz(p, TEXTO, 284.0, y + 22.0, nome, fim - 284.0, cor);
        diz(p, (Normal, 22.5), 284.0, y + 50.0, &embaixo, fim - 284.0, fraca);
        alvo(p, X, y, W, PASSO, foco, |ui, i| { let a = ui.perfil.aba.min(ABA_RECENTES); ui.perfil.sel[a] = i; }, k);
    });
    chega(p, de);
    if n > 0 {
        diz(p, (Normal, 20.0), 234.0, 597.0, &estado, 560.0, DO_PE);
        p.solto_na_direita((Normal, 20.0), 987.0, 597.0, &format!("{} de {n}", sel + 1), DO_PE);
    }
    setas(p, 1010.0, 1035.0, 597.0, n, 7);
    let mut d = Vec::new();
    if n > 0 && aba != ABA_RECENTES { d.push((Button::Accept, "Selecionar")); }
    d.push((Button::Back, "Voltar"));
    if aba != ABA_RECENTES { d.push((Button::Alternate, "Atualizar")); }
    d.push((Button::Search, match outra_lista(ui, 1) { ABA_RECENTES => "Atividade recente", 1 => "RetroAchievements", _ => "Conquistas do Xbox" }));
    dicas(p, &d);
}

fn eu(p: &mut Pano) {
    let ui = p.ui();
    let t = &ui.perfil;
    let d = t.dados.as_deref();
    moldura(p, "Perfil");
    p.solto(TEXTO, X + 28.0, Y + 22.0, "Perfil do jogador", ESCURO);
    acoes(p, &do_meu(ui).iter().map(|i| i.1).collect::<Vec<_>>(), ui.x360.pag.meu_sel, |ui, i| ui.x360.pag.meu_sel = i);
    cartao(p, ui.gamertag.as_deref().or(d.map(|d| d.gamertag.as_str())).unwrap_or("Sem conta"), ui.avatar, pano360::PESSOA, |p| {
        dado(p, 204.0, "Jogos", &d.map_or("—".into(), |d| milhar(d.jogos.len() as u64)), false);
        dado(p, 232.0, "Gamerscore", &match ui.gamerscore.parse() { Ok(n) => milhar(n), _ if ui.gamerscore.is_empty() => "—".into(), _ => ui.gamerscore.clone() }, true);
        dado(p, 260.0, "Conquistas", &d.map_or("—".into(), |d| milhar(d.conquistas_obtidas() as u64)), false);
    });
    if let Some(d) = d.filter(|d| !d.jogos.is_empty()) {
        p.solto(FORTE, 664.0, 312.0, "Últimos jogos", BRANCO);
        for (k, j) in d.jogos.iter().take(10).enumerate() { retrato(p, t.slot(&j.imagem), 664.0 + 76.0 * (k % 5) as f32, 338.0 + 76.0 * (k / 5) as f32, 64.0, pano360::CONTROLE); }
        let feitos = d.completos();
        if feitos > 0 { p.solto((Normal, 21.0), 664.0, 516.0, &format!("{feitos} {} 100%", if feitos == 1 { "jogo com" } else { "jogos com" }), BRANCO); }
    }
    let mut pe = baixando(ui);
    if pe.is_empty() { if let Some(d) = d.filter(|d| !d.baixado_em.is_empty()) { pe = format!("Atualizado em {}", d.baixado_em); } }
    // As letras aqui são espaçadas: a quebra mede sem o espaço, e por isso conta com menos largura.
    let linhas = p.quebra((Meia, 20.0), &pe, 320.0, 2);
    for (i, li) in linhas.iter().enumerate() { diz(p, (Meia, 20.0), 664.0, 586.0 - 26.0 * (linhas.len() - 1 - i) as f32, li, 376.0, BRANCO); }
    dicas(p, &[(Button::Accept, "Selecionar"), (Button::Back, "Voltar"), (Button::Alternate, "Atualizar")]);
}

/// Uma conquista na grade, venha ela do perfil ou do jogo aberto.
struct Conquista<'a> { nome: &'a str, descricao: &'a str, obtida: bool, secreta: bool, data: &'a str, gs: u32, icone: i32 }

fn grade(p: &mut Pano) {
    const PASSO: f32 = 99.0;
    let ui = p.ui();
    let t = &ui.perfil;
    let do_perfil = ui.screen == Screen::Perfil;
    let (nome, sel, retro): (&str, usize, bool);
    let v: Vec<Conquista> = if let Some(j) = t.jogo_aberto().filter(|_| do_perfil) {
        (nome, sel, retro) = (&j.nome, t.sel_conquista, t.aba == 1);
        j.conquistas.iter().map(|c| Conquista { nome: &c.nome, descricao: &c.descricao, obtida: c.obtida, secreta: c.secreta, data: &c.data, gs: c.gs, icone: t.slot(&c.icone) }).collect()
    } else {
        (nome, sel, retro) = (&ui.running_name, ui.x360.pag.do_jogo, false);
        ui.achievements.iter().map(|c| Conquista { nome: &c.name, descricao: &c.description, obtida: c.unlocked, secreta: c.secret, data: &c.unlocked_on, gs: c.gamerscore, icone: c.icon }).collect()
    };
    moldura(p, "Conquistas");
    p.desce(X, Y, W, 160.0, argb(0xffa0a4b0), argb(0xff5e656d));
    let n = v.len();
    let foco = v.get(sel);

    /* ---------------- o alto: o jogo e a conquista em foco ---------------- */
    let mut fim = 1048.0;
    if let Some(c) = foco.filter(|c| c.gs > 0) {
        let texto = if retro { format!("{} pts", c.gs) } else { c.gs.to_string() };
        if !retro { p.desenho(pano360::G, 1037.0, 124.0, 26.0, BRANCO); fim = 1016.0; }
        fim -= p.solto_na_direita(TEXTO, fim, 125.0, &texto, BRANCO) + 20.0;
    }
    diz(p, FORTE, 227.0, 125.0, nome, fim - 227.0, BRANCO);
    if let Some(c) = foco {
        let suave = argb(0xffdadde2);
        let escondida = c.secreta && !c.obtida;
        let data = if c.obtida { data_br(c.data) } else { String::new() };
        let dw = p.solto_na_direita(TEXTO, 1048.0, 160.0, &data, suave).max(0.0);
        diz(p, TEXTO, 227.0, 160.0, if escondida { "Conquista secreta" } else { c.nome }, 1048.0 - 227.0 - dw - 24.0, suave);
        // `quebra` não conta o espaço a mais entre as letras: a largura já vem com o desconto.
        for (k, l) in p.quebra(TEXTO, if escondida { "Continue jogando para descobrir o que ela pede." } else { c.descricao }, 745.0, 2).iter().enumerate() { p.solto(TEXTO, 227.0, 194.0 + 32.0 * k as f32, l, suave); }
    }

    /* ---------------- a grade ---------------- */
    if n == 0 {
        recado(p, 275.0, match () {
            _ if do_perfil => "Baixando as conquistas deste jogo…",
            _ if ui.conquistas_lendo => "Lendo as conquistas…",
            _ if ui.conquistas_aviso.is_empty() => "Este jogo não tem conquistas conhecidas.",
            _ => &ui.conquistas_aviso,
        });
    }
    rolar(p, 269.0, PASSO, FILEIRAS, n.div_ceil(COLUNAS), |p, fileira, y| {
        for k in fileira * COLUNAS..((fileira + 1) * COLUNAS).min(n) {
            let c = &v[k];
            let x = 248.0 + PASSO * (k % COLUNAS) as f32;
            if k == sel { p.ret(x, y, PASSO, PASSO, 0.0, VERDE); }
            let (ix, iy) = (x + 17.5, y + 17.5);
            if c.obtida { retrato(p, c.icone, ix, iy, 64.0, pano360::TROFEU); } else {
                // A que falta: o cadeado no lugar da arte.
                p.desce(ix, iy, 64.0, 64.0, argb(0xffc6ccd0), argb(0xffaeb6bb));
                p.glifo('\u{e72e}', ix + 32.0, iy + 32.0, 30.0, argb(0xfff3f6f7));
            }
            alvo(p, x, y, PASSO, PASSO, k == sel, |ui, i| if ui.screen == Screen::Perfil { ui.perfil.sel_conquista = i } else { ui.x360.pag.do_jogo = i }, k);
        }
    });
    if n > 0 {
        let pe = format!("{} de {n} desbloqueadas", v.iter().filter(|c| c.obtida).count());
        p.solto((Normal, 21.0), 247.0, 588.0, &pe, DO_PE);
    }
    setas(p, 982.0, 1006.0, 588.0, n.div_ceil(COLUNAS), FILEIRAS);
    dicas(p, if do_perfil { &[(Button::Back, "Voltar"), (Button::Alternate, "Atualizar")] } else { &[(Button::Back, "Voltar")] });
}

/// Só nas capturas: o que o Xbox diria da primeira pessoa da lista, inventado.
pub fn ficha_de_exemplo(ui: &mut UiState) {
    let xuid = ui.social.retrato.amigos.first().map(|p| p.xuid.clone()).unwrap_or_default();
    ui.x360.pag.ficha = Some(Arc::new(Ficha { xuid, gamerscore: 48_215, estrelas: 4, conta: "Gold".into(), local: "Brasil".into(), bio: "Correndo atrás do último troféu.".into() }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{perfil::{Conquista as C, Jogo, Perfil}, xbox_social::Convite, Pending};

    fn com_amigos() -> UiState {
        let mut ui = UiState { tema: Tema::Xbox360, screen: Screen::Social, ..Default::default() };
        let p = |n: &str, online: bool, ultima: &str, nova: bool| Pessoa { xuid: n.into(), gamertag: n.into(), online, ultima: ultima.into(), nao_lida: nova, ..Default::default() };
        ui.social.retrato.amigos = vec![p("Zeca", false, "", false), p("Ana", true, "oi", false), p("Bia", false, "e aí", true)];
        ui.social.retrato.pedidos = vec![p("Novo", false, "", false)];
        ui.social.retrato.convites = vec![Convite { de: "Ana".into(), party: true, handle: "h".into(), ..Default::default() }];
        ui
    }
    fn a() -> Pending { Pending { accept: true, ..Default::default() } }
    fn baixo(n: u32) -> Pending { Pending { down: n, ..Default::default() } }

    #[test]
    fn a_comunidade_anda_pelas_quatro_abas_e_para_nas_pontas() {
        let mut ui = com_amigos();
        comunidade(&mut ui, AMIGOS);
        assert_eq!(ui.social.selecionada().unwrap().gamertag, "Ana", "os online vêm antes");
        let (rb, lb) = (Pending { tab_next: true, ..Default::default() }, Pending { tab_prev: true, ..Default::default() });
        for (com, aba) in [(MENSAGENS, 0), (JOGADORES, 2), (JOGADORES, 2)] {
            assert_eq!(passo_social(&mut ui, &rb), Quer::Nada);
            assert_eq!((ui.x360.pag.com, ui.social.aba), (com, aba));
        }
        for com in [MENSAGENS, AMIGOS, GRUPO, GRUPO] {
            passo_social(&mut ui, &lb);
            assert_eq!((ui.x360.pag.com, ui.social.aba), (com, 0));
        }
        assert_eq!(passo_social(&mut ui, &Pending { back: true, ..Default::default() }), Quer::Sair);
    }

    #[test]
    fn o_a_abre_a_linha_em_foco() {
        let mut ui = com_amigos();
        comunidade(&mut ui, AMIGOS);
        assert_eq!(passo_social(&mut ui, &a()), Quer::Perfil);
        assert_eq!(passo_social(&mut ui, &Pending { favorite: true, ..Default::default() }), Quer::Faz(Acao::PartyCriar));
        // Y troca a ordem sem tirar o foco da pessoa.
        passo_social(&mut ui, &Pending { toggle_search: true, ..Default::default() });
        assert_eq!(ui.social.selecionada().unwrap().gamertag, "Ana");
        passo_social(&mut ui, &baixo(9));
        assert_eq!(ui.social.selecionada().unwrap().gamertag, "Zeca", "em ordem alfabética o Zeca é o último");

        comunidade(&mut ui, MENSAGENS);
        assert_eq!(linhas(&ui), [Linha::Pedido(0), Linha::Convite(0), Linha::Pessoa(2), Linha::Pessoa(1)], "o pedido, o convite, a não lida e a lida");
        passo_social(&mut ui, &baixo(2));
        assert_eq!(passo_social(&mut ui, &a()), Quer::Abrir(String::new()));
        assert_eq!(ui.social.selecionada().unwrap().gamertag, "Bia");
        passo_social(&mut ui, &Pending { up: 1, ..Default::default() });
        assert_eq!(passo_social(&mut ui, &a()), Quer::Perfil);
        assert_eq!((ui.social.aba, ui.social.sel), (1, 1), "o convite vem depois dos pedidos");
        assert!(ui.social.selecionada().is_none());
        // Fechado o convite, volta para as mensagens, na mesma linha.
        passo_social(&mut ui, &Pending::default());
        assert_eq!((ui.social.aba, ui.x360.pag.com, posicao(&ui, &linhas(&ui))), (0, MENSAGENS, 1));
    }

    #[test]
    fn sem_ninguem_nada_quebra() {
        let mut ui = UiState { tema: Tema::Xbox360, screen: Screen::Social, ..Default::default() };
        for com in 0..4 {
            comunidade(&mut ui, com);
            for p in [baixo(3), Pending { filter_next: true, pagina_baixo: 9, ..Default::default() }, a(), Pending { favorite: true, ..Default::default() }, Pending { toggle_search: true, ..Default::default() }] {
                passo_social(&mut ui, &p);
            }
            animar(&mut ui, 0.01);
        }
        assert_eq!(ui.social.pedido_da_party, Some(Acao::PartyCriar));
        ui.screen = Screen::Perfil;
        for meu in [true, false] {
            abrir_perfil(&mut ui, meu);
            passo_do_perfil(&mut ui, &baixo(3));
            animar(&mut ui, 0.01);
        }
    }

    #[test]
    fn a_grade_anda_de_oito_em_oito_e_alcanca_a_ultima() {
        let anda = |sel, n, p: Pending| andar_na_grade(sel, n, &p);
        assert_eq!(anda(0, 20, baixo(1)), 8);
        assert_eq!(anda(14, 20, baixo(1)), 19, "a fileira de baixo é mais curta");
        assert_eq!(anda(17, 20, baixo(1)), 17, "já é a última fileira");
        assert_eq!(anda(19, 20, Pending { up: 5, ..Default::default() }), 3);
        assert_eq!(anda(7, 20, Pending { right: 1, ..Default::default() }), 8);
        assert_eq!(anda(0, 20, Pending { left: 1, ..Default::default() }), 0);
        assert_eq!(anda(0, 500, Pending { filter_next: true, pagina_baixo: 2, ..Default::default() }), 72, "o gatilho pula telas");
        assert_eq!(anda(5, 0, baixo(1)), 0);
    }

    #[test]
    fn do_perfil_para_as_conquistas_e_de_volta() {
        let mut ui = UiState { tema: Tema::Xbox360, screen: Screen::Perfil, ..Default::default() };
        let jogo = |n: usize| Jogo { title_id: n as u64, nome: format!("Jogo {n}"), conquistas: vec![C::default(); 30], ..Default::default() };
        ui.perfil.dados = Some(Arc::new(Perfil { jogos: (0..40).map(jogo).collect(), ..Default::default() }));
        abrir_perfil(&mut ui, true);
        assert_eq!(qual(&ui), Some(Qual::Eu));
        passo_do_perfil(&mut ui, &a());
        assert_eq!(qual(&ui), Some(Qual::Jogos));
        animar(&mut ui, 0.01);
        passo_do_perfil(&mut ui, &Pending { filter_next: true, ..Default::default() });
        assert_eq!(ui.perfil.sel[0], 7);
        animar(&mut ui, 0.01);
        assert_eq!(ui.x360.pag.topo.alvo(), 1.0, "a lista rola só o que falta");
        passo_do_perfil(&mut ui, &a());
        assert_eq!((qual(&ui), ui.perfil.jogo), (Some(Qual::Grade), Some(7)));
        passo_do_perfil(&mut ui, &baixo(2));
        assert_eq!(ui.perfil.sel_conquista, 16);
        let b = Pending { back: true, ..Default::default() };
        for q in [Qual::Jogos, Qual::Eu] {
            assert_eq!(passo_do_perfil(&mut ui, &b), Pedido::Nada);
            assert_eq!(qual(&ui), Some(q));
        }
        assert_eq!(passo_do_perfil(&mut ui, &b), Pedido::Sair);
        // Sem jogos do RetroAchievements, o Y vai direto para a atividade.
        abrir_perfil(&mut ui, false);
        passo_do_perfil(&mut ui, &Pending { toggle_search: true, ..Default::default() });
        assert_eq!(ui.perfil.aba, ABA_RECENTES);
    }
}
