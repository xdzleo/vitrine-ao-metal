//! Onde cada coisa fica na tela.
//!
//! Este módulo transforma o estado da interface numa lista plana de
//! quadriláteros. Nada aqui fala com a GPU e nada aqui aloca fora da arena do
//! quadro: entra o estado, sai um `&[Quad]`, e o desenho é uma única chamada.
//!
//! As medidas vêm do QML do Omakade, que é a referência visual. Onde há um
//! número solto, o comentário diz de qual propriedade ele saiu — é o que
//! permite conferir os dois lado a lado sem adivinhar.
//!
//! O RECORTE É O QUE SEGURA O CUSTO: a lista só recebe as linhas da grade que
//! estão dentro da janela. Uma biblioteca de dez mil jogos produz a mesma
//! quantidade de quadriláteros que uma de quinhentos, porque a tela é a mesma.
//! Sem isso, o custo cresceria com a biblioteca, que é exatamente o defeito da
//! interface antiga.

use crate::arena::Arena;
use crate::library::{Completion, Library, Mode, Source};
use crate::text::{Atlas, Font};
use crate::theme::{alpha, metrics as m, Color, Theme, TRANSPARENT};

/// Um retângulo desenhado. Tudo na tela é um destes: cartão, capa, pílula,
/// borda de foco, barra de progresso e cada letra.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Quad {
    /// x, y, largura, altura — em pixels da janela.
    pub rect: [f32; 4],
    pub fill: Color,
    /// Cor da borda no modo sólido; segunda cor no modo degradê.
    pub border: Color,
    /// raio, espessura da borda, modo, reservado.
    pub params: [f32; 4],
    /// Recorte no atlas de glifos. Só o modo texto usa.
    pub uv: [f32; 4],
}

pub mod mode {
    /// Retângulo de canto arredondado, com borda opcional.
    pub const SOLID: f32 = 0.0;
    /// Glifo: a cobertura vem do atlas e a cor, do preenchimento.
    pub const GLYPH: f32 = 1.0;
    /// Degradê vertical: transparente em cima, `fill` embaixo.
    pub const SHADE: f32 = 2.0;
    /// Degradê horizontal de `fill` até `border`.
    pub const RAMP: f32 = 3.0;
    /// Capa: a arte real, da fatia indicada em `params.w`.
    pub const COVER: f32 = 4.0;
    /// Icone de conquista: mesma ideia da capa, noutro vetor e noutro tamanho.
    pub const ICON: f32 = 5.0;
}

/// A lista em construção. Escreve direto na memória do quadro; quando enche,
/// para de aceitar em vez de crescer — crescer significaria alocar no meio do
/// quadro, que é o que a arena existe para evitar.
pub struct QuadList<'a> {
    slots: &'a mut [Quad],
    len: usize,
    dropped: usize,
}

impl<'a> QuadList<'a> {
    pub fn new(slots: &'a mut [Quad]) -> Self {
        Self {
            slots,
            len: 0,
            dropped: 0,
        }
    }

    pub fn push(&mut self, quad: Quad) {
        if self.len == self.slots.len() {
            self.dropped += 1;
            return;
        }
        self.slots[self.len] = quad;
        self.len += 1;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn dropped(&self) -> usize {
        self.dropped
    }

    pub fn as_slice(&self) -> &[Quad] {
        &self.slots[..self.len]
    }

    /// Retângulo cheio, com borda opcional.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Color, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill,
            border: TRANSPARENT,
            params: [radius, 0.0, mode::SOLID, 0.0],
            uv: [0.0; 4],
        });
    }

    pub fn bordered(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Color,
        border: Color,
        border_width: f32,
        radius: f32,
    ) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill,
            border,
            params: [radius, border_width, mode::SOLID, 0.0],
            uv: [0.0; 4],
        });
    }

    /// Degradê vertical de transparente até `fill`, que é como o Omakade
    /// escurece o pé da capa para o título ficar legível sobre qualquer arte.
    pub fn shade(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Color, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill,
            border: TRANSPARENT,
            params: [radius, 0.0, mode::SHADE, 0.0],
            uv: [0.0; 4],
        });
    }

    /// Degradê horizontal entre duas cores — o preenchimento da capa enquanto
    /// a arte real não chegou.
    pub fn ramp(&mut self, x: f32, y: f32, w: f32, h: f32, from: Color, to: Color, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill: from,
            border: to,
            params: [radius, 0.0, mode::RAMP, 0.0],
            uv: [0.0; 4],
        });
    }

    /// A arte de uma conquista, da fatia indicada.
    pub fn icon(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill: TRANSPARENT,
            border: TRANSPARENT,
            params: [radius, 0.0, mode::ICON, slice as f32],
            uv: [0.0, 0.0, 1.0, 1.0],
        });
    }

    /// A arte de uma capa, recortada pelo canto arredondado do cartão.
    pub fn cover(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill: TRANSPARENT,
            border: TRANSPARENT,
            params: [radius, 0.0, mode::COVER, slice as f32],
            uv: [0.0, 0.0, 1.0, 1.0],
        });
    }

    /// Uma linha de texto, com o topo da caixa da linha em `y`.
    pub fn text(&mut self, font: &Font, x: f32, y: f32, s: &str, color: Color) -> f32 {
        self.tracked_text(font, x, y, s, color, 0.0)
    }

    /// Idem, com espaçamento extra entre letras — o `font.letterSpacing` do Qt,
    /// que a marca e alguns rótulos pequenos usam.
    pub fn tracked_text(
        &mut self,
        font: &Font,
        x: f32,
        y: f32,
        s: &str,
        color: Color,
        tracking: f32,
    ) -> f32 {
        let mut pen = x;
        for ch in s.chars() {
            let glyph = font.glyph(ch);
            if glyph.w > 0.0 && ch != ' ' {
                self.push(Quad {
                    rect: [pen + glyph.left, y + glyph.top, glyph.w, glyph.h],
                    fill: color,
                    border: TRANSPARENT,
                    params: [0.0, 0.0, mode::GLYPH, 0.0],
                    uv: [glyph.u0, glyph.v0, glyph.u1, glyph.v1],
                });
            }
            pen += glyph.advance + tracking;
        }
        pen - x
    }

    /// Texto centrado verticalmente numa faixa de altura `h`.
    pub fn text_centered_y(
        &mut self,
        font: &Font,
        x: f32,
        y: f32,
        h: f32,
        s: &str,
        color: Color,
    ) -> f32 {
        self.text(font, x, y + (h - font.line_height) * 0.5, s, color)
    }
}

/// Largura do texto mais o espaçamento entre letras, para dimensionar caixas.
fn tracked_width(font: &Font, s: &str, tracking: f32) -> f32 {
    font.measure(s) + tracking * s.chars().count().saturating_sub(1) as f32
}

/// As variantes de fonte que a tela usa, pela ordem em que foram pedidas ao
/// atlas. Guardar índices em vez de referências evita empréstimos cruzados.
#[derive(Clone, Copy)]
pub struct Fonts {
    pub brand: usize,
    pub micro: usize,
    pub micro_bold: usize,
    pub tiny: usize,
    pub tiny_bold: usize,
    pub sub: usize,
    pub chip: usize,
    pub chip_bold: usize,
    pub card: usize,
    pub cover: usize,
    pub empty_title: usize,
    pub empty_body: usize,
    pub empty_mark: usize,
    /// Titulo da ficha do jogo. Grande.
    pub detail_title: usize,
    /// Numero grande dos cartoes de estatistica da ficha.
    pub detail_value: usize,
}

/// Onde o foco está. A navegação por controle anda entre estas regiões, e o
/// desenho precisa saber para acender a borda certa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Modes(usize),
    Search,
    Sources(usize),
    Grid,
    /// Uma posição da fileira do cabeçalho. Ver `HEADER_ITEMS`.
    Header(usize),
}

/* CONSTANTES NOMEADAS POR POSIÇÃO, E NÃO UMA TABELA ITERÁVEL.
 *
 * Tentei a tabela e ela não é implementável: os itens do cabeçalho são
 * heterogêneos — 0..2 são chips de modo num laço que testa
 * `Focus::Modes(i) || Focus::Header(i)`, o 3 é a caixa de busca com largura
 * calculada e não medida por texto, e o último é um chip com a foto do perfil
 * embutida. `fn header` não pode percorrer uma tabela.
 *
 * O QUE RESOLVE O DEFEITO DE VERDADE — e ele era REAL: inserir um item no meio
 * reaponta `HeaderAction::at` e os literais `Focus::Header(4)` e
 * `Focus::Header(5)` do desenho SEM NENHUM ERRO DE COMPILAÇÃO, dando um botão
 * que faz a coisa do vizinho. A cura é a posição virar nome, num lugar só,
 * com teste. */
/// Quantas coisas a fileira do cabeçalho tem, na ordem em que aparecem.
pub const HEADER_ITEMS: usize = 7;
/// Os três filtros: tudo, favoritos, recentes.
pub const H_MODOS: usize = 0;
pub const H_BUSCA: usize = 3;
/// A fila de downloads fica ENTRE a busca e as configurações: ela é conteúdo,
/// e as configurações são a última coisa antes da conta.
pub const H_DOWNLOADS: usize = 4;
pub const H_SETTINGS: usize = 5;
pub const H_CONTA: usize = 6;

/// O que cada posição do cabeçalho faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderAction {
    /// Trocar para este filtro: tudo, favoritos, recentes.
    Mode(usize),
    Search,
    Downloads,
    Settings,
    Xbox,
}

impl HeaderAction {
    pub fn at(index: usize) -> Self {
        match index {
            H_MODOS..=2 => HeaderAction::Mode(index),
            H_BUSCA => HeaderAction::Search,
            H_DOWNLOADS => HeaderAction::Downloads,
            H_SETTINGS => HeaderAction::Settings,
            _ => HeaderAction::Xbox,
        }
    }
}

/// Qual tela está na frente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Library,
    /// A ficha de um jogo: capa grande, ações, conquistas.
    Detail,
    /// Onde as fontes de catálogo se administram.
    Settings,
    /// A fila de downloads. ABA, como as configurações: o cabeçalho fica,
    /// porque é ele que diz onde a pessoa está e como voltar.
    Downloads,
}

/// O que a ficha de um jogo pode fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailAction {
    /// Abrir o jogo instalado.
    Play,
    /// Mandar o endereço de download para quem sabe baixar.
    Download,
    Favorite,
    /// Destrancar no Xbox o que a Steam ja tem destrancado.
    ///
    /// SO APARECE PARA JOGO DA STEAM com conquistas lidas: para um jogo do
    /// Xbox nao ha de onde sincronizar, e um botao que nao faz nada e pior que
    /// botao nenhum.
    SyncXbox,
    Back,
}

impl DetailAction {
    pub const ALL: [DetailAction; 4] = [
        DetailAction::Play,
        DetailAction::Favorite,
        DetailAction::SyncXbox,
        DetailAction::Back,
    ];

    /// As ações que a ficha DESENHA agora, na ordem em que aparecem.
    ///
    /// UMA LISTA SÓ PARA DESENHAR E PARA ANDAR, e este é o defeito que ela
    /// conserta: a navegação percorria `ALL`, com quatro posições, enquanto a
    /// tela desenhava duas ou três. `SyncXbox` só existe quando há o que
    /// sincronizar, e `Back` nunca foi desenhado. O resultado era o foco sumir
    /// ao apertar direita — ele ia parar numa posição que não está na tela — e
    /// o `A` ali cair no ramo de "volta para a biblioteca". Da poltrona isso é
    /// indistinguível de "o botão não funciona".
    ///
    /// Duas listas que precisam concordar e não concordam é a forma mais comum
    /// de interface quebrar em silêncio. Agora é uma só.
    pub fn visible(has_sync: bool) -> Vec<DetailAction> {
        let mut out = vec![DetailAction::Play, DetailAction::Favorite];
        if has_sync {
            out.push(DetailAction::SyncXbox);
        }
        out
    }
}

/// Uma conquista, como a ficha a mostra.
#[derive(Clone, Debug, Default)]
pub struct AchievementRow {
    pub name: String,
    pub description: String,
    pub unlocked: bool,
    pub unlocked_on: String,
    pub gamerscore: u32,
    pub secret: bool,
    /// Endereço da arte, que é também a chave do cache dela.
    pub icon_url: String,
    /// Fatia da arte no vetor de ícones, ou -1 enquanto ela não chegou.
    ///
    /// O -1 NÃO É ERRO nem estado transitório a esconder: é a primeira vez que
    /// esta ficha é aberta, e a arte está sendo baixada. Enquanto isso a linha
    /// desenha a marca que já desenhava, e o ícone aparece no quadro seguinte
    /// ao da chegada — sem reconstruir a tela e sem a lista pular de lugar,
    /// porque o espaço dele já estava reservado.
    pub icon: i32,
}

