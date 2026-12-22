//! O Recomp e os mods do Nexus no tema Xbox Series. O console não tem nenhum dos dois: aqui eles
//! usam o que ele usa para listas, os cartões da fila de instalação, com o que se sabe do item em
//! foco numa coluna ao lado, como nas Configurações, e as perguntas na faixa de ponta a ponta.
//!
//! O que cada aperto faz continua em `recomp_screen.rs` e `mods_screen.rs`; os textos também.

use super::{avisos::{self, botao, faixa_no_meio, titulo_da_faixa, FAIXA_Y, MX}, config::X0, *};
use crate::{
    mods_screen as mods,
    nexus::Escolha as Quantas,
    ps5ish::{D48, M24, M40},
};

const TEXTO: Color = argb(0xfff5f5f5);
const CINZA: Color = argb(0xffaeaeae);
const BLOCO: Color = argb(0xff262626);
const BLOCO_FOCO: Color = argb(0xff454545);
const CAIXA: Color = argb(0xff303030);
const VIVO: Color = argb(0xff6ccb5f);
const ERRO: Color = argb(0xffff8a7a);
const AMARELO: Color = argb(0xffffd34d);
/// Onde as listas acabam: embaixo delas ficam as dicas do controle.
const PE_L: f32 = 140.0;

/// A janela de uma lista: as linhas à vista, com a em foco a uma do fim enquanto dá.
fn janela(n: usize, sel: usize, cabem: usize) -> std::ops::Range<usize> {
    let cabem = cabem.max(1);
    let primeira = sel.saturating_sub(cabem.saturating_sub(2)).min(n.saturating_sub(cabem));
    primeira..(primeira + cabem).min(n)
}

fn trilho(t: &mut Tela, x: f32, y: f32, alto: f32, r: &std::ops::Range<usize>, n: usize) {
    if n <= r.len() { return; }
    let pega = (alto * r.len() as f32 / n as f32).max(36.0);
    t.ret(x, y, 4.0, alto, 2.0, argb(0xff333333));
    t.ret(x, y + (alto - pega) * r.start as f32 / (n - r.len()) as f32, 4.0, pega, 2.0, argb(0xff8c8c8c));
}

/// Um campo da coluna do lado: o nome em cinza e, na frente, o valor. Devolve onde o próximo entra.
#[allow(clippy::too_many_arguments)]
fn campo(t: &mut Tela, x: f32, y: f32, larg: f32, nome: &str, valor: &str, linhas: usize, pe: f32, cor: Color) -> f32 {
    const NOME: f32 = 176.0;
    let cabem = ((pe - y) / 30.0 + 1.0).floor().max(0.0) as usize;
    if valor.is_empty() || cabem == 0 { return y; }
    t.fala_ate(R20, x, y, nome, NOME - 14.0, CINZA);
    let l = t.quebra(R20, valor, larg - NOME, linhas.min(cabem));
    for (k, l) in l.iter().enumerate() { t.fala_ate(R20, x + NOME, y + 28.0 * k as f32, l, larg - NOME, cor); }
    y + 28.0 * l.len().max(1) as f32 + 12.0
}

/* ------------------------------------------------------------------ */
/* Recomp                                                              */
/* ------------------------------------------------------------------ */

/// A lista do Recomp, na página da biblioteca: o canto, a largura e as linhas.
const RX: f32 = 524.0;
const RY: f32 = 395.0;
const RW: f32 = 660.0;
const RH: f32 = 98.0;
const RP: f32 = 110.0;

