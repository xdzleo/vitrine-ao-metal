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
use crate::controller_glyphs::{self, Button, Family, Preference};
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
    /// raio, espessura da borda, modo + flag de recorte, fatia da textura.
    pub params: [f32; 4],
    /// Recorte no atlas de glifos. Só o modo texto usa.
    pub uv: [f32; 4],
}

pub mod mode {
    /// Flag decodificada no vertex shader; mantém a instância com 80 bytes.
    pub const CLIP_GRID: f32 = 16.0;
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
    /// Vidro: corpo translúcido `fill`, aro e reflexo na cor de `border`.
    pub const GLASS: f32 = 11.0;
    /// Luz difusa elíptica, sem borda: fundo ambiente e halo de foco.
    pub const GLOW: f32 = 12.0;
    /// A arte horizontal do jogo (hero da Steam), recortada por `uv`.
    pub const HERO: f32 = 13.0;
}

/// A largura e a altura da arte horizontal do jogo na memória de vídeo: a
/// proporção do `library_hero` da Steam (3840×1240), múltiplas de 4 para o BC7.
pub const HERO_W: u32 = 1536;
pub const HERO_H: u32 = 496;

/// A lista em construção. Escreve direto na memória do quadro; quando enche,
/// para de aceitar em vez de crescer — crescer significaria alocar no meio do
/// quadro, que é o que a arena existe para evitar.
pub struct QuadList<'a> {
    slots: &'a mut [Quad],
    len: usize,
    dropped: usize,
    clip_grid: bool,
    /// A faixa vertical do recorte, em pixels: `[topo, base]`. A grade da
    /// biblioteca, a lista rolável do console — uma faixa por quadro, decidida
    /// por quem desenha, aplicada pelo vertex shader sem custo extra.
    clip_band: [f32; 2],
}

impl<'a> QuadList<'a> {
    pub fn controller_icon(&mut self, ui: &UiState, button: Button, x: f32, y: f32, size: f32, color: Color) {
        self.push(Quad { rect:[x,y,size,size], fill:color, params:[0.0,0.0,9.0,0.0],
            uv:button.uv(ui.controller_icons.resolve(ui.controller)), ..Default::default() });
    }
    pub fn prompt(&mut self, font: &Font, ui: &UiState, x: f32, y: f32, text: &str, color: Color) -> f32 {
        let mut pen=x;
        for (plain,button) in controller_glyphs::pieces(text) {
            if let Some(button)=button {
                if ui.controller_art {
                    let size=font.line_height*1.2;
                    self.controller_icon(ui,button,pen,y+(font.line_height-size)*0.5,size,color);
                    pen+=size;
                } else { pen+=self.text(font,pen,y,button.fallback(ui.controller_icons.resolve(ui.controller)),color); }
            } else { pen+=self.text(font,pen,y,plain,color); }
        }
        pen-x
    }
    pub fn text_scaled(&mut self, font: &Font, x: f32, y: f32, text: &str, color: Color, scale: f32) {
        let mut pen = x;
        for ch in text.chars() {
            let g = font.glyph(ch);
            if ch != ' ' { self.push(Quad { rect: [pen+g.left*scale,y+g.top*scale,g.w*scale,g.h*scale],
                fill: color, params: [0.0,0.0,mode::GLYPH,0.0], uv:[g.u0,g.v0,g.u1,g.v1], ..Default::default() }); }
            pen += g.advance*scale;
        }
    }
    pub fn console_image(&mut self, x: f32, y: f32, w: f32, h: f32, symbol: Option<u32>, opacity: f32) {
        let uv = if let Some(index) = symbol {
            let col = (index % 4) as f32;
            let row = (index / 4) as f32;
            [col / 4.0, row / 2.0, (col + 1.0) / 4.0, (row + 1.0) / 2.0]
        } else { [0.0, 0.0, 1.0, 1.0] };
        self.push(Quad { rect: [x,y,w,h], fill: [1.0,1.0,1.0,opacity],
            params: [if symbol.is_some() { 20.0 } else { 0.0 },0.0,if symbol.is_some() {7.0} else {6.0},0.0],
            uv, ..Default::default() });
    }
    pub fn new(slots: &'a mut [Quad]) -> Self {
        Self {
            slots,
            len: 0,
            dropped: 0,
            clip_grid: false,
            clip_band: [-1.0e9, 1.0e9],
        }
    }

    pub fn clip_band(&self) -> [f32; 2] {
        self.clip_band
    }

    pub fn set_clip_band(&mut self, top: f32, bottom: f32) {
        self.clip_band = [top, bottom];
    }

    /// Tudo o que `draw` desenhar fica recortado pela faixa do quadro.
    pub fn clipped(&mut self, draw: impl FnOnce(&mut Self)) {
        self.with_grid_clip(draw);
    }

    /// Onde a lista está agora: o começo de um bloco que o movimento vai mexer.
    pub fn mark(&self) -> usize {
        self.len
    }

    /// Desloca e esmaece o bloco desenhado desde `from`. É assim que o
    /// movimento entra sem que nenhuma função de desenho saiba dele: desenha-se
    /// no lugar final, e o bloco inteiro é empurrado depois. A capa ignora a
    /// opacidade (o shader dela não lê `fill`), então só se move.
    pub fn shift_fade(&mut self, from: usize, dx: f32, dy: f32, opacity: f32) {
        if dx == 0.0 && dy == 0.0 && opacity >= 1.0 {
            return;
        }
        for quad in &mut self.slots[from.min(self.len)..self.len] {
            quad.rect[0] += dx;
            quad.rect[1] += dy;
            quad.fill[3] *= opacity;
            quad.border[3] *= opacity;
        }
    }

    /// Escala o bloco em torno de `(cx, cy)`. AS LETRAS SÓ ANDAM, NÃO CRESCEM:
    /// um glifo ampliado do atlas ficaria borrado no repouso, e o cartão em
    /// foco passa o tempo todo ampliado. Placas, capas e bordas crescem.
    pub fn scale_from(&mut self, from: usize, cx: f32, cy: f32, k: f32) {
        if k == 1.0 {
            return;
        }
        for quad in &mut self.slots[from.min(self.len)..self.len] {
            let [x, y, w, h] = quad.rect;
            if quad.params[2] % mode::CLIP_GRID == mode::GLYPH {
                quad.rect[0] = cx + (x + w * 0.5 - cx) * k - w * 0.5;
                quad.rect[1] = cy + (y + h * 0.5 - cy) * k - h * 0.5;
            } else {
                quad.rect = [cx + (x - cx) * k, cy + (y - cy) * k, w * k, h * k];
                quad.params[0] *= k;
            }
        }
    }

    pub fn push(&mut self, mut quad: Quad) {
        if self.len == self.slots.len() {
            self.dropped += 1;
            return;
        }
        if self.clip_grid { quad.params[2] += mode::CLIP_GRID; }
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

    /// Recorta toda a composição dos cartões; não afeta cabeçalho nem modais.
    fn with_grid_clip(&mut self, draw: impl FnOnce(&mut Self)) {
        let previous = self.clip_grid;
        self.clip_grid = true;
        draw(self);
        self.clip_grid = previous;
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

    /// Uma lâmina de vidro: corpo `tint`, aro e reflexo `light`.
    pub fn glass(&mut self, x: f32, y: f32, w: f32, h: f32, tint: Color, light: Color, rim: f32, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill: tint,
            border: light,
            params: [radius, rim, mode::GLASS, 0.0],
            uv: [0.0; 4],
        });
    }

    /// A arte horizontal do jogo cobrindo o retângulo sem deformar: o lado que
    /// sobra é cortado (como `object-fit: cover`), ancorado em `focus_x`
    /// (0 esquerda, 1 direita) e no topo.
    pub fn hero(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32, focus_x: f32, radius: f32) {
        let art = HERO_W as f32 / HERO_H as f32;
        let area = w / h.max(1.0);
        let (mut u0, mut u1, v0, mut v1) = (0.0, 1.0, 0.0, 1.0);
        if area > art {
            // Área mais larga que a arte: corta em cima e embaixo (mais embaixo).
            v1 = art / area;
        } else {
            let span = area / art;
            u0 = (1.0 - span) * focus_x.clamp(0.0, 1.0);
            u1 = u0 + span;
        }
        if v1 > 1.0 { v1 = 1.0; }
        if u1 > 1.0 { u1 = 1.0; }
        self.push(Quad {
            rect: [x, y, w, h],
            fill: [1.0, 1.0, 1.0, opacity],
            border: TRANSPARENT,
            params: [radius, 0.0, mode::HERO, 0.0],
            uv: [u0, v0, u1, v1],
        });
    }

    /// Luz difusa centrada em `(cx, cy)`, com raios `rx`, `ry`.
    pub fn glow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
        if color[3] <= 0.0 {
            return;
        }
        self.push(Quad {
            rect: [cx - rx, cy - ry, rx * 2.0, ry * 2.0],
            fill: color,
            border: TRANSPARENT,
            params: [0.0, 0.0, mode::GLOW, 0.0],
            uv: [0.0; 4],
        });
    }

    /// A arte de uma conquista, da fatia indicada.
    pub fn icon(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            // O shader multiplica a cobertura pelo alfa daqui (é o que deixa
            // `shift_fade` esmaecer o ícone). Transparente, ele sumia inteiro:
            // as conquistas da ficha desenhavam só a moldura.
            fill: crate::glass::WHITE,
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
    pub settings_title: usize,
    pub system_icons: usize,
    pub notification: usize,
    pub notification_bold: usize,
    pub spacing_scale: f32,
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
    /// O título grande da ficha, sobre a arte do jogo.
    pub hero_title: usize,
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
    Console,
    SystemPanel,
    UiBridge,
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
    /// O "Baixar" de dentro do menu de download: põe a opção escolhida na
    /// fila, pelo caminho escolhido. Não é botão da ficha, então não entra em
    /// `visible`.
    ConfirmDownload,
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
    /// Hora da última atualização bem-sucedida.
    pub updated: String,
    /// O que deu errado da última vez.
    pub problem: String,
    /// Espera a verificação anti-robô no navegador.
    pub protected: bool,
}

pub struct UiState {
    pub console: crate::console_model::State,
    pub console_previous: Screen,
    pub home_games: [u32;6],
    pub home_count: usize,
    pub home_installed: usize,
    pub home_running:u32,
    pub console_clock: String,
    pub audio: crate::system_audio::Snapshot,
    pub capture: crate::game_capture::Snapshot,
    pub metrics: crate::game_session::Metrics,
    pub bridge: crate::ui_bridge::View,
    pub bridge_auto: bool,
    pub system: crate::system_panel::State,
    pub play_history: std::collections::BTreeMap<String,crate::session_store::Played>,
    pub running_target: String,
    pub running_name: String,
    pub controller: Family,
    pub controller_icons: Preference,
    pub controller_art: bool,
    pub screen: Screen,
    pub mode: Mode,
    pub query: String,
    pub source_filter: usize,
    pub selected: usize,
    pub scroll: f32,
    pub achievement_row: usize,
    pub console_art: bool,
    pub focus: Focus,
    /// Gamertag da conta conectada, quando há uma.
    pub gamertag: Option<String>,
    pub xbox_xuid: String,
    pub xbox_session: crate::xbox_session::Status,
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
    pub settings_focus: crate::settings_screen::Focus,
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
    /// Os canais de movimento. Só o desenho lê; ver `motion.rs`.
    pub motion: crate::motion::Motion,
    /// Quantas fontes esperam a verificação anti-robô no navegador.
    pub sources_protected: usize,
    /// A fonte com remoção armada (primeiro X), ou vazio.
    pub source_remove_armed: String,
    /// As opções de download da ficha aberta (jogo do catálogo), como no Hydra.
    pub detail_options: Vec<CatalogueOption>,
    /// Qual opção está escolhida.
    pub detail_option: usize,
    /// De qual título as opções acima são.
    pub detail_options_key: String,
    /// Nota, lançamento, estúdio e gêneros do jogo aberto (loja Steam).
    pub detail_info: Option<crate::sources::GameInfo>,
    /// O identificador da Steam pedido para a ficha aberta; zero sem casamento.
    pub detail_appid: u32,
    /// A arte horizontal do jogo aberto já está na memória de vídeo.
    pub detail_hero: bool,
    /// A aba de baixo da ficha: 0 visão geral, 1 conquistas.
    pub detail_tab: usize,
    /// O menu de download da ficha está aberto: o "Baixar" de um jogo do
    /// catálogo abre a lista de fontes, como no Hydra, em vez de baixar direto.
    pub download_sheet: bool,
    /// No menu, baixar pelo Real-Debrid (quando há conta e o link serve).
    pub download_via_debrid: bool,
    /// Os monitores ligados, para a seção Tela das Configurações.
    pub monitors: Vec<crate::monitors::Monitor>,
    /// A tela do console escolhida (caminho do monitor); vazia, a principal.
    pub monitor_id: String,
    /// Jogos sempre na tela do console.
    pub games_follow: bool,
}

