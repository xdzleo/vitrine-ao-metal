//! As mensagens dentro do guia do tema Xbox Series, em painéis empilhados como no console: a aba
//! do guia fica atrás, a lista (conversas, amigos, Discord, WhatsApp) entra por cima dela um
//! pouco à direita, e a conversa por cima da lista, com o teclado do lado.
//!
//! As medidas são de uma captura de 1920×1080 da conversa aberta no console e das do guia da
//! Series com os amigos e o Discord. O que cada aperto faz é do laço (`social_input`), que é o
//! mesmo da tela de amigos: aqui só muda onde as coisas estão.

use super::{escrita::escrito, guia::aba_atras, *};
use crate::{
    discord::Estado as Entrada,
    ps5ish::{M40, T36},
    social_screen as casa,
    xbox_social::{Acao, DoGuia, ItemMenu, Mensagem, Pessoa, ABA_DISCORD, ABA_WHATSAPP},
};

/// Onde começa cada painel da pilha, e a largura de todos.
const XS: [f32; 3] = [117.0, 192.0, 267.0];
const LARG: f32 = 540.0;
const TOPO_P: f32 = 32.0;
const CINZA_P: Color = argb(0xffafafaf);
const MINHA: Color = argb(0xff3d3d3d);
const ONLINE: Color = argb(0xff6ccb5f);
/// A altura de uma pessoa na lista e a de um cabeçalho entre elas.
const LINHA: f32 = 104.0;
const CABECALHO: f32 = 64.0;
/// O que a conversa deixa embaixo para a resposta.
const PE_P: f32 = 272.0;
/// A maior largura de um balão.
const BALAO_MAX: f32 = 386.0;

/// A tela de amigos está desenhada dentro do guia.
pub fn na_pilha(ui: &UiState) -> bool { ui.tema == crate::temas::Tema::Xbox && ui.screen == Screen::Social && ui.social.no_guia.is_some() }

/// Quantos painéis há por cima da aba.
pub(super) fn niveis(ui: &UiState) -> u8 {
    if !na_pilha(ui) { return 0; }
    1 + ui.social.no_chat as u8 + ui.social.menu.is_some() as u8
}

#[derive(Clone, Debug)]
pub(super) struct Pilha { nivel: u8, t: f32, entra: bool, rola: Corrida }

impl Default for Pilha {
    fn default() -> Self { Pilha { nivel: 0, t: FAZ_TEMPO, entra: false, rola: Corrida::em(0.0) } }
}

pub(super) fn animar(ui: &mut UiState, dt: f32) -> bool {
    let n = niveis(ui);
    let alvo = if n > 0 { rolagem(ui) } else { 0.0 };
    let reduzido = ui.motion.reduced;
    let p = &mut ui.xbox.pilha;
    if p.nivel != n {
        // A lista que acaba de abrir já nasce no lugar; a que volta a aparecer não se mexe.
        if p.nivel == 0 { p.rola = Corrida::em(alvo); }
        (p.entra, p.nivel, p.t) = (n > p.nivel, n, 0.0);
    } else {
        p.t = (p.t + dt).min(FAZ_TEMPO);
    }
    if reduzido { (p.t, p.rola) = (FAZ_TEMPO, Corrida::em(alvo)); return false; }
    p.rola.ir(alvo, dt, 0.18) || p.t < 0.25
}

/// O que muda o foco aqui, para o anel nascer de novo.
pub(super) fn marca(ui: &UiState) -> u64 {
    let so = &ui.social;
    if !na_pilha(ui) { return 0; }
    mistura(&[so.aba as u64, so.sel as u64, so.no_chat as u64, so.selecionando as u64, so.no_mais as u64, so.rolagem as u64, so.menu.as_ref().map_or(0, |m| m.sel as u64 + 1)])
}

/// Só nas capturas: a tela de amigos já posta como o painel do guia.
pub fn por_captura(ui: &mut UiState, onde: &str) {
    ui.social.no_guia = Some(match onde { "conversas" | "conversa" | "teclado" => DoGuia::Conversas, "nova" => DoGuia::Nova, "amigos" => DoGuia::Amigos, _ => DoGuia::Outra });
    (ui.console.page, ui.xbox.no_guia) = (Page::Quick, true);
    ui.xbox.aba = if onde == "amigos" || matches!(ui.social.aba, 1 | 2) { guia::Aba::Pessoas } else { guia::Aba::Conversas };
    if !ui.social.na_lista().contains(&ui.social.sel) { ui.social.sel = ui.social.na_lista().first().copied().unwrap_or(0); }
    ui.social.no_chat |= matches!(onde, "conversa" | "teclado");
    if onde == "teclado" { ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::Chat)); }
}

