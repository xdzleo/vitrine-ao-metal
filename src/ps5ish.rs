//! O tema PS5ish: a dash do console de hoje, refeita em Rust sobre o desenho do Tungsten.
//!
//! AS MEDIDAS E AS CORES saíram da tela do console em 1920×1080: a régua é essa, e cada número
//! daqui foi lido nela. O movimento (a faixa que anda em 0,1 s, o anel que gira, a luz que
//! varre o bloco) e as fotos de fundo vêm do tema de mesmo nome para o Playnite, de
//! davidkgriggs (versão 5.0.3, licença MIT, ver `assets/temas/ps5ish/LICENSE` e
//! `ps5ish_folha.rs`). As letras e os ícones são da casa (`montar_ps.py`, `icones_ps.py`).
//!
//! O QUE É TELA DAQUI: a página do jogo e a biblioteca, mais as peças que todas usam (`Tela`).
//! O Início mora em `ps5_inicio.rs`; o centro de controle, em `ps5_guia.rs`; os ajustes e os
//! troféus, em `ps5_console.rs`; os amigos e as conversas, em `ps5_social.rs`; o teclado, em
//! `ps5_teclado.rs`. O resto do Tungsten usa as mesmas telas de sempre nas cores daqui: ver
//! `temas::cor`.

use crate::{
    console_layout::text,
    console_model::Page,
    glass,
    layout::{self, Focus, Fonts, Grid, QuadList, Screen, UiState, SOURCES},
    library::{Library, Source},
    motion::mix,
    ps5_icones as ic,
    ps5ish_folha::{self as folha, Img},
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font, FontKey, Weight},
    theme::{alpha, Color, Theme},
};
use std::sync::{Arc, OnceLock};

/// Quantos jogos a fileira mostra, entre as boas-vindas e a biblioteca.
pub const VAGAS: usize = 12;

/// As fileiras do Início (ver `ps5_inicio.rs`).
pub const TOPO: usize = 0;
pub const BOTOES: usize = 1;
pub const FILEIRA: usize = 2;
pub const LOJA: usize = 3;
pub const MAIS: usize = 4;
pub const MENU: usize = 5;
pub const BEMVINDO: usize = 6;
pub const WIDGETS: usize = 7;
pub const OPCOES: usize = 8;
pub const MIDIA: usize = 9;
/// A primeira visita da sessão: ainda não há bloco para onde voltar.
pub const NENHUMA: usize = usize::MAX;
/// O lugar do primeiro jogo na faixa: antes dele, a loja e as boas-vindas.
pub(crate) const JOGO_0: usize = 2;

/* ------------------------------------------------------------------ */
/* Letras                                                             */
/* ------------------------------------------------------------------ */

const LEVE: &str = "Segoe UI Light";
const MEIA: &str = "Segoe UI Semibold";
/// As duas letras da dash do console (ver `assets/console/fontes/montar_ps.py`).
pub(crate) const FINA: &str = "Tungsten PS Fina";
pub(crate) const FORTE: &str = "Tungsten PS Forte";
const ICONES: &str = crate::ps5_icones::FONT;
/// Os tamanhos, em 1080p, medidos na tela do console. As quatro de Segoe são dos temas Xbox.
pub(crate) const LETRAS: [(f32, Weight, &str); 45] = [
    (52.0, Weight::Light, LEVE),
    (40.0, Weight::Light, LEVE),
    (45.0, Weight::Normal, FINA),
    (38.0, Weight::Normal, FINA),
    (30.0, Weight::Normal, FINA),
    (24.0, Weight::Normal, FINA),
    (21.0, Weight::Normal, FINA),
    (18.0, Weight::Normal, FINA),
    (35.0, Weight::Normal, FORTE),
    (29.0, Weight::Normal, FORTE),
    (23.0, Weight::Normal, FORTE),
    (22.0, Weight::DemiBold, MEIA),
    (17.0, Weight::DemiBold, MEIA),
    (20.0, Weight::Normal, FORTE),
    // As do tema Xbox (ver `xboxish.rs`).
    (20.0, Weight::Normal, "Segoe UI"),
    (26.0, Weight::Normal, "Segoe UI"),
    (26.0, Weight::DemiBold, MEIA),
    // Os ícones grandes: o do atlas dividido tem 32, e ampliado borra.
    (54.0, Weight::Normal, crate::system_icons::FONT),
    // O guia do Xbox (`xbox_guia.rs`): a hora, os títulos, as contas e os ícones de traço fino,
    // do Windows e os desenhados aqui.
    (60.0, Weight::Bold, crate::xboxish::HORA),
    (36.0, Weight::Normal, crate::xboxish::TITULO),
    (32.0, Weight::Normal, crate::xboxish::TITULO),
    (18.0, Weight::Bold, "Segoe UI"),
    (32.0, Weight::Normal, crate::system_icons::RESERVA),
    (42.0, Weight::Normal, crate::system_icons::RESERVA),
    (32.0, Weight::Normal, crate::xboxish::FONTE),
    (42.0, Weight::Normal, crate::xboxish::FONTE),
    // A hora do Início do Xbox.
    (25.0, Weight::Normal, crate::xboxish::HORA),
    // A loja do Xbox (`xbox_vitrine.rs`): os dois títulos lisos e os rótulos.
    (80.0, Weight::Normal, crate::xboxish::LOJA_LISA),
    (48.0, Weight::Normal, crate::xboxish::LOJA_LISA),
    (40.0, Weight::Normal, crate::xboxish::LOJA_MEIA),
    (32.0, Weight::Normal, crate::xboxish::LOJA_MEIA),
    (26.0, Weight::Normal, crate::xboxish::LOJA_MEIA),
    (24.0, Weight::Normal, crate::xboxish::LOJA_MEIA),
    // O título das páginas de Configurações, da fila e do perfil.
    (48.0, Weight::Normal, crate::xboxish::LOJA_MEIA),
    // O título da página do teclado do Xbox.
    (50.0, Weight::DemiBold, crate::xboxish::MEIA_GRANDE),
    // As marcas do Discord e do WhatsApp no alto dos painéis do guia do Xbox.
    (74.0, Weight::Normal, crate::xboxish::FONTE_GRANDE),
    // A porcentagem nos discos do armazenamento do Xbox.
    (46.0, Weight::Normal, crate::xboxish::NUMEROS),
    (18.0, Weight::Normal, FORTE),
    (15.0, Weight::Normal, FORTE),
    (60.0, Weight::Normal, FINA),
    // Os ícones do tema, nos três tamanhos em que ele os usa.
    (26.0, Weight::Normal, ICONES),
    (42.0, Weight::Normal, ICONES),
    (88.0, Weight::Normal, ICONES),
    // O número do meio no cartão dos troféus.
    (46.0, Weight::Normal, FORTE),
    // O texto das mensagens.
    (26.0, Weight::Normal, FINA),
];
pub(crate) const L52: usize = 0;
pub(crate) const L40: usize = 1;
pub(crate) const F46: usize = 2;
pub(crate) const F38: usize = 3;
pub(crate) const F30: usize = 4;
pub(crate) const F24: usize = 5;
pub(crate) const F21: usize = 6;
pub(crate) const F18: usize = 7;
pub(crate) const N35: usize = 8;
pub(crate) const N29: usize = 9;
pub(crate) const N23: usize = 10;
pub(crate) const S22: usize = 11;
const S17: usize = 12;
pub(crate) const N20: usize = 13;
pub(crate) const R20: usize = 14;
pub(crate) const R26: usize = 15;
pub(crate) const S26: usize = 16;
const ICONE54: usize = 17;
pub(crate) const C60: usize = 18;
pub(crate) const T36: usize = 19;
pub(crate) const T32: usize = 20;
pub(crate) const N18: usize = 21;
pub(crate) const F32: usize = 22;
pub(crate) const F42: usize = 23;
pub(crate) const G32: usize = 24;
pub(crate) const G42: usize = 25;
pub(crate) const C25: usize = 26;
pub(crate) const D80: usize = 27;
pub(crate) const D48: usize = 28;
pub(crate) const M40: usize = 29;
pub(crate) const M32: usize = 30;
pub(crate) const M26: usize = 31;
pub(crate) const M24: usize = 32;
pub(crate) const M48: usize = 33;
pub(crate) const S50: usize = 34;
pub(crate) const G74: usize = 35;
pub(crate) const R46: usize = 36;
pub(crate) const L18: usize = 37;
pub(crate) const N15: usize = 38;
pub(crate) const F60: usize = 39;
const I26: usize = 40;
const I42: usize = 41;
const I88: usize = 42;
pub(crate) const N46: usize = 43;
pub(crate) const F26: usize = 44;

/// Quanto uma letra do tema sobe para as maiúsculas ficarem no meio da linha, onde o console as
/// põe: o meio da caixa da letra fica abaixo delas.
fn acima(k: usize) -> f32 {
    let (px, _, familia) = LETRAS[k];
    if familia == FINA || familia == FORTE { px * 0.062 } else { 0.0 }
}

/// A escala em que o atlas rasteriza as letras do tema: a mesma régua do desenho
/// (1080 de altura), para cada letra cair no pixel da tela como no original. Passando de
/// 4K o atlas não comporta tudo (as letras do resto da tela seguem crescendo): dali em
/// diante uma letra pouco menor que a de 4K é desenhada ampliada.
pub fn escala_das_letras(width: f32, height: f32) -> f32 {
    let s = regua(width, height).s;
    if s > folha::ESCALA_MAX + 0.01 { 1.6 } else { s.max(0.25) }
}

/// Quantas são as letras daqui. As dos temas Xbox 360 (`pano360::LETRAS`) vêm logo depois.
pub(crate) const QUANTAS: usize = LETRAS.len();

/// As letras daqui e as dos temas Xbox 360, na ordem em que entram no atlas.
pub(crate) fn todas_as_letras() -> impl Iterator<Item = (f32, Weight, &'static str)> {
    LETRAS.into_iter().chain(crate::pano360::LETRAS)
}

/// As variantes que o atlas rasteriza, na ordem de `LETRAS`, e depois as do Xbox 360.
pub fn fontes(escala: f32) -> impl Iterator<Item = FontKey> {
    todas_as_letras().map(move |(px, weight, family)| FontKey { px: (px * escala).round().max(1.0) as u32, weight, family: Some(family) })
}

/* ------------------------------------------------------------------ */
/* Cores                                                               */
/* ------------------------------------------------------------------ */

pub(crate) const fn argb(v: u32) -> Color {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, (v >> 24) as f32 / 255.0]
}
const ALTO: Color = argb(0xff090c13);
const PE: Color = argb(0xff181a1e);
pub(crate) const TEXTO: Color = argb(0xfff0f0f0);
pub(crate) const ESCURO: Color = argb(0xff282828);
pub(crate) const BRANCO: Color = [1.0; 4];
pub(crate) const PRETO: Color = [0.0, 0.0, 0.0, 1.0];
/// A pílula parada: vidro claro. Em foco: quase branca, com a letra escura.
const REPOUSO: Color = argb(0x24ffffff);
const ACESO: Color = argb(0xfff0f0f0);
/// O painel que sai por cima das páginas (o menu do perfil, os do centro de controle).
pub(crate) const PAINEL: Color = argb(0xff1f2127);
const CAIXA: Color = argb(0xd0121519);
const LADRILHO: Color = argb(0xcc14161c);
pub(crate) const VERDE: Color = argb(0xff14e07c);
pub(crate) const VERMELHO: Color = argb(0xffe8404a);
pub(crate) const AMARELO: Color = argb(0xffffd24a);
pub(crate) const AZUL: Color = argb(0xff4da8ff);
/// Os nomes de `selos`, que o tema Xbox também usa.
const ONLINE: Color = argb(0xff00ff48);
const AVISO: Color = argb(0xff00a4ff);

/* ------------------------------------------------------------------ */
/* Os troféus                                                          */
/* ------------------------------------------------------------------ */

/// Os troféus da pessoa em todos os jogos: platina, ouro, prata e bronze.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resumo { pub obtidos: u32, pub tacas: [u32; 4] }

/// A taça de uma conquista, pela raridade: até 10% dos jogadores, ouro; até 30%, prata; o
/// resto, bronze. Sem a raridade não há como saber, e ela não ganha taça.
pub(crate) fn taca_de(raridade: Option<f32>) -> Option<usize> {
    match raridade { Some(r) if r < 0.0 => None, Some(r) if r < 10.0 => Some(1), Some(r) if r < 30.0 => Some(2), Some(_) => Some(3), None => None }
}

/// A conta das taças. A platina é o jogo com tudo.
pub fn resumir(p: &crate::perfil::Perfil) -> Resumo {
    let mut tacas = [p.completos() as u32, 0, 0, 0];
    for c in p.jogos.iter().flat_map(|j| j.conquistas.iter()).filter(|c| c.obtida) {
        if let Some(t) = taca_de(c.pct().filter(|r| *r > 0.0)) { tacas[t] += 1; }
    }
    Resumo { obtidos: p.conquistas_obtidas(), tacas }
}

/* ------------------------------------------------------------------ */
/* Estado e tempo                                                      */
/* ------------------------------------------------------------------ */

/// Um tempo que já passou faz muito: o que começa assim está em repouso.
pub(crate) const FAZ_TEMPO: f32 = 99.0;
/// Quanto dura a abertura. Só então a fileira e os botões do alto começam a entrar.
pub(crate) const ABERTURA: f32 = 2.0;

/// As seções da página do jogo.
pub(crate) const S_BOTOES: usize = 0;
pub(crate) const S_MIDIA: usize = 1;
pub(crate) const S_TEXTOS: usize = 2;
pub(crate) const S_CARTOES: usize = 3;

