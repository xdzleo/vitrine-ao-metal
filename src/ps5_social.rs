//! A Game Base do tema PS5ish: os amigos, os pedidos, a busca, o Discord e o WhatsApp na página
//! do console, e a conversa no cartão dele. As medidas são as da tela do console em 1920×1080.
//!
//! O estado é o de `xbox_social::Tela`, o mesmo dos outros temas. Aqui ficam o desenho e o
//! caminho do foco, que é o do console: as abas no alto, o botão redondo à esquerda da lista,
//! e na conversa a caixa de escrever, o "+" e a fileira de ícones.
//!
//! Do console não há aqui o que o Xbox, o Discord e o WhatsApp não dão por este PC (a reação
//! numa mensagem, a tela compartilhada) nem os emojis, que a letra do Tungsten não tem.

use crate::{
    discord::{self, Estado as Conexao},
    layout::{Fonts, QuadList, Typing, UiState},
    party_xbox,
    ps5_console::{moldura, polegar},
    ps5_icones as ic,
    ps5_teclado as teclado,
    ps5_telas::vazio,
    ps5_trofeus::dicas,
    ps5ish::{self, argb, mistura, perto, regua, seno, trecho, Tela, AMARELO, AZUL, BRANCO, ESCURO, F18, F21, F24, F26, F30, F38, F46, N18, N20, N29, PRETO, ROLAR, TEXTO, VERDE},
    social_screen::quebrar,
    text::Atlas,
    theme::{alpha, Color},
    whatsapp,
    xbox_social::{self, Acao, ItemMenu, Mensagem, Menu, Pessoa, ABA_DISCORD, ABA_WHATSAPP},
    Pending,
};

/* O cartão da conversa. */
pub const CARTAO_X: f32 = 84.0;
pub const CARTAO_Y: f32 = 80.0;
const CARTAO_W: f32 = 783.0;
const CARTAO_H: f32 = 810.0;

const ABAS: [&str; xbox_social::ABAS.len()] = ["Amigos", "Pedidos", "Buscar jogadores", "Discord", "WhatsApp"];
const ABA_PEDIDOS: usize = 1;
const ABA_BUSCA: usize = 2;

/* A lista: as linhas de 151 a cada 175,5, e o nome da seção entre elas. */
const LISTA_X: f32 = 172.0;
const LISTA_W: f32 = 1576.0;
const LISTA_Y: f32 = 356.0;
const LINHA: f32 = 151.0;
const PASSO: f32 = 175.5;
const QUEBRA: f32 = 122.5;
/* Os pedidos, em três colunas separadas por linhas finas. */
const PEDIDO: f32 = 132.0;
/* Os cartões da busca, quatro por fileira. */
const COLUNAS: usize = 4;
const CARTAO_PASSO: f32 = 402.0;
const BUSCA_Y: f32 = 434.0;

/// As mensagens prontas do "+".
pub const RAPIDAS: [&str; 5] = ["Oi!", "Bora jogar?", "Já volto.", "Agora não posso.", "Boa partida!"];

/// Onde o foco está no que é só deste tema.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    /// Na conversa: 0 a caixa de escrever, 1 o "+", de 2 em diante os ícones do pé.
    pub foco: usize,
    /// O botão redondo à esquerda da lista.
    pub mais: bool,
    /// Na busca: o campo, e não os cartões.
    pub campo: bool,
    /// Nos pedidos: o nome, Aceitar ou Recusar.
    pub coluna: usize,
    /// Vindo do centro de controle: a conversa abre sozinha, e o B volta para lá.
    pub direto: bool,
    pub do_guia: bool,
    /// O cartão da conversa aparecendo, de 0 a 1.
    abre: f32,
}

/// O foco na página, fora da conversa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foco { Abas, Mais, Campo, Lista, Entrar }

/// O serviço da aba ainda não está ligado: a página é a de entrar nele. Reconectando com as
/// conversas guardadas, a lista continua valendo.
fn falta_entrar(t: &xbox_social::Tela) -> bool {
    t.servico().is_some_and(|d| d.estado != Conexao::Pronto && !(d.estado == Conexao::Conectando && !d.lista.is_empty()))
}

fn foco_da_pagina(ui: &UiState) -> Foco {
    let (t, e) = (&ui.social, &ui.ps5.social);
    if t.na_trilha { return Foco::Abas; }
    if falta_entrar(t) { return Foco::Entrar; }
    if t.aba == ABA_BUSCA { return if e.campo || t.total() == 0 { Foco::Campo } else { Foco::Lista }; }
    // A lista vazia não tem onde pôr o foco.
    if e.mais || t.total() == 0 { Foco::Mais } else { Foco::Lista }
}

/// O que o foco conta para o anel e para o som.
pub(crate) fn foco(ui: &UiState) -> u64 {
    if ui.screen != crate::layout::Screen::Social { return 0; }
    let (t, e) = (&ui.social, &ui.ps5.social);
    mistura(&[t.aba as u64, t.sel as u64, t.no_chat as u64, t.na_trilha as u64, t.selecionando as u64 * (1 + t.rolagem as u64), t.menu.as_ref().map_or(0, |m| 1 + m.sel as u64),
        e.foco as u64, e.mais as u64, e.campo as u64, e.coluna as u64])
}

/// Um quadro: o cartão aparecendo. Devolve se ainda anda.
pub(crate) fn animar(ui: &mut UiState, dt: f32) -> bool {
    let aberta = ui.screen == crate::layout::Screen::Social && ui.social.no_chat;
    let e = &mut ui.ps5.social;
    if !aberta { (e.abre, e.foco, e.do_guia) = (0.0, 0, false); return false; }
    perto(&mut e.abre, 1.0, if ui.motion.reduced { 9.0 } else { dt.min(0.05) }, 0.060)
}

/* ------------------------------------------------------------------ */
/* O caminho do foco                                                   */
/* ------------------------------------------------------------------ */

/// Os ícones do pé da conversa: o desenho, o nome e o que fazem. Sem ação, abre o menu.
fn botoes(ui: &UiState) -> Vec<(char, &'static str, Option<Acao>)> {
    let t = &ui.social;
    let xuid = t.selecionada().map_or("", |p| p.xuid.as_str());
    let mut v = Vec::new();
    match t.aba {
        0 => if ui.party.fase == party_xbox::Fase::Conectada && ui.party.membros.iter().any(|m| m == xuid) {
            let calado = ui.party.mudo || ui.party.sem_mic;
            v.push((if calado { ic::MUDO } else { ic::MIC }, if calado { "Ativar o microfone" } else { "Silenciar o microfone" }, Some(Acao::PartyMudo)));
            v.push((ic::SAIR, "Sair da party", Some(Acao::PartySair)));
        } else if ui.party.ativa() {
            v.push((ic::GRUPO, "Convidar para a party", Some(Acao::PartyConvidar)));
        } else {
            v.push((ic::FONE, "Criar party com voz", Some(Acao::PartyCriar)));
        },
        ABA_WHATSAPP if !t.chamada.ativa() => v.push((ic::FONE, "Ligar", Some(Acao::Ligar))),
        ABA_DISCORD if !t.chamada.ativa() && xuid.starts_with("dm:") => v.push((ic::FONE, "Ligar", Some(Acao::Ligar))),
        _ => {}
    }
    v.push((ic::PONTOS, "Mais opções", None));
    v
}

/// O menu de ações deste tema: sem o "Escrever", que é a caixa.
fn opcoes(ui: &UiState) -> Option<Menu> {
    let mut m = crate::social_menu(ui)?;
    if ui.social.no_chat { m.itens.retain(|i| i.acao != Acao::Escrever); }
    (!m.itens.is_empty()).then_some(m)
}