/// Só nas capturas: amigos do Xbox e uma conversa, todos inventados.
pub fn amigos_de_exemplo(ui: &mut UiState) {
    let p = |n: &str, online: bool, presenca: &str, ultima: &str, nova: bool| Pessoa { xuid: n.into(), gamertag: n.into(), online, presenca: presenca.into(), ultima: ultima.into(), nao_lida: nova, ..Default::default() };
    let m = |texto: &str, minha: bool, hora: &str| Mensagem { texto: texto.into(), minha, hora: hora.into(), ..Default::default() };
    let r = &mut ui.social.retrato;
    r.amigos = vec![
        p("Lobo Cinzento", true, "Forza Horizon 5", "Bora uma corrida antes da janta?", true),
        p("Marina 77", true, "Halo Infinite", "Fechado, te chamo às nove", false),
        p("CapitaoTorresmo", true, "Online", "", false),
        p("PixelDeBolso", true, "Hollow Knight: Silksong", "kkkkk não acredito", false),
        p("Vovó do Doom", false, "Visto há 2 h", "Consegui o final secreto!!", false),
        p("NandoSpeedrun", false, "Visto ontem", "", false),
        p("Tia Lúcia", false, "Visto há 5 dias", "Obrigada pelo convite", false),
        p("Zeca Urubu", false, "Offline", "", false),
        p("Bia Relâmpago", false, "Offline", "Amanhã eu jogo", false),
    ];
    r.conversa_com = "Lobo Cinzento".into();
    r.mensagens = vec![
        m("E aí, já baixou a expansão nova?", false, "20:41"),
        m("Tô baixando agora, falta pouco", true, "20:43"),
        m("Boa! O pessoal vai entrar mais tarde, dá para fechar um grupo de seis", false, "20:44"),
        m("Pode contar comigo", true, "20:44"),
        m("Bora uma corrida antes da janta?", false, "20:52"),
    ];
    crate::x360_paginas::ficha_de_exemplo(ui);
    if ui.console.page != Page::Quick { ui.screen = Screen::Social; }
}

/* ------------------------------------------------------------------ */
/* A lista                                                             */
/* ------------------------------------------------------------------ */