/// Uma opção de download na ficha de um jogo do catálogo.
#[derive(Clone, Debug, Default)]
pub struct CatalogueOption {
    pub source: String,
    pub title: String,
    pub size: String,
    pub date: String,
    pub uri: String,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            console: Default::default(), console_previous: Screen::Library,
            home_games:[u32::MAX;6],home_count:0,home_installed:0,home_running:u32::MAX,
            console_clock:String::new(),audio:Default::default(),capture:Default::default(),metrics:Default::default(),
            bridge: Default::default(),
            bridge_auto: true,
            system: Default::default(),
            play_history: Default::default(),
            running_target: String::new(),
            running_name: String::new(),
            controller: Family::Xbox,
            controller_icons: Preference::Auto,
            controller_art: false,
            screen: Screen::Library,
            mode: Mode::All,
            query: String::new(),
            source_filter: 0,
            selected: 0,
            scroll: 0.0,
            achievement_row: 0,
            console_art: false,
            focus: Focus::Grid,
            gamertag: None,
            xbox_xuid: String::new(),
            xbox_session: Default::default(),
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
            settings_focus: Default::default(),
            folder_draft: String::new(),
            downloads_ativos: 0,
            downloads_falhas: 0,
            debrid_ok: false,
            device_code: String::new(),
            token_draft: String::new(),
            motion: Default::default(),
            sources_protected: 0,
            source_remove_armed: String::new(),
            detail_options: Vec::new(),
            detail_option: 0,
            detail_options_key: String::new(),
            detail_info: None,
            detail_appid: 0,
            detail_hero: false,
            detail_tab: 0,
            download_sheet: false,
            download_via_debrid: false,
            monitors: Vec::new(),
            monitor_id: String::new(),
            games_follow: true,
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
    let scale = m::spacing_scale(width);
    let top = (m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + m::BUTTON_H_COMPACT + m::SECTION_GAP
        + m::BUTTON_H_COMPACT
        + m::SECTION_GAP) * scale;

    let x = side;
    let y = top;
    // A grade vive dentro da coluna da página e reserva 20px de calha à direita
    // para a barra de rolagem — `GridView.anchors.rightMargin` no original.
    let full_w = width - side * 2.0;
    let grid_w = full_w - m::GRID_RIGHT;
    let grid_h = (height - m::PAGE_BOTTOM * scale - y).max(0.0);

    let columns = ((grid_w / m::GRID_COLUMN_TARGET).floor() as u32)
        .clamp(m::GRID_MIN_COLUMNS, m::GRID_MAX_COLUMNS);
    let cell_w = grid_w / columns as f32;
    let cell_h = (cell_w * 1.5).round() + m::CELL_EXTRA_H * scale;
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
///
/// Três camadas, nesta ordem: a tela no estado final, o movimento de entrada
/// aplicado por cima do bloco já desenhado, e o teclado — sempre o último,
/// porque é o que está na frente de tudo enquanto existe.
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
    let typing = compose(&mut list, theme, atlas, fonts, library, visible, ui, width, height);
    let unit = (width / 1600.0).min(height / 900.0);

    /* A ENTRADA DE UMA TELA: o conteúdo sobe alguns pixels e sai de um véu
     * escuro. Os fundos de tela inteira ficam parados — mexê-los revelaria a
     * cor de limpeza na borda. A tela nova já está no primeiro quadro, quase
     * metade revelada; o véu é acabamento, não espera. */
    let p = ui.motion.screen_in.ease(0.0, crate::motion::SCREEN_IN);
    if p < 1.0 {
        let rise = (1.0 - p) * 22.0 * unit;
        for quad in &mut list.slots[..list.len] {
            let full = quad.rect[2] >= width * 0.98 && quad.rect[3] >= height * 0.5;
            if !full {
                quad.rect[1] += rise;
            }
        }
        list.rect(0.0, 0.0, width, height, alpha(crate::glass::INK, 0.62 * (1.0 - p)), 0.0);
    }

    if typing {
        if let Some(board) = ui.keyboard.as_ref() {
            let at = list.mark();
            keyboard(&mut list, atlas, fonts, theme, ui, board, typing_text(ui, board.target), width, height);
            // O teclado sobe do pé e aparece; o véu dele acompanha a opacidade.
            let k = ui.motion.keyboard_in.ease(0.0, crate::motion::KEYBOARD_IN);
            list.shift_fade(at, 0.0, (1.0 - k) * 56.0 * unit, k);
        }
    }
    Some(list)
}

