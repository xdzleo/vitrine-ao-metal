//! Os amigos no tema Xbox Series: a aba "Social" do perfil, com a mesma faixa e a mesma lista à
//! esquerda (`xbox_perfil.rs`), as pessoas em cartões e a conversa do lado.
//!
//! O que cada aperto faz continua sendo do laço (`social_input`); a conversa por dentro é a de
//! `social_screen.rs`, nas cores do tema.

use super::{conta::faixa, *};
use crate::{
    social_screen as casa,
    xbox_social::{ABA_DISCORD, ABA_WHATSAPP, ABAS},
};

const FUNDO_A: Color = argb(0xff252525);
const CARTAO_COR: Color = argb(0xff373737);
const SUAVE: Color = argb(0xffc3c3c3);
/// A coluna das pessoas.
const LX: f32 = 527.0;
const LW: f32 = 500.0;
const LY: f32 = 164.0;
const LH: f32 = 100.0;
const LP: f32 = 112.0;
/// A conversa.
const PX: f32 = 1051.0;
/// Onde as colunas acabam: embaixo delas ficam as dicas.
const PE_A: f32 = 940.0;

/// Os nomes da lista da esquerda.
const ITENS: [&str; ABAS.len()] = ["Amigos", "Pedidos e convites", "Adicionar um amigo", "Discord", "WhatsApp"];

#[allow(clippy::too_many_arguments)]
pub fn amigos(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    let s = r.s;
    let (px, pw) = (PX * s, (r.w - 66.0 - PX) * s);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_A, 0.0);
        let at = t.list.mark();
        pessoas(t);
        t.list.rect(px, LY * s, pw, (PE_A - LY) * s, argb(0xff1b1b1b), 6.0 * s);
        t.chega(at);
        trilho(t);
        faixa(t, false, true);
    });
    casa::painel(list, theme, atlas, fonts, ui, px, LY * s, pw, (PE_A - LY) * s, s);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        let ombro = if ui.social.no_chat || ui.social.menu.is_some() { "" } else { "   [RB] Jogos" };
        t.dica(&format!("{}{ombro}", casa::dicas(ui, false)));
    });
    casa::por_cima_da_lista(list, atlas, fonts, ui, w, h, s, false);
    avisos::acoes(list, atlas, fonts, ui, w, h);
}

fn trilho(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    t.ret(486.0, 130.0, 1.0, t.r.h - 130.0, 0.0, argb(0xff7e7e7e));
    for (i, nome) in ITENS.iter().enumerate() {
        let cy = 224.0 + 64.0 * i as f32;
        if i == so.aba {
            t.ret(0.0, cy - 34.0, 478.0, 64.0, 0.0, if so.na_trilha { argb(0xff454545) } else { argb(0xff313131) });
            t.ret(478.0, cy - 34.0, 8.0, 64.0, 0.0, FOCO);
            if so.na_trilha { t.borda(8.0, cy - 26.0, 462.0, 48.0, 8.0, 3.0); }
        }
        t.fala_ate(R26, 111.0, cy, nome, 300.0, BRANCO);
        let novas = |l: &[crate::xbox_social::Pessoa]| l.iter().filter(|p| p.nao_lida).count();
        let n = match i {
            0 => novas(&so.retrato.amigos),
            1 => so.retrato.pedidos.len() + so.retrato.convites.len(),
            ABA_DISCORD => novas(&so.discord.lista),
            ABA_WHATSAPP => novas(&so.whatsapp.lista),
            _ => 0,
        };
        t.selo(440.0, cy, n);
        // O mouse anda como o direcional, que é quem pede a lista nova.
        let passo = if so.na_trilha { (0, i as i32 - so.aba as i32) } else { (-1, 0) };
        t.list.alvo_andar(0.0, (cy - 32.0) * s, 478.0 * s, 64.0 * s, passo.0, passo.1);
    }
    let (resumo, aviso) = casa::resumo(ui);
    for (n, l) in t.quebra(R20, &resumo, 340.0, 4).iter().enumerate() { t.fala(R20, 111.0, 900.0 + 27.0 * n as f32, l, if aviso { argb(0xfff2c84b) } else { APAGADO }); }
}

