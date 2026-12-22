//! O que aparece por cima das telas no tema Xbox Series: a pergunta, o menu de contexto, a
//! chamada, a party, a mensagem nova e o download do perfil.
//!
//! AS MEDIDAS SÃO DO CONSOLE, lidas de capturas de 1920×1080: a pergunta é uma faixa de ponta a
//! ponta, com o título em cima e os botões em maiúsculas no pé, à esquerda; o menu de contexto é
//! um cartão de 452 no meio da tela, com uma linha a cada 72; o aviso é a pílula de 580×100 a 60
//! da borda de baixo.
//!
//! OS BOTÕES DA PERGUNTA TÊM FOCO, como no console: os lados andam e o A responde. Cada um vale
//! um botão do controle (`Tecla`), que é o que as telas já entendiam; os atalhos continuam.

use super::{guia::{BALOES, FONE}, *};
use crate::{
    ps5ish::{D48, D80, M26},
    social_screen as casa,
    whatsapp::Fase,
};

const TEXTO: Color = argb(0xfff0f0f0);
const CINZA: Color = argb(0xffb4b4b4);
/// A faixa da pergunta, os botões dela parados e em foco.
const FAIXA_P: Color = argb(0xff2a2a2a);
const BOTAO_P: Color = argb(0xff343434);
const BOTAO_FOCO: Color = argb(0xff474749);
/// A margem do que está na faixa.
pub(super) const MX: f32 = 146.0;
const BOTAO_W: f32 = 308.0;
const BOTAO_H: f32 = 92.0;
/// A faixa cheia: do 134 ao 946.
pub(super) const FAIXA_Y: f32 = 134.0;
const PASSO_L: f32 = 35.0;
/// A caixa das chamadas: onde ela acaba, em cima das dicas do controle.
const CAIXA_FIM: f32 = 98.0;
const CAIXA_PE: f32 = 138.0;
const CAIXA_COR: Color = argb(0xf2181818);
const VIVO: Color = argb(0xff6ccb5f);

/* ------------------------------------------------------------------ */
/* A pergunta                                                          */
/* ------------------------------------------------------------------ */

/// O botão do controle que uma resposta vale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tecla { A, B, X, Y }

/// Em que resposta está o foco, e de que pergunta ele é: outra pergunta começa na primeira.
#[derive(Clone, Copy, Debug, Default)]
pub struct Escolha { quem: u64, sel: usize }

impl Escolha { pub(super) fn marca(&self) -> u64 { mistura(&[self.quem, self.sel as u64]) } }

