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
    /// Quando o jogo apareceu.
    pub abriu: Option<Instant>,
    /// Desde quando a janela do jogo está por cima.
    coberta: Option<Instant>,
    saindo: Option<Instant>,
}

impl Abrindo {
    pub fn nova(nome: String, appid: u32, capa: i32) -> Self {
        Self { nome, appid, capa, desde: Instant::now(), dispensada: false, confirmada: false, na_loja: false, launcher: false, abriu: None, coberta: None, saindo: None }
    }
    /// Não abriu: a tela some de uma vez, mas esmaecendo, e a mensagem fica no menu de trás.
    pub fn sair(&mut self) { self.saindo.get_or_insert_with(Instant::now); }
    /// O jogo está na frente. Ela fica pronta atrás dele, inteira, mesmo que ainda estivesse entrando.
    pub fn cobrir(&mut self) { self.coberta.get_or_insert_with(Instant::now); }
    /// Não há mais o que mostrar. `a_vista`: a janela do Tungsten é a da frente.
    pub fn acabou(&self, voltando: bool, a_vista: bool) -> bool {
        if let Some(t) = self.saindo { return t.elapsed().as_secs_f32() >= SAIDA; }
        if let Some(t) = self.coberta { return a_vista && t.elapsed() >= ATRAS; }
        !voltando && self.abriu.is_some_and(|t| t.elapsed() > SOBRA)
    }
    /// De quanto em quanto tempo um quadro novo: cheio na entrada e na saída, e depois só o bastante
    /// para a espera andar. O jogo está carregando, e a placa é dele.
    pub fn ritmo(&self) -> Duration {
        Duration::from_millis(if self.saindo.is_some() || self.desde.elapsed().as_secs_f32() < ASSENTA + 0.3 { 16 } else { 66 })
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
        let (x, pe) = (96.0 * s, h - 176.0 * s);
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

#[cfg(test)]
mod tests {
    use super::*;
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