fn pessoas(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let so = &ui.social;
    let total = so.total();
    if total == 0 { t.corrido(R26, LX, 192.0, casa::vazio(ui), LW, 6, SUAVE); return; }
    let na_lista = !so.no_chat && !so.na_trilha;
    let cabem = ((PE_A + LP - LH - LY) / LP).floor().max(1.0);
    // A pessoa em foco fica no meio; nas pontas a lista encosta.
    let janela = (ui.motion.social_sel.get(so.sel as f32) - (cabem / 2.0).floor()).clamp(0.0, (total as f32 - cabem).max(0.0));
    let mut anel = None;
    for i in janela.floor() as usize..total {
        let y = LY + (i as f32 - janela) * LP;
        if y > PE_A { break; }
        // A que passa da beira some antes de encostar na faixa ou nas dicas.
        let v = (1.0 - (LY - y).max(y + LH - PE_A).max(0.0) / (LH * 0.6)).clamp(0.0, 1.0);
        if v <= 0.0 { continue; }
        let at = t.list.mark();
        let foco = i == so.sel;
        t.ret(LX, y, LW, LH, 6.0, if foco { argb(0xff4a4a4a) } else { CARTAO_COR });
        if foco && na_lista { anel = Some(y); }
        t.list.alvo_clique(LX * s, y * s, LW * s, LH * s, foco && na_lista, |ui, i| {
            ui.social.sel = i;
            (ui.social.na_trilha, ui.social.no_chat, ui.social.selecionando) = (false, false, false);
        }, i);
        if let Some(p) = so.linhas().get(i) {
            let fatia = so.fotos.get(i).copied().unwrap_or(-1);
            let (x, cy, d) = (LX + 18.0, y + LH * 0.5, 64.0);
            if fatia >= 0 { t.list.icon(x * s, (cy - d * 0.5) * s, d * s, d * s, fatia as u32, d * 0.5 * s); } else {
                t.ret(x, cy - d * 0.5, d, d, d * 0.5, argb(0xff5a5a5a));
                let l: String = p.gamertag.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
                let w = t.mede(S26, &l);
                t.fala(S26, x + (d - w) * 0.5, cy, &l, BRANCO);
            }
            if p.online {
                t.ret(x + d - 20.0, cy + d * 0.5 - 20.0, 22.0, 22.0, 11.0, if foco { argb(0xff4a4a4a) } else { CARTAO_COR });
                t.ret(x + d - 16.0, cy + d * 0.5 - 16.0, 14.0, 14.0, 7.0, argb(0xff6ccb5f));
            }
            let larg = LW - 100.0 - 24.0 - if p.nao_lida { 28.0 } else { 0.0 };
            let ultima = !p.ultima.is_empty() && (p.nao_lida || so.aba == ABA_WHATSAPP);
            t.fala_ate(if p.nao_lida { S26 } else { R26 }, LX + 100.0, y + 34.0, &p.gamertag, larg, BRANCO);
            t.fala_ate(R20, LX + 100.0, y + 67.0, if ultima { &p.ultima } else { &p.presenca }, larg, if p.nao_lida { BRANCO } else { SUAVE });
            if p.nao_lida { t.ret(LX + LW - 34.0, cy - 7.0, 14.0, 14.0, 7.0, argb(0xff6ccb5f)); }
        } else if let Some(c) = so.retrato.convites.get(i - so.linhas().len()) {
            t.ret(LX + 18.0, y + 18.0, 64.0, 64.0, 32.0, argb(0xff5a5a5a));
            t.fino(if c.party { FONE } else { CONTROLE }, LX + 50.0, y + 50.0, 32.0, BRANCO);
            let nome = if c.party { "Convite para party".to_string() } else if c.jogo.is_empty() { "Convite para jogar".to_string() } else { format!("Convite: {}", c.jogo) };
            t.fala_ate(R26, LX + 100.0, y + 34.0, &nome, LW - 124.0, BRANCO);
            t.fala_ate(R20, LX + 100.0, y + 67.0, &format!("de {}", c.de), LW - 124.0, SUAVE);
        }
        if v < 1.0 { t.list.shift_fade(at, 0.0, 0.0, v); }
    }
    if let Some(y) = anel { t.borda(LX, y, LW, LH, 8.0, 6.0); }
}

/// O ombro direito: a aba dos jogos do mesmo perfil, e o B dela sai para o mesmo lugar.
pub fn para_os_jogos(ui: &mut UiState) {
    let volta = ui.social.voltar.take().unwrap_or((Screen::Console, Page::Home));
    ui.perfil.abrir(volta);
    ui.screen = Screen::Perfil;
}