fn rapidas() -> Menu {
    Menu { titulo: String::new(), itens: RAPIDAS.iter().enumerate().map(|(n, r)| ItemMenu { acao: Acao::Rapida(n), rotulo: r.to_string(), icone: ' ', perigo: false }).collect(), sel: 0, armado: false }
}

fn trocar_de_aba(ui: &mut UiState, aba: usize, icons_dirty: &mut bool) {
    if aba == ui.social.aba { return; }
    ui.social.trocar_aba(aba);
    let e = &mut ui.ps5.social;
    (e.mais, e.campo, e.coluna, e.foco) = (false, false, 0, 0);
    *icons_dirty = true;
}

/// O controle na página e na conversa. O menu, a foto aberta e os botões da chamada já
/// passaram por `social_input`.
pub(crate) fn entrada(p: &Pending, ui: &mut UiState, social: &xbox_social::Servico, discord: &discord::Servico, whatsapp: &whatsapp::Servico, party: &mut party_xbox::Party, icons_dirty: &mut bool) {
    let opcao = p.favorite || p.settings;
    let salto = crate::SOCIAL_SALTO;
    let sobe = p.up as usize + (p.filter_prev as usize + p.pagina_cima as usize) * salto;
    let desce = p.down as usize + (p.filter_next as usize + p.pagina_baixo as usize) * salto;
    let mut agir = |ui: &mut UiState, a: Acao| crate::social_acao(a, ui, social, discord, whatsapp, party, icons_dirty);

    /* ---------------- a conversa ---------------- */
    if ui.social.no_chat {
        let botoes = botoes(ui);
        let (t, e) = (&mut ui.social, &mut ui.ps5.social);
        if p.back {
            // Primeiro solta a mensagem e a resposta armada; de novo, fecha o cartão.
            if t.selecionando || t.respondendo.is_some() { t.respondendo = None; } else { t.no_chat = false; }
            (t.selecionando, t.rolagem, e.foco) = (false, 0, 0);
            if !t.no_chat && std::mem::take(&mut e.do_guia) {
                crate::social_sair(ui);
                if ui.screen == crate::layout::Screen::Console { crate::ps5_guia::voltar_a_base(ui); }
            }
            return;
        }
        let total = t.conversa().1.len();
        for _ in 0..sobe.min(200) {
            if t.selecionando { t.rolagem = (t.rolagem + 1).min(total.saturating_sub(1)); }
            else if e.foco >= 2 { e.foco = 0; }
            else if total > 0 { (t.selecionando, t.rolagem) = (true, 0); }
        }
        for _ in 0..desce.min(200) {
            if !t.selecionando { if e.foco < 2 && p.down > 0 { e.foco = 2; } break; }
            if t.rolagem == 0 { (t.selecionando, e.foco) = (false, 0); break; }
            t.rolagem -= 1;
        }
        if !t.selecionando {
            let (de, ate) = if e.foco < 2 { (0, 1) } else { (2, 1 + botoes.len()) };
            e.foco = (e.foco + p.right as usize).min(ate).saturating_sub(p.left as usize).max(de);
        }
        if opcao { ui.social.menu = opcoes(ui); return; }
        if p.accept {
            let no_zap = ui.social.aba == ABA_WHATSAPP;
            match ui.social.mensagem_em_foco() {
                Some(m) if no_zap && !m.arquivo.is_empty() => agir(ui, Acao::AbrirMidia),
                Some(m) if no_zap && !m.id.is_empty() => agir(ui, Acao::Responder),
                // Escrever solta a mensagem: o foco volta para a caixa.
                Some(_) => { (ui.social.selecionando, ui.social.rolagem) = (false, 0); agir(ui, Acao::Escrever) }
                None => match ui.ps5.social.foco {
                    0 => agir(ui, Acao::Escrever),
                    1 => ui.social.menu = Some(rapidas()),
                    n => match botoes.get(n - 2).and_then(|b| b.2.clone()) { Some(a) => agir(ui, a), None => ui.social.menu = opcoes(ui) },
                },
            }
            return;
        }
        if !p.typed.is_empty() {
            (ui.social.selecionando, ui.social.rolagem, ui.ps5.social.foco) = (false, 0, 0);
            ui.social.rascunho.push_str(&p.typed);
            ui.keyboard = Some(crate::layout::Keyboard::fisico(Typing::Chat));
        }
        return;
    }

    /* ---------------- as abas ---------------- */
    let n = ABAS.len();
    if p.tab_prev || p.tab_next {
        let nova = (ui.social.aba + if p.tab_next { 1 } else { n - 1 }) % n;
        trocar_de_aba(ui, nova, icons_dirty);
        return;
    }
    let foco = foco_da_pagina(ui);
    if p.back {
        // Dentro de um servidor, o B volta para as conversas antes de sair da tela.
        if ui.social.aba == ABA_DISCORD && ui.social.discord.no_servidor && foco != Foco::Abas {
            discord.send(discord::Comando::Item("voltar".into()));
            return;
        }
        (ui.social.na_trilha, ui.ps5.social.mais) = (false, false);
        crate::social_sair(ui);
        return;
    }
    if foco == Foco::Abas {
        let nova = (ui.social.aba + p.right as usize).min(n - 1).saturating_sub(p.left as usize);
        trocar_de_aba(ui, nova, icons_dirty);
        if p.accept || p.down > 0 { ui.social.na_trilha = false; ui.ps5.social.mais = false; }
        return;
    }
    // Buscar um gamertag: o Y nas abas do Xbox, e as letras do teclado na aba da busca.
    let do_xbox = ui.social.servico().is_none();
    if do_xbox && (p.toggle_search || (ui.social.aba == ABA_BUSCA && !p.typed.is_empty())) {
        agir(ui, Acao::BuscarAmigo);
        ui.social.busca_texto.push_str(&p.typed);
        if !p.typed.is_empty() { ui.keyboard = Some(crate::layout::Keyboard::fisico(Typing::BuscarAmigo)); }
        return;
    }
    match foco {
        Foco::Abas => {}
        Foco::Entrar => {
            if p.up > 0 { ui.social.na_trilha = true; }
            else if p.accept && ui.social.servico().is_some_and(|d| d.estado == Conexao::Desconectado) {
                if ui.social.aba == ABA_WHATSAPP { whatsapp.send(whatsapp::Comando::Entrar); } else { discord.send(discord::Comando::Entrar); }
            }
        }
        Foco::Mais => {
            if p.up > 0 { (ui.social.na_trilha, ui.ps5.social.mais) = (true, false); }
            else if p.right + p.down > 0 { ui.ps5.social.mais = false; }
            else if p.accept || opcao {
                if do_xbox { agir(ui, Acao::BuscarAmigo); } else { ui.social.menu = opcoes(ui); }
            }
        }
        Foco::Campo => {
            if p.up > 0 { ui.social.na_trilha = true; }
            else if p.down > 0 { ui.ps5.social.campo = false; }
            else if p.accept { agir(ui, Acao::BuscarAmigo); }
        }
        Foco::Lista => {
            let (t, e) = (&mut ui.social, &mut ui.ps5.social);
            let (antes, total) = (t.sel, t.total());
            t.sel = t.sel.min(total - 1);
            if t.aba == ABA_BUSCA {
                if p.up > 0 && t.sel < COLUNAS { e.campo = true; return; }
                t.sel = t.sel.saturating_sub(p.left as usize).saturating_add(p.right as usize).min(total - 1);
                for _ in 0..sobe.min(200) { if t.sel >= COLUNAS { t.sel -= COLUNAS; } }
                for _ in 0..desce.min(200) { if t.sel / COLUNAS < (total - 1) / COLUNAS { t.sel = (t.sel + COLUNAS).min(total - 1); } }
            } else {
                if p.up > 0 && t.sel == 0 { t.na_trilha = true; return; }
                t.sel = (t.sel + desce).saturating_sub(sobe).min(total - 1);
                let ultima = if t.aba == ABA_PEDIDOS { colunas_do_pedido(t, t.sel) } else { 0 };
                e.coluna = e.coluna.min(ultima);
                if p.left > 0 && e.coluna == 0 { e.mais = true; return; }
                let coluna = e.coluna;
                e.coluna = (coluna + p.right as usize).min(ultima).saturating_sub(p.left as usize);
                if e.coluna != coluna || t.sel != antes { t.recusar_armado.clear(); }
            }
            if t.sel != antes {
                // A conversa da linha nova é pedida de novo (ver o laço: espiar e pré-carregar).
                t.pedida.clear();
                *icons_dirty = true;
            }
            if opcao { ui.social.menu = opcoes(ui); return; }
            match t.aba {
                ABA_PEDIDOS => if p.accept { pedido(ui, social, party, &mut *icons_dirty, discord, whatsapp); },
                ABA_BUSCA => if p.accept { crate::social_acao(Acao::PedirAmizade, ui, social, discord, whatsapp, party, icons_dirty); },
                _ => if p.accept || !p.typed.is_empty() { crate::social_abrir(ui, discord, whatsapp, &p.typed); },
            }
        }
    }
}

