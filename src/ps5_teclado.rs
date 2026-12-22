//! O teclado na tela do tema PS5ish, nas medidas do console em 1920×1080.
//!
//! As quatro fileiras de letras (o arranjo do português do Brasil), e embaixo delas as teclas
//! de função: maiúscula, as três páginas, espaço, apagar, as setas do cursor, os três pontos e
//! Concluído. Cada uma traz no canto o botão do controle que faz o mesmo, e o mapa é o do
//! console: L2 maiúscula, R3 troca a página, triângulo espaço, quadrado apaga, L1 e R1 andam
//! com o cursor, Options abre o menu e R2 conclui.
//!
//! Fora as teclas do sensor de movimento, do ditado e dos emojis, que aqui não fariam nada, é o
//! do console: no lugar delas, a tecla vizinha se estica, como ele próprio faz.

use crate::{
    controller_family::Family,
    input::Direction,
    layout::{Fonts, Keyboard, QuadList, Typing, UiState},
    ps5_icones as ic,
    ps5ish::{argb, regua, Tela, BRANCO, F21, F24, F30, N15, N23, N29, TEXTO},
    text::Atlas,
    theme::{alpha, Color},
};
use std::ops::Range;

pub const LARGO: f32 = 871.0;
pub const ALTO: f32 = 438.0;
const COLUNAS: usize = 12;

const PAGINAS: [[&str; 4]; 3] = [
    ["1234567890%@", "qwertyuiop;#", "asdfghjkl':/", "zxcvbnm,.?ç!"],
    ["1234567890-_", "!@#$%&*()+=/", "\\|[]{}<>^~`´", "\"':;,.?§ºª°£"],
    ["áàâãäåæªéèêë", "íìîïóòôõöøºú", "ùûüçñýÿ,.;:!", "1234567890-?"],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tecla { Letra(char), Maiuscula, Pagina(u8), Espaco, Apagar, Esquerda, Direita, Cima, Baixo, Mais, Pronto }

/// As duas fileiras de baixo: a tecla, onde começa e onde termina, contando da borda.
const FUNCOES: [&[(Tecla, f32, f32)]; 2] = [
    &[(Tecla::Maiuscula, 1.0, 232.5), (Tecla::Pagina(0), 233.5, 348.0), (Tecla::Pagina(1), 348.0, 463.5), (Tecla::Pagina(2), 463.5, 579.5), (Tecla::Espaco, 581.5, 725.0), (Tecla::Apagar, 726.5, 870.0)],
    &[(Tecla::Esquerda, 1.0, 58.5), (Tecla::Direita, 59.5, 116.5), (Tecla::Cima, 117.5, 174.5), (Tecla::Baixo, 175.5, 232.5), (Tecla::Mais, 233.5, 579.5), (Tecla::Pronto, 581.5, 870.0)],
];
const LINHA_1: f32 = 328.0;
const LINHA_2: f32 = 384.0;
const TECLA_H: f32 = 54.0;

fn centro(linha: usize, col: usize) -> f32 {
    match linha {
        0..=3 => 62.3 + 746.4 / (COLUNAS - 1) as f32 * col as f32,
        _ => { let (_, a, b) = FUNCOES[linha - 4][col]; (a + b) * 0.5 }
    }
}
fn quantas(linha: usize) -> usize { if linha < 4 { COLUNAS } else { FUNCOES[linha - 4].len() } }

/// A tecla em foco, com a maiúscula já aplicada.
pub fn tecla(b: &Keyboard) -> Tecla {
    if b.row >= 4 { return FUNCOES[(b.row - 4).min(1)][b.col.min(5)].0; }
    Tecla::Letra(letra(b, b.row, b.col))
}
fn letra(b: &Keyboard, linha: usize, col: usize) -> char {
    let c = PAGINAS[b.pagina.min(2) as usize][linha.min(3)].chars().nth(col.min(COLUNAS - 1)).unwrap_or(' ');
    // O "ª" e o "ß" não têm maiúscula de uma letra só: ficam como estão.
    let mut m = c.to_uppercase();
    match (b.shift, m.next(), m.next()) { (true, Some(u), None) => u, _ => c }
}

/// Acabou de abrir: o foco começa no meio, e uma mensagem começa com maiúscula.
pub(crate) fn chegar(ui: &mut UiState) {
    let vazio = ui.social.rascunho.is_empty();
    if let Some(b) = ui.keyboard.as_mut().filter(|b| b.novo) {
        (b.row, b.col, b.novo) = (2, 4, false);
        b.shift = b.target == Typing::Chat && vazio;
    }
}

/// O que o foco conta para o anel (e o som): a tecla e o menu.
pub(crate) fn foco(ui: &UiState) -> u64 {
    ui.keyboard.as_ref().map_or(0, |b| 1 + b.row as u64 * 100 + b.col as u64 + b.menu.map_or(0, |m| 10_000 * (m as u64 + 1)))
}

/// Os botões do controle neste quadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Toque {
    pub up: u32, pub down: u32, pub left: u32, pub right: u32,
    pub a: bool, pub b: bool, pub x: bool, pub y: bool,
    pub lb: bool, pub rb: bool, pub lt: bool, pub rt: bool, pub r3: bool, pub menu: bool,
}

