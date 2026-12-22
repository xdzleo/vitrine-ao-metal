//! O tema PS5ish: a dash do tema de mesmo nome para o Playnite, de davidkgriggs, refeita em
//! Rust sobre o desenho do Tungsten.
//!
//! AS MEDIDAS, AS CORES E OS TEMPOS SÃO OS DO ORIGINAL (versão 5.0.3, licença MIT, ver
//! `assets/temas/ps5ish/LICENSE`): a régua é a de 1920×1080 dele, e cada número aqui saiu do
//! XAML ou das telas que o autor publicou. OS ÍCONES E A FOTO DE FUNDO DA GRADE são os
//! arquivos do próprio tema, no tamanho em que ele os desenha (ver `ps5ish_folha.rs`). As
//! fotos dos jogos vêm de onde o Playnite as busca para o tema: a capa vertical da Steam,
//! recortada no meio; a arte larga (`library_hero`) no fundo; e o `logo.png` da loja.
//!
//! O QUE É TELA DO PS5ISH: o Início (a fileira de blocos, a loja e "todos os jogos"), a grade
//! de todos os jogos e a ficha. O resto do Tungsten (Configurações, Downloads, amigos) usa as
//! mesmas telas de sempre nas cores daqui: ver `temas::cor`.
//!
//! A NAVEGAÇÃO do Início mora aqui (`passo`) e devolve as mesmas `Action` do console, para o
//! laço principal não ganhar um segundo caminho de abrir jogo, ajustes ou downloads. As
//! fileiras são as do `console_model::State`: 0 o alto, 1 os botões, 2 os jogos (o mesmo
//! número da prateleira), e as daqui em diante.

use crate::{
    console_layout::text,
    console_model::{Action, Input, Page, State},
    glass,
    layout::{self, Focus, Fonts, Grid, QuadList, Screen, UiState, SOURCES},
    library::{Library, Source},
    listas::Prateleira,
    ps5ish_folha::{self as folha, Img},
    motion::mix,
    settings_screen::symbol,
    system_icons as icon,
    text::{Atlas, Font, FontKey, Weight},
    theme::{alpha, Color, Theme},
};

/// Quantos jogos a fileira mostra, entre a loja e "todos os jogos".
pub const VAGAS: usize = 12;

pub const TOPO: usize = 0;
pub const BOTOES: usize = 1;
pub const FILEIRA: usize = 2;
pub const LOJA: usize = 3;
pub const MAIS: usize = 4;
pub const MENU: usize = 5;

/* ------------------------------------------------------------------ */
/* Letras                                                             */
/* ------------------------------------------------------------------ */

const LEVE: &str = "Segoe UI Light";
const MEIA: &str = "Segoe UI Semibold";
const LATO: &str = "Lato";
/// Os tamanhos do tema, em 1080p.
pub(crate) const LETRAS: [(f32, Weight, &str); 37] = [
    (52.0, Weight::Light, LEVE),
    (40.0, Weight::Light, LEVE),
    (36.0, Weight::Light, LEVE),
    (32.0, Weight::Light, LEVE),
    (30.0, Weight::Light, LEVE),
    (28.0, Weight::Light, LEVE),
    (26.0, Weight::Light, LEVE),
    (22.0, Weight::Light, LEVE),
    (40.0, Weight::Bold, LATO),
    (30.0, Weight::Bold, LATO),
    (24.0, Weight::DemiBold, MEIA),
    (22.0, Weight::DemiBold, MEIA),
    (17.0, Weight::DemiBold, MEIA),
    // Os ícones do menu: o Segoe Fluent Icons do Windows, `FontSize="24"` (MainMenu.xaml).
    (24.0, Weight::Normal, crate::system_icons::RESERVA),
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
];
pub(crate) const L52: usize = 0;
pub(crate) const L40: usize = 1;
const L36: usize = 2;
const L32: usize = 3;
const L30: usize = 4;
const L28: usize = 5;
const L26: usize = 6;
const L22: usize = 7;
const B40: usize = 8;
const B30: usize = 9;
const S24: usize = 10;
pub(crate) const S22: usize = 11;
const S17: usize = 12;
const ICONE24: usize = 13;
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
/* Cores (Constants.xaml)                                              */
/* ------------------------------------------------------------------ */

pub(crate) const fn argb(v: u32) -> Color {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, (v >> 24) as f32 / 255.0]
}
const ALTO: Color = argb(0xff090c13);
const PE: Color = argb(0xff181a1e);
const TEXTO: Color = argb(0xfff5f5f5);
const ESCURO: Color = argb(0xff282828);
pub(crate) const BRANCO: Color = [1.0; 4];
const PRETO: Color = [0.0, 0.0, 0.0, 1.0];
const REPOUSO: Color = argb(0x40808080);
const ACESO: Color = argb(0xfff2f2f2);
const CAIXA: Color = argb(0xb9000000);
const LADRILHO: Color = argb(0x80100100);
const ONLINE: Color = argb(0xff00ff48);
const AVISO: Color = argb(0xff00a4ff);

/* ------------------------------------------------------------------ */
/* Estado e tempo                                                      */
/* ------------------------------------------------------------------ */

/// Um tempo que já passou faz muito: o que começa assim está em repouso.
pub(crate) const FAZ_TEMPO: f32 = 99.0;
/// A abertura do tema (`AnimatedIntro`, Main.xaml) some aos 2 s: `IntroTimespan` (1 s) mais
/// o segundo em que o quadro apaga. Só então a fileira e os botões do alto começam a entrar.
const ABERTURA: f32 = 2.0;

#[derive(Clone, Debug)]
pub struct Estado {
    /// A fileira já recebeu o foco nesta visita ao Início.
    pub entrou: bool,
    /// Ficha: 0 os botões, 1 a mídia, 2 os painéis de texto.
    pub secao: usize,
    /// Ficha: a mídia na tela inteira.
    pub zoom: bool,
    /// De que bloco é a página (jogo, loja ou todos), mesmo com o foco no alto.
    base: usize,
    /// Para onde o foco volta: quem entrou no Catálogo pela loja volta na loja.
    volta: usize,
    foco_id: u64,
    pagina_id: u64,
    tela_id: u64,
    ficha_id: (usize, u32),
    /// Segundos desde que o foco, a página e a tela mudaram.
    foco_t: f32,
    pagina_t: f32,
    tela_t: f32,
    /// O relógio do anel, que não recomeça.
    intro_t: f32,
    /// Segundos desde que o Início apareceu pela primeira vez: a abertura do tema.
    abertura_t: f32,
    /// Só nas capturas (`--abertura-em`): a abertura parada num instante.
    abertura_fixa: Option<f32>,
    pos: Corrida,
    rolagem: Corrida,
    zoom_c: Corrida,
    midia_c: Corrida,
    /// Segundos desde o primeiro quadro do vídeo de fundo.
    video_t: f32,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            entrou: false, secao: 0, zoom: false, base: FILEIRA, volta: FILEIRA,
            foco_id: 0, pagina_id: 0, tela_id: 0, ficha_id: (usize::MAX, 0),
            foco_t: FAZ_TEMPO, pagina_t: FAZ_TEMPO, tela_t: FAZ_TEMPO, intro_t: 0.0,
            abertura_t: 0.0, abertura_fixa: None,
            pos: Corrida::em(1.0), rolagem: Corrida::em(0.0), zoom_c: Corrida::em(0.0), midia_c: Corrida::em(0.0), video_t: 0.0,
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
fn seno(x: f32) -> f32 {
    0.5 - 0.5 * (x.clamp(0.0, 1.0) * std::f32::consts::PI).cos()
}
/// `SineEase EaseIn`.
fn seno_entrando(x: f32) -> f32 {
    1.0 - (x.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()
}
/// De 0 a 1, começando em `em` e durando `dura`.
pub(crate) fn trecho(t: f32, em: f32, dura: f32) -> f32 {
    ((t - em) / dura).clamp(0.0, 1.0)
}

const ANDAR: f32 = 0.10;
const ROLAR: f32 = 0.30;
const ACENDER: f32 = 0.20;

pub(crate) fn mistura(partes: &[u64]) -> u64 {
    partes.iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ p).wrapping_mul(0x100_0000_01b3))
}