/// A última coluna de um pedido: Recusar; num convite de party, Entrar; num de jogo, nenhuma.
fn colunas_do_pedido(t: &xbox_social::Tela, i: usize) -> usize {
    match i.checked_sub(t.linhas().len()) {
        None => 2,
        Some(c) => t.retrato.convites.get(c).is_some_and(|c| c.party && !c.handle.is_empty()) as usize,
    }
}

/// O A num pedido: aceitar, recusar (com um segundo A) ou, no nome, o menu.
fn pedido(ui: &mut UiState, social: &xbox_social::Servico, party: &mut party_xbox::Party, icons_dirty: &mut bool, discord: &discord::Servico, whatsapp: &whatsapp::Servico) {
    let xuid = ui.social.selecionada().map(|p| p.xuid.clone());
    let acao = match (ui.ps5.social.coluna, xuid) {
        (0, _) => { ui.social.menu = opcoes(ui); return; }
        (1, Some(_)) => Acao::Aceitar,
        (_, Some(x)) => {
            if ui.social.recusar_armado != x { ui.social.recusar_armado = x; return; }
            ui.social.recusar_armado.clear();
            Acao::Recusar
        }
        (_, None) => Acao::PartyEntrar,
    };
    crate::social_acao(acao, ui, social, discord, whatsapp, party, icons_dirty);
}

/* ------------------------------------------------------------------ */
/* Onde cada linha fica                                                */
/* ------------------------------------------------------------------ */

/// A seção de uma conversa: o que muda dela para a seguinte abre um nome novo. Um canal de voz
/// fica na categoria em que está.
fn secao<'a>(t: &'a xbox_social::Tela, p: &'a Pessoa) -> Option<&'a str> {
    Some(match t.aba {
        0 => if p.nao_lida { "Novas mensagens" } else if p.online { "Online" } else { "Offline" },
        ABA_DISCORD => match p.xuid.split(':').next().unwrap_or("") {
            "g" => "Servidores",
            "dm" => "Mensagens",
            "c" => p.presenca.as_str(),
            "v" => return None,
            _ => t.discord.titulo.as_str(),
        },
        _ => "Recentes",
    })
}

/// O alto da linha `i`, contando do começo da lista, e o nome da seção dela.
fn onde<'a>(t: &'a xbox_social::Tela, i: usize) -> (f32, &'a str) {
    let (mut y, mut nome) = (0.0, "");
    for (n, p) in t.linhas().iter().enumerate().take(i + 1) {
        if n > 0 { y += PASSO; }
        if let Some(s) = secao(t, p).filter(|s| *s != nome) {
            if n > 0 { y += QUEBRA; }
            nome = s;
        }
    }
    (y, nome)
}

/// Até onde a página rolou, para `ps5ish::animar` levar a lista.
pub(crate) fn rolagem(ui: &UiState) -> f32 {
    let t = &ui.social;
    if t.total() == 0 || falta_entrar(t) { return 0.0; }
    let ultimo = t.total() - 1;
    let sel = t.sel.min(ultimo);
    let (y, alto, vista) = match t.aba {
        ABA_PEDIDOS => (sel as f32 * PEDIDO, (ultimo + 1) as f32 * PEDIDO, 1010.0 - 300.0),
        ABA_BUSCA => ((sel / COLUNAS) as f32 * CARTAO_PASSO, (ultimo / COLUNAS + 1) as f32 * CARTAO_PASSO, 1040.0 - BUSCA_Y),
        _ => (onde(t, sel).0, onde(t, ultimo).0 + LINHA, 1030.0 - LISTA_Y),
    };
    (y - vista * 0.35).min(alto - vista).max(0.0)
}

/// Qual página é: mudou, ela entra e a lista começa no lugar.
pub(crate) fn pagina(ui: &UiState) -> u64 {
    let t = &ui.social;
    100 + 4 * t.aba as u64 + 2 * falta_entrar(t) as u64 + (t.aba == ABA_DISCORD && t.discord.no_servidor) as u64
}

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let s = &ui.social;
        t.list.fundo_de_luz(w, h);
        t.diz(F46, 97.0, 104.0, "Game Base", TEXTO);
        abas(t);
        let at = t.list.mark();
        let quieto = s.no_chat || s.menu.is_some();
        let linha_y = if falta_entrar(s) { entrar(t); 316.0 } else {
            match s.aba {
                ABA_PEDIDOS => pedidos(t, quieto),
                ABA_BUSCA => busca(t, quieto),
                _ => conversas(t, quieto),
            }
        };
        if !ui.motion.reduced {
            let p = seno(trecho(ui.ps5.tela_t, 0.0, 0.28));
            if p < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - p) * 24.0 * t.r.s, p); }
        }
        if s.no_chat {
            cartao(t);
        } else {
            if s.aba != ABA_BUSCA && !falta_entrar(s) { redondo(t, quieto); }
            if ui.keyboard.is_none() && s.menu.is_none() { dicas(t, atalhos(ui)); }
        }
        if let Some(m) = &s.menu { menu(t, m, linha_y); }
    });
    if let Some(v) = &ui.social.visor {
        crate::layout::alvos_cobrir();
        crate::social_screen::visor(list, atlas, fonts, ui, v, w, h, crate::library_screen::frame(w, h).s);
    }
}

fn atalhos(ui: &UiState) -> &'static str {
    match foco_da_pagina(ui) {
        Foco::Lista if ui.social.aba != ABA_BUSCA => "[MENU] Opções   [LB] [RB] Trocar de aba",
        Foco::Lista => "[A] Pedir amizade   [LB] [RB] Trocar de aba",
        _ => "[LB] [RB] Trocar de aba",
    }
}