/// O que a tecla faz com o texto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faz { Escreve(char), Apaga, Anda(i32), Comeco, Fim, Colar, Copiar, Limpar, Pronto, Cancela }

const MENU: [(&str, Faz); 3] = [("Colar", Faz::Colar), ("Copiar", Faz::Copiar), ("Apagar tudo", Faz::Limpar)];
/// Uma senha não vai para a área de transferência.
fn menu(escondido: bool) -> impl Iterator<Item = (&'static str, Faz)> { MENU.into_iter().filter(move |m| !(escondido && m.1 == Faz::Copiar)) }

fn andar(b: &mut Keyboard, d: Direction) {
    match d {
        Direction::Left => b.col = b.col.saturating_sub(1),
        Direction::Right => b.col = (b.col + 1).min(quantas(b.row) - 1),
        Direction::Up | Direction::Down => {
            let nova = if d == Direction::Up { b.row.saturating_sub(1) } else { (b.row + 1).min(5) };
            if nova == b.row { return; }
            // Cai na tecla que está em cima ou embaixo desta; sem nenhuma, na mais perto.
            let x = centro(b.row, b.col);
            let longe = |i: usize| match nova {
                4 | 5 => { let (_, de, ate) = FUNCOES[nova - 4][i]; (de - x).max(x - ate).max(0.0) }
                _ => (centro(nova, i) - x).abs(),
            };
            let mais_perto = (0..quantas(nova)).min_by(|&i, &j| longe(i).total_cmp(&longe(j))).unwrap_or(0);
            // Entre duas fileiras de letras, a coluna é a mesma.
            b.col = if nova < 4 && b.row < 4 { b.col } else { mais_perto };
            b.row = nova;
        }
    }
}

fn apertar(b: &mut Keyboard, t: Tecla) -> Option<Faz> {
    match t {
        Tecla::Letra(c) => {
            // Uma maiúscula só, a menos que esteja travada.
            if !b.trava { b.shift = false; }
            return Some(Faz::Escreve(c));
        }
        // Uma vez, a próxima letra; duas, travada; três, solta.
        Tecla::Maiuscula => (b.shift, b.trava) = match (b.shift, b.trava) { (false, _) => (true, false), (true, false) => (true, true), _ => (false, false) },
        Tecla::Pagina(p) => b.pagina = p,
        Tecla::Espaco => return Some(Faz::Escreve(' ')),
        Tecla::Apagar => return Some(Faz::Apaga),
        Tecla::Esquerda => return Some(Faz::Anda(-1)),
        Tecla::Direita => return Some(Faz::Anda(1)),
        Tecla::Cima => return Some(Faz::Comeco),
        Tecla::Baixo => return Some(Faz::Fim),
        Tecla::Mais => b.menu = Some(0),
        Tecla::Pronto => return Some(Faz::Pronto),
    }
    None
}

/// Um quadro do controle no teclado. Devolve o que fazer com o texto, na ordem.
pub fn passo(b: &mut Keyboard, t: &Toque, escondido: bool) -> Vec<Faz> {
    if let Some(sel) = b.menu {
        let itens = menu(escondido).count();
        let sel = (sel + t.down as usize).saturating_sub(t.up as usize).min(itens - 1);
        b.menu = if t.b || t.menu || t.a { None } else { Some(sel) };
        return if t.a { menu(escondido).nth(sel).map(|m| m.1).into_iter().collect() } else { Vec::new() };
    }
    for (n, d) in [(t.up, Direction::Up), (t.down, Direction::Down), (t.left, Direction::Left), (t.right, Direction::Right)] {
        for _ in 0..n.min(20) { andar(b, d); }
    }
    let mut v = Vec::new();
    if t.a { let k = tecla(b); v.extend(apertar(b, k)); }
    for (aperto, k) in [(t.y, Tecla::Espaco), (t.x, Tecla::Apagar), (t.lb, Tecla::Esquerda), (t.rb, Tecla::Direita), (t.lt, Tecla::Maiuscula), (t.menu, Tecla::Mais), (t.r3, Tecla::Pagina((b.pagina + 1) % 3)), (t.rt, Tecla::Pronto)] {
        if aperto { v.extend(apertar(b, k)); }
    }
    if t.b { v.push(Faz::Cancela); }
    v
}

/// Onde o cursor está, em bytes, com `depois` letras à direita dele.
pub fn cursor(texto: &str, depois: usize) -> usize {
    if depois == 0 { return texto.len(); }
    texto.char_indices().rev().nth(depois - 1).map_or(0, |(i, _)| i)
}

/// Faz no texto o que a tecla pediu. Concluir e cancelar são de quem chamou.
pub fn aplicar(texto: &mut String, depois: &mut usize, faz: Faz) {
    let total = texto.chars().count();
    *depois = (*depois).min(total);
    let em = cursor(texto, *depois);
    match faz {
        Faz::Escreve(c) => texto.insert(em, c),
        Faz::Apaga => if let Some((i, _)) = texto[..em].char_indices().next_back() { texto.remove(i); },
        Faz::Anda(n) => *depois = (*depois as i64 - n as i64).clamp(0, total as i64) as usize,
        Faz::Comeco => *depois = total,
        Faz::Fim => *depois = 0,
        Faz::Colar => if let Some(t) = crate::sources::clipboard_text() {
            // Uma linha só: a quebra vira espaço.
            let limpo: String = t.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            texto.insert_str(em, &limpo);
        },
        Faz::Copiar => { crate::sources::set_clipboard_text(texto); }
        Faz::Limpar => { texto.clear(); *depois = 0; }
        Faz::Pronto | Faz::Cancela => {}
    }
}

/* ------------------------------------------------------------------ */
/* O desenho                                                           */
/* ------------------------------------------------------------------ */

/// O texto partido em linhas de `largura`, sem perder nenhum espaço: o cursor anda por ele.
fn linhas(t: &Tela, k: usize, texto: &str, largura: f32) -> Vec<Range<usize>> {
    let (f, e) = (t.letra(k), t.fonts.ps5_escala);
    let mut v = Vec::new();
    let (mut de, mut largo, mut espaco) = (0, 0.0, None);
    for (i, c) in texto.char_indices() {
        let passo = f.glyph(c).advance / e;
        if largo + passo > largura && i > de && c != ' ' {
            let corte = espaco.filter(|&p| p > de).unwrap_or(i);
            v.push(de..corte);
            de = corte;
            largo = t.mede(k, &texto[de..i]);
            espaco = None;
        }
        if c == ' ' { espaco = Some(i + 1); }
        largo += passo;
    }
    v.push(de..texto.len());
    v
}

/// O texto com o cursor: até `max` linhas a cada `passo`, sempre com a do cursor à vista. `cy` é
/// o meio da primeira. Vazio, a `dica` apagada.
#[allow(clippy::too_many_arguments)]
pub(crate) fn campo(t: &mut Tela, (forte, fina): (usize, usize), x: f32, cy: f32, largura: f32, max: usize, passo: f32, texto: &str, dica: &str, depois: usize, com_cursor: bool) {
    let barra = |t: &mut Tela, x: f32, cy: f32| t.ret(x, cy - 18.0, 2.5, 36.0, 0.0, alpha(BRANCO, 0.62));
    if texto.is_empty() {
        t.diz_ate(fina, x, cy, dica, largura, alpha(TEXTO, 0.68));
        if com_cursor { barra(t, x - 1.0, cy); }
        return;
    }
    let em = cursor(texto, depois);
    if max == 1 {
        // Uma linha só: ela corre de lado para o cursor ficar à vista.
        let ate = t.mede(forte, &texto[..em]);
        let corre = (ate - largura + 4.0).max(0.0);
        let mut de = 0;
        let mut pulou = 0.0;
        for (i, c) in texto.char_indices() {
            if pulou >= corre { de = i; break; }
            pulou += t.mede(forte, c.encode_utf8(&mut [0; 4]));
        }
        t.diz_ate(forte, x, cy, &texto[de..], largura + 4.0, BRANCO);
        if com_cursor { let cx = t.mede(forte, &texto[de..em.max(de)]); barra(t, x + cx + 1.0, cy); }
        return;
    }
    let partes = linhas(t, forte, texto, largura);
    let na = partes.iter().rposition(|l| l.start <= em).unwrap_or(0);
    let primeira = (na + 1).saturating_sub(max);
    for (n, l) in partes.iter().skip(primeira).take(max).enumerate() {
        t.diz(forte, x, cy + passo * n as f32, &texto[l.clone()], BRANCO);
    }
    if com_cursor { let cx = t.mede(forte, &texto[partes[na].start..em]); barra(t, x + cx + 1.0, cy + passo * (na - primeira) as f32); }
}

/// O fundo do campo em edição, claro à esquerda, com a linha embaixo.
pub(crate) fn fundo_do_campo(t: &mut Tela, x: f32, y: f32, w: f32, h: f32) {
    let s = t.r.s;
    t.list.ramp(x * s, y * s, w * s, h * s, argb(0xff262b2e), argb(0xff14181c), 0.0);
    t.list.ramp(x * s, (y + h - 3.0) * s, w * s, 3.0 * s, argb(0xff67686b), argb(0xff22262c), 0.0);
}

/// O nome (ou o desenho) do botão no canto da tecla.
fn canto(t: &mut Tela, tecla: Tecla, dir: f32, y: f32) {
    const COR: Color = argb(0xffa4a6a8);
    let ps = t.ui.controller == Family::PlayStation;
    let cy = y + 11.0;
    let nome = match (tecla, ps) {
        (Tecla::Maiuscula, true) => "L2", (Tecla::Maiuscula, false) => "LT",
        (Tecla::Pagina(2), true) => "R3", (Tecla::Pagina(2), false) => "RS",
        (Tecla::Esquerda, true) => "L1", (Tecla::Esquerda, false) => "LB",
        (Tecla::Direita, true) => "R1", (Tecla::Direita, false) => "RB",
        (Tecla::Pronto, true) => "R2", (Tecla::Pronto, false) => "RT",
        (Tecla::Espaco, false) => "Y", (Tecla::Apagar, false) => "X",
        (Tecla::Espaco, true) => { t.icone(ic::TRIANGULO, dir - 11.0, cy, 13.5, COR); return; }
        (Tecla::Apagar, true) => { t.icone(ic::QUADRADO, dir - 11.0, cy, 12.5, COR); return; }
        (Tecla::Mais, _) => { for n in 0..3 { t.ret(dir - 18.0, cy - 5.5 + 5.0 * n as f32, 14.0, 1.5, 0.0, COR); } return; }
        _ => return,
    };
    let w = t.mede(N15, nome);
    t.diz(N15, dir - 4.0 - w, cy, nome, COR);
}

/// As teclas, com o canto em (x, y).
fn teclas(t: &mut Tela, b: &Keyboard, x: f32, y: f32, pronto: &str) {
    let s = t.r.s;
    // Claro à esquerda, escuro da metade em diante, e mais um pouco de luz no canto de baixo.
    const CLARO: Color = argb(0xff1d2125);
    const FUNDO: Color = argb(0xff14181c);
    t.ret(x, y, 100.0, ALTO, 0.0, CLARO);
    t.list.ramp((x + 100.0) * s, y * s, 540.0 * s, ALTO * s, CLARO, FUNDO, 0.0);
    t.ret(x + 640.0, y, LARGO - 640.0, ALTO, 0.0, FUNDO);
    t.list.canto_claro(x * s, y * s, LARGO * s, ALTO * s, alpha(BRANCO, 0.0), alpha(BRANCO, 0.051), 0.0);
    let livre = b.menu.is_none();
    let anel = |t: &mut Tela, x: f32, y: f32, w: f32, h: f32| {
        t.varrida(x, y, w, h, 3.0);
        t.anel_do_guia(x, y, w, h, 4.0, 4.0);
    };
    for linha in 0..4 {
        for col in 0..COLUNAS {
            let (cx, cy) = (x + centro(linha, col), y + 99.0 + 64.3 * linha as f32);
            let foco = livre && b.row == linha && b.col == col;
            let c = letra(b, linha, col);
            let mut letras = [0; 4];
            let c = c.encode_utf8(&mut letras);
            if foco { anel(t, cx - 29.0, cy - 29.0, 58.0, 58.0); }
            let k = if foco { N29 } else { F30 };
            let w = t.mede(k, c);
            t.diz(k, cx - w * 0.5, cy, c, if foco { BRANCO } else { TEXTO });
            t.list.alvo_foco((cx - 33.9) * s, (cy - 32.0) * s, 67.8 * s, 64.0 * s, foco, |ui, i| if let Some(b) = ui.keyboard.as_mut() { (b.row, b.col, b.menu) = (i / 100, i % 100, None); }, linha * 100 + col);
        }
    }
    let cinza = |a: u32, b: u32| (argb(0xff00_0000 | a), argb(0xff00_0000 | b));
    for (n, fila) in FUNCOES.iter().enumerate() {
        let ty = y + if n == 0 { LINHA_1 } else { LINHA_2 };
        for (col, &(tecla, de, ate)) in fila.iter().enumerate() {
            let (tx, w, cx, cy) = (x + de, ate - de, x + (de + ate) * 0.5, ty + TECLA_H * 0.5);
            // As teclas são de vidro: a chapa por baixo as clareia à esquerda.
            let (a, z) = match tecla {
                Tecla::Maiuscula => cinza(0x393c3f, 0x35393b),
                Tecla::Pagina(p) => [cinza(0x424549, 0x414447), cinza(0x414447, 0x3e4145), cinza(0x3e4145, 0x3a3e42)][p as usize],
                Tecla::Espaco => cinza(0x2b2f33, 0x292c31),
                Tecla::Apagar => cinza(0x2a2b30, 0x292a30),
                Tecla::Mais => cinza(0x34383a, 0x2c3034),
                Tecla::Pronto => cinza(0x2b2f33, 0x292a2f),
                _ => cinza(0x373b3d, 0x35393b),
            };
            t.list.ramp(tx * s, ty * s, w * s, TECLA_H * s, a, z, 0.0);
            let foco = livre && b.row == n + 4 && b.col == col;
            match tecla {
                Tecla::Maiuscula => t.icone(if b.trava { ic::TRAVADA } else if b.shift { ic::MAIUSCULA_CHEIA } else { ic::MAIUSCULA }, cx, cy, 28.0, BRANCO),
                Tecla::Pagina(p) => {
                    let ativa = b.pagina == p;
                    let nome = ["ABC", "@#:", "à"][p as usize];
                    let k = if ativa { N23 } else { F24 };
                    let nw = t.mede(k, nome);
                    t.diz(k, cx - nw * 0.5, cy, nome, if ativa { BRANCO } else { alpha(TEXTO, 0.90) });
                    if ativa { t.ret(tx, ty + TECLA_H - 3.5, w, 3.5, 0.0, argb(0xffa3a4a6)); }
                }
                Tecla::Espaco => t.icone(ic::ESPACO, cx, cy, 38.0, BRANCO),
                Tecla::Apagar => t.icone(ic::APAGAR, cx, cy, 37.0, BRANCO),
                Tecla::Esquerda => t.icone(ic::PARA_ESQUERDA, cx, cy, 21.0, BRANCO),
                Tecla::Direita => t.icone(ic::PARA_DIREITA, cx, cy, 21.0, BRANCO),
                Tecla::Cima => t.icone(ic::PARA_CIMA, cx, cy, 22.0, BRANCO),
                Tecla::Baixo => t.icone(ic::PARA_BAIXO, cx, cy, 22.0, BRANCO),
                Tecla::Mais => t.icone(ic::PONTOS, cx, cy, 36.0, BRANCO),
                Tecla::Pronto => { let nw = t.mede(N29, pronto); t.diz(N29, cx - nw * 0.5, cy, pronto, BRANCO); }
                Tecla::Letra(_) => {}
            }
            canto(t, tecla, x + ate, ty);
            if foco { anel(t, tx, ty, w, TECLA_H); }
            t.list.alvo_foco(tx * s, ty * s, w * s, TECLA_H * s, foco, |ui, i| if let Some(b) = ui.keyboard.as_mut() { (b.row, b.col, b.menu) = (i / 100, i % 100, None); }, (n + 4) * 100 + col);
        }
    }
    if let Some(sel) = b.menu {
        let nomes: Vec<String> = menu(crate::layout::teclado_escondido(t.ui, b.target)).map(|m| m.0.to_string()).collect();
        let (mw, mh) = (t.largo_do_menu(&nomes), crate::ps5ish::alto_do_menu(nomes.len()));
        let mx = (x + LARGO + 8.0).min(t.r.w - mw - 24.0);
        t.menu_curto(mx, (y + LINHA_2 + TECLA_H - mh).max(24.0), &nomes, sel.min(nomes.len() - 1), |ui, i| if let Some(b) = ui.keyboard.as_mut() { b.menu = Some(i); });
    }
}

/// Os campos de busca: a página é a de pesquisa do console, com o campo no alto.
fn de_busca(alvo: Typing) -> Option<&'static str> {
    Some(match alvo { Typing::Search => "Jogos", Typing::RecompBusca => "Ports", Typing::ModsBusca => "Mods", Typing::BuscarAmigo => "Jogadores", _ => return None })
}

