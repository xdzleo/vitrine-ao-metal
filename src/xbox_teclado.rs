//! O teclado da tela do Xbox Series, medido na página "Enter code" do console: a página com o
//! título, o campo e o botão, e o teclado preto no pé com as teclas dos lados.
//!
//! Os botões são os do console: LT troca as letras pelos símbolos, LB e RB andam no texto, o
//! analógico esquerdo apertado é o shift, X apaga, Y é o espaço e o Menu confirma. As teclas
//! dos lados fazem o mesmo, com o foco ou com o mouse.

use super::*;
use crate::{
    layout::{teclado_dica, teclado_escondido, teclado_titulo, typing_text, Keyboard, Typing},
    ps5ish::S50,
    Pending,
};

const TECLA: Color = argb(0xff1f1f1f);
const TECLA_LADO: Color = argb(0xff303030);
const TECLA_FOCO: Color = argb(0xff373737);
const BOTAO_T: Color = argb(0xffa6a6a6);
const PAGINA_T: Color = argb(0xff252726);

// O que o Segoe Fluent Icons tem dos botões do controle, em traço, e as setas das teclas.
const BT_X: char = '\u{f096}';
const BT_Y: char = '\u{f095}';
const BT_L3: char = '\u{f108}';
const BT_LT: char = '\u{f10a}';
const BT_LB: char = '\u{f10c}';
const BT_RB: char = '\u{f10d}';
const BT_MENU: char = '\u{ede3}';
const APAGAR: char = '\u{e750}';
const SETA_ESQ: char = '\u{e76b}';
const SETA_DIR: char = '\u{e76c}';
const SETA_CIMA: char = '\u{e74a}';
const SETA_ENTRA: char = '\u{e72a}';
/// Na conversa, a tecla que manda é a do Enter.
const VOLTA: char = '\u{e751}';
/// Os sinais daqui que o atlas precisa ter.
pub const DO_TECLADO: [char; 13] = [BT_X, BT_Y, BT_L3, BT_LT, BT_LB, BT_RB, BT_MENU, APAGAR, SETA_ESQ, SETA_DIR, SETA_CIMA, SETA_ENTRA, VOLTA];

const LETRAS_T: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl\"", "zxcvbnm;:!"];
/// Num endereço ou numa pasta, os sinais deles no lugar dos de texto.
const ENDERECO: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm./:"];
const SIMBOLOS: [&str; 4] = ["1234567890", "!@#$%&*()-", "_+=/\\|?.,'", "[]{}<>^~:;"];
const ACENTOS: [&str; 4] = ["1234567890", "áéíóúâêôãõ", "çàüñèìòùäö", "`´¨ªº°§\"!?"];

/// A linha da barra de espaço.
const ESPACO: usize = 4;

fn teclas(b: &Keyboard) -> [&'static str; 4] {
    match (b.camada % 3, b.target) {
        (1, _) => SIMBOLOS,
        (2, _) => ACENTOS,
        (_, Typing::SourceUrl | Typing::DownloadFolder | Typing::RecompCaminho) => ENDERECO,
        _ => LETRAS_T,
    }
}

fn letra_de(b: &Keyboard, linha: usize, col: usize) -> char {
    let c = teclas(b)[linha.min(3)].chars().nth(col).unwrap_or(' ');
    if b.shift { c.to_uppercase().next().unwrap_or(c) } else { c }
}

/// A tecla do lado em que a linha cai: a de cima, a do meio e a de baixo (as duas últimas
/// ocupam duas linhas).
fn do_lado(linha: usize) -> usize { [0, 1, 1, 2, 2][linha.min(ESPACO)] }

/// O que o aperto faz no texto.
#[derive(Default, Debug, PartialEq)]
pub struct Toque {
    pub letra: Option<char>,
    pub apaga: bool,
    pub confirma: bool,
    /// Para onde o cursor vai no texto: -1 uma letra para trás.
    pub anda: i32,
}