/// Uma tarefa da fila, como a tela de downloads a mostra.
///
/// TIPO PRÓPRIO DO LAYOUT, preenchido por `.map()` a partir do retrato do
/// serviço — como já acontece com as fontes e com as conquistas. Atribuir o
/// tipo do serviço direto obrigaria o `layout` a conhecer `PathBuf` e a lista
/// de arquivos de uma tarefa, que é coisa que a tela nunca desenha.
///
/// TUDO JÁ VEM EM TEXTO: `format!` aloca, e alocar no laço do quadro é a única
/// coisa que este programa não faz.
#[derive(Clone, Debug, Default)]
pub struct DownloadRow {
    /// A SELEÇÃO É POR ISTO, não por posição: uma tarefa que termina reordena
    /// a lista, e com índice o dedo mira uma coisa e o `A` acerta outra.
    pub id: u64,
    pub titulo: String,
    pub rotulo: String,
    pub tamanho: String,
    pub velocidade: String,
    pub falta: String,
    pub motivo: String,
    pub caminho: String,
    /// 0..1, já clampado no serviço.
    pub fracao: f32,
    /// 0 acento, 1 verde, 2 amarelo, 3 apagado.
    pub cor: u8,
    /// (o que está na vez, quantos).
    pub arquivos: (u8, u8),
}

/// O que a tela de downloads pede ao laço.
///
/// PELO MESMO CAMINHO DA AÇÃO DA FICHA: o tratador de entrada não fala com
/// serviço nenhum; ele deposita o pedido e o laço age no quadro seguinte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    /// Pausa, retoma ou tenta de novo — o que fizer sentido para o estado.
    Principal(u64),
    /// Cancela. DOIS APERTOS.
    Cancelar(u64),
    /// Começa o fluxo de entrada da conta.
    Entrar,
    /// Cola o token da área de transferência.
    ColarToken,
    /// Troca a unidade de destino.
    Pasta(i32),
}

/// Uma fonte cadastrada, como as configurações a mostram.
#[derive(Clone, Debug, Default)]
pub struct SourceRow {
    pub url: String,
    pub name: String,
    pub titles: usize,
    pub cached: bool,
}

pub struct UiState {
    pub screen: Screen,
    pub mode: Mode,
    pub query: String,
    pub source_filter: usize,
    pub selected: usize,
    pub scroll: f32,
    pub focus: Focus,
    /// Gamertag da conta conectada, quando há uma.
    pub gamertag: Option<String>,
    pub connecting: bool,
    pub status: String,
    /// As fontes de catálogo cadastradas.
    pub sources: Vec<SourceRow>,
    /// Uma linha do que aconteceu por último no catálogo.
    pub catalogue_status: String,
    pub catalogue_working: bool,
    /// Onde o arquivo da lista de fontes está, para a tela poder dizer.
    pub sources_path: String,
    /// Qual jogo a ficha está mostrando, quando ela está aberta.
    pub detail: usize,
    /// Qual ação da ficha está em foco.
    pub detail_action: usize,
    /// As conquistas do título que a ficha mostra.
    pub achievements: Vec<AchievementRow>,
    /// O teclado na tela, quando esta aberto.
    ///
    /// `None` e o caso comum. Enquanto for `Some`, ele come toda a entrada: o
    /// direcional anda na grade de letras e nao na grade de jogos, e o A digita
    /// em vez de abrir. Sem isso os dois responderiam ao mesmo botao.
    pub keyboard: Option<Keyboard>,
    /// O endereco sendo digitado nas configuracoes.
    pub source_draft: String,
    /// Um endereco de fonte terminado de digitar, esperando quem o cadastre.
    ///
    /// O tratador de entrada nao fala com o servico de fontes; quem fala e o
    /// laco. Deixar aqui e como o resultado atravessa sem dar ao tratador uma
    /// dependencia que ele nao deveria ter.
    pub source_submit: Option<String>,
    /// Se o som da navegacao esta ligado. As configuracoes mostram e alternam.
    pub sound_on: bool,
    /// De qual jogo da Steam a lista de conquistas na tela e. Zero quando a
    /// lista veio do Xbox.
    pub achievements_app: u32,
    /// Os nomes das conquistas ja obtidas na Steam, para a sincronizacao.
    pub steam_unlocked: Vec<String>,
    /// A pessoa pediu para entrar na conta do Xbox pelo cabecalho.
    pub wants_connect: bool,
    /// A pontuacao total da conta do Xbox. Vazia sem conta ligada.
    pub gamerscore: String,
    /// Fatia da foto do perfil no vetor de icones, ou -1 enquanto nao chegou.
    pub avatar: i32,
    /// Endereco da foto, que e a chave do cache dela.
    pub avatar_url: String,

    /* ---------------- downloads ---------------- */
    /// A fila, na ordem em que a tela mostra.
    pub downloads: Vec<DownloadRow>,
    /// Qual tarefa esta em foco, POR IDENTIDADE. Zero quando nenhuma.
    pub download_pick: u64,
    /// A posicao correspondente, derivada a cada quadro por varredura linear
    /// (sao no maximo dezesseis linhas — e uma varredura de nada). So para
    /// desenhar; ninguem decide nada com ela.
    pub download_sel: usize,
    /// A tarefa com cancelamento armado, ou zero.
    ///
    /// EXPIRA QUANDO O FOCO SAI DA LINHA OU QUANDO A TELA E DEIXADA, NUNCA POR
    /// TEMPO: um "expira em 3 s" obrigaria o laco a acordar em T+3 s so para
    /// apagar um texto, e "nada de laco que acorda a toa" e regra desta casa.
    pub download_confirm: u64,
    /// A linha de estado do download.
    ///
    /// CAMPO PROPRIO E NAO `ui.status`: aquele e reescrito a cada resposta do
    /// Xbox, entao a frase do download seria apagada por uma varredura de
    /// conquistas que ninguem pediu.
    pub download_status: String,
    /// Uma linha sobre a conta do Real-Debrid, quando ha o que dizer.
    pub download_conta: String,
    /// "312 GB livres em D:".
    pub download_livre: String,
    /// Onde os jogos sao gravados.
    pub download_pasta: String,
    /// Qual secao das configuracoes esta aberta.
    pub settings_section: usize,
    /// Qual acao da secao esta em foco.
    pub settings_action: usize,
    pub folder_draft: String,
    pub downloads_ativos: u8,
    pub downloads_falhas: u8,
    /// Ha conta do Real-Debrid utilizavel? E o que decide se o botao da ficha
    /// enfileira ou entrega ao sistema.
    pub debrid_ok: bool,
    /// O codigo grande da tela de entrada. Vazio quando nao ha fluxo aberto.
    pub device_code: String,
    /// O texto que digitar o token esta montando.
    pub token_draft: String,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            screen: Screen::Library,
            mode: Mode::All,
            query: String::new(),
            source_filter: 0,
            selected: 0,
            scroll: 0.0,
            focus: Focus::Grid,
            gamertag: None,
            connecting: false,
            status: String::new(),
            sources: Vec::new(),
            catalogue_status: String::new(),
            catalogue_working: false,
            sources_path: String::new(),
            detail: 0,
            detail_action: 0,
            achievements: Vec::new(),
            keyboard: None,
            source_draft: String::new(),
            source_submit: None,
            sound_on: true,
            achievements_app: 0,
            steam_unlocked: Vec::new(),
            wants_connect: false,
            gamerscore: String::new(),
            avatar: -1,
            avatar_url: String::new(),
            downloads: Vec::new(),
            download_pick: 0,
            download_sel: 0,
            download_confirm: 0,
            download_status: String::new(),
            download_conta: String::new(),
            download_livre: String::new(),
            download_pasta: String::new(),
            settings_section: 0,
            settings_action: 0,
            folder_draft: String::new(),
            downloads_ativos: 0,
            downloads_falhas: 0,
            debrid_ok: false,
            device_code: String::new(),
            token_draft: String::new(),
        }
    }
}

/// A geometria da grade, calculada uma vez por quadro e reaproveitada pela
/// rolagem e pela navegação — as três precisam concordar, e concordam porque
/// vêm daqui.
#[derive(Clone, Copy)]
pub struct Grid {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub columns: u32,
    pub cell_w: f32,
    pub cell_h: f32,
    pub rows: u32,
}

impl Grid {
    pub fn content_height(&self) -> f32 {
        self.rows as f32 * self.cell_h
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height() - self.height).max(0.0)
    }
}

/// Só a geometria, sem desenhar. A entrada precisa dela antes do quadro para
/// decidir para onde o direcional leva o foco.
pub fn grid_of(width: f32, height: f32, count: usize) -> Grid {
    let side = m::page_side(width);
    let top = m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + m::BUTTON_H_COMPACT + m::SECTION_GAP
        + m::BUTTON_H_COMPACT
        + m::SECTION_GAP;

    let x = side;
    let y = top;
    // A grade vive dentro da coluna da página e reserva 20px de calha à direita
    // para a barra de rolagem — `GridView.anchors.rightMargin` no original.
    let full_w = width - side * 2.0;
    let grid_w = full_w - m::GRID_RIGHT;
    let grid_h = (height - m::PAGE_BOTTOM - y).max(0.0);

    let columns = ((grid_w / m::GRID_COLUMN_TARGET).floor() as u32)
        .clamp(m::GRID_MIN_COLUMNS, m::GRID_MAX_COLUMNS);
    let cell_w = grid_w / columns as f32;
    let cell_h = (cell_w * 1.5).round() + m::CELL_EXTRA_H;
    let rows = (count as u32).div_ceil(columns);

    Grid {
        x,
        y,
        width: grid_w,
        height: grid_h,
        columns,
        cell_w,
        cell_h,
        rows,
    }
}

/// Monta a tela inteira.
pub fn build<'a>(
    arena: &'a Arena,
    capacity: usize,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    visible: &[u32],
    ui: &UiState,
    width: f32,
    height: f32,
) -> Option<QuadList<'a>> {
    let slots = arena.alloc_filled(capacity, Quad::default())?;
    let mut list = QuadList::new(slots);

    /* A ficha é uma tela inteira e substitui a biblioteca, ao contrário das
     * configurações, que são uma sobreposição. Desenhar a grade atrás dela
     * seria trabalho jogado fora, já que nada dela apareceria. */
    if ui.screen == Screen::Detail {
        let game = visible
            .get(ui.detail)
            .map(|&index| index as usize)
            .unwrap_or(0);
        if game < library.len() {
            detail(
                &mut list, theme, atlas, fonts, library, game, ui, width, height,
            );
            return Some(list);
        }
    }

    list.rect(0.0, 0.0, width, height, theme.background, 0.0);

    let side = m::page_side(width);
    header(&mut list, theme, atlas, fonts, ui, width, side);
    source_row(
        &mut list, theme, atlas, fonts, ui, library, visible, width, side,
    );
    organize_row(&mut list, theme, atlas, fonts, width, side);

    /* AS CONFIGURAÇÕES SÃO UMA ABA, NÃO UMA JANELA POR CIMA.
     *
     * Elas eram uma sobreposição sobre a biblioteca. Numa tela de televisão,
     * com um controle na mão, sobreposição é o pior dos dois mundos: a grade
     * continua atrás disputando a atenção, e não fica claro se o direcional
     * anda nela ou na caixa da frente. Numa aba a resposta é óbvia porque só
     * existe uma coisa na tela.
     *
     * O cabeçalho fica — é o que diz onde a pessoa está e como voltar. O que
     * some é a grade. */
    /* A FILA DE DOWNLOADS É ABA PELO MESMO MOTIVO DAS CONFIGURAÇÕES. Numa tela
     * de televisão, com um controle na mão, sobreposição é o pior dos dois
     * mundos: a grade continua atrás disputando a atenção, e não fica claro se
     * o direcional anda nela ou na caixa da frente. */
    if ui.screen == Screen::Downloads {
        downloads(&mut list, theme, atlas, fonts, ui, width, height);
        if let Some(board) = ui.keyboard.as_ref() {
            let text = typing_text(ui, board.target);
            keyboard(&mut list, atlas, fonts, theme, board, text, width, height);
        }
        return Some(list);
    }

    if ui.screen == Screen::Settings {
        settings(&mut list, theme, atlas, fonts, ui, width, height);
        if let Some(board) = ui.keyboard.as_ref() {
            let text = typing_text(ui, board.target);
            keyboard(&mut list, atlas, fonts, theme, board, text, width, height);
        }
        return Some(list);
    }

    let grid = grid_of(width, height, visible.len());
    if visible.is_empty() {
        empty_state(&mut list, theme, atlas, fonts, &grid);
    } else {
        cards(
            &mut list, theme, atlas, fonts, library, visible, ui, &grid,
        );
        scrollbar(&mut list, theme, &grid, ui.scroll, width, side);
    }

    /* As configurações desenham POR CIMA da biblioteca, não no lugar dela.
     *
     * É o que o Omakade faz, e o motivo é bom: a pessoa continua vendo onde
     * estava, e fechar a sobreposição não custa remontar a tela de trás. Como
     * tudo aqui é uma lista plana desenhada em ordem, "por cima" é literalmente
     * "depois" — não há camada nem alvo intermediário. */
    /* O TECLADO É A ÚLTIMA COISA, sempre. Ele é o que está na frente de tudo
     * enquanto existe — inclusive das configurações, que é de onde ele é aberto
     * para cadastrar fonte. Desenhá-lo antes o deixaria por baixo da tela que o
     * chamou. */
    if let Some(board) = ui.keyboard.as_ref() {
        let text = typing_text(ui, board.target);
        keyboard(&mut list, atlas, fonts, theme, board, text, width, height);
    }

    Some(list)
}