/// A tela, sem teclado. Devolve se esta tela aceita o teclado por cima.
#[allow(clippy::too_many_arguments)]
fn compose(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    visible: &[u32],
    ui: &UiState,
    width: f32,
    height: f32,
) -> bool {
    if ui.screen==Screen::SystemPanel {
        crate::system_panel::draw(list,theme,atlas,fonts,ui,width,height);
        return true;
    }
    if ui.screen==Screen::Console {
        crate::console_layout::draw(list,theme,atlas,fonts,library,ui,width,height);
        return false;
    }

    if ui.screen == Screen::Settings {
        crate::settings_screen::draw(list, atlas, fonts, ui, width, height);
        return true;
    }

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
                list, theme, atlas, fonts, library, game, ui, width, height,
            );
            return false;
        }
    }

    // O mesmo fundo das telas de sistema: tinta escura e a luz da aba aberta.
    crate::glass::backdrop(list, width, height, source_tint(ui.source_filter), ui.source_filter as f32 / (SOURCES.len() - 1) as f32);

    if ui.console_art {
        list.console_image(0.0, 0.0, width, height, None, if ui.screen == Screen::Library { 0.16 } else { 0.30 });
    }

    if ui.screen == Screen::UiBridge {
        bridge_screen(list, theme, atlas, fonts, ui, width, height);
        return true;
    }
    let side = m::page_side(width);
    header(list, theme, atlas, fonts, ui, width, side);
    if ui.screen == Screen::Library {
        source_row(list, theme, atlas, fonts, ui, library, visible, width, side);
    }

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
    /* A FILA DE DOWNLOADS É ABA PELO MESMO MOTIVO DAS CONFIGURAÇÕES. */
    if ui.screen == Screen::Downloads {
        downloads(list, theme, atlas, fonts, ui, width, height);
        return true;
    }

    let grid = grid_of(width, height, visible.len());
    list.set_clip_band(grid.y, grid.y + grid.height);
    if visible.is_empty() {
        empty_state(list, theme, atlas, fonts, &grid, ui);
    } else {
        /* A grade desenha na rolagem ANIMADA; a entrada e o recorte decidem
         * com a real. O alvo já está certo neste quadro, só os pixels chegam. */
        let view = ui.motion.scroll.get(ui.scroll);
        list.with_grid_clip(|list| cards(
            list, theme, atlas, fonts, library, visible, ui, &grid, view,
        ));
        scrollbar(list, theme, &grid, view, width, side);
    }

    library_footer(list, theme, atlas, fonts, ui, width, height);
    true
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
    /* A FICHA COMO PÁGINA DE LOJA DE CONSOLE.
     *
     * A arte horizontal do jogo (o `library_hero` da Steam, sem texto) cobre a
     * tela; um escurecimento SÓ À ESQUERDA dá leitura ao texto, e a base se
     * funde ao preto onde ficam as abas e os cartões. O peso está na arte e na
     * tipografia — sem halos, sem brilho decorativo. Sem a arte horizontal,
     * a capa faz o papel, esmaecida. */
    let scale = width / 1600.0;
    let s = |value: f32| value * scale;
    let source = library.source[game];
    let light = source_tint(match source {
        Source::Steam => 1,
        Source::Xbox => 2,
        Source::Catalogue => 3,
        Source::Classics => 4,
        Source::Local => 0,
    });
    let ink = crate::glass::INK;
    let white = crate::glass::WHITE;
    let text_c = crate::glass::TEXT;
    let soft = crate::glass::SOFT;
    let faint = crate::glass::FAINT;
    let info = ui.detail_info.as_ref();
    let micro = atlas.font(fonts.micro);
    let bold = atlas.font(fonts.chip_bold);
    let body = atlas.font(fonts.sub);
    let lead = atlas.font(fonts.chip);
    let icons = atlas.font(fonts.system_icons);
    let hero_font = atlas.font(fonts.hero_title);
    // Onde a ficha começa na lista: o menu de download a faz recuar.
    let page = list.mark();

    /* ---------------- arte de fundo ---------------- */
    list.rect(0.0, 0.0, width, height, ink, 0.0);
    let art_h = height * 0.82;
    if ui.detail_hero {
        list.hero(0.0, 0.0, width, art_h, 1.0, 0.72, 0.0);
    } else if library.cover[game] >= 0 {
        // Sem arte horizontal: a capa, larga e apagada, à direita.
        list.cover(width * 0.38, 0.0, width * 0.62, art_h, library.cover[game] as u32, 0.0);
        list.rect(width * 0.38, 0.0, width * 0.62, art_h, alpha(ink, 0.55), 0.0);
    } else {
        let (from, to) = cover_colors(library.title(game));
        list.ramp(width * 0.38, 0.0, width * 0.62, art_h, alpha(from, 0.0), alpha(to, 0.55), 0.0);
    }
    // Leitura: escuro sólido na faixa do texto, desvanecendo até o meio. A
    // emenda cai num pixel inteiro: no meio de um, as duas bordas suavizadas
    // somavam menos que o todo e sobrava uma linha clara.
    let split = (width * 0.22).round();
    list.rect(0.0, 0.0, split, art_h, alpha(ink, 0.90), 0.0);
    list.ramp(split, 0.0, (width * 0.46).round(), art_h, alpha(ink, 0.90), alpha(ink, 0.0), 0.0);
    // Topo levemente mais escuro para o "voltar"; base fundindo no preto.
    list.shade(0.0, art_h * 0.48, width, art_h * 0.52 + 1.0, ink, 0.0);
    list.rect(0.0, art_h, width, height - art_h, ink, 0.0);

    /* ---------------- topo ---------------- */
    let back_font = bold;
    let back_w = back_font.measure(" Voltar") + back_font.line_height * 1.2 + s(28.0);
    let back_h = s(44.0);
    list.glass(s(40.0), s(36.0), back_w, back_h, alpha(white, 0.06), alpha(white, 0.22), s(1.0), back_h * 0.5);
    list.prompt(back_font, ui, s(54.0), s(36.0) + (back_h - back_font.line_height) * 0.5, "[B] Voltar", text_c);
    // A loja, discreta, no canto oposto.
    let store = source.label().to_uppercase();
    let store_w = micro.measure(&store) + s(30.0);
    list.glass(width - s(40.0) - store_w, s(42.0), store_w, s(32.0), alpha(light, 0.28), alpha(white, 0.35), s(1.0), s(16.0));
    list.text_centered_y(micro, width - s(40.0) - store_w + s(15.0), s(42.0), s(32.0), &store, white);

    /* ---------------- coluna de texto ---------------- */
    let left = s(96.0);
    let column = s(760.0);
    let panel_top = height - s(232.0);
    let mut y = s(122.0);

    // Onde se está e quem fez: discretos, acima do título.
    let crumb = format!("Biblioteca   /   {}", source.label());
    list.text(micro, left, y, &crumb, faint);
    y += micro.line_height + s(26.0);
    let eyebrow = match info {
        Some(i) => [i.developers.split(',').next().unwrap_or("").trim(), i.year.as_str()]
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| p.to_uppercase())
            .collect::<Vec<_>>()
            .join("   •   "),
        None => source.label().to_uppercase(),
    };
    list.tracked_text(micro, left, y, &micro.elide(&eyebrow, column), soft, s(4.0));
    y += micro.line_height + s(10.0);

    // O título, grande. Duas linhas no máximo.
    let title = library.title(game).to_owned();
    let title_lines = hero_font.wrap(&title, column, 2);
    let title_cut = title_lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() < title.chars().count();
    for (n, line) in title_lines.iter().enumerate() {
        let shown = if title_cut && n + 1 == title_lines.len() { hero_font.elide(&format!("{line}…"), column) } else { line.clone() };
        list.text(hero_font, left - s(3.0), y, &shown, white);
        y += hero_font.line_height * 0.92;
    }
    y += s(14.0);
    list.rect(left, y, s(56.0), s(4.0), light, s(2.0));
    y += s(4.0) + s(20.0);

    // Gêneros e controle, como uma linha de ficha técnica.
    let mut facts: Vec<String> = Vec::new();
    if let Some(i) = info {
        if !i.genres.is_empty() { facts.push(i.genres.clone()); }
        match i.controller { 2 => facts.push("Controle total".into()), 1 => facts.push("Controle parcial".into()), _ => {} }
    }
    if facts.is_empty() {
        facts.push(match source {
            Source::Catalogue => "Disponível nas suas fontes".into(),
            Source::Xbox => "Instalado pelo Xbox".into(),
            Source::Steam => "Instalado pela Steam".into(),
            Source::Local => "Instalado localmente".into(),
            Source::Classics => "Clássico, pelo emulador configurado".into(),
        });
    }
    list.text(body, left, y, &body.elide(&facts.join("   ·   "), column), text_c);
    y += body.line_height + s(14.0);

    // Notas: Metacritic num quadrado sóbrio, avaliações em texto.
    if let Some(i) = info.filter(|i| i.metacritic > 0 || !i.reviews.is_empty()) {
        let row_h = s(34.0);
        let mut x = left;
        if i.metacritic > 0 {
            let tone = if i.metacritic >= 75 { rgb_of(0x66cc33) } else if i.metacritic >= 50 { rgb_of(0xffcc33) } else { rgb_of(0xff0000) };
            let score = i.metacritic.to_string();
            list.rect(x, y, row_h, row_h, tone, s(6.0));
            list.text_centered_y(bold, x + (row_h - bold.measure(&score)) * 0.5, y, row_h, &score, ink);
            x += row_h + s(10.0);
            list.text_centered_y(micro, x, y, row_h, "METACRITIC", soft);
            x += micro.measure("METACRITIC") + s(28.0);
        }
        if !i.reviews.is_empty() {
            list.text_centered_y(bold, x, y, row_h, &i.reviews, white);
            x += bold.measure(&i.reviews) + s(10.0);
            let rest = format!("{}% de {} na Steam", i.reviews_pct, thousands(i.reviews_total));
            list.text_centered_y(micro, x, y, row_h, &micro.elide(&rest, left + column - x), soft);
        }
        y += row_h + s(18.0);
    }

    // A chamada: a descrição curta, em texto maior, o quanto couber.
    let room_lines = if title_lines.len() > 1 { 1 } else { 2 };
    if let Some(desc) = info.map(|i| i.description.as_str()).filter(|d| !d.is_empty()) {
        let lines = lead.wrap(desc, column * 0.92, room_lines);
        let cut = lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() < desc.chars().count();
        for (n, line) in lines.iter().enumerate() {
            let shown = if cut && n + 1 == lines.len() { lead.elide(&format!("{line}…"), column * 0.92) } else { line.clone() };
            list.text(lead, left, y, &shown, text_c);
            y += lead.line_height;
        }
        y += s(14.0);
    } else if ui.detail_appid > 0 && info.is_none() {
        list.text(lead, left, y, "Buscando informações na loja Steam…", soft);
        y += lead.line_height + s(14.0);
    }

    // Estado: está na biblioteca, ou de onde dá para baixar.
    let installed = source != Source::Catalogue;
    let state = if installed {
        "Na sua biblioteca".to_string()
    } else {
        let sources: std::collections::BTreeSet<&str> = ui.detail_options.iter().map(|o| o.source.as_str()).collect();
        let n = ui.detail_options.len();
        format!("{n} {} em {} {}", if n == 1 { "opção" } else { "opções" }, sources.len(), if sources.len() == 1 { "fonte" } else { "fontes" })
    };
    let dot = s(24.0);
    list.rect(left, y, dot, dot, if installed { rgb_of(0x4fc36b) } else { alpha(light, 0.9) }, dot * 0.5);
    crate::settings_screen::symbol(list, icons, if installed { crate::system_icons::CHECK } else { crate::system_icons::DOWNLOAD }, left + s(5.0), y + s(5.0), dot - s(10.0), ink);
    list.text_centered_y(body, left + dot + s(12.0), y, dot, &state, text_c);
    y += dot + s(20.0);

    /* ---------------- botões ----------------
     * Principal sólido, secundários só com contorno — como nas lojas dos
     * consoles. A ordem é a de `DetailAction::visible`. */
    let running = !ui.running_target.is_empty() && ui.running_target == library.target(game);
    let primary_label = if running { "Continuar jogo" } else { match source {
        Source::Catalogue => "Baixar",
        Source::Local => match rotulo_local(library.target(game)) {
            "INSTALAR" => "Instalar",
            "ABRIR A PASTA" => "Abrir a pasta",
            _ => "Jogar",
        },
        _ => "Jogar",
    }};
    let primary_glyph = match primary_label {
        "Baixar" => crate::system_icons::DOWNLOAD,
        "Abrir a pasta" => crate::system_icons::FOLDER,
        _ => crate::system_icons::PLAY,
    };
    let button_h = s(58.0);
    let y_buttons = y.min(panel_top - button_h - s(52.0));
    let mut x = left;
    x += store_button(list, atlas, fonts, x, y_buttons, button_h, primary_glyph, primary_label, ui.detail_action == 0, true, light, scale) + s(14.0);
    let (fav_glyph, fav_label) = if library.favorite[game] {
        (crate::system_icons::HEART_FILL, "Favorito")
    } else {
        (crate::system_icons::HEART, "Favoritar")
    };
    x += store_button(list, atlas, fonts, x, y_buttons, button_h, fav_glyph, fav_label, ui.detail_action == 1, false, light, scale) + s(14.0);
    if !ui.steam_unlocked.is_empty() {
        store_button(list, atlas, fonts, x, y_buttons, button_h, crate::system_icons::REFRESH, "Sincronizar Xbox", ui.detail_action == 2, false, light, scale);
    }
    // Uma legenda curta sob os botões: o que o principal vai fazer.
    let caption = if installed {
        match ui.play_history.get(library.target(game)) {
            Some(p) => format!("Última vez: {} · {} sessões", p.label, p.sessions),
            None => format!("{} · {}", source.label(), "pronto para jogar"),
        }
    } else if ui.detail_options.is_empty() {
        String::new()
    } else if ui.debrid_ok {
        "Escolha a versão e o caminho ao baixar · Real-Debrid conectado".to_string()
    } else {
        "Escolha a versão e o caminho ao baixar".to_string()
    };
    list.text(micro, left, y_buttons + button_h + s(12.0), &micro.elide(&caption, column), faint);

    /* ---------------- abas ----------------
     * As opções de download saíram daqui: elas abrem no menu do "Baixar",
     * como no Hydra. A visão geral já mostra as conquistas; a aba é a lista
     * inteira. */
    let unlocked = ui.achievements.iter().filter(|a| a.unlocked).count();
    let store_total = info.map(|i| i.achievements_total as usize).unwrap_or(0);
    let tabs: [String; 2] = [
        "Visão geral".to_string(),
        if installed && !ui.achievements.is_empty() {
            format!("Conquistas ({unlocked}/{})", ui.achievements.len())
        } else if store_total > 0 {
            format!("Conquistas ({store_total})")
        } else {
            "Conquistas".to_string()
        },
    ];
    let tab_y = panel_top;
    let mut tx = left;
    for (n, label) in tabs.iter().enumerate() {
        let active = ui.detail_tab == n;
        list.text(bold, tx, tab_y, label, if active { white } else { soft });
        if active {
            list.rect(tx, tab_y + bold.line_height + s(8.0), bold.measure(label), s(3.0), light, s(1.5));
        }
        tx += bold.measure(label) + s(40.0);
    }
    list.prompt(micro, ui, width - s(96.0) - s(150.0), tab_y + s(4.0), "[LB] [RB] Abas", faint);
    let line_y = tab_y + bold.line_height + s(11.0);
    list.rect(left, line_y, width - left * 2.0, 1.0, alpha(white, 0.10), 0.0);

    let area_y = line_y + s(18.0);
    let area_h = height - area_y - s(28.0);
    let area_w = width - left * 2.0;
    match ui.detail_tab {
        0 => overview_cards(list, theme, atlas, fonts, library, game, ui, left, area_y, area_w, area_h, light, scale),
        _ => detail_achievements(list, theme, atlas, fonts, ui, installed, left, area_y, area_w, area_h, light, scale),
    }

    /* ---------------- menu de download ----------------
     * Abre por cima da ficha, que recua um pouco — a profundidade de um menu
     * de console. Fechando, termina de sumir sem segurar a entrada. */
    let motion = &ui.motion;
    let open = if ui.download_sheet {
        motion.sheet_in.ease(0.0, crate::motion::SHEET_IN)
    } else if motion.sheet_out.running() {
        1.0 - motion.sheet_out.linear(0.0, crate::motion::SHEET_OUT)
    } else {
        0.0
    };
    if open > 0.0 && !installed {
        list.scale_from(page, width * 0.5, height * 0.5, 1.0 - 0.025 * open);
        download_sheet(list, atlas, fonts, library, game, ui, width, height, light, scale, open);
    }
}

/// `0xRRGGBB` opaco.
fn rgb_of(hex: u32) -> Color {
    crate::theme::rgb(hex)
}

/// Botão da ficha no estilo das lojas de console: o principal é SÓLIDO na cor
/// da loja com texto escuro; os outros são só contorno. No foco, um anel
/// branco por fora e o preenchimento clareia. Devolve a largura.
#[allow(clippy::too_many_arguments)]
fn store_button(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    x: f32,
    y: f32,
    h: f32,
    glyph: char,
    label: &str,
    focused: bool,
    primary: bool,
    light: Color,
    scale: f32,
) -> f32 {
    let font = atlas.font(fonts.chip_bold);
    let icon = h * 0.40;
    let gap = h * 0.24;
    let pad = h * 0.48;
    let w = (pad * 2.0 + icon + gap + font.measure(label)).max(if primary { h * 4.2 } else { h * 3.0 });
    let radius = h * 0.18;
    if focused {
        list.bordered(x - 4.0 * scale, y - 4.0 * scale, w + 8.0 * scale, h + 8.0 * scale, TRANSPARENT, crate::glass::WHITE, 2.0 * scale, radius + 4.0 * scale);
    }
    let ink = if primary {
        let fill = crate::motion::mix_color(light, crate::glass::WHITE, if focused { 0.30 } else { 0.12 });
        list.rect(x, y, w, h, fill, radius);
        crate::glass::INK
    } else {
        list.bordered(
            x,
            y,
            w,
            h,
            alpha(crate::glass::WHITE, if focused { 0.14 } else { 0.0 }),
            alpha(crate::glass::WHITE, if focused { 0.9 } else { 0.45 }),
            1.5 * scale,
            radius,
        );
        crate::glass::WHITE
    };
    let content = icon + gap + font.measure(label);
    let cx = x + (w - content) * 0.5;
    crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), glyph, cx, y + (h - icon) * 0.5, icon, ink);
    list.text_centered_y(font, cx + icon + gap, y, h, label, ink);
    w
}