/// As abas, cada uma com a bolinha e o número do que espera nela.
fn abas(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let r = &ui.social;
    let nas_abas = !r.no_chat && foco_da_pagina(ui) == Foco::Abas;
    let nao_lidas = |v: &[Pessoa]| v.iter().filter(|p| p.nao_lida).count();
    let mut x = LISTA_X;
    for (n, nome) in ABAS.iter().enumerate() {
        let (conta, cor) = match n {
            0 => (r.retrato.amigos.iter().filter(|p| p.online).count(), VERDE),
            ABA_PEDIDOS => (r.retrato.pedidos.len() + r.retrato.convites.len(), AZUL),
            ABA_DISCORD => (nao_lidas(&r.discord.lista), AZUL),
            ABA_WHATSAPP => (nao_lidas(&r.whatsapp.lista), AZUL),
            _ => (0, AZUL),
        };
        let forca = if n == r.aba { 1.0 } else { 0.40 };
        let w = t.mede(F30, nome);
        let mut fim = x + w;
        t.diz(F30, x, 205.0, nome, alpha(BRANCO, forca));
        if conta > 0 {
            t.ret(fim + 13.0, 181.0, 14.0, 14.0, 7.0, alpha(cor, if n == r.aba { 1.0 } else { 0.55 }));
            let conta = if conta > 99 { "99+".to_string() } else { conta.to_string() };
            fim += 38.0 + t.diz(F24, fim + 38.0, 188.0, &conta, alpha(BRANCO, forca));
        }
        let largo = fim - x + 56.0;
        if n == r.aba && nas_abas { moldura(t, x - 28.0, 163.0, largo, 84.0); }
        // De fora das abas, o clique leva o foco para elas e troca no seguinte.
        t.list.alvo_agir((x - 28.0) * s, 163.0 * s, largo * s, 84.0 * s, |ui, n| {
            if !ui.social.no_chat { let mut sujo = false; ui.social.na_trilha = true; trocar_de_aba(ui, n, &mut sujo); }
        }, n);
        x = fim + 62.0;
    }
    let aviso = r.servico().map_or(&r.retrato.aviso, |d| &d.aviso);
    if !aviso.is_empty() && x < 1500.0 {
        let max = LISTA_X + LISTA_W - x;
        let w = t.mede(F21, aviso).min(max);
        t.diz_ate(F21, LISTA_X + LISTA_W - w, 205.0, aviso, max, AMARELO);
    }
}

/// O botão redondo à esquerda da lista.
fn redondo(t: &mut Tela, quieto: bool) {
    let ui = t.ui;
    let foco = !quieto && foco_da_pagina(ui) == Foco::Mais;
    let do_xbox = ui.social.servico().is_none();
    let (g, nome) = if do_xbox { (ic::MAIS, "Adicionar") } else { (ic::PONTOS, "Opções") };
    t.bola(52.0, 356.0, 72.0, g, nome, foco);
    let s = t.r.s;
    t.list.alvo_foco(52.0 * s, 356.0 * s, 72.0 * s, 72.0 * s, foco, |ui, _| if !ui.social.no_chat { (ui.ps5.social.mais, ui.social.na_trilha) = (true, false); }, 0);
}

/// A foto pela fatia na placa, ou a inicial, com a bolinha de quem está conectado.
fn foto(t: &mut Tela, slot: i32, nome: &str, x: f32, y: f32, d: f32, online: bool) {
    let s = t.r.s;
    if slot >= 0 {
        t.list.icon(x * s, y * s, d * s, d * s, slot as u32, d * 0.5 * s);
    } else {
        t.ret(x, y, d, d, d * 0.5, argb(0xff3a4150));
        let letra: String = nome.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        if letra.chars().next().is_some_and(|c| t.letra(N20).has(c)) {
            let k = if d > 60.0 { N29 } else { N20 };
            let w = t.mede(k, &letra);
            t.diz(k, x + (d - w) * 0.5, y + d * 0.5, &letra, BRANCO);
        }
    }
    if online {
        let b = (d * 0.21).max(12.0);
        t.ret(x + d * 0.865 - b * 0.5, y + d * 0.845 - b * 0.5, b, b, b * 0.5, VERDE);
    }
}

/// As conversas: a foto e o nome, um fio, a última mensagem (ou o que a pessoa faz). Devolve o
/// alto da linha em foco, para o menu.
fn conversas(t: &mut Tela, quieto: bool) -> f32 {
    let (ui, s) = (t.ui, t.r.s);
    let r = &ui.social;
    let linhas = r.linhas();
    if linhas.is_empty() {
        let (titulo, frase) = match r.aba {
            0 if r.retrato.carregando => ("Um instante…", "Carregando seus amigos do Xbox."),
            0 => ("Nenhum amigo ainda", "Aperte o + à esquerda para procurar alguém pelo gamertag."),
            ABA_WHATSAPP => ("Nenhuma conversa ainda", "O histórico chega do celular em alguns instantes."),
            _ => ("Nenhuma conversa ainda", "As suas conversas e os seus servidores aparecem aqui."),
        };
        vazio(t, ic::BALOES, titulo, frase);
        return 316.0;
    }
    let foco = !quieto && foco_da_pagina(ui) == Foco::Lista;
    let rola = ui.ps5.rola_linhas.agora(ROLAR);
    let conta = |nome: &str| if r.aba == 0 { format!("{nome}: {}", linhas.iter().filter(|p| secao(r, p) == Some(nome)).count()) } else { nome.to_string() };
    let (mut y, mut nome, mut fixo, mut foco_y) = (LISTA_Y - rola, "", "", 316.0);
    t.list.set_clip_band((LISTA_Y - 10.0) * s, t.r.h * s);
    t.list.recorte(true);
    for (i, p) in linhas.iter().enumerate() {
        if i > 0 { y += PASSO; }
        if let Some(n) = secao(r, p).filter(|n| *n != nome) {
            if i > 0 { y += QUEBRA; }
            nome = n;
            if y - 40.0 > 330.0 && y < t.r.h + 60.0 { t.diz_ate(F24, LISTA_X, y - 40.0, &conta(n), LISTA_W, TEXTO); }
        }
        // O nome da seção que está no alto fica parado enquanto as linhas dela passam.
        if y - 40.0 <= 330.0 { fixo = nome; }
        let on = i == r.sel;
        if on { foco_y = y; }
        if y > t.r.h || y + LINHA < LISTA_Y - 10.0 { continue; }
        t.list.ramp(LISTA_X * s, y * s, LISTA_W * s, LINHA * s, alpha(argb(0xff0d1116), 0.56), alpha(argb(0xff0d1116), 0.95), 12.0 * s);
        let cy = y + LINHA * 0.5;
        let fecha = p.xuid == "voltar";
        if fecha { t.ret(187.0, cy - 48.0, 96.0, 96.0, 48.0, alpha(BRANCO, 0.10)); t.icone(ic::PARA_ESQUERDA, 235.0, cy, 40.0, BRANCO); }
        else if p.xuid.starts_with("v:") { t.ret(187.0, cy - 48.0, 96.0, 96.0, 48.0, alpha(BRANCO, 0.10)); t.icone(ic::SOM, 235.0, cy, 46.0, BRANCO); }
        else { foto(t, r.fotos.get(i).copied().unwrap_or(-1), &p.gamertag, 187.0, cy - 48.0, 96.0, p.online); }
        let nw = t.diz_ate(F30, 304.0, cy, &p.gamertag, if p.favorito { 430.0 } else { 470.0 }, TEXTO);
        if p.favorito { t.icone(ic::CORACAO_CHEIO, 304.0 + nw + 30.0, cy, 24.0, BRANCO); }
        t.ret(796.0, cy - 51.0, 2.0, 102.0, 0.0, alpha(BRANCO, 0.12));
        let recado = if fecha { "" } else if !p.ultima.is_empty() && (p.nao_lida || r.servico().is_some()) { p.ultima.as_str() } else if p.xuid.starts_with("c:") { "" } else { p.presenca.as_str() };
        t.diz_ate(F24, 831.0, cy, recado.lines().next().unwrap_or(""), if p.nao_lida { 840.0 } else { 890.0 }, alpha(TEXTO, if p.nao_lida { 1.0 } else { 0.80 }));
        if p.nao_lida { t.ret(1698.0, y + 34.0, 13.0, 13.0, 6.5, AZUL); }
        if on && foco {
            t.varrida(LISTA_X, y, LISTA_W, LINHA, 12.0);
            t.anel_do_guia(LISTA_X, y, LISTA_W, LINHA, 12.0, 4.0);
        }
        // A lista rola com o foco: só o clique o leva.
        t.list.alvo_clique(LISTA_X * s, y * s, LISTA_W * s, LINHA * s, on && foco, |ui, i| if !ui.social.no_chat { (ui.social.sel, ui.social.na_trilha, ui.ps5.social.mais) = (i, false, false); }, i);
    }
    t.list.recorte(false);
    t.diz_ate(F24, LISTA_X, 316.0, &conta(fixo), LISTA_W, TEXTO);
    let vista = 1030.0 - LISTA_Y;
    polegar(t, 1762.0, LISTA_Y - 56.0, vista, rola / PASSO, (vista / PASSO) as usize, ((y + rola - LISTA_Y + LINHA) / PASSO).ceil() as usize);
    foco_y
}