#[derive(Clone, Debug)]
pub struct Estado {
    /// A fileira já recebeu o foco nesta visita ao Início.
    pub entrou: bool,
    /// Página do jogo: 0 os botões, 1 a mídia, 2 os textos, 3 os cartões.
    pub secao: usize,
    /// Página do jogo: a mídia na tela inteira.
    pub zoom: bool,
    /// Página do jogo: 1 o foco no botão dos três pontos, 2 o menu dele aberto.
    pub mais: u8,
    /// Página do jogo: qual cartão, e quais existem (1 os troféus, 2 os amigos).
    pub cartao: usize,
    pub cartoes: std::cell::Cell<u8>,
    /// De que bloco é a página do Início, mesmo com o foco no alto.
    pub(crate) base: usize,
    /// Para onde o foco volta, e em qual jogo: quem saiu da loja volta na loja.
    pub(crate) volta: usize,
    pub(crate) volta_sel: usize,
    /// A aba Mídia: aberta, o bloco dela, os apps (posições em `ui.pc.apps`) e de que lista saíram.
    pub midia: bool,
    pub midia_sel: usize,
    pub midia_apps: Vec<usize>,
    midia_de: u64,
    pub(crate) pediu_apps: bool,
    /// A linha por onde a pessoa anda nos cartões das boas-vindas.
    pub(crate) linha_dos_cartoes: usize,
    /// O jogo do cartão da loja (sai da biblioteca, que a navegação não tem).
    pub loja_em_destaque: Option<u32>,
    /// O disco dos jogos: (livre, total).
    pub disco: Option<(u64, u64)>,
    /// Os troféus, contados numa thread.
    pub resumo: Arc<OnceLock<Resumo>>,
    /// As fotos dos amigos na placa, pelo endereço.
    pub fotos: std::collections::HashMap<String, i32>,
    /// O centro de controle: o botão da barra, o cartão e o painel aberto (ver `ps5_guia.rs`).
    pub controle: crate::ps5_guia::Controle,
    /// O que os painéis dele leem do PC, a fatia da capa do disco que toca, e a janela do jogo
    /// aberto (o Seletor não a repete).
    pub pc: crate::guia_pc::Retrato,
    pub disco_da_musica: i32,
    pub janela_do_jogo: usize,
    /// O perfil está na visão geral, e o cartão dela em foco (ver `ps5_telas.rs`).
    pub perfil_geral: bool,
    pub perfil_sel: usize,
    /// A Game Base (ver `ps5_social.rs`).
    pub social: crate::ps5_social::Estado,
    foco_id: u64,
    pagina_id: u64,
    tela_id: u64,
    ficha_id: (usize, u32),
    /// Segundos desde que o foco, a página e a tela mudaram.
    pub(crate) foco_t: f32,
    pub(crate) pagina_t: f32,
    pub(crate) tela_t: f32,
    pub(crate) intro_t: f32,
    /// Segundos desde que o Início apareceu pela primeira vez: a abertura do tema.
    pub(crate) abertura_t: f32,
    /// Só nas capturas (`--abertura-em`): a abertura parada num instante.
    pub(crate) abertura_fixa: Option<f32>,
    pub(crate) pos: Corrida,
    /// Os cartões das boas-vindas: quanto a página subiu, e quanto correu de lado.
    pub(crate) desce: Corrida,
    pub(crate) lado: Corrida,
    rolagem: Corrida,
    zoom_c: Corrida,
    midia_c: Corrida,
    /// As listas do sistema: as categorias, as linhas e os troféus.
    pub(crate) rola_ajustes: Corrida,
    pub(crate) rola_linhas: Corrida,
    pub(crate) rola_trofeus: Corrida,
    /// O que está aberto nas listas de troféus (ver `ps5_trofeus.rs`).
    pub trofeus: crate::ps5_trofeus::Trofeus,
    /// Segundos desde o primeiro quadro do vídeo de fundo.
    video_t: f32,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            entrou: false, secao: S_BOTOES, zoom: false, mais: 0, cartao: 0, cartoes: Default::default(),
            base: BEMVINDO, volta: NENHUMA, volta_sel: 0,
            midia: false, midia_sel: 0, midia_apps: Vec::new(), midia_de: 0, pediu_apps: false,
            linha_dos_cartoes: 0, loja_em_destaque: None, disco: None, resumo: Default::default(), fotos: Default::default(), controle: Default::default(), pc: Default::default(), disco_da_musica: -1, janela_do_jogo: 0,
            perfil_geral: false, perfil_sel: 0, social: Default::default(),
            foco_id: 0, pagina_id: 0, tela_id: 0, ficha_id: (usize::MAX, 0),
            foco_t: FAZ_TEMPO, pagina_t: FAZ_TEMPO, tela_t: FAZ_TEMPO, intro_t: 0.0,
            abertura_t: 0.0, abertura_fixa: None,
            pos: Corrida::em(1.0), desce: Corrida::em(0.0), lado: Corrida::em(0.0),
            rolagem: Corrida::em(0.0), zoom_c: Corrida::em(0.0), midia_c: Corrida::em(0.0), video_t: 0.0,
            rola_ajustes: Corrida::em(0.0), rola_linhas: Corrida::em(0.0), rola_trofeus: Corrida::em(0.0), trofeus: Default::default(),
        }
    }
}

/// Uma animação do XAML: de um valor a outro num tempo certo.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corrida { de: f32, para: f32, t: f32 }

impl Corrida {
    pub(crate) const fn em(v: f32) -> Self { Corrida { de: v, para: v, t: FAZ_TEMPO } }
    /// Um alvo novo parte de onde a animação está agora.
    pub(crate) fn ir(&mut self, para: f32, dt: f32, dura: f32) -> bool {
        if para != self.para {
            self.de = self.agora(dura);
            self.para = para;
            self.t = 0.0;
        } else {
            self.t = (self.t + dt).min(FAZ_TEMPO);
        }
        self.t < dura
    }
    pub(crate) fn agora(&self, dura: f32) -> f32 { mix(self.de, self.para, seno(self.t / dura)) }
}

/// `SineEase EaseInOut`.
pub(crate) fn seno(x: f32) -> f32 {
    0.5 - 0.5 * (x.clamp(0.0, 1.0) * std::f32::consts::PI).cos()
}
/// `SineEase EaseIn`.
pub(crate) fn seno_entrando(x: f32) -> f32 {
    1.0 - (x.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()
}
/// De 0 a 1, começando em `em` e durando `dura`.
pub(crate) fn trecho(t: f32, em: f32, dura: f32) -> f32 {
    ((t - em) / dura).clamp(0.0, 1.0)
}

pub(crate) const ANDAR: f32 = 0.10;
pub(crate) const ROLAR: f32 = 0.30;
pub(crate) const ACENDER: f32 = 0.20;

pub(crate) fn mistura(partes: &[u64]) -> u64 {
    partes.iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ p).wrapping_mul(0x100_0000_01b3))
}

/// Onde o foco está, num número: muda quando o foco muda de lugar (o anel recomeça, e o
/// `navigation.wav` toca).
pub fn foco_do_som(ui: &UiState) -> u64 {
    let e = &ui.ps5;
    mistura(&[ui.screen as u64, ui.console.row as u64, ui.console.selected as u64, ui.detail_action as u64, e.secao as u64, ui.selected as u64,
        e.mais as u64, e.cartao as u64, e.midia as u64, ui.achievement_row as u64, ui.settings_focus as u64, e.controle.foco(), ui.settings_section as u64, ui.settings_action as u64,
        crate::ps5_teclado::foco(ui), crate::ps5_social::foco(ui), e.trofeus.foco(), ui.perfil.aba as u64, ui.perfil.jogo.map_or(0, |j| j as u64 + 1), ui.perfil.sel[ui.perfil.aba.min(2)] as u64, ui.perfil.sel_conquista as u64, e.perfil_sel as u64, ui.download_sel as u64,
        match ui.focus { Focus::Grid => 0, Focus::Header(i) => 100 + i as u64, Focus::Sources(i) => 200 + i as u64, Focus::Modes(i) => 300 + i as u64, Focus::Search => 400 }])
}

/// Sem abertura (a opção desligada, os testes): o Início já começa entrando.
pub fn pular_abertura(ui: &mut UiState) {
    ui.ps5.abertura_t = FAZ_TEMPO;
}

/// Só nas capturas: a abertura parada em `t` segundos.
pub fn congelar_abertura(ui: &mut UiState, t: f32) {
    ui.ps5.abertura_fixa = Some(t);
}

/// A aba Mídia guarda posições na lista de apps: lista nova, posições novas. Antes de navegar
/// também, porque a lista chega da thread no meio do quadro, e o A abria a posição da anterior.
pub(crate) fn conferir_midia(ui: &mut UiState) {
    let lista = mistura(&[ui.pc.apps.len() as u64, ui.pc.apps.as_ptr() as u64]);
    if ui.ps5.midia_de == lista { return; }
    ui.ps5.midia_de = lista;
    ui.ps5.midia_apps = crate::ps5_inicio::apps_de_midia(&ui.pc.apps);
    ui.ps5.midia_sel = ui.ps5.midia_sel.min(ui.ps5.midia_apps.len());
    if ui.screen == Screen::Console && ui.console.page == Page::Home && ui.console.row == MIDIA { ui.console.selected = ui.ps5.midia_sel; }
}

/// Avança os tempos do tema. Devolve se alguma animação ainda está no meio (a volta do anel
/// não conta: ela não acaba nunca, ver `vivo`).
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    let reduzido = ui.motion.reduced;
    let (tela, linha, sel) = (ui.screen, ui.console.row, ui.console.selected);
    let no_inicio = tela == Screen::Console && ui.console.page == Page::Home;
    let foco = foco_do_som(ui);
    let ficha = (ui.detail, ui.detail_appid);
    let n = ui.home_count;
    let video = no_inicio && ui.media_ready;
    conferir_midia(ui);
    crate::ps5_guia::chegar(ui);
    crate::ps5_teclado::chegar(ui);
    let coluna = crate::ps5_inicio::coluna_do_cartao(sel);
    let secoes = layout::SettingsSection::ALL;
    let secao = secoes[ui.settings_section.min(secoes.len() - 1)];
    use crate::ps5_console::{janela, CATEGORIAS, LINHAS};
    let nos_trofeus = crate::ps5_trofeus::animar(ui, dt) | crate::ps5_social::animar(ui, dt);
    let listas = [
        janela(ui.settings_section, CATEGORIAS, secoes.len()),
        if tela == Screen::Settings { janela(ui.settings_action, LINHAS, crate::settings_screen::action_count(secao, ui)) } else { crate::ps5_telas::rolagem(ui).unwrap_or(0.0) },
        crate::ps5_trofeus::rolagem(ui, ui.ps5.rola_trofeus.para),
    ];
    let tem_midia = ui.media_count > 0;
    let pagina_da_tela = crate::ps5_telas::pagina(ui);
    let e = &mut ui.ps5;
    e.video_t = if video { e.video_t + dt } else { 0.0 };
    let jogo = if !no_inicio { e.volta_sel } else if linha == FILEIRA { sel } else { ui.console.pick };
    if no_inicio {
        e.base = match linha { FILEIRA | BOTOES | OPCOES => FILEIRA, LOJA => LOJA, MAIS => MAIS, BEMVINDO | WIDGETS => BEMVINDO, _ => e.base };
        if n == 0 && e.base == FILEIRA { e.base = BEMVINDO; }
        if e.entrou { (e.volta, e.volta_sel) = (e.base, jogo); }
    }
    let alvo = match e.base { LOJA => 0.0, BEMVINDO => 1.0, MAIS => (n + JOGO_0) as f32, _ => (jogo.min(n.saturating_sub(1)) + JOGO_0) as f32 };
    let nos_cartoes = no_inicio && linha == WIDGETS;
    let desce = nos_cartoes as u8 as f32;
    let lado = if nos_cartoes && coluna == 3 { 528.0 } else { 0.0 };
    if tela == Screen::Detail && ficha != e.ficha_id {
        e.ficha_id = ficha;
        (e.secao, e.zoom, e.mais, e.cartao) = (S_BOTOES, false, 0, 0);
        e.rolagem = Corrida::em(0.0);
        e.zoom_c = Corrida::em(0.0);
        e.midia_c = Corrida::em(0.0);
    }
    let rola = match e.secao { S_MIDIA => 330.0, S_TEXTOS => if tem_midia { 880.0 } else { 540.0 }, _ => 0.0 };
    let zoom = e.zoom as u8 as f32;
    let midia = (e.secao == S_MIDIA) as u8 as f32;
    if reduzido {
        (e.foco_t, e.pagina_t, e.tela_t, e.intro_t) = (FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO);
        e.abertura_t = FAZ_TEMPO;
    }
    // A captura de um instante: a abertura e, depois dela, a entrada da fileira.
    if let Some(t) = e.abertura_fixa {
        (e.abertura_t, e.intro_t) = (t, (t - ABERTURA).max(0.0));
    }
    if reduzido {
        for (c, v) in [(&mut e.pos, alvo), (&mut e.rolagem, rola), (&mut e.zoom_c, zoom), (&mut e.midia_c, midia), (&mut e.desce, desce), (&mut e.lado, lado),
            (&mut e.rola_ajustes, listas[0]), (&mut e.rola_linhas, listas[1]), (&mut e.rola_trofeus, listas[2])] { *c = Corrida::em(v); }
        (e.foco_id, e.tela_id) = (foco, tela as u64);
        crate::ps5_guia::animar(ui, dt);
        return false;
    }
    // O anel conta em laço: o relógio dele volta antes de perder a precisão.
    let soma = |t: &mut f32, id: &mut u64, novo: u64| {
        if *id != novo { *id = novo; *t = 0.0; } else { *t += dt; }
    };
    soma(&mut e.foco_t, &mut e.foco_id, foco);
    // Volta de 495 em 495: o múltiplo do laço do anel (15), da luz da linha (5,5) e da capa (4,5).
    if e.foco_t > 540.0 { e.foco_t -= 495.0; }
    let pagina = if no_inicio { mistura(&[e.base as u64, ui.home_feature as u64, e.midia as u64, (e.midia as usize * e.midia_sel) as u64]) } else { e.pagina_id };
    soma(&mut e.pagina_t, &mut e.pagina_id, pagina);
    // O centro de controle abre por cima do Início: é outra tela para o tempo dela.
    let tela = mistura(&[tela as u64, (ui.screen == Screen::Console && !no_inicio) as u64, pagina_da_tela]);
    soma(&mut e.tela_t, &mut e.tela_id, tela);
    // Outra tela, outra lista: ela já abre no lugar, sem correr de onde a anterior estava.
    if e.tela_t == 0.0 { e.rola_linhas = Corrida::em(listas[1]); e.rola_trofeus = Corrida::em(listas[2]); }
    e.pagina_t = e.pagina_t.min(FAZ_TEMPO);
    e.tela_t = e.tela_t.min(FAZ_TEMPO);
    if no_inicio && e.abertura_fixa.is_none() {
        e.abertura_t = (e.abertura_t + dt).min(FAZ_TEMPO);
        if e.abertura_t >= ABERTURA { e.intro_t = (e.intro_t + dt).min(FAZ_TEMPO); }
    }
    let mut anda = e.pos.ir(alvo, dt, ANDAR);
    anda |= e.rolagem.ir(rola, dt, ROLAR);
    anda |= e.zoom_c.ir(zoom, dt, ACENDER);
    anda |= e.midia_c.ir(midia, dt, ACENDER);
    anda |= e.desce.ir(desce, dt, ROLAR);
    anda |= e.lado.ir(lado, dt, ROLAR);
    anda |= e.rola_ajustes.ir(listas[0], dt, ROLAR);
    anda |= e.rola_linhas.ir(listas[1], dt, ROLAR);
    anda |= e.rola_trofeus.ir(listas[2], dt, ROLAR);
    anda |= e.foco_t < 1.0 || e.pagina_t < 1.3 || e.tela_t < 0.6 || (no_inicio && (e.abertura_t < ABERTURA || e.intro_t < 3.0));
    anda | nos_trofeus | crate::ps5_guia::animar(ui, dt)
}