/// A pergunta na tela agora: quem ela é e as respostas.
fn aberta(ui: &UiState) -> Option<(u64, Vec<(&'static str, Tecla)>)> {
    if ui.tema != crate::temas::Tema::Xbox { return None; }
    let id = |k: u64, texto: &str| texto.bytes().fold(0xcbf2_9ce4_8422_2325u64 ^ k, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1;
    let c = &ui.social.chamada;
    if c.fase == Fase::Chegando { return Some((id(1, &c.chave), vec![("Atender", Tecla::A), ("Recusar", Tecla::B)])); }
    if ui.screen == Screen::Library && ui.source_filter == recomp_screen::ABA && ui.recomp_aviso {
        let l = recomp_screen::em_foco(ui)?;
        return Some((id(2, &l.chave), recomp_screen::respostas(ui, l)));
    }
    if ui.screen == Screen::Console && ui.console.page == Page::Tarefas && ui.console.confirm_yes {
        return Some((id(3, ""), vec![("Encerrar", Tecla::A), ("Cancelar", Tecla::B)]));
    }
    None
}

/// Há uma pergunta com botões por cima da tela?
pub fn perguntando(ui: &UiState) -> bool { aberta(ui).is_some() }

fn em_foco(ui: &UiState, quem: u64, n: usize) -> usize {
    let e = ui.xbox.pergunta;
    if e.quem == quem { e.sel.min(n.saturating_sub(1)) } else { 0 }
}

/// Os lados andam nas respostas. Com o A, devolve a que está em foco.
pub fn responder(ui: &mut UiState, esquerda: u32, direita: u32, aceitou: bool) -> Option<Tecla> {
    let (quem, respostas) = aberta(ui)?;
    let n = respostas.len();
    let sel = em_foco(ui, quem, n).saturating_add(direita as usize).min(n - 1).saturating_sub(esquerda as usize);
    ui.xbox.pergunta = Escolha { quem, sel };
    aceitou.then(|| respostas[sel].1)
}

/// O "Encerrar?" do gerenciador é uma pergunta com botões: enquanto ela está aberta o
/// controle anda neles, e não na lista de trás.
pub fn entrada_da_pergunta(ui: &mut UiState, e: &mut Input) {
    if ui.console.page != Page::Tarefas || !perguntando(ui) { return; }
    let tecla = responder(ui, e.left, e.right, e.accept);
    *e = Input { accept: tecla == Some(Tecla::A), back: e.back || tecla == Some(Tecla::B), linhas: e.linhas, windows: e.windows, ..Default::default() };
}

/// Fechada a pergunta, a próxima começa na primeira resposta, mesmo que seja a mesma.
pub(super) fn arrumar(ui: &mut UiState) {
    if ui.xbox.pergunta.quem != 0 && !perguntando(ui) { ui.xbox.pergunta = Escolha::default(); }
}

fn ir_para_a_resposta(ui: &mut UiState, i: usize) {
    if let Some((quem, _)) = aberta(ui) { ui.xbox.pergunta = Escolha { quem, sel: i }; }
}

/// Um botão das perguntas do console: o nome em maiúsculas, no meio. Devolve a largura.
#[allow(clippy::too_many_arguments)]
pub(super) fn botao(t: &mut Tela, x: f32, y: f32, nome: &str, foco: bool, ir: fn(&mut UiState, usize), k: usize) -> f32 {
    let (s, nome) = (t.r.s, nome.to_uppercase());
    let lw = t.mede(M26, &nome) * 0.96;
    let w = (lw + 60.0).max(BOTAO_W);
    t.ret(x, y, w, BOTAO_H, 4.0, if foco { BOTAO_FOCO } else { BOTAO_P });
    t.menor(M26, 0.96, x + (w - lw) * 0.5, y + BOTAO_H * 0.5, &nome, w, TEXTO);
    if foco { t.borda(x, y, w, BOTAO_H, 8.0, 5.0); }
    t.list.alvo_foco(x * s, y * s, w * s, BOTAO_H * s, foco, ir, k);
    w
}

/// A tela de trás apagada, e a faixa de ponta a ponta.
pub(super) fn faixa_no_meio(t: &mut Tela, w: f32, h: f32, y: f32, alto: f32) {
    let s = t.r.s;
    t.list.rect(0.0, 0.0, w, h, alpha(argb(0xff101010), 0.84), 0.0);
    layout::alvos_cobrir();
    t.list.rect(0.0, y * s, w, alto * s, FAIXA_P, 0.0);
}

/// O título de uma faixa, em 60 (menor quando não cabe).
pub(super) fn titulo_da_faixa(t: &mut Tela, y: f32, titulo: &str) {
    let larg = t.r.w - MX * 2.0;
    let k = (larg / t.mede(D80, titulo).max(1.0)).clamp(0.55, 0.75);
    t.menor(D80, k, MX, y, titulo, larg, TEXTO);
}

/// A pergunta aberta, com o título, os parágrafos e as respostas dela.
pub(super) fn pergunta(t: &mut Tela, w: f32, h: f32, titulo: &str, textos: &[String]) {
    let Some((quem, respostas)) = aberta(t.ui) else { return };
    let larg = (t.r.w - MX * 2.0).min(1500.0);
    let partes: Vec<Vec<String>> = textos.iter().filter(|p| !p.is_empty()).map(|p| t.quebra(R26, p, larg, 5)).collect();
    let linhas: usize = partes.iter().map(Vec::len).sum::<usize>() + partes.len().saturating_sub(1);
    let alto = (104.0 + 90.0 + linhas as f32 * PASSO_L + 60.0 + BOTAO_H + 84.0).clamp(500.0, t.r.h);
    let y = (t.r.h - alto) * 0.5;
    faixa_no_meio(t, w, h, y, alto);
    titulo_da_faixa(t, y + 104.0, titulo);
    let mut ly = y + 194.0;
    for p in &partes {
        for l in p { t.fala(R26, MX, ly, l, TEXTO); ly += PASSO_L; }
        ly += PASSO_L;
    }
    let sel = em_foco(t.ui, quem, respostas.len());
    let (mut x, by) = (MX, y + alto - 84.0 - BOTAO_H);
    for (k, (nome, _)) in respostas.iter().enumerate() { x += botao(t, x, by, nome, k == sel, ir_para_a_resposta, k) + 16.0; }
}

/* ------------------------------------------------------------------ */
/* O menu de contexto                                                  */
/* ------------------------------------------------------------------ */

#[derive(Default)]
pub(super) struct Item<'a> {
    pub icone: Option<char>,
    pub nome: std::borrow::Cow<'a, str>,
    /// À direita, em cinza: quantos há, por exemplo.
    pub lado: std::borrow::Cow<'a, str>,
}

/// O cartão no meio da tela, com o nome do que ele trata e uma ação por linha.
#[allow(clippy::too_many_arguments)]
pub(super) fn menu(t: &mut Tela, w: f32, h: f32, titulo: &str, itens: &[Item], sel: usize, clicou: bool, ir: fn(&mut UiState, usize)) {
    const PASSO: f32 = 72.0;
    const ANTES: f32 = 138.0;
    const DEPOIS: f32 = 34.0;
    let s = t.r.s;
    if itens.is_empty() { return; }
    let cabem = (((t.r.h - 100.0 - ANTES - DEPOIS) / PASSO) as usize + 1).min(itens.len());
    let sel = sel.min(itens.len() - 1);
    let primeira = sel.saturating_sub(cabem / 2).min(itens.len() - cabem);
    let ha_lado = itens.iter().any(|i| !i.lado.is_empty());
    let pede = itens.iter().map(|i| t.mede(R26, &i.nome) + if ha_lado { t.mede(R26, &i.lado) + 50.0 } else { 0.0 }).fold(0.0, f32::max);
    let larg = (90.0 + pede + 32.0).clamp(452.0, 860.0);
    let alto = ANTES + PASSO * (cabem - 1) as f32 + DEPOIS;
    let (x, y) = ((t.r.w - larg) * 0.5, (t.r.h - alto) * 0.5);
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.80), 0.0);
    layout::alvos_cobrir();
    t.ret(x, y, larg, alto, 15.0, argb(0xff2f2f2f));
    t.menor(D48, 0.75, x + 31.0, y + 55.0, titulo, larg - 62.0, TEXTO);
    let mut anel = None;
    for (k, i) in itens.iter().enumerate().skip(primeira).take(cabem) {
        let cy = y + ANTES + PASSO * (k - primeira) as f32;
        let foco = k == sel;
        if foco {
            t.ret(x, cy - 28.0, larg, 56.0, 0.0, argb(0xff434343));
            anel = Some(cy - 28.0);
        }
        if let Some(g) = i.icone { t.fino(g, x + 45.0, cy, 32.0, TEXTO); }
        let lw = t.mede(R26, &i.lado);
        if lw > 0.0 { t.fala(R26, x + larg - 32.0 - lw, cy, &i.lado, CINZA); }
        t.fala_ate(R26, x + 90.0, cy, &i.nome, larg - 122.0 - lw, TEXTO);
        let ret = [x * s, (cy - 36.0) * s, larg * s, PASSO * s];
        if clicou { t.list.alvo_agir(ret[0], ret[1], ret[2], ret[3], ir, k); } else { t.list.alvo_foco(ret[0], ret[1], ret[2], ret[3], foco, ir, k); }
    }
    if itens.len() > cabem {
        let trilho = alto - ANTES - 10.0;
        let pega = (trilho * cabem as f32 / itens.len() as f32).max(30.0);
        t.ret(x + larg - 9.0, y + ANTES - 24.0 + (trilho - pega) * primeira as f32 / (itens.len() - cabem) as f32, 4.0, pega, 2.0, argb(0xff8a8a8a));
    }
    if let Some(ay) = anel { t.borda(x, ay, larg, 56.0, 6.0, 7.0); }
}

