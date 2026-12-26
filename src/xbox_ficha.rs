//! A página de um jogo da pessoa no tema Xbox Series: o painel que o console abre por cima do
//! Início, com a capa, os cartões e a fila de botões. As medidas são de 1920×1080, lidas de
//! capturas do console.
//!
//! Os botões são os `DetailAction` de sempre; daqui saem o desenho, o caminho do foco e a
//! página dos ajustes do jogo, no desenho das páginas das Configurações.

use super::{
    config::{Botao, FUNDO_P, Marca, CH, COLUNAS, CW, ENTRELINHA, LINHAS, PX, PY, X0, Y0},
    guia::{painel_de_conquistas, Conquistas, GL, GX, INFORMA, LIXEIRA, PAINEL, TACA},
    *,
};
use crate::{
    layout::{AjusteLinha, DetailAction},
    ps5ish::{D48, T36},
};

/// O painel, de um lado ao outro da tela.
const TOPO_P: f32 = 80.0;
const FIM_P: f32 = 1000.0;
/// A fileira da capa e dos cartões.
const FX: f32 = 80.0;
const FY: f32 = 306.0;
const FA: f32 = 532.0;
const CAPA: f32 = 355.0;
const VAO: f32 = 16.0;
/// Os botões.
const BY: f32 = 870.0;
const BA: f32 = 98.0;
const PRINCIPAL: f32 = 355.0;
const PASSO_B: f32 = 114.0;