/// A página do Início é a de um jogo, e a abertura já passou: o vídeo de fundo pode tocar.
pub fn pede_video(ui: &UiState) -> bool {
    use crate::temas::VideoFundo;
    ui.tema == crate::temas::Tema::Ps5ish && ui.screen == Screen::Console && ui.console.page == Page::Home
        && ui.ps5.base == FILEIRA && !ui.ps5.midia && ui.ps5.abertura_t >= ABERTURA
        && match ui.ps5_video { VideoFundo::Nenhum => false, VideoFundo::Micro => true, VideoFundo::Trailer => !ui.ps5_video_parado }
}

/// Quanto do vídeo de fundo aparece. O micro trailer segue o `VideoBackground` do original:
/// acende em 0,5 s, apaga aos 11,5 s e deixa a arte seis segundos, em laço.
pub(crate) fn video_aparece(qual: crate::temas::VideoFundo, t: f32) -> f32 {
    use crate::temas::VideoFundo;
    match qual {
        VideoFundo::Nenhum => 0.0,
        VideoFundo::Micro => { let t = t % 18.0; trecho(t, 0.0, 0.5) * (1.0 - trecho(t, 11.5, 0.5)) }
        VideoFundo::Trailer => trecho(t, 0.0, 0.5),
    }
}

/// As posições da grade de que vale ter a capa quadrada: as fileiras à vista e uma de folga.
pub fn grade_perto(ui: &UiState, w: f32, h: f32, total: usize) -> std::ops::Range<usize> {
    let r = regua(w, h);
    let g = Medidas::de(r.w);
    let vista = ui.scroll / r.s;
    let a = (((vista - GRADE_Y) / g.passo).floor() as i32 - 1).max(0) as usize * 5;
    let z = ((vista + r.h - GRADE_Y) / g.passo).ceil().max(0.0) as usize * 5 + 5;
    a.min(total)..z.min(total)
}

/// Há um anel girando na tela: o laço pede um quadro de tempos em tempos mesmo parado.
pub fn vivo(ui: &UiState) -> bool {
    ui.tema == crate::temas::Tema::Ps5ish && !ui.motion.reduced && if ui.keyboard.as_ref().is_some_and(|b| !b.fisico) { true } else { match ui.screen {
        Screen::Console => matches!(ui.console.page, Page::Home | Page::Quick | Page::Power | Page::Confirm(_) | Page::Achievements | Page::Tarefas | Page::Apps),
        Screen::Perfil | Screen::Downloads => ui.keyboard.is_none(),
        Screen::Library => ui.keyboard.is_none() && !ui.seletor_console,
        Screen::Detail => !ui.download_sheet && !ui.jogo_ajustes,
        Screen::Settings => ui.keyboard.is_none(),
        Screen::Social => ui.keyboard.is_none() && ui.social.visor.is_none(),
        _ => false,
    } }
}

/* ------------------------------------------------------------------ */
/* Navegação da página do jogo                                         */
/* ------------------------------------------------------------------ */

/// Os direcionais na página do jogo, fora da lista de troféus. `true`: o gesto foi daqui.
/// `false` com o A: a ação é a de `detail_action`, pelo caminho de sempre.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool) -> bool {
    let acoes = layout::DetailAction::da_ficha(ui);
    let tem_midia = ui.media_count > 0;
    let cartoes = ui.ps5.cartoes.get();
    let e = &mut ui.ps5;
    // O menu dos três pontos: só para cima e para baixo, e o A escolhe.
    if e.mais == 2 {
        let antes = ui.detail_action;
        ui.detail_action = ui.detail_action.clamp(1, acoes.len() - 1).saturating_add(baixo as usize).min(acoes.len() - 1).saturating_sub(cima as usize).max(1);
        if ui.detail_action != antes { ui.apagar_armado = false; }
        if !aceitar || esquerda + direita > 0 { return true; }
        // Apagar pede dois toques: o menu fica aberto no primeiro.
        if acoes[ui.detail_action] != layout::DetailAction::Delete || ui.apagar_armado { e.mais = 1; }
        return false;
    }
    for _ in 0..baixo {
        e.secao = match e.secao { S_BOTOES if cartoes != 0 => S_CARTOES, S_BOTOES | S_CARTOES if tem_midia => S_MIDIA, _ => S_TEXTOS };
    }
    for _ in 0..cima {
        e.secao = match e.secao { S_TEXTOS if tem_midia => S_MIDIA, S_TEXTOS | S_MIDIA if cartoes != 0 => S_CARTOES, _ => S_BOTOES };
    }
    if e.secao != S_MIDIA { e.zoom = false; }
    if e.secao != S_BOTOES { e.mais = 0; }
    match e.secao {
        S_BOTOES => {
            if direita > 0 { e.mais = 1; }
            if esquerda > 0 { e.mais = 0; }
            if e.mais == 1 {
                if aceitar { (e.mais, ui.detail_action) = (2, 1); }
                return true;
            }
            ui.detail_action = 0;
            !aceitar || cima + baixo > 0
        }
        S_CARTOES => {
            let ultimo = cartoes.count_ones() as usize - (cartoes != 0) as usize;
            e.cartao = e.cartao.saturating_add(direita as usize).min(ultimo).saturating_sub(esquerda as usize);
            if aceitar && cartoes != 0 {
                if e.cartao == 0 && cartoes & 1 != 0 {
                    (ui.detail_tab, ui.achievement_row) = (1, 0);
                } else {
                    ui.social.voltar = Some((Screen::Detail, Page::Home));
                    ui.screen = Screen::Social;
                }
            }
            true
        }
        S_MIDIA => {
            let n = ui.media_count.max(1);
            ui.media_index = (ui.media_index + direita as usize + n - (esquerda as usize % n)) % n;
            if aceitar { e.zoom = !e.zoom; }
            true
        }
        _ => true,
    }
}

/// O B na página do jogo: fecha a mídia inteira e o menu dos três pontos antes de sair.
pub fn voltar_na_ficha(ui: &mut UiState) -> bool {
    if ui.ps5.zoom { ui.ps5.zoom = false; return true; }
    if ui.ps5.mais == 2 { (ui.ps5.mais, ui.detail_action, ui.apagar_armado) = (1, 0, false); return true; }
    false
}

/* ------------------------------------------------------------------ */
/* Peças                                                               */
/* ------------------------------------------------------------------ */

/// A régua do original: 1080 de altura, com a largura que a tela tiver.
#[derive(Clone, Copy)]
pub(crate) struct Regua { pub(crate) s: f32, pub(crate) w: f32, pub(crate) h: f32 }

pub(crate) fn regua(width: f32, height: f32) -> Regua {
    let s = (width / 1920.0).min(height / 1080.0);
    Regua { s, w: width / s, h: height / s }
}

/// O que todo desenho daqui precisa, com as contas na régua do original.
pub(crate) struct Tela<'a, 'b, 'c> {
    pub(crate) list: &'a mut QuadList<'b>,
    pub(crate) atlas: &'c Atlas,
    pub(crate) fonts: &'c Fonts,
    pub(crate) ui: &'c UiState,
    pub(crate) r: Regua,
}

impl<'c> Tela<'_, '_, 'c> {
    pub(crate) fn letra(&self, k: usize) -> &'c Font { self.atlas.font(self.fonts.ps5 + k) }
    /// Quanto a letra do atlas é ampliada na tela: 1 até 4K (`escala_das_letras`).
    fn amplia(&self) -> f32 { self.r.s / self.fonts.ps5_escala.max(0.01) }
    pub(crate) fn mede(&self, k: usize, t: &str) -> f32 { self.letra(k).measure(t) / self.fonts.ps5_escala }
    pub(crate) fn alto(&self, k: usize) -> f32 { self.letra(k).line_height / self.fonts.ps5_escala }
    /// As linhas de `t` em `largura` da régua.
    pub(crate) fn quebra(&self, k: usize, t: &str, largura: f32, max: usize) -> Vec<String> {
        self.letra(k).wrap(t, largura * self.fonts.ps5_escala, max)
    }

