//! A TELA DO JOGO QUE ESTÁ ABRINDO. Do clique em Jogar até a janela do jogo aparecer passam de um
//! a noventa segundos, e a Home parada nesse tempo parecia um clique perdido. Como no Xbox e no
//! PlayStation, a arte do jogo toma a tela inteira no quadro seguinte ao clique, com o logotipo
//! dele, e fica até o jogo cobri-la.
//!
//! NADA ESPERA POR ELA. O jogo é aberto na mesma hora; a tela só cobre o que já estava ali. Entra
//! com o que já está na placa (a arte larga de quem estava em foco, ou a capa) e a arte grande
//! acende por cima quando chega. Coberta pelo jogo, ela não desenha mais nada.
//!
//! CONTINUA ATRÁS DO JOGO. A janela dele nasce antes da imagem, às vezes por segundos, e o que se vê
//! através dela é o que está atrás: com a Home já ali, parecia que o Tungsten tinha voltado ao menu
//! (visto no teste). Ela é o último quadro da janela coberta, e não custa nada: montar a Home ali,
//! com o jogo rodando, custava segundos de um núcleo. Se o jogo cair, ela esmaece para a Home.
//!
//! NÃO PRENDE A PESSOA: o B volta ao menu a qualquer momento, e o jogo continua abrindo. Um
//! launcher, um aviso ou o teclado que precisem dela passam na frente (ver `main`).
use crate::{layout::{Fonts, QuadList, UiState}, text::Atlas};
use std::time::{Duration, Instant};

const ENTRADA: f32 = 0.34;
const ASSENTA: f32 = 1.10;
const SAIDA: f32 = 0.26;
/// Depois disto a tela diz que dá para voltar; antes, a legenda só atrapalharia a arte.
const LEGENDA: f32 = 6.0;
/// Depois disto ela diz que a demora é do jogo.
const DEMORA: f32 = 15.0;
/// O jogo já abriu e a volta para a janela dele não terminou: a tela não fica para sempre.
const SOBRA: Duration = Duration::from_secs(3);
/// Descoberta depois disto (o jogo foi minimizado), ela já não é de quem está abrindo: dá lugar à Home.
const ATRAS: Duration = Duration::from_secs(20);

#[derive(Clone, Debug)]
pub struct Abrindo {
    pub nome: String,
    /// O número na Steam, de onde vêm a arte e o logotipo. 0: ainda não se sabe, ou não tem.
    pub appid: u32,
    /// A vaga da capa na placa, para o jogo sem arte larga. -1: nenhuma.
    pub capa: i32,
    pub desde: Instant,
    /// A pessoa voltou ao menu; o jogo segue abrindo.
    pub dispensada: bool,
    /// A sessão recebeu o pedido. Antes disso, o fim de outra sessão não é o desta.
    pub confirmada: bool,
    /// O pacote da loja do Xbox ainda está sendo preparado: se falhar, não há sessão para avisar.
    pub na_loja: bool,
    /// O launcher dele está aberto atrás desta tela (ver `sem_launcher`): o Y o mostra.
    pub launcher: bool,
    /// O jogo tem mais de um jeito de abrir, e a pessoa ainda não disse qual (ver `inicio_steam`).
    pub escolha: Option<Escolha>,
    /// Quando o jogo apareceu.
    pub abriu: Option<Instant>,
    /// Desde quando a janela do jogo está por cima.
    coberta: Option<Instant>,
    saindo: Option<Instant>,
}

/// A pergunta "como você quer jogar?", na tela do jogo.
#[derive(Clone, Debug)]
pub struct Escolha {
    pub jogo: crate::game_session::Game,
    pub opcoes: Vec<crate::inicio_steam::Opcao>,
    pub foco: usize,
    /// Guardar a resposta e não perguntar mais. Muda-se depois nos Ajustes do jogo.
    pub sempre: bool,
    /// De onde a chapa do foco sai, e desde quando.
    de: f32,
    andou: Instant,
    surgiu: Instant,
}
/// Quantas linhas cabem; o resto rola.
const A_VISTA: usize = 5;
const PASSO: f32 = 0.14;

