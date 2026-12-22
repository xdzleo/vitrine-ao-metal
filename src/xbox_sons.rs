//! O que a tela do tema Xbox é num instante, para o som saber o que mudou (`sons_xbox.rs`).

use super::*;
use crate::sons_xbox::Retrato;

pub fn ouvido(ui: &UiState) -> Retrato {
    let (so, console) = (&ui.social, ui.screen == Screen::Console);
    let social = ui.screen == Screen::Social;
    let na_biblioteca = ui.screen == Screen::Library && !na_loja(ui);
    let do_360 = ui.tema.do_360();
    let menu = so.menu.as_ref().map_or(0, |m| m.sel as u64 + 1);
    let teclas = ui.keyboard.as_ref().map_or(0, |k| mistura(&[1, k.row as u64, k.col as u64, k.lado as u64, k.camada as u64, k.shift as u64]));
    // Cada painel do guia fica por cima do anterior; o que importa é subir ou descer.
    let guia = match ui.console.page { _ if !console => 0, Page::Home => 0, Page::Quick | Page::Switcher => 1, Page::Confirm(_) => 3, _ => 2 };
    let conversas = if na_pilha(ui) { 1 + pilha::niveis(ui) } else { social as u8 * (so.menu.is_some() as u8 + so.tela_cheia as u8) };
    let camadas = guia + conversas + [ui.keyboard.as_ref().is_some_and(|k| !k.fisico), ui.download_sheet, ui.seletor_console, ui.recomp_ajustes.is_some(), ui.recomp_baixar,
        social && so.visor.is_some(), na_biblioteca && ui.xbox.bib.aberta(), ui.system.pergunta(), perguntando(ui), ui.mods.pergunta().is_some()]
        .into_iter().map(u8::from).sum::<u8>() + if do_360 { crate::dash360::camadas(ui) } else { 0 };
    let aba = match ui.screen {
        _ if na_pilha(ui) => None,
        Screen::Console if do_360 && matches!(ui.console.page, Page::Home | Page::Quick) => Some(crate::dash360::aba_de_agora(ui)),
        Screen::Console if no_guia(ui) => Some((1, ui.xbox.aba.na_fileira())),
        _ if crate::x360_paginas::aberta(ui) => crate::x360_paginas::aba(ui),
        Screen::Library => Some((2, ui.source_filter)),
        Screen::Detail => Some((3, ui.detail_tab)),
        Screen::Social => Some((4, so.aba)),
        Screen::Perfil => Some((5, ui.perfil.aba)),
        _ => None,
    };
    Retrato {
        foco: mistura(&[foco_id(ui), teclas, menu, so.na_trilha as u64, so.aba as u64, so.sel as u64, so.no_chat as u64, so.rolagem as u64, so.selecionando as u64,
            ui.mods.sel as u64, ui.mods.foco as u64, ui.mods.ordem as u64, ui.recomp_sel as u64, ui.recomp_oferta as u64, ui.seletor_sel as u64,
            ui.console.pick as u64, ui.console.cheia as u64, ui.detail_option as u64, ui.ps5.zoom as u64,
            if do_360 { crate::dash360::pulso(ui) } else { 0 }]),
        pagina: mistura(&[ui.screen as u64, na_loja(ui) as u64 + na_casa(ui) as u64, config::pagina(ui), ui.jogo_ajustes as u64,
            (ui.screen == Screen::Perfil && ui.perfil.jogo.is_some()) as u64]),
        camadas,
        aba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout::{Keyboard, Typing}, sons_xbox::{decidir, Gestos, Som}, xbox_social::DoGuia};

    #[test]
    fn o_guia_os_paineis_e_o_teclado_empilham() {
        let mut ui = UiState::default();
        (ui.tema, ui.screen, ui.console.page) = (crate::temas::Tema::Xbox, Screen::Library, Page::Home);
        let nada = Gestos::default();
        let mut antes = ouvido(&ui);
        let mut passo = |ui: &UiState, som| { let agora = ouvido(ui); assert_eq!(decidir(&antes, &agora, nada), som); antes = agora; };
        (ui.screen, ui.console.page) = (Screen::Console, Page::Quick);
        passo(&ui, Some(Som::Abrir));
        (ui.screen, ui.social.no_guia) = (Screen::Social, Some(DoGuia::Conversas));
        passo(&ui, Some(Som::Abrir));
        ui.social.no_chat = true;
        passo(&ui, Some(Som::Abrir));
        ui.keyboard = Some(Keyboard::new(Typing::Chat));
        passo(&ui, Some(Som::Abrir));
        passo(&ui, None);
        ui.keyboard = None;
        passo(&ui, Some(Som::Fechar));
        ui.social.no_chat = false;
        passo(&ui, Some(Som::Fechar));
        (ui.screen, ui.social.no_guia) = (Screen::Console, None);
        passo(&ui, Some(Som::Fechar));
        ui.screen = Screen::Library;
        passo(&ui, Some(Som::Fechar));
    }

    #[test]
    fn a_navegacao_soa_como_no_console() {
        let mut ui = UiState::default();
        (ui.tema, ui.screen, ui.console.page) = (crate::temas::Tema::Xbox, Screen::Console, Page::Quick);
        let (andou, voltou) = (Gestos { andou: true, ..Default::default() }, Gestos { voltou: true, ..Default::default() });
        let antes = ouvido(&ui);
        ui.xbox.sel = 1;
        assert_eq!(decidir(&antes, &ouvido(&ui), andou), Some(Som::Foco));
        let antes = ouvido(&ui);
        ui.xbox.aba = Aba::Pessoas;
        assert_eq!(decidir(&antes, &ouvido(&ui), Gestos { aba: 1, ..Default::default() }), Some(Som::Proxima));
        ui.screen = Screen::Detail;
        let antes = ouvido(&ui);
        ui.screen = Screen::Library;
        assert_eq!(decidir(&antes, &ouvido(&ui), voltou), Some(Som::Voltar));
        // Telas com a seleção em outro lugar: Mods e a social inteira.
        ui.screen = Screen::Mods;
        let antes = ouvido(&ui);
        ui.mods.sel = 2;
        assert_eq!(decidir(&antes, &ouvido(&ui), andou), Some(Som::Foco));
    }
}