/// O menu de ações de uma pessoa ou de uma mensagem (X), fora dos painéis do guia.
pub fn acoes(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let Some(m) = ui.social.menu.as_ref() else { return };
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let itens: Vec<Item> = m.itens.iter().enumerate().map(|(i, item)| Item {
            icone: Some(item.icone),
            nome: if i == m.sel && item.perigo && m.armado { "Aperte A de novo para confirmar".into() } else { item.rotulo.as_str().into() },
            lado: "".into(),
        }).collect();
        menu(t, w, h, &m.titulo, &itens, m.sel, false, |ui, i| if let Some(m) = ui.social.menu.as_mut() {
            if m.sel != i { m.armado = false; }
            m.sel = i;
        });
    });
}

/// Os consoles dos Clássicos, e a ordem do Catálogo.
pub fn seletor(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    let ordens = ui.source_filter == layout::ABA_CATALOGO;
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let itens: Vec<Item> = ui.seletor_lista.iter().enumerate().map(|(k, (nome, quantos))| {
            let ordem = crate::listas::Ordem::TODAS.get(k).filter(|_| ordens);
            let marcado = if ordens { ordem == Some(&ui.ordem_catalogo) } else { *nome == ui.console_classicos };
            Item {
                icone: marcado.then_some(icon::CHECK),
                nome: nome.unwrap_or("Todos os consoles").into(),
                lado: ordem.map_or_else(|| layout::thousands(*quantos as u32).into(), |o| o.explica().into()),
            }
        }).collect();
        menu(t, w, h, if ordens { "Ordenar por" } else { "Escolher console" }, &itens, ui.seletor_sel, true, layout::escolher_no_seletor);
    });
}

