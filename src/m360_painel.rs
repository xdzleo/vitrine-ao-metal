//! As telas de lista do tema Xbox 360 Metro: as Configurações, as páginas do sistema, a energia, os
//! downloads, os programas abertos, os aplicativos, as ventoinhas, o desempenho e os botões de uma
//! janela de fora.
//!
//! São todas a mesma peça do console, medida na tela "Previous Updates" da versão 17502 dele: o
//! nome da página no alto, o painel claro de 880×480, nove linhas de 45 à esquerda com o foco verde
//! chapado, e à direita o que a linha em foco quer dizer. O que cada aperto faz continua sendo do
//! laço e das telas de sempre; aqui moram só o desenho e a rolagem.

use crate::{
    console_model::{Page, PowerAction},
    controller_glyphs::Button,
    dashx,
    layout::{self, DownloadRow, Focus, Fonts, QuadList, Screen, SettingsSection, UiState},
    library::Library,
    m360_biblioteca,
    pano360::{sai, Anima, Fam::*, Letra, Pano},
    ps5ish::{argb, BRANCO},
    recomp_screen as recomp, settings_screen as ajuste, system_icons as icon,
    system_panel::Page as Pagina,
    temas::Tema,
    text::Atlas,
    theme::{alpha, Color},
    x360::{dicas, papel, verde, CLARO},
};

/* ------------------------------------------------------------------ */
/* As medidas, na régua de 1280×720                                    */
/* ------------------------------------------------------------------ */

const PX: f32 = 200.0;
const PY: f32 = 120.0;
const PW: f32 = 880.0;
/// O claro do painel, de cima para baixo: ele cai mais depressa na ponta e no meio.
const PAPEL: [(f32, u32); 7] = [(120.0, 0xfffeffff), (180.0, 0xfff6fcfc), (270.0, 0xfff1f5f7), (360.0, 0xffe7edef), (450.0, 0xffe1e7e9), (540.0, 0xffdce2e4), (600.0, 0xffd9dddf)];
/// A lista: onde começa, a largura, a primeira linha, o passo e quantas cabem.
const LX: f32 = 210.0;
const LW: f32 = 420.0;
const LY: f32 = 134.5;
const LINHA: f32 = 45.0;
pub(crate) const CABEM: usize = 9;
/// O texto de uma linha: a esquerda e a base, a partir do fio de cima.
const TX: f32 = 239.5;
const TB: f32 = 31.7;
/// A coluna da direita: a esquerda, a largura e a base da primeira linha.
const DX: f32 = 654.4;
const DW: f32 = 400.0;
const DY: f32 = 186.8;
/// Até onde ela pode descer.
const DFIM: f32 = 582.0;

/// As letras, tiradas das larguras do console: título 266, nome da linha 258, cabeça 268.
const TITULO: Letra = (DashForte, 32.4);
const NOME: Letra = (DashPainel, 23.5);
const CABECA: Letra = (DashForte, 24.25);
const CORPO: Letra = (DashPainel, 20.25);
const CORPO_LINHA: f32 = 30.0;
const CABECA_LINHA: f32 = 32.8;

const TINTA: Color = argb(0xff1d2222);
const CINZA: Color = argb(0xff6c7071);
const APAGADA: Color = argb(0xff9aa0a1);
const FIO: Color = argb(0xffbcc3c3);
/// O verde do foco da lista: um pouco mais fundo que o dos blocos (`x360::VERDE`).
const FOCO: Color = argb(0xff008100);
const PERIGO: Color = argb(0xffb3261e);
const VERDE_TEXTO: Color = argb(0xff0a7d0a);
const TRILHO: Color = argb(0xffb9c0c1);

/* ------------------------------------------------------------------ */
/* Qual tela está aberta, e a rolagem                                  */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Qual { Categorias = 1, Opcoes, Sistema, Pergunta, Energia, Confirma, Ventoinhas, Desempenho, Tarefas, Apps, Downloads, Janela, Seletor, Recomp, Ajustes, Baixar, Conquistas, Dlss5 }

fn qual(ui: &UiState) -> Option<Qual> {
    if ui.tema != Tema::Xbox360 { return None; }
    Some(match ui.screen {
        Screen::Settings if ui.settings_focus == ajuste::Focus::Categories => Qual::Categorias,
        Screen::Settings => Qual::Opcoes,
        Screen::SystemPanel if ui.system.pergunta() => Qual::Pergunta,
        Screen::SystemPanel => Qual::Sistema,
        Screen::Downloads => Qual::Downloads,
        Screen::Library if ui.source_filter == recomp::ABA => Qual::Recomp,
        Screen::Library if ui.seletor_console && layout::seletor_e_da_aba(ui) => Qual::Seletor,
        Screen::Detail if ui.jogo_ajustes => Qual::Ajustes,
        Screen::Detail if ui.download_sheet => Qual::Baixar,
        Screen::Detail if ui.detail_tab == 1 => Qual::Conquistas,
        // Com a janela enquadrada, a moldura é a de sempre: o lugar dela é do laço.
        Screen::UiBridge if ui.bridge.stage.is_none() => Qual::Janela,
        Screen::Console => match ui.console.page {
            Page::Power => Qual::Energia,
            Page::Confirm(_) => Qual::Confirma,
            Page::Fans => Qual::Ventoinhas,
            Page::Performance => Qual::Desempenho,
            Page::Dlss5 | Page::Guardados => Qual::Dlss5,
            Page::Tarefas => Qual::Tarefas,
            Page::Apps => Qual::Apps,
            _ => return None,
        },
        _ => return None,
    })
}

/// Uma destas telas está na frente.
pub fn aberta(ui: &UiState) -> bool { qual(ui).is_some() }

fn secao(ui: &UiState) -> SettingsSection { SettingsSection::ALL[ui.settings_section.min(SettingsSection::ALL.len() - 1)] }

/// Os botões fixos de uma janela de fora que travou, antes dos que o Windows lista.
const DA_QUEDA: [&str; 3] = ["Reiniciar jogo", "Voltar à biblioteca", "Ver janela original"];

/// A linha em foco e quantas há.
fn onde(ui: &UiState, q: Qual) -> (usize, usize) {
    let c = &ui.console;
    let (sel, n) = match q {
        Qual::Categorias => (ui.settings_section, SettingsSection::ALL.len()),
        Qual::Opcoes => (ui.settings_action, ajuste::action_count(secao(ui), ui)),
        Qual::Sistema => (ui.system.selected, ui.system.snapshot.rows.len()),
        Qual::Pergunta => (ui.system.approve as usize, 2),
        Qual::Energia => (c.selected, ENERGIA.len()),
        Qual::Confirma => (c.confirm_yes as usize, 2),
        Qual::Ventoinhas => (c.selected, 2),
        Qual::Desempenho => (0, 1),
        Qual::Dlss5 => (c.selected, crate::dlss5::pagina(ui).2.linhas.len()),
        Qual::Tarefas => (c.selected, ui.pc.resumo.programas.len()),
        Qual::Apps => (c.selected, ui.pc.apps.len()),
        Qual::Downloads => (ui.download_sel, ui.downloads.len()),
        Qual::Ajustes => (ui.ajuste_linha, layout::ajustes_linhas(ui).len()),
        Qual::Baixar => (ui.detail_option, ui.detail_options.len()),
        Qual::Conquistas => (ui.achievement_row, ui.achievements.len()),
        Qual::Seletor => (ui.seletor_sel, ui.seletor_lista.len()),
        Qual::Recomp => (ui.recomp_sel, recomp::visiveis(ui).len()),
        Qual::Janela => (ui.bridge.selected, ui.bridge.snapshot.rows.len() + if ui.bridge.crash { DA_QUEDA.len() } else { 0 }),
    };
    (sel.min(n.saturating_sub(1)), n)
}

/// A página dentro da tela: mudou, ela entra de novo e a lista começa no lugar.
fn chave(ui: &UiState, q: Qual) -> u64 {
    let dentro = match q {
        Qual::Opcoes => ui.settings_section as u64,
        Qual::Sistema => ui.system.page as u64,
        Qual::Dlss5 => (ui.console.page == Page::Guardados) as u64,
        _ => 0,
    };
    q as u64 * 100 + dentro
}

#[derive(Clone, Debug)]
pub struct Rolagem { chave: u64, topo: Anima, t: f32 }
impl Default for Rolagem { fn default() -> Self { Rolagem { chave: 0, topo: Anima::em(0.0), t: 9.0 } } }

/// O começo da lista: ela só anda quando o foco chega na ponta, como a do console.
fn topo_novo(de: f32, sel: usize, n: usize) -> f32 {
    let (sel, cabe) = (sel as f32, CABEM as f32);
    (if sel < de { sel } else { de.max(sel - cabe + 1.0) }).clamp(0.0, n.saturating_sub(CABEM) as f32)
}