/// O teclado por cima da tela.
pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, b: &Keyboard, texto: &str, w: f32, h: f32) {
    // Na conversa o campo é da própria conversa (`ps5_social.rs`).
    if b.fisico && b.target == Typing::Chat { return; }
    let escondido;
    let mostrado = if crate::layout::teclado_escondido(ui, b.target) { escondido = "•".repeat(texto.chars().count()); escondido.as_str() } else { texto };
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r: regua(w, h) };
        let dica = crate::layout::teclado_dica(ui, b.target);
        if b.target == Typing::Chat {
            teclas(t, b, crate::ps5_social::CARTAO_X + 24.0, crate::ps5_social::CARTAO_Y + 520.0, "Enviar");
        } else if let Some(aba) = de_busca(b.target) {
            crate::layout::alvos_cobrir();
            t.list.fundo_de_luz(w, h);
            t.diz(F30, 173.0, 65.0, aba, BRANCO);
            fundo_do_campo(t, 173.0, 118.0, t.r.w - 345.0, 72.0);
            t.icone(ic::LUPA, 212.0, 154.0, 31.0, BRANCO);
            campo(t, (N29, F30), 243.0, 154.0, t.r.w - 430.0, 1, 0.0, mostrado, dica, b.depois, true);
            if b.fisico { ajuda(t, 173.0, 214.0); } else { teclas(t, b, 173.0, 190.0, "Concluído"); }
        } else {
            t.ret(0.0, 0.0, t.r.w, t.r.h, 0.0, alpha(argb(0xff010207), 0.96));
            let x = (t.r.w - LARGO) * 0.5;
            let y = t.r.h * 0.5 - 12.0;
            let titulo = crate::layout::teclado_titulo(ui, b.target);
            let tw = t.mede(F30, titulo);
            t.diz(F30, (t.r.w - tw) * 0.5, y - 64.0, titulo, TEXTO);
            fundo_do_campo(t, x, y, LARGO, 70.0);
            campo(t, (N29, F30), x + 16.0, y + 35.0, LARGO - 32.0, 1, 0.0, mostrado, dica, b.depois, true);
            if b.fisico { ajuda(t, x, y + 94.0); } else { teclas(t, b, x, y + 80.0, "Concluído"); }
        }
    });
}

