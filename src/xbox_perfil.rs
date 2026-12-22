//! O perfil do tema Xbox Series: a faixa da cor da pessoa no alto, a lista à esquerda e um
//! cartão por jogo com as conquistas dele, medido de uma captura de 1920×1080 do console.
//! O A num jogo abre as conquistas no painel do guia, como lá.
//!
//! Os dados, o que está aberto e o que cada pedido faz são os de `perfil_screen.rs`; daqui
//! saem o desenho e o caminho do foco.

use super::{
    config::ENTRELINHA,
    guia::{painel_de_conquistas, Capa, Conquistas, UmaConquista, TACA},
    *,
};
use crate::{
    perfil::Jogo,
    perfil_screen::{milhar, Entrada, Pedido, ABA_RECENTES},
    ps5ish::D48,
};

const FAIXA: f32 = 130.0;
const FAIXA_COR: Color = argb(0xff0d420f);
const FUNDO_P: Color = argb(0xff252525);
const LINHA_DO_TRILHO: f32 = 486.0;
const CX: f32 = 553.0;
const CY: f32 = 164.0;
const CW: f32 = 1301.0;
const CH: f32 = 200.0;
const PASSO_C: f32 = 216.0;
const CARTAO_COR: Color = argb(0xff373737);
const SUAVE: Color = argb(0xffc3c3c3);
const ITENS: [&str; 3] = ["Conquistas", "RetroAchievements", "Conquistas recentes"];

#[derive(Clone, Debug)]
pub struct Conta {
    /// O foco está na lista da esquerda.
    trilho: bool,
    dentro: bool,
    rola: Corrida,
    /// O painel das conquistas de um jogo, chegando.
    painel: Corrida,
}

impl Default for Conta {
    fn default() -> Self { Conta { trilho: false, dentro: false, rola: Corrida::em(0.0), painel: Corrida::em(0.0) } }
}

pub(super) fn marca(ui: &UiState) -> u64 {
    if ui.screen != Screen::Perfil { return 0; }
    let p = &ui.perfil;
    mistura(&[ui.xbox.perfil.trilho as u64, p.aba as u64, p.sel[p.aba.min(2)] as u64, p.jogo.map_or(0, |j| j as u64 + 1), p.sel_conquista as u64])
}

fn quantos(ui: &UiState) -> usize { if ui.perfil.aba == ABA_RECENTES { ui.perfil.recentes.len() } else { ui.perfil.jogos().len() } }

/// Sem nenhum cartão, só há a lista da esquerda.
fn no_trilho(ui: &UiState) -> bool { ui.xbox.perfil.trilho || quantos(ui) == 0 }

pub fn entrada(ui: &mut UiState, p: &crate::Pending) -> Pedido {
    let e = Entrada { up: p.up, down: p.down, left: p.left, right: p.right, accept: p.accept, back: p.back, atualizar: p.favorite, ..Default::default() };
    if ui.perfil.jogo.is_some() {
        // Os gatilhos pulam uma tela da lista.
        return ui.perfil.entrada(Entrada { left: e.left + p.filter_prev as u32 + p.pagina_cima, right: e.right + p.filter_next as u32 + p.pagina_baixo, ..e });
    }
    if p.tab_prev {
        // A aba do lado, a dos amigos: o B dela sai para onde o daqui sairia.
        ui.social.no_guia = None;
        ui.social.voltar = Some(ui.perfil.voltar.take().unwrap_or((Screen::Console, Page::Home)));
        ui.social.no_chat = false;
        ui.social.recusar_armado.clear();
        ui.screen = Screen::Social;
        return Pedido::Nada;
    }
    if no_trilho(ui) {
        if e.back { return Pedido::Sair; }
        if e.atualizar { return ui.perfil.entrada(Entrada { atualizar: true, ..Default::default() }); }
        ui.perfil.aba = (ui.perfil.aba + e.down as usize).saturating_sub(e.up as usize).min(ITENS.len() - 1);
        // Quem só espera os jogos chegarem começa neles; quem andou pelo trilho fica nele.
        if e.up + e.down + e.left > 0 { ui.xbox.perfil.trilho = true; }
        else if (e.right > 0 || e.accept) && quantos(ui) > 0 { ui.xbox.perfil.trilho = false; }
        return Pedido::Nada;
    }
    if e.left > 0 { ui.xbox.perfil.trilho = true; return Pedido::Nada; }
    ui.perfil.entrada(Entrada { left: p.filter_prev as u32 + p.pagina_cima, right: p.filter_next as u32 + p.pagina_baixo, ..e })
}