/// A visão geral: os cartões do que importa num relance e, ao lado, as
/// conquistas — o progresso e os ícones, sem precisar trocar de aba.
#[allow(clippy::too_many_arguments)]
fn overview_cards(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    game: usize,
    ui: &UiState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    light: Color,
    scale: f32,
) {
    let s = |v: f32| v * scale;
    let micro = atlas.font(fonts.micro);
    let value_font = atlas.font(fonts.empty_title);
    let body = atlas.font(fonts.sub);
    let icons = atlas.font(fonts.system_icons);
    let info = ui.detail_info.as_ref();
    let installed = library.source[game] != Source::Catalogue;
    // (ícone, rótulo, valor, linha de baixo, progresso 0..1 ou negativo).
    let mut cards: Vec<(char, &str, String, String, f32)> = Vec::new();
    if installed {
        let minutes = library.minutes[game];
        cards.push((crate::system_icons::SPEED, "Sua jornada", if minutes >= 60 { format!("{} h", minutes / 60) } else { format!("{minutes} min") }, "Tempo de jogo".into(), -1.0));
    } else if !ui.detail_options.is_empty() {
        // De onde dá para baixar: quantas fontes, e quais.
        let mut names: Vec<&str> = Vec::new();
        for option in &ui.detail_options {
            if !names.contains(&option.source.as_str()) {
                names.push(&option.source);
            }
        }
        let value = format!("{} {}", names.len(), if names.len() == 1 { "fonte" } else { "fontes" });
        cards.push((crate::system_icons::DOWNLOAD, "Disponível em", value, names.join(", "), -1.0));
    }
    if let Some(i) = info {
        if !installed && !i.release.is_empty() {
            cards.push((crate::system_icons::PLAY, "Lançamento", i.release.clone(), i.year.clone(), -1.0));
        }
        if !i.reviews.is_empty() {
            cards.push((crate::system_icons::ACCOUNT, "Jogadores na Steam", format!("{}%", i.reviews_pct), i.reviews.clone(), i.reviews_pct as f32 / 100.0));
        }
        if i.metacritic > 0 {
            cards.push((crate::system_icons::MONITOR, "Metacritic", i.metacritic.to_string(), "Nota da crítica".into(), i.metacritic as f32 / 100.0));
        }
        if !i.developers.is_empty() {
            let by = if i.publishers.is_empty() || i.publishers == i.developers { String::new() } else { format!("Distribuição: {}", i.publishers) };
            cards.push((crate::system_icons::APPS, "Estúdio", i.developers.clone(), by, -1.0));
        }
    }
    // As conquistas: as lidas do jogo, os números da biblioteca, ou a loja.
    let (done, total) = if installed {
        if ui.achievements.is_empty() {
            (library.unlocked[game] as usize, library.total[game] as usize)
        } else {
            (ui.achievements.iter().filter(|a| a.unlocked).count(), ui.achievements.len())
        }
    } else {
        (0, info.map(|i| i.achievements_total as usize).unwrap_or(0).max(ui.achievements.len()))
    };
    let panel = total > 0;
    if cards.is_empty() && !panel {
        list.text(body, x, y + s(10.0), "Sem informações de loja para este título.", crate::glass::SOFT);
        return;
    }
    // Cinco colunas com o painel (ele ocupa duas), quatro sem.
    let slots = if panel { 5 } else { 4 };
    cards.truncate(if panel { 3 } else { 4 });
    let gap = s(16.0);
    let card_w = (w - gap * (slots - 1) as f32) / slots as f32;
    let card_h = h.min(s(150.0));
    for (n, (glyph, label, value, sub, progress)) in cards.iter().enumerate() {
        let cx = x + n as f32 * (card_w + gap);
        list.rect(cx, y, card_w, card_h, alpha(crate::glass::WHITE, 0.045), s(14.0));
        list.bordered(cx, y, card_w, card_h, TRANSPARENT, alpha(crate::glass::WHITE, 0.10), s(1.0), s(14.0));
        let pad = s(22.0);
        crate::settings_screen::symbol(list, icons, *glyph, cx + pad, y + s(20.0), s(20.0), crate::glass::SOFT);
        list.text(micro, cx + pad + s(30.0), y + s(20.0), label, crate::glass::SOFT);
        list.text(value_font, cx + pad, y + s(52.0), &value_font.elide(value, card_w - pad * 2.0), crate::glass::WHITE);
        if *progress >= 0.0 {
            let by = y + card_h - s(30.0);
            list.rect(cx + pad, by, card_w - pad * 2.0, s(5.0), alpha(crate::glass::WHITE, 0.12), s(2.5));
            list.rect(cx + pad, by, (card_w - pad * 2.0) * progress.clamp(0.0, 1.0), s(5.0), light, s(2.5));
            if !sub.is_empty() {
                list.text(micro, cx + pad, by - micro.line_height - s(6.0), &micro.elide(sub, card_w - pad * 2.0), crate::glass::SOFT);
            }
        } else if !sub.is_empty() {
            list.text(body, cx + pad, y + card_h - s(26.0) - body.line_height * 0.5, &body.elide(sub, card_w - pad * 2.0), crate::glass::SOFT);
        }
    }
    if panel {
        let px = x + (slots - 2) as f32 * (card_w + gap);
        achievements_panel(list, theme, atlas, fonts, ui, installed, done, total, px, y, card_w * 2.0 + gap, card_h, light, scale);
    }
}

/// O cartão largo das conquistas na visão geral: placar, ícones e progresso.
/// Instalado: as obtidas primeiro, as outras apagadas. Catálogo: os
/// destaques da loja, acesos, porque não há o que obter ainda.
#[allow(clippy::too_many_arguments)]
fn achievements_panel(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    installed: bool,
    done: usize,
    total: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    light: Color,
    scale: f32,
) {
    let s = |v: f32| v * scale;
    let micro = atlas.font(fonts.micro);
    let bold = atlas.font(fonts.chip_bold);
    let value_font = atlas.font(fonts.empty_title);
    let icons = atlas.font(fonts.system_icons);
    let (white, soft, faint) = (crate::glass::WHITE, crate::glass::SOFT, crate::glass::FAINT);
    let pad = s(22.0);
    list.rect(x, y, w, h, alpha(white, 0.045), s(14.0));
    list.bordered(x, y, w, h, TRANSPARENT, alpha(white, 0.10), s(1.0), s(14.0));
    crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, x + pad, y + s(20.0), s(20.0), soft);
    list.text(micro, x + pad + s(30.0), y + s(20.0), "Conquistas", soft);
    let score = if installed {
        format!("{done} de {total}  ·  {}%", (done * 100 + total / 2) / total.max(1))
    } else {
        format!("{total} na Steam")
    };
    list.text(bold, x + w - pad - bold.measure(&score), y + s(20.0) + (micro.line_height - bold.line_height) * 0.5, &score, white);

    let badge_y = y + s(52.0);
    let floor_y = if installed { y + h - s(30.0) } else { y + h - s(16.0) - micro.line_height };
    let badge = (floor_y - badge_y - s(12.0)).clamp(s(24.0), s(54.0));
    let gap = s(10.0);
    if ui.achievements.is_empty() {
        // Só os números: a lista ainda não chegou, ou a loja não destaca nenhuma.
        let value = if installed { format!("{done} / {total}") } else { total.to_string() };
        list.text(value_font, x + pad, badge_y, &value, white);
    } else {
        let fit = (((w - pad * 2.0 + gap) / (badge + gap)).floor() as usize).max(1);
        let count = if ui.achievements.len() > fit { fit - 1 } else { ui.achievements.len() };
        for (n, a) in ui.achievements.iter().take(count).enumerate() {
            let bx = x + pad + n as f32 * (badge + gap);
            let lit = a.unlocked || !installed;
            if a.icon >= 0 && !(a.secret && !a.unlocked) {
                list.icon(bx, badge_y, badge, badge, a.icon as u32, s(10.0));
                if !lit {
                    list.rect(bx, badge_y, badge, badge, alpha(theme.background, 0.66), s(10.0));
                }
            } else {
                list.rect(bx, badge_y, badge, badge, alpha(light, if lit { 0.28 } else { 0.08 }), s(10.0));
                crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, bx + badge * 0.3, badge_y + badge * 0.3, badge * 0.4, if lit { white } else { faint });
            }
        }
        let rest = ui.achievements.len() - count;
        if rest > 0 {
            let bx = x + pad + count as f32 * (badge + gap);
            let label = format!("+{rest}");
            list.rect(bx, badge_y, badge, badge, alpha(white, 0.06), s(10.0));
            list.text_centered_y(bold, bx + (badge - bold.measure(&label)) * 0.5, badge_y, badge, &label, soft);
        }
    }
    if installed {
        let progress = done as f32 / total.max(1) as f32;
        list.rect(x + pad, floor_y, w - pad * 2.0, s(5.0), alpha(white, 0.12), s(2.5));
        list.rect(x + pad, floor_y, (w - pad * 2.0) * progress.clamp(0.0, 1.0), s(5.0), light, s(2.5));
    } else {
        let line = if ui.achievements.is_empty() { "Conquistas listadas na loja Steam" } else { "Destaques da loja Steam" };
        list.text(micro, x + pad, floor_y, line, faint);
    }
}

/// Quantas opções o menu de download mostra de uma vez.
pub const SHEET_ROWS: usize = 5;

/// O começo da janela de opções do menu: o foco fica no meio enquanto dá.
pub fn sheet_start(selected: usize, count: usize) -> usize {
    selected.saturating_sub(SHEET_ROWS / 2).min(count.saturating_sub(SHEET_ROWS))
}

/// O Real-Debrid serve para a opção em foco? Precisa da conta e de um link
/// que ele aceite.
pub fn sheet_debrid_available(ui: &UiState) -> bool {
    ui.debrid_ok
        && ui
            .detail_options
            .get(ui.detail_option)
            .is_some_and(|o| crate::queue::debrid_serve(&o.uri))
}

/// O caminho que o menu vai usar de fato: a escolha, quando ela é possível.
pub fn sheet_via_debrid(ui: &UiState) -> bool {
    ui.download_via_debrid && sheet_debrid_available(ui)
}

/// Como uma opção baixa sem o Real-Debrid: (nome, explicação, ícone, cor).
fn plain_route(uri: &str) -> (&'static str, &'static str, char, Color) {
    match crate::queue::route_of(uri) {
        crate::queue::Route::Torrent => ("Torrent", "Motor embutido · sem conta", crate::system_icons::DOWNLOAD, rgb_of(0x4fc36b)),
        crate::queue::Route::Direct | crate::queue::Route::Native => {
            ("Download direto", "Do servidor da fonte · sem conta", crate::system_icons::DOWNLOAD, rgb_of(0x4fc36b))
        }
        crate::queue::Route::DebridOnly => ("Navegador", "Este servidor exige conta premium", crate::system_icons::LINK, rgb_of(0xe0b341)),
        crate::queue::Route::Unsupported => ("Navegador", "Abre a página da fonte", crate::system_icons::LINK, rgb_of(0xe0675c)),
    }
}