/// Avança o que o tempo muda. Devolve se ainda há o que andar.
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    let Some(q) = qual(ui) else { ui.x360.painel = Default::default(); return false };
    let (chave, (sel, n)) = (chave(ui, q), onde(ui, q));
    let parado = ui.motion.reduced;
    let e = &mut ui.x360.painel;
    if e.chave != chave { *e = Rolagem { chave, topo: Anima::em(topo_novo(0.0, sel, n)), t: if parado { 9.0 } else { 0.0 } }; }
    let para = topo_novo(e.topo.alvo(), sel, n);
    e.topo.ir(para, if parado { 0.0 } else { 0.12 }, sai);
    let mut anda = e.topo.passar(dt);
    if e.t < 0.2 { e.t += dt; anda = true; }
    anda
}

/// O que é o foco agora, para o som (ver `x360::pulso`).
pub fn marca(ui: &UiState) -> u64 { qual(ui).map_or(0, |q| chave(ui, q) * 1000 + onde(ui, q).0 as u64 + 1) }

/* ------------------------------------------------------------------ */
/* As peças                                                            */
/* ------------------------------------------------------------------ */

/// O que a linha mostra na ponta.
enum Ponta { Nada, Liga(bool), Escolhe(bool), Vale(String) }

struct Linha { nome: String, ponta: Ponta, icone: Option<(i32, char)>, cor: Color }
impl Linha {
    fn nova(nome: impl Into<String>) -> Self { Linha { nome: nome.into(), ponta: Ponta::Nada, icone: None, cor: TINTA } }
    fn vale(mut self, v: impl Into<String>) -> Self { self.ponta = Ponta::Vale(v.into()); self }
    fn com(mut self, p: Ponta) -> Self { self.ponta = p; self }
    fn cor(mut self, c: Color) -> Self { self.cor = c; self }
    fn icone(mut self, fatia: i32, falta: char) -> Self { self.icone = Some((fatia, falta)); self }
}

type Ir = fn(&mut UiState, usize);

/// O fundo da dash (ou o jogo escurecido), o nome da página e o painel vazio.
fn moldura(p: &mut Pano, titulo: &str, w: f32, h: f32) {
    let ui = p.ui();
    if crate::jogo_atras::desenhar(p.t.list, ui, w, h) { p.tudo(argb(if matches!(ui.console.page, Page::Dlss5 | Page::Guardados) && ui.screen == Screen::Console { 0x40000000 } else { 0xa6000000 })); } else { papel(p, dashx::Tela::Inicio); }
    layout::alvos_cobrir();
    let nome = p.corta_dash(TITULO, titulo, 1090.0);
    p.dash(TITULO, 94.0, 91.2, &nome, CLARO);
    for par in PAPEL.windows(2) {
        let ((a, de), (b, ate)) = (par[0], par[1]);
        // Um pouco por baixo da faixa seguinte: numa tela em que o encontro cai no meio de um
        // pixel, o fundo não aparece entre as duas.
        let sobra = if b < PAPEL[PAPEL.len() - 1].0 { 1.0 } else { 0.0 };
        p.desce(PX, a, PW, b - a + sobra, argb(de), argb(ate));
    }
}

/// As linhas à vista, com os fios, o foco e o mouse. `passar`: o ponteiro por cima já leva o foco.
fn lista(p: &mut Pano, n: usize, sel: usize, passar: bool, ir: Ir, mut cada: impl FnMut(usize) -> Linha) {
    if n == 0 { return; }
    let topo = p.ui().x360.painel.topo.v().clamp(0.0, n.saturating_sub(CABEM) as f32);
    let fim = LY + LINHA * CABEM as f32;
    let (a, b) = (p.y(LY - 1.0), p.y(fim + 1.0));
    p.t.list.set_clip_band(a, b);
    p.t.list.recorte(true);
    let de = topo.floor() as usize;
    let ate = (de + CABEM + (topo.fract() > 0.0) as usize).min(n);
    for k in de..=ate { p.ret(LX, LY - 0.5 + (k as f32 - topo) * LINHA, LW, 1.0, 0.0, FIO); }
    for k in de..ate {
        let y = LY + (k as f32 - topo) * LINHA;
        let foco = k == sel;
        if foco { p.ret(LX, y - 0.5, LW, LINHA + 0.5, 0.0, FOCO); }
        linha(p, y, &cada(k), foco);
        let r = [p.x(LX), p.y(y), p.l(LW), p.l(LINHA)];
        if passar { p.t.list.alvo_foco(r[0], r[1], r[2], r[3], foco, ir, k); } else { p.t.list.alvo_clique(r[0], r[1], r[2], r[3], foco, ir, k); }
    }
    p.t.list.recorte(false);
    // A seta do console: há mais em cima, há mais embaixo.
    let alvo = p.ui().x360.painel.topo.alvo();
    if alvo > 0.0 { p.glifo('\u{e70e}', LX + LW * 0.5, LY - 7.0, 11.0, CINZA); }
    if (alvo as usize) + CABEM < n { p.glifo('\u{e70d}', LX + LW * 0.5, fim + 20.0, 14.0, CINZA); }
}

fn linha(p: &mut Pano, y: f32, l: &Linha, foco: bool) {
    let cor = if foco { BRANCO } else { l.cor };
    let cy = y + LINHA * 0.5;
    let mut x = TX;
    if let Some((fatia, falta)) = l.icone {
        const D: f32 = 28.0;
        x = LX + 12.0 + D + 12.0;
        imagem(p, fatia, falta, LX + 12.0, cy - D * 0.5, D, cor);
    }
    let mut fim = LX + LW - 16.0;
    match &l.ponta {
        Ponta::Nada => {}
        Ponta::Vale(v) => {
            let v = p.corta_dash(CORPO, v, 190.0);
            fim = p.dash_na_direita(CORPO, fim, y + TB - 0.8, &v, if foco { BRANCO } else { CINZA }) - 14.0;
        }
        Ponta::Liga(on) => { caixa(p, fim - 22.0, cy - 11.0, *on, cor); fim -= 36.0; }
        Ponta::Escolhe(on) => {
            p.borda(fim - 21.0, cy - 10.0, 20.0, 20.0, 10.0, alpha(cor, 0.0), cor, 2.0);
            if *on { p.ret(fim - 16.0, cy - 5.0, 10.0, 10.0, 5.0, cor); }
            fim -= 36.0;
        }
    }
    let nome = p.corta_dash(NOME, &l.nome, fim - x);
    p.dash(NOME, x, y + TB, &nome, cor);
}

/// A caixinha de marcar: o quadrado e o sinal.
fn caixa(p: &mut Pano, x: f32, y: f32, on: bool, cor: Color) {
    p.borda(x, y, 22.0, 22.0, 0.0, alpha(cor, 0.0), cor, 2.0);
    if on { p.glifo(icon::CHECK, x + 11.0, y + 11.0, 16.0, cor); }
}

/// Uma imagem do vetor de ícones, ou o desenho do que ela seria.
fn imagem(p: &mut Pano, fatia: i32, falta: char, x: f32, y: f32, d: f32, cor: Color) {
    if fatia >= 0 {
        let r = [p.x(x), p.y(y), p.l(d)];
        p.t.list.icon(r[0], r[1], r[2], r[2], fatia as u32, 0.0);
    } else {
        p.glifo(falta, x + d * 0.5, y + d * 0.5, d * 0.82, cor);
    }
}

/// A coluna da direita: cada pedaço desce a caneta.
struct Lado { y: f32 }
impl Lado {
    fn novo() -> Self { Lado { y: DY } }
    /// O nome da linha em foco, inteiro, na letra maior.
    fn cabeca(&mut self, p: &mut Pano, t: &str, cor: Color) {
        if t.is_empty() { return; }
        for li in p.quebra_dash(CABECA, t, DW, 3) { p.dash(CABECA, DX, self.y, &li, cor); self.y += CABECA_LINHA; }
        self.y += 45.0 - CABECA_LINHA;
    }
    fn texto(&mut self, p: &mut Pano, t: &str, cor: Color) { self.ate(p, t, cor, DFIM) }
    /// O texto corrido, sem passar de `fim`.
    fn ate(&mut self, p: &mut Pano, t: &str, cor: Color, fim: f32) {
        if t.trim().is_empty() || self.y > fim { return; }
        let cabem = ((fim - self.y) / CORPO_LINHA) as usize + 1;
        for li in p.quebra_dash(CORPO, t, DW, cabem) { p.dash(CORPO, DX, self.y, &li, cor); self.y += CORPO_LINHA; }
        self.y += 15.0;
    }
    /// Um dado: o nome à esquerda e o valor à direita, na mesma linha.
    fn dado(&mut self, p: &mut Pano, nome: &str, valor: &str) {
        if self.y > DFIM { return; }
        let nome = p.corta_dash(CORPO, nome, DW * 0.6);
        let w = p.dash(CORPO, DX, self.y, &nome, CINZA) + 14.0;
        let v = p.corta_dash(CORPO, valor, DW - w);
        p.dash_na_direita(CORPO, DX + DW, self.y, &v, TINTA);
        self.y += CORPO_LINHA;
    }
    fn barra(&mut self, p: &mut Pano, parte: f32, cor: Color) {
        let y = self.y - 14.0;
        p.ret(DX, y, DW, 8.0, 0.0, TRILHO);
        p.ret(DX, y, DW * parte.clamp(0.0, 1.0), 8.0, 0.0, cor);
        self.y += CORPO_LINHA;
    }
}