impl Escolha {
    pub fn nova(jogo: crate::game_session::Game, opcoes: Vec<crate::inicio_steam::Opcao>) -> Self {
        Self { jogo, opcoes, foco: 0, sempre: true, de: 0.0, andou: Instant::now(), surgiu: Instant::now() }
    }
    fn chapa(&self) -> f32 { self.de + (self.foco as f32 - self.de) * assenta(self.andou.elapsed().as_secs_f32() / PASSO) }
    fn anda(&self) -> bool { self.andou.elapsed().as_secs_f32() < PASSO + 0.05 || self.surgiu.elapsed().as_secs_f32() < 0.5 }
    pub fn ir(&mut self, n: usize) {
        let n = n.min(self.opcoes.len().saturating_sub(1));
        if n != self.foco { self.de = self.chapa(); self.foco = n; self.andou = Instant::now(); }
    }
    fn primeira(&self) -> usize { (self.foco + 1).saturating_sub(A_VISTA) }
    /// A linha `i` na tela: x, y, largura e altura.
    fn linha(&self, i: f32, w: f32, h: f32) -> [f32; 4] {
        let s = (w / 1920.0).min(h / 1080.0);
        let n = self.opcoes.len().min(A_VISTA) as f32;
        let pe = h - 150.0 * s;
        [96.0 * s, pe - (n - (i - self.primeira() as f32)) * 84.0 * s, 860.0 * s, 74.0 * s]
    }
    /// A linha debaixo do ponteiro.
    pub fn em(&self, x: f32, y: f32, w: f32, h: f32) -> Option<usize> {
        (self.primeira()..self.opcoes.len().min(self.primeira() + A_VISTA)).find(|&i| {
            let r = self.linha(i as f32, w, h);
            x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
        })
    }
}

impl Abrindo {
    pub fn nova(nome: String, appid: u32, capa: i32) -> Self {
        Self { nome, appid, capa, desde: Instant::now(), dispensada: false, confirmada: false, na_loja: false, launcher: false, escolha: None, abriu: None, coberta: None, saindo: None }
    }
    /// Não abriu: a tela some de uma vez, mas esmaecendo, e a mensagem fica no menu de trás.
    pub fn sair(&mut self) { self.saindo.get_or_insert_with(Instant::now); }
    /// O jogo está na frente. Ela fica pronta atrás dele, inteira, mesmo que ainda estivesse entrando.
    pub fn cobrir(&mut self) { self.coberta.get_or_insert_with(Instant::now); }
    /// Não há mais o que mostrar. `a_vista`: a janela do Tungsten é a da frente.
    pub fn acabou(&self, voltando: bool, a_vista: bool) -> bool {
        if let Some(t) = self.saindo { return t.elapsed().as_secs_f32() >= SAIDA; }
        if self.escolha.is_some() { return false; }
        if let Some(t) = self.coberta { return a_vista && t.elapsed() >= ATRAS; }
        !voltando && self.abriu.is_some_and(|t| t.elapsed() > SOBRA)
    }
    /// De quanto em quanto tempo um quadro novo: cheio na entrada e na saída, e depois só o bastante
    /// para a espera andar. O jogo está carregando, e a placa é dele.
    pub fn ritmo(&self) -> Duration {
        Duration::from_millis(if self.saindo.is_some() || self.desde.elapsed().as_secs_f32() < ASSENTA + 0.3 || self.escolha.as_ref().is_some_and(Escolha::anda) { 16 } else { 66 })
    }
    /// Já escolheu: a arte fica como está e a espera começa a contar agora.
    pub fn escolheu(&mut self) -> Option<Escolha> {
        let e = self.escolha.take()?;
        self.desde = Instant::now().checked_sub(Duration::from_secs_f32(ASSENTA)).unwrap_or_else(Instant::now);
        Some(e)
    }
    fn opacidade(&self) -> f32 {
        let entra = if self.coberta.is_some() { 1.0 } else { suave(self.desde.elapsed().as_secs_f32() / ENTRADA) };
        entra * (1.0 - self.saindo.map_or(0.0, |t| suave(t.elapsed().as_secs_f32() / SAIDA)))
    }
}