/// O código do login do Xbox: a faixa, com o endereço e o código grande.
pub fn codigo_do_login(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let alto = 560.0;
        let y = (t.r.h - alto) * 0.5;
        faixa_no_meio(t, w, h, y, alto);
        titulo_da_faixa(t, y + 104.0, "Entrar na conta do Xbox");
        let link = ui.xbox_link.trim_start_matches("https://").trim_start_matches("www.").to_string();
        t.fala_ate(R26, MX, y + 194.0, &format!("No celular ou no PC, acesse {link} e digite este código:"), t.r.w - MX * 2.0, TEXTO);
        let cw = t.mede(D80, &ui.xbox_codigo);
        t.ret(MX, y + 246.0, cw + 96.0, 140.0, 4.0, argb(0xff1a1a1a));
        t.menor(D80, 1.0, MX + 48.0, y + 317.0, &ui.xbox_codigo, cw + 10.0, BRANCO);
        t.fala(R26, MX, y + alto - 104.0, "Uma vez só: depois o Tungsten entra sozinho.", CINZA);
    });
}

/* ------------------------------------------------------------------ */
/* As caixas e a pílula                                                */
/* ------------------------------------------------------------------ */

/// Onde as caixas se empilham: no canto de baixo, em cima das dicas do controle, ou, com uma
/// conversa aberta, no alto dela, que embaixo está o campo da mensagem.
struct Canto { y: f32, desce: bool, larg: f32 }

impl Canto {
    fn da_tela(t: &Tela) -> Canto {
        if t.ui.screen == Screen::Social && !na_pilha(t.ui) { Canto { y: 142.0, desce: true, larg: 776.0 } }
        // A saída de um aviso do Windows fica no pé, no meio: as caixas sobem.
        else { Canto { y: t.r.h - if t.ui.aviso_janela.is_empty() { CAIXA_PE } else { 176.0 }, desce: false, larg: t.r.w - 2.0 * CAIXA_FIM } }
    }

    /// O lugar da próxima caixa, desta altura.
    fn vaga(&mut self, alto: f32) -> f32 {
        let y = if self.desce { self.y } else { self.y - alto };
        self.y = if self.desce { y + alto + 14.0 } else { y - 14.0 };
        y
    }
}