/// O menu do "Baixar", como no Hydra: as versões de todas as fontes e, embaixo,
/// por onde baixar — Real-Debrid quando há conta, torrent ou direto sem ela.
///
/// DESENHADO NO LUGAR FINAL e empurrado depois (`scale_from` + `shift_fade`):
/// a entrada sobe 28 px e cresce de 96,5% enquanto acende. A placa de foco e
/// o seletor do caminho deslizam pelos canais de `motion`; a entrada nunca
/// espera por eles.
#[allow(clippy::too_many_arguments)]
fn download_sheet(
    list: &mut QuadList,
    atlas: &Atlas,
    fonts: &Fonts,
    library: &Library,
    game: usize,
    ui: &UiState,
    width: f32,
    height: f32,
    light: Color,
    scale: f32,
    open: f32,
) {
    let s = |v: f32| v * scale;
    let (ink, white, text_c, soft, faint) = (crate::glass::INK, crate::glass::WHITE, crate::glass::TEXT, crate::glass::SOFT, crate::glass::FAINT);
    let micro = atlas.font(fonts.micro);
    let bold = atlas.font(fonts.chip_bold);
    let body = atlas.font(fonts.sub);
    let title_font = atlas.font(fonts.brand);
    let icons = atlas.font(fonts.system_icons);
    let rd_tone = crate::glass::tint(1);

    // A ficha escurece por trás.
    list.rect(0.0, 0.0, width, height, alpha(ink, 0.74 * open), 0.0);

    let n = ui.detail_options.len();
    let rows = n.clamp(1, SHEET_ROWS);
    let pw = s(1080.0).min(width - s(96.0));
    let side = s(36.0);
    let head_h = s(160.0);
    let label_h = micro.line_height + s(12.0);
    let row_h = s(68.0);
    let pitch = row_h + s(8.0);
    let list_h = rows as f32 * pitch - s(8.0);
    let seg_h = s(80.0);
    let foot_h = s(106.0);
    let ph = head_h + label_h + list_h + s(28.0) + label_h + seg_h + foot_h;
    let px = ((width - pw) * 0.5).round();
    let py = ((height - ph) * 0.5).round();
    let radius = s(24.0);
    let body_c: Color = [0.055, 0.063, 0.086, 0.985];
    let lx = px + side;
    let lw = pw - side * 2.0;

    // A transformação da entrada, que a faixa de recorte da lista também segue.
    let k = 0.965 + 0.035 * open;
    let dy = (1.0 - open) * s(28.0);
    let (cx, cy) = (px + pw * 0.5, py + ph * 0.5);
    let moved = |v: f32| cy + (v - cy) * k + dy;
    let mark = list.mark();

    /* ---------------- placa e cabeçalho ---------------- */
    list.rect(px, py, pw, ph, body_c, radius);
    if ui.detail_hero {
        // A arte do jogo no topo, fundindo no corpo — o menu é DESTE jogo.
        list.hero(px, py, pw, head_h, 1.0, 0.72, radius);
        list.ramp(px, py, pw * 0.78, head_h, alpha(body_c, 0.94), alpha(body_c, 0.0), radius);
        list.shade(px, py + head_h * 0.30, pw, head_h * 0.70 + 1.0, body_c, radius);
    } else {
        list.ramp(px, py, pw, head_h, alpha(light, 0.20), alpha(light, 0.0), radius);
    }
    list.bordered(px, py, pw, ph, TRANSPARENT, alpha(white, 0.14), s(1.0), radius);

    let eyebrow_w = list.tracked_text(micro, lx, py + s(36.0), "BAIXAR", light, s(4.0));
    let sources: std::collections::BTreeSet<&str> = ui.detail_options.iter().map(|o| o.source.as_str()).collect();
    let summary = format!(
        "{n} {} em {} {}",
        if n == 1 { "versão" } else { "versões" },
        sources.len(),
        if sources.len() == 1 { "fonte" } else { "fontes" }
    );
    list.text(micro, lx + eyebrow_w + s(14.0), py + s(36.0), &format!("·   {summary}"), soft);
    let at = list.mark();
    let close_w = list.prompt(micro, ui, 0.0, py + s(36.0), "[B] Fechar", soft);
    list.shift_fade(at, lx + lw - close_w, 0.0, 1.0);
    list.text(title_font, lx, py + s(66.0), &title_font.elide(library.title(game), lw), white);

    /* ---------------- versões ---------------- */
    let mut yy = py + head_h;
    list.tracked_text(micro, lx, yy, "VERSÃO", faint, s(3.0));
    yy += label_h;
    let list_top = yy;
    let via_debrid = sheet_via_debrid(ui);
    if n == 0 {
        list.text(body, lx, list_top + s(18.0), "Nenhuma fonte tem este jogo.", soft);
    } else {
        let scroll = ui.motion.sheet_scroll.get(sheet_start(ui.detail_option, n) as f32);
        let focus = ui.motion.sheet_row.get(ui.detail_option as f32);
        list.set_clip_band(moved(list_top), moved(list_top + list_h));
        list.clipped(|l| {
            let first = scroll.floor().max(0.0) as usize;
            let last = ((scroll + rows as f32).ceil() as usize + 1).min(n);
            for i in first..last {
                let ry = list_top + (i as f32 - scroll) * pitch;
                l.rect(lx, ry, lw, row_h, alpha(white, 0.035), s(14.0));
            }
            // A placa de foco desliza de uma linha para a outra.
            let hy = list_top + (focus - scroll) * pitch;
            l.rect(lx, hy, lw, row_h, alpha(white, 0.10), s(14.0));
            l.bordered(lx, hy, lw, row_h, TRANSPARENT, alpha(white, 0.92), s(2.0), s(14.0));
            for i in first..last {
                let option = &ui.detail_options[i];
                let ry = list_top + (i as f32 - scroll) * pitch;
                let focused = i == ui.detail_option;
                // Um monograma por fonte, com cor própria tirada do nome.
                let hue = option.source.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as usize;
                let tone = crate::glass::tint(hue);
                let tile = s(42.0);
                let tx = lx + s(14.0);
                let ty = ry + (row_h - tile) * 0.5;
                l.rect(tx, ty, tile, tile, alpha(tone, 0.20), s(11.0));
                let letter: String = option.source.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
                l.text_centered_y(bold, tx + (tile - bold.measure(&letter)) * 0.5, ty, tile, &letter, tone);

                // À direita, por onde esta versão vai baixar com o caminho escolhido.
                let (route, route_tone) = if via_debrid && crate::queue::debrid_serve(&option.uri) {
                    ("Real-Debrid", rd_tone)
                } else {
                    let (name, _, _, tone) = plain_route(&option.uri);
                    (name, tone)
                };
                let pill_h = s(30.0);
                let pill_w = micro.measure(route) + s(36.0);
                let pill_x = lx + lw - s(16.0) - pill_w;
                let pill_y = ry + (row_h - pill_h) * 0.5;
                l.rect(pill_x, pill_y, pill_w, pill_h, alpha(route_tone, 0.14), pill_h * 0.5);
                l.rect(pill_x + s(13.0), pill_y + (pill_h - s(8.0)) * 0.5, s(8.0), s(8.0), route_tone, s(4.0));
                l.text_centered_y(micro, pill_x + s(27.0), pill_y, pill_h, route, text_c);

                // Tamanho e data, alinhados à direita antes da rota.
                let block = bold.line_height + s(2.0) + micro.line_height;
                let by = ry + (row_h - block) * 0.5;
                let meta_r = pill_x - s(24.0);
                let size = if option.size.is_empty() { "—" } else { option.size.as_str() };
                l.text(bold, meta_r - bold.measure(size), by, size, white);
                if !option.date.is_empty() {
                    l.text(micro, meta_r - micro.measure(&option.date), by + bold.line_height + s(2.0), &option.date, faint);
                }
                // A fonte e o nome da versão.
                let name_x = tx + tile + s(16.0);
                let name_w = (meta_r - s(140.0) - name_x).max(s(80.0));
                l.text(bold, name_x, by, &bold.elide(&option.source, name_w), if focused { white } else { text_c });
                l.text(micro, name_x, by + bold.line_height + s(2.0), &micro.elide(&option.title, name_w), soft);
            }
        });
        if n > rows {
            let track = list_h;
            let thumb = (track * rows as f32 / n as f32).max(s(24.0));
            let offset = (track - thumb) * scroll / (n - rows) as f32;
            list.rect(lx + lw + s(14.0), list_top, s(3.0), track, alpha(white, 0.10), s(1.5));
            list.rect(lx + lw + s(14.0), list_top + offset, s(3.0), thumb, light, s(1.5));
        }
    }

    /* ---------------- por onde baixar ---------------- */
    yy = list_top + list_h + s(28.0);
    list.tracked_text(micro, lx, yy, "BAIXAR POR", faint, s(3.0));
    let at = list.mark();
    let swap_w = list.prompt(micro, ui, 0.0, yy, "[LB] [RB] Trocar", faint);
    list.shift_fade(at, lx + lw - swap_w, 0.0, 1.0);
    yy += label_h;
    let seg_y = yy;
    let inner = s(5.0);
    let seg_w = (lw - inner * 2.0) * 0.5;
    list.rect(lx, seg_y, lw, seg_h, alpha(white, 0.045), s(18.0));
    let via = ui.motion.sheet_via.get(if via_debrid { 1.0 } else { 0.0 });
    let knob_x = lx + inner + (1.0 - via) * seg_w;
    list.rect(knob_x, seg_y + inner, seg_w, seg_h - inner * 2.0, alpha(white, 0.11), s(14.0));
    list.bordered(knob_x, seg_y + inner, seg_w, seg_h - inner * 2.0, TRANSPARENT, alpha(white, 0.90), s(1.5), s(14.0));
    let rd_ok = sheet_debrid_available(ui);
    let rd_sub = if !ui.debrid_ok {
        "Conecte a conta em Configurações"
    } else if !rd_ok {
        "Não serve para esta versão"
    } else {
        "Servidor premium · o mais rápido"
    };
    let (plain_name, plain_sub, plain_glyph, plain_tone) = ui
        .detail_options
        .get(ui.detail_option)
        .map(|o| plain_route(&o.uri))
        .unwrap_or(("Torrent", "Motor embutido · sem conta", crate::system_icons::DOWNLOAD, rgb_of(0x4fc36b)));
    let segments = [
        (crate::system_icons::CLOUD, "Real-Debrid", rd_sub, rd_ok, rd_tone, via),
        (plain_glyph, plain_name, plain_sub, true, plain_tone, 1.0 - via),
    ];
    for (n, (glyph, name, sub, enabled, tone, lit)) in segments.iter().enumerate() {
        let sx = lx + inner + n as f32 * seg_w;
        let icon = s(42.0);
        let ix = sx + s(20.0);
        let iy = seg_y + (seg_h - icon) * 0.5;
        let lit = if *enabled { *lit } else { 0.0 };
        list.rect(ix, iy, icon, icon, alpha(*tone, if *enabled { 0.12 + 0.22 * lit } else { 0.05 }), icon * 0.5);
        let glyph_c = if *enabled { crate::motion::mix_color(soft, *tone, lit) } else { faint };
        crate::settings_screen::symbol(list, icons, *glyph, ix + icon * 0.26, iy + icon * 0.26, icon * 0.48, glyph_c);
        let tx = ix + icon + s(16.0);
        let block = bold.line_height + s(2.0) + micro.line_height;
        let ty = seg_y + (seg_h - block) * 0.5;
        list.text(bold, tx, ty, name, if *enabled { crate::motion::mix_color(text_c, white, lit) } else { faint });
        list.text(micro, tx, ty + bold.line_height + s(2.0), &micro.elide(sub, seg_w - (tx - sx) - s(16.0)), if *enabled { soft } else { faint });
    }

    /* ---------------- rodapé ---------------- */
    let foot_y = seg_y + seg_h + s(24.0);
    list.rect(lx, foot_y, lw, 1.0, alpha(white, 0.08), 0.0);
    let button_h = s(56.0);
    let button_y = foot_y + s(22.0);
    let chosen = ui.detail_options.get(ui.detail_option);
    let label = match chosen.map(|o| o.size.as_str()).filter(|s| !s.is_empty()) {
        Some(size) => format!("Baixar  ·  {size}"),
        None => "Baixar".to_string(),
    };
    let at = list.mark();
    let button_w = store_button(list, atlas, fonts, 0.0, button_y, button_h, crate::system_icons::DOWNLOAD, &label, true, true, if via_debrid { rd_tone } else { light }, scale);
    list.shift_fade(at, lx + lw - button_w, 0.0, 1.0);
    let place = if ui.download_pasta.is_empty() {
        "Salvar na pasta de downloads".to_string()
    } else if ui.download_livre.is_empty() {
        format!("Salvar em {}", ui.download_pasta)
    } else {
        format!("Salvar em {}   ·   {}", ui.download_pasta, ui.download_livre)
    };
    list.text(micro, lx, button_y + s(4.0), &micro.elide(&place, lw - button_w - s(32.0)), soft);
    list.prompt(micro, ui, lx, button_y + button_h - micro.line_height - s(2.0), "[A] Baixar      [B] Voltar", faint);

    list.scale_from(mark, cx, cy, k);
    list.shift_fade(mark, 0.0, dy, open);
}