pub(super) fn animar(ui: &mut UiState, dt: f32) -> bool {
    if ui.screen != Screen::Perfil {
        // Quem foi aos amigos e voltou acha a tela como deixou.
        if ui.screen != Screen::Social { ui.xbox.perfil = Conta::default(); }
        return false;
    }
    let n = quantos(ui);
    let sel = ui.perfil.sel[ui.perfil.aba.min(2)].min(n.saturating_sub(1)) as f32;
    // O cartão em foco é o segundo da tela, e o último para no fim dela.
    let fim = (CY + PASSO_C * n as f32 - 16.0 - 1000.0).max(0.0);
    let alvo = ((sel - 1.0).max(0.0) * PASSO_C).min(fim);
    let painel = ui.perfil.jogo.is_some() as u8 as f32;
    let c = &mut ui.xbox.perfil;
    let chegou = !std::mem::replace(&mut c.dentro, true);
    if ui.motion.reduced || chegou { (c.rola, c.painel) = (Corrida::em(alvo), Corrida::em(painel)); return false; }
    c.rola.ir(alvo, dt, ROLAR) | c.painel.ir(painel, dt, 0.22)
}

/// A capa do jogo num tamanho que aguente o cartão numa tela 4K.
fn grande(url: &str) -> String { url.replace("?w=256&h=256&", "?w=512&h=512&") }

/// A vaga da capa de um endereço em `ps5_capas`: longe dos números da biblioteca.
pub fn vaga(url: &str) -> u32 {
    url.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) | 0x8000_0000
}

/// As capas dos cartões à vista e de um pouco em volta.
pub fn capas(ui: &UiState) -> Vec<String> {
    if ui.screen != Screen::Perfil || ui.tema != crate::temas::Tema::Xbox || ui.perfil.aba == ABA_RECENTES { return Vec::new(); }
    let sel = ui.perfil.sel[ui.perfil.aba];
    let mut l: Vec<String> = ui.perfil.jogos().iter().skip(sel.saturating_sub(4)).take(12).filter(|j| !j.imagem.is_empty()).map(|j| grande(&j.imagem)).collect();
    l.dedup();
    l
}

/// A capa que já está na placa: a grande, ou o ícone enquanto ela não chega.
fn capa_do(ui: &UiState, url: &str) -> Capa {
    match (ui.ps5_capas.get(&vaga(&grande(url))), ui.perfil.slot(url)) {
        (Some(&f), _) if f >= 0 => Capa::Quadrada(f as u32),
        (_, f) if f >= 0 => Capa::Icone(f as u32),
        _ => Capa::Nenhuma,
    }
}

pub fn perfil(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.rect(0.0, 0.0, w, h, FUNDO_P, 0.0);
        let at = t.list.mark();
        if quantos(ui) == 0 { vazio(t) } else { cartoes(t) }
        t.chega(at);
        trilho(t);
        faixa(t, ui.perfil.aba == 1, false);
        if let Some(j) = ui.perfil.jogo_aberto() { conquistas_do_jogo(t, lib, j); }
    });
}

