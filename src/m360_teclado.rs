//! O teclado na tela do tema Xbox 360 Metro.
//!
//! DESENHO NOSSO: não achei captura do teclado da dash de 2012. São as teclas de sempre
//! (`layout::KEYS`), na linguagem do painel de lista medido em `m360_painel.rs`: a folha clara, a
//! letra Segoe da dash, o foco verde chapado com o brilho no canto e as dicas embaixo.

use crate::{
    controller_glyphs::Button,
    layout::{self, Fonts, Keyboard, QuadList, Typing, UiState},
    pano360::{Fam::*, Letra, Pano},
    ps5ish::{argb, BRANCO},
    text::Atlas,
    theme::Color,
    x360::{brilho, dicas, verde, VERDE},
};

const PX: f32 = 200.0;
const PW: f32 = 880.0;
/// A folha com as teclas, e só com o campo (quem digita no teclado de verdade).
const PH: f32 = 384.0;
const PH_FISICO: f32 = 148.0;
const X: f32 = 242.0;
const W: f32 = 796.0;
const CAMPO_Y: f32 = 48.0;
const CAMPO_H: f32 = 46.0;
const TECLAS_Y: f32 = 112.0;
const PASSO_X: f32 = 80.0;
const PASSO_Y: f32 = 50.0;
const VAO: f32 = 4.0;

const TITULO: Letra = (Dash, 24.4);
const TEXTO: Letra = (Dash, 24.4);
const MENOR: Letra = (Dash, 18.4);
const TINTA: Color = argb(0xff1d2222);
const CINZA: Color = argb(0xff6c7071);
const APAGADA: Color = argb(0xff9aa0a1);
const FIO: Color = argb(0xffbcc3c3);

/// No chat a conversa continua à vista: a folha desce até as dicas.
fn topo(alvo: Typing, fisico: bool) -> f32 {
    if alvo == Typing::Chat { 640.0 - PH - 8.0 } else if fisico { 250.0 } else { 150.0 }
}

pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, board: &Keyboard, texto: &str, w: f32, h: f32) {
    let no_chat = board.target == Typing::Chat;
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        p.tudo(argb(if no_chat { 0x66000000 } else { 0xdc000000 }));
        layout::alvos_cobrir();
        let y = topo(board.target, board.fisico);
        let alto = if board.fisico { PH_FISICO } else { PH };
        p.desce(PX, y, PW, alto, argb(0xfffeffff), argb(0xffdce2e4));

        // Respondendo: o título diz a quem e o começo da mensagem citada.
        let resposta = ui.social.respondendo.as_ref().filter(|_| no_chat).map(|(_, autor, citado)| format!("Respondendo a {autor}: {}", citado.lines().next().unwrap_or("")));
        let titulo = p.corta_dash(TITULO, resposta.as_deref().unwrap_or(layout::teclado_titulo(ui, board.target)), W);
        p.dash(TITULO, X, y + 34.0, &titulo, CINZA);
        campo(p, ui, board, texto, y + CAMPO_Y);

        if board.fisico {
            p.dash(MENOR, X, y + PH_FISICO - 22.0, "Enter confirma · Esc cancela · um botão do controle abre o teclado na tela", CINZA);
            return;
        }
        teclas(p, board, y + TECLAS_Y);
        dicas(p, &[(Button::Accept, "Digitar"), (Button::Alternate, "Apagar"), (Button::Search, "Maiúsculas"), (Button::LeftShoulder, "Espaço"), (Button::RightShoulder, if board.symbols { "Letras" } else { "Símbolos" }), (Button::Menu, "Confirmar"), (Button::Back, "Cancelar")]);
    });
}

/// O código do login do Xbox, na mesma folha clara do teclado.
pub fn codigo_do_login(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    const Y: f32 = 205.0;
    const ALTO: f32 = 270.0;
    const CODIGO: Letra = (DashForte, 49.0);
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        p.tudo(argb(0xdc000000));
        p.desce(PX, Y, PW, ALTO, argb(0xfffeffff), argb(0xffdce2e4));
        p.dash(TITULO, X, Y + 46.0, "Entrar na conta do Xbox", CINZA);
        let link = ui.xbox_link.trim_start_matches("https://").trim_start_matches("www.");
        let frase = p.corta_dash(TEXTO, &format!("No celular ou no PC, acesse {link} e digite:"), W);
        p.dash(TEXTO, X, Y + 90.0, &frase, TINTA);
        let largo = p.mede_dash(CODIGO, &ui.xbox_codigo) + 56.0;
        p.ret(X, Y + 118.0, largo, 84.0, 0.0, VERDE);
        p.dash(CODIGO, X + 28.0, Y + 177.0, &ui.xbox_codigo, BRANCO);
        p.dash(MENOR, X, Y + 240.0, "Uma vez só: depois o Tungsten entra sozinho.", CINZA);
    });
}