pub(super) fn recomp(t: &mut Tela, na_lista: bool) {
    let (ui, s) = (t.ui, t.r.s);
    let v = recomp_screen::visiveis(ui);
    let n = v.len();
    let sel = ui.recomp_sel.min(n.saturating_sub(1));

    // A caixa do filtro, que os lados trocam, e a conta, como em cima da grade.
    let filtro = if ui.recomp_filtro.is_empty() { "Todas as plataformas" } else { &ui.recomp_filtro };
    t.ret(RX, 299.0, 428.0, 56.0, 4.0, CAIXA);
    for (x, vira) in [(RX + 26.0, true), (RX + 402.0, false)] { seta(t, x, 327.0, vira); }
    let fw = t.mede(R26, filtro).min(320.0);
    t.fala_ate(R26, RX + (428.0 - fw) * 0.5, 328.0, filtro, 321.0, BRANCO);
    let fim = t.r.w - 80.0;
    let mut conta = format!("{} {}", recomp_screen::milhares(n), if n == 1 { "PORT" } else { "PORTS" });
    if !ui.recomp_busca.is_empty() { conta = format!("“{}” · {conta}", ui.recomp_busca.to_uppercase()); }
    let cw = t.mede(M24, &conta).min(760.0) * 0.82;
    t.menor(M24, 0.82, fim - cw, 312.0, &conta, 640.0, BRANCO);
    // O total já está em cima; aqui, quantos estão instalados e se o catálogo está vindo.
    let resumo = recomp_screen::resumo(ui);
    let resumo = resumo.split_once(" ports · ").map_or(resumo.as_str(), |(_, r)| r);
    let resumo = t.letra(R20).elide(resumo, 760.0 * t.fonts.ps5_escala);
    let lw = t.mede(R20, &resumo);
    t.fala(R20, fim - lw, 344.0, &resumo, CINZA);

    if n == 0 {
        let (titulo, dica) = recomp_screen::sem_ports(ui);
        t.menor(D48, 0.75, RX, RY + 40.0, titulo, fim - RX, BRANCO);
        t.corrido(R26, RX, RY + 92.0, dica, fim - RX, 3, CINZA);
        t.dica(&recomp_screen::legendas(ui));
        return;
    }

    let vista = janela(n, sel, ((t.r.h - PE_L - RY + RP - RH) / RP) as usize);
    let mut anel = None;
    for (pos, k) in vista.clone().enumerate() {
        let l = &ui.recomp.jogos[v[k]];
        let (y, foco) = (RY + RP * pos as f32, k == sel);
        t.ret(RX, y, RW, RH, 4.0, if foco { BLOCO_FOCO } else { BLOCO });
        if foco && na_lista { anel = Some(y); }
        let letra = t.letra(S26);
        recomp_screen::capa(t.list, letra, ui, l, RX * s, y * s, RH * 2.0 / 3.0 * s, RH * s, 4.0 * s);
        let (rotulo, _) = recomp_screen::situacao_em(ui, l);
        let cor = if !l.erro.is_empty() && !l.instalado() { ERRO } else if l.instalado() && !l.falta_jogo { VIVO } else { CINZA };
        let rw = t.mede(R20, &rotulo);
        t.fala(R20, RX + RW - 22.0 - rw, y + 66.0, &rotulo, cor);
        let x = RX + 88.0;
        t.fala_ate(R26, x, y + 34.0, &l.titulo, RW - 110.0, BRANCO);
        let sub = if l.jogo.is_empty() || l.jogo == l.titulo { l.plataforma.clone() } else { format!("{}  •  {}", l.plataforma, l.jogo) };
        t.fala_ate(R20, x, y + 66.0, &sub, RW - 134.0 - rw, CINZA);
        t.list.alvo_clique(RX * s, y * s, RW * s, RH * s, foco && na_lista, |ui, i| {
            ui.focus = Focus::Grid;
            acervo::para_a_lista(ui);
            ui.recomp_sel = i;
        }, k);
    }
    if let Some(y) = anel { t.borda(RX, y, RW, RH, 7.0, 6.0); }
    trilho(t, RX + RW + 20.0, RY, RP * vista.len() as f32 - (RP - RH), &vista, n);
    o_port(t, &ui.recomp.jogos[v[sel]]);
    t.dica(&recomp_screen::legendas(ui));
}

/// A seta de um lado, para o que os lados do controle trocam.
fn seta(t: &mut Tela, cx: f32, cy: f32, esquerda: bool) {
    // A que aponta para a esquerda é a mesma, espelhada: dois traços.
    let s = t.r.s;
    let d = if esquerda { -1.0 } else { 1.0 };
    for k in 0..12 {
        let p = k as f32 / 11.0 * 2.0 - 1.0;
        t.list.rect((cx + d * (4.0 - 8.0 * p.abs()) - 1.5) * s, (cy + p * 9.0 - 1.5) * s, 3.0 * s, 3.0 * s, BRANCO, 1.5 * s);
    }
}