/// Um texto encostado no pé da coluna da direita. Devolve onde a primeira linha dele começa.
fn no_pe(p: &mut Pano, t: &str, linhas: usize, cor: Color) -> f32 {
    if t.trim().is_empty() { return DFIM + CORPO_LINHA; }
    let v = p.quebra_dash(CORPO, t, DW, linhas);
    let y = DFIM - CORPO_LINHA * (v.len() - 1) as f32;
    for (n, li) in v.iter().enumerate() { p.dash(CORPO, DX, y + CORPO_LINHA * n as f32, li, cor); }
    y
}

/// O recado no lugar de uma lista vazia.
fn vazia(p: &mut Pano, titulo: &str, frase: &str) {
    p.dash(CABECA, TX, DY, titulo, TINTA);
    for (n, li) in p.quebra_dash(CORPO, frase, 800.0, 6).iter().enumerate() { p.dash(CORPO, TX, DY + 45.0 + CORPO_LINHA * n as f32, li, CINZA); }
}

/// Uma linha solta, cortada na largura do painel.
fn solta(p: &mut Pano, base: f32, t: &str) {
    let t = p.corta_dash(CORPO, t, 800.0);
    p.dash(CORPO, TX, base, &t, CINZA);
}

fn juntar(partes: &[&str]) -> String { partes.iter().filter(|v| !v.is_empty()).copied().collect::<Vec<_>>().join(" · ") }

/// O estado vem do serviço em caixa alta ("BAIXANDO").
fn em_frase(estado: &str) -> String {
    let mut c = estado.chars();
    let junto: String = c.next().into_iter().chain(c.flat_map(char::to_lowercase)).collect();
    junto.replace("real-debrid", "Real-Debrid")
}

const SELECIONAR: [(Button, &str); 2] = [(Button::Accept, "Selecionar"), (Button::Back, "Voltar")];

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
/// `jogo`: o da página aberta, quando a lista é dela.
pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: Option<usize>, ui: &UiState, w: f32, h: f32) {
    let Some(q) = qual(ui) else { return };
    let nome = jogo.filter(|&g| g < lib.len()).map_or("", |g| lib.title(g));
    let meu = jogo.is_some_and(|g| g < lib.len() && lib.source[g] != crate::library::Source::Catalogue);
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        let (sel, n) = onde(ui, q);
        match q {
            Qual::Categorias => categorias(p, sel, n, w, h),
            Qual::Opcoes => opcoes(p, sel, n, w, h),
            Qual::Sistema => sistema(p, sel, n, w, h),
            Qual::Pergunta => pergunta(p, sel, w, h),
            Qual::Energia => energia(p, sel, n, w, h),
            Qual::Confirma => confirma(p, sel, w, h),
            Qual::Ventoinhas => ventoinhas(p, sel, n, w, h),
            Qual::Desempenho => desempenho(p, w, h),
            Qual::Dlss5 => dlss5(p, sel, n, w, h),
            Qual::Tarefas => tarefas(p, sel, n, w, h),
            Qual::Apps => apps(p, sel, n, w, h),
            Qual::Downloads => downloads(p, lib, sel, n, w, h),
            Qual::Janela => janela(p, sel, n, w, h),
            Qual::Ajustes => ajustes_do_jogo(p, nome, sel, n, w, h),
            Qual::Baixar => baixar(p, nome, sel, n, w, h),
            Qual::Conquistas => conquistas(p, nome, meu, sel, n, w, h),
            Qual::Seletor => seletor(p, sel, n, w, h),
            Qual::Recomp => ports(p, sel, n, w, h),
        }
    });
    // As folhas da aba Recomp ainda são as de sempre, por cima.
    if let Some(l) = (q == Qual::Recomp).then(|| recomp::em_foco(ui)).flatten() {
        recomp::folhas(list, atlas, fonts, ui, l, crate::library_screen::frame(w, h), h);
    }
}

/// O miolo acende quando a página muda; o painel e o nome ficam.
fn acende(p: &mut Pano, de: usize) {
    let t = p.ui().x360.painel.t;
    if t < 0.16 { p.apagar(de, 24.0 * (1.0 - sai(t / 0.16)), 0.0, sai(t / 0.12)); }
}

/* ---------------- as Configurações ---------------- */

fn categorias(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, "Configurações do sistema", w, h);
    let de = p.marca();
    lista(p, n, sel, true, |ui, i| { if ui.settings_section != i { ui.settings_action = 0; } (ui.settings_section, ui.settings_focus) = (i, ajuste::Focus::Categories); }, |i| Linha::nova(SettingsSection::ALL[i].title()));
    let s = secao(ui);
    let (estado, detalhe) = ajuste::estado(s, ui);
    let mut l = Lado::novo();
    l.cabeca(p, s.title(), CINZA);
    l.texto(p, &estado, TINTA);
    l.texto(p, &detalhe, CINZA);
    acende(p, de);
    dicas(p, &SELECIONAR);
}

fn opcoes(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    let s = secao(ui);
    moldura(p, s.title(), w, h);
    let de = p.marca();
    lista(p, n, sel, false, |ui, i| (ui.settings_focus, ui.settings_action) = (ajuste::Focus::Actions, i), |i| {
        let l = ajuste::linha_pronta(s, i, ui);
        let ponta = match (l.barra, l.fim) {
            (Some(f), _) => Ponta::Vale(format!("{:.0}%", f * 100.0)),
            (_, ajuste::End::Toggle(on)) => Ponta::Liga(on),
            (_, ajuste::End::Radio(on)) => Ponta::Escolhe(on),
            _ => Ponta::Nada,
        };
        Linha::nova(l.titulo).com(ponta).cor(if l.perigo { PERIGO } else { TINTA })
    });

    let recado = ajuste::recado(s, ui);
    let (estado, detalhe) = ajuste::estado(s, ui);
    // No pé: o recado de agora, ou como a categoria está.
    let pe = if recado.is_empty() { juntar(&[&estado, &detalhe]) } else { recado.to_string() };
    let topo_do_pe = no_pe(p, &pe, 3, if recado.is_empty() { CINZA } else { VERDE_TEXTO });
    if n > 0 {
        let mut l = Lado::novo();
        let agora = ajuste::linha_pronta(s, sel, ui);
        l.cabeca(p, &agora.titulo, if agora.perigo { PERIGO } else { CINZA });
        if s == SettingsSection::Notificacoes {
            // O estilo em foco, ao vivo, como na vitrine das outras telas.
            use crate::galeria_avisos as galeria;
            let (y, alto) = (l.y - 22.0, DW * galeria::PALCO[1] / galeria::PALCO[0]);
            let r = [p.x(DX), p.y(y), p.l(DW), p.l(alto)];
            galeria::um(p.t.list, p.t.atlas, p.t.fonts, ui, sel, r);
            l.y = y + alto + 36.0;
        }
        if let Some(f) = agora.barra { l.barra(p, f, VERDE_TEXTO); }
        l.ate(p, &agora.detalhe, TINTA, topo_do_pe - 45.0);
        if s == SettingsSection::Controle && l.y < topo_do_pe - 60.0 {
            // Como os botões ficam com os símbolos escolhidos.
            for (k, b) in [Button::Accept, Button::Back, Button::Alternate, Button::Search].into_iter().enumerate() { p.botao(b, DX + 40.0 * k as f32, l.y + 4.0, 28.0); }
        }
    }
    acende(p, de);
    // Os nomes vêm da legenda de sempre: ela sabe o que o A e o X fazem em cada linha.
    let mut v: Vec<(Button, &str)> = ajuste::legenda(s, ui).split("     ").filter_map(da_legenda).collect();
    v.extend([(Button::LeftShoulder, ""), (Button::RightShoulder, "Outra categoria")]);
    dicas(p, &v);
}

/// "[A] Selecionar" da legenda comum, como dica da dash.
fn da_legenda(t: &str) -> Option<(Button, &str)> {
    let (b, nome) = t.trim().strip_prefix('[')?.split_once(']')?;
    let b = match b { "A" => Button::Accept, "B" => Button::Back, "X" => Button::Alternate, "Y" => Button::Search, _ => return None };
    Some((b, nome.trim()))
}

/* ---------------- as páginas do sistema ---------------- */