/// As dicas em quantas linhas for preciso para caber em `larg`, com a largura da maior.
fn em_linhas(t: &mut Tela, dicas: &str, larg: f32) -> (Vec<String>, f32) {
    let mede = |t: &mut Tela, texto: &str| {
        let at = t.list.mark();
        let w = t.legenda(0.0, 0.0, texto);
        t.list.apagar(at);
        w
    };
    let (mut linhas, mut maior) = (Vec::<String>::new(), 0.0f32);
    for d in dicas.split("   ").filter(|d| !d.is_empty()) {
        let junto = linhas.last().map(|l| format!("{l}   {d}")).filter(|l| mede(t, l) <= larg);
        match junto { Some(l) => if let Some(u) = linhas.last_mut() { *u = l; }, None => linhas.push(d.to_string()) }
    }
    for l in &linhas { maior = maior.max(mede(t, l)); }
    (linhas, maior)
}

/// Uma caixa do canto: o disco com o ícone, o nome, o que vem depois em cinza e, embaixo, o que
/// os botões fazem.
#[allow(clippy::too_many_arguments)]
fn caixa(t: &mut Tela, canto: &mut Canto, icone: char, cor: Color, nome: &str, resto: &str, dicas: &str) {
    let (linhas, dw) = em_linhas(t, dicas, canto.larg - 50.0);
    let cabe = canto.larg - 128.0;
    let nw = t.mede(S26, nome).min(cabe);
    let rw = if resto.is_empty() { 0.0 } else { t.mede(R26, resto).min((cabe - nw - 14.0).max(0.0)) };
    let larg = (92.0 + nw + if rw > 0.0 { 14.0 + rw } else { 0.0 }).max(20.0 + dw) + 30.0;
    let alto = if linhas.is_empty() { 72.0 } else { 78.0 + 48.0 * linhas.len() as f32 };
    let (x, y) = (t.r.w - CAIXA_FIM - larg, canto.vaga(alto));
    t.ret(x, y, larg, alto, 5.0, CAIXA_COR);
    t.ret(x + 22.0, y + 14.0, 44.0, 44.0, 22.0, cor);
    t.fino(icone, x + 44.0, y + 36.0, 26.0, BRANCO);
    t.fala_ate(S26, x + 84.0, y + 36.0, nome, nw + 1.0, BRANCO);
    if rw > 0.0 { t.fala_ate(R26, x + 98.0 + nw, y + 36.0, resto, rw + 1.0, CINZA); }
    for (k, l) in linhas.iter().enumerate() { t.legenda(x + 24.0, y + 92.0 + 48.0 * k as f32, l); }
}