/// O que se sabe do port em foco: a capa, o nome, o que ele é e o que pede.
fn o_port(t: &mut Tela, l: &crate::recomp::Linha) {
    let (ui, s) = (t.ui, t.r.s);
    let x = RX + RW + 64.0;
    let larg = t.r.w - 80.0 - x;
    let pe = t.r.h - PE_L - if l.construindo || !l.erro.is_empty() { 118.0 } else { 14.0 };
    let (cw, ch) = (152.0, 228.0);
    let letra = t.letra(S26);
    recomp_screen::capa(t.list, letra, ui, l, x * s, RY * s, cw * s, ch * s, 4.0 * s);
    let (tx, tl) = (x + cw + 26.0, larg - cw - 26.0);
    let mut y = RY + 20.0;
    for linha in t.quebra(M40, &l.titulo, tl / 0.85, 2) { t.menor(M40, 0.85, tx, y, &linha, tl, BRANCO); y += 42.0; }
    let quem = [l.plataforma.clone(), if l.jogo == l.titulo { String::new() } else { l.jogo.clone() }, if l.autor.is_empty() { String::new() } else { format!("por {}", l.autor) }];
    let quem = quem.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
    y += 2.0;
    for linha in t.quebra(R20, &quem, tl, 2) { t.fala(R20, tx, y, &linha, CINZA); y += 28.0; }
    y += 8.0;
    let cabem = ((RY + ch - y) / 28.0 + 0.6).floor().max(0.0) as usize;
    if cabem > 0 { for linha in t.quebra(R20, &l.nota, tl, cabem) { t.fala(R20, tx, y, &linha, TEXTO); y += 28.0; } }

    let mut y = RY + ch + 34.0;
    let mut c = |t: &mut Tela, nome: &str, valor: &str, linhas: usize, cor: Color| y = campo(t, x, y, larg, nome, valor, linhas, pe, cor);
    c(t, "Versão", &recomp_screen::versao(l), 2, TEXTO);
    if l.sem_windows { c(t, "Instalação", &l.motivo, 2, TEXTO); }
    c(t, "Precisa", &l.precisa, 3, TEXTO);
    if l.copia.is_empty() { c(t, "Sua cópia", &recomp_screen::sem_copia(ui, l), 2, TEXTO); } else {
        // O fim do caminho é o que distingue uma cópia da outra.
        let nome = l.copia.rsplit(['\\', '/']).next().unwrap_or(&l.copia);
        c(t, "Sua cópia", &format!("{nome} ({})", l.origem), 2, TEXTO);
    }
    c(t, "Antes de jogar", &recomp_screen::passos(l), 4, TEXTO);
    c(t, "Situação", &l.situacao_port, 1, TEXTO);
    c(t, "Atenção", &l.aviso, 3, TEXTO);
    c(t, "Projeto", &recomp_screen::projeto(l), 2, CINZA);

    let y = pe + 26.0;
    if l.construindo {
        let (n, total) = l.passo;
        let v = l.fracao.unwrap_or(if total > 0 { n as f32 / total as f32 } else { 0.0 }).clamp(0.0, 1.0);
        t.ret(x, y, larg, 8.0, 4.0, argb(0xff3f3f3f));
        if v > 0.0 { t.ret(x, y, (larg * v).max(8.0), 8.0, 4.0, BRANCO); }
        t.fala_ate(R26, x, y + 38.0, &l.etapa, larg, BRANCO);
        t.fala_ate(R20, x, y + 72.0, "Dá para sair daqui: a instalação continua.", larg, CINZA);
    } else if !l.erro.is_empty() {
        for (k, linha) in t.quebra(R20, &l.erro, larg, 3).iter().enumerate() { t.fala(R20, x, y + 28.0 * k as f32, linha, ERRO); }
    }
}

/// As folhas do Recomp, por cima da biblioteca inteira.
pub(super) fn por_cima_do_recomp(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    if let Some(f) = ui.recomp_ajustes.as_ref() { return ajustes_do_port(t, w, h, f); }
    let Some(l) = recomp_screen::em_foco(ui) else { return };
    if ui.recomp_baixar && !ui.recomp_ofertas.is_empty() { return ofertas(t, w, h, l); }
    if ui.recomp_aviso {
        let verbo = if l.atualizar() { "Atualizar" } else { "Instalar" };
        avisos::pergunta(t, w, h, &format!("{verbo} {}?", l.titulo), &recomp_screen::textos_do_aviso(l));
    }
}

