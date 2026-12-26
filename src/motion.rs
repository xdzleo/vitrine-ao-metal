//! Movimento que não atrasa nada.
//!
//! A REGRA: a entrada muda o ESTADO no quadro em que chega — foco, seção,
//! alternador, tela — exatamente como antes. O movimento só decide por onde os
//! pixels passam até lá. Nenhuma ação espera uma animação terminar, nenhum
//! tratador de entrada lê um valor animado, e segurar o direcional continua
//! andando na velocidade da repetição, não na da animação.
//!
//! DUAS CURVAS, UMA PARA CADA COISA.
//!
//! O QUE ANDA (lentes, anéis, listas, abas, rolagem) É MOLA (`Mola`), como nos
//! sistemas da Apple: parte do embalo que tinha, acelera suave, freia suave e assenta
//! sem sobra. A exponencial saía no maior passo e só freava, e o olho lia isso como um
//! tranco seguido de deslize: "rápido", mas não fluido. A mola também é reapontável,
//! e melhor: trocar o alvo no meio GUARDA a velocidade, então segurar o direcional
//! vira um deslizar contínuo, sem um recomeço a cada casa.
//!
//! O QUE ACENDE (cor, brilho, ênfase) continua exponencial (`Follow`): a cor chega no
//! quadro do toque, e é ela que confirma a entrada enquanto a lente ainda viaja.
//!
//! O QUADRO DE ACORDAR: depois do repouso, o intervalo desde o último quadro
//! são segundos. Ele é limitado a um quadro de 60 Hz: a primeira imagem depois
//! do toque já percorre ~43% do caminho de foco, e nunca o caminho inteiro de
//! uma vez — que seria o mesmo que não ter movimento.
//!
//! O REPOUSO: cada canal termina num valor EXATO (encaixa abaixo de um limiar)
//! e `step` devolve `false`. O laço volta a dormir no quadro seguinte. Não
//! existe animação ociosa — nenhum brilho pulsando, nenhum fundo respirando —
//! porque cada uma custaria quadros permanentes, e repouso é a medida desta
//! casa. Um canal que nunca deu passo (`live == false`) devolve o próprio alvo:
//! testes, bancadas e capturas desenham o estado final sem saber que existe
//! movimento.
//!
//! O CUSTO: tudo aqui é aritmética sobre algumas dezenas de `f32` num struct
//! fixo, sem alocação e sem ramo por quadro além dos canais em uso.

use crate::layout::{Focus, Screen, SettingsSection, UiState};

/// A mola do foco (ω, criticamente amortecida): meio caminho em ~95 ms, visualmente
/// pousada em ~300 ms, encaixe exato em ~470 ms. É a "resposta" de 0,35 s das molas
/// padrão da Apple, sem quique.
pub const FOCUS_RATE: f32 = 18.0;
/// Ênfase de cor e brilho (exponencial): chega antes da lente, e é ela que confirma o toque.
pub const EMPHASIS_RATE: f32 = 26.0;
/// Rolagem de listas: a mesma mola, um pouco mais macia para distâncias maiores.
pub const SCROLL_RATE: f32 = 15.0;
/// A rolagem da grade. Ver `Mola`: 16 desce uma fileira deslizando em ~0,4 s e, com a
/// repetição do direcional, a câmera vai junto do foco num movimento contínuo.
pub const GRID_SPRING: f32 = 16.0;
/// O conteúdo da biblioteca deslizando para o lado da aba nova.
pub const TAB_SLIDE: f32 = 0.46;
/// A capa que chegou do disco aparece em 160 ms, em vez de surgir de um quadro para o outro.
pub const ART_IN: f32 = 0.16;
/// A informação da loja chegando na ficha: sobe um pouco e aparece.
pub const INFO_IN: f32 = 0.30;
/// A arte grande da ficha: entra ampliada e assenta, como a do PS5.
pub const HERO_IN: f32 = 0.60;
/// A capa voando da grade até o pôster da ficha, como a transição do PS5.
pub const VOO: f32 = 0.42;
/// O conteúdo de uma aba da ficha entrando pelo lado da aba nova.
pub const ABA_IN: f32 = 0.24;
/// Alternadores: o pino atravessa em ~120 ms.
pub const SWITCH_RATE: f32 = 30.0;

/// Entrada de uma tela inteira.
pub const SCREEN_IN: f32 = 0.30;
/// Entrada do conteúdo de uma categoria; cada bloco atrasa `STAGGER`.
pub const SECTION_IN: f32 = 0.26;
pub const STAGGER: f32 = 0.034;
/// Afundar e voltar de um botão confirmado.
pub const PRESS: f32 = 0.16;
/// O texto do destaque da Home entrando quando o jogo em foco troca.
pub const FEATURE_IN: f32 = 0.42;
/// A arte de fundo do jogo novo acendendo e assentando do zoom, e a do anterior sumindo.
pub const HERO_SWAP: f32 = 0.55;
pub const HERO_OUT: f32 = 0.32;
/// A arte grande da Home acendendo e assentando do leve zoom.
pub const HOME_ART_IN: f32 = 0.55;
/// A página de conquistas: o anel de progresso se enche e os cartões entram nesse tempo.
pub const CONQUISTAS_IN: f32 = 0.95;
/// O item da galeria da ficha acendendo.
pub const MEDIA_IN: f32 = 0.40;
/// Uma imagem da galeria passando para a outra (LB e RB).
pub const MIDIA_TROCA: f32 = 0.22;
/// A legenda da galeria em tela cheia: quanto fica, e o fim em que se apaga.
pub const LEGENDA_FICA: f32 = 3.0;
pub const LEGENDA_SAI: f32 = 0.4;
/// O teclado sobe.
pub const KEYBOARD_IN: f32 = 0.18;
/// O foco da grade acende.
pub const CARD_FOCUS: f32 = 0.22;
/// O menu de download da ficha sobe; e some, mais depressa.
pub const SHEET_IN: f32 = 0.24;
pub const SHEET_OUT: f32 = 0.12;

/// O maior passo de tempo que um quadro aplica. Ver "o quadro de acordar".
pub const MAX_DT: f32 = 1.0 / 60.0;

/// Ease-out exponencial normalizado: 0 → 0, 1 → 1, e o começo é o mais
/// inclinado possível.
pub fn out_expo(x: f32) -> f32 {
    if x >= 1.0 {
        1.0
    } else if x <= 0.0 {
        0.0
    } else {
        // 2^(−10x) escrito como e^(−6,93x): a mesma curva.
        (1.0 - (-6.931_472 * x).exp()) / (1.0 - 1.0 / 1024.0)
    }
}