/* ------------------------------------------------------------------ */
/* Ficha do jogo                                                      */
/* ------------------------------------------------------------------ */

/// A ficha de um jogo: capa grande, ações, estatísticas e conquistas.
///
/// As medidas vêm da segunda captura de referência do Omakade, que é de 1600 de
/// largura, e são escaladas para esta tela. Escalar em vez de recalcular mantém
/// a proporção entre capa, título e cartão em qualquer monitor — que é o que faz
/// a tela ser a mesma, e não parecida.
///
/// Ela desenha NO LUGAR da biblioteca e não por cima: ao contrário das
/// configurações, é uma tela inteira, e o fundo da grade atrás só disputaria
/// atenção com a arte grande.
#[allow(clippy::too_many_arguments)]
fn detail(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    game: usize,
    ui: &UiState,
    width: f32,
    height: f32,
) {
    let scale = width / 1600.0;
    let s = |value: f32| value * scale;

    list.rect(0.0, 0.0, width, height, theme.background, 0.0);

    /* A arte da capa como plano de fundo, esmaecida e escurecida.
     *
     * É o que o Omakade faz e o motivo é bom: a ficha de um jogo tem que
     * parecer daquele jogo. Um fundo chapado serviria a qualquer um. */
    if library.cover[game] >= 0 {
        list.cover(0.0, 0.0, width, height * 0.62, library.cover[game] as u32, 0.0);
        list.rect(
            0.0,
            0.0,
            width,
            height * 0.62,
            alpha(theme.background, 0.88),
            0.0,
        );
        list.shade(
            0.0,
            height * 0.30,
            width,
            height * 0.32,
            theme.background,
            0.0,
        );
    }

    let chip_font = atlas.font(fonts.chip);
    let tiny = atlas.font(fonts.tiny);
    let body = atlas.font(fonts.sub);

    // Voltar, no canto superior esquerdo, como na referência.
    let back_focused = ui.detail_action == 2;
    chip(
        list,
        theme,
        atlas,
        fonts,
        s(24.0),
        s(60.0),
        "\u{2190} VOLTAR",
        false,
        back_focused,
        false,
    );

    /* ---------------- capa grande ---------------- */
    let cover_x = s(97.0);
    let cover_y = s(90.0);
    let cover_w = s(497.0);
    let cover_h = cover_w * 1.5;
    let radius = theme.corner_radius.max(6.0);

    // Sombra deslocada, como no cartão da grade.
    list.rect(
        cover_x + s(8.0),
        cover_y + s(10.0),
        cover_w,
        cover_h,
        alpha(theme.darker_background, 0.45),
        radius,
    );

    match library.cover[game] {
        slice if slice >= 0 => {
            list.cover(cover_x, cover_y, cover_w, cover_h, slice as u32, radius)
        }
        _ => {
            let (from, to) = cover_colors(library.title(game));
            list.ramp(cover_x, cover_y, cover_w, cover_h, from, to, radius);
        }
    }
    list.bordered(
        cover_x,
        cover_y,
        cover_w,
        cover_h,
        TRANSPARENT,
        alpha(theme.foreground, 0.18),
        1.0,
        radius,
    );

    /* ---------------- coluna da direita ---------------- */
    let right = s(657.0);
    let column = width - right - s(97.0);
    let mut y = s(96.0);

    let title_font = atlas.font(fonts.detail_title);
    let title = library.title(game).to_uppercase();
    list.tracked_text(
        title_font,
        right,
        y,
        &title_font.elide(&title, column),
        theme.bright_foreground,
        s(2.0),
    );
    y += title_font.line_height + s(12.0);

    let source = library.source[game];
    list.text(tiny, right, y, &source.label().to_uppercase(), theme.accent);
    y += tiny.line_height + s(20.0);

    // Uma frase que diz o que este jogo é para o programa.
    let sentence = match source {
        Source::Catalogue => "Disponivel numa fonte de catalogo. Ainda nao instalado.",
        Source::Xbox => "Da sua conta Xbox.",
        Source::Steam => "Instalado pela Steam.",
        Source::Local => "Instalado localmente.",
    };
    list.text(body, right, y, sentence, alpha(theme.foreground, 0.62));
    y += body.line_height + s(22.0);

    /* ---------------- ações ---------------- */
    let action_center = y + m::BUTTON_H_COMPACT * 0.5;
    let mut x = right;

    // O verbo muda com a fonte: o que está no catálogo se baixa, o que está
    // instalado se joga. É o mesmo botão, e é a ação principal dos dois casos.
    let primary_label = match source {
        Source::Catalogue => "BAIXAR",
        /* O QUE A VITRINE BAIXOU NEM SEMPRE SE JOGA, E O BOTÃO TEM QUE DIZER
         * ISSO. Um repack cujo conteúdo é `.rar` termina numa pasta, e um chip
         * dizendo "JOGAR" que abre o Explorer é pior que um chip honesto.
         *
         * DERIVADO DO ALVO, sem estado novo: o marcador `vitrine.jogo` já
         * escolheu o alvo quando o download terminou, e a extensão dele é a
         * mesma informação. Devolve `&'static str`; nada aloca aqui.
         *
         * A LIMITAÇÃO FICA DITA NA TELA: "ABRIR A PASTA" é a única parte deste
         * fluxo que não se completa com o controle, porque o Explorer não se
         * opera com um. Não extraímos — ver a nota em `download::varrer_pasta`. */
        Source::Local => rotulo_local(library.target(game)),
        _ => "\u{25b6} JOGAR",
    };
    x += chip(
        list,
        theme,
        atlas,
        fonts,
        x,
        action_center,
        primary_label,
        false,
        ui.detail_action == 0,
        true,
    ) + s(8.0);

    let favorite_label = if library.favorite[game] {
        "\u{2665} FAVORITO"
    } else {
        "ADICIONAR AOS FAVORITOS"
    };
    x += chip(
        list,
        theme,
        atlas,
        fonts,
        x,
        action_center,
        favorite_label,
        library.favorite[game],
        ui.detail_action == 1,
        false,
    ) + s(8.0);

    /* O BOTÃO DE SINCRONIZAR SÓ EXISTE QUANDO HÁ O QUE SINCRONIZAR.
     *
     * Ele aparece para jogo da Steam com conquistas já obtidas, e some no resto
     * — num jogo do Xbox não há de onde puxar, e num jogo sem nada obtido não
     * há o que puxar. Um botão que existe e não faz nada é pior que botão
     * nenhum: ele ensina a pessoa a apertar e não confiar. */
    if !ui.steam_unlocked.is_empty() {
        chip(
            list,
            theme,
            atlas,
            fonts,
            x,
            action_center,
            &format!("SINCRONIZAR {} COM O XBOX", ui.steam_unlocked.len()),
            false,
            ui.detail_action == 2,
            false,
        );
    }
    y += m::BUTTON_H_COMPACT + s(30.0);

    /* ---------------- cartões de estatística ---------------- */
    let card_h = s(70.0);
    let card_gap = s(12.0);
    let card_w = (column - card_gap * 2.0) / 3.0;
    let value_font = atlas.font(fonts.detail_value);

    let unlocked = library.unlocked[game];
    let total = library.total[game];
    let percent = (library.progress(game) * 100.0).round() as u32;

    let cards: [(&str, String); 3] = [
        ("TEMPO DE JOGO", format!("{} HORAS", library.hours(game))),
        (
            "CONQUISTAS",
            if total == 0 {
                "—".to_string()
            } else {
                format!("{unlocked} / {total}")
            },
        ),
        (
            "CONCLUSAO",
            if total == 0 {
                "—".to_string()
            } else {
                format!("{percent}%")
            },
        ),
    ];

    for (index, (label, value)) in cards.iter().enumerate() {
        let cx = right + index as f32 * (card_w + card_gap);
        list.bordered(
            cx,
            y,
            card_w,
            card_h,
            alpha(theme.foreground, 0.045),
            alpha(theme.foreground, 0.12),
            1.0,
            theme.corner_radius.max(5.0),
        );
        list.text(
            atlas.font(fonts.micro),
            cx + s(14.0),
            y + s(12.0),
            label,
            theme.muted_text,
        );
        list.text(
            value_font,
            cx + s(14.0),
            y + s(30.0),
            value,
            theme.bright_foreground,
        );
    }
    y += card_h + s(30.0);

    /* ---------------- barra de conquistas ---------------- */
    if total > 0 {
        list.text(tiny, right, y, "PROGRESSO DE CONQUISTAS", theme.muted_text);
        let percent_text = format!("{percent}%");
        list.text(
            tiny,
            right + column - tiny.measure(&percent_text),
            y,
            &percent_text,
            theme.muted_text,
        );
        y += tiny.line_height + s(10.0);

        let bar_h = s(4.0);
        list.rect(
            right,
            y,
            column,
            bar_h,
            alpha(theme.foreground, 0.14),
            bar_h * 0.5,
        );
        list.rect(
            right,
            y,
            column * library.progress(game),
            bar_h,
            theme.accent,
            bar_h * 0.5,
        );
        y += bar_h + s(30.0);
    }

    /* ---------------- conquistas ---------------- */
    list.text(tiny, right, y, "CONQUISTAS", theme.foreground);
    y += tiny.line_height + s(12.0);

    if ui.achievements.is_empty() {
        list.text(
            body,
            right,
            y,
            if total == 0 {
                "Sem conquistas conhecidas para este titulo."
            } else {
                "Conecte a conta do Xbox para ver a lista."
            },
            alpha(theme.foreground, 0.42),
        );
    } else {
        // Duas colunas, como na referência. Só o que cabe até o pé da tela:
        // rolagem na lista entra quando fizer falta.
        let row_h = s(56.0);
        let row_gap = s(8.0);
        let rows = ((height - y - s(40.0)) / (row_h + row_gap)).floor().max(0.0) as usize;
        let shown = ui.achievements.len().min(rows * 2);
        let row_w = (column - card_gap) / 2.0;
        let micro = atlas.font(fonts.micro);

        for (index, achievement) in ui.achievements.iter().take(shown).enumerate() {
            let rx = right + (index % 2) as f32 * (row_w + card_gap);
            let ry = y + (index / 2) as f32 * (row_h + row_gap);

            /* A obtida se destaca da que falta. Sem essa diferença, a lista
             * vira um paredão uniforme e a pessoa não sabe onde está. */
            list.bordered(
                rx,
                ry,
                row_w,
                row_h,
                alpha(
                    if achievement.unlocked {
                        theme.accent
                    } else {
                        theme.foreground
                    },
                    if achievement.unlocked { 0.10 } else { 0.035 },
                ),
                alpha(theme.foreground, if achievement.unlocked { 0.16 } else { 0.08 }),
                1.0,
                theme.corner_radius.max(5.0),
            );

            let badge = s(36.0);
            let bx = rx + s(10.0);
            let by = ry + (row_h - badge) * 0.5;

            if achievement.icon >= 0 {
                /* A ARTE DE VERDADE. Vem lavada quando a conquista ainda não
                 * foi obtida: o Xbox manda a mesma arte para as duas, e é o
                 * brilho que separa "já é sua" de "ainda não". Escurecer a que
                 * falta em vez de esconder mostra o que a pessoa vai ganhar,
                 * que é metade da graça de olhar a lista. */
                if !achievement.unlocked {
                    list.icon(bx, by, badge, badge, achievement.icon as u32, s(4.0));
                    list.rect(
                        bx,
                        by,
                        badge,
                        badge,
                        alpha(theme.background, 0.62),
                        s(4.0),
                    );
                } else {
                    list.icon(bx, by, badge, badge, achievement.icon as u32, s(4.0));
                }
            } else {
                // Marca enquanto a arte não chegou. O lugar é o mesmo, então a
                // lista não se mexe quando ela chega.
                list.bordered(
                    bx,
                    by,
                    badge,
                    badge,
                    alpha(
                        theme.accent,
                        if achievement.unlocked { 0.28 } else { 0.08 },
                    ),
                    TRANSPARENT,
                    0.0,
                    s(4.0),
                );
            }
            if achievement.unlocked && achievement.icon < 0 {
                let check = "\u{2713}";
                list.text_centered_y(
                    chip_font,
                    rx + s(10.0) + (badge - chip_font.measure(check)) * 0.5,
                    ry + (row_h - badge) * 0.5,
                    badge,
                    check,
                    theme.bright_foreground,
                );
            }

            /* SECRETA E NÃO OBTIDA NÃO REVELA O NOME. É a única regra de
             * conteúdo que as conquistas têm, e quebrá-la estraga o jogo de
             * quem ainda está jogando. */
            let (name, detail_line) = if achievement.secret {
                ("Conquista secreta".to_string(), String::new())
            } else {
                (
                    achievement.name.clone(),
                    if achievement.unlocked && !achievement.unlocked_on.is_empty() {
                        format!("OBTIDA EM {}", achievement.unlocked_on)
                    } else {
                        achievement.description.clone()
                    },
                )
            };

            let text_x = rx + s(56.0);
            let text_w = row_w - s(56.0) - s(52.0);

            list.text(
                chip_font,
                text_x,
                ry + s(10.0),
                &chip_font.elide(&name, text_w),
                if achievement.unlocked {
                    theme.foreground
                } else {
                    alpha(theme.foreground, 0.55)
                },
            );
            if !detail_line.is_empty() {
                list.text(
                    micro,
                    text_x,
                    ry + s(30.0),
                    &micro.elide(&detail_line, text_w),
                    theme.muted_text,
                );
            }

            if achievement.gamerscore > 0 {
                let score = format!("{}", achievement.gamerscore);
                list.text_centered_y(
                    micro,
                    rx + row_w - s(14.0) - micro.measure(&score),
                    ry,
                    row_h,
                    &score,
                    alpha(theme.foreground, 0.45),
                );
            }
        }
    }

    // Legenda das teclas, no pé.
    let hint = atlas.font(fonts.micro);
    list.text(
        hint,
        right,
        height - s(28.0),
        "SETAS ESCOLHEM   \u{b7}   ENTER CONFIRMA   \u{b7}   ESC VOLTA",
        alpha(theme.foreground, 0.38),
    );
}