fn sistema(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    let s = &ui.system;
    moldura(p, s.page.label(), w, h);
    let de = p.marca();
    let recado = if s.busy && s.page != Pagina::Updates { "Consultando o sistema…" } else { s.snapshot.message.as_str() };
    if n == 0 {
        vazia(p, if s.busy { "Um instante…" } else { "Nenhuma opção disponível" }, if recado.is_empty() { "Atualize a lista ou escolha outra página." } else { recado });
    } else {
        let rows = &s.snapshot.rows;
        lista(p, n, sel, false, |ui, i| ui.system.selected = i, |i| {
            let r = &rows[i];
            let l = Linha::nova(&r.label).cor(if r.enabled { TINTA } else { APAGADA });
            if s.page == Pagina::Storage && i >= s.snapshot.discos.len() { return l.com(Ponta::Vale(r.detail.split(" · ").next().unwrap_or("").into())); }
            if r.detail.starts_with("Em uso") || r.detail.starts_with("Conectado") { l.com(Ponta::Escolhe(true)) } else { l }
        });
        let topo = no_pe(p, recado, 5, CINZA);
        let mut l = Lado::novo();
        let peso = if s.page == Pagina::Storage { crate::jogos_no_disco::peso(&s.snapshot, sel) } else { Default::default() };
        // O jogo: a capa, o nome ao lado dela e a barra de peso.
        if let Some(c) = peso.jogo.and_then(|_| s.capas.get(&crate::jogos_no_disco::id_da_linha(&rows[sel].key)).copied()).filter(|c| *c >= 0) {
            p.capa_da_fatia(c, DX, 146.0, 100.0, 136.7);
            let mut y = 166.0;
            for li in p.quebra_dash(CABECA, &rows[sel].label, DW - 116.0, 4) { p.dash(CABECA, DX + 116.0, y, &li, TINTA); y += CABECA_LINHA; }
            l = Lado { y: 320.0 };
        } else { l.cabeca(p, &rows[sel].label, CINZA); }
        if peso.jogo.is_some_and(|j| j.tamanho.is_some()) { l.barra(p, peso.parte, VERDE_TEXTO); }
        if let Some(&(livre, total)) = s.snapshot.discos.get(sel).filter(|d| d.1 > 0) { l.barra(p, 1.0 - livre as f32 / total as f32, VERDE_TEXTO); }
        l.ate(p, &rows[sel].detail, TINTA, topo - 45.0);
    }
    acende(p, de);
    dicas(p, &[(Button::Accept, "Selecionar"), (Button::Back, "Voltar"), (Button::Alternate, "Atualizar"), (Button::LeftShoulder, ""), (Button::RightShoulder, "Outra página")]);
}

/// Uma pergunta: o nome dela, "não" e "sim" na lista, e o que acontece à direita.
struct Pergunta<'a> { titulo: &'a str, nota: &'a str, recado: &'a str, sim: &'a str }

fn perguntar(p: &mut Pano, q: Pergunta, sel: usize, ir: Ir, w: f32, h: f32) {
    moldura(p, q.titulo, w, h);
    let de = p.marca();
    lista(p, 2, sel, true, ir, |i| Linha::nova(if i == 0 { "Cancelar" } else { q.sim }));
    let mut l = Lado::novo();
    l.cabeca(p, q.titulo, CINZA);
    l.texto(p, q.nota, TINTA);
    l.texto(p, q.recado, VERDE_TEXTO);
    acende(p, de);
    dicas(p, &SELECIONAR);
}

fn pergunta(p: &mut Pano, sel: usize, w: f32, h: f32) {
    let s = &p.ui().system;
    let (titulo, nota, sim) = match s.energia {
        Some(acao) => (acao.label().to_string(), "Salve seu progresso. Os aplicativos receberão o pedido de encerramento.".to_string(), "Confirmar"),
        None => s.texto_da_pergunta(),
    };
    // O recado da página fala da lista, e não do que se pergunta sobre um jogo.
    let recado = if s.apagar.is_some() { "" } else { s.snapshot.message.as_str() };
    perguntar(p, Pergunta { titulo: &titulo, nota: &nota.replace('\n', " "), recado, sim }, sel, |ui, i| ui.system.approve = i == 1, w, h);
}

/* ---------------- a energia ---------------- */

const ENERGIA: [(PowerAction, &str); 4] = [
    (PowerAction::Shutdown, "Desliga o PC. Salve o que estiver aberto antes."),
    (PowerAction::Restart, "Reinicia o PC. Salve o que estiver aberto antes."),
    (PowerAction::Exit, "Fecha o Matrix. O jogo aberto continua rodando."),
    (PowerAction::Hide, "Esconde o Matrix. O botão do meio do controle o traz de volta."),
];

fn energia(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, "Desligar", w, h);
    let de = p.marca();
    lista(p, n, sel, true, |ui, i| ui.console.selected = i, |i| Linha::nova(ENERGIA[i].0.label()));
    let mut l = Lado::novo();
    l.cabeca(p, ENERGIA[sel].0.label(), CINZA);
    l.texto(p, ENERGIA[sel].1, TINTA);
    l.texto(p, &ui.console.message, VERDE_TEXTO);
    acende(p, de);
    dicas(p, &SELECIONAR);
}

fn confirma(p: &mut Pano, sel: usize, w: f32, h: f32) {
    let c = &p.ui().console;
    let Page::Confirm(acao) = c.page else { return };
    let nota = match acao {
        PowerAction::Exit => "O painel será encerrado. Seu jogo permanece aberto.",
        PowerAction::CloseGame => "Salve seu progresso antes de fechar o jogo.",
        _ => &crate::retomar::nota_ao_desligar(),
    };
    let sim = if c.busy { "Aguarde…" } else { "Confirmar" };
    perguntar(p, Pergunta { titulo: acao.label(), nota, recado: &c.message, sim }, sel, |ui, i| ui.console.confirm_yes = i == 1, w, h);
}

/* ---------------- as ventoinhas e o desempenho ---------------- */

fn ventoinhas(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    let v = &ui.fans_view;
    moldura(p, "Ventoinhas", w, h);
    let de = p.marca();
    let linhas = [("Bomba d'água", "Water Pump e AIO Pump", ui.fans_choice.pump), ("Todas as fans", "Gabinete e processador", ui.fans_choice.fans)];
    lista(p, n, sel, false, |ui, i| ui.console.selected = i, |i| Linha::nova(linhas[i].0).vale(crate::fans::label(linhas[i].2)));
    let mut l = Lado::novo();
    let (nome, o_que, valor) = linhas[sel];
    l.cabeca(p, nome, CINZA);
    l.dado(p, o_que, &crate::fans::label(valor));
    l.barra(p, valor.min(100) as f32 / 100.0, VERDE_TEXTO);
    let nota = if v.note.is_empty() { "Os lados mudam de 5 em 5%. Ao fechar o Matrix, tudo volta ao automático." } else { v.note.as_str() };
    let topo = no_pe(p, nota, 3, if v.note.is_empty() { CINZA } else { VERDE_TEXTO });
    // Cada canal do chip, com a rotação e o quanto ele gira agora.
    l.y += 10.0;
    if v.channels.is_empty() { l.texto(p, "Lendo os sensores…", CINZA); }
    for (nome, rpm, pct, _, _) in &v.channels {
        if l.y > topo - 40.0 { break; }
        l.dado(p, nome, &juntar(&[rpm, pct]));
    }
    acende(p, de);
    dicas(p, &[(Button::Accept, "Automático ou fixo"), (Button::Back, "Voltar"), (Button::Dpad, "Mudar")]);
}

fn dlss5(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    let (titulo, sob, d) = crate::dlss5::pagina(ui);
    if ui.console.page == Page::Guardados { moldura(p, &format!("{titulo} ({})", sob.to_lowercase()), w, h); } else { moldura(p, titulo, w, h); }
    let de = p.marca();
    lista(p, n, sel, false, |ui, i| ui.console.selected = i, |i| {
        let l = &d.linhas[i];
        match l.ligada { Some(on) => Linha::nova(l.nome()).com(Ponta::Liga(on)), None => Linha::nova(l.nome()).vale(l.valor.clone()) }
    });
    let topo = no_pe(p, &d.aviso, 4, CINZA);
    let Some(l) = d.linhas.get(sel) else { return dicas(p, &[(Button::Back, "Voltar")]) };
    let mut lado = Lado::novo();
    lado.cabeca(p, l.nome(), CINZA);
    if let Some(f) = l.fracao { lado.dado(p, "Agora", &l.valor); lado.barra(p, f, VERDE_TEXTO); }
    lado.ate(p, l.explica(), TINTA, topo - 60.0);
    lado.ate(p, l.quando(), if l.na_hora { VERDE_TEXTO } else { CINZA }, topo - 20.0);
    acende(p, de);
    if !l.no_x().is_empty() { return dicas(p, &[(Button::Accept, l.no_a()), (Button::Alternate, l.no_x()), (Button::Back, "Voltar")]); }
    if l.no_a().is_empty() { return dicas(p, &[(Button::Back, "Voltar")]); }
    if l.quando().is_empty() { return dicas(p, &[(Button::Accept, l.no_a()), (Button::Back, "Voltar")]); }
    dicas(p, &[(Button::Accept, l.no_a()), (Button::Back, "Voltar"), (Button::Dpad, "Mudar")]);
}