/// A pílula do console: o disco à esquerda e as duas linhas. `desde`: há quanto tempo apareceu;
/// `ate`: quando ela sai.
fn pilula(t: &mut Tela, icone: char, titulo: &str, sub: &str, desde: f32, ate: f32) {
    let abre = trecho(desde, 0.12, 0.34) * (1.0 - trecho(desde, ate - 0.45, 0.30));
    let some = trecho(desde, 0.0, 0.14) * (1.0 - trecho(desde, ate - 0.16, 0.16));
    let (h, s) = (100.0, t.r.s);
    let cheia = (118.0 + t.mede(S26, titulo).max(t.mede(R26, sub)) + 44.0).clamp(580.0, 900.0);
    let w = h + (cheia - h) * abre;
    let (x, y) = ((t.r.w - w) * 0.5, t.r.h - 160.0);
    let at = t.list.mark();
    for k in 0..8 {
        let f = 1.0 + k as f32 * 2.0;
        t.list.bordered((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, alpha(PRETO, 0.0), alpha(PRETO, 0.26 * (1.0 - k as f32 / 8.0)), 2.0 * s, (50.0 + f) * s);
    }
    t.ret(x, y, w, h, 50.0, argb(0xff0b560e));
    t.ret(x, y, h, h, 50.0, argb(0xff16a01a));
    t.fino(icone, x + 50.0, y + 50.0, 42.0, BRANCO);
    if abre >= 1.0 {
        let p = trecho(desde, 0.44, 0.18);
        t.fala_ate(S26, x + 118.0, y + 33.0, titulo, w - 162.0, alpha(BRANCO, p));
        t.fala_ate(R26, x + 118.0, y + 69.0, sub, w - 162.0, alpha(BRANCO, p));
    }
    if some < 1.0 { t.list.shift_fade(at, 0.0, 0.0, some); }
}

/// Quanto tempo a mensagem nova fica na tela.
const MENSAGEM: f32 = 4.5;

/// Tudo o que fica por cima de qualquer tela: a chamada, a party, o download do perfil e a
/// mensagem nova. As caixas se empilham no canto, em cima das dicas do controle.
pub fn por_cima(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        if casa::video_da_chamada(ui) && ui.social.tela_cheia { return video_cheio(t, w, h); }
        let mut canto = Canto::da_tela(t);
        if let Some(e) = &ui.perfil.pct { if ui.perfil.aviso { baixando_o_perfil(t, &mut canto, *e); } }
        party(t, &mut canto);
        chamada(t, &mut canto);
        if let Some((quem, msg, desde)) = &ui.social.banner {
            let d = desde.elapsed().as_secs_f32();
            if d < MENSAGEM { pilula(t, BALOES, quem, msg, d, MENSAGEM); }
        } else if let Some(fim) = ui.perfil.concluido.filter(|_| ui.perfil.aviso && ui.perfil.pct.is_none()) {
            let (d, ate) = (fim.elapsed().as_secs_f32(), crate::perfil_screen::AVISO_CONCLUIDO);
            let n = ui.perfil.dados.as_ref().map_or(0, |p| p.jogos.len() + p.retro.len());
            let sub = if n > 0 { format!("{n} jogos com conquistas") } else { "Abra pela sua foto, no alto".to_string() };
            if d < ate { pilula(t, icon::CHECK, "Perfil baixado", &sub, d, ate); }
        }
        // Quem liga fica por cima de tudo: é uma pergunta.
        let c = &ui.social.chamada;
        if c.fase == Fase::Chegando {
            let servico = if c.discord { "Discord" } else { "WhatsApp" };
            let tipo = if c.grupo { format!("Chamada de voz em grupo no {servico}") } else { format!("Chamada de voz no {servico}") };
            let sub = if c.grupo && !c.participantes.is_empty() { format!("{} chamou o grupo.", c.participantes[0]) }
                else if c.video { "É uma chamada de vídeo: o Tungsten atende só com voz.".to_string() } else { String::new() };
            pergunta(t, w, h, &format!("{} está chamando", c.com), &[tipo, sub]);
        }
    });
}

/// O vídeo da chamada na tela inteira, com as dicas no canto.
fn video_cheio(t: &mut Tela, w: f32, h: f32) {
    let c = &t.ui.social.chamada;
    t.list.rect(0.0, 0.0, w, h, PRETO, 0.0);
    layout::alvos_cobrir();
    t.list.media(0.0, 0.0, w, h, 1.0, 0.5, 0.0);
    let assistir = if !c.assistindo.is_empty() { "   [LT] Parar de assistir" } else if !c.ao_vivo.is_empty() { "   [LT] Assistir" } else { "" };
    t.dica(&format!("[A] Sair da tela cheia{assistir}"));
    let nome = if c.assistindo.is_empty() { c.com.clone() } else { format!("{} · ao vivo", c.assistindo) };
    let nw = t.mede(R26, &nome).min(900.0);
    t.ret(98.0, t.r.h - 120.0, nw + 44.0, 56.0, 3.0, argb(0xff070707));
    t.fala_ate(R26, 120.0, t.r.h - 91.0, &nome, nw + 1.0, BRANCO);
}