/* ------------------------------------------------------------------ */
/* Configurações                                                      */
/* ------------------------------------------------------------------ */

/* ------------------------------------------------------------------ */
/* A fila de downloads                                                */
/* ------------------------------------------------------------------ */

/// Quantas linhas cabem antes de a lista deslizar.
///
/// A ROLAGEM POR JANELA NÃO É ENFEITE: sem ela, da sétima tarefa em diante não
/// há como focar — e portanto não há como pausar, cancelar nem sequer LER por
/// que ela não anda, com um controle na mão. "+3 na fila" seria uma tela que
/// quebra numa noite de uso normal.
const LINHAS_VISIVEIS: usize = 6;

/// A tela da fila de downloads.
///
/// AS TRÊS COLUNAS NUMÉRICAS SÃO ANCORADAS EM X FIXO, fração do painel, nunca
/// fluídas pelo texto: `"9,8 MB/s"` virando `"12,3 MB/s"` empurraria a coluna
/// do tempo duas vezes por segundo, e a tela inteira respiraria.
fn downloads(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    width: f32,
    height: f32,
) {
    let side = m::page_side(width);
    let panel_w = width - side * 2.0;
    // Mesmo topo das configurações e da grade: uma aba começa onde a anterior
    // começava, senão o conteúdo pula de altura ao trocar de aba.
    let top = m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + m::BUTTON_H_COMPACT
        + m::SECTION_GAP
        + m::BUTTON_H_COMPACT
        + m::SECTION_GAP;

    let titulo_font = atlas.font(fonts.brand);
    let linha_font = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let chip_font = atlas.font(fonts.chip);

    let pad = 28.0;
    let row_h = 84.0;
    let row_gap = 10.0;

    list.text(titulo_font, side, top, "DOWNLOADS", theme.foreground);
    let mut y = top + titulo_font.line_height + 18.0;

    // Uma linha sobre a conta e o espaço, sempre no mesmo lugar.
    let cabecalho = if !ui.download_conta.is_empty() {
        &ui.download_conta
    } else if !ui.download_status.is_empty() {
        &ui.download_status
    } else {
        &ui.download_livre
    };
    if !cabecalho.is_empty() {
        list.text(
            micro,
            side,
            y,
            &micro.elide(cabecalho, panel_w),
            theme.muted_text,
        );
    }
    y += micro.line_height + 14.0;

    /* SEM CONTA E SEM FILA, O PAINEL VIRA A TELA DE ENTRADA. Ela é feita SÓ
     * COM O CONTROLE: o código grande vai para o telefone, e os outros dois
     * caminhos existem para quem tiver teclado por perto. */
    if !ui.debrid_ok && ui.downloads.is_empty() {
        entrada_debrid(list, theme, atlas, fonts, ui, side, y, panel_w);
        return;
    }

    if ui.downloads.is_empty() {
        list.bordered(
            side,
            y,
            panel_w,
            row_h,
            alpha(theme.foreground, 0.04),
            alpha(theme.foreground, 0.14),
            1.0,
            theme.corner_radius,
        );
        list.text_centered_y(
            linha_font,
            side + pad,
            y,
            row_h,
            "Nada baixando. Escolha um titulo do catalogo e aperte BAIXAR.",
            theme.muted_text,
        );
        return;
    }

    /* A JANELA DESLIZA PARA MANTER A SELEÇÃO DENTRO. Não há barra e não há
     * componente de rolagem: são duas contas. */
    let visiveis = LINHAS_VISIVEIS.min(
        (((height - y - m::PAGE_BOTTOM - 60.0) / (row_h + row_gap)).floor() as usize).max(1),
    );
    let primeira = ui.download_sel.saturating_sub(visiveis.saturating_sub(1));

    for (posicao, linha) in ui
        .downloads
        .iter()
        .enumerate()
        .skip(primeira)
        .take(visiveis)
    {
        let focada = posicao == ui.download_sel;
        let cor = match linha.cor {
            1 => theme.green,
            2 => theme.yellow,
            3 => theme.muted_text,
            _ => theme.accent,
        };

        list.bordered(
            side,
            y,
            panel_w,
            row_h,
            alpha(theme.foreground, if focada { 0.08 } else { 0.035 }),
            if focada {
                theme.accent
            } else {
                alpha(theme.foreground, 0.12)
            },
            if focada { 2.0 } else { 1.0 },
            theme.corner_radius,
        );

        // As colunas numéricas, da direita para a esquerda, em x FIXO.
        let col_falta = side + panel_w - pad - panel_w * 0.12;
        let col_velocidade = col_falta - panel_w * 0.14;
        let col_rotulo = col_velocidade - panel_w * 0.20;

        list.text(
            linha_font,
            side + pad,
            y + 14.0,
            &linha_font.elide(&linha.titulo, col_rotulo - side - pad - 12.0),
            theme.foreground,
        );
        list.text(micro, col_rotulo, y + 16.0, &linha.rotulo, cor);
        if !linha.velocidade.is_empty() {
            list.text(
                micro,
                col_velocidade,
                y + 16.0,
                &linha.velocidade,
                theme.muted_text,
            );
        }
        if !linha.falta.is_empty() {
            list.text(micro, col_falta, y + 16.0, &linha.falta, theme.muted_text);
        }

        // A segunda linha: caminho, arquivo da vez, tamanho — ou o motivo.
        let detalhe = if !linha.motivo.is_empty() {
            linha.motivo.clone()
        } else {
            let mut texto = linha.caminho.clone();
            if linha.arquivos.1 > 1 {
                texto.push_str(" · arquivo ");
                texto.push_str(&linha.arquivos.0.to_string());
                texto.push_str(" de ");
                texto.push_str(&linha.arquivos.1.to_string());
            }
            if !linha.tamanho.is_empty() {
                texto.push_str(" · ");
                texto.push_str(&linha.tamanho);
            }
            texto
        };
        list.text(
            micro,
            side + pad,
            y + 14.0 + linha_font.line_height + 4.0,
            &micro.elide(&detalhe, panel_w - pad * 2.0),
            if linha.motivo.is_empty() {
                theme.muted_text
            } else {
                theme.yellow
            },
        );

        /* A BARRA EXISTE EM TODOS OS ESTADOS, dentro da moldura: nada aparece
         * nem some quando a tarefa muda de estado, só muda de cor e de
         * comprimento. Aparecer e sumir é o que faz a tela piscar. */
        let barra_y = y + row_h - 12.0;
        let barra_w = panel_w - pad * 2.0;
        list.rect(
            side + pad,
            barra_y,
            barra_w,
            3.0,
            alpha(theme.foreground, 0.14),
            1.0,
        );
        if linha.fracao > 0.0 {
            list.rect(
                side + pad,
                barra_y,
                barra_w * linha.fracao,
                3.0,
                cor,
                1.0,
            );
        }

        y += row_h + row_gap;
    }

    // O rodapé: o que os botões fazem NESTA linha, e não em geral.
    let rodape = if ui.download_confirm != 0 {
        "X DE NOVO PARA CANCELAR"
    } else {
        "A  PAUSAR / RETOMAR      X  CANCELAR      LB/RB  PASTA      B  VOLTAR"
    };
    list.text(
        chip_font,
        side,
        (height - m::PAGE_BOTTOM - chip_font.line_height).max(y + 8.0),
        rodape,
        if ui.download_confirm != 0 {
            theme.yellow
        } else {
            alpha(theme.foreground, 0.45)
        },
    );

    if !ui.download_pasta.is_empty() {
        let texto = format!("PASTA: {}", ui.download_pasta);
        list.text(
            chip_font,
            side + panel_w - chip_font.measure(&texto),
            (height - m::PAGE_BOTTOM - chip_font.line_height).max(y + 8.0),
            &texto,
            alpha(theme.foreground, 0.45),
        );
    }
}

/// A entrada da conta, feita só com o controle.
#[allow(clippy::too_many_arguments)]
fn entrada_debrid(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    x: f32,
    y: f32,
    largura: f32,
) {
    /* O CÓDIGO É A COISA GRANDE DA TELA, e não o título.
     *
     * Quem está aqui está com o telefone na mão a dois metros da televisão e
     * precisa LER SEIS CARACTERES. Dar a fonte maior ao cabeçalho — que é a
     * escolha óbvia e a errada — deixa o único dado acionável da tela pequeno.
     * MEDIDO NA CAPTURA: com a ordem invertida, o código sai com menos de um
     * terço da altura do cabeçalho. */
    let titulo = atlas.font(fonts.brand);
    let corpo = atlas.font(fonts.sub);
    let codigo = atlas.font(fonts.detail_title);
    let chip_font = atlas.font(fonts.chip);

    list.text(titulo, x, y, "REAL-DEBRID", theme.foreground);
    let mut linha_y = y + titulo.line_height + 16.0;
    list.text(
        corpo,
        x,
        linha_y,
        "Abra  real-debrid.com/device  no telefone e digite:",
        theme.muted_text,
    );
    linha_y += corpo.line_height + 22.0;

    /* O CÓDIGO GRANDE OU O CONVITE, NO MESMO LUGAR E COM A MESMA ALTURA. Se o
     * código aparecesse abaixo do convite, apertar `A` empurraria os três
     * botões para baixo — e a pessoa que já estava com o dedo no `X` acertaria
     * outra coisa. */
    let texto = if ui.device_code.is_empty() {
        "- - - - - -"
    } else {
        &ui.device_code
    };
    list.text(
        codigo,
        x,
        linha_y,
        texto,
        if ui.device_code.is_empty() {
            alpha(theme.foreground, 0.28)
        } else {
            theme.accent
        },
    );
    linha_y += codigo.line_height + 26.0;

    list.text(
        chip_font,
        x,
        linha_y,
        "A  ENTRAR COM CODIGO      X  COLAR O TOKEN      Y  DIGITAR O TOKEN",
        alpha(theme.foreground, 0.55),
    );
    let _ = largura;
}

/// A tela onde as fontes de catálogo se administram.
/* ------------------------------------------------------------------ */
/* Configurações: seções à esquerda, conteúdo à direita               */
/* ------------------------------------------------------------------ */