/// A faixa cheia, com o título e as dicas do controle no pé dela. Devolve onde ela começa.
fn faixa_cheia(t: &mut Tela, w: f32, h: f32, titulo: &str, dicas: &str) -> f32 {
    let alto = 1080.0 - FAIXA_Y * 2.0;
    let y = (t.r.h - alto) * 0.5;
    faixa_no_meio(t, w, h, y, alto);
    titulo_da_faixa(t, y + 92.0, titulo);
    t.legendas(t.r.w - MX + 34.0, y + alto - 82.0, 56.0, argb(0xff2a2a2a), 3.0, dicas);
    y
}

/// As linhas das folhas: a largura, e onde o texto do lado começa.
const FW: f32 = 1040.0;
const FX: f32 = MX + FW + 76.0;

/// As opções das fontes para baixar o jogo que o port pede.
fn ofertas(t: &mut Tela, w: f32, h: f32, l: &crate::recomp::Linha) {
    let (ui, s) = (t.ui, t.r.s);
    let jogo = if l.jogo.is_empty() { &l.titulo } else { &l.jogo };
    let y = faixa_cheia(t, w, h, &format!("Baixar {jogo}"), "[A] Baixar e instalar   [Y] Já tenho a cópia   [B] Cancelar");
    let n = ui.recomp_ofertas.len();
    let sel = ui.recomp_oferta.min(n - 1);
    let (topo, passo, alto) = (y + 172.0, 104.0, 92.0);
    let vista = janela(n, sel, 5);
    for (pos, k) in vista.clone().enumerate() {
        let (o, ly, foco) = (&ui.recomp_ofertas[k], topo + passo * pos as f32, k == sel);
        t.ret(MX, ly, FW, alto, 3.0, if foco { argb(0xff4a4a4a) } else { argb(0xff363636) });
        t.fala_ate(R26, MX + 24.0, ly + 32.0, &o.title, FW - 48.0, TEXTO);
        let sub = [o.source.as_str(), o.size.as_str(), o.date.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
        t.fala_ate(R20, MX + 24.0, ly + 64.0, &sub, FW - 48.0, CINZA);
        if foco { t.borda(MX, ly, FW, alto, 7.0, 5.0); }
        t.list.alvo_foco(MX * s, ly * s, FW * s, alto * s, foco, |ui, i| ui.recomp_oferta = i, k);
    }
    trilho(t, MX + FW + 20.0, topo, passo * vista.len() as f32 - (passo - alto), &vista, n);
    let larg = (t.r.w - FX - MX).max(240.0);
    t.fala(S26, FX, topo + 18.0, "O port pede", TEXTO);
    let ly = t.corrido(R26, FX, topo + 58.0, if l.precisa.is_empty() { &l.jogo } else { &l.precisa }, larg, 6, CINZA);
    let depois = if l.precisa_copia { "O jogo entra na fila; quando chegar, o port é instalado com ele." } else { "O jogo entra na fila e o port é instalado agora: ele pede a cópia no menu dele." };
    t.corrido(R26, FX, ly + 26.0, depois, larg, 5, CINZA);
}

/// Os ajustes do port: um por linha, com o valor entre setas no que está em foco.
fn ajustes_do_port(t: &mut Tela, w: f32, h: f32, f: &crate::recomp::FolhaAjustes) {
    let s = t.r.s;
    let y = faixa_cheia(t, w, h, &format!("Ajustes de {}", f.titulo), "[DPAD] Escolher e mudar   [B] Fechar");
    let n = f.linhas.len();
    let (topo, passo, alto) = (y + 172.0, 78.0, 68.0);
    let vista = janela(n, f.sel, 7);
    for (pos, k) in vista.clone().enumerate() {
        let (l, ly, foco) = (&f.linhas[k], topo + passo * pos as f32, k == f.sel);
        let cy = ly + alto * 0.5;
        let cor = if l.ativo { TEXTO } else { argb(0xff6e6e6e) };
        t.ret(MX, ly, FW, alto, 3.0, if foco { argb(0xff4a4a4a) } else { argb(0xff363636) });
        let nome = if l.grupo.is_empty() { l.rotulo.clone() } else { format!("{}  •  {}", l.grupo, l.rotulo) };
        t.fala_ate(R26, MX + 24.0, cy, &nome, FW * 0.52, cor);
        let muda = foco && l.ativo;
        let valor = t.letra(R26).elide(&l.valor, FW * 0.36 * t.fonts.ps5_escala);
        let vw = t.mede(R26, &valor);
        let fim = MX + FW - if muda { 58.0 } else { 24.0 };
        t.fala(R26, fim - vw, cy, &valor, if l.ativo { if foco { TEXTO } else { CINZA } } else { cor });
        if muda { seta(t, fim + 26.0, cy, false); seta(t, fim - vw - 26.0, cy, true); }
        if foco { t.borda(MX, ly, FW, alto, 7.0, 5.0); }
        t.list.alvo_foco(MX * s, ly * s, FW * s, alto * s, foco, |ui, i| if let Some(f) = ui.recomp_ajustes.as_mut() { f.sel = i.min(f.linhas.len().saturating_sub(1)); }, k);
    }
    trilho(t, MX + FW + 20.0, topo, passo * vista.len() as f32 - (passo - alto), &vista, n);
    let larg = (t.r.w - FX - MX).max(240.0);
    if let Some(l) = f.linhas.get(f.sel) { for (k, linha) in t.quebra(S26, &l.rotulo, larg, 2).iter().enumerate() { t.fala(S26, FX, topo + 18.0 + 35.0 * k as f32, linha, TEXTO); } }
    t.corrido(R26, FX, topo + 96.0, &recomp_screen::ajuda_dos_ajustes(f), larg, 11, if f.aviso.is_empty() { CINZA } else { ERRO });
}

/* ------------------------------------------------------------------ */
/* Mods                                                                */
/* ------------------------------------------------------------------ */

const NY: f32 = 258.0;
const NW: f32 = 800.0;
const NH: f32 = 98.0;
const NP: f32 = 110.0;

pub fn os_mods(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        t.list.rect(0.0, 0.0, w, h, config::FUNDO_P, 0.0);
        let at = t.list.mark();
        pagina_dos_mods(t);
        t.chega(at);
        if let Some(p) = ui.mods.pergunta() { opcoes(t, w, h, p); }
    });
}

