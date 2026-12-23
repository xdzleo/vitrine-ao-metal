//! A troca de aplicativo do tema Xbox 360 Metro: o botão do meio segurado.
//!
//! O console não tinha isto (ele rodava uma coisa por vez): é um desenho nosso, na linguagem da
//! dash. As janelas são blocos com a legenda no pé, e o que está em foco cresce, ganha a sombra e a
//! legenda verde; embaixo, quatro blocos baixos levam ao Início, à área de trabalho, às tarefas e
//! aos aplicativos. O carrossel é o de sempre (`console_layout::cartoes`), porque a imagem ao vivo
//! de cada janela é o Windows que põe por cima, no lugar que ele diz.

use crate::{
    console_layout::{cartoes, foco_da_troca},
    console_model::{BARRA_DA_TROCA, NA_BARRA_TAREFAS},
    controller_glyphs::Button,
    dashx,
    layout::{self, Fonts, QuadList, UiState},
    pano360::{Fam::*, Letra, Pano},
    ps5ish::{argb, BRANCO},
    system_icons as icon,
    text::Atlas,
    theme::{alpha, Color},
    x360::{brilho, dicas, foto, papel, verde, CLARO},
};

const NOME: Letra = (Dash, 18.67);
/// Os quatro blocos do pé: o alto, a altura e o vão.
const BY: f32 = 590.0;
const BH: f32 = 42.0;
const VAO: f32 = 4.0;
const FOLGA: f32 = 58.0;
const PAPEL: Color = argb(0xff24282a);

/// O ícone de um cartão: o do Tungsten, o do programa ou a inicial dele.
fn icone(p: &mut Pano, i: usize, x: f32, y: f32, d: f32) {
    let ui = p.ui();
    let r = [p.x(x), p.y(y), p.l(d)];
    let fatia = if i == 0 { -1 } else { ui.janelas.get(i - 1).map_or(-1, |j| j.slot) };
    if fatia >= 0 { return p.t.list.icon(r[0], r[1], r[2], r[2], fatia as u32, 0.0); }
    if i == 0 { return crate::console_layout::logo(p.t.list, ui, r[0], r[1], r[2]); }
    verde(p, x, y, d, d);
    let letra: String = ui.janelas.get(i - 1).and_then(|j| j.titulo.chars().next()).into_iter().flat_map(char::to_uppercase).collect();
    p.no_meio((Leve, d * 0.62), x + d * 0.5, y + d * 0.5, &letra, BRANCO);
}

/// Onde cada bloco do pé começa e a largura dele.
fn barra(p: &Pano) -> [(f32, f32); BARRA_DA_TROCA.len()] {
    let larg = BARRA_DA_TROCA.map(|n| (p.mede_dash(NOME, n) + FOLGA).max(174.0));
    let mut x = 640.0 - (larg.iter().sum::<f32>() + VAO * (larg.len() - 1) as f32) * 0.5;
    larg.map(|w| { let de = x; x += w + VAO; (de, w) })
}