/// As seções das configurações, na ordem em que aparecem.
///
/// POR QUE SEÇÕES E NÃO UM PAINEL SÓ: o painel único cresceu até virar uma
/// parede de botões onde nada tinha nome — fontes, som e a lista se
/// acotovelavam na mesma fileira, e a conta do Real-Debrid não cabia em lugar
/// nenhum. É a mesma forma do Hydra, e a razão é a mesma: cada assunto ganha
/// título, uma frase que explica o que ele é, e as ações dele por perto.
///
/// NUMA TELEVISÃO ISSO IMPORTA MAIS QUE NUM MONITOR. A dois metros a pessoa não
/// varre a tela procurando: ela lê o título da esquerda, entra, e o que está à
/// direita é só daquele assunto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Fontes,
    Debrid,
    Downloads,
    Som,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 4] = [
        SettingsSection::Fontes,
        SettingsSection::Debrid,
        SettingsSection::Downloads,
        SettingsSection::Som,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SettingsSection::Fontes => "FONTES",
            SettingsSection::Debrid => "REAL-DEBRID",
            SettingsSection::Downloads => "DOWNLOADS",
            SettingsSection::Som => "SOM",
        }
    }

    /// A frase que diz o que a seção é. Um título sozinho obriga a pessoa a
    /// entrar para descobrir; a frase responde antes.
    pub fn blurb(self) -> &'static str {
        match self {
            SettingsSection::Fontes => "Listas de titulos publicadas em JSON",
            SettingsSection::Debrid => "A conta que baixa por link direto",
            SettingsSection::Downloads => "Onde os arquivos sao gravados",
            SettingsSection::Som => "O clique da navegacao",
        }
    }

    /// Quantas ações a seção tem. É o que a navegação percorre.
    ///
    /// UMA CONTA SÓ PARA DESENHAR E PARA ANDAR — o mesmo defeito que a ficha do
    /// jogo teve, onde a navegação percorria quatro posições sobre três botões
    /// desenhados e o foco sumia numa posição que não existe.
    pub fn actions(self) -> usize {
        match self {
            SettingsSection::Fontes => 2,
            SettingsSection::Debrid => 2,
            SettingsSection::Downloads => 1,
            SettingsSection::Som => 1,
        }
    }
}

fn settings(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    width: f32,
    height: f32,
) {
    let s = |value: f32| value * (width / 1600.0);
    let side = m::page_side(width);
    let top = m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + m::BUTTON_H_COMPACT
        + m::SECTION_GAP
        + m::BUTTON_H_COMPACT
        + m::SECTION_GAP;

    /* NÃO SE PINTA FUNDO AQUI, e a razão é que já foi pintado.
     *
     * Esta função tinha um retângulo de tela cheia herdado de quando ela era
     * uma janela sobreposta e precisava apagar as capas atrás. Como aba, ela é
     * desenhada DEPOIS do cabeçalho — e o retângulo apagava o cabeçalho junto.
     * O sintoma era uma tela de configurações sem barra nenhuma em cima, sem
     * nome do programa e sem indicação de como voltar. */
    let title_font = atlas.font(fonts.brand);
    let head_font = atlas.font(fonts.tiny);
    let body_font = atlas.font(fonts.sub);
    let micro_font = atlas.font(fonts.micro);
    let value_font = atlas.font(fonts.detail_value);

    list.text(
        title_font,
        side,
        top,
        "CONFIGURACOES",
        theme.bright_foreground,
    );
    let y = top + title_font.line_height + s(24.0);

    /* A COLUNA DAS SEÇÕES ocupa pouco mais de um quarto, com teto: numa tela
     * ultralarga uma fração fixa viraria uma coluna vazia de setecentos pixels
     * ao lado de um texto de trezentos. */
    let nav_w = (width * 0.28).min(s(420.0));
    let content_x = side + nav_w + s(32.0);
    let content_w = width - content_x - side;

    let row_h = s(64.0);
    for (index, section) in SettingsSection::ALL.iter().enumerate() {
        let ry = y + index as f32 * (row_h + s(8.0));
        let selected = ui.settings_section == index;

        /* O FOCO E A SELEÇÃO SÃO A MESMA COISA AQUI, de propósito: a coluna não
         * tem "escolher" separado de "olhar". Entrar numa seção já mostra o
         * conteúdo dela, então uma marca só basta e duas confundiriam. */
        list.bordered(
            side,
            ry,
            nav_w,
            row_h,
            alpha(
                if selected { theme.accent } else { theme.foreground },
                if selected { 0.16 } else { 0.04 },
            ),
            alpha(theme.accent, if selected { 0.85 } else { 0.0 }),
            if selected { 2.0 } else { 0.0 },
            theme.corner_radius,
        );
        list.text(
            body_font,
            side + s(16.0),
            ry + s(12.0),
            section.title(),
            if selected {
                theme.bright_foreground
            } else {
                theme.foreground
            },
        );
        list.text(
            micro_font,
            side + s(16.0),
            ry + s(12.0) + body_font.line_height + s(2.0),
            section.blurb(),
            alpha(theme.foreground, 0.45),
        );
    }

    let section = SettingsSection::ALL[ui.settings_section.min(SettingsSection::ALL.len() - 1)];
    let mut cy = y;

    list.text(head_font, content_x, cy, section.title(), theme.accent);
    cy += head_font.line_height + s(14.0);

    match section {
        SettingsSection::Fontes => {
            list.text(
                body_font,
                content_x,
                cy,
                "Listas de titulos no mesmo formato do Hydra.",
                theme.muted_text,
            );
            cy += body_font.line_height + s(16.0);

            if ui.sources.is_empty() {
                list.bordered(
                    content_x,
                    cy,
                    content_w,
                    s(56.0),
                    alpha(theme.foreground, 0.04),
                    TRANSPARENT,
                    0.0,
                    theme.corner_radius,
                );
                list.text_centered_y(
                    body_font,
                    content_x + s(16.0),
                    cy,
                    s(56.0),
                    "Nenhuma fonte cadastrada ainda.",
                    theme.muted_text,
                );
                cy += s(64.0);
            } else {
                for row in ui.sources.iter().take(5) {
                    list.bordered(
                        content_x,
                        cy,
                        content_w,
                        s(54.0),
                        alpha(theme.foreground, 0.05),
                        TRANSPARENT,
                        0.0,
                        theme.corner_radius,
                    );
                    let nome = if row.name.is_empty() {
                        &row.url
                    } else {
                        &row.name
                    };
                    list.text(
                        body_font,
                        content_x + s(14.0),
                        cy + s(8.0),
                        &body_font.elide(nome, content_w - s(28.0)),
                        theme.bright_foreground,
                    );
                    list.text(
                        micro_font,
                        content_x + s(14.0),
                        cy + s(8.0) + body_font.line_height,
                        &format!("{} titulos", row.titles),
                        alpha(theme.foreground, 0.45),
                    );
                    cy += s(62.0);
                }
            }

            settings_actions(
                list,
                theme,
                atlas,
                fonts,
                content_x,
                cy + s(8.0),
                &["A  ADICIONAR FONTE", "X  ATUALIZAR TUDO"],
                ui.settings_action,
            );
        }

        SettingsSection::Debrid => {
            list.text(
                body_font,
                content_x,
                cy,
                "Com a conta ligada, o magnetico vira link direto e a Vitrine baixa sozinha.",
                theme.muted_text,
            );
            cy += body_font.line_height + s(18.0);

            /* O ESTADO DA CONTA EM PRIMEIRO LUGAR e em tamanho grande: é a única
             * pergunta que a pessoa tem ao abrir esta seção, e ela não deve
             * precisar interpretar um botão para responder. */
            let ligada = ui.debrid_ok;
            list.bordered(
                content_x,
                cy,
                content_w,
                s(76.0),
                alpha(
                    if ligada { theme.accent } else { theme.foreground },
                    0.08,
                ),
                alpha(theme.accent, if ligada { 0.5 } else { 0.0 }),
                1.0,
                theme.corner_radius,
            );
            list.text(
                micro_font,
                content_x + s(16.0),
                cy + s(12.0),
                "CONTA",
                alpha(theme.foreground, 0.45),
            );
            let estado = if !ligada {
                "nenhuma chave guardada"
            } else if ui.download_conta.is_empty() {
                "ligada"
            } else {
                &ui.download_conta
            };
            list.text(
                value_font,
                content_x + s(16.0),
                cy + s(12.0) + micro_font.line_height + s(2.0),
                estado,
                if ligada {
                    theme.bright_foreground
                } else {
                    theme.muted_text
                },
            );
            cy += s(90.0);

            /* O CÓDIGO DO ACOPLAMENTO, quando existe. Ele é o caminho SEM
             * teclado: a pessoa digita seis letras no telefone e a conta liga
             * sozinha. Aparecer grande é o ponto — ela vai ler isto de dois
             * metros de distância e digitar noutro aparelho. */
            if !ui.device_code.is_empty() {
                list.text(
                    micro_font,
                    content_x,
                    cy,
                    "ABRA real-debrid.com/device NO CELULAR E DIGITE",
                    alpha(theme.foreground, 0.55),
                );
                cy += micro_font.line_height + s(6.0);
                list.text(title_font, content_x, cy, &ui.device_code, theme.accent);
                cy += title_font.line_height + s(16.0);
            }

            settings_actions(
                list,
                theme,
                atlas,
                fonts,
                content_x,
                cy + s(6.0),
                &["A  LIGAR PELO CELULAR", "X  DIGITAR A CHAVE"],
                ui.settings_action,
            );
        }

        SettingsSection::Downloads => {
            list.text(
                body_font,
                content_x,
                cy,
                "Onde os arquivos baixados sao gravados.",
                theme.muted_text,
            );
            cy += body_font.line_height + s(18.0);

            list.bordered(
                content_x,
                cy,
                content_w,
                s(64.0),
                alpha(theme.foreground, 0.06),
                TRANSPARENT,
                0.0,
                theme.corner_radius,
            );
            list.text(
                micro_font,
                content_x + s(16.0),
                cy + s(10.0),
                "PASTA",
                alpha(theme.foreground, 0.45),
            );
            list.text(
                body_font,
                content_x + s(16.0),
                cy + s(10.0) + micro_font.line_height,
                &body_font.elide(&ui.download_pasta, content_w - s(32.0)),
                theme.bright_foreground,
            );
            cy += s(78.0);

            if !ui.download_livre.is_empty() {
                list.text(
                    micro_font,
                    content_x,
                    cy,
                    &format!("livre: {}", ui.download_livre),
                    alpha(theme.foreground, 0.5),
                );
                cy += micro_font.line_height + s(10.0);
            }

            settings_actions(
                list,
                theme,
                atlas,
                fonts,
                content_x,
                cy + s(6.0),
                &["A  TROCAR A PASTA"],
                ui.settings_action,
            );
        }

        SettingsSection::Som => {
            list.text(
                body_font,
                content_x,
                cy,
                "O clique curto que confirma que o aparelho ouviu o controle.",
                theme.muted_text,
            );
            cy += body_font.line_height + s(18.0);

            settings_actions(
                list,
                theme,
                atlas,
                fonts,
                content_x,
                cy,
                &[if ui.sound_on {
                    "A  SOM: LIGADO"
                } else {
                    "A  SOM: DESLIGADO"
                }],
                ui.settings_action,
            );
        }
    }

    /* A LEGENDA DOS BOTÕES no pé, e ela não é enfeite: numa tela onde o
     * direcional muda de seção e o `A` age dentro dela, quem não vê isso escrito
     * fica apertando para descobrir. */
    let legenda = "cima/baixo troca de secao  ·  esquerda/direita escolhe a acao  ·  B volta";
    list.text(
        micro_font,
        side,
        height - m::PAGE_BOTTOM - micro_font.line_height * 2.0 - s(6.0),
        legenda,
        alpha(theme.foreground, 0.4),
    );

    // A faixa de estado fica no pé, fora das seções: ela fala do programa, não
    // do assunto que está aberto.
    if !ui.catalogue_status.is_empty() {
        list.text(
            micro_font,
            side,
            height - m::PAGE_BOTTOM - micro_font.line_height,
            &micro_font.elide(&ui.catalogue_status, width - side * 2.0),
            if ui.catalogue_working {
                theme.accent
            } else {
                theme.muted_text
            },
        );
    }
}