fn pagina_dos_mods(t: &mut Tela) {
    let (ui, s) = (t.ui, t.r.s);
    let m = &ui.mods;
    let r = &m.r;
    let fim = t.r.w - 98.0;
    let cw = t.mede(R20, &mods::conta(r)).min(620.0);
    t.fala_ate(R20, fim - cw, 92.0, &mods::conta(r), 621.0, CINZA);
    t.ret(fim - cw - 26.0, 86.0, 12.0, 12.0, 6.0, if r.tem_chave { VIVO } else { argb(0xff6e6e6e) });
    let fw = t.menor(crate::ps5ish::M48, 1.0, X0 - 1.0, 88.0, "Mods", 300.0, TEXTO);
    t.menor(D48, 1.0, X0 + fw + 18.0, 88.0, &r.jogo, fim - cw - 60.0 - X0 - fw - 18.0, TEXTO);

    // As ordens, como as abas da biblioteca: a que vale tem o traço verde.
    let mut x = X0 + 24.0;
    for (i, o) in crate::nexus::Ordem::TODAS.iter().enumerate() {
        let lw = t.mede(R26, o.rotulo());
        let vale = i == m.ordem;
        t.fala(R26, x, 176.0, o.rotulo(), if vale { TEXTO } else { CINZA });
        if vale { t.ret(x - 24.0, 202.0, lw + 48.0, 7.0, 3.5, argb(0xff107910)); }
        x += lw + 81.0;
    }
    let resumo = mods::resumo(m);
    let rw = t.mede(R26, &resumo).min(fim - x);
    t.fala_ate(R26, fim - rw, 176.0, &resumo, rw + 1.0, if m.busca.is_empty() { CINZA } else { TEXTO });

    if r.mods.is_empty() {
        let (titulo, dica) = mods::sem_mods(m);
        t.menor(D48, 0.75, X0, NY + 40.0, titulo, fim - X0, TEXTO);
        let y = t.corrido(R26, X0, NY + 92.0, dica, 1300.0, 3, CINZA);
        let (msg, erro) = if m.aviso.is_empty() { (&r.resultado, r.erro) } else { (&m.aviso, false) };
        t.corrido(R26, X0, y + 24.0, msg, 1300.0, 3, if erro { ERRO } else { TEXTO });
        t.dica(&m.legendas());
        return;
    }

    let n = r.mods.len();
    let sel = m.sel.min(n - 1);
    let vista = janela(n, sel, ((t.r.h - PE_L - NY + NP - NH) / NP) as usize);
    for (pos, k) in vista.clone().enumerate() {
        let (o, y, foco) = (&r.mods[k], NY + NP * pos as f32, k == sel);
        t.ret(X0, y, NW, NH, 4.0, if foco { BLOCO_FOCO } else { argb(0xff2b2b2b) });
        let mw = NH * mods::PROPORCAO;
        let letra = t.letra(S26);
        mods::foto(t.list, letra, m, o, &o.miniatura, X0 * s, y * s, mw * s, NH * s, 4.0 * s);
        let anda = r.andamento.as_ref().filter(|a| a.id == o.id);
        let instalado = r.instalados.contains_key(&o.id);
        let (g, rotulo, cor) = match anda {
            Some(a) if a.fracao >= 0.0 => (icon::DOWNLOAD, format!("{:.0}%", a.fracao.min(1.0) * 100.0), TEXTO),
            Some(_) => (icon::DOWNLOAD, "Instalando…".to_string(), TEXTO),
            None if instalado => (icon::CHECK, "Instalado".to_string(), VIVO),
            None => (icon::HEART, mods::compacto(o.endossos), CINZA),
        };
        let rw = t.mede(R20, &rotulo);
        let rx = X0 + NW - 24.0 - rw;
        t.fala(R20, rx, y + 66.0, &rotulo, cor);
        t.fino(g, rx - 20.0, y + 65.0, 24.0, cor);
        let x = X0 + mw + 22.0;
        t.fala_ate(R26, x, y + 34.0, &o.nome, X0 + NW - 24.0 - x, TEXTO);
        let sub = [if o.adulto { "18+" } else { "" }, &o.autor, &o.categoria].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
        t.fala_ate(R20, x, y + 66.0, &sub, rx - 44.0 - x, CINZA);
        if let Some(a) = anda {
            t.ret(x, y + NH - 10.0, X0 + NW - 24.0 - x, 4.0, 2.0, argb(0xff5a5a5a));
            if a.fracao > 0.0 { t.ret(x, y + NH - 10.0, ((X0 + NW - 24.0 - x) * a.fracao.min(1.0)).max(4.0), 4.0, 2.0, BRANCO); }
        }
        if foco { t.borda(X0, y, NW, NH, 7.0, 6.0); }
        t.list.alvo_clique(X0 * s, y * s, NW * s, NH * s, foco, |ui, i| ui.mods.sel = i, k);
    }
    // Do total do site, e não só do que já veio.
    let total = r.total.max(n);
    trilho(t, X0 + NW + 20.0, NY, NP * vista.len() as f32 - (NP - NH), &vista, total);
    o_mod(t, &r.mods[sel]);
    t.dica(&m.legendas());
}