const CARTAO_COR: Color = argb(0xc43a3a3a);
const ROTULO: Color = argb(0xffb4b4b4);
const CORRIDO: Color = argb(0xffc8c8c8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Cartao { #[default] Numeros, Midia, Dados, Sobre }

#[derive(Clone, Debug)]
pub struct Centro {
    cartao: Cartao,
    /// Quanto a fileira andou para a esquerda.
    rola: Corrida,
    /// Quantas colunas os ajustes do jogo andaram.
    desliza: Corrida,
}

impl Default for Centro {
    fn default() -> Self { Centro { cartao: Cartao::Numeros, rola: Corrida::em(0.0), desliza: Corrida::em(0.0) } }
}

pub(super) fn marca(ui: &UiState) -> u64 {
    if ui.screen != Screen::Detail { return 0; }
    mistura(&[ui.xbox.centro.cartao as u64, ui.jogo_ajustes as u64, ui.ajuste_linha as u64, ui.detail_tab as u64, ui.achievement_row as u64])
}

/* ------------------------------------------------------------------ */
/* O caminho do foco                                                   */
/* ------------------------------------------------------------------ */

/// O que se sabe do jogo, em pares (o que é, quanto é).
fn dados(ui: &UiState) -> Vec<(&'static str, String)> {
    let Some(i) = ui.detail_info.as_ref() else { return Vec::new() };
    let mut d = vec![
        ("Desenvolvido por", i.developers.clone()),
        ("Lançamento", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }),
        ("Gênero", i.genres.clone()),
        ("Jogadores", i.jogadores.clone()),
    ];
    if let Some((nome, horas)) = i.hltb.first() { d.push(("Para terminar", format!("{nome}: {horas}"))); }
    d.retain(|d| !d.1.is_empty());
    d.truncate(5);
    d
}

/// Os cartões que este jogo tem: qual é, onde começa e a largura.
fn cartoes(ui: &UiState) -> Vec<(Cartao, f32, f32)> {
    let mut v = Vec::with_capacity(4);
    let mut x = FX + CAPA + VAO;
    let mut poe = |c: Cartao, w: f32| { v.push((c, x, w)); x += w + VAO; };
    poe(Cartao::Numeros, 428.0);
    if ui.media_count > 0 { poe(Cartao::Midia, 945.0); }
    if !dados(ui).is_empty() { poe(Cartao::Dados, 502.0); }
    if ui.detail_info.as_ref().is_some_and(|i| !i.description.is_empty()) { poe(Cartao::Sobre, 502.0); }
    v
}

/// Os direcionais na página: os botões embaixo, os cartões em cima. Devolve se o passo acabou aqui.
pub fn passo(ui: &mut UiState, p: &crate::Pending) -> bool {
    let c = cartoes(ui);
    let k = c.iter().position(|c| c.0 == ui.xbox.centro.cartao).unwrap_or(0);
    if ui.ps5.secao != 1 {
        ui.ps5.zoom = false;
        if p.up > 0 { (ui.ps5.secao, ui.apagar_armado) = (1, false); }
        return p.up > 0 || p.down > 0;
    }
    if ui.ps5.zoom {
        let n = ui.media_count;
        if n == 0 { ui.ps5.zoom = false; return true; }
        ui.media_index = (ui.media_index + p.right as usize + n - (p.left as usize % n)) % n;
        if p.accept { ui.ps5.zoom = false; }
        // Os ombros trocam a mídia em qualquer lugar da página.
        return !(p.tab_prev || p.tab_next);
    }
    if p.down > 0 { ui.ps5.secao = 0; return true; }
    ui.xbox.centro.cartao = c[(k + p.right as usize).saturating_sub(p.left as usize).min(c.len() - 1)].0;
    if p.accept {
        match c[k].0 {
            Cartao::Numeros => (ui.detail_tab, ui.achievement_row) = (1, 0),
            Cartao::Midia => ui.ps5.zoom = true,
            _ => {}
        }
        return true;
    }
    !(p.tab_prev || p.tab_next)
}

/// Só nas capturas: o foco no cartão `n` da página.
pub fn por_captura(ui: &mut UiState, n: usize) {
    ui.ps5.secao = 1;
    ui.xbox.centro.cartao = [Cartao::Numeros, Cartao::Midia, Cartao::Dados, Cartao::Sobre][n.min(3)];
}

/// A lista de conquistas aberta: um a um, ou uma tela com os lados e os gatilhos.
pub fn passo_nas_conquistas(ui: &mut UiState, p: &crate::Pending) {
    let volta = p.up + 6 * (p.left + p.filter_prev as u32 + p.pagina_cima);
    let vai = p.down + 6 * (p.right + p.filter_next as u32 + p.pagina_baixo);
    andar_nas_conquistas(ui, volta, vai);
}

pub(super) fn animar(ui: &mut UiState, dt: f32, nova: bool) -> bool {
    if ui.screen != Screen::Detail { return false; }
    if nova { ui.xbox.centro = Centro::default(); }
    let c = cartoes(ui);
    let total = c.last().map_or(0.0, |c| c.1 + c.2);
    let rola = if ui.ps5.secao != 1 { 0.0 } else {
        let (_, x, w) = c.iter().copied().find(|c| c.0 == ui.xbox.centro.cartao).unwrap_or(c[0]);
        // O cartão em foco inteiro na tela, e a fileira parada enquanto ele já está.
        (x + w - 1840.0).max(0.0).min((total - 1840.0).max(0.0)).min(x - FX)
    };
    let desliza = if ui.jogo_ajustes {
        let c = colunas(ui);
        (onde(&c, ui.ajuste_linha).0.saturating_sub(COLUNAS - 1)).min(c.len().saturating_sub(COLUNAS)) as f32
    } else { 0.0 };
    let reduzido = ui.motion.reduced;
    let e = &mut ui.xbox.centro;
    if reduzido { (e.rola, e.desliza) = (Corrida::em(rola), Corrida::em(desliza)); return false; }
    e.rola.ir(rola, dt, ROLAR) | e.desliza.ir(desliza, dt, ROLAR)
}

/* ------------------------------------------------------------------ */
/* A página                                                            */
/* ------------------------------------------------------------------ */

/// O Início escurecido em volta, e o painel com as manchas de cor da arte do jogo.
pub(super) fn fundo(t: &mut Tela, lib: &Library, w: f32, h: f32) {
    let s = t.r.s;
    arte(t, w, h);
    corpo_do_inicio(t, lib, w, h, false);
    t.list.rect(0.0, 0.0, w, h, alpha(argb(0xff080808), 0.84), 0.0);
    layout::alvos_cobrir();
    let (y, a) = (TOPO_P * s, (FIM_P - TOPO_P) * s);
    t.list.rect(0.0, y, w, a, argb(0xff2b2b2c), 0.0);
    t.list.hero_borrada(t.ui, 0.0, y, w, a, 1.0);
    t.list.rect(0.0, y, w, a, argb(0x8c1c1c1c), 0.0);
}

pub(super) fn pagina(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32) {
    let (ui, s, rw) = (t.ui, t.r.s, t.r.w);
    cabecalho(t, lib, jogo);

    /* ---------------- a capa e os cartões ---------------- */
    let c = cartoes(ui);
    let rola = ui.xbox.centro.rola.agora(ROLAR);
    let zoom = ui.xbox.zoom_c.agora(0.2);
    let nos_cartoes = ui.ps5.secao == 1 && ui.detail_tab == 0;
    if FX + CAPA > rola { t.retrato(lib, jogo, FX - rola, FY, CAPA, FA); }
    let mut anel = None;
    for (k, &(qual, x, larg)) in c.iter().enumerate() {
        let x = x - rola;
        if x > rw || x + larg < 0.0 { continue; }
        let foco = nos_cartoes && qual == ui.xbox.centro.cartao;
        t.ret(x, FY, larg, FA, 6.0, CARTAO_COR);
        match qual {
            Cartao::Numeros => numeros(t, lib, jogo, x, larg),
            Cartao::Midia => midia(t, x, larg),
            Cartao::Dados => {
                t.fala(S22, x + 16.0, FY + 31.0, "Detalhes", BRANCO);
                for (n, (rotulo, valor)) in dados(ui).iter().enumerate() { par(t, x + 16.0, FY + 78.0 + 90.0 * n as f32, larg - 32.0, rotulo, valor); }
            }
            Cartao::Sobre => {
                t.fala(S22, x + 16.0, FY + 31.0, "Sobre o jogo", BRANCO);
                let texto = ui.detail_info.as_ref().map_or("", |i| i.description.as_str());
                t.corrido(R26, x + 15.0, FY + 79.0, texto, larg - 32.0, 13, CORRIDO);
            }
        }
        if foco { anel = Some((x, larg)); }
        t.list.alvo_foco(x * s, FY * s, larg * s, FA * s, foco, |ui, i| {
            ui.ps5.secao = 1;
            if let Some(c) = cartoes(ui).get(i) { ui.xbox.centro.cartao = c.0; }
        }, k);
    }
    if let Some((x, larg)) = anel.filter(|_| zoom < 0.5) { t.borda(x, FY, larg, FA, 8.0, 6.0); }

    botoes(t, lib, jogo);

    /* ---------------- a mídia na tela inteira ---------------- */
    if zoom > 0.001 && ui.media_ready {
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, zoom), 0.0);
        t.list.media(0.0, 0.0, w, h, zoom, 0.5, 0.0);
        if zoom > 0.5 { t.dica(&format!("[B] Sair da tela cheia   {} de {}", ui.media_index + 1, ui.media_count)); }
    } else if nos_cartoes && ui.xbox.centro.cartao == Cartao::Midia && ui.media_count > 1 {
        t.dica("[LB] [RB] Trocar");
    }
}