/// Os pedidos de amizade e os convites: o nome, Aceitar e Recusar, com um fio embaixo de cada.
fn pedidos(t: &mut Tela, quieto: bool) -> f32 {
    const COLS: [(f32, f32); 3] = [(172.0, 828.0), (1024.0, 350.0), (1398.0, 350.0)];
    let (ui, s) = (t.ui, t.r.s);
    let r = &ui.social;
    if r.total() == 0 {
        vazio(t, ic::AMIGOS, "Nenhum pedido agora", "Os pedidos de amizade e os convites para jogar aparecem aqui.");
        return 316.0;
    }
    let foco = !quieto && foco_da_pagina(ui) == Foco::Lista;
    let rola = ui.ps5.rola_linhas.agora(ROLAR);
    let mut foco_y = 316.0;
    t.list.set_clip_band(282.0 * s, t.r.h * s);
    t.list.recorte(true);
    for i in 0..r.total() {
        let y = 300.0 + i as f32 * PEDIDO - rola;
        let on = i == r.sel;
        if on { foco_y = y; }
        if y > t.r.h || y + PEDIDO < 282.0 { continue; }
        let cy = y + 60.0;
        let pessoa = r.linhas().get(i);
        let ultima = colunas_do_pedido(r, i);
        match (pessoa, i.checked_sub(r.linhas().len()).and_then(|c| r.retrato.convites.get(c))) {
            (Some(p), _) => {
                foto(t, r.fotos.get(i).copied().unwrap_or(-1), &p.gamertag, 187.0, cy - 32.0, 64.0, p.online);
                t.diz_ate(F30, 271.0, cy, &p.gamertag, 700.0, TEXTO);
            }
            (_, Some(c)) => {
                t.ret(187.0, cy - 32.0, 64.0, 64.0, 32.0, alpha(BRANCO, 0.10));
                t.icone(if c.party { ic::FONE } else { ic::CONTROLE }, 219.0, cy, 34.0, BRANCO);
                let o_que = if c.party { "Convite para a party".to_string() } else if c.jogo.is_empty() { "Convite para jogar".to_string() } else { format!("Convite para jogar {}", c.jogo) };
                t.diz_ate(F30, 271.0, cy - 17.0, &c.de, 700.0, TEXTO);
                t.diz_ate(F24, 271.0, cy + 20.0, &o_que, 700.0, alpha(TEXTO, 0.68));
                if !c.party { t.diz_ate(F24, 1024.0, cy, "Abra o jogo: o convite aparece dentro dele.", 724.0, alpha(TEXTO, 0.68)); }
            }
            _ => {}
        }
        let armado = pessoa.is_some_and(|p| p.xuid == r.recusar_armado);
        for (c, (x, w)) in COLS.iter().copied().enumerate().take(ultima + 1) {
            let nome = match c { 0 => "", 1 if pessoa.is_some() => "Aceitar", 1 => "Entrar", _ if armado => "Recusar mesmo?", _ => "Recusar" };
            if c > 0 { let nw = t.mede(F30, nome); t.diz(F30, x + (w - nw) * 0.5, cy, nome, TEXTO); }
            t.ret(x, y + PEDIDO - 8.0, w, 2.0, 0.0, alpha(BRANCO, 0.42));
            let aqui = on && foco && ui.ps5.social.coluna.min(ultima) == c;
            if aqui { moldura(t, x - 4.0, y - 3.0, w + 8.0, PEDIDO - 2.0); }
            t.list.alvo_clique(x * s, y * s, w * s, (PEDIDO - 8.0) * s, aqui, |ui, i| if !ui.social.no_chat { (ui.social.sel, ui.social.na_trilha, ui.ps5.social.mais, ui.ps5.social.coluna) = (i / 4, false, false, i % 4); }, i * 4 + c);
        }
    }
    t.list.recorte(false);
    polegar(t, 1762.0, 300.0, 710.0, rola / PEDIDO, 5, r.total());
    foco_y
}

/// A busca: o campo com a lupa, quantos vieram e os cartões, quatro por fileira.
fn busca(t: &mut Tela, quieto: bool) -> f32 {
    let (ui, s) = (t.ui, t.r.s);
    let r = &ui.social;
    let foco = foco_da_pagina(ui);
    let no_campo = !quieto && foco == Foco::Campo;
    let texto = r.busca_texto.as_str();
    t.icone(ic::LUPA, 212.0, 290.0, 34.0, BRANCO);
    t.diz_ate(F30, 243.0, 290.0, if texto.is_empty() { "Digite um gamertag" } else { texto }, 1480.0, if texto.is_empty() { alpha(TEXTO, 0.68) } else { TEXTO });
    t.ret(LISTA_X, 324.0, LISTA_W, 3.0, 0.0, alpha(BRANCO, 0.24));
    if no_campo { moldura(t, LISTA_X, 252.0, LISTA_W, 76.0); }
    t.list.alvo_foco(LISTA_X * s, 252.0 * s, LISTA_W * s, 76.0 * s, no_campo, |ui, _| (ui.ps5.social.campo, ui.social.na_trilha) = (true, false), 0);
    if r.retrato.buscando { t.diz(F24, LISTA_X, 392.0, "Buscando…", TEXTO); return 316.0; }
    if r.total() == 0 {
        if !texto.is_empty() && r.retrato.aviso.is_empty() { t.diz(F24, LISTA_X, 392.0, "Jogadores: 0", TEXTO); }
        return 316.0;
    }
    let na_lista = !quieto && foco == Foco::Lista;
    let rola = ui.ps5.rola_linhas.agora(ROLAR);
    let mut foco_y = 316.0;
    t.diz(F24, LISTA_X, 392.0, &format!("Jogadores: {}", r.total()), TEXTO);
    t.list.set_clip_band((BUSCA_Y - 12.0) * s, t.r.h * s);
    t.list.recorte(true);
    for (i, p) in r.linhas().iter().enumerate() {
        let (x, y) = (LISTA_X + (i % COLUNAS) as f32 * 401.5, BUSCA_Y + (i / COLUNAS) as f32 * CARTAO_PASSO - rola);
        let on = i == r.sel;
        if on { foco_y = y; }
        if y > t.r.h || y + 378.0 < BUSCA_Y - 12.0 { continue; }
        t.ret(x, y, 372.0, 370.0, 4.0, alpha(argb(0xff14181b), 0.55));
        foto(t, r.fotos.get(i).copied().unwrap_or(-1), &p.gamertag, x + 106.0, y + 34.0, 160.0, p.online);
        t.diz_ate(F24, x + 26.0, y + 256.0, &p.gamertag, 320.0, TEXTO);
        let amigo = r.retrato.amigos.iter().any(|a| a.xuid == p.xuid);
        t.diz_ate(F21, x + 26.0, y + 329.0, if amigo { "Já é seu amigo" } else { p.presenca.as_str() }, 320.0, alpha(TEXTO, 0.80));
        if on && na_lista { t.varrida(x, y, 372.0, 370.0, 4.0); t.anel_do_guia(x, y, 372.0, 370.0, 5.0, 4.0); }
        t.list.alvo_clique(x * s, y * s, 372.0 * s, 370.0 * s, on && na_lista, |ui, i| (ui.social.sel, ui.social.na_trilha, ui.ps5.social.campo) = (i, false, false), i);
    }
    t.list.recorte(false);
    polegar(t, 1762.0, BUSCA_Y, 560.0, rola / CARTAO_PASSO, 1, (r.total() - 1) / COLUNAS + 1);
    foco_y
}