/// O que já foi escrito: o fim do texto é o que importa, com o cursor logo depois.
fn campo(p: &mut Pano, ui: &UiState, board: &Keyboard, texto: &str, y: f32) {
    p.borda(X, y, W, CAMPO_H, 0.0, BRANCO, FIO, 2.0);
    let base = y + 32.0;
    let mut x = X + 14.0;
    if texto.is_empty() {
        let dica = p.corta_dash(TEXTO, layout::teclado_dica(ui, board.target), W - 40.0);
        p.dash(TEXTO, x, base, &dica, APAGADA);
    } else {
        let visto = if layout::teclado_escondido(ui, board.target) { "•".repeat(texto.chars().count()) } else { texto.to_string() };
        x += p.dash(TEXTO, x, base, &do_fim(&visto, W - 44.0, |t| p.mede_dash(TEXTO, t)), TINTA) + 1.0;
    }
    p.ret(x, y + 8.0, 2.0, CAMPO_H - 16.0, 0.0, TINTA);
}

/// O fim do texto que cabe em `max`, com "…" no começo quando não cabe inteiro.
fn do_fim(t: &str, max: f32, mede: impl Fn(&str) -> f32) -> String {
    if mede(t) <= max { return t.to_string(); }
    let v: Vec<char> = t.chars().collect();
    let (mut a, mut b) = (0, v.len());
    while a < b {
        let m = (a + b) / 2;
        if mede(&format!("…{}", v[m..].iter().collect::<String>())) <= max { b = m } else { a = m + 1 }
    }
    format!("…{}", v[a..].iter().collect::<String>())
}

fn teclas(p: &mut Pano, board: &Keyboard, y0: f32) {
    let aperta = crate::motion::bump(p.ui().motion.press.linear(0.0, crate::motion::PRESS));
    for (l, fileira) in board.rows().iter().enumerate() {
        for (c, letra) in fileira.chars().enumerate() {
            let (x, y) = (X + c as f32 * PASSO_X, y0 + l as f32 * PASSO_Y);
            let (w, h) = (PASSO_X - VAO, PASSO_Y - VAO);
            let foco = board.row == l && board.col == c;
            if foco {
                (p.px, p.py, p.e) = (x + w * 0.5, y + h * 0.5, 1.0 - 0.06 * aperta);
                verde(p, x, y, w, h);
                brilho(p, x, y, w, h, 1.0);
            } else {
                p.ret(x, y, w, h, 0.0, argb(0xfff9fbfb));
            }
            let t = if board.shift { letra.to_uppercase().to_string() } else { letra.to_string() };
            let meio = p.mede_dash(TEXTO, &t) * 0.5;
            p.dash(TEXTO, x + w * 0.5 - meio, y + 31.0, &t, if foco { BRANCO } else { TINTA });
            p.e = 1.0;
            // Para o mouse: a tecla recebe o foco e o clique a digita (linha * 100 + coluna).
            p.alvo_foco(x - VAO * 0.5, y - VAO * 0.5, PASSO_X, PASSO_Y, foco, |ui, i| if let Some(b) = ui.keyboard.as_mut() { (b.row, b.col) = (i / 100, i % 100); }, l * 100 + c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_teclas_cabem_na_folha() {
        for fileira in layout::KEYS.iter().chain(&layout::SYMBOL_KEYS) {
            assert!(X + fileira.chars().count() as f32 * PASSO_X - VAO <= X + W + 0.1);
        }
        assert!(X >= PX && X + W <= PX + PW);
        assert!(CAMPO_Y + CAMPO_H < TECLAS_Y && TECLAS_Y + layout::KEYS.len() as f32 * PASSO_Y <= PH);
        for fisico in [false, true] {
            for alvo in [Typing::Chat, Typing::Search] { assert!(topo(alvo, fisico) + PH < 640.0); }
        }
    }

    #[test]
    fn o_campo_mostra_o_fim_do_que_se_escreveu() {
        let mede = |t: &str| t.chars().count() as f32;
        assert_eq!(do_fim("abc", 5.0, mede), "abc");
        assert_eq!(do_fim("abcdefgh", 5.0, mede), "…efgh");
        assert_eq!(do_fim("áéíóúâê", 4.0, mede), "…úâê");
    }
}
