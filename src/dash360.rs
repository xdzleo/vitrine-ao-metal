//! As duas dashes do Xbox 360 vistas de fora: o laço principal e o desenho pedem aqui, e o tema
//! ligado responde (`x360.rs`, a Metro, ou `blades.rs`, a das lâminas).

use crate::{
    blades,
    console_model::{Action, Input, Page},
    layout::{Fonts, QuadList, Screen, UiState},
    library::Library,
    temas::Tema,
    text::Atlas,
    theme::Theme,
    x360, x360_paginas,
};

fn laminas(ui: &UiState) -> bool { ui.tema == Tema::Blades }

/// O guia aberto: o menu rápido destes temas.
pub fn no_guia(ui: &UiState) -> bool {
    ui.tema.do_360() && ui.screen == Screen::Console && ui.console.page == Page::Quick
}

/// A tela do Início está na placa: ela mesma, ou atrás do guia.
pub fn no_inicio(ui: &UiState) -> bool {
    ui.tema.do_360() && ui.screen == Screen::Console && matches!(ui.console.page, Page::Home | Page::Quick) || x360_paginas::aberta(ui)
}

macro_rules! rota {
    ($ui:expr, $f:ident ( $($a:expr),* )) => { if laminas($ui) { blades::$f($($a),*) } else { x360::$f($($a),*) } };
}

pub fn chegar(ui: &mut UiState) { rota!(ui, chegar(ui)) }
pub fn animar(ui: &mut UiState, dt: f32) -> bool { rota!(ui, animar(ui, dt)) }
pub fn jogo_em_foco(ui: &UiState) -> Option<u32> { rota!(ui, jogo_em_foco(ui)) }
pub fn a_vista(ui: &UiState) -> Vec<u32> { rota!(ui, a_vista(ui)) }
pub fn capas(ui: &UiState) -> &[u32] { rota!(ui, capas(ui)) }
pub fn destaque(ui: &UiState) -> u32 { rota!(ui, destaque(ui)) }
pub fn pulso(ui: &UiState) -> u64 { rota!(ui, pulso(ui)) }
pub fn aba_de_agora(ui: &UiState) -> (u8, usize) { rota!(ui, aba_de_agora(ui)) }
/// A tela tem um fundo que não para: a luz da Blades.
pub fn vivo(ui: &UiState) -> bool { laminas(ui) && blades::vivo(ui) }
pub fn camadas(ui: &UiState) -> u8 { rota!(ui, camadas(ui)) }
pub fn abrir_no_som(ui: &mut UiState) { rota!(ui, abrir_no_som(ui)) }
pub fn abriu_a_ficha(ui: &mut UiState, abriu: bool) { rota!(ui, abriu_a_ficha(ui, abriu)) }
pub fn passo(ui: &mut UiState, i: Input, menu: bool, aberto: bool) -> Action { rota!(ui, passo(ui, i, menu, aberto)) }
pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action { rota!(ui, passo_do_guia(ui, i, aberto)) }
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, abas: i32, aceitar: bool) -> bool {
    rota!(ui, passo_da_ficha(ui, cima, baixo, esquerda, direita, abas, aceitar))
}
#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    rota!(ui, inicio(list, theme, atlas, fonts, lib, ui, w, h))
}
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    rota!(ui, guia(list, atlas, fonts, lib, ui, w, h))
}
#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    rota!(ui, ficha(list, theme, atlas, fonts, lib, jogo, ui, w, h))
}