/// Onde o foco está, num número: muda quando o foco muda de lugar (o anel recomeça, e o
/// `navigation.wav` toca).
pub fn foco_do_som(ui: &UiState) -> u64 {
    mistura(&[ui.screen as u64, ui.console.row as u64, ui.console.selected as u64, ui.detail_action as u64, ui.ps5.secao as u64, ui.selected as u64,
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
    let e = &mut ui.ps5;
    e.video_t = if video { e.video_t + dt } else { 0.0 };
    if no_inicio {
        e.base = match linha { FILEIRA | BOTOES => FILEIRA, LOJA => LOJA, MAIS => MAIS, _ => e.base };
        if n == 0 && e.base == FILEIRA { e.base = LOJA; }
    }
    let alvo = match e.base { LOJA => 0.0, MAIS => n as f32 + 1.0, _ => (if linha == FILEIRA { sel } else { ui.console.pick }).min(n.saturating_sub(1)) as f32 + 1.0 };
    if tela == Screen::Detail && ficha != e.ficha_id {
        e.ficha_id = ficha;
        e.secao = 0;
        e.zoom = false;
        e.rolagem = Corrida::em(0.0);
        e.zoom_c = Corrida::em(0.0);
        e.midia_c = Corrida::em(0.0);
    }
    let rola = match e.secao { 1 => 350.0, 2 => 800.0, _ => 0.0 };
    let zoom = e.zoom as u8 as f32;
    let midia = (e.secao == 1) as u8 as f32;
    if reduzido {
        (e.foco_t, e.pagina_t, e.tela_t, e.intro_t) = (FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO, FAZ_TEMPO);
        e.abertura_t = FAZ_TEMPO;
    }
    // A captura de um instante: a abertura e, depois dela, a entrada da fileira.
    if let Some(t) = e.abertura_fixa {
        (e.abertura_t, e.intro_t) = (t, (t - ABERTURA).max(0.0));
    }
    if reduzido {
        e.pos = Corrida::em(alvo);
        e.rolagem = Corrida::em(rola);
        e.zoom_c = Corrida::em(zoom);
        e.midia_c = Corrida::em(midia);
        (e.foco_id, e.tela_id) = (foco, tela as u64);
        return false;
    }
    // O anel conta em laço: o relógio dele volta antes de perder a precisão.
    let soma = |t: &mut f32, id: &mut u64, novo: u64| {
        if *id != novo { *id = novo; *t = 0.0; } else { *t += dt; }
    };
    soma(&mut e.foco_t, &mut e.foco_id, foco);
    if e.foco_t > 360.0 { e.foco_t -= 324.0; }
    let pagina = if no_inicio { mistura(&[e.base as u64, ui.home_feature as u64]) } else { e.pagina_id };
    soma(&mut e.pagina_t, &mut e.pagina_id, pagina);
    soma(&mut e.tela_t, &mut e.tela_id, tela as u64);
    e.pagina_t = e.pagina_t.min(FAZ_TEMPO);
    e.tela_t = e.tela_t.min(FAZ_TEMPO);
    if no_inicio && e.abertura_fixa.is_none() {
        e.abertura_t = (e.abertura_t + dt).min(FAZ_TEMPO);
        if n > 0 && e.abertura_t >= ABERTURA { e.intro_t = (e.intro_t + dt).min(FAZ_TEMPO); }
    }
    let mut anda = e.pos.ir(alvo, dt, ANDAR);
    anda |= e.rolagem.ir(rola, dt, ROLAR);
    anda |= e.zoom_c.ir(zoom, dt, ACENDER);
    anda |= e.midia_c.ir(midia, dt, ACENDER);
    anda || e.foco_t < 1.0 || e.pagina_t < 1.3 || e.tela_t < 0.6 || (no_inicio && (e.abertura_t < ABERTURA || e.intro_t < 3.0))
}

/// A página do Início é a de um jogo, e a abertura já passou: o vídeo de fundo pode tocar.
pub fn pede_video(ui: &UiState) -> bool {
    use crate::temas::VideoFundo;
    ui.tema == crate::temas::Tema::Ps5ish && ui.screen == Screen::Console && ui.console.page == Page::Home
        && ui.ps5.base == FILEIRA && ui.ps5.abertura_t >= ABERTURA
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
    ui.tema == crate::temas::Tema::Ps5ish && !ui.motion.reduced && match ui.screen {
        Screen::Console => ui.console.page == Page::Home,
        Screen::Library => ui.keyboard.is_none() && !ui.seletor_console,
        Screen::Detail => !ui.download_sheet && !ui.jogo_ajustes,
        _ => false,
    }
}

/* ------------------------------------------------------------------ */
/* Navegação                                                           */
/* ------------------------------------------------------------------ */

/// O menu que a foto do perfil abre (o "main menu" do original).
const ITENS_DO_MENU: [(&str, char); 8] = [
    ("Perfil", icon::ACCOUNT),
    ("Amigos", icon::PEOPLE),
    ("Downloads", icon::DOWNLOAD),
    ("Aplicativos", icon::APPS),
    ("Todos os jogos", icon::LIBRARY),
    ("Catálogo", icon::SHOP),
    ("Configurações", icon::SETTINGS),
    ("Energia", icon::POWER),
];

/// O foco na fileira, no jogo em que ela está; sem jogos, na loja.
fn a_fileira(c: &mut State, jogos: usize) {
    (c.row, c.selected) = if jogos > 0 { (FILEIRA, c.pick.min(jogos - 1)) } else { (LOJA, 0) };
}

/// De que jogo é a página: o da fileira (na loja, o último dela, que fica por baixo da foto).
pub fn destaque(ui: &UiState) -> u32 {
    let (linha, sel) = (ui.console.row, ui.console.selected);
    let n = if linha == FILEIRA { sel } else { ui.console.pick };
    ui.home_games[n.min(ui.home_count.saturating_sub(1))]
}

/// Saiu do Início: a próxima visita põe o foco de novo onde ele deve estar.
pub fn sair(ui: &mut UiState) {
    if ui.ps5.entrou { ui.ps5.volta = ui.ps5.base; }
    ui.ps5.entrou = false;
}

/// O Início acabou de aparecer: o foco começa nos jogos, e não no alto. Espera a biblioteca
/// chegar, mas não tira o foco de quem já apertou alguma coisa.
pub fn chegar(ui: &mut UiState, apertou: bool) {
    let n = ui.home_count;
    if !ui.ps5.entrou {
        if n > 0 || apertou {
            if ui.console.row == TOPO || ui.console.row == LOJA {
                match ui.ps5.volta {
                    volta @ (LOJA | MAIS) => (ui.console.row, ui.console.selected) = (volta, 0),
                    _ => a_fileira(&mut ui.console, n),
                }
            }
            ui.ps5.entrou = true;
        } else if ui.console.row == TOPO {
            (ui.console.row, ui.console.selected) = (LOJA, 0);
        }
    }
    if n == 0 && matches!(ui.console.row, FILEIRA | BOTOES) { (ui.console.row, ui.console.selected) = (LOJA, 0); }
}

/// Quantos botões a página do jogo tem: com o trailer no fundo, mais o de parar e o do som.
pub fn botoes(video: crate::temas::VideoFundo) -> usize {
    if video == crate::temas::VideoFundo::Trailer { 4 } else { 2 }
}

/// Um passo do controle no Início. `aberto`: o jogo da página é o que está rodando.
pub fn passo(c: &mut State, i: Input, jogos: usize, aberto: bool, botoes: usize) -> Action {
    if c.busy {
        if !i.back { return Action::None; }
        c.busy = false;
    }
    c.cheia = false;
    if c.row == TOPO { c.selected = c.selected.min(2); }
    // A lista pode ter mudado de tamanho desde o último aperto: o foco (e os botões) ficam
    // sempre num jogo que existe, qualquer que seja o caminho que o aperto tome abaixo.
    match c.row {
        FILEIRA | BOTOES if jogos == 0 => (c.row, c.selected) = (LOJA, 0),
        FILEIRA => c.selected = c.selected.min(jogos - 1),
        BOTOES => { c.pick = c.pick.min(jogos - 1); c.selected = c.selected.min(botoes - 1); }
        _ => {}
    }
    if i.back {
        match c.row {
            MENU => (c.row, c.selected) = (TOPO, 2),
            // Na fileira, o B volta para o primeiro jogo.
            FILEIRA | MAIS | LOJA => { c.pick = 0; a_fileira(c, jogos); }
            _ => a_fileira(c, jogos),
        }
        return Action::None;
    }
    let lista = (i.tab_next || i.filter_next) as i8 - (i.tab_prev || i.filter_prev) as i8;
    if lista != 0 && c.row != MENU {
        return Action::Prateleira(lista);
    }
    let anda = |sel: usize, fim: usize| sel.saturating_add(i.right as usize).min(fim).saturating_sub(i.left as usize);
    match c.row {
        TOPO => {
            c.selected = anda(c.selected, 2);
            if i.down > 0 {
                a_fileira(c, jogos);
            } else if i.accept {
                match c.selected {
                    0 => return Action::Buscar,
                    1 => return Action::Settings,
                    _ => (c.row, c.selected) = (MENU, 0),
                }
            }
        }
        MENU => {
            c.selected = c.selected.saturating_add(i.down as usize).min(ITENS_DO_MENU.len() - 1).saturating_sub(i.up as usize);
            if i.accept {
                let qual = c.selected;
                (c.row, c.selected) = (TOPO, 2);
                return match qual {
                    0 => Action::Profile,
                    1 => Action::Friends,
                    2 => Action::Downloads,
                    3 => Action::Apps,
                    4 => Action::Library,
                    5 => Action::Catalogue,
                    6 => Action::Settings,
                    _ => {
                        c.open(Page::Power);
                        c.energia_do_inicio = true;
                        Action::None
                    }
                };
            }
        }
        BOTOES => {
            c.selected = anda(c.selected, botoes - 1);
            if i.up > 0 {
                a_fileira(c, jogos);
            } else if i.accept {
                return match c.selected {
                    0 if aberto => Action::Resume,
                    0 => Action::Jogar(c.pick),
                    1 => Action::Game(c.pick),
                    2 => Action::VideoTocar,
                    _ => Action::VideoSom,
                };
            }
        }
        _ => {
            /* A FAIXA INTEIRA É UMA LINHA SÓ: a loja, os jogos e "todos os jogos". */
            let fim = jogos + 1;
            let aqui = match c.row { LOJA => 0, MAIS => fim, _ => c.selected.min(jogos.saturating_sub(1)) + 1 };
            let aqui = anda(aqui, fim);
            (c.row, c.selected) = if aqui == 0 { (LOJA, 0) } else if aqui == fim { (MAIS, 0) } else { (FILEIRA, aqui - 1) };
            if c.row == FILEIRA { c.pick = c.selected; }
            if i.up > 0 {
                // Com a loja em foco, os botões do alto não recebem o foco (`Focusable` falso
                // nos estilos do original): para cima não leva a lugar nenhum.
                if c.row != LOJA { (c.row, c.selected) = (TOPO, 0); }
            } else if i.down > 0 || i.accept {
                match c.row {
                    FILEIRA if i.accept => return Action::Game(c.selected),
                    FILEIRA => (c.row, c.selected) = (BOTOES, 0),
                    MAIS => return Action::Library,
                    // A loja abre o Catálogo; a página dela é a foto, sem nada para descer.
                    _ if i.accept => return Action::Catalogue,
                    _ => {}
                }
            } else if i.alternate && c.row == FILEIRA {
                return if aberto { Action::Resume } else { Action::Jogar(c.selected) };
            }
        }
    }
    Action::None
}

/// Os direcionais na ficha, fora da página de conquistas. `true`: o gesto foi daqui.
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, aceitar: bool) -> bool {
    let tem_midia = ui.media_count > 0;
    let e = &mut ui.ps5;
    for _ in 0..baixo { e.secao = match e.secao { 0 if tem_midia => 1, _ => 2 }; }
    for _ in 0..cima { e.secao = match e.secao { 2 if tem_midia => 1, _ => 0 }; }
    if e.secao != 1 { e.zoom = false; }
    match e.secao {
        0 => cima > 0 || baixo > 0,
        1 => {
            let n = ui.media_count.max(1);
            ui.media_index = (ui.media_index + direita as usize + n - (esquerda as usize % n)) % n;
            if aceitar { e.zoom = !e.zoom; }
            true
        }
        _ => true,
    }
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
        let (x, y) = ((x * s).round(), (cy * s - f.line_height * a * 0.5).round());
        if a == 1.0 { self.list.text(f, x, y, t, cor); } else { self.list.text_scaled(f, x, y, t, cor, a); }
        self.mede(k, t)
    }
    /// Idem, com reticências em `max`.
    pub(crate) fn diz_ate(&mut self, k: usize, x: f32, cy: f32, t: &str, max: f32, cor: Color) -> f32 {
        let (f, s, a) = (self.letra(k), self.r.s, self.amplia());
        let (x, y) = ((x * s).round(), (cy * s - f.line_height * a * 0.5).round());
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
    pub(crate) fn capa(&mut self, lib: &Library, i: usize, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        let s = self.r.s;
        if let Some(&fatia) = self.ui.ps5_capas.get(&(i as u32)) {
            // A capa quadrada: o quadrado está no meio da altura, e o corte pega só ele.
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, fatia as u32, raio * s, 0.5);
        } else if lib.cover[i] >= 0 {
            // `Stretch="UniformToFill"`: a capa vertical cortada igual em cima e embaixo.
            self.list.cover_fill_em(x * s, y * s, w * s, h * s, lib.cover[i] as u32, raio * s, 0.5);
        } else {
            let f = self.letra(if w > 200.0 { S24 } else { S17 });
            crate::library_screen::capa_sem_arte(self.list, f, lib.title(i), x * s, y * s, w * s, h * s, raio * s, s * (w / 200.0).min(1.0));
        }
    }

    /// Uma imagem do tema com o canto em (x, y), no tamanho `w`×`h` da régua. No tamanho em
    /// que a folha foi montada, cada pixel dela cai num pixel da tela; noutro (o bloco que
    /// cresce no foco), a placa amplia. Sem a folha na placa ainda, não desenha nada.
    fn img(&mut self, i: Img, x: f32, y: f32, w: f32, h: f32, opacidade: f32) {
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
    /// Idem, centrada em (cx, cy) e no tamanho do XAML.
    fn img_em(&mut self, i: Img, cx: f32, cy: f32) {
        let (w, h) = folha::tamanho(i);
        self.img(i, cx - w * 0.5, cy - h * 0.5, w, h, 1.0);
    }
    /// Uma das fotos do tema como o original a põe: 2580 de largura esticados na altura da
    /// tela (`Stretch="Fill"`), no meio dela.
    pub(crate) fn foto(&mut self, uv: [f32; 4], opacidade: f32) {
        let s = self.r.s;
        let fw = folha::FOTO_LARGURA;
        self.list.folha((self.r.w - fw) * 0.5 * s, 0.0, fw * s, self.r.h * s, uv, opacidade);
    }
    /// A foto de fundo da grade, com a mesma vinheta por cima.
    fn fundo_da_grade(&mut self, opacidade: f32) {
        let Some(uv) = self.ui.ps5_folha.as_ref().map(|o| o.fundo) else { return };
        self.foto(uv, opacidade);
        self.list.vinheta(self.r.w * self.r.s, self.r.h * self.r.s, opacidade);
    }
    /// A página da loja: a foto do original, sem vinheta.
    fn fundo_da_loja(&mut self, opacidade: f32) {
        let Some(uv) = self.ui.ps5_folha.as_ref().map(|o| o.loja) else { return };
        self.foto(uv, opacidade);
    }

    /// O anel que gira em volta do foco. Aparece crescendo de dentro para fora em 0,3 s e
    /// dá uma volta a cada quatro segundos (`AnimatedCoverBrush`).
    fn anel(&mut self, x: f32, y: f32, w: f32, h: f32, folga: f32, raio: f32, traco: f32) {
        let (t, s, parado) = (self.ui.ps5.foco_t, self.r.s, self.ui.motion.reduced);
        let f = folga * trecho(t, 0.0, 0.3);
        let angulo = if parado { 60.0f32 } else { (t / 4.0).fract() * 359.0 };
        self.list.anel((x - f) * s, (y - f) * s, (w + f * 2.0) * s, (h + f * 2.0) * s, raio * s, traco * s, angulo.to_radians(), 0.8, trecho(t, 0.1, 0.3));
    }
    /// A luz que varre a capa em foco a cada 4,5 s (`AnimatedFlashCover`).
    fn clarao(&mut self, x: f32, y: f32, w: f32, h: f32, raio: f32) {
        if self.ui.motion.reduced { return; }
        let t = self.ui.ps5.foco_t % 4.5;
        let s = self.r.s;
        self.list.clarao(x * s, y * s, w * s, h * s, raio * s, trecho(t, 0.0, 0.6), 0.25 * (1.0 - trecho(t, 0.6, 0.3)));
    }

    /// O botão grande: cinza translúcido em repouso, branco com a letra escura no foco.
    fn pilula(&mut self, x: f32, y: f32, rotulo: &str, foco: bool) -> f32 {
        let w = (self.mede(B30, rotulo) + 160.0).max(300.0);
        self.ret(x, y, w, 70.0, 35.0, if foco { ACESO } else { REPOUSO });
        let tw = self.mede(B30, rotulo);
        self.diz(B30, x + (w - tw) * 0.5, y + 34.0, rotulo, if foco { ESCURO } else { TEXTO });
        if foco { self.anel(x, y, w, 70.0, 4.0, 37.0, 3.0); }
        w
    }
    /// O botão redondo, com o ícone ou os três pontos, e o nome embaixo quando em foco.
    fn bola(&mut self, x: f32, y: f32, d: f32, glifo: Option<char>, nome: &str, foco: bool) {
        self.bola_com(x, y, d, glifo, d * 0.42, nome, foco);
    }
    #[allow(clippy::too_many_arguments)]
    fn bola_com(&mut self, x: f32, y: f32, d: f32, glifo: Option<char>, tamanho: f32, nome: &str, foco: bool) {
        self.ret(x, y, d, d, d * 0.5, if foco { ACESO } else { REPOUSO });
        let cor = if foco { ESCURO } else { TEXTO };
        match glifo {
            Some(g) => self.simbolo(g, x + d * 0.5, y + d * 0.5, tamanho, cor),
            None => for k in -1..=1 { self.ret(x + d * 0.5 + k as f32 * 14.0 - 4.5, y + d * 0.5 - 2.5, 9.0, 9.0, 4.5, cor); },
        }
        if foco {
            self.anel(x, y, d, d, 4.0, d * 0.5 + 4.0, 3.0);
            if !nome.is_empty() {
                let tw = self.mede(L22, nome);
                self.diz(L22, x + (d - tw) * 0.5, y + d + 24.0, nome, TEXTO);
            }
        }
    }

    /// O ícone da plataforma ao lado do nome (`Platforms[0].Icon`, 35 de altura): o da Steam,
    /// o do PC para o que roda no Windows. Os consoles dos Clássicos não têm ícone no tema: a
    /// etiqueta deles segue o desenho dos ícones, preta com o aro cinza. Devolve a largura.
    fn loja(&mut self, fonte: Source, x: f32, cy: f32) -> f32 {
        if self.ui.ps5_folha.is_some() && fonte != Source::Classics {
            let i = if fonte == Source::Steam { Img::Steam } else { Img::Pc };
            let (w, h) = folha::tamanho(i);
            self.img(i, x, cy - h * 0.5, w, h, 1.0);
            return w;
        }
        let nome = fonte.label();
        let (a, b) = match fonte {
            Source::Steam => (0xff1b2838, 0xff2a6a9c),
            Source::Xbox => (0xff0b5c0b, 0xff139213),
            Source::Classics => (0xff6d1f2f, 0xffb0384a),
            Source::Catalogue => (0xff0a4a8c, 0xff0a84d8),
            Source::Recomp => (0xff5a2f00, 0xffa8600c),
            Source::Local => (0xff33363f, 0xff565b68),
        };
        let w = self.mede(S17, nome) + 26.0;
        let s = self.r.s;
        self.list.ramp(x * s, (cy - 16.5) * s, w * s, 33.0 * s, argb(a), argb(b), 3.0 * s);
        self.list.bordered(x * s, (cy - 16.5) * s, w * s, 33.0 * s, [0.0; 4], alpha(BRANCO, 0.35), 1.5 * s, 3.0 * s);
        self.diz(S17, x + 13.0, cy - 0.5, nome, TEXTO);
        w
    }

    /// A taça de ouro do tema, 30 de largura.
    fn taca(&mut self, x: f32, cy: f32) {
        let (w, h) = folha::tamanho(Img::Ouro);
        self.img(Img::Ouro, x, cy - h * 0.5, w, h, 1.0);
    }

    /// O cartão do progresso, com as quatro respostas que o Tungsten tem do jogo.
    fn cartao(&mut self, x: f32, y: f32, lib: &Library, jogo: usize, obtidas: usize, total: usize) {
        // O fundo é a imagem listrada do tema, esticada no cartão, a 75%.
        self.img(Img::Trofeus, x, y, 365.0, 150.0, 0.75);
        let minutos = lib.minutes[jogo];
        let tempo = if minutos >= 60 { format!("{} h", minutos / 60) } else { format!("{minutos} min") };
        let historia = self.ui.play_history.get(lib.target(jogo));
        let (a, va, b, vb) = if total > 0 {
            ("Progresso", format!("{}%", obtidas * 100 / total), "Obtidas", format!("{obtidas}/{total}"))
        } else {
            ("Jogado", tempo.clone(), "Última vez", historia.map(|p| p.label.clone()).unwrap_or_else(|| "Nunca".into()))
        };
        self.diz(L22, x + 20.0, y + 25.5, a, TEXTO);
        self.diz(S24, x + 20.0, y + 56.0, &va, TEXTO);
        self.diz(L22, x + 165.0, y + 25.5, b, TEXTO);
        self.diz_ate(S24, x + 165.0, y + 56.0, &vb, 190.0, TEXTO);
        let cy = y + 105.0;
        if total > 0 {
            self.taca(x + 20.0, cy);
            self.diz(L28, x + 60.0, cy + 3.0, &obtidas.to_string(), TEXTO);
            self.simbolo(icon::CLOCK, x + 178.0, cy, 25.0, TEXTO);
            self.diz(L28, x + 200.0, cy + 3.0, &tempo, TEXTO);
        } else {
            let n = historia.map_or(0, |p| p.sessions as usize);
            self.simbolo(icon::PLAY, x + 33.0, cy, 24.0, TEXTO);
            self.diz(L28, x + 60.0, cy + 3.0, &format!("{n} {}", if n == 1 { "sessão" } else { "sessões" }), TEXTO);
        }
    }

    /// O logotipo do jogo; sem ele, o nome, no mesmo lugar e apoiado na mesma linha.
    fn marca(&mut self, titulo: &str, x: f32, pe: f32) {
        let (ui, s) = (self.ui, self.r.s);
        if ui.logo_de != 0 && ui.logo_de == ui.home_appid {
            let (w, h) = (crate::logo_jogo::W as f32 * 0.5, crate::logo_jogo::H as f32 * 0.5);
            let k = 550.0 / w;
            self.list.logotipo(x * s, (pe - h * k) * s, w * k * s, h * k * s, 1.0);
        } else if ui.home_appid == 0 || ui.logo_falta == ui.home_appid {
            let linhas = self.quebra(L52, titulo, 780.0, 2);
            let alto = self.alto(L52) * 0.95;
            for (n, l) in linhas.iter().enumerate() {
                self.diz(L52, x, pe - alto * (linhas.len() - n) as f32 + alto * 0.5, l, BRANCO);
            }
        }
    }

    /// As abas do alto: os filtros guardados do original.
    fn abas(&mut self, x: f32, cy: f32, vao: f32, nomes: &[&str], aberta: usize, em_foco: Option<usize>, ir: fn(&mut UiState, usize), so_clique: bool) {
        let s = self.r.s;
        let mut x = x;
        for (n, nome) in nomes.iter().enumerate() {
            let on = n == aberta;
            let k = if on { B40 } else { L36 };
            let w = self.mede(k, nome);
            let foco = em_foco == Some(n);
            self.diz(k, x, if on { cy - 1.0 } else { cy }, nome, if foco { BRANCO } else { argb(0xd9e6e6e6) });
            if foco { self.ret(x, cy + 27.0, w, 3.0, 1.5, BRANCO); }
            if so_clique {
                self.list.alvo_agir((x - vao * 0.5) * s, (cy - 30.0) * s, (w + vao) * s, 60.0 * s, ir, n);
            } else {
                self.list.alvo_foco((x - vao * 0.5) * s, (cy - 30.0) * s, (w + vao) * s, 60.0 * s, foco, ir, n);
            }
            x += w + vao;
        }
    }

    /// Busca, ajustes, perfil e a hora. `foco` é qual dos três está em foco.
    fn direita(&mut self, foco: Option<usize>, terceiro: Option<(char, &str)>, ir: fn(&mut UiState, usize)) {
        let (w, s) = (self.r.w, self.r.s);
        let cy = 66.5;
        for (n, (cx, claro, escuro, nome)) in [(w - 518.0, Img::Busca, Img::BuscaEscura, "Buscar"), (w - 403.0, Img::Ajustes, Img::AjustesEscuro, "Configurações")].into_iter().enumerate() {
            let on = foco == Some(n);
            if on { self.disco(cx, cy, nome); }
            // No foco, o original troca a imagem pela versão escura.
            self.img_em(if on { escuro } else { claro }, cx, cy);
            self.list.alvo_foco((cx - 32.0) * s, (cy - 32.0) * s, 64.0 * s, 64.0 * s, on, ir, n);
        }
        let cx = w - 287.0;
        let on = foco == Some(2);
        let avatar = self.ui.avatar;
        match terceiro {
            Some((g, nome)) => {
                if on { self.disco(cx, cy, nome); }
                self.simbolo(g, cx, cy, 33.0, if on { ESCURO } else { BRANCO });
            }
            None => {
                if avatar >= 0 {
                    self.list.icon((cx - 22.5) * s, (cy - 24.5) * s, 45.0 * s, 45.0 * s, avatar as u32, 22.5 * s);
                } else {
                    // Sem foto da conta, a que vem com o tema.
                    self.img(Img::Perfil, cx - 22.5, cy - 24.5, 45.0, 45.0, 1.0);
                }
                if on {
                    self.anel(cx - 22.5, cy - 24.5, 45.0, 45.0, 5.0, 28.0, 3.0);
                    let nome = self.ui.gamertag.as_deref().unwrap_or("Menu");
                    let tw = self.mede(L22, nome);
                    self.diz(L22, cx - tw * 0.5, cy + 41.0, nome, TEXTO);
                }
            }
        }
        // A bolinha: verde de conectado, azul com download andando (a "notificação").
        let baixando = self.ui.downloads_ativos > 0;
        if terceiro.is_none() || baixando {
            self.ret(cx + 13.5, cy + 7.5, 13.0, 13.0, 6.5, if baixando { AVISO } else { ONLINE });
        }
        self.list.alvo_foco((cx - 32.0) * s, (cy - 32.0) * s, 64.0 * s, 64.0 * s, on, ir, 2);
        let hora = self.ui.console_clock.clone();
        let hw = self.mede(L40, &hora);
        self.diz(L40, w - 107.0 - hw, 61.0, &hora, TEXTO);
    }
    fn disco(&mut self, cx: f32, cy: f32, nome: &str) {
        self.ret(cx - 27.5, cy - 27.5, 55.0, 55.0, 27.5, BRANCO);
        self.anel(cx - 27.5, cy - 27.5, 55.0, 55.0, 3.0, 31.0, 3.0);
        let tw = self.mede(L22, nome);
        self.diz(L22, cx - tw * 0.5, cy + 41.0, nome, TEXTO);
    }

    /// O bloco da loja ou o de todos os jogos: a placa escura com o ícone.
    fn placa(&mut self, loja: bool, x: f32, y: f32, d: f32) {
        // `Background="#80100100"` nos dois (Constants.xaml e Button.xaml).
        self.ret(x, y, d, d, d * 25.0 / 168.0, LADRILHO);
        // A imagem ocupa o bloco inteiro, encostada no alto e à esquerda; das duas montadas
        // (105 e 168), a mais perto do tamanho de agora.
        let grande = d > 136.0;
        let i = match (loja, d) {
            (true, _) => if grande { Img::Loja168 } else { Img::Loja105 },
            (false, d) if d < 92.0 => Img::Voltar,
            _ => if grande { Img::Mais168 } else { Img::Mais105 },
        };
        let (w, h) = folha::tamanho(i);
        self.img(i, x, y, d, d * h / w, 1.0);
    }
}

/// O fundo do jogo na tela inteira, com a vinheta do tema. É o que o Playnite dá ao tema
/// (ver `arte_cheia.rs`), e entra e sai esmaecendo, como o `FadeImage` do original: a arte
/// larga de sempre não fica por baixo, porque costuma ser outra imagem.
fn arte(t: &mut Tela, w: f32, h: f32) {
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

/* ------------------------------------------------------------------ */
/* O Início                                                            */
/* ------------------------------------------------------------------ */

/// Onde o bloco `k` da faixa fica com o foco em `foco` (0 a loja, 1.. os jogos, `fim` todos):
/// (x, lado). O em foco tem 168 e fica sempre no mesmo lugar; os outros, 105.
fn bloco(k: usize, foco: usize, fim: usize) -> (f32, f32) {
    let d = k as f32 - foco as f32;
    let mais = if k == fim && k != 0 { 3.0 } else { 0.0 };
    if k == foco {
        (171.0, 168.0)
    } else if k < foco {
        // Só a loja encosta 3,5 px mais longe do foco, como no original.
        (46.5 + 114.0 * (d + 1.0) + if k == 0 { 3.5 } else { 0.0 }, 105.0)
    } else {
        (358.5 + 114.0 * (d - 1.0) + mais, 105.0)
    }
}

/// O Início. Ver o topo do arquivo para as fileiras.
#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| inicio_exato(&mut Tela { list, atlas, fonts, ui, r: regua(w, h) }, lib, w, h));
}

fn inicio_exato(t: &mut Tela, lib: &Library, w: f32, h: f32) {
    let ui = t.ui;
    let e = &ui.ps5;
    let (linha, n) = (ui.console.row, ui.home_count);
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    let jogo = Some(ui.home_feature as usize).filter(|&i| i < lib.len());
    let intro = if ui.motion.reduced && e.abertura_fixa.is_none() { FAZ_TEMPO } else { e.intro_t };
    let nova = e.pagina_t;
    let visita = trecho(e.tela_t, 0.0, ACENDER);

    /* ---------------- o fundo ---------------- */
    arte(t, w, h);
    match e.base {
        // A loja em foco: a foto da página da loja do original acende em 0,4 s (e some de
        // uma vez quando o foco sai, como lá).
        LOJA => t.fundo_da_loja(trecho(nova, 0.0, 0.4)),
        // "Todos os jogos" em foco: a foto da grade acende por cima em 0,4 s.
        MAIS => t.fundo_da_grade(trecho(nova, 0.0, 0.4)),
        _ => {}
    }

    /* ---------------- o alto ---------------- */
    let no_alto = (linha == TOPO).then_some(ui.console.selected).or((linha == MENU).then_some(2));
    let nomes: [&str; 4] = Prateleira::TODAS.map(|p| if p == Prateleira::Recentes { "Jogos" } else { p.nome() });
    let aberta = Prateleira::TODAS.iter().position(|p| *p == ui.prateleira).unwrap_or(0);
    t.abas(90.0, 63.0, 62.0, &nomes, aberta, None, |ui, i| ui.prateleira = Prateleira::TODAS[i], true);
    t.direita(no_alto, None, |ui, i| {
        if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
        (ui.console.row, ui.console.selected) = (TOPO, i);
    });

    /* ---------------- a abertura ---------------- */
    // Até ela sumir, a fileira e a página esperam (as condições `AnimatedIntro Hidden`).
    if e.abertura_t < ABERTURA {
        abertura(t, w, h, e.abertura_t);
        if linha == MENU { menu(t, w, h); }
        return;
    }

    /* ---------------- a faixa de blocos ---------------- */
    let fim = n + 1;
    let pos = e.pos.agora(ANDAR).clamp(0.0, fim as f32);
    let (a, z) = (pos.floor() as usize, pos.ceil() as usize);
    let f = pos - a as f32;
    let onde = |k: usize| {
        let (xa, la) = bloco(k, a, fim);
        let (xz, lz) = bloco(k, z, fim);
        (mix(xa, xz, f), mix(la, lz, f))
    };
    /* A ENTRADA, NOS TEMPOS DO XAML (a partir de quando a abertura some): a faixa inteira
     * (`XMB`) chega da direita, 600 em 0,5 s, `SineEase EaseIn`; a loja cresce de 0,25 a 1 em
     * 0,5 s, linear; o recipiente dos jogos (`ROW OF GAMES`) cresce de 0,25 a 1 a partir de
     * 0,2 s, em 0,5 s, em torno de (0,5; 0,25) dele; cada jogo cresce de 0 ao tamanho dele em
     * 1 s, um 0,1 s depois do outro (o primeiro em 0,1 s, `Intro_0` a `Intro_14`), pelo meio
     * de cima; e "todos os jogos" cresce de 0 a 1 em 1 s a partir de 1,4 s, do canto. */
    let desliza = 600.0 * (1.0 - seno_entrando(trecho(intro, 0.0, 0.5)));
    let fileira = 0.25 + 0.75 * seno(trecho(intro, 0.2, 0.5));
    // Com a loja em foco a faixa inteira desce cinco pixels, como no original.
    let y = 125.0 + 5.0 * (1.0 - pos).clamp(0.0, 1.0);
    let (centro_x, centro_y) = {
        let ((xa, _), (xz, dz)) = (onde(1), onde(fim));
        ((xa + xz + dz) * 0.5 + desliza, y + 168.0 * 0.25)
    };
    let na_faixa = matches!(linha, FILEIRA | LOJA | MAIS);
    let foco = match e.base { LOJA => 0, MAIS => fim, _ => (if linha == FILEIRA { ui.console.selected } else { ui.console.pick }) + 1 };
    let ao_bloco: fn(&mut UiState, usize) = |ui, k| {
        let fim = ui.home_count + 1;
        (ui.console.row, ui.console.selected) = if k == 0 { (LOJA, 0) } else if k >= fim { (MAIS, 0) } else { (FILEIRA, k - 1) };
        if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
    };
    for k in 0..=fim {
        let (x, d) = onde(k);
        let x = x + desliza;
        if x + d < -10.0 || x > rw + 10.0 { continue; }
        let at = t.list.mark();
        if k == 0 || k == fim {
            t.placa(k == 0, x, y, d);
        } else {
            let i = ui.home_games[k - 1] as usize;
            if i >= lib.len() { continue; }
            let raio = d * 25.0 / 168.0;
            t.capa(lib, i, x, y, d, d, raio);
            let baixando = lib.baixando.get(i).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
            if baixando <= 100 {
                let (m, th) = (d * 0.12, 5.0);
                t.ret(x + m, y + d - m - th, d - m * 2.0, th, th * 0.5, argb(0xa0000000));
                t.ret(x + m, y + d - m - th, ((d - m * 2.0) * baixando as f32 / 100.0).max(th), th, th * 0.5, BRANCO);
            }
            // O jogo aberto leva o ponto verde no canto.
            if ui.home_running as usize == i && !ui.running_name.is_empty() {
                t.ret(x + d - 22.0, y + 10.0, 12.0, 12.0, 6.0, ONLINE);
            }
        }
        if k == foco && na_faixa {
            t.clarao(x, y, d, d, d * 25.0 / 168.0);
            t.anel(x, y, d, d, 6.0, (d + 12.0) * 28.0 / 180.0, 3.0);
        }
        t.list.alvo_foco(x * s, y * s, d * s, d * s, k == foco && na_faixa, ao_bloco, k);
        if k == 0 {
            let e = 0.25 + 0.75 * trecho(intro, 0.0, 0.5);
            if e < 1.0 { t.list.scale_from(at, (x + d * 0.5) * s, (y + d * 0.25) * s, e); }
        } else {
            let (comeco, dura, ox) = if k == fim {
                (1.4, 1.0, x)
            } else if k == 1 {
                (0.0, 0.1, x + d * 0.5)
            } else {
                (0.1 * (k - 2) as f32, 1.0, x + d * 0.5)
            };
            let (e, aparece) = (seno(trecho(intro, comeco, dura)), trecho(intro, comeco, 0.1));
            if e < 1.0 { t.list.scale_from(at, ox * s, y * s, e); }
            if fileira < 1.0 { t.list.scale_from(at, centro_x * s, centro_y * s, fileira); }
            if aparece < 1.0 { t.list.shift_fade(at, 0.0, 0.0, aparece); }
        }
    }

    /* ---------------- o nome, ao lado do bloco em foco ---------------- */
    let at = t.list.mark();
    let largura = match e.base {
        // `StorePageLabel`: Segoe UI Light 32, no lugar do nome do jogo.
        LOJA => t.diz(L32, 360.0, 261.0, "PlayStation Store", TEXTO),
        MAIS => t.diz(L32, 360.0, 256.0, "Todos os jogos", BRANCO),
        _ => if let Some(i) = jogo {
            let lw = t.loja(lib.source[i], 361.0, 261.0);
            lw + 22.0 + t.diz_ate(L32, 361.0 + lw + 22.0, 256.0, lib.title(i), rw - 620.0 - lw, TEXTO)
        } else { 0.0 },
    };
    // O nome: de 0,65 a 1 a partir de 0,6 s, em 0,5 s, linear, em torno de (0,25; 0,1) dele,
    // e acende aos 0,8 s.
    let cresce = 0.65 + 0.35 * trecho(intro, 0.6, 0.5);
    if cresce < 1.0 { t.list.scale_from(at, (360.0 + 0.25 * largura) * s, (236.0 + 0.1 * 45.0) * s, cresce); }
    t.list.shift_fade(at, 0.0, 0.0, trecho(intro, 0.8, 0.1));

    match e.base {
        // O resto da página da loja já está na foto.
        LOJA => {}
        MAIS => previa_de_todos(t, lib),
        _ => if let Some(i) = jogo { pagina_do_jogo(t, lib, i) },
    }
    t.list.shift_fade(at, 0.0, 0.0, visita);

    if n == 0 && ui.prateleira != Prateleira::Recentes && e.base != MAIS {
        t.diz(L26, 480.0, 178.0, "Esta lista ainda está chegando da Steam.", TEXTO);
    }
    if linha == MENU { menu(t, w, h); }
    let _ = rh;
}

/// Embaixo, à esquerda o logotipo e os botões; à direita, um segundo depois, o progresso.
fn pagina_do_jogo(t: &mut Tela, lib: &Library, i: usize) {
    let ui = t.ui;
    let (w, h, s, nova) = (t.r.w, t.r.h, t.r.s, ui.ps5.pagina_t);
    let aberto = !ui.running_name.is_empty() && ui.home_running as usize == i;
    let at = t.list.mark();
    t.marca(lib.title(i), 175.0, h - 315.0);
    let y = h - 245.0;
    let nos_botoes = ui.console.row == BOTOES;
    let rotulo = if aberto { "Retomar" } else { layout::acoes_ficha(lib, i, ui).rotulo };
    let (f0, f1) = (nos_botoes && ui.console.selected == 0, nos_botoes && ui.console.selected == 1);
    let pw = t.pilula(180.0, y, rotulo, f0);
    let ao_botao: fn(&mut UiState, usize) = |ui, i| {
        if ui.console.row == FILEIRA { ui.console.pick = ui.console.selected; }
        (ui.console.row, ui.console.selected) = (BOTOES, i);
    };
    t.list.alvo_foco(180.0 * s, y * s, pw * s, 70.0 * s, f0, ao_botao, 0);
    let bx = 180.0 + pw + 31.0;
    t.bola(bx, y, 70.0, None, "", f1);
    t.list.alvo_foco(bx * s, y * s, 70.0 * s, 70.0 * s, f1, ao_botao, 1);
    let mut fim = bx + 70.0;
    // O trailer no fundo: parar ou tocar, e o som (75 de lado, o ícone de 48, a 30 do "...").
    if botoes(ui.ps5_video) == 4 {
        let glifos = [if ui.ps5_video_parado { icon::PLAY } else { icon::STOP }, if ui.ps5_video_som { icon::VOLUME } else { icon::MUTE }];
        for (n, g) in glifos.into_iter().enumerate() {
            let (vx, vy) = (bx + 100.0 + n as f32 * 85.0, y - 2.5);
            let foco = nos_botoes && ui.console.selected == 2 + n;
            t.bola_com(vx, vy, 75.0, Some(g), 48.0, "", foco);
            t.list.alvo_foco(vx * s, vy * s, 75.0 * s, 75.0 * s, foco, ao_botao, 2 + n);
            fim = vx + 75.0;
        }
    }
    // O preço, para o jogo que a pessoa não tem.
    if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| lib.source[i] == Source::Catalogue && !p.agora.is_empty()) {
        let mut x = fim + 34.0;
        if !p.desconto.is_empty() {
            let dw = t.mede(S22, &p.desconto) + 20.0;
            t.ret(x, y + 17.0, dw, 36.0, 4.0, argb(0xff0072ce));
            t.diz(S22, x + 10.0, y + 34.0, &p.desconto, BRANCO);
            x += dw + 16.0;
        }
        t.diz(S24, x, y + 34.0, &p.agora, TEXTO);
    }
    let p = trecho(nova, 0.3, 0.2);
    t.list.shift_fade(at, 0.0, (1.0 - p) * 50.0 * s, p);

    let at = t.list.mark();
    if lib.source[i] != Source::Catalogue {
        t.cartao(w - 545.0, h - 320.0, lib, i, lib.unlocked[i] as usize, lib.total[i] as usize);
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(nova, 1.0, 0.2));
}