enum Linha { Titulo(&'static str), Pessoa(usize) }

/// As linhas da lista, com os cabeçalhos: só os amigos têm, os online antes dos outros.
fn linhas(ui: &UiState) -> Vec<Linha> {
    let so = &ui.social;
    let com_titulo = so.aba == 0 && matches!(so.no_guia, Some(DoGuia::Amigos | DoGuia::Nova));
    let (mut v, mut antes) = (Vec::new(), None);
    for i in so.na_lista() {
        if com_titulo {
            let online = so.linhas()[i].online;
            if antes != Some(online) { v.push(Linha::Titulo(if online { "Online" } else { "Offline" })); }
            antes = Some(online);
        }
        v.push(Linha::Pessoa(i));
    }
    v
}

fn topo_da_lista(ui: &UiState) -> f32 { if ui.social.aba == 0 && ui.social.no_guia != Some(DoGuia::Conversas) { 130.0 } else { 158.0 } }

/// Quanto a lista rola para a pessoa em foco ficar no meio.
fn rolagem(ui: &UiState) -> f32 {
    let (mut y, mut foco) = (0.0, 0.0);
    for l in linhas(ui) {
        if let Linha::Pessoa(i) = l { if i == ui.social.sel { foco = y; } }
        y += match l { Linha::Titulo(_) => CABECALHO, _ => LINHA };
    }
    let vista = 1080.0 - topo_da_lista(ui) - 16.0;
    (foco - (vista - LINHA) * 0.5).clamp(0.0, (y - vista).max(0.0))
}

/// O título da lista, e o que vai embaixo dele.
fn cabeca(ui: &UiState) -> (&'static str, String) {
    let so = &ui.social;
    match so.aba {
        ABA_DISCORD => ("Discord", casa::resumo(ui).0),
        ABA_WHATSAPP => ("WhatsApp", casa::resumo(ui).0),
        1 => ("Pedidos e convites", ui.gamertag.clone().unwrap_or_default()),
        2 => ("Encontrar alguém", so.busca_texto.clone()),
        _ => match so.no_guia {
            Some(DoGuia::Conversas) => ("Conversas", ui.gamertag.clone().unwrap_or_default()),
            Some(DoGuia::Nova) => ("Nova conversa", String::new()),
            _ => ("Amigos", String::new()),
        },
    }
}

fn vazio(ui: &UiState) -> &'static str {
    let r = &ui.social.retrato;
    match ui.social.aba {
        0 if !r.carregando && ui.gamertag.is_none() => "Entre na sua conta do Xbox em Configurações.",
        0 if !r.carregando && !r.amigos.is_empty() => "Nenhuma conversa ainda. Comece uma em Nova conversa.",
        _ => casa::vazio(ui),
    }
}

/// O serviço ainda não entrou na conta (e não há conversa guardada para mostrar).
fn sem_conta(ui: &UiState) -> bool {
    ui.social.servico().is_some_and(|d| d.estado != Entrada::Pronto && !(d.estado == Entrada::Conectando && !d.lista.is_empty()))
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

impl Tela<'_, '_, '_> {
    /// Um painel da pilha: os cantos de cima redondos, e o pé fora da tela.
    fn folha(&mut self, x: f32) {
        let (s, h) = (self.r.s, self.r.h);
        for k in 0..12 {
            let f = 2.0 + k as f32 * 2.5;
            self.list.bordered((x - f) * s, (TOPO_P - f) * s, (LARG + f * 2.0) * s, (h + f * 2.0) * s, alpha(PRETO, 0.0), alpha(PRETO, 0.30 * (1.0 - k as f32 / 12.0)), 2.5 * s, (16.0 + f) * s);
        }
        self.ret(x, TOPO_P, LARG, h, 16.0, guia::PAINEL);
    }
    /// A foto redonda, com a bolinha de quem está online no canto de baixo.
    #[allow(clippy::too_many_arguments)]
    fn retrato_redondo(&mut self, p: &Pessoa, i: usize, x: f32, cy: f32, d: f32, fundo: Color, bolinha: bool) {
        let s = self.r.s;
        let fatia = self.ui.social.fotos.get(i).copied().unwrap_or(-1);
        if fatia >= 0 {
            self.list.icon(x * s, (cy - d * 0.5) * s, d * s, d * s, fatia as u32, d * 0.5 * s);
        } else {
            self.ret(x, cy - d * 0.5, d, d, d * 0.5, argb(0xff4c4c4c));
            let l: String = p.gamertag.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
            if d > 100.0 {
                let w = self.mede(M40, &l) * 1.6;
                self.menor(M40, 1.6, x + (d - w) * 0.5, cy, &l, d, BRANCO);
            } else {
                let w = self.mede(S26, &l);
                self.fala(S26, x + (d - w) * 0.5, cy, &l, BRANCO);
            }
        }
        if bolinha && p.online {
            let (cx, cy, r) = (x + d * 0.86, cy + d * 0.36, d * 0.13);
            self.ret(cx - r - 3.0, cy - r - 3.0, r * 2.0 + 6.0, r * 2.0 + 6.0, r + 3.0, fundo);
            self.ret(cx - r, cy - r, r * 2.0, r * 2.0, r, ONLINE);
        }
    }
    /// O nome de alguém, na letra dos títulos mas com o alfabeto inteiro.
    fn nome(&mut self, x: f32, cy: f32, t: &str, max: f32) { self.menor(M40, 0.9, x, cy, t, max, BRANCO); }
}

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn conversas(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        aba_atras(t, lib, w, h);
        let n = niveis(ui).max(1) as usize;
        let p = &ui.xbox.pilha;
        let chega = if ui.motion.reduced || !p.entra { 1.0 } else { let x = trecho(p.t, 0.0, 0.18); 1.0 - (1.0 - x) * (1.0 - x) };
        for k in 0..n {
            let ultimo = k + 1 == n;
            let v = if ultimo { chega } else { 1.0 };
            // O que fica atrás escurece, cada vez um pouco mais.
            let (ax, ay, ah) = if k == 0 { (guia::GX, 32.0, t.r.h - 64.0) } else { (XS[k - 1], TOPO_P, t.r.h) };
            t.ret(ax, ay, LARG, ah, 16.0, alpha(PRETO, 0.50 * v));
            crate::layout::alvos_cobrir();
            let at = t.list.mark();
            let x = XS[k.min(2)];
            t.folha(x);
            match (k, ui.social.no_chat) {
                (0, _) => lista(t, x, ultimo),
                (1, true) => conversa(t, x, ultimo),
                _ => acoes(t, x),
            }
            if v < 1.0 { t.list.shift_fade(at, (v - 1.0) * 75.0 * t.r.s, 0.0, v); }
        }
        if ui.keyboard.is_none() { ao_lado(t, XS[n.min(3) - 1] + LARG + 48.0); }
    });
    if let Some(v) = &ui.social.visor { casa::visor(list, atlas, fonts, ui, v, w, h, r.s); }
}

/// Os botões que não estão à vista no painel, do lado dele.
fn ao_lado(t: &mut Tela, x: f32) {
    let (ui, s) = (t.ui, t.r.s);
    if ui.social.menu.is_some() || x + 300.0 > t.r.w { return; }
    let f = t.letra(R26);
    let mut cy = 191.0;
    for parte in casa::dicas(ui, false).split("   ").filter(|d| !d.is_empty() && !["[A]", "[B]", "[DPAD]", "[LT]"].iter().any(|b| d.starts_with(b))) {
        if parte.starts_with("[X]") && ui.social.no_chat { continue; }
        t.list.prompt(f, ui, x * s, cy * s - f.line_height * 0.5, parte, BRANCO);
        cy += 52.0;
    }
}