fn chamada(t: &mut Tela, canto: &mut Canto) {
    use crate::xbox_social::{ABA_DISCORD, ABA_WHATSAPP};
    let ui = t.ui;
    let c = &ui.social.chamada;
    if matches!(c.fase, Fase::Nenhuma | Fase::Chegando) { return; }
    let (aba, servico) = if c.discord { (ABA_DISCORD, "Discord") } else { (ABA_WHATSAPP, "WhatsApp") };
    let acabou = c.fase == Fase::Encerrada;
    let nome = if acabou { if c.aviso.is_empty() { "Chamada encerrada" } else { c.aviso.as_str() } } else { c.com.as_str() };
    let mut resto: Vec<String> = Vec::new();
    match c.fase {
        Fase::Chamando => resto.push("chamando…".into()),
        Fase::Conectando => resto.push("conectando…".into()),
        Fase::EmCurso => {
            if c.grupo { resto.push(format!("{} na chamada", c.participantes.len() + 1)); }
            resto.push(crate::whatsapp::duracao(c.inicio.map(|i| i.elapsed()).unwrap_or_default()));
        }
        _ => {}
    }
    if !acabou {
        if c.transmitindo { resto.push("ao vivo".into()); }
        if !c.assistindo.is_empty() { resto.push(format!("vendo {}", c.assistindo)); }
        // O aviso da câmera (sem câmera, câmera ocupada...) vai junto do tempo.
        if !c.aviso.is_empty() { resto.push(c.aviso.clone()); }
    }
    let dicas = if acabou { String::new() }
        else if ui.screen != Screen::Social || ui.social.aba != aba { resto.push(format!("no {servico}, em Amigos")); String::new() }
        else {
            let mut d = format!("[Y] Desligar   [X] {}", if c.mudo { "Ativar o microfone" } else { "Silenciar" });
            if c.discord {
                d += &format!("   [MENU] {}   [RT] {}", if c.camera { "Sem câmera" } else { "Câmera" }, if c.transmitindo { "Parar a tela" } else { "Tela" });
                if !c.assistindo.is_empty() { d += "   [LT] Parar de assistir"; } else if let Some(quem) = c.ao_vivo.first() { d += &format!("   [LT] Assistir {quem}"); }
                if c.tela { d += "   [A] Tela cheia"; }
            }
            d
        };
    caixa(t, canto, if c.mudo { icon::MUTE } else { icon::PHONE }, if acabou { argb(0xff5a5a5a) } else { VERDE }, nome, &resto.join("  •  "), &dicas);
    // O vídeo, junto da caixa: os outros em grade e esta câmera no canto.
    if casa::video_da_chamada(ui) {
        let s = t.r.s;
        let cabe = if canto.desce { t.r.h - 230.0 - canto.y } else { canto.y - 156.0 };
        let alto = cabe.min(630.0).min(canto.larg * 9.0 / 16.0);
        let larg = alto * 16.0 / 9.0;
        let (x, y) = (t.r.w - CAIXA_FIM - larg, canto.vaga(alto));
        t.ret(x - 4.0, y - 4.0, larg + 8.0, alto + 8.0, 6.0, CAIXA_COR);
        t.list.media(x * s, y * s, larg * s, alto * s, 1.0, 0.5, 4.0 * s);
    }
}