/// A faixa do alto: a pessoa, os pontos e as abas.
pub(super) fn faixa(t: &mut Tela, retro: bool, social: bool) {
    let (ui, s) = (t.ui, t.r.s);
    let p = ui.perfil.dados.as_deref();
    let retro = retro && p.is_some_and(|p| !p.retro_usuario.is_empty());
    t.ret(0.0, 0.0, t.r.w, FAIXA, 0.0, FAIXA_COR);
    let foto = p.map_or(-1, |p| ui.perfil.slot(&p.avatar));
    if foto >= 0 { t.list.icon(100.0 * s, 35.0 * s, 70.0 * s, 70.0 * s, foto as u32, 35.0 * s); } else { t.avatar(100.0, 35.0, 70.0); }
    let nome = if retro { p.map_or("", |p| p.retro_usuario.as_str()) } else {
        p.map(|p| p.gamertag.as_str()).filter(|n| !n.is_empty()).or(ui.gamertag.as_deref()).unwrap_or("Seu perfil")
    };
    t.fala_ate(R26, 188.0, 54.0, nome, 480.0, BRANCO);
    let pontos = match p {
        Some(p) if retro => p.retro.iter().map(|j| j.gs as u64).sum(),
        Some(p) => p.gamerscore.parse().unwrap_or_else(|_| p.jogos.iter().map(|j| j.gs as u64).sum()),
        None => ui.gamerscore.parse().unwrap_or(0),
    };
    t.ponto(201.5, 90.0, 23.0, retro);
    t.fala(R26, 225.0, 90.0, &milhar(pontos), SUAVE);
    // As abas no meio da tela; a aberta em negrito, com o fio dela embaixo.
    let abas = [("Social", social), ("Jogos", !social)].map(|(n, aberta)| (n, if aberta { S26 } else { R26 }, aberta));
    let larg = abas.map(|a| t.mede(a.1, a.0));
    let mut x = (t.r.w - larg[0] - larg[1] - 41.0) * 0.5;
    for ((nome, k, aberta), w) in abas.into_iter().zip(larg) {
        t.fala(k, x, 84.0, nome, BRANCO);
        if aberta { t.ret(x, 110.0, w, 4.0, 2.0, argb(0xff6ccb5f)); }
        x += w + 41.0;
    }
}

fn trilho(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let foco = no_trilho(ui) && ui.perfil.jogo.is_none();
    t.ret(LINHA_DO_TRILHO, FAIXA, 1.0, t.r.h - FAIXA, 0.0, argb(0xff7e7e7e));
    for (i, nome) in ITENS.iter().enumerate() {
        let cy = 224.0 + 64.0 * i as f32;
        if i == ui.perfil.aba {
            t.ret(0.0, cy - 34.0, 478.0, 64.0, 0.0, if foco { argb(0xff454545) } else { argb(0xff313131) });
            t.ret(478.0, cy - 34.0, 8.0, 64.0, 0.0, FOCO);
            if foco { t.borda(8.0, cy - 26.0, 462.0, 48.0, 8.0, 3.0); }
        }
        t.fala_ate(R26, 111.0, cy, nome, 350.0, BRANCO);
        if ui.perfil.jogo.is_none() {
            t.list.alvo_foco(0.0, (cy - 32.0) * s, 478.0 * s, 64.0 * s, foco && i == ui.perfil.aba, |ui, i| (ui.perfil.aba, ui.xbox.perfil.trilho) = (i, true), i);
        }
    }
    /* ---------------- o download do perfil ---------------- */
    let p = &ui.perfil;
    let fim = 340.0;
    if let Some(pct) = p.pct {
        t.fala_ate(R20, 111.0, 940.0, &format!("Baixando o perfil: {pct}%"), fim, BRANCO);
        t.ret(111.0, 958.0, fim, 4.0, 2.0, argb(0xff616161));
        if pct > 0 { t.ret(111.0, 958.0, (fim * pct.min(100) as f32 / 100.0).max(4.0), 4.0, 2.0, FOCO); }
        t.fala_ate(R20, 111.0, 982.0, &p.etapa, fim, APAGADO);
    } else if !p.etapa.is_empty() {
        for (n, l) in t.quebra(R20, &format!("O perfil não foi atualizado: {}", p.etapa), fim, 3).iter().enumerate() { t.fala(R20, 111.0, 845.0 + 27.0 * n as f32, l, argb(0xfff2c84b)); }
    } else if let Some(d) = p.dados.as_ref().filter(|d| !d.baixado_em.is_empty() && p.aba != ABA_RECENTES) {
        t.fala_ate(R20, 111.0, 982.0, &format!("Atualizado em {}", d.baixado_em), fim, APAGADO);
    }
    if p.pct.is_none() && p.aba != ABA_RECENTES {
        let f = t.letra(R20);
        t.list.prompt(f, ui, 111.0 * s, 940.0 * s - f.line_height * 0.5, "[X] Atualizar", BRANCO);
    }
}