/// Desenha a fileira de ações de uma seção, com a que está em foco marcada.
///
/// UMA FUNÇÃO SÓ PARA AS QUATRO SEÇÕES: elas têm de uma a duas ações cada, e
/// desenhar cada fileira à mão faria quatro lugares para o mesmo defeito de
/// espaçamento aparecer.
#[allow(clippy::too_many_arguments)]
fn settings_actions(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    x: f32,
    y: f32,
    labels: &[&str],
    focused: usize,
) {
    let center = y + m::BUTTON_H_COMPACT * 0.5;
    let mut at = x;
    for (index, label) in labels.iter().enumerate() {
        at += chip(
            list,
            theme,
            atlas,
            fonts,
            at,
            center,
            label,
            false,
            index == focused,
            index == 0,
        ) + m::ORGANIZE_GAP;
    }
}

/* ------------------------------------------------------------------ */
/* Cabeçalho                                                          */
/* ------------------------------------------------------------------ */

fn header(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    width: f32,
    side: f32,
) {
    let y = m::PAGE_TOP;
    let row_h = m::SEARCH_H;
    let center = y + row_h * 0.5;

    // Marca: quadrado do ícone, nome e tema, como no `Row { spacing: 11 }`.
    let icon = m::BRAND_ICON;
    let icon_y = center - icon * 0.5;
    list.bordered(
        side,
        icon_y,
        icon,
        icon,
        alpha(theme.accent, 0.18),
        alpha(theme.accent, 0.55),
        1.0,
        theme.corner_radius.max(4.0),
    );
    let mark = atlas.font(fonts.card);
    let mark_w = mark.measure("V");
    list.text(
        mark,
        side + (icon - mark_w) * 0.5,
        icon_y + (icon - mark.line_height) * 0.5,
        "V",
        theme.bright_foreground,
    );

    let brand_x = side + icon + m::BRAND_GAP;
    let brand = atlas.font(fonts.brand);
    let name = atlas.font(fonts.micro);
    // `Column { spacing: 1 }`, centrada em relação ao ícone.
    let block_h = brand.line_height + 1.0 + name.line_height;
    let block_y = center - block_h * 0.5;
    list.tracked_text(
        brand,
        brand_x,
        block_y,
        "VITRINE",
        theme.bright_foreground,
        1.5,
    );
    list.tracked_text(
        name,
        brand_x,
        block_y + brand.line_height + 1.0,
        theme.name,
        theme.muted_text,
        0.7,
    );

    /* O bloco da direita é medido antes de desenhar: ele é ancorado à direita,
     * e a única forma de ancorar sem um passo de layout de verdade é somar as
     * larguras primeiro. */
    let chip_font = atlas.font(fonts.chip);
    let mut mode_w = 0.0;
    for (i, mode) in Mode::ALL.iter().enumerate() {
        if i > 0 {
            mode_w += m::MODE_GAP;
        }
        mode_w += chip_width(chip_font, mode.label(), true);
    }

    /* A LARGURA DO CHIP DE DOWNLOADS É MEDIDA UMA VEZ COM O RÓTULO MAIS LARGO
     * POSSÍVEL, e o texto curto é desenhado centralizado dentro dela. Ver a
     * nota em `chip_min`: o grupo é ancorado à direita e soma as larguras, e
     * um rótulo que engorda quando o segundo download entra na fila empurra a
     * busca e os três filtros para a esquerda no meio de um quadro. */
    let downloads_w = chip_width(chip_font, "DOWNLOADS 99", true);
    let downloads_label = downloads_text(ui);

    // A busca encolhe até 140 antes de o grupo encostar na marca do tema.
    let search_w = (width * 0.26).min(300.0).max(190.0);
    let settings_w = chip_width(chip_font, "SETTINGS", true);
    let account_label = account_text(ui);
    /* O botão da conta também passa por uma largura mínima medida sobre o
     * rótulo mais largo: sem isso, conectar a conta troca "ENTRAR NO XBOX" pela
     * gamertag e o cabeçalho inteiro escorrega — um pop-in que já existia. */
    let account_min = chip_width(chip_font, "ENTRAR NO XBOX", true);
    let account_w = chip_width(chip_font, &account_label, true).max(account_min);

    let group_w = mode_w
        + m::HEADER_GAP
        + search_w
        + m::HEADER_GAP
        + downloads_w
        + m::HEADER_GAP
        + settings_w
        + m::HEADER_GAP
        + account_w;
    /* O PISO EXISTE PORQUE AGORA SÃO SETE ITENS. Sem ele, em tela estreita o
     * grupo passa por cima do nome do tema — e um texto por cima de outro é a
     * única coisa que este desenho não sabe consertar sozinho. */
    let marca_fim = brand_x + brand.measure("VITRINE") + 12.0;
    let mut x = (width - side - group_w).max(marca_fim + m::HEADER_GAP);

    for (i, mode) in Mode::ALL.iter().enumerate() {
        let selected = *mode == ui.mode;
        let focused = ui.focus == Focus::Modes(i) || ui.focus == Focus::Header(i);
        x += chip(
            list, theme, atlas, fonts, x, center, mode.label(), selected, focused, false,
        ) + m::MODE_GAP;
    }
    x -= m::MODE_GAP;
    x += m::HEADER_GAP;

    search_box(list, theme, atlas, fonts, x, center, search_w, ui);
    x += search_w + m::HEADER_GAP;

    /* UMA FALHA ENQUANTO A PESSOA ESTÁ NA BIBLIOTECA TEM QUE APARECER NA
     * BIBLIOTECA, senão "falhou" é um estado que só existe para quem já foi
     * olhar. Cor não muda largura, então nada se move. */
    x += chip_min(
        list,
        theme,
        atlas,
        fonts,
        x,
        center,
        &downloads_label,
        downloads_w,
        ui.downloads_falhas > 0,
        ui.focus == Focus::Header(H_DOWNLOADS),
        false,
    ) + m::HEADER_GAP;

    x += chip(
        list,
        theme,
        atlas,
        fonts,
        x,
        center,
        "SETTINGS",
        false,
        ui.focus == Focus::Header(H_SETTINGS),
        false,
    ) + m::HEADER_GAP;

    // A conta do Xbox ganha destaque de botão primário quando ainda não está
    // conectada: é a única ação do cabeçalho que muda o conteúdo da tela.
    let account_w = chip_min(
        list,
        theme,
        atlas,
        fonts,
        x,
        center,
        &account_label,
        account_min,
        ui.gamertag.is_some(),
        ui.focus == Focus::Header(H_CONTA),
        ui.gamertag.is_none(),
    );

    /* A FOTO DO PERFIL, quando ela já subiu.
     *
     * DENTRO DO BOTÃO E NÃO AO LADO: ela é parte da identidade da conta, e um
     * retrato solto na barra viraria mais um elemento disputando espaço. Fica
     * na ponta esquerda do botão, redonda, do jeito que todo console mostra.
     *
     * Enquanto ela não chegou, nada é desenhado — e nada é o certo: um círculo
     * cinza de espera pisca uma vez e some, e piscar chama mais atenção do que
     * a foto que ele estava substituindo. */
    if ui.avatar >= 0 {
        let size = m::BUTTON_H_COMPACT - 12.0;
        list.icon(
            x + 6.0,
            center - size * 0.5,
            size,
            size,
            ui.avatar as u32,
            size * 0.5,
        );
    }
    let _ = account_w;
}

/// O rótulo do botão da conta.
///
/// COM A CONTA LIGADA ELE MOSTRA A PONTUAÇÃO junto do apelido. É o número que
/// todo painel de console mostra ao lado do nome, e é o que dá sentido a
/// sincronizar conquista: sem ele a pessoa destranca dez e não vê nada mudar.
///
/// A pontuação vem como texto do serviço e é usada como veio — convertê-la para
/// número e formatar de volta só criaria uma chance de errar a separação de
/// milhar de um valor que já chega pronto.
fn account_text(ui: &UiState) -> String {
    match (&ui.gamertag, ui.connecting) {
        (Some(tag), _) if !ui.gamerscore.is_empty() => {
            format!("{}  ·  {}G", tag.to_uppercase(), ui.gamerscore)
        }
        (Some(tag), _) => tag.to_uppercase(),
        (None, true) => "CONECTANDO".to_string(),
        (None, false) => "ENTRAR NO XBOX".to_string(),
    }
}

/// O verbo do botão principal de um jogo que a Vitrine baixou.
///
/// PURA E SEM ALOCAÇÃO: devolve `&'static str`, e é chamada uma vez por quadro
/// da ficha. Ver a nota no chamador para o porquê de existir.
pub fn rotulo_local(alvo: &str) -> &'static str {
    let baixo = alvo.to_ascii_lowercase();
    let nome = baixo.rsplit(['/', '\\']).next().unwrap_or(&baixo);
    if nome.ends_with(".msi") || (nome.ends_with(".exe") && nome.starts_with("setup")) {
        // O instalador roda porque ALGUÉM ESCOLHEU E APERTOU. Nada automático.
        return "INSTALAR";
    }
    if nome.ends_with(".exe") {
        return "\u{25b6} JOGAR";
    }
    "ABRIR A PASTA"
}

/// O rótulo do chip de downloads.
///
/// "DOWNLOADS" parado, "DOWNLOADS 3" com tarefas ativas. A LARGURA NÃO MUDA
/// porque `chip_min` reserva a do rótulo mais largo — então nada se move
/// quando o número aparece.
pub fn downloads_text(ui: &UiState) -> String {
    if ui.downloads_ativos == 0 {
        "DOWNLOADS".to_string()
    } else {
        format!("DOWNLOADS {}", ui.downloads_ativos)
    }
}

fn search_box(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    x: f32,
    center: f32,
    w: f32,
    ui: &UiState,
) {
    let focused = ui.focus == Focus::Search || ui.focus == Focus::Header(3);
    let h = m::SEARCH_H;
    let y = center - h * 0.5;

    list.bordered(
        x,
        y,
        w,
        h,
        alpha(theme.foreground, if focused { 0.075 } else { 0.045 }),
        if focused {
            theme.accent
        } else {
            alpha(theme.foreground, 0.15)
        },
        if focused { 2.0 } else { 1.0 },
        theme.corner_radius.max(5.0),
    );

    let glyph_font = atlas.font(fonts.brand);
    list.text_centered_y(
        glyph_font,
        x + m::SEARCH_ICON_X,
        y,
        h,
        "\u{2315}",
        if focused { theme.accent } else { theme.muted_text },
    );

    let font = atlas.font(fonts.chip);
    let (text, color) = if ui.query.is_empty() {
        ("Search games", alpha(theme.foreground, 0.42))
    } else {
        (ui.query.as_str(), theme.foreground)
    };
    list.text_centered_y(font, x + m::SEARCH_TEXT_X, y, h, text, color);

    // Cursor: só aparece com o campo em foco, e não pisca. Piscar exigiria um
    // relógio no laço de desenho e obrigaria a redesenhar sem nada ter mudado.
    if focused {
        let caret = x + m::SEARCH_TEXT_X + font.measure(&ui.query) + 1.0;
        list.rect(caret, y + 10.0, 1.0, h - 20.0, theme.accent, 0.0);
    }
}

/* ------------------------------------------------------------------ */
/* Botões                                                             */
/* ------------------------------------------------------------------ */

fn chip_width(font: &Font, text: &str, compact: bool) -> f32 {
    let minimum = if compact {
        m::BUTTON_MIN_W_COMPACT
    } else {
        m::BUTTON_MIN_W
    };
    let extra = if compact {
        m::BUTTON_EXTRA_COMPACT
    } else {
        m::BUTTON_EXTRA
    };
    minimum.max(font.measure(text) + extra)
}

/// Um `GlassButton` compacto. Devolve a largura, para o chamador seguir.
#[allow(clippy::too_many_arguments)]
fn chip(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    x: f32,
    center: f32,
    text: &str,
    selected: bool,
    focused: bool,
    primary: bool,
) -> f32 {
    chip_min(
        list, theme, atlas, fonts, x, center, text, 0.0, selected, focused, primary,
    )
}