fn party(t: &mut Tela, canto: &mut Canto) {
    let ui = t.ui;
    let Some((titulo, mic)) = crate::party_screen::linha(ui) else { return };
    let mudo = ui.party.sem_mic || ui.party.mudo;
    let (nome, quem) = titulo.split_once([':', '·']).map_or((titulo.as_str(), ""), |(a, b)| (a.trim(), b.trim()));
    let resto: Vec<&str> = [quem, mic.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
    let cor = if ui.party.fase == crate::party_xbox::Fase::Erro { argb(0xff9b3a32) } else { VERDE };
    let dicas = if ui.screen == Screen::Social && ui.party.ativa() { "[Y] Sair da party" } else { "" };
    caixa(t, canto, if mudo { icon::MUTE } else { FONE }, cor, nome, &resto.join("  •  "), dicas);
}

/// O perfil vindo da rede: o nome, a porcentagem e a barra, como o que está sendo instalado.
fn baixando_o_perfil(t: &mut Tela, canto: &mut Canto, pct: u8) {
    let p = &t.ui.perfil;
    let sub = if p.etapa.is_empty() { "Os jogos e as conquistas aparecem ao terminar" } else { p.etapa.as_str() };
    let (larg, alto) = (560.0, 128.0);
    let (x, y) = (t.r.w - CAIXA_FIM - larg, canto.vaga(alto));
    t.ret(x, y, larg, alto, 5.0, CAIXA_COR);
    let num = format!("{pct}%");
    let nw = t.mede(R26, &num);
    t.fala(R26, x + larg - 26.0 - nw, y + 34.0, &num, CINZA);
    t.fala(S26, x + 26.0, y + 34.0, "Baixando o seu perfil", BRANCO);
    t.fala_ate(R20, x + 26.0, y + 68.0, sub, larg - 52.0, CINZA);
    t.ret(x + 26.0, y + 98.0, larg - 52.0, 6.0, 3.0, argb(0xff4a4a4a));
    t.ret(x + 26.0, y + 98.0, ((larg - 52.0) * pct.min(100) as f32 / 100.0).max(6.0), 6.0, 3.0, VIVO);
}

/// A saída de um aviso do Windows que está por cima da tela, dita no pé.
pub fn aviso_do_windows(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let nome = t.letra(R26).elide(&ui.aviso_janela, 560.0 * t.fonts.ps5_escala);
        let texto = format!("[LB] [RB] Fechar aviso  •  {nome}");
        let at = t.list.mark();
        let lw = t.legenda(0.0, 0.0, &texto);
        t.list.apagar(at);
        t.legendas((t.r.w + lw + 52.5) * 0.5, t.r.h - 160.0, 62.0, CAIXA_COR, 5.0, &texto);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn chamando() -> UiState {
        let mut ui = UiState { tema: Tema::Xbox, ..Default::default() };
        (ui.social.chamada.fase, ui.social.chamada.chave) = (Fase::Chegando, "ana".into());
        ui
    }

    #[test]
    fn os_lados_escolhem_a_resposta_e_o_a_responde() {
        let mut ui = chamando();
        assert_eq!(responder(&mut ui, 0, 0, true), Some(Tecla::A));
        assert_eq!(responder(&mut ui, 0, 1, false), None);
        assert_eq!(responder(&mut ui, 0, 0, true), Some(Tecla::B));
        assert_eq!(responder(&mut ui, 0, 9, true), Some(Tecla::B), "não passa da última");
        assert_eq!(responder(&mut ui, 9, 0, true), Some(Tecla::A), "nem da primeira");
    }

    #[test]
    fn o_encerrar_do_gerenciador_responde_pelos_botoes() {
        let mut ui = UiState { tema: Tema::Xbox, screen: Screen::Console, ..Default::default() };
        ui.console.open(Page::Tarefas);
        (ui.console.selected, ui.console.confirm_yes) = (2, true);
        let aperta = |ui: &mut UiState, e: Input| { let mut e = Input { linhas: 5, ..e }; entrada_da_pergunta(ui, &mut e); ui.console.step(e, 0, false) };
        // Os lados andam nos botões, e não na lista; o A em "Cancelar" não encerra nada.
        assert_eq!(aperta(&mut ui, Input { right: 1, down: 1, ..Default::default() }), Action::None);
        assert_eq!((ui.console.selected, ui.console.confirm_yes), (2, true));
        assert_eq!(aperta(&mut ui, Input { accept: true, ..Default::default() }), Action::None);
        assert_eq!((ui.console.page, ui.console.confirm_yes), (Page::Tarefas, false));
        arrumar(&mut ui);
        ui.console.confirm_yes = true;
        assert_eq!(aperta(&mut ui, Input { accept: true, ..Default::default() }), Action::Encerrar(2));
    }

    #[test]
    fn outra_pergunta_comeca_na_primeira_resposta() {
        let mut ui = chamando();
        responder(&mut ui, 0, 1, false);
        ui.social.chamada.chave = "bia".into();
        assert_eq!(responder(&mut ui, 0, 0, true), Some(Tecla::A));
        // A mesma, depois de fechada, também.
        responder(&mut ui, 0, 1, false);
        ui.social.chamada.fase = Fase::Nenhuma;
        arrumar(&mut ui);
        ui.social.chamada.fase = Fase::Chegando;
        assert_eq!(responder(&mut ui, 0, 0, true), Some(Tecla::A));
    }

    #[test]
    fn nos_outros_temas_nao_ha_resposta_em_foco() {
        let mut ui = chamando();
        ui.tema = Tema::Tungsten;
        assert!(!perguntando(&ui));
        assert_eq!(responder(&mut ui, 0, 1, true), None);
    }
}