fn lista(t: &mut Tela, x: f32, ativa: bool) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    let (titulo, sub) = cabeca(ui);
    let marca = match so.aba { ABA_DISCORD => Some(guia::DISCORD), ABA_WHATSAPP => Some(guia::ZAP), _ => None };
    let tx = if let Some(g) = marca { t.fino(g, x + 62.0, 96.0, 74.0, BRANCO); x + 121.0 } else { x + 32.0 };
    t.fala(T36, tx, 76.0, titulo, BRANCO);
    t.fala_ate(R26, tx, 118.0, &sub, x + LARG - 24.0 - tx, CINZA_P);
    if sem_conta(ui) { entrar(t, x); return; }

    let linhas = linhas(ui);
    let topo = topo_da_lista(ui);
    if !linhas.iter().any(|l| matches!(l, Linha::Pessoa(_))) {
        t.corrido(R26, x + 32.0, topo + 56.0, vazio(ui), LARG - 64.0, 6, CINZA_P);
        return;
    }
    let (alto, fonts, atlas, r) = (t.r.h, t.fonts, t.atlas, t.r);
    t.list.set_clip_band((topo - 12.0) * s, (alto + 40.0) * s);
    t.list.clipped(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        let mut y = topo - ui.xbox.pilha.rola.agora(0.18);
        for l in linhas {
            let h = match l { Linha::Titulo(_) => CABECALHO, _ => LINHA };
            if y + h >= topo - 20.0 && y <= alto {
                match l {
                    Linha::Titulo(nome) => { t.fala(R26, x + 32.0, y + 36.0, nome, BRANCO); }
                    Linha::Pessoa(i) => uma_pessoa(t, x, y, i, ativa),
                }
            }
            y += h;
        }
    });
}

fn uma_pessoa(t: &mut Tela, x: f32, y: f32, i: usize, ativa: bool) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    let foco = ativa && i == so.sel;
    if foco { t.foco_do_guia(x + 10.0, y + 2.0, LARG - 20.0, LINHA - 4.0); }
    let cy = y + LINHA * 0.5;
    let (fx, tx, fim) = (x + 31.0, x + 120.0, x + LARG - 32.0);
    if let Some(p) = so.linhas().get(i) {
        match p.xuid.as_str() {
            "voltar" => t.fino(icon::BACK, fx + 36.0, cy, 34.0, BRANCO),
            c if c.starts_with("v:") => t.fino(icon::VOLUME, fx + 36.0, cy, 34.0, BRANCO),
            _ => t.retrato_redondo(p, i, fx, cy, 72.0, if foco { argb(0xff454545) } else { guia::PAINEL }, true),
        }
        let cabe = fim - tx - if p.nao_lida { 26.0 } else { 0.0 };
        let com_ultima = !p.ultima.is_empty() && (so.no_guia == Some(DoGuia::Conversas) || so.servico().is_some() && (so.aba == ABA_WHATSAPP || p.nao_lida));
        let sub = if com_ultima { p.ultima.lines().next().unwrap_or("") } else { p.presenca.as_str() };
        let k = if p.nao_lida { S26 } else { R26 };
        if sub.is_empty() { t.fala_ate(k, tx, cy, &p.gamertag, cabe, BRANCO); } else {
            t.fala_ate(k, tx, cy - 16.0, &p.gamertag, cabe, BRANCO);
            t.fala_ate(R26, tx, cy + 17.0, sub, cabe, if p.nao_lida { BRANCO } else { CINZA_P });
        }
        if p.nao_lida { t.ret(fim - 12.0, cy - 6.0, 12.0, 12.0, 6.0, ONLINE); }
    } else if let Some(c) = so.retrato.convites.get(i - so.linhas().len()) {
        t.ret(fx, cy - 36.0, 72.0, 72.0, 36.0, argb(0xff4c4c4c));
        t.fino(if c.party { FONE } else { CONTROLE }, fx + 36.0, cy, 36.0, BRANCO);
        t.fala_ate(R26, tx, cy - 16.0, &c.de, fim - tx, BRANCO);
        let que = if c.party { "Convite para o grupo".to_string() } else if c.jogo.is_empty() { "Convite para jogar".to_string() } else { format!("Convite para {}", c.jogo) };
        t.fala_ate(R26, tx, cy + 17.0, &que, fim - tx, CINZA_P);
    }
    if ativa { t.list.alvo_clique((x + 10.0) * s, y * s, (LARG - 20.0) * s, LINHA * s, foco, |ui, i| ui.social.sel = i, i); }
}