/// A abertura do original (`AnimatedIntro`): um quadro de 1920×1080 esticado na janela
/// inteira (`Viewbox Stretch="Fill"`), por cima de tudo. Ele acende em 0,1 s; de 1 s em
/// diante (`IntroTimespan`) apaga em 1 s, e aos 2 s some. O logotipo acende em 2 s a partir
/// de 1 s, e dois anéis brancos de 5 px crescem de 100 a 400 em 1,5 s apagando, o segundo
/// meio segundo depois do primeiro. Com o quadro apagando enquanto o logotipo acende, ele
/// mal aparece: é assim no original, de fábrica.
fn abertura(t: &mut Tela, w: f32, h: f32, tempo: f32) {
    let quadro = trecho(tempo, 0.0, 0.1) * (1.0 - trecho(tempo, 1.0, 1.0));
    if quadro <= 0.0 {
        return;
    }
    let (sx, sy) = (w / 1920.0, h / 1080.0);
    let (cx, cy) = (960.0 * sx, 540.0 * sy);
    for comeco in [1.0f32, 1.5] {
        if tempo < comeco {
            continue;
        }
        let fase = ((tempo - comeco) / 1.5).fract();
        let (aw, ah) = ((100.0 + 300.0 * fase) * sx, (100.0 + 300.0 * fase) * sy);
        let cor = alpha(BRANCO, (1.0 - fase) * quadro);
        // O miolo é branco transparente, e não preto: o shader mistura a borda com a cor do
        // miolo, e com preto o anel translúcido sairia cinza.
        t.list.bordered(cx - aw * 0.5, cy - ah * 0.5, aw, ah, alpha(BRANCO, 0.0), cor, 5.0 * sx.min(sy), aw.min(ah) * 0.5);
    }
    let logo = trecho(tempo, 1.0, 2.0) * quadro;
    let Some(l) = t.ui.ps5_folha.as_ref().map(|o| o.img[Img::Abertura as usize]).filter(|_| logo > 0.0) else { return };
    let (lw, lh) = (80.0 * sx, 80.0 * sy);
    if (lw - l.px[0]).abs() < 0.75 && (lh - l.px[1]).abs() < 0.75 {
        t.list.folha((cx - l.px[0] * 0.5).round(), (cy - l.px[1] * 0.5).round(), l.px[0], l.px[1], l.uv, logo);
    } else {
        t.list.folha(cx - lw * 0.5, cy - lh * 0.5, lw, lh, l.uv, logo);
    }
}