fn o_mod(t: &mut Tela, o: &crate::nexus::Mod) {
    let (ui, s) = (t.ui, t.r.s);
    let m = &ui.mods;
    let x = X0 + NW + 68.0;
    let larg = t.r.w - 98.0 - x;
    let pe = t.r.h - PE_L - 110.0;
    let fw = (larg * 0.56).min(520.0);
    let fh = fw / mods::PROPORCAO;
    let letra = t.letra(S26);
    mods::foto(t.list, letra, m, o, mods::foto_a_mostra(m, o), x * s, NY * s, fw * s, fh * s, 4.0 * s);
    let marca = mods::marca_da_foto(m, o);
    if !marca.is_empty() {
        let mw = t.mede(R20, &marca) + 26.0;
        t.ret(x + fw - mw - 10.0, NY + fh - 44.0, mw, 34.0, 4.0, argb(0xd0101010));
        t.fala(R20, x + fw - mw + 3.0, NY + fh - 27.0, &marca, BRANCO);
    }
    let (tx, tl) = (x + fw + 28.0, larg - fw - 28.0);
    let mut y = NY + 18.0;
    for linha in t.quebra(M40, &o.nome, tl / 0.80, 3) { t.menor(M40, 0.80, tx, y, &linha, tl, TEXTO); y += 40.0; }
    let quem = [if o.autor.is_empty() { String::new() } else { format!("por {}", o.autor) }, o.categoria.clone(), if o.adulto { "18+".into() } else { String::new() }];
    let quem = quem.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  •  ");
    y += 4.0;
    for linha in t.quebra(R20, &quem, tl, 2) { t.fala(R20, tx, y, &linha, CINZA); y += 28.0; }
    y += 10.0;
    for (g, valor, nome) in [(icon::HEART, o.endossos, "endossos"), (icon::DOWNLOAD, o.downloads, "downloads")] {
        if y > NY + fh - 8.0 { break; }
        t.fino(g, tx + 12.0, y, 26.0, TEXTO);
        t.fala_ate(R20, tx + 34.0, y + 1.0, &format!("{} {nome}", mods::compacto(valor)), tl - 34.0, TEXTO);
        y += 32.0;
    }

    let mut y = NY + fh + 36.0;
    for linha in t.quebra(R26, &o.resumo, larg, 5) {
        if y > pe - 150.0 { break; }
        t.fala(R26, x, y, &linha, TEXTO);
        y += 35.0;
    }
    y += 12.0;
    for (nome, valor) in mods::campos(m, o) {
        y = campo(t, x, y, larg, nome, &valor, 2, pe - 22.0, match nome { mods::INSTALADO_EM => VIVO, "Página" => CINZA, _ => TEXTO });
    }

    // O pé: o andamento, ou o que a última ação disse.
    let y = pe + 16.0;
    if let Some(a) = m.r.andamento.as_ref() {
        let nome = if a.nome.is_empty() { m.r.mods.iter().find(|x| x.id == a.id).map_or("mod", |x| x.nome.as_str()) } else { a.nome.as_str() };
        let mut medida = if a.fracao >= 0.0 { format!("{:.0}%", a.fracao.min(1.0) * 100.0) } else { String::new() };
        if a.bytes_por_segundo > 0 { medida += &format!("  •  {:.1} MB/s", a.bytes_por_segundo as f64 / 1_048_576.0).replace('.', ","); }
        let mw = t.mede(R20, &medida);
        t.fala(R20, x + larg - mw, y + 28.0, &medida, TEXTO);
        t.ret(x, y, larg, 8.0, 4.0, argb(0xff3f3f3f));
        if a.fracao > 0.0 { t.ret(x, y, (larg * a.fracao.min(1.0)).max(8.0), 8.0, 4.0, BRANCO); }
        t.fala_ate(R26, x, y + 34.0, nome, larg - mw - 24.0, TEXTO);
        t.fala_ate(R20, x, y + 70.0, &a.etapa, larg, CINZA);
    } else {
        let (msg, tom) = mods::recado(m, o);
        let cor = match tom { mods::Tom::Neutro => TEXTO, mods::Tom::Alerta => AMARELO, mods::Tom::Erro => ERRO, mods::Tom::Bom => VIVO };
        for (k, linha) in t.quebra(R20, msg, larg, 3).iter().enumerate() { t.fala(R20, x, y + 6.0 + 28.0 * k as f32, linha, cor); }
    }
}