fn desempenho(p: &mut Pano, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, "Desempenho", w, h);
    let de = p.marca();
    lista(p, 1, 0, true, |_, _| {}, |_| Linha::nova("FPS e temperaturas").com(Ponta::Liga(ui.easyfps_on)));
    let mut l = Lado::novo();
    l.cabeca(p, if ui.running_name.is_empty() { "EasyFPS" } else { &ui.running_name }, CINZA);
    l.texto(p, "Ligado, os números ficam no canto do jogo quando você volta para ele.", TINTA);
    if ui.easyfps_on && !ui.easyfps.fps.is_empty() {
        l.dado(p, "FPS", &ui.easyfps.fps);
        l.dado(p, "Quadros", &ui.easyfps.detail);
        l.dado(p, "Vídeo", &ui.easyfps.gpu);
        l.dado(p, "Processador", &ui.easyfps.cpu);
    }
    if !ui.metrics.cpu.is_empty() { l.dado(p, "Jogo", &juntar(&[&ui.metrics.cpu, &ui.metrics.memory])); }
    no_pe(p, &ui.easyfps_status, 2, CINZA);
    acende(p, de);
    dicas(p, &[(Button::Accept, "Ligar ou desligar"), (Button::Back, "Voltar")]);
}

/* ---------------- os programas e os aplicativos ---------------- */

fn tarefas(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    use crate::painel_pc::{chave_do_exe, memoria};
    let ui = p.ui();
    let (pc, r) = (&ui.pc, &ui.pc.resumo);
    moldura(p, "Gerenciador de tarefas", w, h);
    let de = p.marca();
    let armado = ui.console.confirm_yes;
    if n == 0 {
        vazia(p, if pc.carregando { "Um instante…" } else { "Nada para mostrar" }, if pc.carregando { "Lendo os programas abertos." } else { &pc.mensagem });
    } else {
        lista(p, n, sel, true, |ui, i| (ui.console.selected, ui.console.confirm_yes) = (i, false), |i| {
            let g = &r.programas[i];
            let fatia = pc.icones.get(&chave_do_exe(&g.caminho)).copied().unwrap_or(-1);
            Linha::nova(&g.nome).vale(memoria(g.memoria)).icone(fatia, icon::APPS).cor(if g.protegido { APAGADA } else { TINTA })
        });
        let g = &r.programas[sel];
        let mut l = Lado::novo();
        l.cabeca(p, &g.nome, CINZA);
        if armado {
            l.texto(p, "Encerrar este programa? O que não foi salvo pode se perder.", PERIGO);
        } else {
            let y = l.y + CORPO_LINHA;
            l.ate(p, if !g.app { "Em segundo plano" } else if g.titulo.is_empty() { "Aplicativo" } else { &g.titulo }, TINTA, y);
        }
        l.dado(p, "Processador", &format!("{:.1}%", g.cpu).replace('.', ","));
        l.dado(p, "Memória", &memoria(g.memoria));
        if g.pids.len() > 1 { l.dado(p, "Processos", &g.pids.len().to_string()); }
        if g.protegido { l.dado(p, "Do sistema", "não dá para encerrar"); }
        if l.y < 440.0 { l.ate(p, &pc.mensagem, VERDE_TEXTO, 440.0); }
        // O PC inteiro, sempre no mesmo lugar.
        if r.memoria_total > 0 {
            let mut l = Lado { y: 486.0 };
            l.dado(p, "Processador do PC", &format!("{:.0}%", r.cpu));
            l.barra(p, r.cpu / 100.0, VERDE_TEXTO);
            l.dado(p, "Memória do PC", &format!("{} de {}", memoria(r.memoria_usada), memoria(r.memoria_total)));
            l.barra(p, r.memoria_usada as f32 / r.memoria_total as f32, VERDE_TEXTO);
        }
    }
    acende(p, de);
    let protegido = r.programas.get(sel).is_none_or(|g| g.protegido);
    if armado { dicas(p, &[(Button::Accept, "Encerrar"), (Button::Back, "Cancelar")]); }
    else if protegido { dicas(p, &[(Button::Back, "Voltar")]); }
    else { dicas(p, &[(Button::Accept, "Encerrar"), (Button::Back, "Voltar")]); }
}

fn apps(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let pc = &p.ui().pc;
    moldura(p, "Aplicativos", w, h);
    let de = p.marca();
    if n == 0 {
        vazia(p, if pc.carregando { "Um instante…" } else { "Nenhum aplicativo encontrado" }, if pc.carregando { "Lendo o Menu Iniciar." } else { "" });
    } else {
        lista(p, n, sel, false, |ui, i| ui.console.selected = i, |i| Linha::nova(&pc.apps[i].nome).icone(pc.apps[i].slot, icon::APPS));
        let a = &pc.apps[sel];
        imagem(p, a.slot, icon::APPS, DX, 156.0, 96.0, CINZA);
        let mut l = Lado { y: 300.0 };
        l.cabeca(p, &a.nome, CINZA);
        l.texto(p, &format!("{} de {n}", sel + 1), CINZA);
    }
    acende(p, de);
    dicas(p, &[(Button::Accept, "Abrir"), (Button::Back, "Voltar")]);
}

/* ---------------- os downloads ---------------- */

/// O que dizer do quanto falta de um download, na ponta da linha dele.
fn na_ponta(d: &DownloadRow) -> String {
    if d.cor == 1 { return "pronto".into(); }
    if !d.percentual.is_empty() && (d.fracao > 0.0 || d.rotulo == "INSTALANDO") { return d.percentual.clone(); }
    if d.cor == 2 { "parado".into() } else { "na fila".into() }
}

fn downloads(p: &mut Pano, lib: &Library, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, "Downloads ativos", w, h);
    let de = p.marca();
    let pasta = if ui.download_pasta.is_empty() { "Pasta padrão" } else { ui.download_pasta.as_str() };
    let recado = if ui.download_conta.is_empty() { &ui.download_status } else { &ui.download_conta };
    let da_pasta = [(Button::LeftShoulder, ""), (Button::RightShoulder, "Pasta")];
    if n == 0 {
        let mut v = Vec::new();
        if ui.debrid_ok {
            vazia(p, "Nada baixando agora", "Escolha um jogo no catálogo e aperte Baixar: ele aparece aqui.");
            solta(p, 552.0, recado);
            solta(p, 582.0, &juntar(&[pasta, &ui.download_livre]));
            v.push((Button::Back, "Voltar"));
            v.extend(da_pasta);
        } else {
            vazia(p, "Conectar o Real-Debrid", "No telefone, abra real-debrid.com/device e digite este código:");
            let codigo: String = if ui.device_code.is_empty() { "- - - - - -".into() } else { ui.device_code.chars().flat_map(|c| [c, ' ']).collect() };
            p.dash((DashLeve, 56.0), TX, 330.0, codigo.trim_end(), if ui.device_code.is_empty() { APAGADA } else { VERDE_TEXTO });
            solta(p, 582.0, recado);
            v.extend([(Button::Accept, "Entrar com código"), (Button::Alternate, "Colar chave"), (Button::Search, "Digitar chave"), (Button::Back, "Voltar")]);
        }
        acende(p, de);
        return dicas(p, &v);
    }
    lista(p, n, sel, false, |ui, i| {
        ui.focus = Focus::Grid;
        ui.download_sel = i;
        if let Some(id) = ui.downloads.get(i).map(|l| l.id) { ui.download_pick = id; }
        ui.download_confirm = 0;
    }, |i| Linha::nova(&ui.downloads[i].titulo).vale(na_ponta(&ui.downloads[i])));

    let d = &ui.downloads[sel];
    let cor = match d.cor { 2 => argb(0xff9a6a00), 3 => CINZA, _ => VERDE_TEXTO };
    // A capa e, ao lado dela, o nome e o estado.
    let capa = ui.fila_capas.get(&d.id).copied()
        .or_else(|| (!d.alvo.is_empty()).then(|| (0..lib.len()).find(|&i| lib.target(i) == d.alvo)).flatten().map(|i| lib.cover[i])).filter(|&f| f >= 0);
    let x = if let Some(f) = capa { p.capa_da_fatia(f, DX, 146.0, 100.0, 136.7); DX + 116.0 } else { DX };
    let mut y = 166.0;
    for li in p.quebra_dash(CABECA, &d.titulo, DX + DW - x, 3) { p.dash(CABECA, x, y, &li, TINTA); y += CABECA_LINHA; }
    p.dash(CORPO, x, y, &em_frase(&d.rotulo), cor);
    let mut l = Lado { y: 320.0 };
    if d.cor != 1 {
        if !d.percentual.is_empty() { l.dado(p, &d.percentual, &d.falta); }
        l.barra(p, d.fracao, cor);
    }
    if !d.tamanho.is_empty() { l.dado(p, "Tamanho", &d.tamanho); }
    if !d.velocidade.is_empty() { l.dado(p, "Velocidade", &d.velocidade); }
    if d.arquivos.1 > 1 { l.dado(p, "Arquivo", &format!("{} de {}", d.arquivos.0, d.arquivos.1)); }
    if !d.caminho.is_empty() { l.dado(p, "Fonte", &d.caminho); }
    let topo = no_pe(p, &juntar(&[pasta, &ui.download_livre]), 2, CINZA);
    let (aviso, tom) = if ui.download_confirm != 0 { ("Cancelar este download? O que já veio é apagado.", PERIGO) }
        else if d.motivo.is_empty() { (recado.as_str(), CINZA) } else { (d.motivo.as_str(), CINZA) };
    l.ate(p, aviso, tom, topo - 40.0);
    acende(p, de);
    let mut v = if d.na_steam() { vec![(Button::Accept, "Abrir na Steam")] }
        else if ui.download_confirm != 0 { vec![(Button::Alternate, "De novo para cancelar"), (Button::Accept, "Manter")] }
        else { vec![(Button::Accept, "Pausar ou retomar"), (Button::Alternate, "Cancelar")] };
    if let Some(y) = d.do_y().filter(|_| ui.download_confirm == 0) { v.push((Button::Search, y)); }
    v.push((Button::Back, "Voltar"));
    v.extend(da_pasta);
    dicas(p, &v);
}