/// Com "todos os jogos" em foco, a grade aparece embaixo, já nos últimos jogados.
fn previa_de_todos(t: &mut Tela, lib: &Library) {
    let ui = t.ui;
    let g = Medidas::de(t.r.w);
    let at = t.list.mark();
    for k in 0..ui.home_count.min(10) {
        let i = ui.home_games[k] as usize;
        if i >= lib.len() { continue; }
        let (x, y) = (g.x + (k % 5) as f32 * g.passo, 363.0 + (k / 5) as f32 * g.passo);
        t.capa(lib, i, x, y, g.lado, g.lado, 0.0);
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(ui.ps5.pagina_t, 0.0, 0.4) * 0.85);
}

/// O menu principal: 400 de largura, no meio da tela.
fn menu(t: &mut Tela, w: f32, h: f32) {
    let (rw, rh, s, ui) = (t.r.w, t.r.h, t.r.s, t.ui);
    t.list.rect(0.0, 0.0, w, h, argb(0xbb000000), 0.0);
    let ph = 92.0 + ITENS_DO_MENU.len() as f32 * 70.0 + 20.0;
    let (x, y) = ((rw - 400.0) * 0.5, (rh - ph) * 0.5);
    // O degradê do painel: escuro em cima, o cinza do tema no pé.
    t.ret(x, y, 400.0, ph, 10.0, ALTO);
    t.list.shade(x * s, y * s, 400.0 * s, ph * s, PE, 10.0 * s);
    t.diz(S24, x + 20.0, y + 46.0, "Tungsten", TEXTO);
    for (n, (nome, g)) in ITENS_DO_MENU.into_iter().enumerate() {
        let iy = y + 92.0 + n as f32 * 70.0;
        let foco = ui.console.selected == n;
        if foco {
            let pisca = (1.0 - trecho(ui.ps5.foco_t, 0.1, 0.5)) * trecho(ui.ps5.foco_t, 0.0, 0.1);
            t.ret(x + 1.0, iy, 398.0, 70.0, 2.0, alpha(BRANCO, 0.10 + 0.20 * pisca));
            t.anel(x + 1.0, iy, 398.0, 70.0, 0.0, 2.0, 3.0);
        }
        // O glifo no tamanho em que foi rasterizado: pixel a pixel, como no original.
        let (f, a) = (t.letra(ICONE24), t.amplia());
        let lado = f.px as f32 * a;
        symbol(t.list, f, g, ((x + 33.0) * s - lado * 0.5).round(), ((iy + 35.0) * s - lado * 0.5).round(), lado, TEXTO);
        t.diz(L22, x + 66.0, iy + 34.0, nome, TEXTO);
        if nome == "Downloads" && ui.downloads_ativos > 0 {
            t.diz(S22, x + 350.0, iy + 34.0, &ui.downloads_ativos.to_string(), AVISO);
        }
        t.list.alvo_foco(x * s, iy * s, 400.0 * s, 70.0 * s, foco, |ui, i| (ui.console.row, ui.console.selected) = (MENU, i), n);
    }
}