/// O nome, a linha cinza dele e a nota, onde o console põe a classificação.
fn cabecalho(t: &mut Tela, lib: &Library, jogo: usize) {
    let (ui, s) = (t.ui, t.r.s);
    let info = ui.detail_info.as_ref();
    t.menor(D48, 1.0, 79.0, 135.0, lib.title(jogo), t.r.w - 160.0, BRANCO);
    let mut partes: Vec<&str> = Vec::new();
    if let Some(i) = info { partes.extend([i.publishers.as_str(), i.year.as_str()]); }
    partes.extend([ui.detail_tamanho.as_str(), ui.detail_api.as_str(), lib.source[jogo].label()]);
    let linha = partes.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" • ");
    for (n, l) in t.quebra(R20, &linha, 710.0, 2).iter().enumerate() { t.fala(R20, 79.0, 191.0 + 27.0 * n as f32, l, ROTULO); }

    let Some(i) = info else { return };
    let mut x = 827.0;
    if i.metacritic > 0 {
        let cor = match i.metacritic { 75.. => argb(0xff3f8f2f), 50..=74 => argb(0xffb98a12), _ => argb(0xffb3261e) };
        t.list.bordered(x * s, 176.0 * s, 66.0 * s, 80.0 * s, cor, BRANCO, 3.0 * s, 0.0);
        let n = i.metacritic.to_string();
        let w = t.mede(S26, &n);
        t.fala(S26, x + 33.0 - w * 0.5, 216.0, &n, BRANCO);
        x += 88.0;
    }
    let avaliacoes = if i.reviews.is_empty() { String::new() } else {
        format!("{}% positivas {}", i.reviews_pct, if i.fonte_avaliacoes.is_empty() { "na Steam" } else { "no LaunchBox" })
    };
    if i.metacritic == 0 && avaliacoes.is_empty() { return; }
    let titulo = if i.metacritic > 0 { "Metacritic" } else { "Avaliações" };
    let meio = if i.metacritic > 0 && i.meta_criticas > 0 { format!("{} críticas", i.meta_criticas) } else if i.metacritic > 0 { "Nota da crítica".into() } else { i.reviews.clone() };
    t.fala(S22, x, 184.0, titulo, BRANCO);
    let w = t.mede(R20, &meio).max(t.mede(R20, &avaliacoes)).min(t.r.w - 80.0 - x);
    t.fala_ate(R20, x, 211.0, &meio, w + 1.0, ROTULO);
    if !avaliacoes.is_empty() {
        t.ret(x + 1.0, 231.0, w, 1.0, 0.0, ROTULO);
        t.fala_ate(R20, x, 249.0, &avaliacoes, w + 1.0, ROTULO);
    }
}

/// O que é em cinza e, embaixo, quanto é.
fn par(t: &mut Tela, x: f32, cy: f32, larg: f32, rotulo: &str, valor: &str) {
    t.fala(R26, x, cy, rotulo, ROTULO);
    t.fala_ate(R26, x, cy + 39.0, valor, larg, BRANCO);
}