/// A entrada do serviço: o código para o celular, ou o convite para pedir um.
fn entrar(t: &mut Tela, x: f32) {
    let (ui, s) = (t.ui, t.r.s);
    let Some(d) = ui.social.servico() else { return };
    let zap = ui.social.aba == ABA_WHATSAPP;
    let (tx, larg) = (x + 32.0, LARG - 64.0);
    let mut y = 206.0;
    match &d.estado {
        Entrada::Qr if d.qr_lado > 0 => {
            // Quadrado branco com margem de 4 módulos, como a norma pede, e módulos inteiros.
            let n = d.qr_lado + 8;
            let m = (400.0 * s / n as f32).floor().max(1.0);
            let lado = m * n as f32;
            let (qx, qy) = (((x + LARG * 0.5) * s - lado * 0.5).round(), (184.0 * s).round());
            t.list.rect(qx, qy, lado, lado, BRANCO, 12.0 * s);
            for (i, _) in d.qr.iter().enumerate().filter(|(_, e)| **e) {
                t.list.rect(qx + (i % d.qr_lado + 4) as f32 * m, qy + (i / d.qr_lado + 4) as f32 * m, m, m, PRETO, 0.0);
            }
            y = 184.0 + lado / s + 44.0;
            t.fala(S26, tx, y, "Entre com o celular", BRANCO);
            y += 44.0;
            let passos = if zap {
                ["1. Abra o WhatsApp no celular.", "2. Em Configurações, toque em Dispositivos conectados.", "3. Toque em Conectar dispositivo e aponte para o código."]
            } else {
                ["1. Abra o Discord no celular.", "2. Toque na sua foto e em \"Escanear código QR\".", "3. Aponte para o código e toque em Entrar."]
            };
            for p in passos { y = t.corrido(R26, tx, y, p, larg, 3, CINZA_P) + 8.0; }
        }
        Entrada::Desconectado => {
            y = t.corrido(R26, tx, y, if zap { "Suas conversas e grupos no guia. Este PC entra como um aparelho conectado, com um código lido pelo WhatsApp do celular." } else { "Suas conversas, grupos e servidores no guia. A entrada é com um código lido pelo Discord do celular." }, larg, 6, CINZA_P) + 6.0;
            if !d.aviso.is_empty() { y = t.corrido(R26, tx, y, &d.aviso, larg, 3, argb(0xffffd34d)) + 6.0; }
            t.foco_do_guia(x + 10.0, y, LARG - 20.0, 72.0);
            t.fala(R26, tx, y + 36.0, "Entrar com o celular", BRANCO);
            t.list.alvo_foco((x + 10.0) * s, y * s, (LARG - 20.0) * s, 72.0 * s, true, |_, _| {}, 0);
        }
        Entrada::Confirme(nome) => {
            t.fala_ate(S26, tx, y, &format!("Olá, {nome}"), larg, BRANCO);
            t.corrido(R26, tx, y + 44.0, "Toque em Entrar no celular para terminar.", larg, 3, CINZA_P);
        }
        Entrada::Gerando => { t.fala(R26, tx, y, "Gerando o código…", CINZA_P); }
        _ => { t.corrido(R26, tx, y, if zap { "Conectando ao WhatsApp… na primeira vez, o histórico demora um pouco." } else { "Conectando ao Discord…" }, larg, 4, CINZA_P); }
    }
}

/* ------------------------------------------------------------------ */
/* A conversa                                                          */
/* ------------------------------------------------------------------ */

/// A cor dos balões de quem escreve para a pessoa. (No console é a que o outro escolheu no
/// perfil, que o Xbox não conta; aqui é a do serviço.)
fn cor_recebida(aba: usize) -> Color {
    match aba { ABA_DISCORD => argb(0xff4752c4), ABA_WHATSAPP => argb(0xff0b6b5d), _ => argb(0xff0b6a35) }
}

/// Um balão medido: o texto quebrado, as partes de cima e o tamanho.
struct Balao<'a> { m: &'a Mensagem, linhas: Vec<String>, autor: bool, cita: bool, arte: Option<u32>, solta: bool, w: f32, h: f32 }

const LADO_FOTO: f32 = 268.0;

fn balao<'a>(t: &mut Tela, m: &'a Mensagem, grupo: bool) -> Balao<'a> {
    let arte = t.ui.social.imagens.get(&m.imagem).copied().filter(|f| !m.imagem.is_empty() && *f >= 0).map(|f| f as u32);
    let quadro = m.video || (m.foto && arte.is_some());
    let solta = !quadro && arte.is_some();
    let texto = if quadro { m.legenda.as_str() } else if solta { "" } else { m.texto.as_str() };
    let f = t.letra(R26);
    // Só emoji, que a letra não tem, não vira um balão vazio.
    let texto = if !quadro && !solta && !texto.chars().any(|c| !c.is_whitespace() && f.has(c)) { "(emoji ou figurinha)" } else { texto };
    let mut linhas = Vec::new();
    let cabe = if quadro { LADO_FOTO } else { BALAO_MAX - 40.0 };
    if !texto.trim().is_empty() { casa::quebrar(f, texto, cabe * t.fonts.ps5_escala, |l| linhas.push(l.to_string())); }
    let autor = grupo && !m.minha && !m.autor.is_empty();
    let cita = !m.cita_texto.is_empty() && !solta;
    let mut w = linhas.iter().map(|l| t.mede(R26, l)).fold(0.0f32, f32::max);
    if autor { w = w.max(t.mede(R20, &m.autor)); }
    if cita { w = w.max((t.mede(R20, m.cita_texto.lines().next().unwrap_or("")) + 24.0).max(t.mede(R20, &m.cita_autor) + 24.0)); }
    if quadro { w = LADO_FOTO; }
    let w = w.min(BALAO_MAX - 40.0) + 40.0;
    let mut h = 34.0 * linhas.len() as f32 + 33.0;
    if autor { h += 28.0; }
    if cita { h += 72.0; }
    if quadro { h += LADO_FOTO - if linhas.is_empty() { 5.0 } else { -10.0 }; }
    if solta { return Balao { m, linhas, autor: false, cita: false, arte, solta, w: 170.0, h: 170.0 }; }
    Balao { m, linhas, autor, cita, arte, solta, w, h: h.max(64.0) }
}