/// A curva das transições de lugar (deslize de aba, entrada da ficha): a resposta de
/// uma mola criticamente amortecida com ω·duração = 7, normalizada para chegar em 1 no
/// fim. Sai já em movimento e pousa sem tranco — a forma das molas do sistema da Apple,
/// em duração fixa. `scripts/motion_lab.py` reproduz esta mesma conta.
pub fn spring_ease(x: f32) -> f32 {
    if x >= 1.0 {
        return 1.0;
    }
    if x <= 0.0 {
        return 0.0;
    }
    let w = 7.0 * x;
    let end = 1.0 - (1.0 + 7.0) * (-7.0f32).exp();
    (1.0 - (1.0 + w) * (-w).exp()) / end
}

/// Sobe e desce em `[0, 1]`: 0 nas pontas, 1 no meio. Para "afundar e voltar".
pub fn bump(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    4.0 * x * (1.0 - x)
}

/// A lente líquida: com `gap` (alvo − posição) ainda por andar, quanto ela estica na
/// largura e afina na altura. Parada (gap 0) é 1 e 1: o repouso desenha o mesmo de antes.
pub fn stretch(gap: f32) -> (f32, f32) {
    let d = gap.abs().min(1.0);
    // Mais esticada no meio do caminho que no começo: a curva sobe e desce com a distância.
    let k = d * (2.0 - d);
    (1.0 + 0.16 * k, 1.0 - 0.07 * k)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn mix_color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        mix(a[0], b[0], t),
        mix(a[1], b[1], t),
        mix(a[2], b[2], t),
        mix(a[3], b[3], t),
    ]
}

/// Um valor que persegue o alvo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Follow {
    value: f32,
    live: bool,
}

impl Follow {
    /// O valor a desenhar. Antes do primeiro passo, o próprio alvo.
    pub fn get(&self, target: f32) -> f32 {
        if self.live {
            self.value
        } else {
            target
        }
    }

    pub fn snap(&mut self, target: f32) {
        self.value = target;
        self.live = true;
    }

    /// Devolve se ainda está a caminho. O encaixe final é exato, para o
    /// repouso desenhar exatamente o que desenharia sem movimento.
    pub fn step(&mut self, target: f32, rate: f32, dt: f32, eps: f32) -> bool {
        if !self.live {
            self.snap(target);
            return false;
        }
        self.value += (target - self.value) * (1.0 - (-rate * dt).exp());
        if (target - self.value).abs() <= eps {
            self.value = target;
            return false;
        }
        true
    }
}

/// Um valor que persegue o alvo guardando o embalo: uma mola sem sobra.
///
/// POR QUE A ROLAGEM NÃO USA `Follow`: o `Follow` parte sempre com a maior velocidade e
/// a perde depressa. Segurando o direcional chega um alvo novo a cada 90 ms, e cada um
/// dava um tranco: a velocidade pulsava oito vezes de cima a baixo por fileira, que é o
/// que o olho lê como engasgo mesmo com todos os quadros em dia. Aqui a velocidade é
/// contínua, e a fila de alvos vira um deslizar só (o teste no fim do arquivo mede).
///
/// A conta é a solução exata da equação, e não um passo aproximado: vale igual a 60 e a
/// 360 quadros por segundo, e não explode em nenhum.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mola {
    value: f32,
    velocity: f32,
    live: bool,
}

impl Mola {
    pub fn get(&self, target: f32) -> f32 {
        if self.live { self.value } else { target }
    }

    /// Em unidades por segundo; positiva quando o valor sobe.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    pub fn snap(&mut self, target: f32) {
        self.value = target;
        self.velocity = 0.0;
        self.live = true;
    }

    pub fn step(&mut self, target: f32, rate: f32, dt: f32, eps: f32) -> bool {
        if !self.live {
            self.snap(target);
            return false;
        }
        let x = self.value - target;
        let e = (-rate * dt).exp();
        let t = (self.velocity + rate * x) * dt;
        self.value = target + (x + t) * e;
        self.velocity = (self.velocity - rate * t) * e;
        if (target - self.value).abs() <= eps && self.velocity.abs() <= eps * rate {
            self.snap(target);
            return false;
        }
        true
    }
}

/// As capas que acabaram de chegar do disco, cada uma com a sua idade.
///
/// Um vetor fixo e não um campo por jogo: quem está chegando são poucas de cada vez, e
/// os milhares de jogos do catálogo não precisam pagar um número por isso.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArteChegando {
    jogos: [u32; 32],
    idades: [f32; 32],
    /// A capa que estava antes (fatia), ou -1 quando antes era o degradê.
    antes: [i32; 32],
    n: usize,
}

impl ArteChegando {
    pub fn chegou(&mut self, jogo: u32, antes: i32) {
        if self.n == self.jogos.len() {
            // Mais de 32 ao mesmo tempo: a mais antiga termina antes da hora.
            self.jogos.copy_within(1.., 0);
            self.idades.copy_within(1.., 0);
            self.antes.copy_within(1.., 0);
            self.n -= 1;
        }
        self.jogos[self.n] = jogo;
        self.idades[self.n] = 0.0;
        self.antes[self.n] = antes;
        self.n += 1;
    }

    /// O que aparece por baixo enquanto a capa nova chega: a velha, ou -1 (o degradê).
    pub fn antes(&self, jogo: u32) -> i32 {
        self.jogos[..self.n].iter().position(|&j| j == jogo).map_or(-1, |i| self.antes[i])
    }

    pub fn opacidade(&self, jogo: u32) -> f32 {
        match self.jogos[..self.n].iter().position(|&j| j == jogo) {
            Some(i) => {
                let t = (self.idades[i] / ART_IN).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
            None => 1.0,
        }
    }

    fn passo(&mut self, dt: f32) -> bool {
        let mut i = 0;
        while i < self.n {
            self.idades[i] += dt;
            if self.idades[i] >= ART_IN {
                self.n -= 1;
                self.jogos[i] = self.jogos[self.n];
                self.idades[i] = self.idades[self.n];
                self.antes[i] = self.antes[self.n];
            } else {
                i += 1;
            }
        }
        self.n > 0
    }
}

/// Tempo desde um acontecimento, até uma duração.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    t: f32,
    live: bool,
}

impl Clock {
    pub fn restart(&mut self) {
        self.t = 0.0;
        self.live = true;
    }

    pub fn finish(&mut self) {
        self.live = false;
    }

    pub fn running(&self) -> bool {
        self.live
    }

    fn step(&mut self, dt: f32, total: f32) -> bool {
        if !self.live {
            return false;
        }
        self.t += dt;
        if self.t >= total {
            self.live = false;
        }
        self.live
    }

    /// Progresso com curva de um bloco que começa `delay` depois e dura
    /// `duration`. Parado, 1: o estado final.
    pub fn ease(&self, delay: f32, duration: f32) -> f32 {
        out_expo(self.linear(delay, duration))
    }

    /// Progresso com a curva de mola (`spring_ease`). Parado, 1.
    pub fn spring(&self, delay: f32, duration: f32) -> f32 {
        spring_ease(self.linear(delay, duration))
    }