fn vazio(t: &mut Tela) {
    let ui = t.ui;
    let p = &ui.perfil;
    let (titulo, msg) = match (p.aba, p.pct.is_some(), p.dados.as_ref()) {
        (ABA_RECENTES, ..) => ("Nenhuma conquista ainda", "As conquistas que você desbloquear jogando pelo Tungsten aparecem aqui, da mais nova para a mais antiga."),
        (_, true, _) => ("Baixando o seu perfil", "Os jogos aparecem aqui quando terminar."),
        (1, _, Some(d)) if d.retro_usuario.is_empty() => ("Nada para mostrar ainda", "Entre no RetroAchievements (Configurações, Emuladores) e aperte X para trazer seus jogos retrô."),
        (1, ..) => ("Nada para mostrar ainda", "Nenhum jogo com conquista no RetroAchievements ainda."),
        (_, _, None) if ui.gamertag.is_none() => ("Nada para mostrar ainda", "Entre na conta do Xbox ou no RetroAchievements e aperte X para baixar o seu perfil."),
        _ => ("Nada para mostrar ainda", "Aperte X para baixar o seu perfil."),
    };
    t.menor(D48, 0.77, CX, 200.0, titulo, CW, BRANCO);
    t.corrido(R26, CX, 262.0, msg, 1000.0, 3, SUAVE);
}

fn cartoes(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let p = &ui.perfil;
    let n = quantos(ui);
    let sel = p.sel[p.aba].min(n - 1);
    let rola = ui.xbox.perfil.rola.agora(ROLAR);
    let foco = !no_trilho(ui) && p.jogo.is_none();
    let mut anel = None;
    let de = ((rola - 200.0) / PASSO_C).floor().max(0.0) as usize;
    for i in de..n {
        let y = CY + PASSO_C * i as f32 - rola;
        if y > t.r.h { break; }
        if y + CH < FAIXA { continue; }
        let em_foco = foco && i == sel;
        t.ret(CX, y, CW, CH, 6.0, CARTAO_COR);
        if em_foco {
            // A cor da pessoa sobe de leve do pé do cartão em foco.
            t.list.shade((CX + CH) * s, y * s, (CW - CH) * s, CH * s, alpha(VERDE, 0.22), 6.0 * s);
            anel = Some(y);
        }
        if p.aba == ABA_RECENTES { recente(t, &p.recentes[i], y) } else { jogo(t, &p.jogos()[i], y, p.aba == 1) }
        if y > FAIXA - 60.0 && p.jogo.is_none() {
            t.list.alvo_clique(CX * s, y * s, CW * s, CH * s, em_foco, |ui, i| {
                ui.xbox.perfil.trilho = false;
                let aba = ui.perfil.aba.min(2);
                ui.perfil.sel[aba] = i;
            }, i);
        }
    }
    if let Some(y) = anel { t.borda(CX, y, CW, CH, 8.0, 6.0); }
}

fn arte_do_cartao(t: &mut Tela, capa: Capa, y: f32, taca: bool) {
    let s = t.r.s;
    match capa {
        Capa::Quadrada(f) => t.list.cover_fill_em(CX * s, y * s, CH * s, CH * s, f, 6.0 * s, 0.5),
        Capa::Icone(f) => t.list.icon(CX * s, y * s, CH * s, CH * s, f, 6.0 * s),
        _ => {
            t.ret(CX, y, CH, CH, 6.0, VAZIO);
            t.fino(if taca { TACA } else { CONTROLE }, CX + CH * 0.5, y + CH * 0.5, 64.0, APAGADO);
        }
    }
}