/// "20d 3h 13m", como o console conta o tempo.
fn tempo(minutos: u32) -> String {
    let (d, h, m) = (minutos / 1440, minutos / 60 % 24, minutos % 60);
    match (d, h) { (0, 0) => format!("{m}m"), (0, _) => format!("{h}h {m}m"), _ => format!("{d}d {h}h {m}m") }
}

fn numeros(t: &mut Tela, lib: &Library, jogo: usize, x: f32, larg: f32) {
    let (ui, s) = (t.ui, t.r.s);
    let (x, larg) = (x + 16.0, larg - 33.0);
    t.fala(S22, x, FY + 31.0, "Suas estatísticas do jogo", BRANCO);
    par(t, x, FY + 78.0, larg, "Tempo jogado", &tempo(lib.minutes[jogo]));
    let a = &ui.achievements;
    let obtidas = a.iter().filter(|a| a.unlocked).count();
    let (g, g_total) = a.iter().fold((0, 0), |(g, n), a| (g + if a.unlocked { a.gamerscore } else { 0 }, n + a.gamerscore));
    let (obtidas, total) = if !a.is_empty() { (obtidas, a.len()) }
        else if lib.total[jogo] > 0 { (lib.unlocked[jogo] as usize, lib.total[jogo] as usize) }
        else { (0, ui.detail_info.as_ref().map_or(0, |i| i.achievements_total as usize)) };
    let barra = |t: &mut Tela, y: f32, parte: f32| {
        let pct = format!("{}%", (parte * 100.0).floor() as u32);
        let w = t.mede(R26, &pct);
        t.fala(R26, x + larg - w, y - 24.0, &pct, BRANCO);
        t.ret(x, y, larg, 8.0, 4.0, argb(0xff262626));
        if parte > 0.0 { t.ret(x, y, (larg * parte.min(1.0)).max(8.0), 8.0, 4.0, BRANCO); }
    };
    // Só o Xbox dá pontos; nos outros, a última vez fica no lugar deles.
    if g_total > 0 {
        t.fala(R26, x, FY + 168.0, "Pontuação do jogador", ROTULO);
        t.ponto(x + 13.0, FY + 207.0, 26.0, false);
        t.fala(R26, x + 37.0, FY + 207.0, &format!("{g} / {g_total}"), BRANCO);
        barra(t, FY + 231.0, g as f32 / g_total as f32);
    } else {
        let vez = ui.play_history.get(lib.target(jogo)).map_or("Nunca", |p| p.label.as_str());
        par(t, x, FY + 168.0, larg, "Última vez", vez);
    }
    if total == 0 { return; }
    t.fala(R26, x, FY + 274.0, "Conquistas", ROTULO);
    t.fino(TACA, x + 13.0, FY + 313.0, 28.0, BRANCO);
    t.fala(R26, x + 36.0, FY + 313.0, &format!("{obtidas} / {total}"), BRANCO);
    if g_total == 0 { barra(t, FY + 337.0, obtidas as f32 / total as f32); }
    let recentes: Vec<u32> = a.iter().filter(|a| a.unlocked && a.icon >= 0).take(3).map(|a| a.icon as u32).collect();
    if recentes.is_empty() { return; }
    t.fala(R26, x - 2.0, FY + 380.0, "Conquistas recentes", ROTULO);
    for (n, f) in recentes.into_iter().enumerate() {
        t.list.icon((x + 115.0 * n as f32) * s, (FY + 402.0) * s, 107.0 * s, 107.0 * s, f, 4.0 * s);
    }
}

fn midia(t: &mut Tela, x: f32, larg: f32) {
    let (ui, s) = (t.ui, t.r.s);
    t.ret(x, FY, larg, FA, 6.0, PRETO);
    if ui.media_ready { t.list.media(x * s, FY * s, larg * s, FA * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 6.0 * s); }
    let conta = format!("{} de {}", ui.media_index + 1, ui.media_count);
    let w = t.mede(R20, &conta);
    t.ret(x + larg - w - 36.0, FY + FA - 48.0, w + 20.0, 32.0, 4.0, argb(0xc0000000));
    t.fala(R20, x + larg - w - 26.0, FY + FA - 32.0, &conta, BRANCO);
}

