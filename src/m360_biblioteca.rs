//! A biblioteca do tema Xbox 360 Metro: a faixa "meus jogos" do console, com as abas do Tungsten.
//!
//! O cartão, o passo e o lugar da fileira são os medidos na faixa (`x360::faixa`). As abas em cima
//! e os três nomes à direita são desenho nosso, na letra e nas cores da dash: o console só tinha
//! uma lista de jogos. A lista do console escolhido, a das ordens e a dos ports são o painel de
//! `m360_painel.rs`.

use crate::{
    controller_glyphs::Button,
    dashx,
    layout::{self, Focus, Fonts, Grid, QuadList, UiState, SOURCES},
    library::Library,
    pano360::{Fam::*, Letra, Pano},
    ps5ish::{regua, trecho, BRANCO},
    text::Atlas,
    theme::alpha,
    x360::{brilho, cartao, dicas, papel, verde, CARTAO_H, CARTAO_PASSO, CARTAO_W, CARTAO_X, CARTAO_Y, CLARO},
};

/// Quantos cartões inteiros cabem entre as margens: o foco anda por eles antes de a faixa rolar.
const CABEM: usize = 5;
/// A letra das abas, acesa e apagada, e a dos textos menores.
const ABA: Letra = (Dash, 32.0);
const ABA_APAGADA: Letra = (DashLeve, 32.0);
const MENOR: Letra = (Dash, 18.4);
/// Onde os textos começam e acabam, e a base de cada fileira deles.
const INICIO: f32 = 94.0;
const DIREITA: f32 = 1183.0;
const BASE_ALTO: f32 = 62.0;
const BASE_ABAS: f32 = 103.0;
const BASE_ESTADO: f32 = 150.0;

/// A faixa como grade, para a entrada e para o pedido das capas: uma coluna só, em que cada
/// "fileira" é um cartão. Assim a rolagem é a distância andada para o lado.
pub fn grade(width: f32, height: f32, count: usize) -> Grid {
    let r = regua(width, height);
    let k = 1.5 * r.s;
    let passo = CARTAO_PASSO * k;
    Grid {
        x: ((r.w / 1.5 - 1280.0) * 0.5 + CARTAO_X) * k,
        y: ((r.h / 1.5 - 720.0) * 0.5 + CARTAO_Y) * k,
        width: passo * CABEM as f32,
        height: passo * CABEM as f32,
        columns: 1,
        cell_w: passo,
        cell_h: passo,
        rows: count as u32,
    }
}

/// Até onde a faixa rola: só o bastante para o cartão em foco ficar entre as margens.
pub fn rolagem(agora: f32, sel: usize, g: &Grid) -> f32 {
    let (de, sel) = ((agora / g.cell_h).round(), sel as f32);
    let para = if sel < de { sel } else { de.max(sel - CABEM as f32 + 1.0) };
    (para * g.cell_h).clamp(0.0, g.max_scroll())
}

#[allow(clippy::too_many_arguments)]
pub fn desenha(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        papel(p, dashx::Tela::Jogos);
        alto(p);
        abas(p);
        estado(p, visiveis.len());
        if visiveis.is_empty() { vazia(p); } else { cartoes(p, lib, visiveis); }
        let mut v = vec![(Button::Accept, "Selecionar"), (Button::Back, "Voltar")];
        if let Some(nome) = da_lista(ui) { v.push((Button::Alternate, nome)); }
        v.extend([(Button::Search, "Buscar"), (Button::LeftShoulder, ""), (Button::RightShoulder, "Mostrar"), (Button::LeftTrigger, ""), (Button::RightTrigger, "Rolar rápido")]);
        dicas(p, &v);
    });
}

/// O que o X abre nesta aba.
fn da_lista(ui: &UiState) -> Option<&'static str> {
    match ui.source_filter {
        layout::ABA_CATALOGO => Some("Ordenar"),
        layout::ABA_CLASSICOS => Some("Console"),
        _ => None,
    }
}