fn suave(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Rápida no começo e longa no fim: a arte chega e assenta.
fn assenta(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4) }

/// `recado`: o que está sendo feito antes de abrir (o save vindo da nuvem). Vazio: só abrindo.
pub fn desenhar(a: &Abrindo, list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32, recado: &str) {
    let o = if ui.motion.reduced && a.saindo.is_none() { 1.0 } else { a.opacidade() };
    if o <= 0.001 { return; }
    let t = a.desde.elapsed().as_secs_f32();
    let s = (w / 1920.0).min(h / 1080.0);
    let fonts = &fonts.do_tema(ui.tema);
    list.cores_exatas(|list| {
        list.rect(0.0, 0.0, w, h, [0.004, 0.005, 0.008, o], 0.0);
        let grande = if a.appid != 0 && ui.arte_de == a.appid { ui.motion.arte_cheia.get(1.0) } else { 0.0 };
        let marca = list.mark();
        if ui.hero_slice >= 0 && grande < 0.999 { list.hero(0.0, 0.0, w, h, o, 0.66, 0.0, ui.hero_slice); }
        if grande > 0.001 { list.arte_cheia(0.0, 0.0, w, h, o * grande); }
        let com_arte = ui.hero_slice >= 0 || grande > 0.001;
        if !com_arte && a.capa >= 0 {
            // Sem arte larga: a capa enche a tela, ampliada e no escuro, e se repete inteira no meio.
            let fundo = list.mark();
            list.cover(0.0, (h - w * 1.5) * 0.36, w, w * 1.5, a.capa as u32, 0.0);
            list.shift_fade(fundo, 0.0, 0.0, 0.34 * o);
            let (ch, cw) = (620.0 * s, 620.0 * s * 2.0 / 3.0);
            let de = list.mark();
            list.cover((w - cw) * 0.5, (h - ch) * 0.44, cw, ch, a.capa as u32, 14.0 * s);
            list.shift_fade(de, 0.0, 0.0, o);
        }
        if !ui.motion.reduced { list.scale_from(marca, w * 0.5, h * 0.5, 1.0 + 0.07 * (1.0 - assenta(t / ASSENTA))); }

        // O pé escurece para o logotipo e a espera se lerem sobre qualquer arte.
        list.shade(0.0, h * 0.42, w, h * 0.58, [0.0, 0.0, 0.0, 0.82 * o], 0.0);
        // Com a pergunta, o logotipo sobe para cima dela.
        let topo = a.escolha.as_ref().map(|e| e.linha(e.primeira() as f32, w, h)[1] - atlas.font(fonts.sub).line_height - 30.0 * s);
        if topo.is_some() { list.ramp(0.0, 0.0, w * 0.66, h, [0.0, 0.0, 0.0, 0.72 * o], [0.0, 0.0, 0.0, 0.0], 0.0); }
        let (x, pe) = (96.0 * s, topo.map_or(h - 176.0 * s, |t| t - 34.0 * s));
        let depois = o * suave((t - 0.12) / 0.40);
        let com_logo = a.appid != 0 && ui.logo_de == a.appid;
        if com_logo {
            let lw = 520.0 * s;
            let lh = lw * crate::logo_jogo::H as f32 / crate::logo_jogo::W as f32;
            list.logotipo(x, pe - lh, lw, lh, depois);
        } else if a.appid == 0 || ui.logo_falta == a.appid || t > 1.5 {
            let f = atlas.font(fonts.detail_title);
            let linha = f.elide(&a.nome, w * 0.6);
            list.text(f, x, pe - f.line_height, &linha, [1.0, 1.0, 1.0, depois]);
        }

        if let (Some(e), Some(topo)) = (&a.escolha, topo) {
            perguntar(e, list, atlas, fonts, ui, w, h, topo, o);
            return;
        }

        // A espera: oito pontos em roda, o mais aceso dando a volta.
        let (cx, cy, raio) = (x + 17.0 * s, h - 118.0 * s, 13.0 * s);
        for n in 0..8 {
            let ang = n as f32 / 8.0 * std::f32::consts::TAU;
            let atras = (t * 1.1 - n as f32 / 8.0).rem_euclid(1.0);
            let d = 5.2 * s;
            list.rect(cx + ang.sin() * raio - d * 0.5, cy - ang.cos() * raio - d * 0.5, d, d, [1.0, 1.0, 1.0, depois * (0.18 + 0.82 * (1.0 - atras).powi(2))], d * 0.5);
        }
        let f = atlas.font(fonts.sub);
        let dito = if !recado.is_empty() { recado } else if t > DEMORA { "Ainda abrindo. Alguns jogos demoram mais na primeira vez." } else { "Abrindo" };
        list.text(f, x + 50.0 * s, cy - f.line_height * 0.5, &f.elide(dito, w * 0.6), [1.0, 1.0, 1.0, 0.86 * depois]);
        let legenda = o * suave((t - LEGENDA) / 0.5);
        if legenda > 0.01 {
            let (dica, medida) = if a.launcher { ("[Y]  Ver o launcher     [B]  Voltar ao menu", "YY  Ver o launcher     BB  Voltar ao menu") } else { ("[B]  Voltar ao menu", "BB  Voltar ao menu") };
            list.prompt(f, ui, w - x - f.measure(medida) - 20.0 * s, cy - f.line_height * 0.5, dica, [1.0, 1.0, 1.0, 0.80 * legenda]);
        }
    });
}