/// Uma leva de apertos. `aceita` é o A (e não o Enter que confirma).
pub fn tecla(b: &mut Keyboard, p: &Pending, aceita: bool) -> Toque {
    for _ in 0..p.up { b.row = if b.lado == 0 { b.row.min(ESPACO).saturating_sub(1) } else { [0, 0, 1][do_lado(b.row)] }; }
    for _ in 0..p.down { b.row = if b.lado == 0 { (b.row + 1).min(ESPACO) } else { [1, 3, 3][do_lado(b.row)] }; }
    for _ in 0..p.left {
        if b.lado > 0 { (b.lado, b.col) = (0, 9); }
        else if b.lado == 0 && (b.col == 0 || b.row == ESPACO) { b.lado = -1; }
        else if b.lado == 0 { b.col -= 1; }
    }
    for _ in 0..p.right {
        if b.lado < 0 { (b.lado, b.col) = (0, 0); }
        else if b.lado == 0 && (b.col >= 9 || b.row == ESPACO) { b.lado = 1; }
        else if b.lado == 0 { b.col += 1; }
    }
    let mut t = Toque { apaga: p.favorite || p.backspace > 0, confirma: p.settings || std::mem::take(&mut b.confirma), ..Default::default() };
    let (mut troca, mut shift) = (p.filter_prev, p.l3);
    t.anda = p.tab_next as i32 - p.tab_prev as i32;
    if p.toggle_search { t.letra = Some(' '); }
    if aceita {
        match (b.lado, do_lado(b.row)) {
            (0, _) if b.row >= ESPACO => t.letra = Some(' '),
            (0, _) => t.letra = Some(letra_de(b, b.row, b.col.min(9))),
            (-1, 0) => troca = true,
            (-1, 1) => t.anda = -1,
            (-1, _) => shift = true,
            (_, 0) => t.apaga = true,
            (_, 1) => t.anda = 1,
            _ => t.confirma = true,
        }
        // O shift vale para uma letra; com dois apertos ele trava.
        if b.lado == 0 && b.row < ESPACO && b.shift && !b.trava { b.shift = false; }
    }
    if troca { b.camada = (b.camada + 1) % 3; }
    if shift { (b.shift, b.trava) = match (b.shift, b.trava) { (false, _) => (true, false), (true, false) => (true, true), _ => (false, false) }; }
    t
}

/// O que a página pede, embaixo do título.
fn pedido(ui: &UiState, alvo: Typing) -> &'static str {
    match alvo {
        Typing::Search => "Digite o nome do jogo",
        Typing::AjustesBusca => "Digite o nome da configuração",
        Typing::SourceUrl => "Digite o endereço da fonte",
        Typing::DownloadFolder => "Digite a pasta em que os jogos ficam",
        Typing::DebridToken => "Digite a chave da sua conta",
        Typing::NexusChave => "Digite a chave da sua conta, da aba API do site",
        Typing::BuscarAmigo => "Digite o gamertag da pessoa",
        Typing::RecompCaminho => "Digite o caminho do arquivo ou da pasta",
        Typing::RecompBusca => "Digite o nome do port ou do jogo",
        Typing::ModsBusca => "Digite o nome do mod",
        Typing::FichaSteam => "É o que a página do jogo vai mostrar na Steam",
        Typing::BridgeText => "O texto vai para o aplicativo aberto",
        Typing::SystemText if ui.system.ra_step == 1 => "Digite o nome da sua conta",
        _ => "Digite e confirme com o Menu",
    }
}