fn botoes(t: &mut Tela, lib: &Library, jogo: usize) {
    let (ui, s) = (t.ui, t.r.s);
    let a = layout::acoes_ficha(lib, jogo, ui);
    let acoes = DetailAction::da_ficha(ui);
    let mut x = FX;
    let mut dica = None;
    for (n, acao) in acoes.iter().enumerate() {
        let foco = ui.ps5.secao != 1 && ui.detail_tab == 0 && ui.detail_action == n;
        let larg = if n == 0 {
            t.ret(x, BY, PRINCIPAL, BA, 4.0, VERDE);
            let nome = a.rotulo.to_uppercase();
            let w = t.mede(S26, &nome).min(PRINCIPAL - 30.0);
            t.fala_ate(S26, x + (PRINCIPAL - w) * 0.5, BY + 49.0, &nome, PRINCIPAL - 28.0, BRANCO);
            if let Some(f) = a.fracao {
                t.ret(x, BY + BA - 8.0, PRINCIPAL, 8.0, 0.0, argb(0x80000000));
                t.ret(x, BY + BA - 8.0, PRINCIPAL * f.clamp(0.0, 1.0), 8.0, 0.0, BRANCO);
            }
            PRINCIPAL
        } else if *acao == DetailAction::Ajustes {
            // O último do console é o largo, com o nome escrito.
            let nome = "AJUSTES DO JOGO";
            let w = t.mede(S26, nome) + 84.0;
            t.ret(x, BY, w, BA, 4.0, if foco { argb(0xff565656) } else { argb(0xf0404040) });
            t.fino(ENGRENAGEM, x + 37.0, BY + 48.0, 30.0, BRANCO);
            t.fala(S26, x + 60.0, BY + 49.0, nome, BRANCO);
            w
        } else {
            let (g, nome) = match acao {
                DetailAction::Favorite if lib.favorite[jogo] => (icon::HEART_FILL, "Tirar dos favoritos"),
                DetailAction::Favorite => (icon::HEART, "Favoritar"),
                DetailAction::Atualizar => (icon::DOWNLOAD, "Atualizar"),
                DetailAction::EntrarNaLoja => (icon::ACCOUNT, "Entrar na Loja do Windows"),
                DetailAction::SemConta => (icon::DOWNLOAD, "Baixar sem a conta no Windows"),
                DetailAction::Delete if ui.apagar_armado => (LIXEIRA, "Aperte de novo para apagar"),
                DetailAction::Delete => (LIXEIRA, "Apagar do PC"),
                _ => (INFORMA, ""),
            };
            let armado = *acao == DetailAction::Delete && ui.apagar_armado;
            t.ret(x, BY, BA, BA, 4.0, if armado { argb(0xff8c1d18) } else if foco { argb(0xff565656) } else { argb(0xf0404040) });
            t.fino(g, x + BA * 0.5, BY + BA * 0.5, 30.0, BRANCO);
            if foco { dica = Some((x, nome)); }
            BA
        };
        if foco { t.borda(x, BY, larg, BA, 8.0, 5.0); }
        t.list.alvo_foco(x * s, BY * s, larg * s, BA * s, foco, |ui, i| { ui.ps5.secao = 0; ui.detail_action = i; }, n);
        x += larg + if n == 0 { 15.0 } else { PASSO_B - BA };
    }
    // O que está acontecendo com o jogo, quando há algo: baixando, com atualização, por baixar.
    let calmo = a.legenda.starts_with("Última vez") || a.legenda == "Pronto para jogar";
    if !calmo { for (n, l) in t.quebra(R20, &a.legenda, t.r.w - 80.0 - x - 16.0, 3).iter().enumerate() { t.fala(R20, x + 16.0, BY + 22.0 + 27.0 * n as f32, l, CORRIDO); } }
    // O nome do botão de ícone, numa etiqueta em cima dele.
    if let Some((x, nome)) = dica.filter(|d| !d.1.is_empty()) {
        let w = t.mede(R20, nome) + 28.0;
        t.ret(x + (BA - w) * 0.5, BY - 54.0, w, 38.0, 4.0, argb(0xff0c0c0c));
        t.fala(R20, x + (BA - w) * 0.5 + 14.0, BY - 35.0, nome, BRANCO);
    }
}

/// As conquistas do jogo no painel do guia, por cima da página.
pub(super) fn conquistas(t: &mut Tela, lib: &Library, jogo: usize, p: f32) {
    use crate::conquistas_retro::Estado as Retro;
    let ui = t.ui;
    let deve = ui.detail_info.as_ref().map_or(0, |i| i.achievements_total);
    let vazio = match ui.retro {
        _ if ui.conquistas_lendo => ("Lendo as conquistas…", "A lista aparece aqui em instantes."),
        Retro::Buscando => ("Buscando as conquistas…", "A lista aparece aqui em instantes."),
        Retro::PedeConta => ("Este jogo tem conquistas", if ui.retro_recado.is_empty() { "Aperte A para entrar no RetroAchievements e ver a lista. A conta é grátis, em retroachievements.org." } else { ui.retro_recado.as_str() }),
        Retro::Falhou => ("Não consegui ler as conquistas", "O RetroAchievements não respondeu. Aperte A para entrar de novo na conta."),
        Retro::SemConquistas => ("Nenhuma conquista ainda", if matches!(ui.retro_fonte, "RPCS3" | "Xenia") { "A lista aparece depois que o jogo abrir pela primeira vez no emulador." } else { "Não há uma lista de conquistas para este jogo." }),
        _ if lib.source[jogo] == Source::Catalogue && deve > 0 => ("As conquistas ainda não chegaram", "A lista completa aparece quando o jogo estiver instalado."),
        _ if deve > 0 => ("Lendo as conquistas…", "A lista aparece aqui em instantes."),
        _ => ("Nenhuma conquista para mostrar", if ui.conquistas_aviso.is_empty() { "Quando o jogo tiver conquistas, elas aparecem aqui." } else { ui.conquistas_aviso.as_str() }),
    };
    let c = Conquistas::do_jogo(ui, lib.title(jogo), Some(jogo), vazio);
    painel_de_conquistas(t, lib, &c, p);
}