/// À direita, no alto: a busca, os downloads e as configurações, na ordem do direcional.
pub(crate) fn alto(p: &mut Pano) {
    let ui = p.ui();
    let foco = match ui.focus { Focus::Header(i) => Some(i), Focus::Search => Some(layout::H_BUSCA), _ => None };
    let ir: fn(&mut UiState, usize) = |ui, i| ui.focus = Focus::Header(i);
    let mut fim = DIREITA;
    for (h, nome) in [(layout::H_SETTINGS, "configurações"), (layout::H_DOWNLOADS, "downloads"), (layout::H_BUSCA, "buscar")] {
        // A aba dos ports tem a busca dela, no Y.
        if h == layout::H_BUSCA && ui.source_filter == crate::recomp_screen::ABA { continue; }
        let w = p.mede_dash(MENOR, nome);
        let (x, on) = (fim - w, foco == Some(h));
        if on { verde(p, x - 10.0, BASE_ALTO - 23.0, w + 20.0, 32.0); brilho(p, x - 10.0, BASE_ALTO - 23.0, w + 20.0, 32.0, 1.0); }
        p.dash(MENOR, x, BASE_ALTO, nome, if on { BRANCO } else { alpha(CLARO, 0.8) });
        p.alvo_foco(x - 10.0, BASE_ALTO - 23.0, w + 20.0, 32.0, on, ir, h);
        fim = x - 26.0;
    }
}

/// As abas: a de agora acesa, as outras leves e apagadas, como as páginas do Início.
pub(crate) fn abas(p: &mut Pano) {
    let ui = p.ui();
    let mut x = INICIO;
    for (n, (nome, _)) in SOURCES.iter().enumerate() {
        let nome = nome.to_lowercase();
        let w = p.mede_dash(ABA, &nome);
        let (acesa, foco) = (n == ui.source_filter, ui.focus == Focus::Sources(n));
        if foco { verde(p, x - 10.0, BASE_ABAS - 32.0, w + 20.0, 44.0); brilho(p, x - 10.0, BASE_ABAS - 32.0, w + 20.0, 44.0, 1.0); }
        if acesa { p.dash_com_sombra(ABA, x, BASE_ABAS, &nome, CLARO, 0.3); } else {
            // No lugar do nome aceso, para acender não empurrar os vizinhos.
            let dx = (w - p.mede_dash(ABA_APAGADA, &nome)) * 0.5;
            p.dash(ABA_APAGADA, x + dx, BASE_ABAS, &nome, alpha(BRANCO, if foco { 1.0 } else { 0.33 }));
        }
        p.alvo_foco(x - 10.0, BASE_ABAS - 32.0, w + 20.0, 44.0, foco, |ui, i| ui.focus = Focus::Sources(i), n);
        x += w + 36.0;
    }
}

/// A linha embaixo das abas: a ordem ou o console, a busca e o recado; à direita, em que jogo se está.
fn estado(p: &mut Pano, n: usize) {
    let ui = p.ui();
    let mut partes = Vec::new();
    match ui.source_filter {
        layout::ABA_CATALOGO => partes.push(format!("Ordenar por: {}", ui.ordem_catalogo.nome())),
        layout::ABA_CLASSICOS => partes.push(format!("Console: {}", ui.console_classicos.unwrap_or("todos"))),
        _ => {}
    }
    if !ui.query.is_empty() { partes.push(format!("Busca: {}", ui.query)); }
    if !ui.running_name.is_empty() { partes.push(format!("Aberto agora: {}", ui.running_name)); } else if !ui.status.is_empty() { partes.push(ui.status.clone()); }
    let conta = if n == 0 { "nenhum".to_string() } else { format!("{} de {n}", ui.selected.min(n - 1) + 1) };
    let fim = DIREITA - p.mede_dash(MENOR, &conta);
    p.dash_na_direita(MENOR, DIREITA, BASE_ESTADO, &conta, CLARO);
    let t = p.corta_dash(MENOR, &partes.join(" · "), fim - INICIO - 30.0);
    p.dash(MENOR, INICIO, BASE_ESTADO, &t, alpha(CLARO, 0.85));
}

fn cartoes(p: &mut Pano, lib: &Library, visiveis: &[u32]) {
    let ui = p.ui();
    let m = &ui.motion;
    let n = visiveis.len();
    let pos = m.scroll.get(ui.scroll) / (CARTAO_PASSO * p.escala());
    let (ini, fim) = p.lados();
    let foco = Some(ui.selected).filter(|&k| ui.focus == Focus::Grid && k < n);
    let de = p.marca();
    // Na tela mais larga sobram cartões dos lados: os que cabem de cada um.
    let sobra = ((CARTAO_X - ini) / CARTAO_PASSO).ceil().max(0.0) as usize + 1;
    let meio = pos.max(0.0) as usize;
    // O em foco por último: ele cresce por cima dos vizinhos.
    for k in (meio.saturating_sub(sobra)..(meio + CABEM + sobra + 1).min(n)).filter(|&k| Some(k) != foco).chain(foco) {
        let x = CARTAO_X + (k as f32 - pos) * CARTAO_PASSO;
        let g = visiveis[k] as usize;
        if x <= ini - CARTAO_W || x >= fim || g >= lib.len() { continue; }
        let filme = if foco == Some(k) && ui.grid_preview == Some(k) && ui.media_ready { m.media_in.ease(0.0, crate::motion::MEDIA_IN) } else { 0.0 };
        cartao(p, lib, g, x, foco == Some(k), filme);
        p.alvo_foco(x, CARTAO_Y, CARTAO_W, CARTAO_H, foco == Some(k), |ui, i| { ui.focus = Focus::Grid; ui.selected = i; ui.foco_do_mouse = true; }, k);
    }
    let entra = m.grid_in.ease(0.0, crate::motion::SECTION_IN);
    if entra < 1.0 {
        let lado = if m.grid_dir != 0.0 { m.grid_dir } else { 1.0 };
        p.apagar(de, (1.0 - entra) * 168.0 * lado, 0.0, trecho(entra, 0.0, 0.6));
    }
}