fn jogo(t: &mut Tela, j: &Jogo, y: f32, retro: bool) {
    let (x, fim) = (780.0, 1822.0);
    arte_do_cartao(t, capa_do(t.ui, &j.imagem), y, false);
    t.fala_ate(S26, x, y + 47.0, &j.nome, fim - x, BRANCO);
    t.fino(TACA, 792.5, y + 128.0, 26.0, BRANCO);
    t.fala(R26, 812.0, y + 128.0, &j.obtidas.to_string(), BRANCO);
    if j.gs_total > 0 {
        t.ponto(964.5, y + 128.0, 23.0, retro);
        let w = t.fala(R26, 987.0, y + 128.0, &format!("{}/{}", j.gs, j.gs_total), BRANCO);
        if !j.plataforma.is_empty() { t.fala_ate(R26, 987.0 + w + 48.0, y + 128.0, &j.plataforma, 1660.0 - 987.0 - w, SUAVE); }
    }
    let pct = j.porcento();
    let txt = format!("{pct}%");
    let w = t.mede(D48, &txt);
    t.menor(D48, 1.0, fim - w, y + 120.0, &txt, w + 4.0, BRANCO);
    t.ret(781.0, y + 158.0, 1045.0, 4.0, 0.0, argb(0xff616161));
    if pct > 0 { t.ret(781.0, y + 158.0, 1045.0 * pct.min(100) as f32 / 100.0, 4.0, 0.0, FOCO); }
}