/// Com o teclado de verdade, as teclas da tela não aparecem: só o que o Enter e o Esc fazem.
fn ajuda(t: &mut Tela, x: f32, cy: f32) {
    t.diz(F21, x, cy, "Enter confirma · Esc cancela · um botão do controle abre o teclado na tela", alpha(TEXTO, 0.68));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b() -> Keyboard { Keyboard { row: 2, col: 4, novo: false, ..Keyboard::new(Typing::Chat) } }
    fn t() -> Toque { Toque::default() }

    #[test]
    fn as_paginas_tem_doze_colunas_e_so_letras_que_a_fonte_tem() {
        for p in PAGINAS { for l in p {
            assert_eq!(l.chars().count(), COLUNAS, "{l}");
            assert!(l.chars().all(|c| (0x20..0x7f).contains(&(c as u32)) || (0xa0..=0xff).contains(&(c as u32))), "{l}");
        } }
        // O que um endereço, uma pasta e uma senha pedem está em alguma página.
        let tudo: String = PAGINAS.concat().concat();
        for c in "https://a.b/c?d=1&e=2#f%20-_~\\@!$*()+[]{}|:;,\"'<>^`".chars() { assert!(tudo.contains(c), "falta {c:?}"); }
    }

    #[test]
    fn o_direcional_cai_na_tecla_de_baixo_e_nunca_sai() {
        let mut k = b();
        assert_eq!(tecla(&k), Tecla::Letra('g'));
        passo(&mut k, &Toque { down: 2, ..t() }, false);
        assert_eq!(tecla(&k), Tecla::Pagina(0), "debaixo do G está o ABC");
        passo(&mut k, &Toque { down: 3, ..t() }, false);
        assert_eq!((k.row, tecla(&k)), (5, Tecla::Mais));
        passo(&mut k, &Toque { right: 9, ..t() }, false);
        assert_eq!(tecla(&k), Tecla::Pronto);
        passo(&mut k, &Toque { up: 9, left: 30, ..t() }, false);
        assert_eq!(tecla(&k), Tecla::Letra('1'));
        // Qualquer sequência fica dentro da grade.
        let mut n = 7u32;
        for _ in 0..4000 {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let v = (n >> 16) % 8;
            passo(&mut k, &Toque { up: (v == 0) as u32, down: (v == 1) as u32, left: (v == 2) as u32, right: (v == 3) as u32, r3: v == 4, menu: v == 5, lt: v == 6, a: v == 7, ..t() }, false);
            assert!(k.row < 6 && k.col < quantas(k.row) && k.pagina < 3);
            let _ = tecla(&k);
        }
    }

    #[test]
    fn a_maiuscula_vale_para_uma_letra_e_duas_vezes_trava() {
        let mut k = b();
        let mut um = |k: &mut Keyboard, q: Toque| passo(k, &q, false);
        um(&mut k, Toque { lt: true, ..t() });
        assert_eq!(um(&mut k, Toque { a: true, ..t() }), [Faz::Escreve('G')]);
        assert_eq!(um(&mut k, Toque { a: true, ..t() }), [Faz::Escreve('g')]);
        um(&mut k, Toque { lt: true, ..t() });
        um(&mut k, Toque { lt: true, ..t() });
        for _ in 0..3 { assert_eq!(um(&mut k, Toque { a: true, ..t() }), [Faz::Escreve('G')]); }
        um(&mut k, Toque { lt: true, ..t() });
        assert_eq!(um(&mut k, Toque { a: true, ..t() }), [Faz::Escreve('g')]);
        k.pagina = 2; (k.row, k.col, k.shift) = (2, 3, true);
        assert_eq!(tecla(&k), Tecla::Letra('Ç'));
    }

    #[test]
    fn os_botoes_fazem_o_que_o_canto_da_tecla_diz() {
        let mut k = b();
        let so = |q: Toque| passo(&mut b(), &q, false);
        assert_eq!(so(Toque { y: true, ..t() }), [Faz::Escreve(' ')]);
        assert_eq!(so(Toque { x: true, ..t() }), [Faz::Apaga]);
        assert_eq!(so(Toque { lb: true, ..t() }), [Faz::Anda(-1)]);
        assert_eq!(so(Toque { rb: true, ..t() }), [Faz::Anda(1)]);
        assert_eq!(so(Toque { rt: true, ..t() }), [Faz::Pronto]);
        assert_eq!(so(Toque { b: true, ..t() }), [Faz::Cancela]);
        for p in [1, 2, 0] { passo(&mut k, &Toque { r3: true, ..t() }, false); assert_eq!(k.pagina, p); }
        // Os três pontos abrem o menu; o B fecha só ele.
        passo(&mut k, &Toque { menu: true, ..t() }, false);
        assert_eq!(k.menu, Some(0));
        assert!(passo(&mut k, &Toque { b: true, ..t() }, false).is_empty() && k.menu.is_none());
        passo(&mut k, &Toque { menu: true, ..t() }, false);
        passo(&mut k, &Toque { down: 9, ..t() }, false);
        assert_eq!(passo(&mut k, &Toque { a: true, ..t() }, false), [Faz::Limpar]);
        assert!(menu(true).all(|m| m.1 != Faz::Copiar), "a senha não é copiada");
    }

    #[test]
    fn copiar_e_colar_pelo_menu() {
        let (mut k, mut s, mut d) = (b(), "senha certa".to_string(), 0);
        let mut aperta = |k: &mut Keyboard, t: Toque| for f in passo(k, &t, false) { aplicar(&mut s, &mut d, f); };
        aperta(&mut k, Toque { menu: true, ..t() });
        aperta(&mut k, Toque { down: 1, ..t() });
        aperta(&mut k, Toque { a: true, ..t() });
        aperta(&mut k, Toque { menu: true, ..t() });
        aperta(&mut k, Toque { a: true, ..t() });
        assert_eq!(s, "senha certasenha certa");
        // O campo escondido não se copia.
        assert!(menu(true).all(|m| m.1 != Faz::Copiar));
    }

    #[test]
    fn o_cursor_escreve_e_apaga_no_meio_sem_quebrar_acento() {
        let (mut s, mut d) = ("ação".to_string(), 0);
        aplicar(&mut s, &mut d, Faz::Anda(-1));
        aplicar(&mut s, &mut d, Faz::Apaga);
        assert_eq!((s.as_str(), d), ("aço", 1));
        aplicar(&mut s, &mut d, Faz::Escreve('ã'));
        assert_eq!(s, "ação");
        aplicar(&mut s, &mut d, Faz::Comeco);
        aplicar(&mut s, &mut d, Faz::Apaga);
        aplicar(&mut s, &mut d, Faz::Escreve('r'));
        assert_eq!((s.as_str(), d), ("ração", 4));
        aplicar(&mut s, &mut d, Faz::Anda(99));
        assert_eq!(d, 0);
        aplicar(&mut s, &mut d, Faz::Limpar);
        aplicar(&mut s, &mut d, Faz::Apaga);
        assert!(s.is_empty());
        // O texto encolheu por fora (o limite da mensagem): o cursor não cai fora dele.
        d = 50;
        s.push_str("oi");
        aplicar(&mut s, &mut d, Faz::Escreve('!'));
        assert_eq!(s, "!oi");
    }
}