/* ------------------------------------------------------------------ */
/* Todos os jogos (a Biblioteca e o Catálogo)                          */
/* ------------------------------------------------------------------ */

/// A grade de blocos quadrados: cinco colunas, 310 de lado em 1080p.
struct Medidas { x: f32, lado: f32, passo: f32 }

impl Medidas {
    fn de(largura: f32) -> Medidas {
        let util = largura - 148.0 - 145.0;
        let passo = (util + 19.4) / 5.0;
        Medidas { x: 148.0, lado: passo - 19.4, passo }
    }
}
const GRADE_Y: f32 = 363.0;
/// Onde a lista some ao rolar, debaixo do contador.
const GRADE_TOPO: f32 = 255.0;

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
pub fn biblioteca(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, visiveis: &[u32], ui: &UiState, w: f32, h: f32) {
    let r = regua(w, h);
    list.cores_exatas(|list| {
        let t = &mut Tela { list, atlas, fonts, ui, r };
        t.list.fundo_diagonal(w, h, ALTO, PE);
        // A foto do tema para a grade, com a vinheta.
        t.fundo_da_grade(1.0);
        if ui.source_filter != crate::recomp_screen::ABA { blocos(t, theme, lib, visiveis); }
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
    // O bloco de "todos os jogos", pequeno, é a volta para o Início.
    t.placa(false, 50.0, 50.0, 80.0);
    t.list.alvo_agir(50.0 * s, 50.0 * s, 80.0 * s, 80.0 * s, |ui, _| { ui.screen = Screen::Console; ui.console.open(Page::Home); }, 0);
    let catalogo = ui.source_filter == layout::ABA_CATALOGO;
    t.diz(L30, 176.0, 72.0, if catalogo { "Catálogo" } else { "Todos os jogos" }, TEXTO);
    let no_alto = match ui.focus {
        Focus::Header(layout::H_BUSCA) | Focus::Search => Some(0),
        Focus::Header(layout::H_SETTINGS) => Some(1),
        Focus::Header(layout::H_DOWNLOADS) => Some(2),
        _ => None,
    };
    t.direita(no_alto, Some((icon::DOWNLOAD, "Downloads")), |ui, i| ui.focus = Focus::Header([layout::H_BUSCA, layout::H_SETTINGS, layout::H_DOWNLOADS][i]));
    let nomes: Vec<&str> = SOURCES.iter().map(|f| f.0).collect();
    let em_foco = if let Focus::Sources(i) = ui.focus { Some(i) } else { None };
    t.abas(171.0, 141.0, 26.0, &nomes, ui.source_filter, em_foco, |ui, i| ui.focus = Focus::Sources(i), false);
    if ui.source_filter == crate::recomp_screen::ABA { return; }

    let conta = format!("{}: {quantos}", if ui.query.is_empty() { "Jogos neste filtro" } else { "Jogos encontrados" });
    let cw = t.diz(L26, 176.0, 219.0, &conta, TEXTO);
    if !ui.query.is_empty() {
        t.diz_ate(L26, 176.0 + cw + 40.0, 219.0, &format!("Busca: {}", ui.query), 700.0, argb(0xffbfc4cf));
    }
    // A ordem (Catálogo) ou o console (Clássicos): o botão redondo da esquerda abre a lista.
    let (ordem, botao) = if catalogo {
        (format!("Ordenar por: {}", ui.ordem_catalogo.nome()), "[X]")
    } else if ui.source_filter == layout::ABA_CLASSICOS {
        (format!("Console: {}", ui.console_classicos.unwrap_or("todos")), "[X]")
    } else {
        (String::new(), "")
    };
    if !botao.is_empty() {
        let ow = t.mede(L26, &ordem);
        t.diz(L26, rw - 160.0 - ow, 219.0, &ordem, TEXTO);
        t.ret(30.0, 330.0, 80.0, 80.0, 40.0, argb(0x99333333));
        let (fw, fh) = folha::tamanho(Img::Filtros);
        t.img(Img::Filtros, 30.0, 330.0, fw, fh, 1.0);
        let micro = t.atlas.font(t.fonts.micro);
        t.list.prompt(micro, ui, 55.0 * s, 420.0 * s, botao, TEXTO);
        t.list.alvo_agir(30.0 * s, 330.0 * s, 80.0 * s, 80.0 * s, |ui, _| ui.seletor_pedido = true, 0);
    }
    if !ui.running_name.is_empty() || !ui.status.is_empty() {
        let recado = if ui.running_name.is_empty() { ui.status.clone() } else { format!("Aberto agora: {}", ui.running_name) };
        let rw2 = t.mede(L22, &recado).min(760.0);
        t.diz_ate(L22, rw - 160.0 - rw2, 182.0, &recado, 760.0, argb(0xffbfc4cf));
    }
}

fn blocos(t: &mut Tela, theme: &Theme, lib: &Library, visiveis: &[u32]) {
    let ui = t.ui;
    let m = &ui.motion;
    let (s, rh) = (t.r.s, t.r.h);
    let g = Medidas::de(t.r.w);
    let total = visiveis.len();
    if total == 0 { return; }
    let grade_px = grade(t.r.w * s, rh * s, total);
    let vista = m.scroll.get(ui.scroll) / s;
    t.list.set_clip_band(GRADE_TOPO * s, (rh + 10.0) * s);
    t.list.set_clip_feather(mix(1.0, 54.0, (vista / 90.0).clamp(0.0, 1.0)) * s, 1.0);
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
        selos(t, theme, lib, i, x, y, g.lado, foco);
        if foco { titulo_do_bloco(t, lib, i, x, y, g.lado); }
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
        let alto = (825.0 * (rh - GRADE_Y) / (total.div_ceil(5) as f32 * g.passo)).clamp(60.0, 400.0);
        let curso = rh - 262.0 - 40.0 - alto;
        t.ret(t.r.w - 131.0, 262.0 + curso * (vista / max).clamp(0.0, 1.0), 4.0, alto, 1.0, argb(0xff8d919d));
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

/// O bloco em foco: o pé escuro com a loja e o nome sobe em 0,2 s, e o anel por fora.
fn titulo_do_bloco(t: &mut Tela, lib: &Library, i: usize, x: f32, y: f32, d: f32) {
    let ui = t.ui;
    let s = t.r.s;
    let p = if ui.motion.reduced { 1.0 } else { trecho(ui.ps5.foco_t, 0.0, 0.2) };
    let alto = 120.0 * p;
    t.list.shade(x * s, (y + d - alto) * s, d * s, alto * s, argb(0xf2000000), 0.0);
    let at = t.list.mark();
    t.loja(lib.source[i], x + 21.0, y + d - 77.0);
    t.diz_ate(S22, x + 20.0, y + d - 34.0, lib.title(i), d - 40.0, BRANCO);
    if let Some(p) = crate::precos::valendo(&ui.precos, lib.appid[i]).filter(|p| lib.source[i] == Source::Catalogue && !p.agora.is_empty()) {
        let w = t.mede(S22, &p.agora);
        t.diz(S22, x + d - 20.0 - w, y + d - 77.0, &p.agora, BRANCO);
    }
    t.list.shift_fade(at, 0.0, 0.0, p);
    t.clarao(x, y, d, d, 0.0);
    t.anel(x, y, d, d, 2.0, 3.0, 3.0);
}

/* ------------------------------------------------------------------ */
/* A ficha                                                             */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let pagina = list.mark();
    list.cores_exatas(|list| ficha_exata(&mut Tela { list, atlas, fonts, ui, r: regua(w, h) }, lib, jogo, w, h));
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    if aba > 0.0 {
        // A página de conquistas, por cima: a arte continua atrás, escura.
        let r = regua(w, h);
        let at = list.mark();
        list.cores_exatas(|list| {
            let t = &mut Tela { list, atlas, fonts, ui, r };
            t.list.rect(0.0, 0.0, w, h, argb(0xe0070910), 0.0);
            t.capa(lib, jogo, 45.0, 45.0, 85.0, 85.0, 15.0);
            t.diz_ate(L36, 165.0, 87.0, lib.title(jogo), r.w - 500.0, BRANCO);
            t.diz(L28, 170.0, 190.0, "Conquistas", TEXTO);
        });
        let le = lib.source[jogo] != Source::Catalogue || ui.retro == crate::conquistas_retro::Estado::Pronto;
        layout::detail_achievements(list, theme, atlas, fonts, ui, le, 170.0 * r.s, 250.0 * r.s, (r.w - 315.0) * r.s, (r.h - 330.0) * r.s, glass::BRASA, w / 1600.0);
        let micro = atlas.font(fonts.micro);
        list.prompt(micro, ui, 170.0 * r.s, (r.h - 56.0) * r.s, "[LT] Voltar ao jogo   [DPAD] Rolar", glass::SOFT);
        list.shift_fade(at, (1.0 - aba) * 60.0 * r.s, 0.0, aba);
    }
    layout::folhas_da_ficha(list, atlas, fonts, lib, jogo, ui, w, h, pagina);
}

fn ficha_exata(t: &mut Tela, lib: &Library, jogo: usize, w: f32, h: f32) {
    let ui = t.ui;
    let e = &ui.ps5;
    let (rw, rh, s) = (t.r.w, t.r.h, t.r.s);
    let agora = if ui.motion.reduced { FAZ_TEMPO } else { e.tela_t };
    let instalado = lib.source[jogo] != Source::Catalogue;

    arte(t, w, h);
    t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.10), 0.0);
    /* A MÍDIA VIRA O FUNDO quando o foco chega nela, com a tela meio escura; ampliada, o
     * escuro e o resto saem. */
    let (midia, zoom) = (e.midia_c.agora(ACENDER), e.zoom_c.agora(ACENDER));
    if midia > 0.001 && ui.media_ready {
        t.list.media(0.0, 0.0, w, h, midia, 0.5, 0.0);
        t.list.rect(0.0, 0.0, w, h, alpha(PRETO, 0.5 * midia * (1.0 - zoom)), 0.0);
    }
    let resto = t.list.mark();

    /* ---------------- o alto: a capa e o nome chegam dos lugares deles no Início ---------------- */
    let p = trecho(agora, 0.0, 0.2);
    let lado = 85.0 * mix(2.0, 1.0, p);
    t.capa(lib, jogo, 45.0 + 80.0 * (1.0 - p), 45.0 + 30.0 * (1.0 - p), lado, lado, 15.0);
    t.diz_ate(L36, 165.0 + 150.0 * (1.0 - p), 87.0 + 140.0 * (1.0 - p), lib.title(jogo), rw - 620.0, BRANCO);
    t.direita_da_ficha(lib, jogo);

    /* ---------------- o conteúdo, que rola ---------------- */
    let sobe = 160.0 * (1.0 - trecho(agora, 0.0, 0.3)) - e.rolagem.agora(ROLAR);
    let corpo = t.list.mark();
    // A folha dos botões tem 945 em 1080: o que vem depois aparece pela metade no pé.
    let folha = rh - 135.0;
    t.marca(lib.title(jogo), 185.0, folha - 370.0);

    let a = layout::acoes_ficha(lib, jogo, ui);
    let y = folha - 250.0;
    let nos_botoes = e.secao == 0 && ui.detail_tab == 0;
    let acoes = layout::DetailAction::visible_com(ui.detail_ajustavel, ui.detail_apagavel, ui.detail_atualizacao.is_some());
    let mut x = 180.0;
    let ao_botao: fn(&mut UiState, usize) = |ui, i| { ui.ps5.secao = 0; ui.detail_action = i; };
    for (n, acao) in acoes.iter().enumerate() {
        use layout::DetailAction as D;
        let foco = nos_botoes && ui.detail_action == n;
        if n == 0 {
            let pw = t.pilula(x, y, a.rotulo, foco);
            t.list.alvo_foco(x * s, y * s, pw * s, 70.0 * s, foco, ao_botao, 0);
            if let Some(f) = a.fracao {
                t.ret(x + 30.0, y - 20.0, pw - 60.0, 5.0, 2.5, argb(0x50ffffff));
                t.ret(x + 30.0, y - 20.0, ((pw - 60.0) * f).max(5.0), 5.0, 2.5, BRANCO);
            }
            x += pw + 27.0;
            continue;
        }
        let (g, nome) = match acao {
            D::Favorite => (Some(if lib.favorite[jogo] { icon::HEART_FILL } else { icon::HEART }), if lib.favorite[jogo] { "Favorito" } else { "Favoritar" }),
            D::Atualizar => (Some(icon::DOWNLOAD), "Atualizar"),
            D::Delete => (Some(icon::CLOSE), if ui.apagar_armado { "Aperte de novo para apagar" } else { "Apagar" }),
            D::Ajustes => (None, "Ajustes do jogo"),
            _ => (Some(icon::CHEVRON), ""),
        };
        t.bola(x, y, 70.0, g, nome, foco);
        t.list.alvo_foco(x * s, y * s, 70.0 * s, 70.0 * s, foco, ao_botao, n);
        x += 97.0;
    }
    // A legenda fica à direita dos botões: embaixo mora o nome do botão em foco.
    t.diz_ate(L22, x + 8.0, y + 34.0, &a.legenda, (rw - 560.0 - x).max(60.0), argb(0xffd5d8df));

    /* ---------------- o progresso ---------------- */
    let at = t.list.mark();
    let lido = (instalado || ui.retro == crate::conquistas_retro::Estado::Pronto) && !ui.achievements.is_empty();
    let da_loja = ui.detail_info.as_ref().map_or(0, |i| i.achievements_total as usize);
    let (obtidas, total) = if lido {
        (ui.achievements.iter().filter(|a| a.unlocked).count(), ui.achievements.len())
    } else if instalado && lib.total[jogo] > 0 {
        (lib.unlocked[jogo] as usize, lib.total[jogo] as usize)
    } else {
        (0, if instalado { da_loja } else { 0 })
    };
    let cy = folha - 325.0;
    if instalado || total > 0 { t.cartao(rw - 535.0, cy, lib, jogo, obtidas, total); }
    if instalado || da_loja > 0 || lido {
        let micro = t.atlas.font(t.fonts.micro);
        t.list.prompt(micro, ui, (rw - 535.0) * s, (cy + 162.0) * s, "[RT] Conquistas", TEXTO);
        t.list.alvo_agir((rw - 535.0) * s, cy * s, 365.0 * s, 190.0 * s, |ui, _| { ui.detail_tab = 1; ui.achievement_row = 0; }, 0);
    }
    t.list.shift_fade(at, 0.0, 0.0, trecho(agora, 0.3, 0.2));

    midia_da_ficha(t, folha, zoom);
    paineis(t, lib, jogo, folha + if ui.media_count > 0 { 350.0 } else { 0.0 });

    t.list.shift_fade(corpo, 0.0, sobe * s, 1.0);
    if zoom > 0.0 { t.list.shift_fade(resto, 0.0, 0.0, 1.0 - zoom); }
    if zoom > 0.5 {
        let micro = t.atlas.font(t.fonts.micro);
        let n = format!("[A] Sair da tela cheia   [LB] [RB] {} de {}", ui.media_index + 1, ui.media_count);
        t.list.prompt(micro, ui, 60.0 * s, (rh - 64.0) * s, &n, alpha(TEXTO, zoom));
    }
}