/* ------------------------------------------------------------------ */
/* Baixar                                                              */
/* ------------------------------------------------------------------ */

/// As versões de um jogo da loja, no painel do guia: por onde baixar em cima, uma linha por
/// versão, e a em foco por inteiro no cartão do lado.
pub(super) fn baixar(t: &mut Tela, lib: &Library, jogo: usize, p: f32) {
    let (ui, s) = (t.ui, t.r.s);
    t.list.rect(0.0, 0.0, t.r.w * s, t.r.h * s, alpha(PRETO, 0.66 * p), 0.0);
    layout::alvos_cobrir();
    let at = t.list.mark();
    t.painel_do_guia();
    let (x, fim) = (GX + 32.0, GX + GL - 32.0);
    t.fala(T36, x, 72.0, "Baixar", BRANCO);
    t.fala_ate(R26, x, 116.0, lib.title(jogo), GL - 64.0, ROTULO);

    /* ---------------- por onde ---------------- */
    let opcoes = &ui.detail_options;
    let sel = ui.detail_option.min(opcoes.len().saturating_sub(1));
    let pelo_debrid = layout::sheet_via_debrid(ui);
    let serve = layout::sheet_debrid_available(ui);
    t.fala(R26, x, 176.0, "Real-Debrid", if serve { BRANCO } else { APAGADO });
    t.chave_xbox(fim, 176.0, pelo_debrid, if serve { BRANCO } else { APAGADO });
    let (rota, nota) = match opcoes.get(sel) {
        Some(_) if pelo_debrid => ("Real-Debrid", "Servidor premium, o mais rápido"),
        Some(o) => { let r = layout::plain_route(&o.uri); (r.0, r.1) }
        None => ("", ""),
    };
    let porque = if !ui.debrid_ok { "Conecte a conta em Configurações" } else if !serve { "Não serve para esta versão" } else { nota };
    t.fala_ate(R20, x, 210.0, porque, GL - 64.0, APAGADO);
    t.ret(x, 238.0, fim - x, 2.0, 0.0, argb(0xff4c4c4c));

    /* ---------------- as versões ---------------- */
    if opcoes.is_empty() { t.fala_ate(R26, x, 286.0, "Nenhuma fonte tem este jogo.", GL - 64.0, BRANCO); }
    let (topo, passo) = (262.0, 103.0);
    let cabem = (((t.r.h - 40.0 - topo) / passo).floor() as usize).max(1);
    let primeira = sel.saturating_sub(cabem / 2).min(opcoes.len().saturating_sub(cabem));
    for (k, o) in opcoes.iter().enumerate().skip(primeira).take(cabem) {
        let y = topo + (k - primeira) as f32 * passo;
        let foco = k == sel;
        if foco { t.foco_do_guia(GX + 10.0, y, GL - 20.0, 94.0); }
        let w = t.mede(R26, &o.size);
        t.fala(R26, fim - w, y + 65.0, &o.size, ROTULO);
        t.fala_ate(R26, x, y + 29.0, &o.title, fim - x, BRANCO);
        t.fala_ate(R26, x, y + 65.0, &o.source, fim - x - w - 24.0, ROTULO);
        t.list.alvo_clique((GX + 10.0) * s, y * s, (GL - 20.0) * s, 94.0 * s, foco, |ui, i| ui.detail_option = i, k);
    }

    /* ---------------- a versão em foco ---------------- */
    let (cx, cy, cw) = (GX + GL + 116.0, 174.0, 700.0);
    if let Some(o) = opcoes.get(sel).filter(|_| cx + cw <= t.r.w) {
        let nome = t.quebra(S26, &o.title, cw - 64.0, 5);
        let pasta = match (ui.download_pasta.is_empty(), ui.download_livre.is_empty()) {
            (true, _) => "Na pasta de downloads".to_string(),
            (_, true) => ui.download_pasta.clone(),
            _ => format!("{} ({})", ui.download_pasta, ui.download_livre),
        };
        let data = crate::perfil_screen::data_br(&o.date);
        let pares = [("Fonte", o.source.as_str()), ("Tamanho", o.size.as_str()), ("Data", data.as_str()), ("Baixar por", rota), ("Salvar em", pasta.as_str())];
        let pares: Vec<_> = pares.into_iter().filter(|p| !p.1.is_empty()).collect();
        t.ret(cx, cy, cw, 162.0 + 35.0 * nome.len() as f32 + 40.0 * pares.len() as f32, 16.0, PAINEL);
        t.quadrada(lib, jogo, cx + 32.0, cy + 24.0, 72.0);
        t.fala_ate(R26, cx + 122.0, cy + 60.0, lib.title(jogo), cw - 150.0, BRANCO);
        let mut y = cy + 140.0;
        for l in &nome { t.fala(S26, cx + 32.0, y, l, BRANCO); y += 35.0; }
        y += 14.0;
        for (rotulo, valor) in pares {
            t.fala(R26, cx + 32.0, y, rotulo, ROTULO);
            t.fala_ate(R26, cx + 190.0, y, valor, cw - 222.0, BRANCO);
            y += 40.0;
        }
    }
    t.dica(match (opcoes.is_empty(), serve) { (true, _) => "", (_, true) => "[A] Baixar   [LB] [RB] Real-Debrid", _ => "[A] Baixar" });
    if p < 1.0 { t.list.shift_fade(at, (p - 1.0) * 90.0 * s, 0.0, p); }
}