fn desenha_balao(t: &mut Tela, b: &Balao, x: f32, y: f32, cor: Color) {
    let s = t.r.s;
    if b.solta {
        if let Some(f) = b.arte { t.list.icon(x * s, y * s, b.w * s, b.h * s, f, 12.0 * s); }
        return;
    }
    let (cor, cx, cy) = if b.m.minha { (MINHA, x + b.w - 12.0, y) } else { (cor, x, y + b.h - 12.0) };
    t.ret(x, y, b.w, b.h, 12.0, cor);
    // O canto que aponta para quem falou é vivo.
    t.ret(cx, cy, 12.0, 12.0, 0.0, cor);
    let (tx, cabe) = (x + 20.0, b.w - 40.0);
    let mut cy = y + 34.0;
    if b.autor { t.fala_ate(R20, tx, cy - 5.0, &b.m.autor, cabe, argb(0xffd8d8d8)); cy += 28.0; }
    if b.cita {
        t.ret(tx, cy - 17.0, cabe, 62.0, 4.0, alpha(PRETO, 0.28));
        t.ret(tx, cy - 17.0, 4.0, 62.0, 0.0, alpha(BRANCO, 0.7));
        t.fala_ate(R20, tx + 14.0, cy, &b.m.cita_autor, cabe - 24.0, BRANCO);
        t.fala_ate(R20, tx + 14.0, cy + 27.0, b.m.cita_texto.lines().next().unwrap_or(""), cabe - 24.0, argb(0xffd0d0d0));
        cy += 72.0;
    }
    if b.m.video || b.m.foto {
        let fy = cy - 14.0;
        match b.arte {
            Some(f) => t.list.icon(tx * s, fy * s, LADO_FOTO * s, LADO_FOTO * s, f, 0.0),
            None => t.ret(tx, fy, LADO_FOTO, LADO_FOTO, 0.0, argb(0xff161616)),
        }
        if b.m.video {
            let (mx, my) = (tx + LADO_FOTO * 0.5, fy + LADO_FOTO * 0.5);
            t.ret(mx - 16.0, my - 16.0, 32.0, 32.0, 16.0, argb(0xf0101010));
            t.fino(icon::PLAY, mx + 1.0, my, 18.0, BRANCO);
        }
        cy = fy + LADO_FOTO + 24.0;
    }
    for l in &b.linhas { t.fala(R26, tx, cy, l, BRANCO); cy += 34.0; }
}