/* ---------------- os botões de uma janela de fora ---------------- */

fn janela(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    use crate::bridge_model::Action;
    let ui = p.ui();
    let (b, r) = (&ui.bridge, &ui.bridge.snapshot);
    moldura(p, if b.crash { "O jogo encontrou um problema" } else { &r.target.title }, w, h);
    let de = p.marca();
    let fixos = if b.crash { DA_QUEDA.len() } else { 0 };
    let aviso = if b.message.is_empty() { &r.error } else { &b.message };
    if n == 0 {
        vazia(p, "Nenhuma ação disponível", "Use o LB para o teclado ou o RB para o mouse.");
        solta(p, 582.0, aviso);
    } else {
        lista(p, n, sel, false, |ui, i| ui.bridge.selected = i, |i| {
            let Some(k) = i.checked_sub(fixos) else { return Linha::nova(DA_QUEDA[i]) };
            let l = &r.rows[k];
            Linha::nova(&l.name).com(match l.action { Action::Toggle => Ponta::Liga(l.checked), Action::Edit => Ponta::Vale("digitar".into()), _ => Ponta::Nada })
        });
        let mut l = Lado::novo();
        l.cabeca(p, r.target.exe.rsplit(['\\', '/']).next().unwrap_or(""), CINZA);
        if let Some(k) = sel.checked_sub(fixos) { l.texto(p, &r.rows[k].name, TINTA); }
        l.texto(p, if b.crash { "O relatório original continua disponível no aplicativo." } else { "O aplicativo continua aberto em segundo plano." }, CINZA);
        l.ate(p, aviso, PERIGO, DFIM - 45.0);
        no_pe(p, &format!("{} de {n}{}", sel + 1, if r.truncated { " (lista parcial)" } else { "" }), 1, CINZA);
    }
    acende(p, de);
    dicas(p, &[(Button::Accept, "Selecionar"), (Button::Back, "Biblioteca"), (Button::Alternate, "Atualizar"), (Button::LeftShoulder, "Teclado"), (Button::RightShoulder, "Mouse")]);
}

/* ---------------- as listas da página do jogo ---------------- */

/// Os ajustes do jogo: de que save ele abre, o RenoDX, os mods e as conquistas.
fn ajustes_do_jogo(p: &mut Pano, nome: &str, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, &juntar(&["Ajustes do jogo", nome]), w, h);
    let de = p.marca();
    let linhas = layout::ajustes_linhas(ui);
    let so_diz = |l: layout::AjusteLinha| matches!(l, layout::AjusteLinha::SemSave | layout::AjusteLinha::AvisoXbox | layout::AjusteLinha::XboxConsultando);
    lista(p, n, sel, false, |ui, i| ui.ajuste_linha = i, |i| {
        let (titulo, _, _, marcada) = layout::ajuste_texto(ui, linhas[i]);
        let l = Linha::nova(titulo).cor(if so_diz(linhas[i]) { CINZA } else { TINTA });
        match marcada { Some(on) => l.com(Ponta::Escolhe(on)), None => l }
    });
    let mut v = SELECIONAR.to_vec();
    if let Some(&agora) = linhas.get(sel) {
        let (titulo, detalhe, _, _) = layout::ajuste_texto(ui, agora);
        let mut l = Lado::novo();
        l.cabeca(p, &titulo, CINZA);
        l.texto(p, &detalhe, TINTA);
        if so_diz(agora) { v.remove(0); }
    }
    acende(p, de);
    dicas(p, &v);
}

/// De onde baixar: as versões de todas as fontes e, à direita, a em foco e o caminho dela.
fn baixar(p: &mut Pano, nome: &str, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, &juntar(&["Baixar", nome]), w, h);
    let de = p.marca();
    if n == 0 {
        vazia(p, "Nenhuma fonte tem este jogo", "Adicione fontes em Configurações, Fontes.");
        acende(p, de);
        return dicas(p, &[(Button::Back, "Voltar")]);
    }
    lista(p, n, sel, false, |ui, i| ui.detail_option = i, |i| {
        let o = &ui.detail_options[i];
        Linha::nova(&o.source).vale(if o.size.is_empty() { "—" } else { &o.size })
    });
    let o = &ui.detail_options[sel];
    // No pé, por onde ela baixa, que o LB e o RB trocam.
    let (rd_ok, via) = (layout::sheet_debrid_available(ui), layout::sheet_via_debrid(ui));
    let (direto, como, ..) = layout::plain_route(&o.uri);
    let do_rd = if !ui.debrid_ok { "Conecte a conta em Configurações" } else if !rd_ok { "Não serve para esta versão" } else { "Servidor premium · o mais rápido" };
    let y0 = 420.0;
    p.dash(CORPO, DX, y0, "Baixar por", CINZA);
    for (k, (nome, diz, on, vale)) in [("Real-Debrid", do_rd, via, rd_ok), (direto, como, !via, true)].into_iter().enumerate() {
        let y = y0 + 14.0 + 50.0 * k as f32;
        if on { p.ret(DX - 8.0, y, DW + 16.0, 50.0, 0.0, argb(0x240a7d0a)); }
        p.borda(DX, y + 15.0, 20.0, 20.0, 10.0, alpha(TINTA, 0.0), if vale { TINTA } else { APAGADA }, 2.0);
        if on { p.ret(DX + 5.0, y + 20.0, 10.0, 10.0, 5.0, VERDE_TEXTO); }
        let dx = p.dash(CORPO, DX + 32.0, y + 32.0, nome, if vale { TINTA } else { APAGADA }) + 46.0;
        let diz = p.corta_dash((Dash, 18.4), diz, DW - dx);
        p.dash((Dash, 18.4), DX + dx, y + 32.0, &diz, CINZA);
        let r = [p.x(DX - 8.0), p.y(y), p.l(DW + 16.0), p.l(50.0)];
        p.t.list.alvo_agir(r[0], r[1], r[2], r[3], |ui, i| ui.download_via_debrid = i == 0, k);
    }
    let pasta = if ui.download_pasta.is_empty() { "na pasta de downloads" } else { ui.download_pasta.as_str() };
    let t = p.corta_dash(CORPO, &juntar(&[&format!("Salvar em {pasta}").replace("em na", "na"), &ui.download_livre]), DW);
    p.dash(CORPO, DX, DFIM - 4.0, &t, CINZA);
    let mut l = Lado::novo();
    l.cabeca(p, &o.source, CINZA);
    let limite = l.y + CORPO_LINHA * 3.0;
    l.ate(p, &o.title, TINTA, limite.min(y0 - 80.0));
    if !o.date.is_empty() && l.y < y0 - 30.0 { l.dado(p, "Data", &o.date); }
    acende(p, de);
    dicas(p, &[(Button::Accept, "Baixar"), (Button::Back, "Voltar"), (Button::LeftShoulder, ""), (Button::RightShoulder, "Trocar o caminho")]);
}