/// O recado no lugar da faixa vazia: o que falta e o que apertar.
fn vazia(p: &mut Pano) {
    let ui = p.ui();
    let catalogo = ui.source_filter == layout::ABA_CATALOGO;
    let (titulo, frase) = if !ui.query.is_empty() {
        ("Nada com esse nome", "Tente outra palavra ou limpe a busca. Aperte Y para buscar de novo.")
    } else if catalogo && (ui.catalogue_working || (ui.catalogue_sources > 0 && ui.sources.is_empty())) {
        ("Preparando o catálogo", if ui.catalogue_status.is_empty() { "Lendo as fontes do Hydra…" } else { ui.catalogue_status.as_str() })
    } else if catalogo && !ui.sources.is_empty() {
        ("Nenhum jogo nas fontes", if ui.catalogue_status.is_empty() { "As fontes cadastradas não trouxeram jogos." } else { ui.catalogue_status.as_str() })
    } else if catalogo {
        ("O catálogo está vazio", "Adicione fontes no formato do Hydra em Configurações, Fontes, para ver o que dá para baixar.")
    } else {
        ("Nenhum jogo aqui", "Os jogos instalados neste PC aparecem sozinhos.")
    };
    p.dash((Dash, 34.1), INICIO, 300.0, titulo, CLARO);
    for (k, li) in p.quebra_dash((DashLeve, 27.4), frase, 1000.0, 4).iter().enumerate() { p.dash((DashLeve, 27.4), INICIO, 346.0 + 38.0 * k as f32, li, CLARO); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_cartao_em_foco_fica_sempre_entre_as_margens() {
        for (w, h) in [(1920.0, 1080.0), (3840.0, 2160.0), (1920.0, 1200.0), (3440.0, 1440.0)] {
            for n in [1usize, 5, 6, 300] {
                let g = grade(w, h, n);
                assert_eq!(g.columns, 1);
                let mut s = 0.0;
                for sel in (0..n).chain((0..n).rev()) {
                    s = rolagem(s, sel, &g);
                    let x = sel as f32 - s / g.cell_h;
                    assert!((-0.01..=CABEM as f32 - 0.99).contains(&x), "{sel} de {n} em {x} ({w}x{h})");
                }
            }
        }
    }

    #[test]
    fn a_faixa_so_rola_quando_o_foco_passa_da_ponta() {
        let g = grade(1920.0, 1080.0, 20);
        assert_eq!(rolagem(0.0, 4, &g), 0.0);
        assert_eq!(rolagem(0.0, 5, &g), g.cell_h);
        assert_eq!(rolagem(g.cell_h * 3.0, 4, &g), g.cell_h * 3.0);
        assert_eq!(rolagem(g.cell_h * 3.0, 2, &g), g.cell_h * 2.0);
    }

    /// As seis abas e os três nomes do alto cabem lado a lado, na letra de verdade.
    #[test]
    fn as_abas_cabem_na_largura() {
        let (atlas, fonts) = crate::build_atlas(1920.0).unwrap();
        let ui = UiState { tema: crate::temas::Tema::Xbox360, ..Default::default() };
        let mut slots = vec![layout::Quad::default(); 64];
        let mut list = QuadList::new(&mut slots);
        let p = Pano::novo(&mut list, &atlas, &fonts, &ui, 1920.0, 1080.0);
        let largura = SOURCES.iter().map(|(n, _)| p.mede_dash(ABA, &n.to_lowercase()) + 36.0).sum::<f32>();
        assert!(INICIO + largura < DIREITA, "as abas medem {largura}");
        assert!(BASE_ABAS + 12.0 < BASE_ESTADO - 18.0 && BASE_ESTADO + 6.0 < CARTAO_Y - CARTAO_H * 0.04);
    }
}