fn conversa(t: &mut Tela, x: f32, ativa: bool) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    let Some(p) = so.selecionada() else { return };
    t.retrato_redondo(p, so.sel, x + 34.0, 98.0, 68.0, guia::PAINEL, true);
    t.nome(x + 121.0, 81.0, &p.gamertag, LARG - 150.0);
    // No WhatsApp a conversa aberta diz "digitando..." ou quando a pessoa foi vista.
    let zap = &so.whatsapp;
    let presenca = if so.aba == ABA_WHATSAPP && zap.conversa_com == p.xuid && !zap.presenca.is_empty() { &zap.presenca } else { &p.presenca };
    t.fala_ate(R26, x + 121.0, 123.0, presenca, LARG - 150.0, CINZA_P);

    /* ---------------- a resposta ---------------- */
    let base = t.r.h;
    let topo_pe = base - PE_P;
    t.ret(x, topo_pe, LARG, PE_P + 20.0, 0.0, argb(0xff292929));
    let (com, mensagens, carregando, enviando) = so.conversa();
    let limite = match so.aba { ABA_DISCORD => crate::discord::LIMITE_MENSAGEM, ABA_WHATSAPP => crate::whatsapp::LIMITE_MENSAGEM, _ => crate::xbox_social::LIMITE_MENSAGEM };
    let conta = format!("{} / {limite}", so.rascunho.chars().count());
    let cw = t.mede(R26, &conta);
    t.fala(R26, x + LARG - 32.0 - cw, base - 231.0, &conta, CINZA_P);
    let para = match &so.respondendo { Some((_, autor, _)) => format!("Responder a {autor}:"), None => "Responder:".into() };
    t.fala_ate(R26, x + 32.0, base - 231.0, &para, LARG - 88.0 - cw, CINZA_P);

    let teclado = ui.keyboard.as_ref().filter(|b| b.target == crate::layout::Typing::Chat);
    let na_caixa = ativa && !so.selecionando && !so.no_mais;
    let fy = base - 192.0;
    if na_caixa { t.foco_do_guia(x + 10.0, fy, LARG - 20.0, 76.0); } else { t.ret(x + 18.0, fy + 8.0, LARG - 36.0, 60.0, 4.0, argb(0xff383838)); }
    let (cy, larg) = (fy + 38.0, LARG - 72.0);
    if enviando {
        t.fala(R26, x + 34.0, cy, "Enviando…", CINZA_P);
    } else if let Some(b) = teclado {
        escrito(t, &so.rascunho, onde_esta(&so.rascunho, b.fim), "", x + 34.0, cy, larg);
    } else if so.rascunho.is_empty() {
        t.fala(R26, x + 34.0, cy, "Escreva uma mensagem", argb(0xff97999b));
    } else {
        t.fala_ate(R26, x + 34.0, cy, &so.rascunho, larg, BRANCO);
    }
    let my = base - 112.0;
    let no_mais = ativa && so.no_mais && !so.selecionando;
    if no_mais { t.foco_do_guia(x + 10.0, my, LARG - 20.0, 72.0); }
    t.fala(R26, x + 32.0, my + 36.0, "Mais", BRANCO);
    if ativa {
        t.list.alvo_foco((x + 10.0) * s, fy * s, (LARG - 20.0) * s, 76.0 * s, na_caixa, |ui, _| (ui.social.selecionando, ui.social.no_mais, ui.social.rolagem) = (false, false, 0), 0);
        t.list.alvo_foco((x + 10.0) * s, my * s, (LARG - 20.0) * s, 72.0 * s, no_mais, |ui, _| (ui.social.selecionando, ui.social.no_mais, ui.social.rolagem) = (false, true, 0), 0);
    }

    /* ---------------- as mensagens ---------------- */
    let meio = x + LARG * 0.5;
    let recado = if com != p.xuid || (carregando && mensagens.is_empty()) { "Carregando a conversa…" } else if mensagens.is_empty() { "Nenhuma mensagem ainda. Diga oi!" } else { "" };
    if !recado.is_empty() {
        let w = t.mede(R20, recado);
        t.fala(R20, meio - w * 0.5, topo_pe - 40.0, recado, CINZA_P);
        return;
    }
    let grupo = p.xuid.starts_with("c:") || p.presenca.starts_with("Grupo");
    let (atlas, fonts, r) = (t.atlas, t.fonts, t.r);
    let topo = 152.0;
    t.list.set_clip_band(topo * s, topo_pe * s);
    t.list.clipped(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        let escolhe = ativa && so.selecionando;
        // `resto` é quantas mensagens novas já saíram por baixo, com fração: a lista desliza.
        let mut resto = ui.motion.chat.get(if so.selecionando { so.rolagem.saturating_sub(1) as f32 } else { 0.0 }).max(0.0);
        let mut y = topo_pe - 24.0;
        let total = mensagens.len();
        for (k, m) in mensagens.iter().rev().enumerate() {
            if y < topo - 60.0 { break; }
            let b = balao(t, m, grupo);
            // A hora vai em cima da primeira de cada minuto; a entrega, embaixo da última minha.
            let hora = !m.hora.is_empty() && mensagens.get((total - 1 - k).wrapping_sub(1)).is_none_or(|a| a.hora != m.hora);
            let entrega = if k == 0 && m.minha { ["", "Enviada", "Entregue", "Lida"][m.estado.min(3) as usize] } else { "" };
            let alto = b.h + if hora { 53.0 } else { 14.0 } + if entrega.is_empty() { 0.0 } else { 26.0 };
            let sai = resto.min(1.0);
            y += sai * alto;
            resto -= sai;
            let at = t.list.mark();
            if !entrega.is_empty() {
                let w = t.mede(R20, entrega);
                t.fala(R20, x + 506.0 - w, y - 4.0, entrega, CINZA_P);
                y -= 26.0;
            }
            y -= b.h;
            let bx = if m.minha { x + 506.0 - b.w } else { x + 34.0 };
            desenha_balao(t, &b, bx, y, cor_recebida(so.aba));
            let foco = escolhe && k == so.rolagem;
            if escolhe && !foco { t.list.shift_fade(at, 0.0, 0.0, 0.45); }
            if foco { t.borda(bx, y, b.w, b.h, 6.0, 12.0); }
            if ativa && y > topo && y + b.h <= topo_pe {
                t.list.alvo_clique(bx * s, y * s, b.w * s, b.h * s, foco, |ui, i| (ui.social.selecionando, ui.social.no_mais, ui.social.rolagem) = (true, false, i), k);
            }
            if hora {
                let w = t.mede(R20, &m.hora);
                t.fala(R20, meio - w * 0.5, y - 23.0, &m.hora, CINZA_P);
                y -= 53.0;
            } else {
                y -= 14.0;
            }
        }
    });
}