/// O pedaço do texto que cabe em `larg` com o cursor à vista, e onde o cursor cai nele.
fn janela(mede: impl Fn(&str) -> f32, texto: &str, cursor: usize, larg: f32) -> (String, f32) {
    let (antes, depois) = texto.split_at(cursor);
    let mut ini = 0;
    // O começo sai até o cursor caber, com um respiro para a letra seguinte.
    let mut larg_antes = mede(antes);
    if larg_antes > larg {
        for (i, c) in antes.char_indices() {
            if larg_antes + mede("…") <= larg { break; }
            larg_antes -= mede(c.encode_utf8(&mut [0; 4]));
            ini = i + c.len_utf8();
        }
        larg_antes = mede("…") + mede(&antes[ini..]);
    }
    let mut mostra = if ini > 0 { format!("…{}", &antes[ini..]) } else { antes.to_string() };
    let mut w = larg_antes;
    for c in depois.chars() {
        w += mede(c.encode_utf8(&mut [0; 4]));
        if w > larg { break; }
        mostra.push(c);
    }
    (mostra, larg_antes)
}

/// O byte em que o cursor está: `fim` letras antes do fim.
pub fn onde_esta(texto: &str, fim: usize) -> usize {
    if fim == 0 { return texto.len(); }
    texto.char_indices().rev().nth(fim - 1).map_or(0, |(i, _)| i)
}

pub fn teclado(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, b: &Keyboard, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        let no_chat = b.target == Typing::Chat;
        // No guia a conversa continua acesa: o teclado abre do lado dela, e o texto vai na caixa.
        let do_guia = no_chat && na_pilha(ui);
        if !do_guia { t.list.rect(0.0, 0.0, w, h, alpha(PRETO, if no_chat { 0.45 } else { 0.86 }), 0.0); }
        crate::layout::alvos_cobrir();
        let real = typing_text(ui, b.target);
        let oculto = teclado_escondido(ui, b.target).then(|| "•".repeat(real.chars().count()));
        let texto = oculto.as_deref().unwrap_or(real);
        let cursor = onde_esta(texto, b.fim);
        if !no_chat { pagina_do_campo(t, b, texto, cursor); }
        // Onde não cabe do lado, ele sobe para não tampar a caixa.
        let onde = if !do_guia { ((t.r.w - 1920.0) * 0.5, 0.0) } else if t.r.w >= 1786.0 { (302.0, -48.0) } else { (t.r.w - 1484.0, -170.0) };
        if !b.fisico { as_teclas(t, b, (no_chat && !do_guia).then_some((texto, cursor)), onde); }
    });
}

/// Um texto com o cursor, ou o que se espera dele em cinza.
pub(super) fn escrito(t: &mut Tela, texto: &str, cursor: usize, vazio: &str, x: f32, cy: f32, larg: f32) {
    let (mostra, cx) = janela(|l| t.mede(R26, l), texto, cursor, larg);
    if texto.is_empty() { t.fala_ate(R26, x, cy, vazio, larg, argb(0xff97999b)); } else { t.fala(R26, x, cy, &mostra, BRANCO); }
    t.ret(x + cx, cy - 16.0, 2.0, 32.0, 0.0, BRANCO);
}

fn pagina_do_campo(t: &mut Tela, b: &Keyboard, texto: &str, cursor: usize) {
    let (ui, s) = (t.ui, t.r.s);
    t.ret(60.0, 60.0, t.r.w - 120.0, 960.0, 0.0, PAGINA_T);
    t.menor(S50, 1.0, 160.0, 198.0, teclado_titulo(ui, b.target), t.r.w - 760.0, BRANCO);
    t.fala(S26, 160.0, 292.0, pedido(ui, b.target), BRANCO);
    let nome = ui.gamertag.as_deref().unwrap_or("");
    let lw = t.mede(R26, nome).min(320.0);
    t.fala_ate(R26, t.r.w - 233.0 - lw, 201.0, nome, 320.0, BRANCO);
    t.avatar(t.r.w - 216.0, 172.0, 56.0);

    t.ret(152.0, 396.0, 816.0, 80.0, 8.0, PRETO);
    t.ret(160.0, 404.0, 800.0, 64.0, 4.0, argb(0xff373b3c));
    t.borda(160.0, 404.0, 800.0, 64.0, 8.0, 4.0);
    escrito(t, texto, cursor, teclado_dica(ui, b.target), 185.0, 437.0, 750.0);

    let tem = !texto.is_empty();
    t.ret(160.0, 524.0, 284.0, 64.0, 4.0, if tem { argb(0xff3a3d3c) } else { argb(0xff292c2b) });
    let lw = t.mede(R26, "CONFIRMAR");
    t.fala(R26, 160.0 + (284.0 - lw) * 0.5, 557.0, "CONFIRMAR", if tem { BRANCO } else { argb(0xff5c6362) });
    t.list.alvo_agir(160.0 * s, 524.0 * s, 284.0 * s, 64.0 * s, |ui, _| if let Some(b) = ui.keyboard.as_mut() { b.confirma = true; }, 0);
    if b.fisico { t.fala(R20, 160.0, 640.0, "Enter confirma · Esc cancela · um botão do controle abre o teclado na tela", APAGADO); }
}