/// As conquistas na faixa de baixo, em três colunas. No catálogo são os
/// destaques da loja: acesos, porque ainda não há o que obter.
#[allow(clippy::too_many_arguments)]
fn detail_achievements(
    list: &mut QuadList,
    theme: &Theme,
    atlas: &Atlas,
    fonts: &Fonts,
    ui: &UiState,
    installed: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    light: Color,
    scale: f32,
) {
    let s = |v: f32| v * scale;
    let micro = atlas.font(fonts.micro);
    let name_font = atlas.font(fonts.chip);
    if ui.achievements.is_empty() {
        let total = ui.detail_info.as_ref().map(|i| i.achievements_total).unwrap_or(0);
        let line = if total > 0 {
            format!("{total} conquistas na Steam.")
        } else {
            "Sem conquistas conhecidas para este título.".to_string()
        };
        list.text(atlas.font(fonts.sub), x, y + s(10.0), &line, crate::glass::SOFT);
        return;
    }
    let columns = 3usize;
    let gap = s(12.0);
    let row_h = s(60.0);
    let col_w = (w - gap * (columns - 1) as f32) / columns as f32;
    let rows = ((h + gap) / (row_h + gap)).floor().max(1.0) as usize;
    let total_rows = ui.achievements.len().div_ceil(columns);
    let first_row = ui.achievement_row.min(total_rows.saturating_sub(rows));
    for (index, a) in ui.achievements.iter().enumerate().skip(first_row * columns).take(rows * columns) {
        let local = index - first_row * columns;
        let ax = x + (local % columns) as f32 * (col_w + gap);
        let ay = y + (local / columns) as f32 * (row_h + gap);
        let lit = a.unlocked || !installed;
        list.rect(ax, ay, col_w, row_h, alpha(if a.unlocked { light } else { crate::glass::WHITE }, if a.unlocked { 0.12 } else { 0.045 }), s(12.0));
        let badge = s(40.0);
        let bx = ax + s(10.0);
        let by = ay + (row_h - badge) * 0.5;
        if a.icon >= 0 {
            list.icon(bx, by, badge, badge, a.icon as u32, s(8.0));
            if !lit {
                list.rect(bx, by, badge, badge, alpha(theme.background, 0.62), s(8.0));
            }
        } else {
            list.rect(bx, by, badge, badge, alpha(light, if lit { 0.35 } else { 0.10 }), s(8.0));
        }
        // Secreta e não obtida não revela o nome.
        let (name, line) = if a.secret && !a.unlocked {
            ("Conquista secreta".to_string(), String::new())
        } else if !installed {
            (a.name.clone(), "Destaque na loja Steam".to_string())
        } else {
            (a.name.clone(), if a.unlocked && !a.unlocked_on.is_empty() { format!("Obtida em {}", a.unlocked_on) } else { a.description.clone() })
        };
        let tx = bx + badge + s(12.0);
        let tw = col_w - (tx - ax) - s(12.0);
        list.text(name_font, tx, ay + s(8.0), &name_font.elide(&name, tw), if lit { crate::glass::WHITE } else { crate::glass::SOFT });
        if !line.is_empty() {
            list.text(micro, tx, ay + s(8.0) + name_font.line_height + s(2.0), &micro.elide(&line, tw), crate::glass::FAINT);
        }
    }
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
    let top = (m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP + 32.0) * fonts.spacing_scale;

    let titulo_font = atlas.font(fonts.brand);
    let linha_font = atlas.font(fonts.sub);
    let micro = atlas.font(fonts.micro);
    let chip_font = atlas.font(fonts.chip);

    let pad = 28.0;
    let row_h = 112.0 * fonts.spacing_scale;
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
        list.prompt(micro,ui,side,height-m::PAGE_BOTTOM-28.0,"[B] Voltar",theme.muted_text);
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
        list.prompt(micro,ui,side,height-m::PAGE_BOTTOM-28.0,"[B] Voltar",theme.muted_text);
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
        "[X] DE NOVO PARA CANCELAR"
    } else {
        "[A] Pausar / retomar    [X] Cancelar    [LB] [RB] Pasta    [B] Voltar"
    };
    list.prompt(
        chip_font, ui,
        side,
        (height - m::PAGE_BOTTOM - chip_font.line_height).max(y + 8.0),
        rodape,
        if ui.download_confirm != 0 {
            theme.yellow
        } else {
            theme.muted_text
        },
    );

    if !ui.download_pasta.is_empty() {
        let texto = format!("PASTA: {}", ui.download_pasta);
        list.text(
            chip_font,
            side,
            (height - m::PAGE_BOTTOM).max(y + 8.0 + chip_font.line_height),
            &chip_font.elide(&texto, panel_w),
            theme.muted_text,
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

    list.prompt(
        chip_font, ui,
        x,
        linha_y,
        "[A] Entrar com código    [X] Colar chave    [Y] Digitar chave",
        theme.muted_text,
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
    Controle,
    Aplicativos,
    Xbox,
    Sistema,
    Emulators,
    /// Qual monitor é o do console, e jogos sempre nele.
    Tela,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 10] = [
        SettingsSection::Fontes,
        SettingsSection::Debrid,
        SettingsSection::Downloads,
        SettingsSection::Som,
        SettingsSection::Controle,
        SettingsSection::Aplicativos,
        SettingsSection::Xbox,
        SettingsSection::Sistema,
        SettingsSection::Emulators,
        SettingsSection::Tela,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SettingsSection::Fontes => "Fontes",
            SettingsSection::Debrid => "Real-Debrid",
            SettingsSection::Downloads => "Downloads",
            SettingsSection::Som => "Som",
            SettingsSection::Controle => "Controle",
            SettingsSection::Aplicativos => "Aplicativos",
            SettingsSection::Xbox => "Xbox",
            SettingsSection::Sistema => "Sistema",
            SettingsSection::Emulators => "Clássicos",
            SettingsSection::Tela => "Tela",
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
            SettingsSection::Controle => "Símbolos dos botões na interface",
            SettingsSection::Aplicativos => "Use launchers com o controle",
            SettingsSection::Xbox => "Conta e validade da sessão",
            SettingsSection::Sistema => "Diagnóstico e recuperação do painel",
            SettingsSection::Emulators => "Emuladores e jogos instalados",
            SettingsSection::Tela => "Onde o console e os jogos aparecem",
        }
    }

    /// Quantas ações a seção tem. É o que a navegação percorre.
    ///
    /// UMA CONTA SÓ PARA DESENHAR E PARA ANDAR — o mesmo defeito que a ficha do
    /// jogo teve, onde a navegação percorria quatro posições sobre três botões
    /// desenhados e o foco sumia numa posição que não existe.
    pub fn actions(self) -> usize {
        match self {
            SettingsSection::Fontes => 3,
            SettingsSection::Debrid => 2,
            SettingsSection::Downloads => 1,
            SettingsSection::Som => 2,
            SettingsSection::Controle => 3,
            SettingsSection::Aplicativos => 2,
            SettingsSection::Xbox => 2,
            SettingsSection::Sistema => 3,
            SettingsSection::Emulators => 1,
            // Mais um por monitor ligado: ver `settings_screen::action_count`.
            SettingsSection::Tela => 1,
        }
    }
}

fn bridge_screen(list:&mut QuadList, theme:&Theme, atlas:&Atlas, fonts:&Fonts, ui:&UiState, width:f32,height:f32) {
    if ui.bridge.stage.is_some(){crate::launcher_overlay::draw(list,theme,atlas,fonts,ui,width,height);return;}
    let s=|v:f32|v*width/1600.0;
    let left=m::page_side(width);let gap=s(40.0);let pane=width*0.38;
    let title=atlas.font(fonts.detail_title);let body=atlas.font(fonts.chip);let small=atlas.font(fonts.micro);
    let snapshot=&ui.bridge.snapshot;
    crate::launcher_overlay::close_hint(list,atlas,fonts,ui,width,s(70.0),(width/1920.0).min(height/1080.0));
    list.tracked_text(small,left,s(95.0),"ASSISTENTE DE APLICATIVOS",theme.accent,1.4);
    let heading=if ui.bridge.crash {"O jogo encontrou um problema"} else {&snapshot.target.title};
    let mut y=s(150.0);
    // A long launcher title wraps within its own column, never behind the actions.
    for line in title.wrap(heading,pane-s(30.0),3).iter().take(3) {
        list.text(title,left,y,line,theme.bright_foreground);y+=title.line_height;
    }
    y+=s(24.0);
    let exe=snapshot.target.exe.rsplit(['\\','/']).next().unwrap_or("");
    list.text(small,left,y,&small.elide(exe,pane-s(25.0)),theme.muted_text);y+=s(55.0);
    let hint=if ui.bridge.crash {"O relatório original continua disponível no aplicativo."} else {"Selecione uma ação. O aplicativo continua aberto em segundo plano."};
    for line in body.wrap(hint,pane-s(40.0),4).iter().take(4){list.text(body,left,y,line,theme.muted_text);y+=body.line_height;}
    y+=s(28.0);
    let status=if !ui.bridge.message.is_empty(){&ui.bridge.message}else{&snapshot.error};
    for line in small.wrap(status,pane-s(40.0),5).iter().take(5){list.text(small,left,y,line,theme.accent);y+=small.line_height;}
    let x=left+pane+gap;let w=width-left-x;
    let row_h=s(72.0);let top=s(120.0);let bottom=height-s(175.0);
    let count=((bottom-top)/(row_h+s(10.0))).floor().max(1.) as usize;
    let special=if ui.bridge.crash {3}else{0};
    let total=snapshot.rows.len()+special;
    let start=ui.bridge.selected.saturating_sub(count-1);
    for index in start..total.min(start+count){
        let y=top+(index-start) as f32*(row_h+s(10.0));let selected=index==ui.bridge.selected;
        let label=if index<special { ["Reiniciar jogo","Voltar à biblioteca","Ver janela original"][index].to_string() }
            else {let row=&snapshot.rows[index-special];match row.action {
                crate::bridge_model::Action::Toggle=>format!("{}   {}",if row.checked{"Ativado ·"}else{"Desativado ·"},row.name),
                crate::bridge_model::Action::Edit=>format!("{}   ·   Digitar",row.name),_=>row.name.clone()}};
        list.bordered(x,y,w,row_h,if selected{theme.foreground}else{alpha(theme.lighter_background,0.85)},
            if selected{theme.accent}else{alpha(theme.foreground,0.13)},if selected{2.0}else{1.0},s(12.0));
        let color=if selected{theme.dark_background}else{theme.foreground};
        list.text_centered_y(body,x+s(22.0),y,row_h,&body.elide(&label,w-s(95.0)),color);
        if selected {list.controller_icon(ui,Button::Accept,x+w-s(52.0),y+(row_h-s(32.0))*0.5,s(32.0),color);}
    }
    if total==0 {list.text(body,x,top,"Nenhuma ação disponível",theme.foreground);
        list.text(small,x,top+body.line_height+s(20.0),"Use LB para teclado ou RB para mouse.",theme.muted_text);}
    if total>0 {list.text(small,x,bottom+s(15.0),&format!("{} / {}{}",ui.bridge.selected+1,total,if snapshot.truncated{" · Lista parcial"}else{""}),theme.muted_text);}
    list.rect(left,height-s(125.0),width-left*2.,1.,alpha(theme.foreground,0.12),0.);
    list.prompt(small,ui,left,height-s(100.0),"[A] Selecionar    [B] Biblioteca    [X] Atualizar",theme.foreground);
    list.prompt(small,ui,left,height-s(60.0),"[LB] Teclado    [RB] Mouse    PS / Xbox: voltar à Vitrine",theme.muted_text);
}

/* ------------------------------------------------------------------ */
/* Cabeçalho                                                          */
/* ------------------------------------------------------------------ */

fn header(
    list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts,
    ui: &UiState, width: f32, side: f32,
) {
    let scale = fonts.spacing_scale;
    let center = (m::PAGE_TOP + m::SEARCH_H * 0.5) * scale;
    let icon = m::BRAND_ICON * scale;
    let mark = atlas.font(fonts.brand);
    if ui.console_art {
        list.push(Quad { rect:[side,center-icon*0.5,icon,icon], fill:[1.0;4],
            params:[12.0,0.0,8.0,0.0], uv:[0.0,0.0,1.0,1.0], ..Default::default() });
    }
    let brand_x = side + icon + 18.0 * scale;
    list.tracked_text(mark, brand_x, center - mark.line_height * 0.5,
        "vitrine", theme.bright_foreground, 0.2);

    // Duas faixas com limites explícitos. A conta nunca empurra a busca
    // nem invade a marca, inclusive em 720p e com uma gamertag longa.
    let font = atlas.font(fonts.chip_bold);
    let downloads_label = downloads_text(ui);
    // Espaço do pictograma: sempre presente agora que ele vem da fonte do sistema.
    let symbol_space = 38.0 * scale;
    let downloads_w = chip_width(font, "Downloads 99", true, scale) + symbol_space;
    let settings_w = chip_width(font, "Ajustes", true, scale) + symbol_space;
    let account_w = (width * 0.19).clamp(180.0 * scale, 330.0 * scale);
    let gap = 14.0 * scale;
    let mut x = width - side - downloads_w - settings_w - account_w - gap * 2.0;
    x += console_chip(list, theme, atlas, fonts, ui, 2, x, center, &downloads_label,
        downloads_w, ui.screen == Screen::Downloads,
        ui.focus == Focus::Header(H_DOWNLOADS)) + gap;
    x += console_chip(list, theme, atlas, fonts, ui, 5, x, center, "Ajustes",
        settings_w, ui.screen == Screen::Settings,
        ui.focus == Focus::Header(H_SETTINGS)) + gap;
    if let Some(tag) = ui.gamertag.as_deref() {
        let focused = ui.focus == Focus::Header(H_CONTA);
        chip_min(list, theme, atlas, fonts, x, center, "", account_w, false, focused, false);
        let photo = 44.0 * scale;
        if ui.avatar >= 0 { list.icon(x+7.0*scale, center-photo*0.5, photo, photo, ui.avatar as u32, photo*0.5); }
        else { crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), crate::system_icons::ACCOUNT, x+13.0*scale, center-16.0*scale, 32.0*scale, crate::glass::TEXT); }
        let name = atlas.font(fonts.micro_bold);
        let score = atlas.font(fonts.micro);
        let color = if focused { crate::glass::TEXT } else { crate::glass::SOFT };
        let left = x + photo + 17.0 * scale;
        let available = account_w - photo - 28.0 * scale;
        let factor = (44.0 * scale / (name.line_height + score.line_height)).min(1.0);
        list.text_scaled(name, left, center-22.0*scale, &name.elide(tag, available/factor), color, factor);
        let value = if ui.gamerscore.is_empty() { "Gamerscore: —".into() } else { format!("{} G",ui.gamerscore) };
        list.text_scaled(score, left, center-22.0*scale+name.line_height*factor,
            &score.elide(&value,available/factor), color, factor);
    } else {
        let account = font.elide(&account_text(ui), account_w - 44.0 * scale - symbol_space);
        console_chip(list, theme, atlas, fonts, ui, 6, x, center, &account, account_w,
            false, ui.focus == Focus::Header(H_CONTA));
    }

    let row_y = (m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP) * scale;
    if ui.screen == Screen::Library || matches!(ui.focus, Focus::Header(0..=3)) {
        let center = row_y + m::BUTTON_H_COMPACT * scale * 0.5;
        let mut x = side;
        for (i, mode) in Mode::ALL.iter().enumerate() {
            x += chip(list, theme, atlas, fonts, x, center, mode.label(),
                ui.mode == *mode,
                ui.focus == Focus::Header(i) || ui.focus == Focus::Modes(i), false) + 10.0 * scale;
        }
        let search_w = (width - side - x - 24.0).min(width * 0.30).max(120.0);
        search_box(list, theme, atlas, fonts, width - side - search_w,
            center, search_w, ui);
    }
}