/// O mesmo botão, com largura MÍNIMA.
///
/// POR QUE ISTO EXISTE: o grupo da direita do cabeçalho é ancorado em
/// `x = largura - lado - largura_do_grupo` e SOMA as larguras antes de
/// desenhar. Um rótulo que engorda quando o segundo download entra na fila
/// empurra a busca e os três filtros para a esquerda, sozinho, no meio de um
/// quadro.
///
/// ISTO CONSERTA UM POP-IN QUE A VITRINE JÁ TINHA: a largura do botão da conta
/// é medida sobre o texto dele, que muda de "ENTRAR NO XBOX" para a gamertag
/// mais a pontuação quando a conta conecta — e o cabeçalho inteiro escorrega.
/// Os dois passam por aqui.
#[allow(clippy::too_many_arguments)]
fn chip_min(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    x: f32,
    center: f32,
    text: &str,
    min_w: f32,
    selected: bool,
    focused: bool,
    primary: bool,
) -> f32 {
    let font = atlas.font(if primary || selected {
        fonts.chip_bold
    } else {
        fonts.chip
    });
    let w = chip_width(font, text, true).max(min_w);
    let h = m::BUTTON_H_COMPACT;
    let y = center - h * 0.5;

    // A cadeia de estados é a do `GlassButton.background`, na mesma ordem.
    let fill = if focused {
        alpha(if primary { theme.accent } else { theme.foreground }, 0.14)
    } else if primary {
        alpha(theme.accent, 0.18)
    } else if selected {
        alpha(theme.foreground, 0.12)
    } else {
        alpha(theme.foreground, 0.045)
    };
    let border = if focused {
        theme.accent
    } else if primary {
        alpha(theme.accent, 0.58)
    } else {
        alpha(theme.foreground, 0.16)
    };

    list.bordered(
        x,
        y,
        w,
        h,
        fill,
        border,
        if focused { 2.0 } else { 1.0 },
        theme.corner_radius.max(4.0),
    );

    let color = if primary {
        theme.bright_foreground
    } else {
        theme.foreground
    };
    let text_x = x + (w - font.measure(text)) * 0.5;
    list.text_centered_y(font, text_x, y, h, text, color);
    w
}

/* ------------------------------------------------------------------ */
/* Faixa de fontes e faixa de organização                             */
/* ------------------------------------------------------------------ */

/// As abas de fonte, e o que cada uma filtra. `None` e "todas".
pub const SOURCES: [(&str, Option<Source>); 3] = [
    ("ALL SOURCES", None),
    ("XBOX", Some(Source::Xbox)),
    ("CATALOGO", Some(Source::Catalogue)),
];

#[allow(clippy::too_many_arguments)]
fn source_row(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    library: &Library,
    visible: &[u32],
    width: f32,
    side: f32,
) {
    let y = m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP;
    let h = m::BUTTON_H_COMPACT;
    let center = y + h * 0.5;

    let mut x = side;
    for (i, (label, _)) in SOURCES.iter().enumerate() {
        let focused = ui.focus == Focus::Sources(i);
        x += chip(
            list,
            theme,
            atlas,
            fonts,
            x,
            center,
            label,
            ui.source_filter == i,
            focused,
            false,
        ) + m::SOURCE_CHIP_GAP;
    }
    x += m::SOURCE_ROW_GAP - m::SOURCE_CHIP_GAP;

    let tiny = atlas.font(fonts.tiny);
    let label = "YOUR LIBRARY";
    list.text_centered_y(tiny, x, y, h, label, theme.foreground);
    x += tiny.measure(label) + 10.0;

    let count = format!("{} GAMES", visible.len());
    list.text_centered_y(tiny, x, y, h, &count, theme.muted_text);

    if ui.connecting {
        x += tiny.measure(&count) + 12.0;
        list.text_centered_y(
            atlas.font(fonts.tiny_bold),
            x,
            y,
            h,
            "SYNCING",
            theme.accent,
        );
    } else if !ui.status.is_empty() {
        x += tiny.measure(&count) + 12.0;
        list.text_centered_y(tiny, x, y, h, &ui.status, theme.muted_text);
    }

    // Canto direito: ordenação, releitura e a legenda dos botões do controle.
    let chip_font = atlas.font(fonts.chip);
    let hint = if library.is_empty() {
        ""
    } else {
        "ENTER  OPEN   \u{b7}   F  FAVORITE   \u{b7}   ESC  BACK"
    };
    let micro = atlas.font(fonts.micro);
    let hint_w = if hint.is_empty() {
        0.0
    } else {
        micro.measure(hint) + m::SOURCE_ROW_GAP
    };

    let sort_w = chip_width(chip_font, "SORT: TITLE", true);
    let rescan_w = chip_width(chip_font, "RESCAN", true);
    let mut right = width - side - hint_w - rescan_w - m::SOURCE_CHIP_GAP - sort_w;

    right += chip(
        list, theme, atlas, fonts, right, center, "SORT: TITLE", false, false, false,
    ) + m::SOURCE_CHIP_GAP;
    right += chip(
        list, theme, atlas, fonts, right, center, "RESCAN", false, false, false,
    ) + m::SOURCE_ROW_GAP;

    if !hint.is_empty() {
        list.text_centered_y(micro, right, y, h, hint, alpha(theme.foreground, 0.42));
    }
}

fn organize_row(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    _width: f32,
    side: f32,
) {
    let y = m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + m::BUTTON_H_COMPACT + m::SECTION_GAP;
    let h = m::BUTTON_H_COMPACT;
    let center = y + h * 0.5;

    let tiny = atlas.font(fonts.tiny);
    list.text_centered_y(tiny, side, y, h, "ORGANIZE", theme.muted_text);
    let mut x = side + tiny.measure("ORGANIZE") + 12.0;

    for label in ["STATUS", "COLLECTION", "TAG"] {
        x += chip(
            list, theme, atlas, fonts, x, center, label, false, false, false,
        ) + m::ORGANIZE_GAP;
    }
}