fn as_teclas(t: &mut Tela, b: &Keyboard, conversa: Option<(&str, usize)>, onde: (f32, f32)) {
    let (ui, s) = (t.ui, t.r.s);
    let (dx, dy) = onde;
    for k in 1..9 {
        let f = k as f32;
        t.list.bordered((dx + 455.0 - f) * s, (dy + 676.0 - f) * s, (1010.0 + 2.0 * f) * s, (348.0 + 2.0 * f) * s, alpha(PRETO, 0.0), alpha(PRETO, 0.38 * (1.0 - f / 9.0)), s, (12.0 + f) * s);
    }
    t.ret(dx + 455.0, dy + 676.0, 1010.0, 348.0, 12.0, PRETO);
    // Na conversa não há página: o que se escreve vai na faixa de cima do próprio teclado.
    if let Some((texto, cursor)) = conversa {
        let vazio = ui.social.respondendo.as_ref().map_or_else(|| "Escreva uma mensagem".to_string(), |(_, autor, _)| format!("Responder a {autor}"));
        escrito(t, texto, cursor, &vazio, dx + 480.0, dy + 706.0, 950.0);
    }

    let mut foco = None;
    // Para o mouse: a tecla recebe o foco e o clique é o A nela.
    let mut chapa = |t: &mut Tela, x: f32, y: f32, w: f32, h: f32, cor: Color, linha: usize, col: usize, lado: i8| {
        let aqui = b.lado == lado && match lado { 0 if linha == ESPACO => b.row == ESPACO, 0 => (b.row, b.col) == (linha, col), _ => do_lado(b.row) == do_lado(linha) };
        t.ret(x, y, w, h, 2.0, if aqui { TECLA_FOCO } else { cor });
        if aqui { foco = Some((x, y, w, h)); }
        t.list.alvo_foco((x - 2.0) * s, (y - 2.0) * s, (w + 4.0) * s, (h + 4.0) * s, aqui, |ui, i| if let Some(b) = ui.keyboard.as_mut() {
            (b.row, b.col, b.lado) = (i / 1000, i / 10 % 100, (i % 10) as i8 - 1);
        }, linha * 1000 + col * 10 + (lado + 1) as usize);
    };
    for linha in 0..4 {
        for col in 0..10 { chapa(t, dx + 592.0 + 74.0 * col as f32, dy + 736.0 + 56.0 * linha as f32, 70.0, 52.0, TECLA, linha, col, 0); }
    }
    chapa(t, dx + 591.0, dy + 958.0, 738.0, 53.0, TECLA_LADO, ESPACO, b.col, 0);
    for (linha, y, h) in [(0, 735.0, 54.0), (1, 791.0, 110.0), (3, 903.0, 108.0)] {
        chapa(t, dx + 468.0, dy + y, 121.0, h, TECLA_LADO, linha, 0, -1);
        chapa(t, dx + 1331.0, dy + y, 120.0, h, TECLA_LADO, linha, 9, 1);
    }

    for linha in 0..4 {
        for col in 0..10 {
            let c = letra_de(b, linha, col);
            let mut cru = [0; 4];
            let l: &str = c.encode_utf8(&mut cru);
            let w = t.mede(R26, l);
            t.fala(R26, dx + 627.0 + 74.0 * col as f32 - w * 0.5, dy + 764.0 + 56.0 * linha as f32, l, BRANCO);
        }
    }
    let troca = ["#+=", "áéç", "abc"][b.camada as usize % 3];
    let w = t.mede(R20, troca);
    t.fala(R20, dx + 511.0 - w * 0.5, dy + 764.0, troca, BRANCO);
    t.fino(BT_LT, dx + 553.0, dy + 764.0, 26.0, BOTAO_T);
    t.fino(SETA_ESQ, dx + 527.5, dy + 824.0, 46.0, BRANCO);
    t.fino(BT_LB, dx + 529.0, dy + 866.0, 26.0, BOTAO_T);
    // O shift aceso, e com o traço embaixo quando travado.
    t.fino(SETA_CIMA, dx + 529.5, dy + 935.0, 32.0, if b.shift { argb(0xff6ccb5f) } else { BRANCO });
    if b.trava { t.ret(dx + 515.0, dy + 956.0, 29.0, 2.0, 0.0, argb(0xff6ccb5f)); }
    t.fino(BT_L3, dx + 528.0, dy + 980.0, 26.0, BOTAO_T);
    // A ponta que diz "aperte", que o desenho do Windows não traz.
    for k in 0..3 { t.ret(dx + 525.0 + k as f32, dy + 970.0 + k as f32, 6.0 - 2.0 * k as f32, 1.0, 0.0, BOTAO_T); }
    t.fino(APAGAR, dx + 1372.5, dy + 763.0, 27.0, BRANCO);
    t.fino(BT_X, dx + 1410.0, dy + 764.5, 26.0, argb(0xff0991c7));
    t.fino(SETA_DIR, dx + 1392.0, dy + 824.0, 46.0, BRANCO);
    t.fino(BT_RB, dx + 1391.0, dy + 866.0, 26.0, BOTAO_T);
    t.fino(if b.target == Typing::Chat { VOLTA } else { SETA_ENTRA }, dx + 1391.5, dy + 935.0, 33.0, BRANCO);
    t.fino(BT_MENU, dx + 1391.0, dy + 975.0, 26.0, BOTAO_T);
    for (x, y, w, h) in [(929.0, 993.0, 2.0, 6.0), (954.0, 993.0, 2.0, 6.0), (929.0, 997.0, 27.0, 2.0)] { t.ret(dx + x, dy + y, w, h, 0.0, BRANCO); }
    t.fino(BT_Y, dx + 981.0, dy + 987.0, 26.0, argb(0xfff7a121));

    // O anel por cima das vizinhas, com o vão preto entre ele e a tecla.
    if let Some((x, y, w, h)) = foco {
        t.list.bordered((x - 5.0) * s, (y - 5.0) * s, (w + 10.0) * s, (h + 10.0) * s, alpha(PRETO, 0.0), PRETO, 5.0 * s, 5.0 * s);
        t.list.bordered((x - 8.0) * s, (y - 8.0) * s, (w + 16.0) * s, (h + 16.0) * s, alpha(PRETO, 0.0), FOCO, 4.0 * s, 8.0 * s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Pending { Pending::default() }

    #[test]
    fn todo_sinal_se_alcanca_e_esta_no_atlas() {
        let atlas = crate::text::charset();
        for alvo in [Typing::Search, Typing::SourceUrl] {
            let mut b = Keyboard::new(alvo);
            let mut tem = std::collections::HashSet::from([' ']);
            for camada in 0..3 {
                for shift in [false, true] {
                    (b.camada, b.shift) = (camada, shift);
                    for l in teclas(&b) { assert_eq!(l.chars().count(), 10, "{l}"); }
                    for i in 0..40 {
                        let c = letra_de(&b, i / 10, i % 10);
                        assert!(atlas.contains(&c), "{c} fora do atlas");
                        tem.insert(c);
                    }
                }
            }
            for c in ' '..='~' { assert!(tem.contains(&c), "{c:?} não se digita"); }
            for c in "çãõáéíóúâêôàÇÃÕÁÉÍÓÚÂÊÔÀ".chars() { assert!(tem.contains(&c), "{c:?} não se digita"); }
        }
    }

    #[test]
    fn os_botoes_fazem_o_que_as_teclas_dos_lados_fazem() {
        let mut b = Keyboard::new(Typing::Search);
        assert_eq!(tecla(&mut b, &p(), true).letra, Some('q'));
        // Da primeira letra para a esquerda: a seta, o shift embaixo e os símbolos em cima.
        tecla(&mut b, &Pending { left: 1, ..p() }, false);
        assert_eq!(tecla(&mut b, &p(), true).anda, -1);
        tecla(&mut b, &Pending { down: 1, ..p() }, true);
        assert!(b.shift && !b.trava);
        tecla(&mut b, &Pending { up: 2, ..p() }, true);
        assert_eq!((b.row, b.camada), (0, 1));
        assert_eq!(tecla(&mut b, &Pending { right: 1, ..p() }, true).letra, Some('1'));
        assert!(!b.shift, "o shift vale uma letra");
        // Do outro lado: apagar, a seta e confirmar.
        tecla(&mut b, &Pending { right: 20, ..p() }, false);
        assert!(tecla(&mut b, &p(), true).apaga);
        assert_eq!(tecla(&mut b, &Pending { down: 1, ..p() }, true).anda, 1);
        assert!(tecla(&mut b, &Pending { down: 1, ..p() }, true).confirma);
        // A barra de espaço, e os botões do controle.
        tecla(&mut b, &Pending { left: 1, ..p() }, false);
        tecla(&mut b, &Pending { down: 1, ..p() }, false);
        assert_eq!(tecla(&mut b, &p(), true).letra, Some(' '));
        assert_eq!(tecla(&mut b, &Pending { toggle_search: true, ..p() }, false).letra, Some(' '));
        assert!(tecla(&mut b, &Pending { settings: true, ..p() }, false).confirma);
        tecla(&mut b, &Pending { l3: true, ..p() }, false);
        tecla(&mut b, &Pending { l3: true, ..p() }, false);
        assert!(b.shift && b.trava);
        tecla(&mut b, &Pending { l3: true, ..p() }, false);
        assert!(!b.shift && !b.trava);
    }

    #[test]
    fn a_janela_segue_o_cursor() {
        let mede = |t: &str| t.chars().count() as f32;
        assert_eq!(janela(mede, "abc", 3, 10.0), ("abc".into(), 3.0));
        assert_eq!(janela(mede, "abcdefghijkl", 12, 5.0), ("…ijkl".into(), 5.0));
        assert_eq!(janela(mede, "abcdefghijkl", 0, 5.0), ("abcde".into(), 0.0));
        assert_eq!((onde_esta("ação", 0), onde_esta("ação", 2), onde_esta("ação", 9)), (6, 3, 0));
    }

    #[test]
    fn os_titulos_estao_no_atlas() {
        let mut ui = UiState::default();
        for alvo in [Typing::SystemText, Typing::BridgeText, Typing::Search, Typing::AjustesBusca, Typing::SourceUrl, Typing::DownloadFolder, Typing::DebridToken,
            Typing::BuscarAmigo, Typing::RecompCaminho, Typing::RecompBusca, Typing::ModsBusca, Typing::NexusChave] {
            for passo in 0..3 {
                ui.system.ra_step = passo;
                for c in teclado_titulo(&ui, alvo).chars() { assert!(DO_TITULO.contains(c), "{c} fora do atlas"); }
            }
        }
    }
}