fn recente(t: &mut Tela, c: &crate::celular::Recente, y: f32) {
    let (x, fim) = (780.0, 1822.0);
    let slot = t.ui.perfil.slot(&c.icone);
    arte_do_cartao(t, if slot >= 0 { Capa::Icone(slot as u32) } else { Capa::Nenhuma }, y, true);
    let mut borda = fim;
    if c.gamerscore > 0 {
        let g = c.gamerscore.to_string();
        borda -= t.mede(R26, &g);
        t.fala(R26, borda, y + 47.0, &g, BRANCO);
        t.ponto(borda - 21.0, y + 47.0, 23.0, c.origem.contains("Retro"));
        borda -= 56.0;
    }
    t.fala_ate(S26, x, y + 47.0, &c.titulo, borda - x, BRANCO);
    let de = [c.jogo.as_str(), c.origem.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
    let quando = crate::perfil_screen::quando_br(c.quando);
    let w = t.mede(R26, &quando);
    t.fala(R26, fim - w, y + 153.0, &quando, SUAVE);
    t.fala_ate(R26, x, y + 47.0 + ENTRELINHA, &de, fim - x, SUAVE);
    let linhas = t.quebra(R26, &c.descricao, 700.0, 2);
    let cy = if linhas.len() > 1 { y + 125.0 } else { y + 153.0 };
    for (n, l) in linhas.iter().enumerate() { t.fala(R26, x, cy + ENTRELINHA * n as f32 - if linhas.len() > 1 { 5.0 } else { 0.0 }, l, BRANCO); }
}

fn conquistas_do_jogo(t: &mut Tela, lib: &Library, j: &Jogo) {
    let ui = t.ui;
    let p = &ui.perfil;
    let sel = p.sel_conquista.min(j.conquistas.len().saturating_sub(1));
    let linhas = j.conquistas.iter().enumerate().map(|(k, c)| UmaConquista {
        nome: &c.nome, descricao: &c.descricao, icone: if k == sel { p.slot(&c.icone) } else { -1 }, obtida: c.obtida, secreta: c.secreta, gs: c.gs,
        // Só o cartão da que está em foco mostra o dia.
        quando: if k == sel && !c.data.is_empty() { crate::perfil_screen::data_br(&c.data).into() } else { "".into() },
        raridade: c.raridade,
    }).collect();
    let c = Conquistas {
        jogo: &j.nome, linhas, sel, retro: p.aba == 1, capa: capa_do(ui, &j.imagem),
        vazio: ("Lendo as conquistas…", "A lista aparece aqui em instantes."),
        ir: |ui, i| ui.perfil.sel_conquista = i,
    };
    let chegou = if ui.motion.reduced { 1.0 } else { ui.xbox.perfil.painel.agora(0.22) };
    painel_de_conquistas(t, lib, &c, chegou);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{perfil::Perfil, temas::Tema, Pending};

    fn ui(xbox: usize, retro: usize) -> UiState {
        let jogos = |n: usize| (0..n as u64).map(|i| Jogo { title_id: i + 1, imagem: format!("http://a/{i}"), ..Default::default() }).collect::<Vec<_>>();
        let mut u = UiState { tema: Tema::Xbox, screen: Screen::Perfil, ..Default::default() };
        u.perfil.dados = Some(std::sync::Arc::new(Perfil { jogos: jogos(xbox), retro: jogos(retro), ..Default::default() }));
        u
    }

    #[test]
    fn da_lista_ao_trilho_e_de_volta() {
        let mut u = ui(9, 0);
        entrada(&mut u, &Pending { down: 2, ..Default::default() });
        assert_eq!(u.perfil.sel[0], 2);
        entrada(&mut u, &Pending { left: 1, ..Default::default() });
        assert!(u.xbox.perfil.trilho && u.perfil.sel[0] == 2);
        // Para baixo no trilho troca de lista; numa vazia, o direito não sai dele.
        entrada(&mut u, &Pending { down: 1, ..Default::default() });
        assert_eq!(u.perfil.aba, 1);
        entrada(&mut u, &Pending { right: 1, ..Default::default() });
        assert!(no_trilho(&u));
        entrada(&mut u, &Pending { up: 1, ..Default::default() });
        entrada(&mut u, &Pending { accept: true, ..Default::default() });
        assert!(!no_trilho(&u) && u.perfil.jogo.is_none(), "o A do trilho entra na lista, e não num jogo");
        assert_eq!(entrada(&mut u, &Pending { accept: true, ..Default::default() }), Pedido::Lista { title_id: 3, x360: false });
        assert_eq!(u.perfil.jogo, Some(2));
        entrada(&mut u, &Pending { back: true, ..Default::default() });
        assert_eq!(entrada(&mut u, &Pending { back: true, ..Default::default() }), Pedido::Sair);
    }

    #[test]
    fn os_gatilhos_pulam_e_o_ombro_vai_aos_amigos() {
        let mut u = ui(40, 0);
        entrada(&mut u, &Pending { filter_next: true, ..Default::default() });
        assert!(u.perfil.sel[0] >= 5);
        entrada(&mut u, &Pending { filter_prev: true, ..Default::default() });
        assert_eq!(u.perfil.sel[0], 0);
        entrada(&mut u, &Pending { tab_prev: true, ..Default::default() });
        u.social.voltar = Some((Screen::Library, Page::Home));
        super::super::gente::para_os_jogos(&mut u);
        assert!(u.screen == Screen::Perfil && u.perfil.sel[0] == 0);
        // De aba em aba, o B ainda sai para onde a pessoa entrou.
        entrada(&mut u, &Pending { tab_prev: true, ..Default::default() });
        assert!(u.screen == Screen::Social && u.social.voltar.is_some_and(|v| v.0 == Screen::Library));
    }

    #[test]
    fn a_vaga_da_capa_nao_bate_com_a_biblioteca() {
        let u = ui(9, 0);
        let c = capas(&u);
        assert_eq!(c.len(), 9);
        assert!(c.iter().all(|c| vaga(c) >= 0x8000_0000));
        assert_ne!(vaga(&c[0]), vaga(&c[1]));
        assert_eq!(grande("https://s/x?w=256&h=256&q=90&format=jpg"), "https://s/x?w=512&h=512&q=90&format=jpg");
    }
}