    pub(crate) fn ret(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, cor: Color) {
        let s = self.r.s;
        self.list.rect(x * s, y * s, w * s, h * s, cor, raio * s);
    }
    /// Uma linha centrada em `cy`. Devolve a largura.
    pub(crate) fn diz(&mut self, k: usize, x: f32, cy: f32, t: &str, cor: Color) -> f32 {
        let (f, s, a) = (self.letra(k), self.r.s, self.amplia());
        let (x, y) = ((x * s).round(), ((cy - acima(k)) * s - f.line_height * a * 0.5).round());
        if a == 1.0 { self.list.text(f, x, y, t, cor); } else { self.list.text_scaled(f, x, y, t, cor, a); }
        self.mede(k, t)
    }
    /// Idem, com a letra em `px`: o cartão que cresce leva o número junto. Devolve a largura.
    pub(crate) fn diz_no_tamanho(&mut self, k: usize, px: f32, x: f32, cy: f32, t: &str, cor: Color) -> f32 {
        let (f, s) = (self.letra(k), self.r.s);
        let (cheia, _, _) = LETRAS[k];
        let a = self.amplia() * px / cheia;
        let largo = self.mede(k, t) * px / cheia;
        self.list.text_scaled(f, x * s, (cy - acima(k) * px / cheia) * s - f.line_height * a * 0.5, t, cor, a);
        largo
    }
    /// Idem, com reticências em `max`.
    pub(crate) fn diz_ate(&mut self, k: usize, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
        let (f, s, a) = (self.letra(k), self.r.s, self.amplia());
        let (x, y) = ((x * s).round(), ((cy - acima(k)) * s - f.line_height * a * 0.5).round());
        if a == 1.0 {
            text(self.list, f, x, y, t, max * s, cor);
        } else {
            // O mesmo corte de `console_layout::text`, medido na letra do atlas.
            let limite = max * self.fonts.ps5_escala;
            let mut fim = t.len();
            let mut largura = f.measure(t);
            if largura > limite {
                let reticencias = f.glyph('…').advance;
                (fim, largura) = (0, 0.0);
                for (i, c) in t.char_indices() {
                    let passo = f.glyph(c).advance;
                    if largura + passo + reticencias > limite { break; }
                    largura += passo;
                    fim = i + c.len_utf8();
                }
                self.list.text_scaled(f, x + largura * a, y, "…", cor, a);
            }
            self.list.text_scaled(f, x, y, &t[..fim], cor, a);
        }
        self.mede(k, t).min(max)
    }
    pub(crate) fn simbolo(&mut self, g: char, cx: f32, cy: f32, d: f32, cor: Color) {
        let s = self.r.s;
        let f = if d > 36.0 { self.letra(ICONE54) } else { self.atlas.font(self.fonts.system_icons) };
        symbol(self.list, f, g, (cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, cor);
    }
    /// Uma capa em pé pela fatia dela na placa, cortada igual em cima e embaixo.
    pub(crate) fn capa_da_fatia(&mut self, fatia: i32, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        let s = self.r.s;
        self.list.cover_fill_em(x * s, y * s, w * s, h * s, fatia as u32, raio * s, 0.5);
    }
    pub(crate) fn capa(&mut self, lib: &Library, i: usize, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        let s = self.r.s;
        if let Some(&fatia) = self.ui.ps5_capas.get(&(i as u32)) {
            // A capa quadrada: o quadrado está no meio da altura, e o corte pega só ele.
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, fatia as u32, raio * s, 0.5);
        } else if lib.cover[i] >= 0 {
            // `Stretch="UniformToFill"`: a capa vertical cortada igual em cima e embaixo.
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, raio * s, 0.5);
        } else {
            let f = self.letra(if w > 200.0 { S22 } else { S17 });
            crate::library_screen::capa_sem_arte(self.list, f, lib.title(i), x * s, y * s, w * s, h * s, raio * s, s * (w / 200.0).min(1.0));
        }
    }

    /// Uma imagem do tema com o canto em (x, y), no tamanho `w`×`h` da régua. No tamanho em
    /// que a folha foi montada, cada pixel dela cai num pixel da tela; noutro (o bloco que
    /// cresce no foco), a placa amplia. Sem a folha na placa ainda, não desenha nada.
    pub(crate) fn img(&mut self, i: Img, x: f32, y: f32, w: f32, h: f32, opacidade: f32) {
        let Some(onde) = self.ui.ps5_folha.as_ref() else { return };
        let l = onde.img[i as usize];
        let s = self.r.s;
        let exato = (w * s - l.px[0]).abs() < 0.75 && (h * s - l.px[1]).abs() < 0.75;
        if exato {
            self.list.folha((x * s).round(), (y * s).round(), l.px[0], l.px[1], l.uv, opacidade);
        } else {
            self.list.folha(x * s, y * s, w * s, h * s, l.uv, opacidade);
        }
    }
    /// Uma das fotos do tema como o original a põe: 2580 de largura esticados na altura da
    /// tela (`Stretch="Fill"`), no meio dela.
    pub(crate) fn foto(&mut self, uv: [f32; 4], opacidade: f32) {
        let s = self.r.s;
        let fw = folha::FOTO_LARGURA;
        self.list.folha((self.r.w - fw) * 0.5 * s, 0.0, fw * s, self.r.h * s, uv, opacidade);
    }
    /// A foto de fundo da grade, com a mesma vinheta por cima.
    pub(crate) fn fundo_da_grade(&mut self, opacidade: f32) {
        let Some(uv) = self.ui.ps5_folha.as_ref().map(|o| o.fundo) else { return };
        self.foto(uv, opacidade);
        self.list.vinheta(self.r.w * self.r.s, self.r.h * self.r.s, opacidade);
    }
    /// Um ícone do tema (`ps5_icones`), centrado, com `d` de lado.
    pub(crate) fn icone(&mut self, g: char, cx: f32, cy: f32, d: f32, cor: Color) {
        let s = self.r.s;
        let f = self.letra(if d > 58.0 { I88 } else if d > 32.0 { I42 } else { I26 });
        symbol(self.list, f, g, (cx - d * 0.5) * s, (cy - d * 0.5) * s, d * s, cor);
    }

    /// O anel em volta do foco: branco e fino, com a luz girando nele. Aparece crescendo de
    /// dentro para fora e dá uma volta a cada quatro segundos.
    pub(crate) fn anel(&mut self, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32, traco: f32) {
        let (t, s, parado) = (self.ui.ps5.foco_t, self.r.s, self.ui.motion.reduced);
        let f = folga * trecho(t, 0.0, 0.3);
        self.list.anel((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, raio * s, traco * s, if parado { 2.0 } else { t }, trecho(t, 0.1, 0.3));
    }
    /// A luz que varre a capa em foco a cada 4,5 s.
    pub(crate) fn clarao(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        if self.ui.motion.reduced { return; }
        let t = self.ui.ps5.foco_t % 4.5;
        let s = self.r.s;
        self.list.clarao(x * s, y * s, w * s, h * s, raio * s, trecho(t, 0.0, 0.6), 0.25 * (1.0 - trecho(t, 0.6, 0.3)));
    }

    /// O botão grande: vidro em repouso, claro com a letra escura no foco.
    pub(crate) fn pilula(&mut self, x: f32, y: f32, rotulo: &str, foco: bool) -> f32 {
        let tw = self.mede(N29, rotulo);
        let w = (tw + 96.0).max(332.0);
        self.ret(x, y, w, 72.0, 36.0, if foco { ACESO } else { REPOUSO });
        self.diz(N29, x + (w - tw) * 0.5, y + 36.0, rotulo, if foco { ESCURO } else { BRANCO });
        if foco { self.anel(x, y, w, 72.0, 8.0, 44.0, 3.0); }
        w
    }
    /// O botão redondo com um ícone, e o nome embaixo quando em foco.
    pub(crate) fn bola(&mut self, x: f32, y: f32, d: f32, g: char, nome: &str, foco: bool) {
        self.ret(x, y, d, d, d * 0.5, if foco { ACESO } else { REPOUSO });
        self.icone(g, x + d * 0.5, y + d * 0.5, d * 0.5, if foco { ESCURO } else { BRANCO });
        if foco {
            self.anel(x, y, d, d, 8.0, d * 0.5 + 8.0, 3.0);
            if !nome.is_empty() {
                let tw = self.mede(F21, nome);
                self.diz(F21, x + (d - tw) * 0.5, y + d + 26.0, nome, TEXTO);
            }
        }
    }

    /// A etiqueta branca de onde o jogo é, do jeito da "PS5" do console. Devolve a largura.
    pub(crate) fn etiqueta(&mut self, fonte: Source, x: f32, cy: f32, alto: f32) -> f32 {
        let nome = match fonte { Source::Steam => "STEAM", Source::Xbox => "XBOX", Source::Classics => "RETRO", Source::Catalogue => "PC", Source::Recomp => "RECOMP", Source::Local => "PC" };
        let k = if alto > 28.0 { L18 } else { N15 };
        let w = (self.mede(k, nome) + alto * 0.8).max(alto * 2.35);
        self.ret(x, cy - alto * 0.5, w, alto, 4.0, BRANCO);
        let tw = self.mede(k, nome);
        self.diz(k, x + (w - tw) * 0.5, cy, nome, argb(0xff101216));
        w
    }
    /// A etiqueta e o nome do jogo, na linha de `cy`.
    pub(crate) fn nome_com_etiqueta(&mut self, lib: &Library, i: usize, x: f32, cy: f32, max: f32) {
        let w = self.etiqueta(lib.source[i], x, cy - 1.0, 32.0);
        self.diz_ate(F30, x + w + 9.0, cy, lib.title(i), max - w, TEXTO);
    }
    /// O preço do jogo do catálogo, com o desconto na etiqueta e o cheio apagado ao lado; o
    /// que a pessoa já tem diz isso.
    pub(crate) fn preco_ou_posse(&mut self, lib: &Library, i: usize, x: f32, cy: f32, max: f32) {
        let ui = self.ui;
        if lib.source[i] != Source::Catalogue {
            self.diz(L18, x, cy, if lib.instalado(i) { "Instalado" } else { "Na biblioteca" }, BRANCO);
            return;
        }
        let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| !p.agora.is_empty()) else { return };
        let mut px = x;
        if !p.desconto.is_empty() {
            let dw = self.mede(N15, &p.desconto) + 14.0;
            self.ret(px, cy - 11.0, dw, 22.0, 2.0, BRANCO);
            self.diz(N15, px + 7.0, cy, &p.desconto, argb(0xff101216));
            px += dw + 8.0;
        }
        px += self.diz_ate(L18, px, cy, &p.agora, x + max - px, BRANCO) + 8.0;
        if !p.antes.is_empty() && px + self.mede(F18, &p.antes) < x + max {
            let aw = self.diz(F18, px, cy, &p.antes, alpha(TEXTO, 0.45));
            self.ret(px - 1.0, cy, aw + 2.0, 1.5, 0.0, alpha(TEXTO, 0.45));
        }
    }

    /// Uma taça, centrada, no tamanho das listas.
    pub(crate) fn taca(&mut self, i: Img, cx: f32, cy: f32, opacidade: f32) {
        let (w, h) = folha::tamanho(i);
        let k = 1.25;
        self.img(i, cx - w * k * 0.5, cy - h * k * 0.5, w * k, h * k, opacidade);
    }
    /// Platina, ouro, prata e bronze, cada taça com o número, a cada `passo`.
    pub(crate) fn quatro_tacas(&mut self, cx: f32, cy: f32, passo: f32, tacas: [u32; 4], no_jogo: bool) {
        for (n, (i, quantas)) in [Img::Platina, Img::Ouro, Img::Prata, Img::Bronze].into_iter().zip(tacas).enumerate() {
            let x = cx + n as f32 * passo;
            let (w, h) = folha::tamanho(i);
            self.img(i, x - w * 0.5, cy - h * 0.5, w, h, 1.0);
            // No cartão do jogo o número é cinza e fica ao pé da taça; no das boas-vindas, branco e no meio.
            let (dx, dy, cor) = if no_jogo { (20.0, 8.0, alpha(TEXTO, 0.68)) } else { (24.0, 1.0, BRANCO) };
            self.diz(N20, x + dx, cy + dy, &milhar(quantas), cor);
        }
    }

    /// O logotipo do jogo; sem ele, o nome, no mesmo lugar e apoiado na mesma linha.
    pub(crate) fn marca(&mut self, titulo: &str, x: f32, pe: f32) {
        let (ui, s) = (self.ui, self.r.s);
        if ui.logo_de != 0 && ui.logo_de == ui.home_appid {
            let (w, h) = (crate::logo_jogo::W as f32 * 0.5, crate::logo_jogo::H as f32 * 0.5);
            let k = 500.0 / w;
            self.list.logotipo(x * s, (pe - h * k) * s, w * k * s, h * k * s, 1.0);
        } else if ui.home_appid == 0 || ui.logo_falta == ui.home_appid {
            let linhas = self.quebra(F60, titulo, 900.0, 2);
            for (n, l) in linhas.iter().enumerate() {
                self.diz(F60, x, pe - 72.0 * (linhas.len() - n) as f32 + 36.0, l, BRANCO);
            }
        }
    }

    /// Um botão do alto da tela: só o ícone; em foco, no disco branco com o nome embaixo.
    pub(crate) fn botao_do_alto(&mut self, g: char, cx: f32, cy: f32, nome: &str, foco: bool) {
        if foco {
            self.ret(cx - 30.0, cy - 30.0, 60.0, 60.0, 30.0, BRANCO);
            self.anel(cx - 30.0, cy - 30.0, 60.0, 60.0, 5.0, 36.0, 3.0);
            let tw = self.mede(F21, nome);
            self.diz(F21, cx - tw * 0.5, cy + 53.0, nome, TEXTO);
        }
        self.icone(g, cx, cy, 34.0, if foco { ESCURO } else { BRANCO });
    }
    pub(crate) fn minha_foto(&mut self, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        let foto = self.ui.avatar;
        if foto >= 0 {
            self.list.icon(x * s, y * s, d * s, d * s, foto as u32, d * 0.5 * s);
        } else {
            self.ret(x, y, d, d, d * 0.5, argb(0xff2f6fd0));
            self.icone(ic::ROSTO, x + d * 0.5, y + d * 0.5, d * 0.72, BRANCO);
        }
    }
    pub(crate) fn foto_do_amigo(&mut self, foto: &str, nome: &str, x: f32, y: f32, d: f32) {
        let s = self.r.s;
        if let Some(&f) = self.ui.ps5.fotos.get(foto).filter(|f| **f >= 0) {
            self.list.icon(x * s, y * s, d * s, d * s, f as u32, d * 0.5 * s);
        } else {
            self.ret(x, y, d, d, d * 0.5, argb(0xff3a4150));
            let letra: String = nome.chars().take(1).flat_map(char::to_uppercase).collect();
            let k = if d > 60.0 { N29 } else { N20 };
            let w = self.mede(k, &letra);
            self.diz(k, x + (d - w) * 0.5, y + d * 0.5, &letra, BRANCO);
        }
    }
    /// A bolinha da conta: verde de conectado, azul com download andando.
    pub(crate) fn bolinha_da_conta(&mut self, cx: f32, cy: f32) {
        let baixando = self.ui.downloads_ativos > 0;
        if !baixando && self.ui.gamertag.is_none() { return; }
        self.ret(cx - 8.5, cy - 8.5, 17.0, 17.0, 8.5, argb(0xff15171c));
        self.ret(cx - 5.5, cy - 5.5, 11.0, 11.0, 5.5, if baixando { AZUL } else { VERDE });
    }
    pub(crate) fn hora(&mut self) {
        let hora = self.ui.console_clock.clone();
        let hw = self.mede(F38, &hora);
        self.diz(F38, self.r.w - 86.0 - hw, 63.0, &hora, BRANCO);
    }

    /// A placa escura de um bloco sem capa.
    pub(crate) fn fundo_da_placa(&mut self, x: f32, y: f32, d: f32) {
        self.ret(x, y, d, d, d * 25.0 / 168.0, LADRILHO);
    }
    pub(crate) fn placa(&mut self, g: char, x: f32, y: f32, d: f32) {
        self.fundo_da_placa(x, y, d);
        self.icone(g, x + d * 0.5, y + d * 0.5, d * 0.52, BRANCO);
    }
    pub(crate) fn placa_da_loja(&mut self, x: f32, y: f32, d: f32) {
        self.fundo_da_placa(x, y, d);
        let i = if d > 136.0 { Img::Loja168 } else { Img::Loja105 };
        let (w, h) = folha::tamanho(i);
        self.img(i, x, y, d, d * h / w, 1.0);
    }

    /// O anel do foco nos cartões e nos painéis do sistema: espera 0,2 s e chega encolhendo de
    /// `vem` pixels para fora até o lugar; saindo o foco, some na hora.
    pub(crate) fn anel_do_guia(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32, vem: f32) {
        let (t, s, parado) = (self.ui.ps5.foco_t, self.r.s, self.ui.motion.reduced);
        let p = if parado { 1.0 } else { 1.0 - (-(t - 0.2).max(0.0) / RAPIDO).exp() };
        let f = vem * (1.0 - p);
        self.list.anel((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, (raio + f) * s, 3.0 * s, if parado { 2.0 } else { t }, p);
    }
    /// A luz que desce pela peça em foco: a primeira vez 1,4 s depois de o foco chegar, e daí
    /// em diante a cada 5,5 s.
    pub(crate) fn varrida(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        if self.ui.motion.reduced { return; }
        let t = self.ui.ps5.foco_t % 5.5 - 1.4;
        if t.abs() > 1.4 { return; }
        let s = self.r.s;
        self.list.varrida(x * s, y * s, w * s, h * s, raio * s, t, s);
    }
    /// O corpo de um painel ou cartão do sistema: escuro, um pouco mais claro no canto de
    /// baixo à esquerda.
    pub(crate) fn corpo(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        let s = self.r.s;
        self.list.canto_claro(x * s, y * s, w * s, h * s, argb(0xff14181c), argb(0xff28292d), raio * s);
    }

    /// O painel do sistema (o menu da foto, os do centro de controle), nas medidas do console:
    /// o título de 78, linhas de 98 com o ícone à esquerda e o valor à direita, seções com o
    /// nome em cima, e a linha em foco com a moldura por dentro do painel. Passando de
    /// `p.max`, ele rola. Devolve o topo e a altura dele, e os da linha em foco (para o menu ao
    /// lado dela).
    pub(crate) fn painel(&mut self, p: Painel, ir: fn(&mut UiState, usize)) -> [f32; 4] {
        let s = self.r.s;
        let (x, w) = (p.x, p.w);
        let topo = if p.titulo.is_empty() { 12.0 } else { 78.0 };
        // Onde cada linha começa e quanto mede, contando do alto do painel.
        let mut pos = Vec::with_capacity(p.linhas.len());
        let mut em = topo;
        for (n, l) in p.linhas.iter().enumerate() {
            if !l.secao.is_empty() { em += if n == 0 { 42.0 } else { 67.0 }; }
            let texto = if n == p.sel && !l.explica.is_empty() { self.quebra(F24, &l.explica, w - 124.0, 4) } else { Vec::new() };
            let alto = if !texto.is_empty() { 141.0 + 34.0 * (texto.len() - 1) as f32 } else if l.alta { 130.0 } else { 98.0 };
            pos.push((em, alto, texto));
            em += alto;
        }
        let total = em + 16.0;
        let h = total.min(p.max);
        let y = match p.onde { Onde::Topo(y) => y, Onde::Pe(pe) => pe - h };
        self.corpo(x, y, w, h, 10.0);
        if !p.titulo.is_empty() { self.diz_ate(F24, x + 24.0, y + 40.0, p.titulo, w - 48.0, alpha(TEXTO, 0.75)); }
        let sel = p.sel.min(p.linhas.len().saturating_sub(1));
        let rola = if total > h {
            let vista = h - topo - 16.0;
            let (de, alto) = pos.get(sel).map_or((0.0, 0.0), |l| (l.0 - topo, l.1));
            // O nome da seção vem junto com a primeira linha dela.
            let de_cima = if p.linhas[sel].secao.is_empty() { de } else if sel == 0 { 0.0 } else { de - 45.0 };
            let alvo = p.rola.get().1.clamp((de + alto - vista).max(0.0), de_cima.max(0.0).max((de + alto - vista).max(0.0))).min(total - 16.0 - topo - vista);
            p.rola.set((p.rola.get().0, alvo));
            if self.ui.motion.reduced { alvo } else { p.rola.get().0 }
        } else {
            p.rola.set((0.0, 0.0));
            0.0
        };
        if total > h {
            self.list.set_clip_band((y + topo) * s, (y + h - 4.0) * s);
            self.list.recorte(true);
        }
        for (n, (l, (em, alto, texto))) in p.linhas.iter().zip(&pos).enumerate() {
            let iy = y + em - rola;
            if total > h && (iy > y + h || iy + alto < y + topo - 60.0) { continue; }
            let foco = n == p.sel;
            let forca = if l.apagada { 0.40 } else { 1.0 };
            let cor = alpha(TEXTO, forca);
            let fraca = alpha(TEXTO, 0.68 * forca);
            if !l.secao.is_empty() { self.diz_ate(F24, x + 24.0, iy - if n == 0 { 22.0 } else { 23.0 }, &l.secao, w - 48.0, alpha(TEXTO, 0.75)); }
            else if n > 0 && !foco && n != p.sel + 1 { self.ret(x + 100.0, iy - 1.0, w - 124.0, 2.0, 0.0, alpha(BRANCO, 0.09)); }
            let cy = iy + if l.alta { 65.0 } else { 49.0 };
            let mut tx = x + 100.0;
            match &l.selo {
                Selo::Nada => tx = x + 24.0,
                Selo::Icone(g) => self.icone(*g, x + 51.0, cy, 38.0, cor),
                Selo::Capa(i) => if let Some(lib) = p.lib.filter(|l| (*i as usize) < l.len()) { self.capa(lib, *i as usize, x + 24.0, cy - 28.0, 56.0, 56.0, 4.0); },
                Selo::App(slot) if *slot >= 0 => self.list.icon((x + 24.0) * s, (cy - 28.0) * s, 56.0 * s, 56.0 * s, *slot as u32, 6.0 * s),
                Selo::App(_) => self.icone(ic::APPS, x + 51.0, cy, 38.0, cor),
                Selo::Foto(foto) => {
                    self.foto_do_amigo(foto, &l.nome, x + 24.0, cy - 28.0, 56.0);
                    self.ret(x + 64.0, cy + 12.0, 18.0, 18.0, 9.0, argb(0xff1a1d21));
                    self.ret(x + 67.0, cy + 15.0, 12.0, 12.0, 6.0, VERDE);
                }
                Selo::Arte(slot) => {
                    tx = x + 140.0;
                    self.ret(x + 24.0, cy - 48.0, 96.0, 96.0, 4.0, alpha(BRANCO, 0.08));
                    if *slot >= 0 { self.list.icon((x + 24.0) * s, (cy - 48.0) * s, 96.0 * s, 96.0 * s, *slot as u32, 4.0 * s); } else { self.icone(ic::NOTA, x + 72.0, cy, 48.0, alpha(BRANCO, 0.7)); }
                }
            }
            let mut fim = x + w - 24.0;
            if let Some(liga) = l.liga {
                fim -= 62.0;
                self.chave_do_guia(fim, cy, liga, forca);
                fim -= 20.0;
            }
            if !l.valor.is_empty() {
                fim -= 11.0;
                let vw = self.mede(F24, &l.valor).min(w * 0.46);
                fim -= vw;
                self.diz_ate(F24, fim, cy, &l.valor, vw + 2.0, fraca);
                if let Some(c) = l.ponto { fim -= 24.0; self.ret(fim, cy - 6.0, 12.0, 12.0, 6.0, c); }
                if l.nivel_da_conta { let (iw, ih) = folha::tamanho(Img::NivelMini); fim -= iw + 10.0; self.img(Img::NivelMini, fim, cy - ih * 0.5, iw, ih, 1.0); }
                fim -= 20.0;
            }
            if !texto.is_empty() {
                self.diz_ate(F30, tx, cy, &l.nome, fim - tx, cor);
                for (k, t) in texto.iter().enumerate() { self.diz(F24, tx, iy + 96.0 + 34.0 * k as f32, t, fraca); }
            } else if let Some(v) = l.nivel {
                // O nome em cima, o trilho embaixo dele.
                self.diz_ate(F30, tx, cy - 17.0, &l.nome, fim - tx, cor);
                let lw = x + w - 110.0 - tx;
                self.ret(tx, cy + 21.0, lw, 4.0, 2.0, alpha(BRANCO, 0.25 * forca));
                self.ret(tx, cy + 21.0, lw * v, 4.0, 2.0, alpha(BRANCO, forca));
                self.ret(tx + lw * v - 11.0, cy + 12.0, 22.0, 22.0, 11.0, alpha(BRANCO, forca));
            } else if let Some(v) = l.cheio {
                self.diz_ate(F30, tx, cy - 14.0, &l.nome, fim - tx, cor);
                self.ret(tx, cy + 21.0, fim - tx, 4.0, 2.0, alpha(BRANCO, 0.25));
                self.ret(tx, cy + 21.0, (fim - tx) * v.clamp(0.0, 1.0), 4.0, 2.0, alpha(BRANCO, 0.9));
            } else if !l.sub.is_empty() {
                let (a, b) = if l.alta { (22.0, 26.0) } else { (17.0, 20.0) };
                self.diz_ate(F30, tx, cy - a, &l.nome, fim - tx, cor);
                self.diz_ate(F24, tx, cy + b, &l.sub, fim - tx, fraca);
            } else {
                self.diz_ate(F30, tx, cy, &l.nome, fim - tx, cor);
            }
            if foco && !p.quieto {
                self.varrida(x + 2.0, iy - 1.0, w - 4.0, alto + 2.0, 4.0);
                self.anel_do_guia(x + 2.0, iy - 1.0, w - 4.0, alto + 2.0, 4.0, 0.0);
            }
            self.list.alvo_foco(x * s, iy * s, w * s, alto * s, foco, ir, n);
        }
        if total > h {
            self.list.recorte(false);
            let (vista, tudo) = (h - topo - 16.0, total - topo - 16.0);
            let th = (vista * vista / tudo).max(40.0);
            self.ret(x + w - 7.0, y + topo + (vista - th) * (rola / (tudo - vista)).clamp(0.0, 1.0), 4.0, th, 2.0, alpha(BRANCO, 0.45));
        }
        let (de, alto) = pos.get(sel).map_or((topo, 0.0), |l| (l.0, l.1));
        [y, h, y + de - rola, alto]
    }
    /// A chave de ligar dos painéis do sistema: desligada, o trilho apagado com o botão vazado.
    fn chave_do_guia(&mut self, x: f32, cy: f32, ligada: bool, forca: f32) {
        if ligada {
            self.ret(x, cy - 16.0, 62.0, 32.0, 16.0, alpha(argb(0xff2f7de8), forca));
            self.ret(x + 33.0, cy - 13.0, 26.0, 26.0, 13.0, alpha(BRANCO, forca));
        } else {
            self.ret(x, cy - 16.0, 62.0, 32.0, 16.0, alpha(argb(0xff54575b), forca));
            self.ret(x + 4.0, cy - 12.0, 24.0, 24.0, 12.0, alpha(argb(0xffb9bbbe), forca));
            self.ret(x + 7.0, cy - 9.0, 18.0, 18.0, 9.0, alpha(argb(0xff2b2d31), forca));
        }
    }
    /// A chave de ligar do console.
    pub(crate) fn chave(&mut self, x: f32, cy: f32, ligada: bool) {
        self.ret(x, cy - 18.0, 72.0, 36.0, 18.0, if ligada { argb(0xff2f7de8) } else { argb(0xff55585f) });
        self.ret(if ligada { x + 39.0 } else { x + 3.0 }, cy - 15.0, 30.0, 30.0, 15.0, BRANCO);
    }
    pub(crate) fn largo_do_menu(&self, nomes: &[String]) -> f32 { nomes.iter().map(|n| self.mede(F30, n)).fold(200.0, f32::max) + 66.0 }
    /// O menu curto, ao lado de um bloco, de um cartão ou de uma linha: só as frases, a cada 72.
    pub(crate) fn menu_curto(&mut self, x: f32, y: f32, nomes: &[String], sel: usize, ir: fn(&mut UiState, usize)) {
        let s = self.r.s;
        let w = self.largo_do_menu(nomes);
        self.corpo(x, y, w, alto_do_menu(nomes.len()), 8.0);
        for (n, nome) in nomes.iter().enumerate() {
            let cy = y + 44.0 + n as f32 * 72.0;
            let foco = n == sel;
            self.diz(F30, x + 32.0, cy - 1.0, nome, TEXTO);
            if foco {
                self.varrida(x + 2.0, cy - 42.0, w - 4.0, 84.0, 4.0);
                self.anel_do_guia(x + 2.0, cy - 42.0, w - 4.0, 84.0, 4.0, 0.0);
            }
            self.list.alvo_foco(x * s, (cy - 36.0) * s, w * s, 72.0 * s, foco, ir, n);
        }
    }
}