impl Tela<'_, '_, '_> {
    /// À direita do nome: a loja, o tamanho e a API, onde no Início ficam os ícones.
    fn direita_da_ficha(&mut self, lib: &Library, jogo: usize) {
        let ui = self.ui;
        let mut x = self.r.w - 107.0;
        let hora = ui.console_clock.clone();
        x -= self.mede(L40, &hora);
        self.diz(L40, x, 61.0, &hora, TEXTO);
        let lw = self.mede(S17, lib.source[jogo].label()) + 26.0;
        x -= lw + 40.0;
        self.loja(lib.source[jogo], x, 66.0);
        if lib.source[jogo] != Source::Catalogue {
            for parte in [&ui.detail_tamanho, &ui.detail_api] {
                if parte.is_empty() { continue; }
                x -= self.mede(L22, parte) + 28.0;
                self.diz(L22, x, 65.0, parte, argb(0xffd5d8df));
            }
        }
    }
}

/// A mídia: o trailer ou a captura, numa janela que só aparece inteira com o foco nela.
fn midia_da_ficha(t: &mut Tela, folha: f32, zoom: f32) {
    let ui = t.ui;
    if ui.media_count == 0 { return; }
    let s = t.r.s;
    let foco = ui.ps5.secao == 1;
    t.diz(L28, 170.0, folha + 21.0, "Mídia", TEXTO);
    let y = folha + 50.0;
    t.ret(170.0, y, 480.0, 272.0, 3.0, PRETO);
    let trailer = ui.media_has_trailer && ui.media_index == 0;
    if ui.media_ready {
        t.list.media(170.0 * s, y * s, 480.0 * s, 272.0 * s, ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 3.0 * s);
    }
    let nome = match ui.media_status {
        3 => "Mídia indisponível".to_string(),
        _ if trailer => "Trailer".to_string(),
        _ => format!("Imagem {}", ui.media_index + 1 - ui.media_has_trailer as usize),
    };
    t.list.shade(170.0 * s, (y + 180.0) * s, 480.0 * s, 92.0 * s, argb(0xc0000000), 3.0 * s);
    t.diz(S22, 190.0, y + 246.0, &nome, TEXTO);
    let conta = format!("{} de {}", ui.media_index + 1, ui.media_count);
    let cw = t.mede(L22, &conta);
    t.diz(L22, 630.0 - cw, y + 246.0, &conta, TEXTO);
    t.bola(661.0, y, 75.0, None, "", false);
    // A seta dupla de ampliar, no lugar dos três pontos.
    t.ret(661.0, y, 75.0, 75.0, 37.5, argb(0xff3a3d45));
    for k in 0..16 { t.ret(684.0 + k as f32 * 1.75, y + 49.5 - k as f32 * 1.75, 3.0, 3.0, 1.5, BRANCO); }
    for (bx, by, bw, bh) in [(700.0, 22.0, 14.0, 3.0), (711.0, 22.0, 3.0, 14.0), (683.0, 50.0, 14.0, 3.0), (683.0, 39.0, 3.0, 14.0)] {
        t.ret(bx, y + by, bw, bh, 1.0, BRANCO);
    }
    if foco && zoom < 0.5 {
        t.clarao(170.0, y, 480.0, 272.0, 3.0);
        t.anel(170.0, y, 480.0, 272.0, 6.0, 6.0, 3.0);
        let micro = t.atlas.font(t.fonts.micro);
        t.list.prompt(micro, ui, 760.0 * s, (y + 24.0) * s, "[A] Tela cheia", TEXTO);
        t.list.prompt(micro, ui, 760.0 * s, (y + 64.0) * s, "[LB] [RB] Trocar", TEXTO);
    }
    t.list.alvo_foco(170.0 * s, y * s, 566.0 * s, 272.0 * s, foco, |ui, _| ui.ps5.secao = 1, 0);
}