/// Entrar no Discord ou no WhatsApp: os passos à esquerda e o código à direita.
fn entrar(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let zap = ui.social.aba == ABA_WHATSAPP;
    let Some(d) = ui.social.servico() else { return };
    let mut y = 380.0;
    let bloco = |t: &mut Tela, k: usize, texto: &str, passo: f32, larg: f32, cor: Color, y: &mut f32| {
        for l in t.quebra(k, texto, larg, 8) { t.diz(k, LISTA_X, *y, &l, cor); *y += passo; }
    };
    match &d.estado {
        Conexao::Qr if d.qr_lado > 0 => {
            // O quadrado branco com a margem de 4 módulos que a norma pede.
            let n = d.qr_lado + 8;
            let m = (560.0 * s / n as f32).floor().max(1.0);
            let lado = m * n as f32;
            let (qx, qy) = (((LISTA_X + LISTA_W) * s - lado).round(), (330.0 * s).round());
            t.list.rect(qx, qy, lado, lado, BRANCO, 0.0);
            for (i, _) in d.qr.iter().enumerate().filter(|q| *q.1) {
                t.list.rect(qx + (i % d.qr_lado + 4) as f32 * m, qy + (i / d.qr_lado + 4) as f32 * m, m, m, PRETO, 0.0);
            }
            bloco(t, F38, "Entre com o celular", 74.0, 900.0, TEXTO, &mut y);
            let passos = if zap {
                ["1. Abra o WhatsApp no celular.", "2. Toque em Mais opções (ou Configurações) e em Dispositivos conectados.", "3. Toque em Conectar dispositivo e aponte para o código ao lado."]
            } else {
                ["1. Abra o Discord no celular.", "2. Toque na sua foto e em \"Escanear código QR\".", "3. Aponte para o código ao lado e toque em Entrar."]
            };
            for p in passos { bloco(t, F30, p, 44.0, 900.0, alpha(TEXTO, 0.85), &mut y); y += 16.0; }
            y += 20.0;
            bloco(t, F24, if zap { "Este PC entra como um aparelho conectado; o celular continua sendo o principal." } else { "Sua senha não passa pelo Tungsten." }, 36.0, 900.0, alpha(TEXTO, 0.60), &mut y);
        }
        Conexao::Confirme(nome) => {
            bloco(t, F38, &format!("Olá, {nome}"), 74.0, 1400.0, TEXTO, &mut y);
            bloco(t, F30, "Toque em Entrar no celular para terminar.", 44.0, 1400.0, alpha(TEXTO, 0.85), &mut y);
        }
        Conexao::Desconectado => {
            bloco(t, F38, if zap { "WhatsApp no Tungsten" } else { "Discord no Tungsten" }, 74.0, 1400.0, TEXTO, &mut y);
            bloco(t, F30, if zap { "Suas conversas e grupos, ao lado dos amigos do Xbox. Este PC entra como um aparelho conectado, lendo um código com o WhatsApp do celular." } else { "Suas conversas, grupos e servidores, ao lado dos amigos do Xbox. Você entra lendo um código com o app do celular." }, 44.0, 1300.0, alpha(TEXTO, 0.85), &mut y);
            if zap { y += 16.0; bloco(t, F24, "O Tungsten é um cliente não oficial: usar um pode ir contra os termos do WhatsApp e levar à suspensão da conta.", 36.0, 1300.0, alpha(TEXTO, 0.60), &mut y); }
            y += 30.0;
            let foco = !ui.social.no_chat && foco_da_pagina(ui) == Foco::Entrar;
            let w = t.pilula(LISTA_X, y, "Mostrar o código", foco);
            t.list.alvo_foco(LISTA_X * s, y * s, w * s, 72.0 * s, foco, |ui, _| ui.social.na_trilha = false, 0);
        }
        Conexao::Conectando => vazio(t, ic::CELULAR, "Conectando…", if zap { "Na primeira vez, o histórico demora um pouco." } else { "Um instante." }),
        _ => vazio(t, ic::CELULAR, "Gerando o código…", "Um instante."),
    }
}

/// O menu de ações: na conversa, ao lado do cartão; na página, na linha em foco.
fn menu(t: &mut Tela, m: &Menu, linha_y: f32) {
    let ui = t.ui;
    crate::layout::alvos_cobrir();
    let nomes: Vec<String> = m.itens.iter().enumerate().map(|(n, i)| if n == m.sel && m.armado { "Aperte de novo para confirmar".to_string() } else { i.rotulo.clone() }).collect();
    let (w, h) = (t.largo_do_menu(&nomes), ps5ish::alto_do_menu(nomes.len()));
    let (x, y) = if ui.social.no_chat { (CARTAO_X + CARTAO_W + 8.0, CARTAO_Y + CARTAO_H - h) }
        else if foco_da_pagina(ui) == Foco::Mais { (140.0, 356.0) }
        else { (LISTA_X + LISTA_W - w - 24.0, linha_y + 24.0) };
    t.menu_curto(x, y.min(t.r.h - h - 40.0).max(40.0), &nomes, m.sel, |ui, i| if let Some(m) = ui.social.menu.as_mut() {
        if m.sel != i { m.armado = false; }
        m.sel = i;
    });
}

/* ------------------------------------------------------------------ */
/* A conversa                                                          */
/* ------------------------------------------------------------------ */

const MINHA: Color = argb(0xff10151a);
const DELA: Color = argb(0xff31373c);
const LETRA: usize = F26;
/// A largura do texto de um balão, a distância entre as linhas e a folga dos lados.
const LARGO: f32 = 438.0;
const PASSO_L: f32 = 38.0;
const FOLGA: f32 = 15.0;
const DIREITA: f32 = CARTAO_X + CARTAO_W - 24.0;
const ESQUERDA: f32 = CARTAO_X + 67.0;

/// O dia de uma mensagem: a hora sozinha é de hoje, "05/11 14:32" é daquele dia.
fn dia(hora: &str) -> &str { hora.split_once(' ').map_or("Hoje", |h| h.0) }
fn so_hora(hora: &str) -> &str { hora.split_once(' ').map_or(hora, |h| h.1) }