/// A altura do menu curto com `n` frases.
pub(crate) fn alto_do_menu(n: usize) -> f32 { 88.0 + 72.0 * n.saturating_sub(1) as f32 }
/// A constante de tempo de tudo o que se mexe no centro de controle, medida quadro a quadro
/// na tela do console: a cada 1/60 s, falta 73% do que faltava.
pub(crate) const RAPIDO: f32 = 0.053;
/// `v` um passo mais perto de `alvo`. Devolve se ainda anda.
pub(crate) fn perto(v: &mut f32, alvo: f32, dt: f32, tau: f32) -> bool {
    if (*v - alvo).abs() < 0.002 * alvo.abs().max(1.0) { *v = alvo; return false; }
    *v += (alvo - *v) * (1.0 - (-dt / tau).exp());
    true
}

/// Onde o painel se apoia: pelo alto, ou pelo pé (ele cresce para cima).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Onde { Topo(f32), Pe(f32) }

pub(crate) struct Painel<'a> {
    pub x: f32,
    pub w: f32,
    pub onde: Onde,
    /// A altura em que ele passa a rolar.
    pub max: f32,
    pub titulo: &'a str,
    pub linhas: &'a [LinhaDoPainel],
    pub sel: usize,
    /// A rolagem de agora e para onde ela vai.
    pub rola: &'a std::cell::Cell<(f32, f32)>,
    pub lib: Option<&'a Library>,
    /// Sem a moldura: o foco está noutro lugar (o menu ao lado).
    pub quieto: bool,
}

/// O que vai à esquerda de uma linha do painel.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Selo {
    #[default]
    Nada,
    Icone(char),
    /// A capa de um jogo da biblioteca.
    Capa(u32),
    /// O ícone de um programa (a fatia na placa).
    App(i32),
    /// A foto de um amigo conectado.
    Foto(String),
    /// A capa de um disco, na linha alta.
    Arte(i32),
}

/// Uma linha de `Tela::painel`.
#[derive(Clone, Debug, Default)]
pub(crate) struct LinhaDoPainel {
    pub selo: Selo,
    pub nome: String,
    /// A segunda linha, menor.
    pub sub: String,
    pub valor: String,
    /// A bolinha antes do valor.
    pub ponto: Option<Color>,
    /// Há mensagem nova desta pessoa (só na Game Base).
    pub novo: bool,
    /// O distintivo do nível antes do valor.
    pub nivel_da_conta: bool,
    /// A chave de ligar, à direita.
    pub liga: Option<bool>,
    /// A linha é um controle deslizante, de 0 a 1.
    pub nivel: Option<f32>,
    /// Uma barra de andamento, de 0 a 1.
    pub cheio: Option<f32>,
    /// O nome da seção que começa nesta linha.
    pub secao: String,
    /// A explicação que aparece embaixo quando a linha está em foco.
    pub explica: String,
    /// A linha de 130, com a arte de 96.
    pub alta: bool,
    pub apagada: bool,
}

/// Uma barra de progresso com o trilho.
pub(crate) fn barra(t: &mut Tela, x: f32, y: f32, w: f32, h: f32, f: f32, cor: Color) {
    t.ret(x, y, w, h, h * 0.5, alpha(BRANCO, 0.22));
    if f > 0.0 { t.ret(x, y, (w * f.min(1.0)).max(h), h, h * 0.5, cor); }
}
/// "1.234".
pub(crate) fn milhar(n: u32) -> String {
    if n < 1000 { n.to_string() } else { format!("{}.{:03}", n / 1000, n % 1000) }
}
/// "764,8 GB".
pub(crate) fn tamanho(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000.0 { format!("{:.2} TB", gb / 1000.0) } else { format!("{gb:.1} GB") }.replace('.', ",")
}
/// "164h" ou "35min".
pub(crate) fn horas(minutos: u32) -> String {
    if minutos >= 60 { format!("{}h", minutos / 60) } else { format!("{minutos}min") }
}

/// O fundo do jogo na tela inteira, com a vinheta do tema. É o que o Playnite dá ao tema
/// (ver `arte_cheia.rs`), e entra e sai esmaecendo, como o `FadeImage` do original: a arte
/// larga de sempre não fica por baixo, porque costuma ser outra imagem.
pub(crate) fn arte(t: &mut Tela, w: f32, h: f32) {
    let ui = t.ui;
    let m = &ui.motion;
    t.list.fundo_diagonal(w, h, ALTO, PE);
    let nitida = m.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if nitida > 0.001 { t.list.arte_cheia(0.0, 0.0, w, h, nitida); }
    // O vídeo de fundo, por cima da arte e por baixo da vinheta.
    if ui.media_ready && pede_video(ui) {
        let v = if m.reduced { 1.0 } else { video_aparece(ui.ps5_video, ui.ps5.video_t) };
        if v > 0.001 { t.list.media(0.0, 0.0, w, h, v, 0.5, 0.0); }
    }
    t.list.vinheta(w, h, 1.0);
}

/// O miolo da página do jogo, igual no Início e na página dele (que sobe `dy`): o logotipo, a
/// frase quando é curta, e à direita quanto já jogou, ou o preço do que não tem.
pub(crate) fn corpo_do_jogo(t: &mut Tela, lib: &Library, i: usize, dy: f32, frase: &str) {
    let ui = t.ui;
    let y = dy + t.r.h - 1080.0;
    let curta = !frase.is_empty() && frase.chars().count() <= 120;
    t.marca(lib.title(i), 172.0, y + if curta { 663.0 } else { 749.0 });
    if curta {
        for (n, l) in t.quebra(F30, frase, 780.0, 2).iter().enumerate() { t.diz(F30, 172.0, y + 712.0 + n as f32 * 42.0, l, TEXTO); }
    }
    let (x, y) = (1452.0 + t.r.w - 1920.0, y + 863.0);
    let minutos = lib.minutes[i];
    if minutos > 0 {
        // No Início só o tempo; na página, com o "Jogado" antes, como no console.
        let tempo = horas(minutos);
        let mut tx = x + 50.0;
        let rw = if ui.screen == Screen::Detail { t.mede(F21, "Jogado") + 11.0 } else { 0.0 };
        t.ret(x, y, tx - x + rw + t.mede(N20, &tempo) + 15.0, 54.0, 8.0, argb(0xb8101216));
        t.icone(ic::RELOGIO, x + 25.0, y + 27.0, 21.0, BRANCO);
        if rw > 0.0 { tx -= 3.0; t.diz(F21, tx, y + 27.0, "Jogado", alpha(TEXTO, 0.75)); }
        t.diz(N20, tx + rw, y + 27.0, &tempo, BRANCO);
    } else if lib.source[i] == Source::Catalogue && crate::precos::valendo(&ui.precos, lib.appid[i]).is_some_and(|p| !p.agora.is_empty()) {
        t.ret(x, y, 310.0, 54.0, 8.0, argb(0xb8101216));
        t.preco_ou_posse(lib, i, x + 18.0, y + 27.0, 280.0);
    }
}