/* ------------------------------------------------------------------ */
/* Grade de cartões                                                   */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
fn cards(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    visible: &[u32],
    ui: &UiState,
    grid: &Grid,
) {
    // Só as linhas que a janela mostra, mais uma de folga de cada lado para a
    // rolagem não revelar buraco no meio de um quadro.
    let first_row = ((ui.scroll / grid.cell_h).floor() as i32 - 1).max(0) as u32;
    let last_row = (((ui.scroll + grid.height) / grid.cell_h).ceil() as u32 + 1).min(grid.rows);

    for row in first_row..last_row {
        for column in 0..grid.columns {
            let slot = (row * grid.columns + column) as usize;
            if slot >= visible.len() {
                break;
            }
            let game = visible[slot] as usize;

            let cell_x = grid.x + column as f32 * grid.cell_w;
            let cell_y = grid.y + row as f32 * grid.cell_h - ui.scroll;

            card(
                list,
                theme,
                atlas,
                fonts,
                library,
                game,
                cell_x,
                cell_y,
                grid,
                ui.focus == Focus::Grid && slot == ui.selected,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn card(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    game: usize,
    cell_x: f32,
    cell_y: f32,
    grid: &Grid,
    current: bool,
) {
    let x = cell_x + m::CARD_INSET_X;
    let y = cell_y + m::CARD_INSET_Y;
    let w = grid.cell_w - m::CARD_INSET_X * 2.0;
    let cover_h = (w * 1.5).round();
    let radius = theme.corner_radius.max(5.0);

    // 1. Halo do foco: um retângulo maior por trás, como no original.
    if current {
        list.bordered(
            x - 5.0,
            y - 5.0,
            w + 10.0,
            cover_h + 10.0,
            alpha(theme.accent, 0.16),
            theme.accent,
            2.0,
            radius + 4.0,
        );
    }

    // 2. Sombra: a mesma capa deslocada, sem desfoque. O original faz assim, e
    // desfocar custaria um passo de tela inteira por um efeito que ninguém vê.
    list.rect(
        x + 5.0,
        y + 6.0,
        w,
        cover_h,
        alpha(theme.darker_background, 0.34),
        radius,
    );

    // 3. A capa. Arte real quando ela já foi baixada e comprimida; enquanto
    // não, o degradê de duas cores derivadas do título — o mesmo recurso do
    // original, para a grade nunca parecer vazia.
    match library.cover[game] {
        slice if slice >= 0 => list.cover(x, y, w, cover_h, slice as u32, radius),
        _ => {
            let (from, to) = cover_colors(library.title(game));
            list.ramp(x, y, w, cover_h, from, to, radius);
        }
    }
    list.bordered(
        x,
        y,
        w,
        cover_h,
        TRANSPARENT,
        if current {
            theme.accent
        } else {
            alpha(theme.foreground, 0.15)
        },
        if current { 3.0 } else { 1.0 },
        radius,
    );

    // 4. Escurecimento do pé da capa.
    let shade_h = cover_h * m::COVER_SHADE;
    list.shade(
        x,
        y + cover_h - shade_h,
        w,
        shade_h,
        alpha(theme.darker_background, 0.84),
        radius,
    );

    // 5 e 6. Título sobre a capa e barra de progresso, ancorados no pé.
    let progress_bottom = y + cover_h - m::COVER_PAD;
    let bar_w = w - m::COVER_PAD * 2.0;

    /* A MESMA CALHA MOSTRA AS DUAS COISAS, e nunca as duas ao mesmo tempo.
     *
     * A calha já é desenhada INCONDICIONALMENTE, e um título de catálogo tem
     * progresso de conquistas zero — então ela está ali, vazia, esperando. Um
     * download em andamento a preenche com o acento em vez do primeiro plano.
     * NENHUM RETÂNGULO NOVO, NENHUM DESLOCAMENTO: uma segunda barra empurraria
     * o título de TODOS os cartões, inclusive os que não estão baixando. */
    let baixando = library.baixando.get(game).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let (progress, barra_cor) = if baixando <= 100 {
        (baixando as f32 / 100.0, theme.accent)
    } else {
        (library.progress(game), theme.bright_foreground)
    };
    list.rect(
        x + m::COVER_PAD,
        progress_bottom - m::PROGRESS_H,
        bar_w,
        m::PROGRESS_H,
        alpha(theme.bright_foreground, 0.28),
        1.0,
    );
    if progress > 0.0 {
        list.rect(
            x + m::COVER_PAD,
            progress_bottom - m::PROGRESS_H,
            bar_w * progress,
            m::PROGRESS_H,
            barra_cor,
            1.0,
        );
    }

    let cover_font = atlas.font(fonts.cover);
    let title = library.title(game).to_uppercase();
    let lines = cover_font.wrap(&title, bar_w, 2);
    let block_h = lines.len() as f32 * cover_font.line_height;
    let mut line_y = progress_bottom - m::PROGRESS_H - m::COVER_TEXT_GAP - block_h;
    for line in &lines {
        list.text(
            cover_font,
            x + m::COVER_PAD,
            line_y,
            line,
            theme.bright_foreground,
        );
        line_y += cover_font.line_height;
    }

    /* 7. Pílula de estado, no canto superior esquerdo.
     *
     * BAIXANDO GANHA A PÍLULA: dos dois, é o único que está mudando agora. E
     * para um título de catálogo ela hoje NÃO EXISTE — ela ENTRA. Isso passa
     * na regra de zero pop-in pela SEGUNDA cláusula ("entrar sem mexer no
     * lugar das coisas"), porque é sobreposta à capa e não empurra nada. Não é
     * verdade que "o lugar já estava ocupado", e a diferença importa.
     *
     * O RÓTULO É FIXO, SEM PORCENTAGEM: a largura da pílula é medida sobre o
     * texto, então um número dentro dela faria a pílula respirar duas vezes por
     * segundo em todo cartão visível — e transformar `u8` em texto aqui dentro
     * seria `format!` no laço do quadro. O número mora na barra e na fila. */
    let completion = library.completion[game];
    if baixando <= 100 {
        let font = atlas.font(fonts.micro_bold);
        let label = "BAIXANDO";
        let pill_w = font.measure(label) + 18.0;
        list.bordered(
            x + m::BADGE_MARGIN,
            y + m::BADGE_MARGIN,
            pill_w,
            m::STATUS_PILL_H,
            alpha(theme.accent, 0.82),
            alpha(theme.bright_foreground, 0.20),
            1.0,
            m::STATUS_PILL_H * 0.5,
        );
        list.text_centered_y(
            font,
            x + m::BADGE_MARGIN + 9.0,
            y + m::BADGE_MARGIN,
            m::STATUS_PILL_H,
            label,
            theme.bright_foreground,
        );
    } else if completion != Completion::None {
        let font = atlas.font(fonts.micro_bold);
        let label = completion.label();
        let pill_w = font.measure(label) + 18.0;
        let color = match completion {
            Completion::Completed => alpha(theme.green, 0.82),
            Completion::Playing => alpha(theme.accent, 0.82),
            Completion::Backlog => alpha(theme.yellow, 0.78),
            _ => alpha(theme.darker_background, 0.72),
        };
        list.bordered(
            x + m::BADGE_MARGIN,
            y + m::BADGE_MARGIN,
            pill_w,
            m::STATUS_PILL_H,
            color,
            alpha(theme.bright_foreground, 0.20),
            1.0,
            m::STATUS_PILL_H * 0.5,
        );
        list.text_centered_y(
            font,
            x + m::BADGE_MARGIN + 9.0,
            y + m::BADGE_MARGIN,
            m::STATUS_PILL_H,
            label,
            theme.bright_foreground,
        );
    }

    // 8. Coração do favorito, no canto superior direito.
    if library.favorite[game] {
        let badge = m::FAVORITE_BADGE;
        let bx = x + w - m::BADGE_MARGIN - badge;
        let by = y + m::BADGE_MARGIN;
        list.bordered(
            bx,
            by,
            badge,
            badge,
            alpha(theme.darker_background, 0.66),
            alpha(theme.bright_foreground, 0.22),
            1.0,
            badge * 0.5,
        );
        let font = atlas.font(fonts.chip);
        let heart = "\u{2665}";
        list.text_centered_y(
            font,
            bx + (badge - font.measure(heart)) * 0.5,
            by,
            badge,
            heart,
            theme.bright_foreground,
        );
    }

    // 9. Título e subtítulo abaixo da capa.
    let below = y + cover_h + m::CARD_TEXT_TOP;
    let title_font = atlas.font(fonts.card);
    list.text(
        title_font,
        x,
        below,
        &title_font.elide(library.title(game), w),
        theme.foreground,
    );

    let sub_font = atlas.font(fonts.sub);
    let sub_y = below + title_font.line_height + m::CARD_TEXT_GAP;
    let source: Source = library.source[game];
    let hours = format!("{}h", library.hours(game));
    let hours_w = sub_font.measure(&hours);
    let dot_w = sub_font.measure("\u{b7}");
    let room = (w - hours_w - dot_w - m::CARD_SUB_GAP * 2.0).max(0.0);

    let mut sub_x = x;
    sub_x += list.text(
        sub_font,
        sub_x,
        sub_y,
        &sub_font.elide(source.label(), room),
        theme.muted_text,
    ) + m::CARD_SUB_GAP;
    sub_x += list.text(
        sub_font,
        sub_x,
        sub_y,
        "\u{b7}",
        alpha(theme.foreground, 0.32),
    ) + m::CARD_SUB_GAP;
    list.text(sub_font, sub_x, sub_y, &hours, theme.muted_text);
}

/// Duas cores estáveis derivadas do título, para a capa provisória.
///
/// Estável importa: a mesma capa tem que ter a mesma cor entre execuções, ou a
/// grade "pisca" de cor a cada abertura. Uma soma de bytes resolve, e o custo é
/// nenhum comparado a guardar isso em disco.
fn cover_colors(title: &str) -> (Color, Color) {
    let mut hash: u32 = 2166136261;
    for byte in title.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let hue = (hash % 360) as f32;
    (hsl(hue, 0.34, 0.30), hsl((hue + 42.0) % 360.0, 0.30, 0.18))
}

fn hsl(h: f32, s: f32, l: f32) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c * 0.5;
    [r + m, g + m, b + m, 1.0]
}

fn scrollbar(
    list: &mut QuadList,
    theme: &Theme,
    grid: &Grid,
    scroll: f32,
    width: f32,
    side: f32,
) {
    let content = grid.content_height();
    if content <= grid.height + 1.0 {
        return;
    }

    let track_x = width - side - m::SCROLL_TRACK_W;
    list.rect(
        track_x,
        grid.y,
        m::SCROLL_TRACK_W,
        grid.height,
        alpha(theme.foreground, 0.06),
        m::SCROLL_TRACK_W * 0.5,
    );

    let thumb_h = (grid.height * grid.height / content).max(m::SCROLL_THUMB_MIN_H);
    let travel = grid.height - thumb_h;
    let progress = if grid.max_scroll() > 0.0 {
        scroll / grid.max_scroll()
    } else {
        0.0
    };

    list.rect(
        track_x + (m::SCROLL_TRACK_W - m::SCROLL_THUMB_W) * 0.5,
        grid.y + travel * progress.clamp(0.0, 1.0),
        m::SCROLL_THUMB_W,
        thumb_h,
        alpha(theme.foreground, 0.38),
        m::SCROLL_THUMB_W * 0.5,
    );
}

fn empty_state(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    grid: &Grid,
) {
    let cx = grid.x + grid.width * 0.5;
    let mark = atlas.font(fonts.empty_mark);
    let title = atlas.font(fonts.empty_title);
    let body = atlas.font(fonts.empty_body);

    let block = mark.line_height + 12.0 + title.line_height + 12.0 + body.line_height;
    let mut y = grid.y + (grid.height - block) * 0.5;

    let glyph = "\u{25c7}";
    list.text(mark, cx - mark.measure(glyph) * 0.5, y, glyph, theme.accent);
    y += mark.line_height + 12.0;

    let heading = "No games found";
    list.text(
        title,
        cx - title.measure(heading) * 0.5,
        y,
        heading,
        theme.foreground,
    );
    y += title.line_height + 12.0;

    let message = "Try a different search or connect your Xbox account.";
    list.text(
        body,
        cx - body.measure(message) * 0.5,
        y,
        message,
        theme.muted_text,
    );
}

/* ------------------------------------------------------------------ */
/* Teclado na tela                                                    */
/* ------------------------------------------------------------------ */

/// As teclas, em grade.
///
/// POR QUE UMA GRADE E NÃO UMA RODA: a roda de caracteres — a que a Steam usa
/// no Big Picture — digita mais rápido depois de decorada, e é exatamente esse
/// "depois de decorada" que a desqualifica aqui. Este menu vai ser aberto por
/// quem chegou agora, com um controle na mão, e uma grade de letras é a única
/// disposição que todo mundo já viu. Velocidade que exige aprendizado não é
/// velocidade para quem digita três palavras por semana.
///
/// A ÚLTIMA LINHA TEM O QUE UM ENDEREÇO PRECISA — ponto, barra, dois-pontos e
/// hífen — porque cadastrar fonte é digitar URL, e uma URL sem barra não é
/// nada. Sem isso o teclado seria bonito e inútil para metade do trabalho.
pub const KEYS: [&str; 4] = [
    "1234567890",
    "qwertyuiop",
    "asdfghjkl-",
    "zxcvbnm./:",
];

/// O que a pessoa está digitando agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typing {
    /// A busca da biblioteca.
    Search,
    /// O endereço de uma fonte nova, nas configurações.
    SourceUrl,
    /// A pasta onde os downloads sao gravados.
    DownloadFolder,
    /// O token privado do Real-Debrid.
    ///
    /// A RÉGUA DIZ QUE UMA TELA ACIMA DE ~30 APERTOS É UMA TELA QUE NINGUÉM
    /// TERMINA, e um token tem 52 caracteres — por isso digitar é a TERCEIRA
    /// opção da tela de entrada, atrás do código no telefone e de colar. Mas
    /// ela EXISTE, porque a convenção desta casa é que nada exija teclado nem
    /// mouse: recusar o teclado que a Vitrine já construiu e mandar largar um
    /// arquivo na pasta seria exigir o Explorer, que é o que a regra proíbe.
    DebridToken,
}

/// O estado do teclado enquanto ele está aberto.
#[derive(Clone, Debug)]
pub struct Keyboard {
    pub row: usize,
    pub col: usize,
    /// Maiúsculas ligadas.
    pub shift: bool,
    pub target: Typing,
}

impl Keyboard {
    pub fn new(target: Typing) -> Self {
        Self {
            row: 1,
            col: 0,
            shift: false,
            target,
        }
    }

    /// A tecla sob o foco, já com maiúscula aplicada.
    pub fn key(&self) -> char {
        let row = KEYS[self.row.min(KEYS.len() - 1)];
        let ch = row.chars().nth(self.col).unwrap_or(' ');
        if self.shift {
            ch.to_ascii_uppercase()
        } else {
            ch
        }
    }

    /// Move o foco, sem sair da grade.
    ///
    /// NÃO CIRCULA, de propósito, e é o contrário da regra das abas: numa grade
    /// de letras a pessoa mira a tecla olhando, e passar do `p` para o `1` da
    /// linha de cima quando ela só queria parar na borda é erro de digitação
    /// garantido. Nas abas circular ajuda porque são três; aqui são quarenta.
    pub fn step(&mut self, direction: crate::input::Direction) {
        use crate::input::Direction;
        let cols = KEYS[0].chars().count();
        match direction {
            Direction::Left => self.col = self.col.saturating_sub(1),
            Direction::Right => self.col = (self.col + 1).min(cols - 1),
            Direction::Up => self.row = self.row.saturating_sub(1),
            Direction::Down => self.row = (self.row + 1).min(KEYS.len() - 1),
        }
    }
}

/// Desenha o teclado sobre a tela, com a tecla em foco destacada.
pub fn keyboard(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    theme: &Theme,
    board: &Keyboard,
    text: &str,
    width: f32,
    height: f32,
) {
    let s = |value: f32| value * (width / 1600.0);

    /* O FUNDO ESCURECE A TELA INTEIRA. Sem isso a grade continua legível atrás
     * e disputa a atenção com o que a pessoa está digitando — e o teclado passa
     * a parecer um pedaço da tela em vez de a coisa que está na frente. */
    list.rect(0.0, 0.0, width, height, alpha(theme.background, 0.88), 0.0);

    let key_w = s(76.0);
    let key_h = s(64.0);
    let gap = s(8.0);
    let cols = KEYS[0].chars().count() as f32;
    let board_w = cols * key_w + (cols - 1.0) * gap;
    let board_h = KEYS.len() as f32 * key_h + (KEYS.len() as f32 - 1.0) * gap;

    let left = (width - board_w) * 0.5;
    let top = (height - board_h) * 0.5 + s(40.0);

    // O que já foi digitado, acima do teclado e no tamanho de título: é o que a
    // pessoa está conferindo, não o teclado.
    let field_h = s(72.0);
    let field_y = top - field_h - s(40.0);
    list.bordered(
        left,
        field_y,
        board_w,
        field_h,
        alpha(theme.foreground, 0.06),
        alpha(theme.accent, 0.45),
        1.0,
        theme.corner_radius,
    );

    let title = atlas.font(fonts.detail_value);
    let shown = if text.is_empty() {
        match board.target {
            Typing::Search => "buscar...",
            Typing::SourceUrl => "https://...",
            Typing::DebridToken => "o token do Real-Debrid...",
            Typing::DownloadFolder => "a pasta dos downloads...",
        }
    } else {
        text
    };
    list.text_centered_y(
        title,
        left + s(20.0),
        field_y,
        field_h,
        shown,
        if text.is_empty() {
            alpha(theme.foreground, 0.35)
        } else {
            theme.bright_foreground
        },
    );

    let face = atlas.font(fonts.detail_value);
    for (row_index, row) in KEYS.iter().enumerate() {
        for (col_index, ch) in row.chars().enumerate() {
            let x = left + col_index as f32 * (key_w + gap);
            let y = top + row_index as f32 * (key_h + gap);
            let focused = row_index == board.row && col_index == board.col;

            list.bordered(
                x,
                y,
                key_w,
                key_h,
                alpha(
                    if focused { theme.accent } else { theme.foreground },
                    if focused { 0.22 } else { 0.05 },
                ),
                alpha(theme.accent, if focused { 0.9 } else { 0.0 }),
                if focused { 2.0 } else { 0.0 },
                s(6.0),
            );

            let mut label = [0u8; 4];
            let shown = if board.shift {
                ch.to_ascii_uppercase()
            } else {
                ch
            };
            let label = shown.encode_utf8(&mut label);
            list.text_centered_y(
                face,
                x + (key_w - face.measure(label)) * 0.5,
                y,
                key_h,
                label,
                if focused {
                    theme.bright_foreground
                } else {
                    theme.foreground
                },
            );
        }
    }

    /* A LEGENDA DOS BOTÕES, e ela não é enfeite: um teclado de controle sem
     * dizer qual botão apaga é um teclado onde a pessoa fica presa no primeiro
     * erro de digitação. */
    let hint = atlas.font(fonts.micro);
    let legend = "A digita  ·  X apaga  ·  Y maiuscula  ·  LB espaco  ·  MENU confirma  ·  B cancela";
    list.text(
        hint,
        (width - hint.measure(legend)) * 0.5,
        top + board_h + s(28.0),
        legend,
        alpha(theme.foreground, 0.55),
    );
}

/// O texto que o teclado da tela está editando agora.
///
/// UMA FUNÇÃO E NÃO TRÊS `match` IGUAIS: o teclado é desenhado por cima de três
/// telas — biblioteca, configurações e downloads — e cada uma repetia a mesma
/// escolha. Acrescentar um campo novo exigia lembrar dos três, e esquecer um
/// dava erro de compilação numa tela só. Agora o campo novo entra num lugar.
pub fn typing_text(ui: &UiState, target: Typing) -> &str {
    match target {
        Typing::Search => &ui.query,
        Typing::SourceUrl => &ui.source_draft,
        Typing::DebridToken => &ui.token_draft,
        Typing::DownloadFolder => &ui.folder_draft,
    }
}