pub fn alternar(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        papel(p, dashx::Tela::Inicio);
        layout::alvos_cobrir();
        let (n, no_pe) = (ui.janelas.len() + 1, ui.console.row == 1);

        /* o alto: o nome da página, quantas são e quem está jogando */
        p.dash((Dash, 33.4), 94.0, 91.2, "Aplicativos abertos", CLARO);
        let foco = if no_pe { ui.console.pick } else { ui.console.selected }.min(n - 1);
        p.dash((Dash, 18.4), 94.0, 124.0, &format!("{} de {n}", foco + 1), CLARO);
        foto(p, 1156.2, 39.0, 32.0);
        p.dash_na_direita((Dash, 18.4), 1145.4, 62.0, &ui.console_clock, CLARO);

        /* os cartões, os de longe antes */
        let k = p.escala();
        let mut l = cartoes(w, h, n, foco_da_troca(ui));
        l.sort_by(|a, b| a.perto.total_cmp(&b.perto));
        for c in &l {
            // De pixels da tela para a régua do original.
            let (x, y, cw, ch) = (c.x / k - p.ox, c.y / k - p.oy, c.w / k, c.h / k);
            let topo = c.topo / k;
            let aceso = !no_pe && ui.console.selected == c.i;
            p.sombra_do_foco(x, y, cw, ch, if no_pe { 0.0 } else { c.perto });
            p.ret(x, y, cw, ch, 0.0, PAPEL);
            if aceso { verde(p, x, y, cw, topo); brilho(p, x, y, cw, topo, 1.0); }
            p.alvo_foco(x, y, cw, ch, aceso, |ui, i| (ui.console.row, ui.console.selected) = (0, i), c.i);
            let d = topo * 0.62;
            icone(p, c.i, x + 12.0 * c.k, y + (topo - d) * 0.5, d);
            let letra = (Dash, 24.4 * c.k);
            let nome = if c.i == 0 { "Tungsten" } else { ui.janelas.get(c.i - 1).map_or("", |j| j.titulo.as_str()) };
            let nx = x + 12.0 * c.k + d + 12.0 * c.k;
            let nome = p.corta_dash(letra, nome, x + cw - nx - 12.0);
            p.dash(letra, nx, y + topo * 0.5 + 8.4 * c.k, &nome, BRANCO);
            // Por baixo da imagem ao vivo: o ícone grande, de quando o Windows não dá uma.
            let [ix, iy, iw, ih] = c.previa((w / 1920.0).min(h / 1080.0));
            let (ix, iy, iw, ih) = (ix / k - p.ox, iy / k - p.oy, iw / k, ih / k);
            p.ret(ix, iy, iw, ih, 0.0, argb(0xff0c0e0f));
            let g = 100.0 * c.k;
            icone(p, c.i, ix + (iw - g) * 0.5, iy + ih * 0.44 - g * 0.5, g);
            if c.i == 0 {
                let r = if ui.running_name.is_empty() { "Voltar para o Tungsten" } else { ui.running_name.as_str() };
                let r = p.corta_dash(letra, r, iw - 40.0);
                p.dash(letra, ix + (iw - p.mede_dash(letra, &r)) * 0.5, iy + ih * 0.44 + g * 0.5 + 34.0 * c.k, &r, CLARO);
            }
            if c.perto < 1.0 { p.ret(x, y, cw, ch, 0.0, [0.0, 0.0, 0.0, 0.4 * (1.0 - c.perto)]); }
        }

        /* o pé: quatro blocos baixos; o em foco por último, porque ele cresce */
        let lugares = barra(p);
        let aceso = Some(ui.console.selected).filter(|_| no_pe);
        for i in (0..lugares.len()).filter(|&i| Some(i) != aceso).chain(aceso) {
            let Some(&(x, bw)) = lugares.get(i) else { continue };
            if aceso == Some(i) {
                (p.px, p.py, p.e) = (x + bw * 0.5, BY + BH * 0.5, 1.075);
                p.sombra_do_foco(x, BY, bw, BH, 1.0);
            }
            verde(p, x, BY, bw, BH);
            if aceso == Some(i) { brilho(p, x, BY, bw, BH, 1.0); }
            let glifo = match i { 0 => icon::HOME, 1 => icon::MONITOR, NA_BARRA_TAREFAS => icon::SPEED, _ => icon::APPS };
            p.glifo(glifo, x + 23.0, BY + BH * 0.5, 22.0, CLARO);
            p.dash(NOME, x + 43.0, BY + 27.6, BARRA_DA_TROCA[i], CLARO);
            p.alvo_foco(x, BY, bw, BH, aceso == Some(i), |ui, i| (ui.console.row, ui.console.selected) = (1, i), i);
            p.e = 1.0;
        }
        let mut v = vec![(Button::Accept, "Selecionar"), (Button::Back, "Voltar")];
        if !no_pe && ui.console.selected > 0 { v.push((Button::Alternate, "Fechar")); }
        v.extend([(Button::LeftShoulder, ""), (Button::RightShoulder, "Outro aplicativo")]);
        dicas(p, &v);
        if n == 1 {
            let a = "Nenhum outro aplicativo aberto";
            p.dash_na_direita(NOME, 1188.0, 666.9, a, alpha(CLARO, 0.75));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Quad;

    #[test]
    fn os_blocos_do_pe_cabem_na_tela_e_ficam_abaixo_dos_cartoes() {
        for (w, h) in [(1920.0f32, 1080.0f32), (1920.0, 1200.0), (3440.0, 1440.0)] {
            let (atlas, fonts) = crate::build_atlas(w).unwrap();
            let ui = UiState::default();
            let mut slots = vec![Quad::default(); 20000];
            let mut list = QuadList::new(&mut slots);
            let p = Pano::novo(&mut list, &atlas, &fonts, &ui, w, h);
            let b = barra(&p);
            assert!(b[0].0 > 40.0 && b[3].0 + b[3].1 < 1240.0, "{b:?}");
            assert!(b.windows(2).all(|v| v[0].0 + v[0].1 < v[1].0));
            let c = cartoes(w, h, 3, 1.0);
            let pe = c.iter().map(|c| (c.y + c.h) / p.escala() - p.oy).fold(0.0, f32::max);
            assert!(pe < BY - 3.0 && BY + BH < 645.0, "o cartão acaba em {pe}");
        }
    }
}