/// O que dizer quando a lista de conquistas está vazia. `meu`: o jogo não é do Catálogo.
fn sem_conquistas(ui: &UiState, meu: bool) -> (String, &str) {
    use crate::conquistas_retro::Estado as Retro;
    let emulador = matches!(ui.retro_fonte, "RPCS3" | "Xenia");
    let na_loja = ui.detail_info.as_ref().map_or(0, |i| i.achievements_total);
    match ui.retro {
        Retro::Buscando => ("Buscando as conquistas".into(), if ui.retro_fonte == "TrophyNX" { "Nas listas do TrophyNX." } else if emulador { "Nos jogos que já abriram no emulador." } else { "No RetroAchievements." }),
        Retro::PedeConta => ("Este jogo tem conquistas no RetroAchievements".into(), if ui.retro_recado.is_empty() { "Entre com a sua conta para ver a lista e o que você já tem. A conta é grátis, em retroachievements.org." } else { &ui.retro_recado }),
        Retro::SemConquistas => (if emulador { "As conquistas ainda não apareceram" } else { "Nenhuma conquista para este jogo" }.into(),
            if ui.retro_fonte == "TrophyNX" { "O TrophyNX ainda não tem uma lista para este jogo." } else if emulador { "A lista aparece depois que o jogo abrir pela primeira vez no emulador." } else { "Não encontrei este nome na lista do RetroAchievements." }),
        Retro::Falhou => ("Não consegui ler as conquistas".into(), "O RetroAchievements não respondeu. Se continuar, entre de novo na conta."),
        Retro::Fora | Retro::Pronto if na_loja > 0 => (format!("{na_loja} conquistas"), if meu { "Lendo a lista. Ela aparece aqui em instantes." } else { "Instale e jogue para acompanhar o seu progresso aqui." }),
        Retro::Fora | Retro::Pronto => ("Nenhuma conquista para mostrar".into(), "Quando o jogo tiver conquistas, elas aparecem aqui."),
    }
}

/// As conquistas do jogo: a lista, com o G de cada uma, e a em foco à direita.
fn conquistas(p: &mut Pano, nome: &str, meu: bool, sel: usize, n: usize, w: f32, h: f32) {
    use crate::conquistas_retro::Estado as Retro;
    let ui = p.ui();
    // Uma por linha: a entrada anda de uma em uma até a última.
    ui.achievement_rows_fit.set(1);
    let le = meu || ui.retro == Retro::Pronto;
    let todas = &ui.achievements;
    moldura(p, &juntar(&["Conquistas", nome]), w, h);
    let de = p.marca();
    if n == 0 {
        let (titulo, frase) = sem_conquistas(ui, meu);
        vazia(p, &titulo, frase);
        acende(p, de);
        let mut v = SELECIONAR.to_vec();
        if matches!(ui.retro, Retro::PedeConta | Retro::Falhou) { v[0].1 = "Entrar no RetroAchievements"; } else { v.remove(0); }
        return dicas(p, &v);
    }
    let escondida = |a: &layout::AchievementRow| a.secret && !a.unlocked;
    let titulo = |a: &layout::AchievementRow| if escondida(a) { "Conquista secreta".to_string() } else { a.name.clone() };
    lista(p, n, sel, false, |ui, i| ui.achievement_row = i, |i| {
        let a = &todas[i];
        let l = Linha::nova(titulo(a)).icone(if escondida(a) { -1 } else { a.icon }, if a.unlocked { icon::STAR } else { icon::KEY }).cor(if a.unlocked || !le { TINTA } else { APAGADA });
        if a.gamerscore > 0 { l.vale(format!("{} G", a.gamerscore)) } else { l }
    });
    let a = &todas[sel];
    imagem(p, if escondida(a) { -1 } else { a.icon }, if a.unlocked { icon::STAR } else { icon::KEY }, DX, 156.0, 84.0, CINZA);
    let mut y = 178.0;
    for li in p.quebra_dash(CABECA, &titulo(a), DW - 100.0, 3) { p.dash(CABECA, DX + 100.0, y, &li, TINTA); y += CABECA_LINHA; }
    let feitas = todas.iter().filter(|a| a.unlocked).count();
    let mut l = Lado { y: 282.0 };
    l.ate(p, if escondida(a) { "Continue jogando para descobrir." } else { &a.description }, TINTA, 282.0 + CORPO_LINHA * 3.0);
    if le { l.dado(p, if a.unlocked { "Obtida" } else { "Ainda não obtida" }, &a.unlocked_on); }
    if let Some(r) = a.raridade { l.dado(p, "Quem tem", &format!("{r:.1}%").replace('.', ",")); }
    // O jogo inteiro, sempre no mesmo lugar.
    let mut l = Lado { y: 500.0 };
    if le {
        l.dado(p, "Obtidas", &format!("{feitas} de {n}"));
        l.barra(p, feitas as f32 / n as f32, VERDE_TEXTO);
        let (tem, tudo) = todas.iter().fold((0, 0), |(t, s), a| (t + if a.unlocked { a.gamerscore } else { 0 }, s + a.gamerscore));
        if tudo > 0 { l.dado(p, "Gamerscore", &format!("{tem} de {tudo} G")); }
        else if let Some(g) = crate::g_estimado::do_jogo(todas.iter().map(|a| (a.gamerscore, a.raridade))) { l.dado(p, "G estimado", &format!("{g} G")); }
    } else { l.dado(p, "Conquistas", &n.to_string()); }
    acende(p, de);
    dicas(p, &[(Button::Back, "Voltar")]);
}

/* ---------------- as listas da biblioteca ---------------- */

/// As ordens do Catálogo, ou os consoles dos Clássicos.
fn seletor(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    let ordens = ui.source_filter == layout::ABA_CATALOGO;
    let ordem = |k: usize| crate::listas::Ordem::TODAS.get(k).copied().filter(|_| ordens);
    moldura(p, if ordens { "Ordenar por" } else { "Escolher console" }, w, h);
    let de = p.marca();
    let nome = |k: usize| ui.seletor_lista[k].0.unwrap_or("Todos os consoles");
    lista(p, n, sel, true, |ui, i| ui.seletor_sel = i, |i| {
        let marcado = if ordens { ordem(i) == Some(ui.ordem_catalogo) } else { ui.seletor_lista[i].0 == ui.console_classicos };
        Linha::nova(nome(i)).com(Ponta::Escolhe(marcado))
    });
    if n > 0 {
        let mut l = Lado::novo();
        l.cabeca(p, nome(sel), CINZA);
        match ordem(sel) {
            Some(o) => { l.texto(p, o.explica(), TINTA); l.texto(p, "A ordem fica guardada e vale para o Catálogo inteiro.", CINZA); }
            None => { l.dado(p, "Jogos", &layout::thousands(ui.seletor_lista[sel].1 as u32)); l.y += 15.0; l.texto(p, "A aba mostra só os jogos do console escolhido.", CINZA); }
        }
    }
    acende(p, de);
    dicas(p, &SELECIONAR);
}