/* ------------------------------------------------------------------ */
/* Os ajustes do jogo                                                  */
/* ------------------------------------------------------------------ */

type Colunas = Vec<(&'static str, Vec<(usize, AjusteLinha)>)>;

/// As linhas dos ajustes em colunas de cinco, uma ou mais por assunto.
fn colunas(ui: &UiState) -> Colunas {
    let mut c: Colunas = Vec::new();
    for (i, l) in layout::ajustes_linhas(ui).into_iter().enumerate() {
        let nome = match l {
            AjusteLinha::Save(_) | AjusteLinha::SemSave | AjusteLinha::AvisoXbox | AjusteLinha::XboxConsultando | AjusteLinha::Nuvem => "Dados salvos",
            AjusteLinha::RenoDx | AjusteLinha::Dlss5 | AjusteLinha::Mods => "Imagem e mods",
            AjusteLinha::SyncXbox => "Conquistas",
            AjusteLinha::Vodka => "Emulador",
            AjusteLinha::Inicio => "Início",
            AjusteLinha::FichaSteam => "Steam",
            AjusteLinha::Ficha(_) => "Ficha na Steam",
        };
        match c.iter().rposition(|c| c.0 == nome).filter(|&k| c[k].1.len() < LINHAS) {
            Some(k) => c[k].1.push((i, l)),
            None => c.push((nome, vec![(i, l)])),
        }
    }
    c
}

fn onde(c: &Colunas, linha: usize) -> (usize, usize) {
    c.iter().enumerate().find_map(|(k, c)| c.1.iter().position(|l| l.0 == linha).map(|n| (k, n))).unwrap_or((0, 0))
}

/// A linha para onde o direcional leva: cima e baixo na coluna, os lados entre elas.
pub fn andar_nos_ajustes(ui: &UiState, p: &crate::Pending) -> usize {
    let c = colunas(ui);
    let (k, n) = onde(&c, ui.ajuste_linha);
    let k = (k + p.right as usize).saturating_sub(p.left as usize).min(c.len() - 1);
    let n = (n + p.down as usize).saturating_sub(p.up as usize).min(c[k].1.len() - 1);
    c[k].1[n].0
}

/// A página "Gerenciar", por cima da do jogo. `aberto` é quanto ela chegou.
pub(super) fn ajustes(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32, aberto: f32) {
    let (ui, s) = (t.ui, t.r.s);
    t.list.rect(0.0, 0.0, w, h, alpha(FUNDO_P, aberto), 0.0);
    layout::alvos_cobrir();
    let at = t.list.mark();
    t.titulo_da_pagina(111.0, 88.0, layout::ajustes_titulo(ui, "Gerenciar"), lib.title(jogo));
    let c = colunas(ui);
    let foco = onde(&c, ui.ajuste_linha);
    let rola = ui.xbox.centro.desliza.agora(ROLAR);
    for (k, (titulo, linhas)) in c.iter().enumerate() {
        let x = X0 + PX * (k as f32 - rola);
        if x > t.r.w || x + CW < 0.0 { continue; }
        // A coluna que continua o mesmo assunto não repete o nome.
        if k == 0 || c[k - 1].0 != *titulo { t.rotulo_da_coluna(x, titulo); }
        for (n, (i, l)) in linhas.iter().enumerate() {
            let y = Y0 + PY * n as f32;
            let (nome, detalhe, _, marcada) = layout::ajuste_texto(ui, *l);
            let em_foco = (k, n) == foco;
            // Os dois lados do rótulo do save ("PC • ontem, 21:04") são o nome e o valor.
            let (nome, valor) = match l { AjusteLinha::Save(_) => nome.split_once(" · ").unwrap_or((nome.as_str(), "")), AjusteLinha::Ficha(_) if marcada.is_none() => (nome.as_str(), detalhe.as_str()), _ => (nome.as_str(), "") };
            t.botao_da_pagina(x, y, Botao { nome, valor, marca: if marcada == Some(true) { Marca::Uso } else { Marca::Nenhuma }, apagado: matches!(l, AjusteLinha::SemSave) }, em_foco);
            if let (AjusteLinha::XboxConsultando, Some((feito, total))) = (l, ui.save_nuvem_andamento.filter(|a| a.1 > 0)) {
                t.ret(x, y + CH - 6.0, CW, 6.0, 0.0, argb(0xff616161));
                t.ret(x, y + CH - 6.0, CW * (feito as f32 / total as f32).clamp(0.0, 1.0), 6.0, 0.0, FOCO);
            }
            if em_foco {
                let base = Y0 + PY * (linhas.len() - 1) as f32 + CH + 34.0;
                let cabem = ((960.0 - base) / ENTRELINHA).floor().max(1.0) as usize + 1;
                t.corrido(R26, x + 14.0, base, &detalhe, CW - 14.0, cabem, BRANCO);
            }
            t.list.alvo_foco(x * s, y * s, CW * s, CH * s, em_foco, |ui, i| ui.ajuste_linha = i, *i);
        }
    }
    if aberto < 1.0 { t.list.shift_fade(at, 0.0, (1.0 - aberto) * 22.0 * s, aberto); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{temas::Tema, Pending};

    fn ui() -> UiState { UiState { tema: Tema::Xbox, screen: Screen::Detail, media_count: 3, ..Default::default() } }

    #[test]
    fn dos_botoes_aos_cartoes_e_de_volta() {
        let mut u = ui();
        assert!(!passo(&mut u, &Pending { right: 1, ..Default::default() }), "os lados nos botões são de quem anda por eles");
        assert!(passo(&mut u, &Pending { up: 1, ..Default::default() }));
        passo(&mut u, &Pending { right: 1, ..Default::default() });
        assert_eq!((u.ps5.secao, u.xbox.centro.cartao), (1, Cartao::Midia));
        // Sem mais cartões, o último segura o foco.
        passo(&mut u, &Pending { right: 3, ..Default::default() });
        assert_eq!(u.xbox.centro.cartao, Cartao::Midia);
        passo(&mut u, &Pending { accept: true, ..Default::default() });
        assert!(u.ps5.zoom);
        passo(&mut u, &Pending { left: 1, ..Default::default() });
        assert_eq!((u.media_index, u.xbox.centro.cartao), (2, Cartao::Midia));
        passo(&mut u, &Pending { accept: true, ..Default::default() });
        passo(&mut u, &Pending { left: 1, ..Default::default() });
        passo(&mut u, &Pending { accept: true, ..Default::default() });
        assert_eq!(u.detail_tab, 1, "o A nos números abre as conquistas");
        passo(&mut u, &Pending { down: 1, ..Default::default() });
        assert_eq!(u.ps5.secao, 0);
    }

    #[test]
    fn a_midia_que_some_nao_deixa_o_foco_no_vazio() {
        let mut u = ui();
        (u.ps5.secao, u.xbox.centro.cartao, u.media_count) = (1, Cartao::Midia, 0);
        passo(&mut u, &Pending { right: 1, ..Default::default() });
        assert_eq!(u.xbox.centro.cartao, Cartao::Numeros);
    }

    #[test]
    fn os_ajustes_andam_em_colunas() {
        let mut u = ui();
        u.save_opcoes = (0..7).map(|i| format!("Save {i}")).collect();
        let c = colunas(&u);
        assert_eq!(c.iter().map(|c| c.1.len()).collect::<Vec<_>>(), [5, 2, 3]);
        u.ajuste_linha = 4;
        u.ajuste_linha = andar_nos_ajustes(&u, &Pending { right: 1, ..Default::default() });
        assert_eq!(u.ajuste_linha, 6, "a coluna curta segura na última");
        u.ajuste_linha = andar_nos_ajustes(&u, &Pending { right: 1, ..Default::default() });
        assert_eq!(layout::ajustes_linhas(&u)[u.ajuste_linha], AjusteLinha::Dlss5);
        u.ajuste_linha = andar_nos_ajustes(&u, &Pending { down: 5, right: 5, ..Default::default() });
        assert_eq!(layout::ajustes_linhas(&u)[u.ajuste_linha], AjusteLinha::Mods);
    }

    #[test]
    fn o_tempo_se_conta_como_no_console() {
        assert_eq!([tempo(0), tempo(59), tempo(61), tempo(28_993)], ["0m", "59m", "1h 1m", "20d 3h 13m"]);
    }
}