/// Quem está jogando este jogo agora, dos amigos online: a presença diz o nome dele.
fn amigos_no_jogo<'a>(ui: &'a UiState, titulo: &str) -> Vec<&'a crate::xbox_social::Pessoa> {
    let alvo = titulo.to_lowercase();
    if alvo.is_empty() { return Vec::new(); }
    ui.social.retrato.amigos.iter().filter(|a| a.online && a.presenca.to_lowercase().contains(&alvo)).collect()
}

/// Quantos troféus do jogo já saíram, de quantos, e as taças deles: da lista já lida ou do
/// perfil baixado. O andamento é pelo G, como na lista. `None`: a raridade não chegou, e sem
/// ela não há taça.
fn trofeus_do_jogo(lib: &Library, i: usize, ui: &UiState) -> (usize, usize, usize, Option<[u32; 3]>) {
    let na_ficha = ui.screen == Screen::Detail;
    let instalado = lib.source[i] != Source::Catalogue;
    let lidas = na_ficha && !ui.achievements.is_empty() && (instalado || ui.retro == crate::conquistas_retro::Estado::Pronto);
    if lidas {
        let mut tacas = [0; 3];
        for k in ui.achievements.iter().filter(|a| a.unlocked).filter_map(|a| taca_de(a.raridade)) { tacas[k - 1] += 1; }
        let sabe = ui.achievements.iter().any(|a| taca_de(a.raridade).is_some());
        let (feitos, total) = (ui.achievements.iter().filter(|a| a.unlocked).count(), ui.achievements.len());
        let (gs, gs_total) = ui.achievements.iter().fold((0usize, 0usize), |(a, b), c| (a + if c.unlocked { c.gamerscore as usize } else { 0 }, b + c.gamerscore as usize));
        return (feitos, total, if gs_total > 0 { gs * 100 / gs_total } else { feitos * 100 / total }, sabe.then_some(tacas));
    }
    if instalado && lib.total[i] > 0 {
        let titulo = lib.title(i);
        let j = ui.perfil.dados.as_ref().and_then(|p| p.jogos.iter().find(|j| !j.nome.is_empty() && j.nome.eq_ignore_ascii_case(titulo)));
        let (feitos, total) = (lib.unlocked[i] as usize, lib.total[i] as usize);
        return (feitos, total, j.map_or(feitos * 100 / total, |j| j.porcento() as usize), j.and_then(crate::ps5_trofeus::tacas_do_jogo));
    }
    let da_loja = if na_ficha { ui.detail_info.as_ref() } else { ui.home_info.as_ref() }.map_or(0, |f| f.achievements_total as usize);
    (0, da_loja, 0, None)
}

/// Os cartões do pé da página: os troféus e os amigos que jogam. `foco`: qual, na página do
/// jogo (no Início eles só aparecem, e nenhum tem o foco).
pub(crate) fn cartoes_do_jogo(t: &mut Tela, lib: &Library, i: usize, y: f32, foco: Option<usize>) {
    let ui = t.ui;
    let s = t.r.s;
    let na_ficha = ui.screen == Screen::Detail;
    let (obtidas, total, andamento, tacas) = trofeus_do_jogo(lib, i, ui);
    let amigos = amigos_no_jogo(ui, lib.title(i));
    // Os Clássicos entram mesmo sem lista: é na página que se entra na conta deles.
    let trofeus = total > 0 || (na_ficha && lib.source[i] == Source::Classics);
    if na_ficha { ui.ps5.cartoes.set(trofeus as u8 | (!amigos.is_empty() as u8) << 1); }
    let mut x = 172.0;
    let mut n = 0;
    let mut caixa = |t: &mut Tela, x: f32| {
        // Na página o corpo clareia para a esquerda; no Início ele é o liso dos blocos.
        let (de, ate) = if na_ficha { (argb(0xfe282c2f), argb(0xfe13171c)) } else { (argb(0xfe0f1319), argb(0xfe0f1319)) };
        t.list.ramp(x * s, y * s, 504.0 * s, 152.0 * s, de, ate, 12.0 * s);
        if foco == Some(n) { t.varrida(x, y, 504.0, 152.0, 12.0); t.anel(x, y, 504.0, 152.0, 5.0, 16.0, 3.0); }
        t.list.alvo_foco(x * s, y * s, 504.0 * s, 152.0 * s, foco == Some(n), |ui, n| {
            if ui.screen == Screen::Detail { (ui.ps5.secao, ui.ps5.cartao, ui.ps5.mais) = (S_CARTOES, n, 0); } else { (ui.console.pick, ui.console.row, ui.console.selected) = (if ui.console.row == FILEIRA { ui.console.selected } else { ui.console.pick }, BOTOES, 1); }
        }, n);
        n += 1;
    };
    if trofeus {
        caixa(t, x);
        if let Some([ouro, prata, bronze]) = tacas {
            t.quatro_tacas(x + 36.0, y + 35.0, 88.0, [(obtidas == total && total > 0) as u32, ouro, prata, bronze], true);
        } else {
            let (w, h) = folha::tamanho(Img::Ouro);
            t.img(if obtidas > 0 { Img::Ouro } else { Img::Prata }, x + 36.0 - w * 0.5, y + 35.0 - h * 0.5, w, h, 1.0);
            t.diz(N20, x + 56.0, y + 43.0, &obtidas.to_string(), alpha(TEXTO, 0.68));
        }
        t.diz(N23, x + 16.0, y + 91.0, "Troféus", BRANCO);
        t.diz(F21, x + 16.0, y + 121.0, &if total > 0 { format!("{obtidas}/{total}") } else { "Ver a lista".into() }, TEXTO);
        if total > 0 {
            let pct = format!("{andamento}%");
            let pw = t.mede(N20, &pct);
            t.diz(N20, x + 488.0 - pw, y + 121.0, &pct, BRANCO);
            t.ret(x + 16.0, y + 139.0, 472.0, 4.0, 2.0, alpha(BRANCO, 0.22));
            if andamento > 0 { t.ret(x + 16.0, y + 139.0, 472.0 * andamento.min(100) as f32 / 100.0, 4.0, 2.0, argb(0xffc8cacc)); }
        }
        x += 536.0;
    }
    if let Some(primeiro) = amigos.first() {
        caixa(t, x);
        for (k, a) in amigos.iter().take(8).enumerate() { t.foto_do_amigo(&a.foto, &a.gamertag, x + 16.0 + k as f32 * 50.0, y + 16.0, 40.0); }
        t.diz(N23, x + 16.0, y + 91.0, "Amigos que jogam", BRANCO);
        t.ret(x + 20.0, y + 117.0, 8.0, 8.0, 4.0, VERDE);
        let frase = if amigos.len() == 1 { format!("{} está jogando", primeiro.gamertag) } else { format!("{} e mais {} jogando", primeiro.gamertag, amigos.len() - 1) };
        t.diz_ate(F21, x + 36.0, y + 121.0, &frase, 450.0, TEXTO);
    }
}

/// A abertura: o facho de luz, a poeira dourada subindo e o anel com o símbolo no meio, como
/// na tela de ligar do console. No fim ela apaga por cima da arte do Início.
pub(crate) fn abertura(t: &mut Tela, w: f32, h: f32, tempo: f32) {
    let some = 1.0 - trecho(tempo, ABERTURA - 0.45, 0.45);
    if some <= 0.0 { return; }
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    let at = t.list.mark();
    t.list.fundo_de_luz(w, h);
    // Cada grão sai de uma conta sobre o número dele: a mesma poeira em toda abertura.
    let sorte = |k: u32, n: u32| { let v = (k * 73 + n * 151 + 17) as f32 * 12.9898; (v.sin() * 43758.547).fract().abs() };
    for k in 0..90u32 {
        let (a, b, c) = (sorte(k, 1), sorte(k, 2), sorte(k, 3));
        let x = a * rw + (tempo * (0.6 + b) + c * 6.0).sin() * 14.0;
        let faixa = mix(rh * 0.88, rh * 0.56, a);
        let y = faixa + (b - 0.5) * (b - 0.5).abs() * 4.0 * 330.0 - tempo * (12.0 + 26.0 * c);
        let d = 2.5 + 17.0 * c * c * c * c;
        let brilho = (0.25 + 0.65 * sorte(k, 4)) * (0.75 + 0.25 * (tempo * 2.0 + a * 9.0).sin()) * trecho(tempo, 0.0, 0.4);
        t.ret(x - d * 0.9, y - d * 0.9, d * 1.8, d * 1.8, d * 0.9, [0.86, 0.62, 0.38, brilho * 0.22]);
        t.ret(x - d * 0.5, y - d * 0.5, d, d, d * 0.5, [0.93, 0.72, 0.47, brilho]);
    }
    let (cx, cy) = (rw * 0.5, rh * 0.522);
    let abre = seno(trecho(tempo, 0.15, 0.6));
    for (folga, forca) in [(26.0, 0.05), (16.0, 0.07), (8.0, 0.10)] {
        let r = (80.0 + folga) * abre;
        t.ret(cx - r, cy - r, r * 2.0, r * 2.0, r, alpha(BRANCO, forca * abre));
    }
    let r = 80.0 * abre;
    // O miolo é da cor do fundo ali: o halo fica só do lado de fora.
    t.list.bordered((cx - r) * s, (cy - r) * s, r * 2.0 * s, r * 2.0 * s, argb(0xff25262f), alpha(BRANCO, abre), 4.0 * s, r * s);
    t.img(Img::Abertura, cx - 43.0, cy - 43.0, 86.0, 86.0, trecho(tempo, 0.4, 0.4));
    let ola = match t.ui.gamertag.as_deref() { Some(n) if !n.is_empty() => format!("Que bom ver você de novo, {n}."), _ => "Que bom ver você de novo.".into() };
    let tw = t.mede(F30, &ola);
    t.diz(F30, cx - tw * 0.5, rh * 0.228, &ola, alpha(TEXTO, trecho(tempo, 0.3, 0.4)));
    t.list.shift_fade(at, 0.0, 0.0, some);
}

/* ------------------------------------------------------------------ */
/* A biblioteca e a loja (a Biblioteca e o Catálogo)                   */
/* ------------------------------------------------------------------ */

/// A grade de blocos quadrados: cinco colunas, 296 de lado em 1080p.
pub(crate) struct Medidas { pub x: f32, pub lado: f32, pub passo: f32 }

impl Medidas {
    pub(crate) fn de(largura: f32) -> Medidas {
        let passo = (largura - 344.0 + 24.0) / 5.0;
        Medidas { x: 172.0, lado: passo - 24.0, passo }
    }
}
const GRADE_Y: f32 = 314.0;
/// Onde a lista some ao rolar, debaixo do contador.
const GRADE_TOPO: f32 = 296.0;

/// A geometria da grade, para a rolagem e a navegação do laço.
pub fn grade(width: f32, height: f32, count: usize) -> Grid {
    let r = regua(width, height);
    let m = Medidas::de(r.w);
    let s = r.s;
    Grid {
        x: m.x * s,
        y: GRADE_Y * s,
        width: m.passo * 5.0 * s,
        height: (r.h - GRADE_Y - 30.0).max(m.passo) * s,
        columns: 5,
        cell_w: m.passo * s,
        cell_h: m.passo * s,
        rows: (count as u32).div_ceil(5),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn biblioteca(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.fundo_diagonal(w, h, argb(0xff030405), argb(0xff07080a));
        // A foto da biblioteca; a loja tem o fundo azulado dela.
        if ui.source_filter == layout::ABA_CATALOGO { t.list.fundo_diagonal(w, h, argb(0xff020308), argb(0xff14132a)); } else { t.fundo_da_grade(1.0); }
        if ui.source_filter != crate::recomp_screen::ABA { blocos(t, lib, visiveis); }
        cabecalho(t, visiveis.len());
        t.list.shift_fade(0, 0.0, 0.0, if ui.motion.reduced { 1.0 } else { mix(0.35, 1.0, trecho(ui.ps5.tela_t, 0.0, ACENDER)) });
    });
    let f = crate::library_screen::frame(w, h);
    if ui.source_filter == crate::recomp_screen::ABA {
        crate::recomp_screen::draw(list, atlas, fonts, ui, f, h, glass::BRASA);
        let legendas = crate::recomp_screen::legendas(ui);
        crate::library_screen::footer(list, atlas, fonts, ui, f, h, glass::BRASA, &legendas);
        return;
    }
    if visiveis.is_empty() {
        let g = grade(w, h, 0);
        crate::library_screen::empty_state(list, atlas, fonts, ui, &g, r.s);
    }
    if ui.seletor_console && layout::seletor_e_da_aba(ui) {
        crate::library_screen::seletor_de_console(list, atlas, fonts, ui, w, h, glass::BRASA, r.s);
    }
}