/// Os três painéis: os dados do jogo, a descrição e o tempo para zerar.
fn paineis(t: &mut Tela, lib: &Library, jogo: usize, y: f32) {
    let ui = t.ui;
    let info = ui.detail_info.as_ref();
    let foco = ui.ps5.secao == 2;
    let s = t.r.s;
    let caixa = |t: &mut Tela, x: f32, titulo: &str, foco: bool| {
        t.diz(L26, x, y + 18.0, titulo, TEXTO);
        t.ret(x, y + 60.0, 505.0, 500.0, 5.0, CAIXA);
        if foco { t.list.bordered(x * s, (y + 60.0) * s, 505.0 * s, 500.0 * s, [0.0; 4], BRANCO, 3.0 * s, 5.0 * s); }
    };
    let linha = |t: &mut Tela, x: f32, ly: f32, rotulo: &str, valor: &str, max: usize| -> f32 {
        t.diz(S22, x, ly + 15.0, rotulo, TEXTO);
        let partes = t.quebra(L22, valor, 235.0, max);
        for (n, p) in partes.iter().enumerate() { t.diz_ate(L22, x + 210.0, ly + 15.0 + n as f32 * 29.0, p, 240.0, TEXTO); }
        partes.len().max(1) as f32 * 29.0 + 14.0
    };

    let x = 170.0;
    caixa(t, x, "Detalhes do jogo", foco);
    let mut ly = y + 90.0;
    let dados: Vec<(&str, String)> = match info {
        Some(i) => {
            let mut d = vec![
                ("Estúdio:", i.developers.clone()),
                ("Distribuição:", if i.publishers == i.developers { String::new() } else { i.publishers.clone() }),
                ("Lançamento:", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }),
                ("Gênero:", i.genres.clone()),
            ];
            if i.metacritic > 0 { d.push(("Metacritic:", if i.meta_usuarios > 0 { format!("{} · usuários {},{}", i.metacritic, i.meta_usuarios / 10, i.meta_usuarios % 10) } else { i.metacritic.to_string() })); }
            if !i.reviews.is_empty() { d.push((if i.fonte_avaliacoes.is_empty() { "Na Steam:" } else { "No LaunchBox:" }, format!("{}% positivas", i.reviews_pct))); }
            if !i.jogadores.is_empty() { d.push(("Jogadores:", i.jogadores.clone())); }
            d.push(("Controle:", match i.controller { 2 => "Suporte total", 1 => "Suporte parcial", _ => "" }.into()));
            d
        }
        None => vec![],
    };
    for (rotulo, valor) in dados.iter().filter(|d| !d.1.is_empty()) {
        if ly > y + 470.0 { break; }
        ly += linha(t, x + 30.0, ly, rotulo, valor, 2);
    }
    if dados.is_empty() { t.diz(L22, x + 30.0, ly + 15.0, if ui.detail_appid > 0 { "Esperando a loja…" } else { "Sem informações da loja." }, argb(0xffbfc4cf)); }
    if ly < y + 470.0 {
        t.ret(x + 27.0, ly + 10.0, 450.0, 2.0, 0.0, alpha(BRANCO, 0.6));
        linha(t, x + 30.0, ly + 30.0, "Plataforma:", lib.source[jogo].label(), 1);
    }

    let x = x + 535.0;
    caixa(t, x, "Descrição", foco);
    let texto = info.map(|i| i.description.as_str()).filter(|d| !d.is_empty()).unwrap_or("A loja não trouxe a descrição deste jogo.");
    for (n, l) in t.quebra(L22, texto, 445.0, 14).iter().enumerate() {
        t.diz(L22, x + 30.0, y + 105.0 + n as f32 * 31.0, l, TEXTO);
    }

    if let Some(i) = info.filter(|i| !i.hltb.is_empty()) {
        let x = x + 535.0;
        caixa(t, x, "Tempo para zerar", foco);
        let mut ly = y + 90.0;
        for (rotulo, duracao) in &i.hltb { ly += linha(t, x + 30.0, ly, &format!("{rotulo}:"), duracao, 1); }
        t.diz(L22, x + 30.0, y + 530.0, "Pelo HowLongToBeat", argb(0xffbfc4cf));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i() -> Input { Input::default() }
    fn inicio() -> State { State { row: FILEIRA, ..Default::default() } }

    #[test]
    fn a_faixa_e_uma_linha_so_da_loja_a_todos_os_jogos() {
        let mut c = inicio();
        assert_eq!(passo(&mut c, Input { left: 1, ..i() }, 3, false, 2), Action::None);
        assert_eq!(c.row, LOJA);
        passo(&mut c, Input { left: 5, ..i() }, 3, false, 2);
        assert_eq!(c.row, LOJA, "não passa da ponta");
        for esperado in [(FILEIRA, 0), (FILEIRA, 1), (FILEIRA, 2), (MAIS, 0), (MAIS, 0)] {
            passo(&mut c, Input { right: 1, ..i() }, 3, false, 2);
            assert_eq!((c.row, c.selected), esperado);
        }
        assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 3, false, 2), Action::Library);
        passo(&mut c, Input { left: 1, ..i() }, 3, false, 2);
        assert_eq!((c.row, c.selected), (FILEIRA, 2));
        assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 3, false, 2), Action::Game(2));
    }

    #[test]
    fn descer_vai_aos_botoes_e_subir_volta_ao_mesmo_jogo() {
        let mut c = inicio();
        passo(&mut c, Input { right: 2, ..i() }, 5, false, 2);
        passo(&mut c, Input { down: 1, ..i() }, 5, false, 2);
        assert_eq!((c.row, c.selected, c.pick), (BOTOES, 0, 2));
        assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 5, false, 2), Action::Jogar(2));
        assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 5, true, 2), Action::Resume);
        passo(&mut c, Input { right: 1, ..i() }, 5, false, 2);
        assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 5, false, 2), Action::Game(2));
        passo(&mut c, Input { up: 1, ..i() }, 5, false, 2);
        assert_eq!((c.row, c.selected), (FILEIRA, 2));
        passo(&mut c, Input { up: 1, ..i() }, 5, false, 2);
        assert_eq!(c.row, TOPO);
        passo(&mut c, Input { down: 1, ..i() }, 5, false, 2);
        assert_eq!((c.row, c.selected), (FILEIRA, 2));
    }

    #[test]
    fn com_o_trailer_no_fundo_ha_mais_dois_botoes() {
        use crate::temas::VideoFundo;
        let quantos = botoes(VideoFundo::Trailer);
        let mut c = State { row: BOTOES, selected: 1, ..Default::default() };
        for esperado in [Action::VideoTocar, Action::VideoSom, Action::VideoSom] {
            passo(&mut c, Input { right: 1, ..i() }, 5, false, quantos);
            assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 5, false, quantos), esperado);
        }
        // Desligado nos ajustes com o foco no som: ele cai no último que existe.
        passo(&mut c, i(), 5, false, botoes(VideoFundo::Micro));
        assert_eq!(c.selected, 1);
    }

    #[test]
    fn o_micro_trailer_vai_e_volta_como_no_original() {
        use crate::temas::VideoFundo::*;
        for (t, v) in [(0.0, 0.0), (0.25, 0.5), (5.0, 1.0), (11.75, 0.5), (13.0, 0.0), (17.9, 0.0), (23.0, 1.0)] {
            assert!((video_aparece(Micro, t) - v).abs() < 0.01, "{t}");
        }
        assert_eq!((video_aparece(Trailer, 13.0), video_aparece(Nenhum, 5.0)), (1.0, 0.0));
    }

    #[test]
    fn o_menu_do_perfil_chega_em_tudo_e_o_b_fecha() {
        let mut c = inicio();
        passo(&mut c, Input { up: 1, ..i() }, 5, false, 2);
        passo(&mut c, Input { right: 9, ..i() }, 5, false, 2);
        assert_eq!((c.row, c.selected), (TOPO, 2));
        passo(&mut c, Input { accept: true, ..i() }, 5, false, 2);
        assert_eq!(c.row, MENU);
        passo(&mut c, Input { back: true, ..i() }, 5, false, 2);
        assert_eq!((c.row, c.selected), (TOPO, 2));
        for (n, esperado) in [Action::Profile, Action::Friends, Action::Downloads, Action::Apps, Action::Library, Action::Catalogue, Action::Settings].into_iter().enumerate() {
            let mut c = State { row: MENU, selected: n, ..Default::default() };
            assert_eq!(passo(&mut c, Input { accept: true, ..i() }, 5, false, 2), esperado);
        }
        let mut c = State { row: MENU, selected: 7, ..Default::default() };
        passo(&mut c, Input { accept: true, ..i() }, 5, false, 2);
        assert_eq!(c.page, Page::Power);
        assert!(c.energia_do_inicio);
    }

    /// Cem mil apertos ao acaso, com a biblioteca crescendo e encolhendo: o foco nunca fica
    /// num bloco que não existe, e de qualquer lugar dá para voltar aos jogos.
    #[test]
    fn nenhuma_sequencia_deixa_o_foco_no_vazio() {
        let mut semente = 0x9e37_79b9_7f4a_7c15u64;
        let mut sorte = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let mut ui = UiState { tema: crate::temas::Tema::Ps5ish, ..Default::default() };
        for passos in 0..100_000 {
            if sorte(40) == 0 { ui.home_count = sorte(13) as usize; }
            chegar(&mut ui, true);
            let n = ui.home_count;
            let qual = sorte(12);
            let e = Input { up: (qual == 0) as u32, down: (qual == 1) as u32, left: (qual == 2) as u32 * 3, right: (qual == 3) as u32 * 2, accept: qual == 4, back: qual == 5, alternate: qual == 6, tab_next: qual == 7, filter_prev: qual == 8, ..i() };
            let c = &mut ui.console;
            let quantos = if passos % 2 == 0 { 2 } else { 4 };
            let acao = passo(c, e, n, false, quantos);
            if c.page != Page::Home { c.open(Page::Home); c.selected = 6; continue; }
            let cabem = match c.row { TOPO => 3, BOTOES => quantos, FILEIRA => n, MENU => ITENS_DO_MENU.len(), _ => 1 };
            assert!(c.selected < cabem, "fileira {} posição {} de {cabem}", c.row, c.selected);
            match acao {
                Action::Game(p) | Action::Jogar(p) => assert!(p < n.max(1) && (n > 0), "jogo {p} de {n}"),
                _ => {}
            }
            if sorte(50) == 0 {
                for _ in 0..4 { passo(c, Input { back: true, ..i() }, n, false, 2); }
                assert!(matches!(c.row, FILEIRA | LOJA));
            }
        }
    }

    #[test]
    fn os_blocos_ficam_onde_o_original_os_poe() {
        // Medidos na tela que o autor publicou, com o primeiro jogo em foco.
        let fim = 13;
        for (k, x, lado) in [(0usize, 50.0f32, 105.0f32), (1, 171.0, 168.0), (2, 358.5, 105.0), (3, 472.5, 105.0), (12, 1498.5, 105.0), (13, 1615.5, 105.0)] {
            assert_eq!(bloco(k, 1, fim), (x, lado), "bloco {k}");
        }
        assert_eq!(bloco(0, 0, fim), (171.0, 168.0), "a loja em foco ocupa o mesmo lugar");
    }

    #[test]
    fn a_grade_tem_cinco_colunas_e_mostra_duas_fileiras_inteiras() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (3840.0, 2160.0), (2560.0, 1080.0)] {
            let g = grade(w, h, 164);
            assert_eq!((g.columns, g.rows), (5, 33));
            assert!(g.height >= g.cell_h, "{w}x{h}");
            assert!(g.x + g.width <= w, "{w}x{h}");
        }
    }

    #[test]
    fn a_ficha_desce_e_sobe_pulando_a_midia_que_nao_existe() {
        let mut ui = UiState::default();
        passo_da_ficha(&mut ui, 0, 1, 0, 0, false);
        assert_eq!(ui.ps5.secao, 2);
        passo_da_ficha(&mut ui, 1, 0, 0, 0, false);
        assert_eq!(ui.ps5.secao, 0);
        ui.media_count = 3;
        passo_da_ficha(&mut ui, 0, 1, 0, 0, false);
        assert!(passo_da_ficha(&mut ui, 0, 0, 1, 0, false));
        assert_eq!((ui.ps5.secao, ui.media_index), (1, 2));
        passo_da_ficha(&mut ui, 0, 0, 0, 0, true);
        assert!(ui.ps5.zoom);
        passo_da_ficha(&mut ui, 1, 0, 0, 0, false);
        assert_eq!((ui.ps5.secao, ui.ps5.zoom), (0, false));
    }
}