/// As linhas, a chapa branca do foco e a legenda. As cores são as do console em qualquer tema.
#[allow(clippy::too_many_arguments)]
fn perguntar(e: &Escolha, list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32, topo: f32, o: f32) {
    let s = (w / 1920.0).min(h / 1080.0);
    let o = o * if ui.motion.reduced { 1.0 } else { suave((e.surgiu.elapsed().as_secs_f32() - 0.05) / 0.30) };
    let (f, linha) = (atlas.font(fonts.sub), atlas.font(fonts.chip_bold));
    let x = 96.0 * s;
    list.text(f, x, topo, "Como você quer jogar?", [1.0, 1.0, 1.0, 0.86 * o]);
    let (de, ate) = (e.primeira(), e.opcoes.len().min(e.primeira() + A_VISTA));
    for i in de..ate {
        let r = e.linha(i as f32, w, h);
        list.rect(r[0], r[1], r[2], r[3], [1.0, 1.0, 1.0, 0.12 * o], 10.0 * s);
    }
    let k = if ui.motion.reduced { e.foco as f32 } else { e.chapa().clamp(de as f32, ate.saturating_sub(1) as f32) };
    let r = e.linha(k, w, h);
    list.rect(r[0], r[1], r[2], r[3], [1.0, 1.0, 1.0, 0.96 * o], 10.0 * s);
    for i in de..ate {
        let r = e.linha(i as f32, w, h);
        // A letra escurece conforme a chapa branca chega por baixo dela.
        let claro = (i as f32 - k).abs().min(1.0);
        list.text(linha, r[0] + 28.0 * s, r[1] + (r[3] - linha.line_height) * 0.5, &linha.elide(&e.opcoes[i].nome, r[2] - 56.0 * s), [claro, claro, claro, o]);
    }
    let resto = e.opcoes.len().saturating_sub(ate);
    let y = h - 150.0 * s + 34.0 * s;
    let sempre = if e.sempre { "[A]  Jogar     [Y]  Não perguntar de novo: ligado     [B]  Voltar" } else { "[A]  Jogar     [Y]  Não perguntar de novo: desligado     [B]  Voltar" };
    let fim = x + list.prompt(f, ui, x, y, sempre, [1.0, 1.0, 1.0, 0.86 * o]);
    if resto > 0 { list.text(f, fim + 40.0 * s, y, &format!("mais {resto} abaixo"), [1.0, 1.0, 1.0, 0.60 * o]); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pergunta_segura_a_tela_e_o_mouse_acha_a_linha() {
        let op = |n: u32| crate::inicio_steam::Opcao { numero: n, nome: format!("Jeito {n}") };
        let mut a = Abrindo::nova("Jogo".into(), 10, -1);
        a.abriu = Some(Instant::now() - Duration::from_secs(9));
        let mut e = Escolha::nova(Default::default(), (0..7).map(op).collect());
        for (w, h) in [(1920.0, 1080.0), (3840.0, 2160.0), (2560.0, 1080.0), (1280.0, 800.0)] {
            for foco in [0, 3, 6] {
                e.ir(foco);
                for i in e.primeira()..(e.primeira() + A_VISTA).min(7) {
                    let r = e.linha(i as f32, w, h);
                    assert!(r[1] > h * 0.2 && r[1] + r[3] < h - 100.0 * (w / 1920.0f32).min(h / 1080.0), "{r:?} em {w}x{h}");
                    assert_eq!(e.em(r[0] + 5.0, r[1] + 5.0, w, h), Some(i));
                }
                assert!(e.primeira() <= foco && foco < e.primeira() + A_VISTA);
            }
        }
        e.ir(99);
        assert_eq!((e.foco, e.em(1.0, 1.0, 1920.0, 1080.0)), (6, None));
        a.escolha = Some(e);
        assert!(!a.acabou(false, true), "sem resposta, ela não some");
        assert_eq!(a.escolheu().unwrap().foco, 6);
        assert!(a.escolha.is_none() && a.opacidade() == 1.0, "sem entrar de novo");
    }
    #[test]
    fn entra_na_hora_e_descansa_depois() {
        let mut a = Abrindo::nova("Jogo".into(), 10, -1);
        assert_eq!(a.ritmo().as_millis(), 16);
        a.desde = Instant::now() - Duration::from_secs(5);
        assert_eq!(a.ritmo().as_millis(), 66, "com o jogo carregando, a tela quase não gasta");
        assert!((a.opacidade() - 1.0).abs() < 1e-6 && !a.acabou(false, true));
        a.sair();
        assert_eq!(a.ritmo().as_millis(), 16);
    }
    #[test]
    fn sai_quando_nao_abre_e_nao_sobra_depois_que_abre() {
        let mut a = Abrindo::nova("Jogo".into(), 0, -1);
        a.saindo = Some(Instant::now() - Duration::from_secs(1));
        assert!(a.acabou(true, true));
        let mut b = Abrindo::nova("Jogo".into(), 0, -1);
        b.abriu = Some(Instant::now());
        assert!(!b.acabou(false, true), "a janela do jogo ainda vai cobrir");
        b.abriu = Some(Instant::now() - Duration::from_secs(4));
        assert!(!b.acabou(true, true) && b.acabou(false, true), "só fica enquanto a volta ao jogo está em curso");
        b.cobrir();
        assert!(!b.acabou(false, true) && b.opacidade() == 1.0, "atrás do jogo que ainda não tem imagem");
        b.sair();
        assert!(!b.acabou(false, true), "o jogo caiu: esmaece para a Home");
        b.saindo = None;
        b.coberta = Some(Instant::now() - ATRAS);
        assert!(!b.acabou(false, false) && b.acabou(false, true), "coberta, fica; descoberta, dá lugar à Home");
    }
}