    pub fn linear(&self, delay: f32, duration: f32) -> f32 {
        if !self.live {
            return 1.0;
        }
        ((self.t - delay) / duration).clamp(0.0, 1.0)
    }
}

const SECTIONS: usize = SettingsSection::ALL.len();
const PAGES: usize = crate::system_panel::Page::ALL.len();

/// Todos os canais da interface, num lugar só.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// Sem movimento: preferência do Windows ("Mostrar animações") ou bancada.
    pub reduced: bool,
    /// O último `step` ainda estava a caminho.
    pub active: bool,

    seen_screen: Option<Screen>,
    seen_keyboard: bool,
    pub screen_in: Clock,

    /* ficha do jogo */
    pub info_in: Clock,
    pub hero_in: Clock,
    /// A mídia da galeria acendendo por cima da arte: a primeira, ou a que veio depois de
    /// uma que falhou.
    pub media_in: Clock,
    seen_media: bool,
    /// Uma imagem da galeria passando para a outra. Quem reinicia é o laço, quando a nova
    /// chega à placa (ver `midia::Palco`).
    pub midia_troca: Clock,
    /// A galeria da ficha tomando a tela inteira, e a legenda dela.
    pub galeria_cheia: Follow,
    pub galeria_legenda: Clock,
    seen_galeria: Option<usize>,
    /// A troca da arte de fundo: a nova entrando e a anterior saindo. Quem reinicia é o
    /// laço, que é quem sabe quando a arte de um jogo chegou à placa ou deixou de valer.
    pub hero_swap: Clock,
    pub hero_out: Clock,
    /// A capa saindo da grade: de onde (x, y, largura, altura), e quanto já voou.
    pub voo: Clock,
    pub voo_de: [f32; 4],
    /// A lente das abas da ficha e o conteúdo trocando de aba.
    pub detail_tab: Mola,
    pub aba_in: Clock,
    /// A página de conquistas chegando: o anel se enche e os cartões entram em cascata.
    pub conquistas_in: Clock,
    pub aba_dir: f32,
    seen_aba: usize,
    seen_ficha: (usize, u32),
    seen_info: bool,
    seen_arte: bool,
    pub keyboard_in: Clock,
    pub press: Clock,

    /* configurações */
    pub section: Mola,
    pub action: Mola,
    /// O começo da janela de opções quando ela rola (Fontes com muitas fontes).
    pub action_scroll: Mola,
    /// 0 com o foco nas categorias, 1 nas opções.
    pub column: Follow,
    pub rail: [Follow; SECTIONS],
    pub rows: [Follow; 4],
    pub switches: [Follow; 4],
    pub section_in: Clock,
    /// De qual categoria o conteúdo está saindo, e em que sentido.
    pub section_from: usize,
    pub section_dir: f32,
    seen_section: usize,

    /* configurações do console */
    pub tab: Mola,
    pub tabs: [Follow; PAGES],
    pub sys_row: Mola,
    pub sys_scroll: Mola,
    pub page_in: Clock,
    seen_page: usize,

    /* home e menu rápido */
    pub console_in: Clock,
    seen_console: Option<crate::console_model::Page>,
    pub home_row: Mola,
    pub nav: Mola,
    nav_target: f32,
    pub shelf: [Follow; crate::console_layout::PRATELEIRA],
    /// O anel da prateleira, que anda de capa em capa.
    pub shelf_ring: Mola,
    /// O jogo em destaque trocou: o texto entra de novo, do lado para onde o foco andou.
    pub feature_in: Clock,
    pub feature_dir: f32,
    seen_feature: u32,
    seen_feature_slot: usize,
    /// A Home abrindo para a arte em tela cheia (LB e RB), e a arte grande acendendo nela.
    pub cheia: Follow,
    pub arte_cheia: Follow,
    /// A arte grande da Home chegou: acende e assenta.
    pub home_art_in: Clock,
    seen_home_art: bool,
    pub hero: Follow,
    pub list: Mola,
    pub list_scroll: Mola,

    /* biblioteca */
    pub scroll: Mola,
    pub arte: ArteChegando,
    pub card_focus: Clock,
    pub card_from: usize,
    seen_selected: usize,
    seen_filter: (u8, usize, usize),
    /// A lente da barra de abas, a força dela e a cor que atravessa de aba.
    pub tab_lens: Mola,
    pub tab_on: Follow,
    pub tab_color: Follow,
    /// A lente dos filtros (todos, favoritos, recentes) e a força dela.
    pub mode_lens: Mola,
    pub mode_on: Follow,
    /// O anel de foco da grade, em coluna e linha, e o quanto está aceso.
    pub grid_col: Mola,
    pub grid_row: Mola,
    pub grid_on: Follow,
    /// A cascata das capas ao entrar ou trocar de aba, e para que lado.
    pub grid_in: Clock,
    pub grid_dir: f32,
    seen_shelf: (u8, usize),

    /* downloads */
    pub dl_row: Mola,

    /* amigos e conversas */
    /// A linha em foco na lista: a janela da lista desliza atrás dela.
    pub social_sel: Mola,
    /// Quantas mensagens novas já saíram por baixo da conversa (a rolagem dela).
    pub chat: Mola,
    /// 1 com o seletor nas mensagens, 0 na caixa de escrever.
    pub chat_sel: Follow,
    seen_social: (usize, usize),

    /* teclado */
    pub key_x: Mola,
    pub key_y: Mola,

    /* menu de download da ficha */
    pub sheet_in: Clock,
    pub sheet_out: Clock,
    seen_sheet: bool,
    /// A placa de foco, que desliza de uma opção para a outra.
    pub sheet_row: Mola,
    /// O começo da janela de opções.
    pub sheet_scroll: Mola,
    /// 1 com o Real-Debrid escolhido, 0 sem ele.
    pub sheet_via: Follow,
}

impl Motion {
    /// Um toque de confirmação: o elemento em foco afunda e volta.
    pub fn press(&mut self) {
        if !self.reduced {
            self.press.restart();
        }
    }
}

/// `SPI_GETCLIENTAREAANIMATION`: a pessoa desligou animações no Windows.
pub fn system_prefers_reduced() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut enabled = windows::Win32::Foundation::BOOL(1);
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && !enabled.as_bool()
    }
}

/// Um quadro de movimento. Lê o estado já atualizado pela entrada deste
/// quadro e avança os canais da tela visível. Devolve se há outro quadro a
/// desenhar por causa do movimento.
pub fn step(ui: &mut UiState, dt: f32) -> bool {
    let mut anda = passo(ui, dt);
    // Os tempos do tema são os do original, e não os da Tungsten.
    if ui.tema == crate::temas::Tema::Ps5ish {
        anda |= crate::ps5ish::animar(ui, dt.clamp(0.0, MAX_DT));
        ui.motion.active = anda;
    }
    if ui.tema == crate::temas::Tema::Xbox {
        anda |= crate::xboxish::animar(ui, dt.clamp(0.0, MAX_DT));
        ui.motion.active = anda;
    }
    if ui.tema.do_360() {
        anda |= crate::dash360::animar(ui, dt.clamp(0.0, MAX_DT));
        ui.motion.active = anda;
    }
    anda
}