/// A mesma geometria interativa, com arte decorativa separada do texto.
#[allow(clippy::too_many_arguments)]
fn console_chip(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts,
    _ui: &UiState, symbol: u32, x: f32, center: f32, label: &str,
    width: f32, active: bool, focused: bool) -> f32 {
    /* O mesmo pictograma Fluent das telas de sistema, e não mais a arte 3D:
     * uma família de ícones só, do cabeçalho às configurações. */
    chip_min(list, theme, atlas, fonts, x, center, "", width, active, focused, false);
    let scale = fonts.spacing_scale;
    let glyph = match symbol {
        2 => crate::system_icons::DOWNLOAD,
        5 => crate::system_icons::SETTINGS,
        _ => crate::system_icons::ACCOUNT,
    };
    let ink = if focused || active { crate::glass::TEXT } else { crate::glass::SOFT };
    crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), glyph,
        x + 14.0*scale, center - 12.0*scale, 24.0*scale, ink);
    let font = atlas.font(fonts.chip_bold);
    list.text_centered_y(font, x + 48.0*scale, center - m::BUTTON_H_COMPACT * scale * 0.5,
        m::BUTTON_H_COMPACT * scale, label, ink);
    width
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
        (None, true) => "Conectando…".to_string(),
        (None, false) => "Entrar no Xbox".to_string(),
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
        "Downloads".to_string()
    } else {
        format!("Downloads {}", ui.downloads_ativos)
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
    let scale = fonts.spacing_scale;
    let h = m::SEARCH_H * scale;
    let y = center - h * 0.5;

    // Cápsula de vidro; no foco, a lente.
    if focused {
        crate::glass::lens(list, x, y, w, h, h * 0.5, 1.0, theme.accent, scale);
    } else {
        crate::glass::panel(list, x, y, w, h, h * 0.5, scale);
    }
    let glyph = 26.0 * scale;
    crate::settings_screen::symbol(
        list,
        atlas.font(fonts.system_icons),
        crate::system_icons::SEARCH,
        x + h * 0.40,
        y + (h - glyph) * 0.5,
        glyph,
        if focused { crate::glass::TEXT } else { crate::glass::SOFT },
    );

    let font = atlas.font(fonts.chip);
    let (text, color) = if ui.query.is_empty() {
        ("Buscar jogos", crate::glass::FAINT)
    } else {
        (ui.query.as_str(), crate::glass::TEXT)
    };
    let text_x = h * 0.40 + glyph + 14.0 * scale;
    let shown = font.elide(text, (w - text_x - 20.0 * scale).max(0.0));
    list.text_centered_y(font, x + text_x, y, h, &shown, color);

    // Cursor: só aparece com o campo em foco, e não pisca. Piscar exigiria um
    // relógio no laço de desenho e obrigaria a redesenhar sem nada ter mudado.
    if focused {
        let caret = (x + text_x + font.measure(&ui.query) + 1.0).min(x + w - 12.0);
        list.rect(caret, y + 10.0, 1.0, h - 20.0, crate::glass::TEXT, 0.0);
    }
}

/* ------------------------------------------------------------------ */
/* Botões                                                             */
/* ------------------------------------------------------------------ */

fn chip_width(font: &Font, text: &str, compact: bool, scale: f32) -> f32 {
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
    (minimum * scale).max(font.measure(text) + extra * scale)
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
    let font = atlas.font(fonts.chip_bold);
    let w = chip_width(font, text, true, fonts.spacing_scale).max(min_w);
    let h = m::BUTTON_H_COMPACT * fonts.spacing_scale;
    let y = center - h * 0.5;

    /* VIDRO, COMO AS TELAS DE SISTEMA: cápsula de vidro em repouso, lente
     * clara com luz por baixo no foco, vidro tingido quando é a escolha atual
     * (o filtro ativo, a aba aberta). O texto fica sempre claro. */
    let s = fonts.spacing_scale;
    if focused {
        crate::glass::lens(list, x, y, w, h, h * 0.5, 1.0, theme.accent, s);
    } else if selected || primary {
        list.glass(x, y, w, h, alpha(theme.accent, 0.20), alpha(crate::glass::WHITE, 0.40), 1.3 * s, h * 0.5);
    } else {
        crate::glass::panel(list, x, y, w, h, h * 0.5, s);
    }
    let color = if focused || selected { crate::glass::TEXT } else { crate::glass::SOFT };
    let text_x = x + (w - font.measure(text)) * 0.5;
    list.text_centered_y(font, text_x, y, h, text, color);
    w
}

/* ------------------------------------------------------------------ */
/* Faixa de fontes e faixa de organização                             */
/* ------------------------------------------------------------------ */

/// As abas de fonte, e o que cada uma filtra. `None` e "todas".
pub const SOURCES: [(&str, Option<Source>); 5] = [
    ("Biblioteca", None),
    ("Steam", Some(Source::Steam)),
    ("Xbox", Some(Source::Xbox)),
    ("Catálogo", Some(Source::Catalogue)),
    ("Clássicos", Some(Source::Classics)),
];

#[allow(clippy::too_many_arguments)]
fn source_row(
    list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts,
    ui: &UiState, _library: &Library, visible: &[u32], width: f32, side: f32,
) {
    /* UMA BARRA DE VIDRO COM A LENTE NA ABA ABERTA, como o menu da Home.
     * As posições das abas são as mesmas de antes — é a navegação que conta
     * com elas —, só o material mudou. */
    let scale = fonts.spacing_scale;
    let y = (m::PAGE_TOP + m::SEARCH_H + m::SECTION_GAP
        + m::BUTTON_H_COMPACT + m::SECTION_GAP) * scale;
    let h = m::BUTTON_H_COMPACT * scale;
    let font = atlas.font(fonts.chip_bold);
    let gap = m::SOURCE_CHIP_GAP * scale;
    let widths: Vec<f32> = SOURCES.iter().map(|(label, _)| chip_width(font, label, true, scale)).collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
    let pad = 6.0 * scale;
    crate::glass::panel(list, side - pad, y - pad, total + pad * 2.0, h + pad * 2.0, (h + pad * 2.0) * 0.5, scale);
    let mut x = side;
    for (i, (label, _)) in SOURCES.iter().enumerate() {
        let w = widths[i];
        let focused = ui.focus == Focus::Sources(i);
        let open = ui.source_filter == i;
        if open || focused {
            let color = source_tint(i);
            crate::glass::lens(list, x, y, w, h, h * 0.5, if focused { 1.0 } else { 0.55 }, color, scale);
        }
        let ink = if open || focused { crate::glass::TEXT } else { crate::glass::SOFT };
        list.text_centered_y(font, x + (w - font.measure(label)) * 0.5, y, h, label, ink);
        x += w + gap;
    }
    let small = atlas.font(fonts.tiny);
    let count = format!("{} jogos", visible.len());
    list.text_centered_y(small, width - side - small.measure(&count), y, h,
        &count, crate::glass::SOFT);
}

/// A luz de cada aba: Biblioteca lavanda, Steam azul, Xbox verde, Catálogo
/// ciano, Clássicos laranja — a mesma paleta das configurações.
pub fn source_tint(index: usize) -> Color {
    crate::glass::tint(match index {
        0 => 4,
        1 => 0,
        2 => 6,
        3 => 2,
        _ => 8,
    })
}