/// O que vem por cima de uma mensagem: o dia, quando ele muda, e a hora, quando ela muda ou
/// quem fala é outro. As do mesmo minuto ficam juntas.
fn cabeca(antes: Option<&Mensagem>, m: &Mensagem) -> (bool, bool) {
    let novo_dia = antes.is_none_or(|a| dia(&a.hora) != dia(&m.hora));
    (novo_dia, novo_dia || antes.is_none_or(|a| a.minha != m.minha || a.autor != m.autor || a.hora != m.hora))
}

fn cartao(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let r = &ui.social;
    // A página fica quase apagada atrás do cartão.
    crate::layout::alvos_cobrir();
    let p = seno(ui.ps5.social.abre.clamp(0.0, 1.0));
    let p = if ui.motion.reduced { 1.0 } else { p };
    t.ret(0.0, 0.0, t.r.w, t.r.h, 0.0, alpha(argb(0xff010207), 0.84 * p));
    let Some(pessoa) = r.selecionada() else { return };
    let at = t.list.mark();
    let (x, y) = (CARTAO_X, CARTAO_Y);
    t.corpo(x, y, CARTAO_W, CARTAO_H, 10.0);
    let (conversa_com, mensagens, carregando, enviando) = r.conversa();

    /* ---------------- quem é ---------------- */
    let slot = r.fotos.get(r.sel).copied().unwrap_or(-1);
    foto(t, slot, &pessoa.gamertag, x + 23.0, y + 24.0, 48.0, pessoa.online);
    let mut fim = x + 87.0 + t.diz_ate(F24, x + 87.0, y + 51.0, &pessoa.gamertag, 420.0, TEXTO);
    if pessoa.favorito { t.icone(ic::CORACAO_CHEIO, fim + 32.0, y + 51.0, 24.0, BRANCO); fim += 44.0; }
    // No WhatsApp, a conversa aberta diz "online", "digitando..." ou "visto por último...".
    let zap = &r.whatsapp;
    let faz = if r.aba == ABA_WHATSAPP && zap.conversa_com == pessoa.xuid && !zap.presenca.is_empty() { zap.presenca.as_str() } else { pessoa.presenca.as_str() };
    t.diz_ate(F21, fim + 22.0, y + 51.0, faz, x + CARTAO_W - 24.0 - fim - 22.0, alpha(TEXTO, 0.62));

    /* ---------------- a caixa, o "+" e os ícones ---------------- */
    let tecla = ui.keyboard.as_ref().filter(|b| b.target == Typing::Chat);
    let dica = "Insira uma mensagem";
    let foco = if r.selecionando || r.menu.is_some() { None } else { Some(ui.ps5.social.foco) };
    let mut pe;
    if let Some(b) = tecla.filter(|b| !b.fisico) {
        // O teclado cobre o pé do cartão; o campo, de duas linhas, encosta nele.
        teclado::fundo_do_campo(t, x + 24.0, y + 406.0, 735.0, 114.0);
        teclado::campo(t, (LETRA, F30), x + 40.0, y + 443.0, 700.0, 2, 40.0, &r.rascunho, dica, b.depois, true);
        pe = y + 406.0;
    } else {
        let (bx, by, bw, bh) = (x + 19.0, y + 629.0, 650.0, 81.0);
        let aceso = foco == Some(0);
        if aceso { teclado::fundo_do_campo(t, bx, by, bw, bh); } else { t.ret(bx + 5.0, by + bh - 3.0, bw - 10.0, 2.0, 0.0, alpha(BRANCO, 0.42)); }
        if enviando {
            t.diz(F30, bx + 22.0, by + 41.0, "Enviando…", alpha(TEXTO, 0.68));
        } else {
            teclado::campo(t, (F30, F30), bx + 22.0, by + 41.0, bw - 44.0, 1, 0.0, &r.rascunho, dica, tecla.map_or(0, |b| b.depois), tecla.is_some());
        }
        if aceso { t.varrida(bx, by, bw, bh, 4.0); t.anel_do_guia(bx, by, bw, bh, 5.0, 4.0); }
        let ir: fn(&mut UiState, usize) = |ui, n| if ui.social.menu.is_none() { (ui.ps5.social.foco, ui.social.selecionando, ui.social.rolagem) = (n, false, 0); };
        t.list.alvo_foco(bx * s, by * s, bw * s, bh * s, aceso, ir, 0);
        let mut fila = vec![(ic::MAIS, "Mensagem rápida", x + 723.0, by + 41.0, 1)];
        fila.extend(botoes(ui).into_iter().enumerate().map(|(n, b)| (b.0, b.1, x + 60.0 + 96.0 * n as f32, y + 757.0, n + 2)));
        for (g, nome, cx, cy, n) in fila {
            let on = foco == Some(n);
            if on {
                t.ret(cx - 30.0, cy - 30.0, 60.0, 60.0, 30.0, BRANCO);
                t.anel(cx - 30.0, cy - 30.0, 60.0, 60.0, 5.0, 36.0, 3.0);
            }
            t.icone(g, cx, cy, 38.0, if on { ESCURO } else { BRANCO });
            t.list.alvo_foco((cx - 40.0) * s, (cy - 36.0) * s, 80.0 * s, 72.0 * s, on, ir, n);
            if on {
                // O nome do ícone, na plaquinha por cima dele.
                let w = t.mede(F21, nome) + 32.0;
                let px = (cx - w * 0.5).clamp(x + 12.0, x + CARTAO_W - 12.0 - w);
                t.ret(px, cy - 84.0, w, 42.0, 6.0, argb(0xfff0f0f0));
                t.diz(F21, px + 16.0, cy - 63.0, nome, ESCURO);
            }
        }
        if tecla.is_some() {
            t.diz(F21, x + 24.0, y + CARTAO_H + 34.0, "Enter envia · Esc fecha · um botão do controle abre o teclado na tela", alpha(TEXTO, 0.68));
        }
        pe = by - 8.0;
    }

    // Respondendo a uma mensagem: a citação numa faixa logo acima da caixa.
    if let Some((_, autor, citado)) = r.respondendo.as_ref().filter(|_| r.aba == ABA_WHATSAPP) {
        pe -= 82.0;
        t.ret(x + 24.0, pe + 4.0, 735.0, 72.0, 6.0, alpha(BRANCO, 0.07));
        t.ret(x + 24.0, pe + 4.0, 4.0, 72.0, 0.0, AZUL);
        t.diz_ate(N18, x + 44.0, pe + 25.0, &format!("Respondendo a {autor}"), 690.0, TEXTO);
        t.diz_ate(F21, x + 44.0, pe + 54.0, citado.lines().next().unwrap_or(""), 690.0, alpha(TEXTO, 0.68));
    }

    /* ---------------- as mensagens ---------------- */
    let topo = y + 100.0;
    if conversa_com != pessoa.xuid || mensagens.is_empty() {
        let frase = if conversa_com != pessoa.xuid || carregando { "Carregando a conversa…" } else { "Nenhuma mensagem ainda. Diga oi!" };
        let w = t.mede(F24, frase);
        t.diz(F24, x + (CARTAO_W - w) * 0.5, (topo + pe) * 0.5, frase, alpha(TEXTO, 0.60));
    } else {
        t.list.set_clip_band(topo * s, pe * s);
        t.list.recorte(true);
        conversa(t, pessoa, slot, mensagens, topo, pe);
        t.list.recorte(false);
    }
    if tecla.is_none() && r.menu.is_none() && r.visor.is_none() { dicas(t, atalho_da_conversa(ui)); }
    if p < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - p) * 16.0 * s, p); }
}