/* ------------------------------------------------------------------ */
/* O perfil da pessoa, com as ações                                    */
/* ------------------------------------------------------------------ */

/// Como o console chama cada ação: lá a party é o grupo.
fn na_letra_do_console(item: &ItemMenu) -> &str {
    match item.acao {
        Acao::Abrir if item.rotulo == "Conversar" => "Enviar mensagem",
        Acao::PartyCriar | Acao::PartyConvidar => "Convidar para um grupo",
        Acao::PartyEntrar => "Entrar no grupo",
        Acao::PartySair => "Sair do grupo",
        Acao::BuscarAmigo => "Encontrar alguém",
        _ => &item.rotulo,
    }
}

fn acoes(t: &mut Tela, x: f32) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    let Some(m) = so.menu.as_ref() else { return };
    let mut y = 146.0;
    // Na conversa a pessoa já está no painel de trás: aqui só o que dá para fazer.
    match so.selecionada().filter(|p| !so.no_chat && p.xuid != "voltar") {
        Some(p) => {
            t.nome(x + 32.0, 75.0, &p.gamertag, LARG - 64.0);
            t.fala_ate(R26, x + 32.0, 117.0, &p.presenca, LARG - 64.0, CINZA_P);
            t.retrato_redondo(p, so.sel, x + 170.0, 273.0, 200.0, guia::PAINEL, false);
            y = 428.0;
        }
        None => t.nome(x + 32.0, 75.0, if so.no_chat { "Mais" } else { &m.titulo }, LARG - 64.0),
    }
    for (i, item) in m.itens.iter().enumerate() {
        let foco = i == m.sel;
        if foco { t.foco_do_guia(x + 10.0, y, LARG - 20.0, 72.0); }
        let nome = if foco && item.perigo && m.armado { "Aperte A de novo para confirmar" } else { na_letra_do_console(item) };
        t.fala_ate(R26, x + 32.0, y + 36.0, nome, LARG - 64.0, BRANCO);
        t.list.alvo_foco((x + 10.0) * s, y * s, (LARG - 20.0) * s, 72.0 * s, foco, |ui, i| if let Some(m) = ui.social.menu.as_mut() {
            if m.sel != i { m.armado = false; }
            m.sel = i;
        }, i);
        y += 72.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn com_amigos() -> UiState {
        let mut u = UiState::default();
        u.tema = crate::temas::Tema::Xbox;
        for (n, online, ultima) in [("Ana", false, "oi"), ("Bia", true, ""), ("Caio", true, "valeu")] {
            u.social.retrato.amigos.push(Pessoa { xuid: n.into(), gamertag: n.into(), online, ultima: ultima.into(), ..Default::default() });
        }
        u.screen = Screen::Social;
        u
    }

    #[test]
    fn a_lista_das_conversas_pula_quem_nunca_falou() {
        let mut u = com_amigos();
        u.social.no_guia = Some(DoGuia::Conversas);
        assert_eq!(u.social.na_lista(), [0, 2]);
        u.social.andar(0, 1);
        assert_eq!(u.social.sel, 2);
        u.social.andar(0, 5);
        assert_eq!(u.social.sel, 2);
        u.social.andar(9, 0);
        assert_eq!(u.social.sel, 0);
    }

    #[test]
    fn os_amigos_vem_com_os_online_antes() {
        let mut u = com_amigos();
        u.social.no_guia = Some(DoGuia::Amigos);
        assert_eq!(u.social.na_lista(), [1, 2, 0]);
        let titulos: Vec<_> = linhas(&u).iter().filter_map(|l| match l { Linha::Titulo(t) => Some(*t), _ => None }).collect();
        assert_eq!(titulos, ["Online", "Offline"]);
        // Fora do guia a ordem é a da tela de amigos.
        u.social.no_guia = None;
        assert_eq!(u.social.na_lista(), [0, 1, 2]);
        assert!(!na_pilha(&u));
    }

    #[test]
    fn cada_painel_e_um_nivel_e_os_titulos_estao_no_atlas() {
        let mut u = com_amigos();
        u.social.no_guia = Some(DoGuia::Conversas);
        assert_eq!(niveis(&u), 1);
        u.social.no_chat = true;
        assert_eq!(niveis(&u), 2);
        u.social.menu = Some(crate::xbox_social::Menu { titulo: String::new(), itens: Vec::new(), sel: 0, armado: false });
        assert_eq!(niveis(&u), 3);
        for aba in 0..5 {
            for g in [DoGuia::Conversas, DoGuia::Nova, DoGuia::Amigos, DoGuia::Outra] {
                (u.social.aba, u.social.no_guia) = (aba, Some(g));
                for c in cabeca(&u).0.chars() { assert!(DO_TITULO.contains(c), "{c}"); }
            }
        }
    }
}