fn library_footer(list: &mut QuadList, _theme: &Theme, atlas: &Atlas,
    fonts: &Fonts, ui: &UiState, width: f32, height: f32) {
    let side = m::page_side(width);
    let scale = fonts.spacing_scale;
    let y = height - 62.0 * scale;
    // Uma faixa escura sob a cápsula esconde a grade que rola por baixo dela.
    list.shade(0.0, y - 40.0 * scale, width, 102.0 * scale, alpha(crate::glass::INK, 0.92), 0.0);
    crate::glass::footer(list, side - 12.0 * scale, y - 4.0 * scale, width - side * 2.0 + 24.0 * scale, 56.0 * scale, scale);
    let font = atlas.font(fonts.micro);
    let hints = "[A] Abrir   [X] Favoritar   [Y] Buscar   [LB] [RB] Fontes   [MENU] Ajustes";
    let hints_w = list.prompt(font, ui, side + 14.0 * scale, y+(48.0*scale-font.line_height)*0.5, hints, crate::glass::SOFT);
    let footer_status = if ui.running_name.is_empty() { ui.status.clone() } else { format!("EM JOGO · {} · PS / Xbox: continuar", ui.running_name) };
    if !footer_status.is_empty() {
        let available = width - side * 2.0 - hints_w - 40.0;
        if available > 80.0 {
            let status = font.elide(&footer_status, available);
            list.text_centered_y(font, width - side - font.measure(&status), y,
                48.0 * scale, &status, crate::glass::TEXT);
        }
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
    scroll: f32,
) {
    // Só as linhas que a janela mostra, mais uma de folga de cada lado para a
    // rolagem não revelar buraco no meio de um quadro.
    let first_row = ((scroll / grid.cell_h).floor() as i32 - 1).max(0) as u32;
    let last_row = (((scroll + grid.height) / grid.cell_h).ceil() as u32 + 1).min(grid.rows);
    // O foco acende no cartão novo enquanto apaga no anterior: os dois juntos.
    let arriving = ui.motion.card_focus.ease(0.0, crate::motion::CARD_FOCUS);
    let grid_focus = ui.focus == Focus::Grid;

    for row in first_row..last_row {
        for column in 0..grid.columns {
            let slot = (row * grid.columns + column) as usize;
            if slot >= visible.len() {
                break;
            }
            let game = visible[slot] as usize;

            let cell_x = grid.x + column as f32 * grid.cell_w;
            let cell_y = grid.y + row as f32 * grid.cell_h - scroll;
            let focus = if !grid_focus {
                0.0
            } else if slot == ui.selected {
                arriving
            } else if slot == ui.motion.card_from {
                1.0 - arriving
            } else {
                0.0
            };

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
                focus,
                !ui.running_target.is_empty() && ui.running_target == library.target(game),
                source_tint(ui.source_filter),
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
    focus: f32,
    playing: bool,
    light: Color,
) {
    let x = cell_x + m::CARD_INSET_X;
    let y = cell_y + m::CARD_INSET_Y;
    let w = grid.cell_w - m::CARD_INSET_X * 2.0;
    let cover_h = (w * 1.5).round();
    let s = fonts.spacing_scale;
    let radius = 18.0 * s;
    let start = list.mark();

    /* A CAPA É O CARTÃO, como num console. Luz difusa por baixo no lugar da
     * sombra dura; no foco, a luz da aba acende e o aro clareia. */
    list.glow(x + w * 0.5, y + cover_h * 0.62, w * 0.72, cover_h * 0.58, alpha(crate::glass::INK, 0.55));
    if focus > 0.001 {
        list.glow(x + w * 0.5, y + cover_h * 0.55, w * 0.85, cover_h * 0.70, alpha(light, 0.38 * focus));
    }
    let has_art = library.cover[game] >= 0;
    match library.cover[game] {
        slice if slice >= 0 => list.cover(x, y, w, cover_h, slice as u32, radius),
        _ => {
            let (from, to) = cover_colors(library.title(game));
            list.ramp(x, y, w, cover_h, from, to, radius);
        }
    }
    // Aro de vidro: fino em repouso, aceso e mais grosso no foco.
    list.glass(
        x,
        y,
        w,
        cover_h,
        crate::glass::INK_CLEAR,
        alpha(crate::glass::WHITE, crate::motion::mix(0.22, 0.90, focus)),
        crate::motion::mix(1.2, 2.6, focus) * s,
        radius,
    );

    /* Progresso de download ou de conquistas: só quando existe. Uma calha
     * vazia em todo cartão era ruído. */
    let baixando = library.baixando.get(game).copied().unwrap_or(crate::library::SEM_DOWNLOAD);
    let (progress, barra_cor) = if baixando <= 100 {
        (baixando as f32 / 100.0, light)
    } else {
        (library.progress(game), crate::glass::WHITE)
    };
    let bar_w = w - m::COVER_PAD * 2.0;
    let progress_bottom = y + cover_h - m::COVER_PAD;
    if !has_art || progress > 0.0 || baixando <= 100 {
        let shade_h = cover_h * m::COVER_SHADE;
        list.shade(x, y + cover_h - shade_h, w, shade_h, alpha(crate::glass::INK, 0.85), radius);
    }
    if progress > 0.0 || baixando <= 100 {
        list.rect(x + m::COVER_PAD, progress_bottom - 4.0 * s, bar_w, 4.0 * s, alpha(crate::glass::WHITE, 0.22), 2.0 * s);
        list.rect(x + m::COVER_PAD, progress_bottom - 4.0 * s, bar_w * progress, 4.0 * s, barra_cor, 2.0 * s);
    }
    // Sem arte, o nome vai sobre o degradê; com arte, a própria capa já diz.
    if !has_art {
        let cover_font = atlas.font(fonts.cover);
        let title = library.title(game).to_owned();
        let lines = cover_font.wrap(&title, bar_w, 3);
        let block_h = lines.len() as f32 * cover_font.line_height;
        let mut line_y = progress_bottom - 10.0 * s - block_h;
        for line in &lines {
            list.text(cover_font, x + m::COVER_PAD, line_y, line, crate::glass::TEXT);
            line_y += cover_font.line_height;
        }
    }

    // Pílula de estado: vidro tingido no canto da capa.
    let completion = if playing { Completion::Playing } else { library.completion[game] };
    let pill = |list: &mut QuadList, label: &str, color: Color| {
        let font = atlas.font(fonts.micro_bold);
        let pill_w = font.measure(label) + 22.0 * s;
        let h = m::STATUS_PILL_H * s;
        list.glass(x + m::BADGE_MARGIN, y + m::BADGE_MARGIN, pill_w, h, alpha(color, 0.78), alpha(crate::glass::WHITE, 0.45), 1.0 * s, h * 0.5);
        list.text_centered_y(font, x + m::BADGE_MARGIN + 11.0 * s, y + m::BADGE_MARGIN, h, label, crate::glass::TEXT);
    };
    if baixando <= 100 {
        pill(list, "BAIXANDO", light);
    } else if completion != Completion::None {
        let color = match completion {
            Completion::Completed => theme.green,
            Completion::Playing => light,
            Completion::Backlog => theme.yellow,
            _ => crate::glass::INK,
        };
        pill(list, completion.label(), color);
    }

    // Favorito: um círculo de vidro com o coração.
    if library.favorite[game] {
        let badge = m::FAVORITE_BADGE * s;
        let bx = x + w - m::BADGE_MARGIN - badge;
        let by = y + m::BADGE_MARGIN;
        list.glass(bx, by, badge, badge, alpha(crate::glass::INK, 0.55), alpha(crate::glass::WHITE, 0.5), 1.0 * s, badge * 0.5);
        let font = atlas.font(fonts.chip);
        let heart = "\u{2665}";
        list.text_centered_y(font, bx + (badge - font.measure(heart)) * 0.5, by, badge, heart, crate::glass::TEXT);
    }

    // Título e subtítulo abaixo da capa.
    let below = y + cover_h + m::CARD_TEXT_TOP * s.max(1.0);
    let title_font = atlas.font(fonts.card);
    list.text(
        title_font,
        x,
        below,
        &title_font.elide(library.title(game), w),
        crate::motion::mix_color(crate::glass::TEXT, crate::glass::WHITE, focus),
    );
    let sub_font = atlas.font(fonts.sub);
    let sub_y = below + title_font.line_height + m::CARD_TEXT_GAP;
    let source: Source = library.source[game];
    let sub = if source == Source::Catalogue {
        format!("{}", source.label())
    } else {
        format!("{} \u{b7} {}h", source.label(), library.hours(game))
    };
    list.text(sub_font, x, sub_y, &sub_font.elide(&sub, w), crate::glass::SOFT);
    // O cartão em foco se ergue: placas e capa crescem, as letras só acompanham.
    list.scale_from(start, x + w * 0.5, y + cover_h * 0.5, 1.0 + 0.045 * focus);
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
    ui: &UiState,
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

    let heading = "Nenhum jogo encontrado";
    list.text(
        title,
        cx - title.measure(heading) * 0.5,
        y,
        heading,
        theme.foreground,
    );
    y += title.line_height + 12.0;

    let message = if ui.source_filter == 3 {
        "Adicione suas fontes em Ajustes para explorar o catálogo."
    } else {
        "Somente jogos instalados neste PC aparecem na biblioteca."
    };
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
pub const SYMBOL_KEYS: [&str;5] = [
    "!@#$%^&*()", "[]{}<>|;:=", "_+-/?,.\"'`", "áéíóúâêôãõ", "çàÁÉÍÓÚÇÃÕ",
];
pub const KEYS: [&str; 5] = [
    "1234567890",
    "qwertyuiop",
    "asdfghjkl-",
    "zxcvbnm./:",
    "_\\?=&%+#@~",
];

/// O que a pessoa está digitando agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typing {
    SystemText,
    BridgeText,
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
    pub symbols: bool,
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
            symbols: false,
            target,
        }
    }

    pub fn rows(&self) -> &[&str;5] { if self.symbols {&SYMBOL_KEYS} else {&KEYS} }
    /// A tecla sob o foco, já com maiúscula aplicada.
    pub fn key(&self) -> char {
        let row = self.rows()[self.row.min(KEYS.len() - 1)];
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
    ui: &UiState,
    board: &Keyboard,
    text: &str,
    width: f32,
    height: f32,
) {
    let palette = Theme { accent: crate::theme::rgb(0xe9f0fa), background: crate::theme::rgb(0x090f1a), dark_background: crate::theme::rgb(0x111c2d), lighter_background: crate::theme::rgb(0x233349), ..Theme::omakade_dark() };
    let theme = if matches!(ui.screen, Screen::Settings | Screen::SystemPanel) { &palette } else { theme };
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
    let top = (height - board_h) * 0.5 + s(56.0);

    // O que já foi digitado, acima do teclado e no tamanho de título: é o que a
    // pessoa está conferindo, não o teclado.
    let field_h = s(72.0);
    let field_y = top - field_h - s(40.0);
    // Superfície opaca: a categoria atrás não compete com o campo em edição.
    // Uma lâmina quase opaca: o vidro aparece no aro e no reflexo, não na leitura.
    list.glass(left - s(28.0), field_y - s(76.0), board_w + s(56.0),
        board_h + field_h + s(190.0), alpha(theme.dark_background, 0.94),
        alpha(crate::glass::WHITE, 0.24), s(1.3), s(28.0));
    let heading = match board.target {
        Typing::SystemText => if ui.system.update_token{"Chave do GitHub"}else{"Senha do Wi-Fi"},
        Typing::BridgeText => "Teclado do aplicativo",
        Typing::Search => "Buscar jogos",
        Typing::SourceUrl => "Adicionar fonte",
        Typing::DebridToken => "Chave do Real-Debrid",
        Typing::DownloadFolder => "Pasta dos downloads",
    };
    list.text(atlas.font(fonts.brand), left, field_y - s(56.0), heading, theme.bright_foreground);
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
            Typing::SystemText => if ui.system.update_token{"Token com acesso de leitura ao repositório..."}else{"Digite a senha da rede..."},
            Typing::BridgeText => "Digite para o aplicativo...",
            Typing::Search => "buscar...",
            Typing::SourceUrl => "https://...",
            Typing::DebridToken => "Digite sua chave de API...",
            Typing::DownloadFolder => "Exemplo: D:\\Jogos",
        }
    } else {
        text
    };
    let hidden;
    let shown = if (board.target == Typing::SystemText || board.target == Typing::DebridToken || (board.target == Typing::BridgeText && ui.bridge.editing.as_ref().is_some_and(|v|v.3))) && !text.is_empty() {
        hidden = "•".repeat(text.chars().count());
        hidden.as_str()
    } else { shown };
    let shown = title.elide(shown, board_w - s(40.0));
    list.text_centered_y(
        title,
        left + s(20.0),
        field_y,
        field_h,
        &shown,
        if text.is_empty() {
            theme.muted_text
        } else {
            theme.bright_foreground
        },
    );

    let face = atlas.font(fonts.detail_value);
    // As teclas em repouso, depois a lente que desliza, depois as letras.
    let key_xy = |col: f32, row: f32| (left + col * (key_w + gap), top + row * (key_h + gap));
    for (row_index, row) in board.rows().iter().enumerate() {
        for col_index in 0..row.chars().count() {
            let (x, y) = key_xy(col_index as f32, row_index as f32);
            list.glass(x, y, key_w, key_h, alpha(theme.lighter_background, 0.55),
                alpha(theme.foreground, 0.16), 1.0, s(12.0));
        }
    }
    let cursor_x = ui.motion.key_x.get(board.col as f32);
    let cursor_y = ui.motion.key_y.get(board.row as f32);
    let (lx, ly) = key_xy(cursor_x, cursor_y);
    let press = crate::motion::bump(ui.motion.press.linear(0.0, crate::motion::PRESS));
    crate::glass::lens(list, lx + s(3.0) * press, ly + s(3.0) * press, key_w - s(6.0) * press,
        key_h - s(6.0) * press, s(12.0), 1.0, crate::glass::tint(0), width / 1600.0);
    for (row_index, row) in board.rows().iter().enumerate() {
        for (col_index, ch) in row.chars().enumerate() {
            let (x, y) = key_xy(col_index as f32, row_index as f32);
            let near = (1.0 - (col_index as f32 - cursor_x).abs()).max(0.0)
                * (1.0 - (row_index as f32 - cursor_y).abs()).max(0.0);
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
                crate::motion::mix_color(alpha(theme.foreground, 0.82), crate::glass::TEXT, near),
            );
        }
    }

    /* A LEGENDA DOS BOTÕES, e ela não é enfeite: um teclado de controle sem
     * dizer qual botão apaga é um teclado onde a pessoa fica presa no primeiro
     * erro de digitação. */
    let hint = atlas.font(fonts.micro);
    let legend = "[A] Digitar   [X] Apagar   [Y] Maiúsculas   [LB] Espaço   [RB] Símbolos   [MENU] Confirmar   [B] Cancelar";
    list.prompt(
        hint, ui,
        left,
        top + board_h + s(28.0),
        legend,
        theme.muted_text,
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
        Typing::SystemText => &ui.system.draft,
        Typing::BridgeText => &ui.bridge.draft,
        Typing::Search => &ui.query,
        Typing::SourceUrl => &ui.source_draft,
        Typing::DebridToken => &ui.token_draft,
        Typing::DownloadFolder => &ui.folder_draft,
    }
}



/// 565842 → "565.842", como se escreve no Brasil.
pub fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
#[test]
fn thousands_use_brazilian_separator() {
    assert_eq!(thousands(565_842), "565.842");
    assert_eq!(thousands(1_234_567), "1.234.567");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(0), "0");
}