/// A aba Recomp: os ports à esquerda e, à direita, o que o port em foco é e do que precisa.
fn ports(p: &mut Pano, sel: usize, n: usize, w: f32, h: f32) {
    let ui = p.ui();
    moldura(p, "", w, h);
    m360_biblioteca::alto(p);
    m360_biblioteca::abas(p);
    // O filtro da plataforma, que os lados trocam, e a busca.
    let filtro = if ui.recomp_filtro.is_empty() { "Todas as plataformas" } else { &ui.recomp_filtro };
    let busca = if ui.recomp_busca.is_empty() { String::new() } else { format!("Busca: {}", ui.recomp_busca) };
    let t = p.corta_dash((Dash, 18.4), &juntar(&[&format!("‹ {filtro} ›"), &recomp::milhares(n), &busca]), 700.0);
    p.dash((Dash, 18.4), 94.0, 62.0, &t, CLARO);
    let t = p.corta_dash((Dash, 18.4), &recomp::resumo(ui), 880.0);
    p.dash((Dash, 18.4), PX, 626.0, &t, alpha(CLARO, 0.85));
    let de = p.marca();
    let todos = recomp::visiveis(ui);
    if n == 0 {
        let (titulo, frase) = recomp::sem_ports(ui);
        vazia(p, titulo, frase);
    } else {
        let jogos = &ui.recomp.jogos;
        let na_lista = ui.focus == Focus::Grid;
        lista(p, n, if na_lista { sel } else { usize::MAX }, false, |ui, i| (ui.focus, ui.recomp_sel) = (Focus::Grid, i), |i| {
            let j = &jogos[todos[i]];
            let l = Linha::nova(&j.titulo);
            if j.construindo { l.vale("instalando") } else if j.instalado() { l.com(Ponta::Escolhe(true)) } else { l }
        });
        let j = &jogos[todos[sel]];
        let fonte = p.t.atlas.font(p.t.fonts.sub);
        let r = [p.x(DX), p.y(146.0), p.l(100.0), p.l(150.0)];
        recomp::capa(p.t.list, fonte, ui, j, r[0], r[1], r[2], r[3], 0.0);
        let (x, larg) = (DX + 116.0, DW - 116.0);
        let mut y = 166.0;
        for li in p.quebra_dash(CABECA, &j.titulo, larg, 2) { p.dash(CABECA, x, y, &li, TINTA); y += CABECA_LINHA; }
        let quem = juntar(&[&j.plataforma, if j.jogo == j.titulo { "" } else { &j.jogo }]);
        for (t, cor) in [(quem, CINZA), (if j.autor.is_empty() { String::new() } else { format!("por {}", j.autor) }, CINZA), (recomp::situacao_em(ui, j).0, if j.instalado() { VERDE_TEXTO } else { TINTA })] {
            if t.is_empty() || y > 300.0 { continue; }
            let t = p.corta_dash(CORPO, &t, larg);
            p.dash(CORPO, x, y, &t, cor);
            y += CORPO_LINHA - 2.0;
        }
        // No pé, o andamento da instalação ou o que deu errado.
        let topo = if j.construindo {
            let (k, t) = j.passo;
            let mut l = Lado { y: 582.0 };
            l.barra(p, j.fracao.unwrap_or(if t > 0 { k as f32 / t as f32 } else { 0.0 }), VERDE_TEXTO);
            let t = p.corta_dash(CORPO, &j.etapa, DW);
            p.dash(CORPO, DX, 552.0, &t, TINTA);
            552.0
        } else { no_pe(p, &j.erro, 3, PERIGO) };
        let fim = topo - CORPO_LINHA - 6.0;
        let mut l = Lado { y: 330.0 };
        let falta = if j.instalado() || j.falta_arquivo.is_empty() { String::new() } else { format!("Ainda falta: {}", j.falta_arquivo) };
        let precisa = if j.precisa.is_empty() { String::new() } else { format!("Precisa: {}", j.precisa) };
        let copia = if j.copia.is_empty() { recomp::sem_copia(ui, j) } else { format!("Sua cópia: {}", std::path::Path::new(&j.copia).file_name().map(|n| n.to_string_lossy()).unwrap_or_default()) };
        let passos = if j.passos.is_empty() { String::new() } else { format!("Antes de jogar: {}", recomp::passos(j)) };
        let motivo = if j.sem_windows { j.motivo.as_str() } else { "" };
        // O que decide se dá para jogar vem primeiro; o resto entra enquanto couber.
        for (t, cor) in [(motivo, PERIGO), (falta.as_str(), PERIGO), (j.nota.as_str(), TINTA), (precisa.as_str(), TINTA), (copia.as_str(), CINZA), (j.aviso.as_str(), CINZA), (passos.as_str(), CINZA), (recomp::versao(j).as_str(), CINZA), (j.situacao_port.as_str(), CINZA), (recomp::projeto(j).as_str(), CINZA)] {
            if t.is_empty() || l.y > fim { continue; }
            let ate = fim.min(l.y + CORPO_LINHA * 2.0);
            l.ate(p, t, cor, ate);
            l.y -= 9.0;
        }
    }
    acende(p, de);
    let legenda = recomp::legendas(ui);
    let mut v: Vec<(Button, &str)> = legenda.split("   ").filter_map(da_legenda).collect();
    if ui.recomp_ajustes.is_none() && !ui.recomp_baixar && !ui.recomp_aviso { v.extend([(Button::LeftShoulder, ""), (Button::RightShoulder, "Mostrar")]); }
    dicas(p, &v);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Quad;

    fn tela(screen: Screen) -> UiState { UiState { tema: Tema::Xbox360, screen, ..Default::default() } }

    #[test]
    fn a_lista_so_rola_quando_o_foco_chega_na_ponta() {
        assert_eq!(topo_novo(0.0, 8, 15), 0.0);
        assert_eq!(topo_novo(0.0, 9, 15), 1.0);
        assert_eq!(topo_novo(6.0, 7, 15), 6.0, "subindo dentro da janela, ela fica");
        assert_eq!(topo_novo(6.0, 3, 15), 3.0);
        assert_eq!(topo_novo(6.0, 2, 4), 0.0, "cabe inteira: nunca rola");
        for n in [1, 9, 10, 80] {
            let mut de = 0.0;
            for sel in (0..n).chain((0..n).rev()) {
                de = topo_novo(de, sel, n);
                assert!((de as usize..de as usize + CABEM).contains(&sel), "{sel} de {n} fora da janela");
            }
        }
    }

    #[test]
    fn a_lista_e_o_texto_cabem_no_painel_sem_se_cobrir() {
        assert!(LX > PX && LX + LW < DX && DX + DW < PX + PW);
        assert!(LY > PY && LY + LINHA * CABEM as f32 <= 600.0 && DFIM < 600.0);
        assert!(PAPEL.windows(2).all(|v| v[0].0 < v[1].0) && PAPEL[0].0 == PY && PAPEL[6].0 == 600.0);
    }

    #[test]
    fn so_o_metro_usa_este_painel() {
        for t in Tema::TODOS {
            let mut ui = tela(Screen::Settings);
            ui.tema = t;
            assert_eq!(aberta(&ui), t == Tema::Xbox360);
        }
        assert!(!aberta(&tela(Screen::Library)));
    }

    #[test]
    fn as_dicas_saem_da_legenda_comum() {
        assert_eq!(da_legenda("[A] Atualizar fonte"), Some((Button::Accept, "Atualizar fonte")));
        assert_eq!(da_legenda("[X] Remover"), Some((Button::Alternate, "Remover")));
        assert_eq!(da_legenda("[DPAD] Navegar"), None);
    }

    /// Em toda categoria e página, com a letra de verdade: nada é escrito fora do painel nem da
    /// tela, em 16:9, 16:10 e na ultralarga.
    #[test]
    fn toda_tela_cabe_no_painel_em_qualquer_monitor() {
        let lib = Library::default();
        for (w, h) in [(1920.0f32, 1080.0f32), (1920.0, 1200.0), (3440.0, 1440.0)] {
            let (atlas, fonts) = crate::build_atlas(w).unwrap();
            let mut telas: Vec<UiState> = Vec::new();
            for s in 0..SettingsSection::ALL.len() {
                for foco in [ajuste::Focus::Categories, ajuste::Focus::Actions] {
                    let mut ui = tela(Screen::Settings);
                    (ui.settings_section, ui.settings_focus) = (s, foco);
                    telas.push(ui);
                }
            }
            for pg in [Page::Power, Page::Confirm(PowerAction::Shutdown), Page::Fans, Page::Performance, Page::Tarefas, Page::Apps, Page::Dlss5, Page::Guardados] {
                let mut ui = tela(Screen::Console);
                ui.dlss5 = Some(crate::dlss5::Vista::exemplo());
                ui.guardados = crate::retomar::exemplo();
                ui.console.open(pg);
                telas.push(ui);
            }
            telas.extend([tela(Screen::Downloads), tela(Screen::SystemPanel), tela(Screen::UiBridge)]);
            for k in 0..3 {
                let mut ui = tela(Screen::Detail);
                (ui.jogo_ajustes, ui.download_sheet, ui.detail_tab) = (k == 0, k == 1, k / 2);
                ui.detail_options = (0..12).map(|i| layout::CatalogueOption { source: format!("Fonte {i}"), title: "Um nome de versão bem comprido, com idiomas e tudo o que cabe".into(), size: "128,4 GB".into(), date: "11/11/2026".into(), ..Default::default() }).collect();
                ui.achievements = (0..12).map(|i| layout::AchievementRow { name: format!("Conquista {i}"), description: "Termine a campanha inteira no nível mais difícil sem perder nenhum companheiro.".into(), gamerscore: 100, icon: -1, ..Default::default() }).collect();
                telas.push(ui);
            }
            for ui in telas {
                let mut slots = vec![Quad::default(); 20000];
                let mut list = QuadList::new(&mut slots);
                desenha(&mut list, &atlas, &fonts, &lib, None, &ui, w, h);
                let k = 1.5 * (w / 1920.0).min(h / 1080.0);
                let (ox, oy) = ((w - 1280.0 * k) * 0.5, (h - 720.0 * k) * 0.5);
                for q in list.as_slice() {
                    let [x, y, qw, qh] = q.rect;
                    if qw >= w * 0.98 || qw <= 0.0 || qh <= 0.0 { continue; }
                    let (a, b, c, d) = ((x - ox) / k, (y - oy) / k, (x + qw - ox) / k, (y + qh - oy) / k);
                    let no_alto = d <= PY + 1.0;
                    let no_pe = b >= 640.0 && d <= 690.0;
                    assert!(a >= 60.0 && c <= 1240.0 && (no_alto || no_pe || (a >= PX - 2.0 && c <= PX + PW + 2.0 && d <= 604.0)),
                        "{:?} {:?} {:?}: ({a:.0},{b:.0})-({c:.0},{d:.0}) em {w}x{h}", ui.screen, ui.console.page, secao(&ui));
                }
            }
        }
    }
}