fn passo(ui: &mut UiState, dt: f32) -> bool {
    let dt = dt.clamp(0.0, MAX_DT);

    /* Os alvos são lidos antes de qualquer empréstimo mutável do movimento. */
    let screen = ui.screen;
    let keyboard = ui.keyboard.as_ref().map(|k| (k.row as f32, k.col as f32));
    let section = ui.settings_section.min(SECTIONS - 1);
    let action = ui.settings_action as f32;
    let column = if ui.settings_focus == crate::settings_screen::Focus::Actions {
        1.0
    } else {
        0.0
    };
    let action_count = crate::settings_screen::action_count(SettingsSection::ALL[section], ui);
    let action_scroll = crate::settings_screen::rolagem(SettingsSection::ALL[section], ui.settings_action, action_count) as f32;
    let mut switch_targets = [0.0f32; 4];
    for (i, slot) in switch_targets.iter_mut().enumerate().take(action_count) {
        *slot = crate::settings_screen::switch_state(ui, section, i);
    }
    let page = crate::system_panel::Page::ALL
        .iter()
        .position(|p| *p == ui.system.page)
        .unwrap_or(0);
    let sys_selected = ui.system.selected as f32;
    let sys_start = ui.system.selected.saturating_sub(5) as f32;
    let console_page = ui.console.page;
    let console_row = ui.console.row;
    let console_selected = ui.console.selected;
    let console_pick = ui.console.pick;
    let confirm_yes = ui.console.confirm_yes;
    let home_count = ui.home_count;
    let cheia = if ui.console.cheia { 1.0 } else { 0.0 };
    let arte_cheia = if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 };
    let home_feature = ui.home_feature;
    let home_art = ui.home_hero;
    let media_seen = ui.media_ready;
    let galeria = (ui.screen == Screen::Detail && ui.galeria_cheia).then_some(ui.media_index);
    let scroll = ui.scroll;
    let selected = ui.selected;
    let grid_focus = ui.focus == Focus::Grid;
    let filter = (ui.mode as u8, ui.source_filter, ui.query.len());
    let source = ui.source_filter;
    let shelf = (ui.mode as u8, ui.source_filter);
    let tab_target = match ui.focus {
        Focus::Sources(i) => i as f32,
        _ => source as f32,
    };
    let tab_on = if matches!(ui.focus, Focus::Sources(_)) { 1.0 } else { 0.0 };
    let mode_index = crate::library::Mode::ALL.iter().position(|m| *m == ui.mode).unwrap_or(0);
    let (mode_target, mode_on) = match ui.focus {
        Focus::Header(i) | Focus::Modes(i) if i < crate::library::Mode::ALL.len() => (i as f32, 1.0),
        _ => (mode_index as f32, 0.0),
    };
    let columns = ui.grid_columns.max(1);
    let ring_col = (ui.selected % columns) as f32;
    let ring_row = (ui.selected / columns) as f32;
    let download_sel = ui.download_sel as f32;
    // O menu de download e os Ajustes do jogo usam a mesma entrada e a mesma moldura de foco.
    let sheet = (ui.download_sheet || ui.jogo_ajustes) && screen == Screen::Detail;
    let sheet_row = if ui.jogo_ajustes { ui.ajuste_linha as f32 } else { ui.detail_option as f32 };
    let sheet_start = crate::layout::sheet_start(ui.detail_option, ui.detail_options.len()) as f32;
    let sheet_via = if crate::layout::sheet_via_debrid(ui) { 1.0 } else { 0.0 };

    let social_sel = ui.social.sel;
    let social_aba = ui.social.aba;
    let chat_sel = ui.social.no_chat && ui.social.selecionando;
    let chat_alvo = if chat_sel { ui.social.rolagem.saturating_sub(1) as f32 } else { 0.0 };

    let m = &mut ui.motion;
    if m.reduced {
        *m = Motion {
            reduced: true,
            ..Motion::default()
        };
        return false;
    }

    let mut moving = false;

    /* ---------------- tela e teclado ---------------- */
    let first_screen = m.seen_screen.is_none();
    let entered = m.seen_screen != Some(screen);
    if entered {
        // A primeira tela da sessão já está lá; não entra de lugar nenhum.
        if m.seen_screen.is_some() {
            m.screen_in.restart();
        }
        m.seen_screen = Some(screen);
    }
    moving |= m.screen_in.step(dt, SCREEN_IN);

    /* A TELA DE AMIGOS: a lista e a conversa rolam deslizando, com embalo (segurar o
     * direcional vira um movimento só). Trocar de aba ou de conversa não desliza. */
    if screen == Screen::Social {
        if entered || m.seen_social.0 != social_aba {
            m.social_sel.snap(social_sel as f32);
        }
        if entered || m.seen_social != (social_aba, social_sel) {
            m.chat.snap(chat_alvo);
            m.chat_sel.snap(if chat_sel { 1.0 } else { 0.0 });
        }
        m.seen_social = (social_aba, social_sel);
        moving |= m.social_sel.step(social_sel as f32, SCROLL_RATE, dt, 0.002);
        moving |= m.chat.step(chat_alvo, SCROLL_RATE, dt, 0.002);
        moving |= m.chat_sel.step(if chat_sel { 1.0 } else { 0.0 }, FOCUS_RATE, dt, 0.004);
    }

    /* A FICHA: o que já estava pronto ao abrir entra junto com a tela; o que chega
     * depois (a nota da loja, a arte grande) entra com movimento próprio, em vez de
     * aparecer de um quadro para o outro. */
    if screen == Screen::Detail {
        let ficha = (ui.detail, ui.detail_appid);
        let (tem_info, tem_arte) = (ui.detail_info.is_some(), ui.detail_hero);
        if entered || ficha != m.seen_ficha {
            m.seen_ficha = ficha;
            m.info_in.finish();
            m.seen_info = tem_info;
            m.seen_arte = false;
            m.detail_tab.snap(ui.detail_tab as f32);
            m.seen_aba = ui.detail_tab;
            m.aba_in.finish();
        }
        if ui.detail_tab != m.seen_aba {
            m.aba_dir = if ui.detail_tab > m.seen_aba { 1.0 } else { -1.0 };
            m.seen_aba = ui.detail_tab;
            m.aba_in.restart();
            if ui.detail_tab == 1 {
                m.conquistas_in.restart();
            }
        }
        moving |= m.detail_tab.step(ui.detail_tab as f32, FOCUS_RATE, dt, 0.002);
        moving |= m.conquistas_in.step(dt, CONQUISTAS_IN);
        if tem_info && !m.seen_info {
            m.info_in.restart();
        }
        if tem_arte && !m.seen_arte {
            m.hero_in.restart();
        }
        m.seen_info = tem_info;
        m.seen_arte = tem_arte;
    }
    // As conquistas do menu rápido usam o mesmo anel e a mesma cascata da ficha.
    if screen == Screen::Console && ui.console.page == crate::console_model::Page::Achievements {
        moving |= m.conquistas_in.step(dt, CONQUISTAS_IN);
    }
    moving |= m.info_in.step(dt, INFO_IN);
    if matches!(screen, Screen::Detail | Screen::Library) && media_seen != m.seen_media {
        if media_seen && !m.reduced { m.media_in.restart(); }
        m.seen_media = media_seen;
    }
    moving |= m.media_in.step(dt, MEDIA_IN);
    moving |= m.midia_troca.step(dt, MIDIA_TROCA);
    if screen != Screen::Detail { m.galeria_cheia.snap(0.0); }
    moving |= m.galeria_cheia.step(galeria.is_some() as u8 as f32, 18.0, dt, 0.004);
    // Abrir ou trocar de imagem acende a legenda de novo.
    if galeria != m.seen_galeria {
        if galeria.is_some() { m.galeria_legenda.restart(); }
        m.seen_galeria = galeria;
    }
    moving |= m.galeria_legenda.step(dt, LEGENDA_FICA);
    moving |= m.hero_swap.step(dt, HERO_SWAP);
    moving |= m.hero_out.step(dt, HERO_OUT);
    // A arte de fundo da Home e da Biblioteca acende quando chega (ou troca de jogo).
    if home_art && !m.seen_home_art {
        m.home_art_in.restart();
    }
    m.seen_home_art = home_art;
    moving |= m.home_art_in.step(dt, HOME_ART_IN);
    moving |= m.hero_in.step(dt, HERO_IN);
    moving |= m.voo.step(dt, VOO);
    moving |= m.aba_in.step(dt, ABA_IN);
    let typing = keyboard.is_some();
    if typing != m.seen_keyboard {
        if let Some((row, col)) = keyboard {
            m.keyboard_in.restart();
            /* O FOCO NASCE NA TECLA DELE. A conta antiga ("o relógio ainda em zero") vinha
             * depois do passo do relógio neste mesmo quadro e nunca valia: o anel
             * atravessava a grade vindo da tecla da última vez que o teclado abriu. */
            m.key_x.snap(col);
            m.key_y.snap(row);
        } else {
            m.keyboard_in.finish();
        }
        m.seen_keyboard = typing;
    }
    moving |= m.keyboard_in.step(dt, KEYBOARD_IN);
    if let Some((row, col)) = keyboard {
        moving |= m.key_x.step(col, FOCUS_RATE * 1.3, dt, 0.002);
        moving |= m.key_y.step(row, FOCUS_RATE * 1.3, dt, 0.002);
    }
    moving |= m.press.step(dt, PRESS);

    match screen {
        Screen::Settings => {
            if entered {
                m.section.snap(section as f32);
                m.action.snap(action);
                m.column.snap(column);
                m.action_scroll.snap(action_scroll);
                for (i, rail) in m.rail.iter_mut().enumerate() {
                    rail.snap(if i == section { 1.0 } else { 0.0 });
                }
                for (i, row) in m.rows.iter_mut().enumerate() {
                    row.snap(if column > 0.5 && i as f32 == action { 1.0 } else { 0.0 });
                }
                for (i, s) in m.switches.iter_mut().enumerate() {
                    s.snap(switch_targets[i]);
                }
                m.seen_section = section;
                m.section_from = section;
                m.section_in.finish();
            }
            if section != m.seen_section {
                m.section_from = m.seen_section;
                m.section_dir = if section > m.seen_section { 1.0 } else { -1.0 };
                // LB/RB dão a volta: do último para o primeiro ainda é "para baixo".
                if m.seen_section == SECTIONS - 1 && section == 0 {
                    m.section_dir = 1.0;
                } else if m.seen_section == 0 && section == SECTIONS - 1 {
                    m.section_dir = -1.0;
                }
                m.seen_section = section;
                m.section_in.restart();
                // O conteúdo novo nasce no estado dele, não no da categoria anterior.
                for (i, s) in m.switches.iter_mut().enumerate() {
                    s.snap(switch_targets[i]);
                }
                m.action.snap(action);
                m.action_scroll.snap(action_scroll);
            }
            // Só as linhas visíveis entram em cascata: com 14 opções, a conta pelas
            // escondidas segurava o movimento por 800 ms.
            let total = SECTION_IN + STAGGER * (action_count.min(crate::settings_screen::VISIBLE_ROWS) as f32 + 2.0);
            moving |= m.section_in.step(dt, total);
            moving |= m.section.step(section as f32, FOCUS_RATE, dt, 0.002);
            moving |= m.action.step(action, FOCUS_RATE, dt, 0.002);
            moving |= m.action_scroll.step(action_scroll, SCROLL_RATE, dt, 0.002);
            moving |= m.column.step(column, EMPHASIS_RATE, dt, 0.004);
            for (i, rail) in m.rail.iter_mut().enumerate() {
                let t = if i == section { 1.0 } else { 0.0 };
                moving |= rail.step(t, EMPHASIS_RATE, dt, 0.004);
            }
            for (i, row) in m.rows.iter_mut().enumerate() {
                let t = if column > 0.5 && i as f32 == action { 1.0 } else { 0.0 };
                moving |= row.step(t, EMPHASIS_RATE, dt, 0.004);
            }
            for (i, s) in m.switches.iter_mut().enumerate() {
                moving |= s.step(switch_targets[i], SWITCH_RATE, dt, 0.003);
            }
        }
        Screen::SystemPanel => {
            if entered || page != m.seen_page {
                if !entered {
                    m.page_in.restart();
                }
                m.seen_page = page;
                m.sys_row.snap(sys_selected);
                m.sys_scroll.snap(sys_start);
            }
            if entered {
                m.tab.snap(page as f32);
                for (i, tab) in m.tabs.iter_mut().enumerate() {
                    tab.snap(if i == page { 1.0 } else { 0.0 });
                }
            }
            moving |= m.page_in.step(dt, SECTION_IN + STAGGER * 7.0);
            moving |= m.tab.step(page as f32, FOCUS_RATE, dt, 0.002);
            for (i, tab) in m.tabs.iter_mut().enumerate() {
                let t = if i == page { 1.0 } else { 0.0 };
                moving |= tab.step(t, EMPHASIS_RATE, dt, 0.004);
            }
            moving |= m.sys_row.step(sys_selected, FOCUS_RATE, dt, 0.002);
            moving |= m.sys_scroll.step(sys_start, SCROLL_RATE, dt, 0.002);
        }
        Screen::Console => {
            use crate::console_model::Page;
            let list_target = match console_page {
                Page::Confirm(_) => {
                    if confirm_yes {
                        1.0
                    } else {
                        0.0
                    }
                }
                // Na barra de baixo da troca de aplicativo, os cartões ficam onde estavam.
                Page::Switcher if console_row == 1 => console_pick as f32,
                _ => console_selected as f32,
            };
            let list_start = match console_page {
                Page::Quick | Page::Dlss5 | Page::Guardados => console_selected.saturating_sub(6) as f32,
                _ => 0.0,
            };
            if console_row == 0 && console_page == Page::Home {
                m.nav_target = console_selected as f32;
            }
            let page_changed = m.seen_console != Some(console_page);
            if entered || page_changed {
                if page_changed && !entered && m.seen_console.is_some() {
                    m.console_in.restart();
                }
                m.seen_console = Some(console_page);
                m.list.snap(list_target);
                m.list_scroll.snap(list_start);
                m.home_row.snap(console_row as f32);
                m.nav.snap(m.nav_target);
                m.hero.snap(if console_row == 1 { 1.0 } else { 0.0 });
                for (i, card) in m.shelf.iter_mut().enumerate() {
                    card.snap(if console_row == 2 && i == console_selected { 1.0 } else { 0.0 });
                }
                m.shelf_ring.snap(if console_row == 2 { console_selected as f32 } else { 0.0 });
                m.cheia.snap(cheia);
                m.arte_cheia.snap(arte_cheia);
                m.seen_feature = home_feature;
                m.seen_home_art = home_art;
            }
            if console_page == Page::Home {
                let slot = if console_row == 2 { console_selected } else { console_pick };
                if home_feature != m.seen_feature {
                    m.feature_dir = if slot >= m.seen_feature_slot { 1.0 } else { -1.0 };
                    m.seen_feature = home_feature;
                    m.feature_in.restart();
                }
                m.seen_feature_slot = slot;
                if console_row == 2 {
                    moving |= m.shelf_ring.step(console_selected as f32, FOCUS_RATE, dt, 0.002);
                }
            }
            moving |= m.feature_in.step(dt, FEATURE_IN);
            moving |= m.cheia.step(cheia, EMPHASIS_RATE, dt, 0.002);
            moving |= m.console_in.step(dt, SCREEN_IN + STAGGER * 6.0);
            moving |= m.list.step(list_target, FOCUS_RATE, dt, 0.002);
            moving |= m.list_scroll.step(list_start, SCROLL_RATE, dt, 0.002);
            moving |= m.home_row.step(console_row as f32, FOCUS_RATE, dt, 0.002);
            let nav_target = m.nav_target;
            moving |= m.nav.step(nav_target, FOCUS_RATE, dt, 0.002);
            moving |= m
                .hero
                .step(if console_row == 1 { 1.0 } else { 0.0 }, EMPHASIS_RATE, dt, 0.004);
            for (i, card) in m.shelf.iter_mut().enumerate() {
                let t = if console_row == 2 && i == console_selected && i < home_count {
                    1.0
                } else {
                    0.0
                };
                moving |= card.step(t, EMPHASIS_RATE, dt, 0.004);
            }
        }
        Screen::Library => {
            if entered {
                m.tab_lens.snap(tab_target);
                m.tab_on.snap(tab_on);
                m.tab_color.snap(source as f32);
                m.mode_lens.snap(mode_target);
                m.mode_on.snap(mode_on);
                m.grid_on.snap(if grid_focus { 1.0 } else { 0.0 });
            }
            if entered || filter != m.seen_filter {
                // Conteúdo novo não rola: ele aparece no lugar.
                m.scroll.snap(scroll);
                m.seen_filter = filter;
                m.seen_selected = selected;
                m.card_from = selected;
                m.card_focus.finish();
                m.grid_col.snap(ring_col);
                m.grid_row.snap(ring_row);
            }
            /* A CASCATA: ao chegar na Biblioteca ou trocar de aba ou filtro,
             * as capas entram uma depois da outra, vindo do lado para onde a
             * aba andou. Digitar na busca não dispara: cada letra seria uma
             * onda. A primeira tela da sessão já está lá, como todas. */
            if (entered && !first_screen) || (!entered && shelf != m.seen_shelf) {
                m.grid_dir = if !entered && source != m.seen_shelf.1 {
                    if source > m.seen_shelf.1 { 1.0 } else { -1.0 }
                } else {
                    0.0
                };
                m.grid_in.restart();
            }
            m.seen_shelf = shelf;
            // A troca de aba é um deslize inteiro para o lado (TAB_SLIDE); a chegada, a cascata.
            let grid_total = if m.grid_dir != 0.0 { TAB_SLIDE } else { SECTION_IN + crate::library_screen::CASCADE_STEP * crate::library_screen::CASCADE_MAX };
            moving |= m.grid_in.step(dt, grid_total);
            moving |= m.tab_lens.step(tab_target, FOCUS_RATE, dt, 0.002);
            moving |= m.tab_on.step(tab_on, EMPHASIS_RATE, dt, 0.004);
            moving |= m.tab_color.step(source as f32, FOCUS_RATE * 0.6, dt, 0.002);
            moving |= m.mode_lens.step(mode_target, FOCUS_RATE, dt, 0.002);
            moving |= m.mode_on.step(mode_on, EMPHASIS_RATE, dt, 0.004);
            moving |= m.grid_col.step(ring_col, FOCUS_RATE, dt, 0.002);
            moving |= m.grid_row.step(ring_row, FOCUS_RATE, dt, 0.002);
            moving |= m.grid_on.step(if grid_focus { 1.0 } else { 0.0 }, EMPHASIS_RATE, dt, 0.004);
            if selected != m.seen_selected {
                m.card_from = m.seen_selected;
                m.seen_selected = selected;
                if grid_focus {
                    m.card_focus.restart();
                }
            }
            moving |= m.card_focus.step(dt, CARD_FOCUS);
            moving |= m.scroll.step(scroll, GRID_SPRING, dt, 0.25);
        }
        Screen::Downloads => {
            if entered {
                m.dl_row.snap(download_sel);
            }
            moving |= m.dl_row.step(download_sel, FOCUS_RATE, dt, 0.002);
        }
        _ => {}
    }

    /* A ARTE EM TELA CHEIA ANDA EM QUALQUER TELA. Ela só andava no Início: na ficha dos
     * temas (PS5, Xbox, 360) o valor congelava, a arte do jogo que estava em foco no Início
     * ficava inteira atrás da ficha de outro jogo, e a do jogo da ficha nunca subia (ela
     * espera a velha sumir). Sai depressa: a nova só sobe à placa quando a velha sumiu. */
    moving |= m.arte_cheia.step(arte_cheia, if arte_cheia > 0.5 { 12.0 } else { 26.0 }, dt, 0.01);

    /* ---------------- menu de download ----------------
     * Abre no lugar certo: foco, janela e caminho encaixam no quadro da
     * abertura, e só a entrada anima. Fechar não espera: o estado já é
     * "fechado", e o menu só termina de sumir por cima. */
    if sheet != m.seen_sheet {
        if sheet {
            m.sheet_in.restart();
            m.sheet_out.finish();
            m.sheet_row.snap(sheet_row);
            m.sheet_scroll.snap(sheet_start);
            m.sheet_via.snap(sheet_via);
        } else {
            m.sheet_in.finish();
            m.sheet_out.restart();
        }
        m.seen_sheet = sheet;
    }
    moving |= m.sheet_in.step(dt, SHEET_IN);
    moving |= m.sheet_out.step(dt, SHEET_OUT);
    if sheet {
        moving |= m.sheet_row.step(sheet_row, FOCUS_RATE, dt, 0.002);
        moving |= m.sheet_scroll.step(sheet_start, SCROLL_RATE, dt, 0.002);
        moving |= m.sheet_via.step(sheet_via, SWITCH_RATE, dt, 0.002);
    }

    moving |= m.arte.passo(dt);

    m.active = moving;
    moving
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ficha de um tema abre com a arte do jogo do Início saindo, e não congelada atrás.
    #[test]
    fn trocar_a_imagem_da_galeria_nao_acende_do_zero() {
        let mut ui = UiState { screen: Screen::Detail, media_count: 4, ..Default::default() };
        ui.motion.reduced = false;
        for _ in 0..120 { step(&mut ui, 0.016); }
        // A primeira imagem acende por cima da arte.
        ui.media_ready = true;
        step(&mut ui, 0.016);
        assert!(ui.motion.media_in.running());
        for _ in 0..120 { step(&mut ui, 0.016); }
        assert!(!ui.motion.media_in.running());
        // RB: a de antes continua acesa por inteiro. Reiniciar aqui era a piscada.
        ui.media_index = 1;
        step(&mut ui, 0.016);
        assert!(!ui.motion.media_in.running() && ui.motion.media_in.ease(0.0, MEDIA_IN) == 1.0);
        // A nova chegou à placa: uma passa para a outra e o relógio para.
        ui.motion.midia_troca.restart();
        assert!(step(&mut ui, 0.016) && ui.motion.midia_troca.linear(0.0, MIDIA_TROCA) < 0.2);
        for _ in 0..20 { step(&mut ui, 0.016); }
        assert!(!ui.motion.midia_troca.running());
        // A tela inteira: a legenda acende ao abrir e a cada troca, e depois a tela descansa.
        for index in [1, 2] {
            (ui.galeria_cheia, ui.media_index) = (true, index);
            step(&mut ui, 0.016);
            assert!(ui.motion.galeria_legenda.running());
            for _ in 0..400 { step(&mut ui, 0.016); }
            assert!(!ui.motion.galeria_legenda.running() && ui.motion.galeria_cheia.get(1.0) > 0.99);
        }
        // Fora da ficha ela não fica nem um quadro.
        ui.screen = Screen::Library;
        step(&mut ui, 0.016);
        assert_eq!(ui.motion.galeria_cheia.get(0.0), 0.0);
    }

    #[test]
    fn a_arte_do_inicio_sai_quando_a_ficha_de_outro_jogo_abre() {
        let mut ui = UiState::default();
        ui.screen = crate::layout::Screen::Console;
        ui.arte_de = 10;
        ui.home_appid = 10;
        for _ in 0..120 { passo(&mut ui, MAX_DT); }
        assert!(ui.motion.arte_cheia.get(0.0) > 0.99, "no Início, a arte do jogo em foco");
        // Abre a ficha de outro jogo: a arte que está na placa é a do 10.
        ui.screen = crate::layout::Screen::Detail;
        ui.home_appid = 20;
        for _ in 0..120 { passo(&mut ui, MAX_DT); }
        assert!(ui.motion.arte_cheia.get(1.0) < 0.02, "a arte de outro jogo não fica atrás da ficha");
    }

    /// O teclado reaberto mostra o foco na tecla de partida, e não vindo da última usada.
    #[test]
    fn o_teclado_abre_com_o_foco_na_tecla_dele() {
        let mut ui = UiState::default();
        ui.keyboard = Some(crate::layout::Keyboard::new(crate::layout::Typing::Search));
        passo(&mut ui, MAX_DT);
        // Andou até o fim da grade e fechou.
        if let Some(k) = ui.keyboard.as_mut() { k.row = 3; k.col = 9; }
        for _ in 0..120 { passo(&mut ui, MAX_DT); }
        assert_eq!(ui.motion.key_x.get(0.0), 9.0);
        ui.keyboard = None;
        passo(&mut ui, MAX_DT);
        // Reaberto: o anel já está na tecla de partida no primeiro quadro.
        let board = crate::layout::Keyboard::new(crate::layout::Typing::Search);
        let (row, col) = (board.row as f32, board.col as f32);
        ui.keyboard = Some(board);
        passo(&mut ui, MAX_DT);
        assert_eq!((ui.motion.key_x.get(-1.0), ui.motion.key_y.get(-1.0)), (col, row));
    }

    /// Segurando para descer, a mola desliza; o `Follow` antigo dava trancos.
    /// A conta é a razão entre o passo maior e o menor de cada quadro em regime.
    #[test]
    fn segurar_para_descer_nao_pulsa() {
        const HZ: f32 = 359.0;
        const FILEIRA: f32 = 640.0;
        fn pulso(mut quadro: impl FnMut(f32, f32) -> f32) -> f32 {
            let (mut alvo, mut antes, mut proximo, mut t) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut menor, mut maior) = (f32::MAX, 0.0f32);
            while t < 3.0 {
                if t >= proximo {
                    alvo += FILEIRA;
                    proximo += 0.09;
                }
                let agora = quadro(alvo, 1.0 / HZ);
                if t > 2.0 {
                    menor = menor.min(agora - antes);
                    maior = maior.max(agora - antes);
                }
                antes = agora;
                t += 1.0 / HZ;
            }
            maior / menor
        }
        let mut mola = Mola::default();
        mola.snap(0.0);
        let suave = pulso(|alvo, dt| {
            mola.step(alvo, GRID_SPRING, dt, 0.25);
            mola.get(alvo)
        });
        let mut antigo = Follow::default();
        antigo.snap(0.0);
        let aos_trancos = pulso(|alvo, dt| {
            // A taxa da exponencial antiga (24): é com ela que a comparação faz sentido.
            antigo.step(alvo, 24.0, dt, 0.25);
            antigo.get(alvo)
        });
        assert!(suave < 2.0, "a mola pulsou {suave}"); // medido: 1,61
        assert!(aos_trancos > 5.0, "o antigo pulsava {aos_trancos}");
    }

    /// Parou de apertar: a mola chega no alvo exato, sem passar dele, e o laço dorme.
    #[test]
    fn a_mola_assenta_sem_passar_do_alvo() {
        let mut mola = Mola::default();
        mola.snap(0.0);
        let mut quadros = 0;
        while mola.step(640.0, GRID_SPRING, 1.0 / 120.0, 0.25) {
            assert!(mola.get(640.0) <= 640.0);
            quadros += 1;
            assert!(quadros < 120, "mais de um segundo para assentar");
        }
        assert_eq!(mola.get(640.0), 640.0);
        assert_eq!(mola.velocity(), 0.0);
    }

    #[test]
    fn a_arte_nova_aparece_e_sai_da_lista() {
        let mut a = ArteChegando::default();
        a.chegou(7, 3);
        assert_eq!(a.opacidade(7), 0.0);
        assert_eq!(a.antes(7), 3, "a capa velha fica por baixo");
        assert_eq!(a.antes(8), -1);
        assert_eq!(a.opacidade(8), 1.0, "quem não chegou agora está inteira");
        assert!(a.passo(ART_IN * 0.5));
        assert!(a.opacidade(7) > 0.0 && a.opacidade(7) < 1.0);
        assert!(!a.passo(ART_IN), "acabou: o laço pode dormir");
        assert_eq!(a.opacidade(7), 1.0);
        for j in 0..40 {
            a.chegou(j, -1);
        }
        assert_eq!(a.opacidade(39), 0.0, "cheia, a mais nova ainda entra");
    }

    fn settle(ui: &mut UiState, hz: f32) -> (usize, f32) {
        let mut frames = 0;
        let mut first = f32::NAN;
        while step(ui, 1.0 / hz) {
            if first.is_nan() {
                first = ui.motion.section.get(0.0);
            }
            frames += 1;
            assert!(frames < 10_000, "movimento sem fim: o laço nunca dormiria");
        }
        (frames, first)
    }

    #[test]
    fn first_frame_is_the_biggest_step_and_motion_ends_exactly() {
        let mut ui = UiState {
            screen: Screen::Settings,
            ..Default::default()
        };
        assert!(!step(&mut ui, MAX_DT), "a primeira tela não anima do nada");
        ui.settings_section = 1;
        assert!(step(&mut ui, 10.0), "um toque pede quadro");
        // Acordar depois de 10 s conta como um quadro de 60 Hz. A mola parte do embalo que
        // tinha (zero): o primeiro quadro já anda, sem tranco. Mesmo contrato de
        // `scripts/motion_lab.py`: nenhum quadro de 60 Hz anda mais que 20% de uma casa.
        let after_wake = ui.motion.section.get(0.0);
        assert!(after_wake > 0.0 && after_wake < 0.12, "{after_wake}");
        let mut previous = after_wake;
        while step(&mut ui, MAX_DT) {
            let now = ui.motion.section.get(0.0);
            assert!(now - previous <= 0.20, "sem tranco: um quadro andou {}", now - previous);
            assert!(now >= previous - 1e-6, "nunca volta para trás");
            assert!(now <= 1.005, "sem quique: passou do alvo ({now})");
            previous = now;
        }
        assert_eq!(ui.motion.section.get(0.0), 1.0, "repouso é exato");
        assert!(!ui.motion.active);
    }

    #[test]
    fn diag_tempo_por_secao() {
        for alvo in 0..SECTIONS {
            let mut ui = UiState { screen: Screen::Settings, ..Default::default() };
            step(&mut ui, 0.0);
            ui.settings_section = alvo;
            let (frames, _) = settle(&mut ui, 60.0);
            eprintln!("DIAG secao {alvo} {:?}: {} ms", SettingsSection::ALL[alvo], frames as f32 * 1000.0 / 60.0);
        }
    }
    #[test]
    fn settles_fast_at_any_refresh_rate() {
        for hz in [60.0, 144.0, 360.0] {
            let mut ui = UiState {
                screen: Screen::Settings,
                ..Default::default()
            };
            step(&mut ui, 0.0);
            ui.settings_section = 4;
            let (frames, _) = settle(&mut ui, hz);
            let ms = frames as f32 * 1000.0 / hz;
            // Quatro posições de distância até o encaixe EXATO (o pouso visual vem bem antes,
            // ver `scripts/motion_lab.py`): o deslize é para ser visto, mas não pode arrastar.
            assert!(ms < 650.0, "{hz} Hz levou {ms} ms");
        }
    }

    #[test]
    fn retargeting_mid_flight_never_jumps() {
        let mut ui = UiState {
            screen: Screen::Settings,
            ..Default::default()
        };
        step(&mut ui, 0.0);
        ui.settings_section = 3;
        step(&mut ui, 1.0 / 144.0);
        let before = ui.motion.section.get(0.0);
        ui.settings_section = 0;
        step(&mut ui, 1.0 / 144.0);
        let after = ui.motion.section.get(0.0);
        // A mola guarda o embalo: no quadro da troca ela não salta (nem para trás, nem
        // para a frente); faz a curva e volta, e assenta EXATO no alvo novo sem passar dele.
        assert!((after - before).abs() < 0.1, "saltou de {before} para {after}");
        let mut quadros = 0;
        while step(&mut ui, 1.0 / 144.0) {
            assert!(ui.motion.section.get(0.0) >= -0.005, "passou do alvo novo");
            quadros += 1;
            assert!(quadros < 2000);
        }
        assert_eq!(ui.motion.section.get(0.0), 0.0);
    }

    #[test]
    fn untouched_channels_draw_the_target_and_reduced_motion_never_wakes() {
        let ui = UiState::default();
        assert_eq!(ui.motion.section.get(7.0), 7.0);
        assert_eq!(ui.motion.screen_in.ease(0.0, SCREEN_IN), 1.0);
        let mut ui = UiState {
            screen: Screen::Library,
            ..Default::default()
        };
        ui.motion.reduced = true;
        step(&mut ui, 0.0);
        ui.screen = Screen::Settings;
        ui.settings_section = 5;
        ui.motion.press();
        assert!(!step(&mut ui, MAX_DT));
        assert_eq!(ui.motion.section.get(5.0), 5.0);
    }

    #[test]
    fn idle_screen_requests_no_frames() {
        for screen in [Screen::Settings, Screen::SystemPanel, Screen::Console, Screen::Library] {
            let mut ui = UiState {
                screen,
                ..Default::default()
            };
            step(&mut ui, 0.0);
            for _ in 0..3 {
                assert!(!step(&mut ui, MAX_DT), "{screen:?} em repouso pediu quadro");
            }
        }
    }

    #[test]
    fn screen_change_plays_entry_then_rests() {
        let mut ui = UiState {
            screen: Screen::Library,
            ..Default::default()
        };
        step(&mut ui, 0.0);
        ui.screen = Screen::Settings;
        assert!(step(&mut ui, MAX_DT));
        let p = ui.motion.screen_in.ease(0.0, SCREEN_IN);
        assert!(p > 0.3 && p < 1.0, "{p}");
        let (frames, _) = settle(&mut ui, 60.0);
        assert!(frames as f32 / 60.0 <= SECTION_IN + SCREEN_IN);
    }
}