fn cabecalho(t: &mut Tela, quantos: usize) {
    let ui = t.ui;
    let (rw, s) = (t.r.w, t.r.s);
    let catalogo = ui.source_filter == layout::ABA_CATALOGO;
    // O bloco pequeno é a volta para o Início.
    if catalogo { t.placa_da_loja(48.0, 48.0, 80.0); } else { t.placa(ic::GRADE, 48.0, 48.0, 80.0); }
    t.list.alvo_agir(48.0 * s, 48.0 * s, 80.0 * s, 80.0 * s, |ui, _| { ui.screen = Screen::Console; ui.console.open(Page::Home); }, 0);
    t.diz(F30, 172.0, 88.0, if catalogo { "PlayStation Store" } else { "Biblioteca de jogos" }, TEXTO);
    if !ui.running_name.is_empty() || !ui.status.is_empty() {
        let recado = if ui.running_name.is_empty() { ui.status.clone() } else { format!("Aberto agora: {}", ui.running_name) };
        let larga = t.mede(F21, &recado).min(760.0);
        t.diz_ate(F21, rw - 172.0 - larga, 88.0, &recado, 760.0, alpha(TEXTO, 0.70));
    }

    let mut x = 172.0;
    for (n, (nome, ..)) in SOURCES.iter().enumerate() {
        let w = t.mede(F30, nome);
        let foco = ui.focus == Focus::Sources(n);
        t.diz(F30, x, 163.0, nome, if n == ui.source_filter || foco { BRANCO } else { alpha(TEXTO, 0.40) });
        if foco { t.anel(x - 22.0, 133.0, w + 44.0, 60.0, 2.0, 32.0, 3.0); }
        t.list.alvo_foco((x - 28.0) * s, 133.0 * s, (w + 56.0) * s, 60.0 * s, foco, |ui, i| ui.focus = Focus::Sources(i), n);
        x += w + 62.0;
    }

    /* OS BOTÕES: na biblioteca, a busca fica à esquerda da grade; na loja, no alto à direita,
     * com os outros. A ordem para o direcional é a mesma. */
    let recomp = ui.source_filter == crate::recomp_screen::ABA;
    let no_alto = match ui.focus { Focus::Header(i) => Some(i), Focus::Search => Some(layout::H_BUSCA), _ => None };
    let mut botoes = vec![(layout::H_DOWNLOADS, ic::BAIXAR, "Downloads", rw - 305.0, 163.0), (layout::H_SETTINGS, ic::ENGRENAGEM, "Configurações", rw - 201.0, 163.0)];
    if catalogo { botoes.push((layout::H_BUSCA, ic::LUPA, "Buscar", rw - 409.0, 163.0)); }
    let ir: fn(&mut UiState, usize) = |ui, i| ui.focus = Focus::Header(i);
    for (h, g, nome, cx, cy) in botoes {
        let on = no_alto == Some(h);
        t.botao_do_alto(g, cx, cy, nome, on);
        t.list.alvo_foco((cx - 34.0) * s, (cy - 34.0) * s, 68.0 * s, 68.0 * s, on, ir, h);
    }
    if recomp { return; }
    let mut cy = 350.0;
    if !catalogo {
        let on = no_alto == Some(layout::H_BUSCA);
        t.bola(51.0, cy - 36.0, 72.0, ic::LUPA, "Buscar", on);
        t.list.alvo_foco(51.0 * s, (cy - 36.0) * s, 72.0 * s, 72.0 * s, on, ir, layout::H_BUSCA);
        cy += 104.0;
    }

    let conta = if ui.query.is_empty() { format!("Todos: {quantos}") } else { format!("Encontrados: {quantos}") };
    let cw = t.diz(F24, 172.0, 272.0, &conta, TEXTO);
    if !ui.query.is_empty() { t.diz_ate(F24, 172.0 + cw + 40.0, 272.0, &format!("Busca: {}", ui.query), 700.0, alpha(TEXTO, 0.65)); }
    // A ordem (Catálogo) ou o console (Clássicos): o botão redondo da esquerda abre a lista.
    let ordem = if catalogo {
        format!("Ordenar por: {}", ui.ordem_catalogo.nome())
    } else if ui.source_filter == layout::ABA_CLASSICOS {
        format!("Console: {}", ui.console_classicos.unwrap_or("todos"))
    } else {
        "Ordenar por: Mais recentes".into()
    };
    let ow = t.mede(F24, &ordem);
    t.diz(F24, rw - 174.0 - ow, 272.0, &ordem, TEXTO);
    if catalogo || ui.source_filter == layout::ABA_CLASSICOS {
        t.bola(51.0, cy - 36.0, 72.0, ic::ORDEM, "", false);
        let micro = t.atlas.font(t.fonts.micro);
        t.list.prompt(micro, ui, 72.0 * s, (cy + 46.0) * s, "[X]", TEXTO);
        t.list.alvo_agir(51.0 * s, (cy - 36.0) * s, 72.0 * s, 72.0 * s, |ui, _| ui.seletor_pedido = true, 0);
    }
}

fn blocos(t: &mut Tela, lib: &Library, visiveis: &[u32]) {
    let ui = t.ui;
    let m = &ui.motion;
    let (s, rh) = (t.r.s, t.r.h);
    let g = Medidas::de(t.r.w);
    let total = visiveis.len();
    if total == 0 { return; }
    let grade_px = grade(t.r.w * s, rh * s, total);
    let vista = m.scroll.get(ui.scroll) / s;
    t.list.set_clip_band(GRADE_TOPO * s, (rh + 10.0) * s);
    t.list.set_clip_feather(mix(1.0, 40.0, (vista / 90.0).clamp(0.0, 1.0)) * s, 1.0);
    let primeira = (((vista - (GRADE_Y - GRADE_TOPO)) / g.passo).floor() as i32).max(0) as usize;
    let ultima = (((vista + rh - GRADE_Y) / g.passo).ceil().max(0.0) as usize + 1).min(total.div_ceil(5));
    let na_grade = ui.focus == Focus::Grid;
    let entra = m.grid_in.ease(0.0, crate::motion::SECTION_IN);
    t.list.recorte(true);
    for k in primeira * 5..(ultima * 5).min(total) {
        let i = visiveis[k] as usize;
        let (x, y) = (g.x + (k % 5) as f32 * g.passo, GRADE_Y + (k / 5) as f32 * g.passo - vista);
        let foco = na_grade && k == ui.selected;
        let at = t.list.mark();
        t.capa(lib, i, x, y, g.lado, g.lado, 0.0);
        if foco && ui.grid_preview == Some(k) && ui.media_ready {
            t.list.media(x * s, y * s, g.lado * s, g.lado * s, m.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 0.0);
        }
        rodape_do_bloco(t, lib, i, x, y, g.lado, foco);
        t.list.alvo_foco(x * s, y * s, g.lado * s, g.lado * s, foco, |ui, i| { ui.focus = Focus::Grid; ui.selected = i; ui.foco_do_mouse = true; }, k);
        if entra < 1.0 {
            let lado = if m.grid_dir != 0.0 { m.grid_dir * 340.0 * s } else { 0.0 };
            t.list.shift_fade(at, (1.0 - entra) * lado, if lado == 0.0 { (1.0 - entra) * 34.0 * s } else { 0.0 }, entra);
        }
    }
    t.list.recorte(false);
    // O polegar da rolagem: só ele, sem trilho.
    let max = grade_px.max_scroll() / s;
    if max > 1.0 {
        let alto = (766.0 * (rh - GRADE_Y) / (total.div_ceil(5) as f32 * g.passo)).clamp(75.0, 400.0);
        let curso = rh - GRADE_Y - 40.0 - alto;
        t.ret(t.r.w - 160.0, GRADE_Y + curso * (vista / max).clamp(0.0, 1.0), 4.0, alto, 1.0, argb(0xff6a6d75));
    }
}

/// O que o bloco diz por cima da arte. Em foco, a etiqueta e o nome sobem no pé escuro, com o
/// anel por fora; parado, só o estado ("Instalado" na loja, o preço, o que falta baixar).
fn rodape_do_bloco(t: &mut Tela, lib: &Library, i: usize, x: f32, y: f32, d: f32, foco: bool) {
    let ui = t.ui;
    let s = t.r.s;
    let catalogo = lib.source[i] == Source::Catalogue;
    let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let aberto = !ui.running_target.is_empty() && ui.running_target == lib.target(i);
    let selo = lib.selo[i];
    let preco = catalogo && crate::precos::valendo(&ui.precos, lib.appid[i]).is_some_and(|p| !p.agora.is_empty());
    let estado = if baixando <= 100 { format!("Baixando {baixando}%") } else if aberto { "Aberto agora".into() } else if crate::retomar::guardado(lib.target(i)) { "Guardado no SSD".into() } else { String::new() };
    let p = if !foco { 0.0 } else if ui.motion.reduced { 1.0 } else { trecho(ui.ps5.foco_t, 0.0, 0.2) };
    if foco || preco || !estado.is_empty() {
        let alto = if foco { 150.0 } else { 90.0 };
        t.list.shade(x * s, (y + d - alto) * s, d * s, alto * s, argb(if foco { 0xf6000000 } else { 0xd8000000 }), 0.0);
    }
    if baixando <= 100 { barra(t, x + 16.0, y + d - 12.0, d - 32.0, 4.0, baixando as f32 / 100.0, BRANCO); }
    if foco {
        let at = t.list.mark();
        let linha = if preco || !estado.is_empty() { 0.0 } else { 30.0 };
        t.etiqueta(lib.source[i], x + 16.0, y + d - 100.0 + linha, 28.0);
        t.diz_ate(F21, x + 16.0, y + d - 63.0 + linha, lib.title(i), d - 32.0, BRANCO);
        t.list.shift_fade(at, 0.0, (1.0 - p) * 12.0 * s, p);
        t.clarao(x, y, d, d, 0.0);
        t.anel(x, y, d, d, 5.0, 6.0, 3.0);
    }
    if !estado.is_empty() {
        t.diz(L18, x + 16.0, y + d - 30.0, &estado, BRANCO);
    } else if preco {
        t.preco_ou_posse(lib, i, x + 16.0, y + d - 28.0, d - 32.0);
    }
    if selo > 0 {
        // A nota, na ordem que a pede.
        let palavra = if ui.ordem_catalogo == crate::listas::Ordem::Avaliacoes { format!("{selo}%") } else { selo.to_string() };
        let w = t.mede(N15, &palavra) + 38.0;
        t.ret(x + 12.0, y + 12.0, w, 30.0, 4.0, argb(0xd8000000));
        t.ret(x + 22.0, y + 22.0, 10.0, 10.0, 5.0, match selo { 75.. => VERDE, 50.. => AMARELO, _ => VERMELHO });
        t.diz(N15, x + 38.0, y + 27.0, &palavra, TEXTO);
    }
    // O que não está no disco leva a seta no canto; o favorito, o coração.
    let seta = !catalogo && !lib.instalado(i) && baixando > 100;
    let mut cx = x + d - 32.0;
    for (mostra, g) in [(seta, ic::BAIXAR), (lib.favorite[i], ic::CORACAO_CHEIO)] {
        if !mostra { continue; }
        t.ret(cx - 18.0, y + 14.0, 36.0, 36.0, 18.0, argb(0xb8000000));
        t.icone(g, cx, y + 32.0, 22.0, BRANCO);
        cx -= 44.0;
    }
}

/// O que o bloco precisa dizer por cima da arte: baixando, a nota, o preço, favorito.
#[allow(clippy::too_many_arguments)]
pub(crate) fn selos(t: &mut Tela, theme: &Theme, lib: &Library, i: usize, x: f32, y: f32, d: f32, foco: bool) {
    let ui = t.ui;
    let (s, micro) = (t.r.s, t.atlas.font(t.fonts.micro_bold));
    let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let progresso = if baixando <= 100 { baixando as f32 / 100.0 } else { lib.progress(i) };
    if progresso > 0.0 && !foco {
        t.ret(x + 15.0, y + d - 21.0, d - 30.0, 6.0, 3.0, argb(0xa0000000));
        t.ret(x + 15.0, y + d - 21.0, ((d - 30.0) * progresso).max(6.0), 6.0, 3.0, BRANCO);
    }
    if lib.source[i] == Source::Catalogue && baixando > 100 && !foco {
        if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]) {
            crate::library_screen::preco(t.list, theme, micro, p, (x + 12.0) * s, (y + d - 12.0) * s, (d - 24.0) * s, s);
        }
    }
    let aberto = !ui.running_target.is_empty() && ui.running_target == lib.target(i);
    let selo = lib.selo[i];
    let (palavra, cor) = if baixando <= 100 {
        (format!("{baixando}%"), AVISO)
    } else if aberto {
        ("Aberto".into(), ONLINE)
    } else if crate::retomar::guardado(lib.target(i)) {
        ("Guardado".into(), ONLINE)
    } else if selo > 0 {
        let cor = match selo { 75.. => theme.green, 50.. => theme.yellow, _ => theme.red };
        (if ui.ordem_catalogo == crate::listas::Ordem::Avaliacoes { format!("{selo}%") } else { selo.to_string() }, cor)
    } else {
        (String::new(), BRANCO)
    };
    if !palavra.is_empty() {
        let w = t.mede(S17, &palavra) + 38.0;
        t.ret(x + 12.0, y + 12.0, w, 32.0, 4.0, argb(0xd0000000));
        t.ret(x + 22.0, y + 23.0, 10.0, 10.0, 5.0, cor);
        t.diz(S17, x + 39.0 - 1.0, y + 27.5, &palavra, TEXTO);
    }
    // O jogo que não está no disco leva a seta do tema no canto (`InstallIcon`: uma caixa de
    // 20×20 a 15 da borda).
    let seta = !lib.instalado(i) && baixando > 100;
    if seta {
        let (iw, ih) = folha::tamanho(Img::Instalar);
        t.img(Img::Instalar, x + d - 15.0 - 20.0 + (20.0 - iw) * 0.5, y + 15.0, iw, ih, 1.0);
    }
    if lib.favorite[i] {
        let fx = x + d - 46.0 - if seta { 36.0 } else { 0.0 };
        t.ret(fx, y + 12.0, 34.0, 34.0, 17.0, argb(0xd0000000));
        t.simbolo(icon::HEART_FILL, fx + 17.0, y + 29.5, 18.0, theme.red);
    }
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                    */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let pagina = list.mark();
    list.cores_exatas(|list| ficha_exata(&mut Tela { list, atlas, fonts, ui, r: regua(w, h) }, lib, jogo, w, h));
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    if aba > 0.0 {
        let le = lib.source[jogo] != Source::Catalogue || ui.retro == crate::conquistas_retro::Estado::Pronto;
        crate::ps5_console::trofeus(list, theme, atlas, fonts, ui, lib.title(jogo), Some((lib, jogo)), true, le, w, h, aba);
    }
    layout::folhas_da_ficha(list, atlas, fonts, lib, jogo, ui, w, h, pagina);
}