/// A pergunta de um instalador: os grupos com as opções de marcar, o botão de continuar e, do
/// lado, o que a opção em foco faz.
fn opcoes(t: &mut Tela, w: f32, h: f32, p: &crate::nexus::Pergunta) {
    let (ui, s) = (t.ui, t.r.s);
    let m = &ui.mods;
    let y = faixa_cheia(t, w, h, &p.titulo, "[A] Marcar   [X] Continuar   [B] Cancelar");
    t.fala_ate(R20, MX, y + 146.0, &p.sub, t.r.w - MX * 2.0, CINZA);
    enum L { Grupo(usize), Opcao(usize, usize), Continuar }
    // Cada linha, onde ela começa, a altura e o número dela no foco.
    let mut linhas = Vec::new();
    let (mut yy, mut k) = (0.0f32, 0usize);
    for (g, grupo) in p.grupos.iter().enumerate() {
        linhas.push((L::Grupo(g), yy, 54.0, None));
        yy += 54.0;
        for o in 0..grupo.opcoes.len() { linhas.push((L::Opcao(g, o), yy, 68.0, Some(k))); yy += 78.0; k += 1; }
        yy += 6.0;
    }
    linhas.push((L::Continuar, yy + 10.0, 92.0, Some(k)));
    let foco = m.foco.min(k);
    let (topo, alto) = (y + 176.0, 520.0);
    let (fy, fh) = linhas.iter().find(|l| l.3 == Some(foco)).map_or((0.0, 0.0), |l| (l.1, l.2));
    // O nome do grupo da opção em foco fica à vista junto com ela.
    let rola = (fy + fh + 10.0 - alto).max(0.0).min((fy - 64.0).max(0.0));
    for (linha, ly, lh, k) in &linhas {
        let ly = topo + ly - rola;
        if ly < topo - 1.0 || ly + lh > topo + alto + 1.0 { continue; }
        let em_foco = *k == Some(foco);
        let ir = |ui: &mut UiState, i: usize| ui.mods.foco = i;
        match linha {
            L::Grupo(g) => {
                let g = &p.grupos[*g];
                let como = mods::quantas(g.tipo);
                t.fala_ate(S26, MX, ly + 28.0, &if g.nome.is_empty() { como.to_string() } else { format!("{} ({como})", g.nome) }, FW, TEXTO);
            }
            L::Opcao(g, o) => {
                let (grupo, op) = (&p.grupos[*g], &p.grupos[*g].opcoes[*o]);
                let marcada = m.marcas.get(*g).and_then(|l| l.get(*o)).copied().unwrap_or(op.marcada);
                let cor = if op.travada && !marcada { argb(0xff6e6e6e) } else { TEXTO };
                let cy = ly + lh * 0.5;
                t.ret(MX, ly, FW, *lh, 3.0, if em_foco { argb(0xff4a4a4a) } else { argb(0xff363636) });
                // Redonda quando só uma cabe, quadrada quando são várias.
                let (mx, d) = (MX + 24.0, 32.0);
                let redonda = matches!(grupo.tipo, Quantas::Uma | Quantas::AteUma);
                t.list.bordered(mx * s, (cy - 16.0) * s, d * s, d * s, alpha(BRANCO, 0.0), cor, 2.0 * s, if redonda { 16.0 } else { 3.0 } * s);
                if marcada { if redonda { t.ret(mx + 8.0, cy - 8.0, 16.0, 16.0, 8.0, cor); } else { t.fino(icon::CHECK, mx + 16.0, cy + 0.5, 25.0, cor); } }
                let nota = if !op.travada { "" } else if marcada { "obrigatória" } else { "indisponível" };
                let nw = t.mede(R20, nota);
                t.fala(R20, MX + FW - 24.0 - nw, cy, nota, CINZA);
                t.fala_ate(R26, MX + 78.0, cy, &op.nome, FW - 130.0 - nw, cor);
                if em_foco { t.borda(MX, ly, FW, *lh, 7.0, 5.0); }
                t.list.alvo_clique(MX * s, ly * s, FW * s, lh * s, em_foco, ir, k.unwrap_or(0));
            }
            L::Continuar => { botao(t, MX, ly, "Continuar", em_foco, ir, k.unwrap_or(0)); }
        }
    }
    let larg = (t.r.w - FX - MX).max(240.0);
    let op = p.grupos.iter().flat_map(|g| &g.opcoes).nth(foco);
    let mut ly = topo + 28.0;
    if let Some(op) = op {
        for linha in t.quebra(S26, &op.nome, larg, 3) { t.fala(S26, FX, ly, &linha, TEXTO); ly += 35.0; }
        ly = t.corrido(R26, FX, ly + 6.0, &op.descricao, larg, 9, CINZA);
    }
    t.corrido(R26, FX, ly + 24.0, &m.aviso, larg, 4, AMARELO);
}