fn atalho_da_conversa(ui: &UiState) -> &'static str {
    match ui.social.mensagem_em_foco() {
        Some(m) if ui.social.aba == ABA_WHATSAPP && !m.arquivo.is_empty() => if m.video { "[A] Ver o vídeo   [MENU] Opções" } else { "[A] Abrir a foto   [MENU] Opções" },
        Some(m) if ui.social.aba == ABA_WHATSAPP && !m.id.is_empty() => "[A] Responder   [MENU] Opções",
        Some(_) => "[A] Escrever   [B] Voltar",
        None => "[MENU] Opções   [B] Voltar",
    }
}

/// As mensagens, da mais nova no pé para cima, até passar de `topo`.
fn conversa(t: &mut Tela, pessoa: &Pessoa, slot: i32, mensagens: &[Mensagem], topo: f32, pe: f32) {
    let (ui, s, escala) = (t.ui, t.r.s, t.fonts.ps5_escala);
    let r = &ui.social;
    let em_grupo = pessoa.xuid.starts_with("c:") || pessoa.presenca.starts_with("Grupo");
    let no_foco = |k: usize| r.selecionando && r.menu.is_none() && k == r.rolagem;
    /* A rolagem desliza: `resto` é quantas mensagens novas saem por baixo, com fração. A
     * escolhida fica com uma mais nova embaixo dela, para dar o contexto. */
    let mut resto = ui.motion.chat.get(if r.selecionando { r.rolagem.saturating_sub(1) as f32 } else { 0.0 }).max(0.0);
    let ultima_minha = mensagens.iter().rposition(|m| m.minha).map(|i| mensagens.len() - 1 - i);
    let mut y = pe - 12.0;
    for (k, m) in mensagens.iter().rev().enumerate() {
        if y < topo { break; }
        let antes = mensagens.len().checked_sub(k + 2).map(|i| &mensagens[i]);
        let (novo_dia, com_hora) = cabeca(antes, m);
        let arte = r.imagens.get(&m.imagem).copied().filter(|f| !m.imagem.is_empty() && *f >= 0);
        let midia = m.video || (m.foto && arte.is_some());
        let figurinha = !midia && arte.is_some();
        // Só emoji (que a letra não tem) não vira um balão vazio.
        let f = t.letra(LETRA);
        let texto = if midia { m.legenda.as_str() } else if m.texto.chars().any(|c| !c.is_whitespace() && f.has(c)) { m.texto.as_str() } else { "(emoji ou figurinha)" };
        let mut linhas: Vec<&str> = Vec::new();
        let mut largura = 0f32;
        if !(texto.is_empty() || figurinha) { quebrar(f, texto, if midia { 270.0 } else { LARGO } * escala, |l| { largura = largura.max(f.measure(l) / escala); linhas.push(l); }); }
        let cita = !m.cita_texto.is_empty() && !midia && !figurinha;
        let citada = m.cita_texto.lines().next().unwrap_or("");
        if cita { largura = largura.max((t.mede(N18, &m.cita_autor).max(t.mede(F21, citada)) + 28.0).min(LARGO)); }
        let texto_h = if linhas.is_empty() { 0.0 } else { 51.0 + PASSO_L * (linhas.len() - 1) as f32 };
        let (w, h) = if figurinha { (180.0, 180.0) } else if midia { (300.0, 300.0 + texto_h) } else { (largura + FOLGA * 2.0, texto_h + if cita { 74.0 } else { 0.0 }) };
        // Embaixo da minha última: se já chegou e se já foi lida.
        let chegada = if (Some(k) == ultima_minha || no_foco(k)) && m.minha { match m.estado { 0 => "", 1 => "Enviada", 2 => "Entregue", _ => "Lida" } } else { "" };
        let pe_h = if chegada.is_empty() { 0.0 } else { 32.0 };
        let alto = if novo_dia { 115.0 } else if com_hora { 64.0 } else { 10.0 };
        let f = resto.min(1.0);
        resto -= f;
        y += f * (alto + h + pe_h) - pe_h;
        if !chegada.is_empty() { let cw = t.mede(F18, chegada); t.diz(F18, DIREITA - cw, y + 18.0, chegada, alpha(TEXTO, 0.68)); }
        y -= h;
        let x = if m.minha { DIREITA - w } else { ESQUERDA };
        let hora_y = y - 24.0;
        if com_hora {
            let hora = so_hora(&m.hora);
            if m.minha {
                let hw = t.mede(F21, hora);
                t.diz(F21, DIREITA - hw, hora_y, hora, alpha(TEXTO, 0.80));
            } else {
                let quem = if m.autor.is_empty() { pessoa.gamertag.as_str() } else { m.autor.as_str() };
                let da_foto = if em_grupo { r.imagens.get(&m.foto_autor).copied().filter(|_| !m.foto_autor.is_empty()).unwrap_or(-1) } else { slot };
                foto(t, da_foto, quem, CARTAO_X + 18.0, hora_y - 14.0, 41.0, false);
                let qw = t.diz_ate(F21, ESQUERDA, hora_y, quem, 420.0, alpha(TEXTO, 0.80));
                t.diz(F21, ESQUERDA + qw + 16.0, hora_y, hora, alpha(TEXTO, 0.62));
            }
        }
        if novo_dia {
            let nome = dia(&m.hora);
            let (meio, cy) = (CARTAO_X + CARTAO_W * 0.5, hora_y - 46.0);
            let nw = t.mede(F24, nome);
            t.diz(F24, meio - nw * 0.5, cy, nome, alpha(TEXTO, 0.80));
            for fx in [meio - nw * 0.5 - 107.0, meio + nw * 0.5 + 12.0] { t.ret(fx, cy, 95.0, 1.5, 0.0, alpha(BRANCO, 0.16)); }
        }
        if figurinha {
            t.list.icon(x * s, y * s, w * s, h * s, arte.unwrap_or(0) as u32, 10.0 * s);
        } else {
            t.ret(x, y, w, h, 10.0, if m.minha { MINHA } else { DELA });
            let mut ty = y + 26.0;
            if midia {
                match arte {
                    Some(fatia) => t.list.icon((x + 10.0) * s, (y + 10.0) * s, 280.0 * s, 280.0 * s, fatia as u32, 6.0 * s),
                    None => t.ret(x + 10.0, y + 10.0, 280.0, 280.0, 6.0, alpha(PRETO, 0.6)),
                }
                if m.video {
                    t.ret(x + 114.0, y + 114.0, 72.0, 72.0, 36.0, alpha(PRETO, 0.62));
                    t.icone(ic::TOCAR, x + 150.0, y + 150.0, 40.0, BRANCO);
                }
                ty += 294.0;
            }
            if cita {
                t.ret(x + 10.0, y + 10.0, w - 20.0, 64.0, 6.0, alpha(BRANCO, 0.07));
                t.ret(x + 10.0, y + 10.0, 4.0, 64.0, 0.0, AZUL);
                t.diz_ate(N18, x + 26.0, y + 28.0, &m.cita_autor, w - 46.0, TEXTO);
                t.diz_ate(F21, x + 26.0, y + 55.0, citada, w - 46.0, alpha(TEXTO, 0.68));
                ty += 74.0;
            }
            for (n, l) in linhas.iter().enumerate() { t.diz(LETRA, x + FOLGA, ty + PASSO_L * n as f32, l, TEXTO); }
        }
        if no_foco(k) {
            t.varrida(x, y, w, h, 10.0);
            t.anel_do_guia(x, y, w, h, 11.0, 4.0);
        }
        t.list.alvo_clique(x * s, y * s, w * s, h * s, no_foco(k), |ui, k| if ui.social.menu.is_none() { (ui.social.selecionando, ui.social.rolagem, ui.ps5.social.foco) = (true, k, 0); }, k);
        y -= alto;
    }
}