fn ficha_exata(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32) {
    let ui = t.ui;
    let e = &ui.ps5;
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    let agora = if ui.motion.reduced { FAZ_TEMPO } else { e.tela_t };

    arte(t, w, h);
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.12 * trecho(agora, 0.0, 0.3)), 0.0);
    /* A MÍDIA VIRA O FUNDO quando o foco chega nela, com a tela meio escura; ampliada, o
     * escuro e o resto saem. */
    let (midia, zoom) = (e.midia_c.agora(ACENDER), e.zoom_c.agora(ACENDER));
    if midia > 0.001 && ui.media_ready {
        t.list.media(0.0, 0.0, w, h, midia, 0.5, 0.0);
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.5 * midia * (1.0 - zoom)), 0.0);
    }
    let resto = t.list.mark();

    /* ---------------- o conteúdo, que rola ---------------- */
    let desce = t.r.h - 1080.0;
    let sobe = 156.0 * (1.0 - trecho(agora, 0.0, 0.3)) - e.rolagem.agora(ROLAR);
    let corpo = t.list.mark();
    corpo_do_jogo(t, lib, jogo, -156.0, "");
    let a = layout::acoes_ficha(lib, jogo, ui);
    let y = 689.0 + desce;
    let nos_botoes = e.secao == S_BOTOES && ui.detail_tab == 0;
    let foco = nos_botoes && e.mais == 0;
    let pw = t.pilula(172.0, y, a.rotulo, foco);
    t.list.alvo_foco(172.0 * s, y * s, pw * s, 72.0 * s, foco, |ui, _| { (ui.ps5.secao, ui.ps5.mais, ui.detail_action) = (S_BOTOES, 0, 0); }, 0);
    if let Some(f) = a.fracao { barra(t, 172.0 + 30.0, y - 22.0, pw - 60.0, 6.0, f, BRANCO); }
    let bx = 172.0 + pw + 18.0;
    let foco = nos_botoes && e.mais > 0;
    t.bola(bx, y, 72.0, ic::PONTOS, "", foco);
    t.list.alvo_foco(bx * s, y * s, 72.0 * s, 72.0 * s, foco, |ui, _| { (ui.ps5.secao, ui.ps5.mais, ui.detail_action) = (S_BOTOES, 1, 0); }, 1);
    t.diz_ate(F21, bx + 98.0, y + 36.0, &a.legenda, (rw - 480.0 - bx - 98.0).max(60.0), alpha(TEXTO, 0.80));

    cartoes_do_jogo(t, lib, jogo, 836.0 + desce, (e.secao == S_CARTOES && ui.detail_tab == 0).then_some(e.cartao));
    let mut py = 1051.0 + desce;
    if ui.media_count > 0 { midia_da_ficha(t, py, zoom); py += 390.0; }
    paineis(t, lib, jogo, py);
    t.list.shift_fade(corpo, 0.0, sobe * s, 1.0);

    /* ---------------- o alto: a capa e o nome chegam dos lugares deles no Início ---------------- */
    let rolou = e.rolagem.agora(ROLAR);
    if rolou > 1.0 { t.list.ramp(0.0, 0.0, w, 190.0 * s, alpha(PRETO, 0.85 * (rolou / 200.0).min(1.0)), alpha(PRETO, 0.0), 0.0); }
    let p = seno(trecho(agora, 0.0, 0.2));
    let lado = mix(168.0, 80.0, p);
    t.capa(lib, jogo, mix(172.0, 48.0, p), mix(126.0, 48.0, p), lado, lado, lado * 0.06);
    t.nome_com_etiqueta(lib, jogo, mix(357.0, 172.0, p), mix(264.0, 89.0, p), rw - 400.0);
    if e.mais == 2 { mais_da_ficha(t, lib, jogo, bx, y + sobe, w, h); }

    if zoom > 0.0 { t.list.shift_fade(resto, 0.0, 0.0, 1.0 - zoom); }
    if zoom > 0.5 {
        let micro = t.atlas.font(t.fonts.micro);
        let n = format!("[A] Sair da tela cheia   [LB] [RB] {} de {}", ui.media_index + 1, ui.media_count);
        t.list.prompt(micro, ui, 60.0 * s, (rh - 64.0) * s, &n, alpha(TEXTO, zoom));
    }
}

/// O menu dos três pontos: o resto do que se faz com o jogo.
fn mais_da_ficha(t: &mut Tela, lib: &Library, jogo: usize, x: f32, y: f32, w: f32, h: f32) {
    use layout::DetailAction as D;
    let ui = t.ui;
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.30), 0.0);
    let nomes: Vec<String> = D::da_ficha(ui).iter().skip(1).map(|a| match a {
        D::Favorite => if lib.favorite[jogo] { "Tirar dos favoritos" } else { "Adicionar aos favoritos" },
        D::Atualizar => "Baixar a atualização",
        D::EntrarNaLoja => "Entrar na Loja do Windows",
        D::SemConta => "Baixar sem a conta no Windows",
        D::Delete => if ui.apagar_armado { "Aperte de novo para apagar" } else { "Apagar" },
        D::Ajustes => "Ajustes do jogo",
        _ => "Abrir",
    }.to_string()).collect();
    let alto = nomes.len() as f32 * 72.0 + 16.0;
    t.menu_curto(x, y - alto - 20.0, &nomes, ui.detail_action.saturating_sub(1), |ui, i| { (ui.ps5.mais, ui.detail_action) = (2, i + 1); });
}

/// A mídia: o trailer ou a captura, numa janela que só vira a tela inteira com o foco nela.
fn midia_da_ficha(t: &mut Tela, topo: f32, zoom: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let foco = ui.ps5.secao == S_MIDIA;
    t.diz(F24, 172.0, topo, "Mídia", TEXTO);
    let (y, w, h) = (topo + 34.0, 504.0, 284.0);
    t.ret(172.0, y, w, h, 12.0, PRETO);
    let trailer = ui.media_has_trailer && ui.media_index == 0;
    if ui.media_ready { t.list.media(172.0 * s, y * s, w * s, h * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 12.0 * s); }
    let nome = match ui.media_status {
        3 => "Mídia indisponível".to_string(),
        _ if trailer => "Trailer".to_string(),
        _ => format!("Captura {}", ui.media_index + 1 - ui.media_has_trailer as usize),
    };
    t.list.shade(172.0 * s, (y + h - 100.0) * s, w * s, 100.0 * s, argb(0xd0000000), 12.0 * s);
    t.diz(N20, 188.0, y + h - 28.0, &nome, BRANCO);
    let conta = format!("{} de {}", ui.media_index + 1, ui.media_count);
    let cw = t.mede(F21, &conta);
    t.diz(F21, 172.0 + w - 16.0 - cw, y + h - 28.0, &conta, TEXTO);
    if foco && zoom < 0.5 {
        t.anel(172.0, y, w, h, 5.0, 16.0, 3.0);
        let micro = t.atlas.font(t.fonts.micro);
        t.list.prompt(micro, ui, 708.0 * s, (y + 24.0) * s, "[A] Tela cheia", TEXTO);
        t.list.prompt(micro, ui, 708.0 * s, (y + 64.0) * s, "[LB] [RB] Trocar", TEXTO);
    }
    t.list.alvo_foco(172.0 * s, y * s, w * s, h * s, foco, |ui, _| (ui.ps5.secao, ui.ps5.mais) = (S_MIDIA, 0), 0);
}

/// Os três painéis: os dados do jogo, a descrição e o tempo para zerar.
fn paineis(t: &mut Tela, lib: &Library, jogo: usize, y: f32) {
    let ui = t.ui;
    let info = ui.detail_info.as_ref();
    let foco = ui.ps5.secao == S_TEXTOS;
    let s = t.r.s;
    let caixa = |t: &mut Tela, x: f32, titulo: &str| {
        t.diz(F24, x, y, titulo, TEXTO);
        t.ret(x, y + 34.0, 504.0, 500.0, 12.0, CAIXA);
    };
    let linha = |t: &mut Tela, x: f32, ly: f32, rotulo: &str, valor: &str, max: usize| -> f32 {
        t.diz(F21, x, ly + 15.0, rotulo, alpha(TEXTO, 0.60));
        let partes = t.quebra(F21, valor, 265.0, max);
        for (n, p) in partes.iter().enumerate() { t.diz_ate(F21, x + 190.0, ly + 15.0 + n as f32 * 29.0, p, 270.0, TEXTO); }
        partes.len().max(1) as f32 * 29.0 + 14.0
    };

    let x = 172.0;
    caixa(t, x, "Informações do jogo");
    if foco { t.anel(x, y + 34.0, (t.r.w - 344.0).min(1576.0), 500.0, 5.0, 16.0, 3.0); }
    t.list.alvo_foco(x * s, (y + 34.0) * s, 1576.0 * s, 500.0 * s, foco, |ui, _| (ui.ps5.secao, ui.ps5.mais) = (S_TEXTOS, 0), 0);
    let mut ly = y + 54.0;
    let mut dados: Vec<(&str, String)> = match info {
        Some(i) => {
            let mut d = vec![
                ("Estúdio", i.developers.clone()),
                ("Distribuição", if i.publishers == i.developers { String::new() } else { i.publishers.clone() }),
                ("Lançamento", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }),
                ("Gênero", i.genres.clone()),
            ];
            if i.metacritic > 0 { d.push(("Metacritic", if i.meta_usuarios > 0 { format!("{} · usuários {},{}", i.metacritic, i.meta_usuarios / 10, i.meta_usuarios % 10) } else { i.metacritic.to_string() })); }
            if !i.reviews.is_empty() { d.push((if i.fonte_avaliacoes.is_empty() { "Na Steam" } else { "No LaunchBox" }, format!("{}% positivas", i.reviews_pct))); }
            if !i.jogadores.is_empty() { d.push(("Jogadores", i.jogadores.clone())); }
            d.push(("Controle", match i.controller { 2 => "Suporte total", 1 => "Suporte parcial", _ => "" }.into()));
            d
        }
        None => vec![("Loja", if ui.detail_appid > 0 { "Esperando a loja…" } else { "Sem informações" }.into())],
    };
    dados.push(("Origem", lib.source[jogo].label().into()));
    if lib.source[jogo] != Source::Catalogue {
        dados.push(("Tamanho", ui.detail_tamanho.clone()));
        dados.push(("Gráficos", ui.detail_api.clone()));
    }
    for (rotulo, valor) in dados.iter().filter(|d| !d.1.is_empty()) {
        if ly > y + 490.0 { break; }
        ly += linha(t, x + 24.0, ly, rotulo, valor, 2);
    }

    let x = x + 536.0;
    caixa(t, x, "Descrição");
    let texto = info.map(|i| i.description.as_str()).filter(|d| !d.is_empty()).unwrap_or("A loja não trouxe a descrição deste jogo.");
    for (n, l) in t.quebra(F21, texto, 456.0, 15).iter().enumerate() {
        t.diz(F21, x + 24.0, y + 70.0 + n as f32 * 30.0, l, TEXTO);
    }

    if let Some(i) = info.filter(|i| !i.hltb.is_empty()) {
        let x = x + 536.0;
        caixa(t, x, "Tempo para zerar");
        let mut ly = y + 54.0;
        for (rotulo, duracao) in &i.hltb { ly += linha(t, x + 24.0, ly, rotulo, duracao, 1); }
        t.diz(F18, x + 24.0, y + 506.0, "Pelo HowLongToBeat", alpha(TEXTO, 0.55));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_micro_trailer_vai_e_volta_como_no_original() {
        use crate::temas::VideoFundo::*;
        for (t, v) in [(0.0, 0.0), (0.25, 0.5), (5.0, 1.0), (11.75, 0.5), (13.0, 0.0), (17.9, 0.0), (23.0, 1.0)] {
            assert!((video_aparece(Micro, t) - v).abs() < 0.01, "{t}");
        }
        assert_eq!((video_aparece(Trailer, 13.0), video_aparece(Nenhum, 5.0)), (1.0, 0.0));
    }

    #[test]
    fn a_grade_tem_cinco_colunas_nas_medidas_do_console() {
        let m = Medidas::de(1920.0);
        assert_eq!((m.x, m.lado.round(), m.passo.round()), (172.0, 296.0, 320.0));
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (3840.0, 2160.0), (2560.0, 1080.0)] {
            let g = grade(w, h, 164);
            assert_eq!((g.columns, g.rows), (5, 33));
            assert!(g.height >= g.cell_h, "{w}x{h}");
            assert!(g.x + g.width <= w, "{w}x{h}");
        }
    }

    #[test]
    fn a_pagina_do_jogo_desce_e_sobe_pulando_o_que_nao_existe() {
        let mut ui = UiState::default();
        let mut p = |ui: &mut UiState, c, b, e, d, a| passo_da_ficha(ui, c, b, e, d, a);
        assert!(p(&mut ui, 0, 1, 0, 0, false));
        assert_eq!(ui.ps5.secao, S_TEXTOS);
        p(&mut ui, 1, 0, 0, 0, false);
        assert_eq!(ui.ps5.secao, S_BOTOES);
        (ui.media_count, ui.ps5.cartoes) = (3, std::cell::Cell::new(3));
        for esperado in [S_CARTOES, S_MIDIA, S_TEXTOS, S_TEXTOS] {
            p(&mut ui, 0, 1, 0, 0, false);
            assert_eq!(ui.ps5.secao, esperado);
        }
        p(&mut ui, 1, 0, 0, 0, false);
        assert!(p(&mut ui, 0, 0, 1, 0, false));
        assert_eq!((ui.ps5.secao, ui.media_index), (S_MIDIA, 2));
        p(&mut ui, 0, 0, 0, 0, true);
        assert!(ui.ps5.zoom);
        assert!(voltar_na_ficha(&mut ui) && !ui.ps5.zoom);
        p(&mut ui, 1, 0, 0, 0, false);
        // O cartão dos troféus abre a lista; o dos amigos, a tela deles.
        p(&mut ui, 0, 0, 0, 0, true);
        assert_eq!(ui.detail_tab, 1);
        ui.detail_tab = 0;
        p(&mut ui, 0, 0, 0, 5, false);
        assert_eq!(ui.ps5.cartao, 1);
        p(&mut ui, 0, 0, 0, 0, true);
        assert_eq!(ui.screen, Screen::Social);
    }

    #[test]
    fn os_tres_pontos_guardam_o_resto_das_acoes() {
        let mut ui = UiState { detail_apagavel: true, ..Default::default() };
        let acoes = layout::DetailAction::da_ficha(&ui);
        let apagar = acoes.iter().position(|a| *a == layout::DetailAction::Delete).unwrap();
        assert!(!passo_da_ficha(&mut ui, 0, 0, 0, 0, true), "o A no botão grande é o de jogar");
        assert_eq!(ui.detail_action, 0);
        passo_da_ficha(&mut ui, 0, 0, 0, 1, false);
        assert!(passo_da_ficha(&mut ui, 0, 0, 0, 0, true));
        assert_eq!((ui.ps5.mais, ui.detail_action), (2, 1));
        passo_da_ficha(&mut ui, 0, 9, 0, 0, false);
        assert_eq!(ui.detail_action, acoes.len() - 1);
        ui.detail_action = apagar;
        // Apagar pede dois toques, com o menu aberto; o B desiste.
        assert!(!passo_da_ficha(&mut ui, 0, 0, 0, 0, true));
        assert_eq!(ui.ps5.mais, 2);
        ui.apagar_armado = true;
        assert!(voltar_na_ficha(&mut ui));
        assert_eq!((ui.ps5.mais, ui.detail_action, ui.apagar_armado), (1, 0, false));
        assert!(!voltar_na_ficha(&mut ui));
    }

    #[test]
    fn as_tacas_saem_da_raridade_e_a_platina_do_jogo_completo() {
        assert_eq!([Some(3.0), Some(12.0), Some(80.0), Some(-1.0), None].map(taca_de), [Some(1), Some(2), Some(3), None, None]);
        let c = |r| crate::perfil::Conquista { obtida: true, raridade: r, ..Default::default() };
        let p = crate::perfil::Perfil {
            jogos: vec![
                crate::perfil::Jogo { obtidas: 3, total: 3, conquistas: vec![c(5.0), c(20.0), c(60.0)], ..Default::default() },
                crate::perfil::Jogo { obtidas: 1, total: 9, conquistas: vec![c(-1.0)], ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(resumir(&p), Resumo { obtidos: 4, tacas: [1, 1, 1, 1] });
    }

    #[test]
    fn os_numeros_saem_como_o_console_escreve() {
        assert_eq!((milhar(972).as_str(), milhar(1234).as_str()), ("972", "1.234"));
        assert_eq!((tamanho(764_800_000_000).as_str(), tamanho(1_890_000_000_000).as_str()), ("764,8 GB", "1,89 TB"));
        assert_eq!((horas(9840).as_str(), horas(35).as_str()), ("164h", "35min"));
    }
}
