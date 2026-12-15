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
use crate::library::{Library, Mode, Source};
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
    /// O fundo inteiro numa passada: ver `glass::backdrop_with_art`.
    pub const BACKDROP: f32 = 14.0;
    /// A mídia da ficha (quadro do trailer ou captura), recortada por `uv`.
    pub const MEDIA: f32 = 15.0;
}

/// A cor de destaque da Home e da ficha (#2EE6A8): o ponto aceso, o botão principal,
/// a luz por baixo do foco.
pub const HOME_ACCENT: Color = [0.180, 0.902, 0.659, 1.0];

/// A largura e a altura da arte horizontal do jogo na memória de vídeo: a
/// proporção do `library_hero` da Steam (3840×1240), múltiplas de 4 para o BC7.
pub const HERO_W: u32 = 1536;
pub const HERO_H: u32 = 496;

/// A lista em construção. Escreve direto na memória do quadro; quando enche,
/// para de aceitar em vez de crescer — crescer significaria alocar no meio do
/// quadro, que é o que a arena existe para evitar.
/* O MOUSE. A tela é desenhada para o controle: cada tela sabe onde o foco está e anda
 * com o direcional. Para o mouse, quem desenha um item diz também ONDE ele ficou e
 * como chegar nele (`QuadList::alvo_*`); o laço principal procura o alvo debaixo do
 * ponteiro e traduz o gesto na mesma entrada do controle.
 *
 * - `Botao`: uma legenda de botão ("[A] Instalar"). O clique é o botão.
 * - `Foco`: um item com o foco direto no estado (`ir` o põe lá). O clique leva o foco
 *   e, no quadro seguinte, é o A. Com `passar`, o ponteiro por cima já leva o foco:
 *   só onde o item não sai do lugar (abas, botões, menus). Numa lista que rola para
 *   manter o foco no meio, o foco seguindo o ponteiro faria a lista fugir dele.
 * - `Passos`: um item a tantas casas do foco, pelo direcional. Igual, andando.
 *
 * Fica fora do `QuadList` (que é só fatias da arena, sem alocar): uma lista por
 * thread, esvaziada a cada montagem e que guarda a capacidade. */
#[derive(Clone, Copy)]
pub enum Gesto {
    Botao(Button),
    Foco { focado: bool, ir: fn(&mut UiState, usize), i: usize, passar: bool },
    Passos { dx: i32, dy: i32, so_andar: bool },
    /// Só o clique, e ele faz a coisa direto (trocar de aba): sem foco e sem A.
    Agir { agir: fn(&mut UiState, usize), i: usize },
}

#[derive(Clone, Copy)]
pub struct Alvo {
    pub rect: [f32; 4],
    pub gesto: Gesto,
    /// Quantos retângulos a tela tinha quando o alvo foi dito: o bloco que o
    /// movimento desloca depois (`shift_fade`) leva os alvos dele junto.
    quad: usize,
}

thread_local! {
    static ALVOS: std::cell::RefCell<Vec<Alvo>> = const { std::cell::RefCell::new(Vec::new()) };
    /// O tamanho da tela desta montagem, e quantas montagens já houve.
    static TELA: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
    static MONTAGEM: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn alvos_comecar(width: f32, height: f32) {
    ALVOS.with(|a| a.borrow_mut().clear());
    TELA.with(|t| t.set((width, height)));
    MONTAGEM.with(|m| m.set(m.get() + 1));
}

/// Uma folha por cima da tela: o que estava por baixo deixa de ser alvo.
pub fn alvos_cobrir() {
    ALVOS.with(|a| a.borrow_mut().clear());
}

/// Um véu que cobre a tela inteira é uma folha por cima: o que veio antes sai.
fn alvos_veu(x: f32, y: f32, w: f32, h: f32, fill: Color) {
    let (tw, th) = TELA.with(std::cell::Cell::get);
    if tw > 0.0 && x <= 0.5 && y <= 0.5 && w >= tw - 0.5 && h >= th - 0.5 && fill[3] > 0.3 && fill[3] < 0.999 {
        alvos_cobrir();
    }
}

/// O alvo debaixo do ponteiro: o de cima (o último desenhado).
pub fn alvo_em(x: f32, y: f32) -> Option<Alvo> {
    ALVOS.with(|a| a.borrow().iter().rev().find(|a| x >= a.rect[0] && x < a.rect[0] + a.rect[2] && y >= a.rect[1] && y < a.rect[1] + a.rect[3]).copied())
}

/// Esta tela disse onde estão os itens dela? (Sem isso, o clique vale o A.)
pub fn alvos_tem_itens() -> bool {
    ALVOS.with(|a| a.borrow().iter().any(|a| !matches!(a.gesto, Gesto::Botao(_) | Gesto::Agir { .. })))
}

/// O número da última montagem: um gesto só vale para a tela que ele viu.
pub fn alvos_montagem() -> u64 {
    MONTAGEM.with(std::cell::Cell::get)
}

pub struct QuadList<'a> {
    slots: &'a mut [Quad],
    len: usize,
    dropped: usize,
    clip_grid: bool,
    /// A faixa vertical do recorte, em pixels: `[topo, base]`. A grade da
    /// biblioteca, a lista rolável do console — uma faixa por quadro, decidida
    /// por quem desenha, aplicada pelo vertex shader sem custo extra.
    clip_band: [f32; 2],
    clip_feather: [f32; 2],
}

impl<'a> QuadList<'a> {
    pub fn controller_icon(&mut self, ui: &UiState, button: Button, x: f32, y: f32, size: f32, color: Color) {
        self.push(Quad { rect:[x,y,size,size], fill:color, params:[0.0,0.0,9.0,0.0],
            uv:button.uv(ui.controller_icons.resolve(ui.controller)), ..Default::default() });
    }
    pub fn prompt(&mut self, font: &Font, ui: &UiState, x: f32, y: f32, text: &str, color: Color) -> f32 {
        let mut pen=x;
        /* A LEGENDA É CLICÁVEL: cada botão, com o texto que o segue até o próximo, é
         * um alvo do mouse que vale o botão. Dois botões seguidos ("[LT][RT] Página"):
         * o primeiro fica só com o desenho dele. */
        let mut aberto: Option<(Button, f32)> = None;
        let pad = font.line_height * 0.35;
        for (plain,button) in controller_glyphs::pieces(text) {
            if let Some(button)=button {
                if let Some((b, de)) = aberto.take() { self.alvo(de - pad * 0.5, y - pad, pen - de + pad * 0.5, font.line_height + pad * 2.0, Gesto::Botao(b)); }
                if button != Button::Dpad { aberto = Some((button, pen)); }
                if ui.controller_art {
                    let size=font.line_height*1.2;
                    self.controller_icon(ui,button,pen,y+(font.line_height-size)*0.5,size,color);
                    pen+=size;
                } else { pen+=self.text(font,pen,y,button.fallback(ui.controller_icons.resolve(ui.controller)),color); }
            } else {
                let antes = pen;
                pen+=self.text(font,pen,y,plain,color);
                // O espaço largo entre duas legendas não é de nenhuma.
                if let Some((b, de)) = aberto.take() {
                    let fim = antes + font.measure(plain.trim_end());
                    self.alvo(de - pad * 0.5, y - pad, fim - de + pad, font.line_height + pad * 2.0, Gesto::Botao(b));
                }
            }
        }
        if let Some((b, de)) = aberto.take() { self.alvo(de - pad * 0.5, y - pad, pen - de + pad, font.line_height + pad * 2.0, Gesto::Botao(b)); }
        pen-x
    }

    /// Diz ao mouse onde um item ficou. Dentro de uma faixa recortada, só a parte à vista.
    pub fn alvo(&self, x: f32, mut y: f32, w: f32, mut h: f32, gesto: Gesto) {
        if self.clip_grid {
            let topo = y.max(self.clip_band[0]);
            let base = (y + h).min(self.clip_band[1]);
            y = topo;
            h = base - topo;
        }
        if w > 0.0 && h > 0.0 {
            ALVOS.with(|a| a.borrow_mut().push(Alvo { rect: [x, y, w, h], gesto, quad: self.len }));
        }
    }

    /// Um item parado que recebe o foco direto: `ir(ui, i)` põe o foco nele. O ponteiro
    /// por cima já leva o foco.
    #[allow(clippy::too_many_arguments)]
    pub fn alvo_foco(&self, x: f32, y: f32, w: f32, h: f32, focado: bool, ir: fn(&mut UiState, usize), i: usize) {
        self.alvo(x, y, w, h, Gesto::Foco { focado, ir, i, passar: true });
    }

    /// O mesmo para o item de uma lista ou grade que rola: só o clique leva o foco.
    #[allow(clippy::too_many_arguments)]
    pub fn alvo_clique(&self, x: f32, y: f32, w: f32, h: f32, focado: bool, ir: fn(&mut UiState, usize), i: usize) {
        self.alvo(x, y, w, h, Gesto::Foco { focado, ir, i, passar: false });
    }

    /// Uma coisa que o clique faz direto, sem passar pelo foco (uma aba que só troca).
    pub fn alvo_agir(&self, x: f32, y: f32, w: f32, h: f32, agir: fn(&mut UiState, usize), i: usize) {
        self.alvo(x, y, w, h, Gesto::Agir { agir, i });
    }

    /// Um item a `dx` casas para a direita e `dy` para baixo do foco (0, 0: o próprio foco).
    pub fn alvo_passos(&self, x: f32, y: f32, w: f32, h: f32, dx: i32, dy: i32) {
        self.alvo(x, y, w, h, Gesto::Passos { dx, dy, so_andar: false });
    }

    /// O mesmo, mas o clique só anda até lá (uma aba que troca pelo direcional): sem
    /// seguir o ponteiro e sem o A depois.
    pub fn alvo_andar(&self, x: f32, y: f32, w: f32, h: f32, dx: i32, dy: i32) {
        self.alvo(x, y, w, h, Gesto::Passos { dx, dy, so_andar: true });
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
            clip_feather: [0.0; 2],
        }
    }

    pub fn clip_band(&self) -> [f32; 2] {
        self.clip_band
    }

    /// Quantos pixels a grade leva para sumir em cada borda da faixa.
    pub fn clip_feather(&self) -> [f32; 2] {
        self.clip_feather
    }

    pub fn set_clip_feather(&mut self, top: f32, bottom: f32) {
        self.clip_feather = [top, bottom];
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
        // Os alvos do mouse ditos neste bloco vão com ele.
        if dx != 0.0 || dy != 0.0 {
            ALVOS.with(|a| for alvo in a.borrow_mut().iter_mut().filter(|a| a.quad >= from) {
                alvo.rect[0] += dx;
                alvo.rect[1] += dy;
            });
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

    /// Desfaz o que foi desenhado desde `at`. Serve para medir uma legenda
    /// com ícones de controle, que só se sabe a largura desenhando.
    pub fn truncate(&mut self, at: usize) {
        self.len = at.min(self.len);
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
        alvos_veu(x, y, w, h, fill);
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
        alvos_veu(x, y, w, h, fill);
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
    pub fn hero(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32, focus_x: f32, radius: f32, slice: i32) {
        if slice < 0 {
            return;
        }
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
            params: [radius, 0.0, mode::HERO, slice as f32],
            uv: [u0, v0, u1, v1],
        });
    }

    /// A ARTE DE FUNDO COM A TROCA: a do jogo anterior sumindo (`hero_out`) e a do jogo
    /// atual acendendo e assentando de um leve zoom (`hero_swap`). Cada uma lê a SUA vaga,
    /// e a anterior só existe enquanto a vaga ainda é dela: nunca aparece a arte de um
    /// jogo no lugar de outro. Devolve a opacidade da arte atual (0 sem arte).
    #[allow(clippy::too_many_arguments)]
    pub fn hero_art(&mut self, ui: &UiState, x: f32, y: f32, w: f32, h: f32, strength: f32, focus_x: f32, radius: f32) -> f32 {
        let m = &ui.motion;
        if ui.hero_prev_slice >= 0 {
            let out = 1.0 - m.hero_out.ease(0.0, crate::motion::HERO_OUT);
            if out > 0.001 {
                self.hero(x, y, w, h, out * strength, focus_x, radius, ui.hero_prev_slice);
            }
        }
        if ui.hero_slice < 0 {
            return 0.0;
        }
        let p = m.hero_swap.ease(0.0, crate::motion::HERO_SWAP);
        let at = self.mark();
        self.hero(x, y, w, h, p * strength, focus_x, radius, ui.hero_slice);
        self.scale_from(at, x + w * 0.66, y + h * 0.40, 1.0 + 0.045 * (1.0 - p));
        p
    }

    /// A mídia da ficha (16:9) cobrindo o retângulo sem deformar, como `hero`.
    pub fn media(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32, focus_x: f32, radius: f32) {
        let art = 16.0 / 9.0;
        let area = w / h.max(1.0);
        let (mut u0, mut u1, mut v0, mut v1) = (0.0, 1.0, 0.0, 1.0);
        if area > art {
            let span = art / area;
            v0 = (1.0 - span) * 0.35;
            v1 = v0 + span;
        } else {
            let span = area / art;
            u0 = (1.0 - span) * focus_x.clamp(0.0, 1.0);
            u1 = u0 + span;
        }
        self.push(Quad {
            rect: [x, y, w, h],
            fill: [1.0, 1.0, 1.0, opacity],
            border: TRANSPARENT,
            params: [radius, 0.0, mode::MEDIA, 0.0],
            uv: [u0, v0, u1, v1],
        });
    }

    /// Luz difusa centrada em `(cx, cy)`, com raios `rx`, `ry`.
    /// O fundo da tela inteira, calculado no shader. `color` é a luz da aba, `ink` o
    /// fundo, `drift` move as luzes com a aba e `art` é a opacidade da arte ambiente.
    pub fn backdrop(&mut self, w: f32, h: f32, color: Color, ink: Color, drift: f32, art: f32) {
        self.push(Quad {
            rect: [0.0, 0.0, w, h],
            fill: [color[0], color[1], color[2], 1.0],
            border: [ink[0], ink[1], ink[2], 1.0],
            params: [drift, art, mode::BACKDROP, 0.0],
            uv: [0.0; 4],
        });
    }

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
    /// A capa cobrindo o retângulo sem deformar: corta o que sobra, mais embaixo que em
    /// cima, porque o assunto de uma capa costuma estar no alto.
    pub fn cover_fill(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32) {
        let capa = 2.0 / 3.0;
        let area = w / h.max(1.0);
        let uv = if area > capa {
            let alto = capa / area;
            let v0 = (1.0 - alto) * 0.30;
            [0.0, v0, 1.0, v0 + alto]
        } else {
            let largo = area / capa;
            let u0 = (1.0 - largo) * 0.5;
            [u0, 0.0, u0 + largo, 1.0]
        };
        self.push(Quad {
            rect: [x, y, w, h],
            fill: [0.0, 0.0, 0.0, 1.0],
            border: TRANSPARENT,
            params: [radius, 0.0, mode::COVER, slice as f32],
            uv,
        });
    }

    pub fn cover(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32) {
        self.push(Quad {
            rect: [x, y, w, h],
            // O alfa é a opacidade da capa: sem ele, `shift_fade` não a alcança.
            fill: [0.0, 0.0, 0.0, 1.0],
            border: TRANSPARENT,
            params: [radius, 0.0, mode::COVER, slice as f32],
            uv: [0.0, 0.0, 1.0, 1.0],
        });
    }

    /// Só um pedaço da capa (`uv`: u0, v0, u1, v1).
    #[allow(clippy::too_many_arguments)]
    pub fn cover_uv(&mut self, x: f32, y: f32, w: f32, h: f32, slice: u32, radius: f32, uv: [f32; 4]) {
        self.push(Quad {
            rect: [x, y, w, h],
            fill: [0.0, 0.0, 0.0, 1.0],
            border: TRANSPARENT,
            params: [radius, 0.0, mode::COVER, slice as f32],
            uv,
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
pub const HEADER_ITEMS: usize = 8;
/// Os três filtros: tudo, favoritos, recentes.
pub const H_MODOS: usize = 0;
pub const H_BUSCA: usize = 4;
/// A fila de downloads fica ENTRE a busca e as configurações: ela é conteúdo,
/// e as configurações são a última coisa antes da conta.
pub const H_DOWNLOADS: usize = 5;
pub const H_SETTINGS: usize = 6;
pub const H_CONTA: usize = 7;

/// O índice da aba Clássicos em `SOURCES`.
pub const ABA_CLASSICOS: usize = 4;

/// O filtro de console da aba aberta: só a aba Clássicos tem um.
pub fn console_da_aba(ui: &UiState) -> Option<&'static str> {
    (ui.source_filter == ABA_CLASSICOS).then_some(ui.console_classicos).flatten()
}

/// Os consoles que a aba Clássicos tem, com quantos jogos cada um, do que tem mais jogos
/// para o que tem menos.
pub fn consoles_dos_classicos(lib: &crate::library::Library) -> Vec<(&'static str, usize)> {
    let mut conta: std::collections::HashMap<&'static str, usize> = Default::default();
    for i in 0..lib.len() {
        let p = lib.plataforma[i];
        let entra = !p.is_empty() && matches!(lib.source[i], Source::Classics | Source::Catalogue);
        if entra { *conta.entry(p).or_default() += 1; }
    }
    let mut v: Vec<(&'static str, usize)> = conta.into_iter().collect();
    // "Outros consoles" sempre por último.
    v.sort_by(|a, b| (a.0 == "Outros consoles").cmp(&(b.0 == "Outros consoles")).then(b.1.cmp(&a.1)).then(a.0.cmp(b.0)));
    v
}

/// O filtro de cada aba. Os filtros (Instalados, Favoritos, Recentes) saíram da tela: a
/// Biblioteca é o que está INSTALADO (o que abre agora), e as outras abas mostram tudo
/// da fonte delas, inclusive o que a conta tem e não baixou.
pub fn modo_da_aba(aba: usize) -> crate::library::Mode {
    if aba == 0 { crate::library::Mode::Installed } else { crate::library::Mode::All }
}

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
            H_MODOS..=3 => HeaderAction::Mode(index),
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
    /// Os amigos do Xbox e a conversa com eles.
    Social,
    /// O perfil: todos os jogos e conquistas (Xbox e RetroAchievements).
    Perfil,
    /// Os mods do Nexus Mods para o jogo da ficha (aberta pelos Ajustes do jogo).
    Mods,
}

/// O que a ficha de um jogo pode fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailAction {
    /// Abrir o jogo instalado.
    Play,
    /// Mandar o endereço de download para quem sabe baixar.
    Download,
    Favorite,
    /// Destrancar no Xbox o que a Steam ja tem destrancado. Sai dos Ajustes do jogo, e só
    /// aparece lá para jogo da Steam com conquistas lidas.
    SyncXbox,
    /// Os Ajustes do jogo instalado: de onde vem o save, o RenoDX, as conquistas.
    Ajustes,
    /// Instalar ou remover o RenoDX (dos Ajustes).
    RenoDx,
    /// Abrir a tela de mods do Nexus Mods (dos Ajustes).
    Mods,
    /// Apaga do disco um jogo da conta Microsoft (baixado ou pela metade).
    /// DOIS APERTOS: o primeiro só arma.
    Delete,
    /// Baixa a versão nova de um jogo da conta Microsoft já instalado.
    Atualizar,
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
    ///
    /// O save, o RenoDX e a sincronização de conquistas não são botões da ficha: moram nos
    /// Ajustes do jogo (`AjusteLinha`), que só existem para jogo instalado.
    pub fn visible(has_ajustes: bool) -> Vec<DetailAction> {
        Self::visible_com(has_ajustes, false, false)
    }

    /// Como `visible`, com o "Atualizar" e o "Apagar" dos jogos da conta Microsoft no disco.
    pub fn visible_com(has_ajustes: bool, has_delete: bool, has_update: bool) -> Vec<DetailAction> {
        let mut out = vec![DetailAction::Play, DetailAction::Favorite];
        if has_update {
            out.push(DetailAction::Atualizar);
        }
        if has_delete {
            out.push(DetailAction::Delete);
        }
        if has_ajustes {
            out.push(DetailAction::Ajustes);
        }
        out
    }
}

/// Uma linha dos Ajustes do jogo, na ordem em que aparecem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AjusteLinha {
    /// A origem `i` de `save_opcoes`: escolher é marcar a de onde o jogo vai ler.
    Save(usize),
    /// Nenhum save achado (só informa).
    SemSave,
    /// Por que o save do Xbox não está entre as opções (só informa).
    AvisoXbox,
    /// A nuvem do Xbox ainda está sendo consultada (só informa): a lista pode ganhar o Xbox.
    XboxConsultando,
    /// Instalar ou remover o RenoDX.
    RenoDx,
    /// Abrir os mods do Nexus Mods para este jogo.
    Mods,
    /// Destrancar no Xbox o que a Steam já tem destrancado.
    SyncXbox,
}

/// As linhas dos Ajustes do jogo agora. Uma lista só para desenhar e para andar.
pub fn ajustes_linhas(ui: &UiState) -> Vec<AjusteLinha> {
    let mut v: Vec<AjusteLinha> = (0..ui.save_opcoes.len()).map(AjusteLinha::Save).collect();
    if v.is_empty() { v.push(AjusteLinha::SemSave); }
    // O Xbox sempre diz em que pé está: vindo da nuvem, ou por que ficou de fora. Sem save
    // nenhum ainda, a linha "Procurando os saves…" já diz que a nuvem está vindo.
    if ui.save_nuvem_pendente {
        if !ui.save_opcoes.is_empty() { v.push(AjusteLinha::XboxConsultando); }
    } else if !ui.save_aviso.is_empty() {
        v.push(AjusteLinha::AvisoXbox);
    }
    v.push(AjusteLinha::RenoDx);
    v.push(AjusteLinha::Mods);
    if !ui.steam_unlocked.is_empty() { v.push(AjusteLinha::SyncXbox); }
    v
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadRow {
    /// A SELEÇÃO É POR ISTO, não por posição: uma tarefa que termina reordena
    /// a lista, e com índice o dedo mira uma coisa e o `A` acerta outra.
    pub id: u64,
    pub titulo: String,
    pub rotulo: String,
    pub tamanho: String,
    pub percentual: String,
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
    /// O alvo do jogo na biblioteca, para a linha mostrar a capa dele.
    pub alvo: String,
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
    /// Tela aberta pelo Início (Configurações, Downloads): o B dela volta para
    /// esta página do console, e não para a Biblioteca.
    pub voltar_console: Option<(Screen, crate::console_model::Page, usize)>,
    pub home_games: [u32;6],
    pub home_count: usize,
    pub home_installed: usize,
    pub home_running:u32,
    /// O jogo em destaque na Home (índice da biblioteca): o da prateleira em foco, ou o
    /// primeiro. É ele que dá a arte de fundo, o título e a ficha da Home.
    pub home_feature: u32,
    /// A ficha da loja do jogo em destaque, quando já existe.
    pub home_info: Option<crate::sources::GameInfo>,
    /// A arte horizontal do jogo em destaque já está na placa.
    pub home_hero: bool,
    /// A vaga da arte de fundo que está na tela (-1 sem arte) e a da arte saindo.
    pub hero_slice: i32,
    pub hero_prev_slice: i32,
    /// A galeria da ficha: qual item (0 é o trailer, quando há), quantos são, e se o
    /// quadro do item atual já está na textura. LB/RB andam por ela.
    pub media_index: usize,
    pub media_count: usize,
    pub media_has_trailer: bool,
    pub media_ready: bool,
    /// 0 nada, 1 carregando, 2 mostrando, 3 falhou.
    pub media_status: u8,
    /// A capa da grade (posição em `visible`) que está tocando o trailer no lugar da arte.
    pub grid_preview: Option<usize>,
    pub console_clock: String,
    /// Bateria do controle GameSir (ver `bateria_controle`) e o texto pronto, "82%".
    pub controle_bateria: Option<crate::bateria_controle::Bateria>,
    pub controle_bateria_txt: String,
    pub audio: crate::system_audio::Snapshot,
    pub capture: crate::game_capture::Snapshot,
    pub metrics: crate::game_session::Metrics,
    /// EasyFPS: ligado na preferência, o texto do botão e as leituras atuais.
    pub easyfps_on: bool,
    pub easyfps_status: String,
    pub easyfps: crate::easyfps::Readout,
    /// As ventoinhas: a escolha (bomba, fans; 0 = automático da BIOS) e o que o ajudante leu.
    pub fans_choice: crate::fans::Choice,
    pub fans_view: crate::fans::View,
    pub bridge: crate::ui_bridge::View,
    pub bridge_auto: bool,
    pub system: crate::system_panel::State,
    pub play_history: std::collections::BTreeMap<String,crate::session_store::Played>,
    pub running_target: String,
    pub running_name: String,
    /// O status do perfil no Xbox para o menu rápido: (online, frase). `None` sem conta
    /// ou sem resposta (ver `presenca_xbox.rs`).
    pub xbox_status: Option<(bool, String)>,
    pub controller: Family,
    pub controller_icons: Preference,
    pub controller_art: bool,
    pub screen: Screen,
    pub mode: Mode,
    pub query: String,
    pub source_filter: usize,
    pub selected: usize,
    pub scroll: f32,
    /// A fração de um dente da roda do mouse que ainda não virou fileira.
    pub wheel_rest: f32,
    /// O foco da grade veio do ponteiro passando pelas capas: a grade fica parada
    /// (centrar o foco a faria fugir do ponteiro). O direcional ou a roda devolvem
    /// a regra do console, foco no meio.
    pub foco_do_mouse: bool,
    pub achievement_row: usize,
    /// Quantas fileiras de conquistas a página desenhou da última vez. A navegação
    /// para onde o desenho para de rolar: sem isso, descer além do fim acumulava
    /// apertos mortos que era preciso desfazer um por um ao subir.
    pub achievement_rows_fit: std::cell::Cell<usize>,
    pub console_art: bool,
    pub focus: Focus,
    /// Gamertag da conta conectada, quando há uma.
    pub gamertag: Option<String>,
    pub xbox_xuid: String,
    /// As contas Xbox guardadas (saves, conquistas) e a ativa.
    pub xbox_contas: Vec<String>,
    pub xbox_conta_ativa: String,
    /// A conta da loja com a remoção armada: o segundo aperto remove.
    pub loja_remover: String,
    /// As origens de save do jogo da ficha ("Xbox · hoje", "PC · 28/07/2024") e a escolhida.
    pub save_opcoes: Vec<String>,
    /// A busca dos saves do jogo da ficha ainda não respondeu.
    pub save_procurando: bool,
    /// Por que a nuvem do Xbox ficou de fora dos saves (vazio: não ficou, ou não há par).
    pub save_aviso: String,
    /// A resposta da nuvem do Xbox para este jogo ainda não chegou.
    pub save_nuvem_pendente: bool,
    /// O download do save do Xbox deste jogo: (bytes prontos, bytes do save inteiro).
    pub save_nuvem_andamento: Option<(u64, u64)>,
    pub save_escolha: usize,
    pub xbox_session: crate::xbox_session::Status,
    pub connecting: bool,
    /// O login do Xbox em andamento: o código e onde digitá-lo.
    pub xbox_codigo: String,
    pub xbox_link: String,
    /// A conta da Microsoft Store (ver `xbox_loja.rs`). Vazia sem login.
    pub loja_conta: String,
    /// As contas da loja guardadas para alternar (inclui a ativa).
    pub loja_contas: Vec<String>,
    pub loja_ocupada: bool,
    /// O "baixar todos os saves" da nuvem: andamento da última vez (ou da atual).
    pub saves_lote: Option<crate::saves::Lote>,
    /// A conta Steam da web (ver `steam_loja.rs`). Vazia sem login.
    pub steam_conta: String,
    pub steam_ocupada: bool,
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
    /// A tela de amigos do Xbox.
    pub social: crate::xbox_social::Tela,
    /// A aba Recomp: o retrato do serviço, a linha em foco, a confirmação de
    /// instalar aberta, o caminho digitado da cópia e o pedido para o laço.
    pub recomp: crate::recomp::Retrato,
    pub recomp_sel: usize,
    pub recomp_aviso: bool,
    /// Os ajustes do port em foco, abertos por cima da aba.
    pub recomp_ajustes: Option<crate::recomp::FolhaAjustes>,
    pub recomp_caminho: String,
    pub recomp_pedido: Option<crate::recomp_screen::Pedido>,
    /// O filtro da aba ("" é tudo; "Instalados"; ou o nome de uma plataforma) e a busca.
    pub recomp_filtro: String,
    pub recomp_busca: String,
    /// As cópias que as fontes do Catálogo têm para o port em foco, a escolhida na folha
    /// de baixar, a folha aberta, e os ports com o jogo a caminho pela fila de downloads.
    pub recomp_ofertas: Vec<CatalogueOption>,
    pub recomp_oferta: usize,
    pub recomp_baixar: bool,
    pub recomp_esperando: std::collections::HashSet<String>,
    /// A fatia de cada capa da aba que já está na placa, pelo endereço dela.
    pub recomp_fatias: std::collections::HashMap<String, i32>,
    /// A party do Xbox (`party_xbox`), desenhada por `party_screen`.
    pub party: crate::party_xbox::Estado,
    /// O painel do perfil (ver `perfil_screen`).
    pub perfil: crate::perfil_screen::Tela,
    /// A tela de mods do Nexus Mods.
    pub mods: crate::mods_screen::Tela,
    /// Os produtos da conta Microsoft com o download pausado.
    pub loja_pausados: std::collections::HashSet<String>,
    /// O jogo da ficha tem versão mais nova na loja do Xbox: (instalada, nova).
    pub detail_atualizacao: Option<(String, String)>,
    /// A ficha aberta é de um jogo da conta Microsoft que tem arquivos no disco.
    pub detail_apagavel: bool,
    /// O "Apagar" da ficha foi apertado uma vez e espera a confirmação.
    pub apagar_armado: bool,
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
    /// Configurações → Som e movimento: animar mesmo com as animações do Windows desligadas.
    pub animations_always: bool,
    /// A animação de abertura (Ajustes › Som e movimento).
    pub abertura: bool,
    /// O estilo da notificação de conquista (Configurações → Notificações).
    pub notificacao: crate::toast_estilos::Estilo,
    /// De qual jogo da Steam a lista de conquistas na tela e. Zero quando a
    /// lista veio do Xbox.
    pub achievements_app: u32,
    /// Os nomes das conquistas ja obtidas na Steam, para a sincronizacao.
    pub steam_unlocked: Vec<String>,
    /// O que a sincronização com o Xbox destrancaria (calculado pelo serviço do Xbox).
    pub sync_plano: Option<crate::xbox::PlanoSync>,
    /// O `apiname` de cada uma, na mesma ordem (para o nome em inglês).
    pub steam_unlocked_ids: Vec<String>,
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
    /// As três proteções do Windows, lidas em segundo plano.
    pub seguranca: crate::seguranca::Estado,
    /// A linha de Segurança com a mudança armada (primeiro A), se houver.
    pub seguranca_armada: Option<usize>,
    /// A página de conquistas do menu rápido está esperando a lista.
    pub conquistas_lendo: bool,
    /// Por que a lista do menu rápido veio vazia (sem conta, sem appid…).
    pub conquistas_aviso: String,
    /// As conquistas do jogo aberto funcionam? `None`: verificando (ou sem jogo).
    pub conquistas_estado: Option<Result<(), String>>,
    /// O Run da conta abre a Tungsten escondida no login.
    pub inicia_com_windows: bool,
    /// O Tungsten no celular está ligado (Configurações > Celular).
    pub celular_ligado: bool,
    /// O endereço sem a chave e o código de 6 dígitos, para a tela de Configurações.
    pub celular_endereco: String,
    pub celular_codigo: String,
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
    /// Os Ajustes do jogo abertos por cima da ficha (save, RenoDX, conquistas).
    pub jogo_ajustes: bool,
    /// A linha em foco nos Ajustes (índice em `ajustes_linhas`).
    pub ajuste_linha: usize,
    /// A ficha aberta é de um jogo instalado (tem Ajustes).
    pub detail_ajustavel: bool,
    /// A API gráfica do jogo da ficha ("DX12"); vazio enquanto não se sabe.
    pub detail_api: String,
    /// O aviso do Windows que está por cima da tela agora (o título dele); vazio sem aviso.
    /// Com ele, a tela mostra a legenda do LB+RB que o fecha (ver `aviso.rs`).
    pub aviso_janela: String,
    /// O console escolhido na aba Clássicos (LT/RT); `None` mostra todos.
    pub console_classicos: Option<&'static str>,
    /// A lista de consoles aberta por cima da aba Clássicos (RT, LT ou clique na pílula).
    pub seletor_console: bool,
    /// O clique na pílula pede a lista: quem a monta é o laço, que tem a biblioteca.
    pub seletor_pedido: bool,
    /// As linhas da lista: o console (`None` é "Todos") e quantos jogos tem.
    pub seletor_lista: Vec<(Option<&'static str>, usize)>,
    pub seletor_sel: usize,
    /// O jogo aberto tem ReShade na pasta: o menu rápido oferece o overlay dele.
    pub overlay_jogo: bool,
    /// O tamanho da pasta do jogo da ficha ("59,3 GB"); vazio enquanto soma.
    pub detail_tamanho: String,
    /// O RenoDX do jogo da ficha, como o serviço respondeu.
    pub renodx: crate::renodx::Estado,
    /// Esperando resposta do serviço do RenoDX (consulta, instalar, remover).
    pub renodx_ocupado: bool,
    /// No menu, baixar pelo Real-Debrid (quando há conta e o link serve).
    pub download_via_debrid: bool,
    /// Os monitores ligados, para a seção Tela das Configurações.
    pub monitors: Vec<crate::monitors::Monitor>,
    /// Inclui telas conectadas por cabo, mas desativadas no Windows.
    pub monitor_choices: Vec<crate::monitors::Monitor>,
    /// A tela do console escolhida (caminho do monitor); vazia, a principal.
    pub monitor_id: String,
    /// Jogos sempre na tela do console.
    pub games_follow: bool,
    /// Jogos sempre em tela cheia, ocupando a tela inteira (`tela_cheia`).
    pub fullscreen_always: bool,
    pub games_background: bool,
    /// Overlay da Steam desligado (`steam_overlay`).
    pub steam_overlay_off: bool,
    /// Conquistas de repack e do Xbox também na Steam (`ponte_steam`).
    pub steam_bridge: bool,
    /// Os teclados, mouses e controles ligados, e a tela de cada um (`aparelhos`).
    pub aparelhos: Vec<crate::aparelhos::Aparelho>,
    pub aparelho_escolhas: crate::aparelhos::Escolhas,
    /// Colunas da grade no quadro atual. O movimento precisa delas para o
    /// anel de foco andar em linha e coluna; quem preenche é o laço.
    pub grid_columns: usize,
    /// Quantas fontes estão cadastradas, já na abertura — antes de o primeiro
    /// retrato chegar. Sem isso, o Catálogo dizia "vazio" enquanto lia as fontes.
    pub catalogue_sources: usize,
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
            console: Default::default(), console_previous: Screen::Library, voltar_console: None,
            home_games:[u32::MAX;6],home_count:0,home_installed:0,home_running:u32::MAX,
            home_feature:u32::MAX,home_info:None,home_hero:false,hero_slice:-1,hero_prev_slice:-1,
            media_index:0,media_count:0,media_has_trailer:false,media_ready:false,media_status:0,grid_preview:None,
            console_clock:String::new(),controle_bateria:None,controle_bateria_txt:String::new(),audio:Default::default(),capture:Default::default(),metrics:Default::default(),easyfps_on:false,easyfps_status:String::new(),easyfps:Default::default(),fans_choice:Default::default(),fans_view:Default::default(),
            bridge: Default::default(),
            bridge_auto: true,
            system: Default::default(),
            play_history: Default::default(),
            running_target: String::new(),
            running_name: String::new(),
            xbox_status: None,
            controller: Family::Xbox,
            controller_icons: Preference::Auto,
            controller_art: false,
            screen: Screen::Library,
            mode: Mode::All,
            query: String::new(),
            source_filter: 0,
            selected: 0,
            scroll: 0.0,
            wheel_rest: 0.0,
            foco_do_mouse: false,
            achievement_row: 0,
            achievement_rows_fit: std::cell::Cell::new(1),
            console_art: false,
            focus: Focus::Grid,
            gamertag: None,
            xbox_xuid: String::new(),
            xbox_contas: Vec::new(),
            xbox_conta_ativa: String::new(),
            loja_remover: String::new(),
            save_opcoes: Vec::new(),
            save_procurando: false,
            save_aviso: String::new(),
            save_nuvem_pendente: false,
            save_nuvem_andamento: None,
            save_escolha: 0,
            xbox_session: Default::default(),
            connecting: false,
            xbox_codigo: String::new(),
            xbox_link: String::new(),
            loja_conta: String::new(),
            loja_contas: Vec::new(),
            loja_ocupada: false,
            saves_lote: None,
            steam_conta: String::new(),
            steam_ocupada: false,
            status: String::new(),
            sources: Vec::new(),
            catalogue_status: String::new(),
            catalogue_working: false,
            sources_path: String::new(),
            detail: 0,
            detail_action: 0,
            social: Default::default(),
            recomp: Default::default(), recomp_sel: 0, recomp_aviso: false, recomp_ajustes: None, recomp_caminho: String::new(), recomp_pedido: None,
            recomp_filtro: String::new(), recomp_busca: String::new(), recomp_fatias: Default::default(),
            recomp_ofertas: Vec::new(), recomp_oferta: 0, recomp_baixar: false, recomp_esperando: Default::default(),
            party: Default::default(),
            perfil: Default::default(),
            mods: Default::default(),
            loja_pausados: Default::default(),
            detail_atualizacao: None,
            detail_apagavel: false,
            apagar_armado: false,
            achievements: Vec::new(),
            keyboard: None,
            source_draft: String::new(),
            source_submit: None,
            sound_on: true,
            animations_always: false,
            abertura: true,
            notificacao: Default::default(),
            achievements_app: 0,
            steam_unlocked: Vec::new(),
            sync_plano: None,
            steam_unlocked_ids: Vec::new(),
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
            seguranca: Default::default(),
            seguranca_armada: None,
            conquistas_lendo: false,
            conquistas_aviso: String::new(),
            conquistas_estado: None,
            inicia_com_windows: false,
            celular_ligado: false,
            celular_endereco: String::new(),
            celular_codigo: String::new(),
            detail_options: Vec::new(),
            detail_option: 0,
            detail_options_key: String::new(),
            detail_info: None,
            detail_appid: 0,
            detail_hero: false,
            detail_tab: 0,
            download_sheet: false,
            jogo_ajustes: false,
            ajuste_linha: 0,
            detail_ajustavel: false,
            detail_api: String::new(),
            aviso_janela: String::new(),
            console_classicos: None,
            seletor_console: false,
            seletor_pedido: false,
            seletor_lista: Vec::new(),
            seletor_sel: 0,
            overlay_jogo: false,
            detail_tamanho: String::new(),
            renodx: Default::default(),
            renodx_ocupado: false,
            download_via_debrid: false,
            monitors: Vec::new(),
            monitor_choices: Vec::new(),
            monitor_id: String::new(),
            games_follow: true,
            fullscreen_always: true,
            games_background: false,
            steam_overlay_off: false,
            steam_bridge: false,
            aparelhos: Vec::new(),
            aparelho_escolhas: Default::default(),
            grid_columns: 1,
            catalogue_sources: 0,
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
    crate::library_screen::grid(width, height, count)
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
    alvos_comecar(width, height);
    let typing = compose(&mut list, theme, atlas, fonts, library, visible, ui, width, height);
    let unit = (width / 1600.0).min(height / 900.0);
    /* UM AVISO DO WINDOWS ESTÁ POR CIMA DA TELA: a saída pelo controle é dita aqui, em
     * qualquer tela, numa cápsula no pé (o aviso fica no meio, e o alto é do relógio e
     * da conta). Sem ela a pessoa via o aviso e não tinha o que apertar. */
    if !ui.aviso_janela.is_empty() && ui.bridge.stage.is_none() {
        let fonte = atlas.font(fonts.sub);
        let s = |v: f32| v * unit;
        let nome = fonte.elide(&ui.aviso_janela, s(520.0));
        let texto = format!("[LB] + [RB]  Fechar aviso  ·  {nome}");
        // A largura das legendas de controle só se sabe desenhando: mede e desfaz.
        let prova = list.mark();
        let tw = list.prompt(fonte, ui, 0.0, 0.0, &texto, crate::glass::WHITE);
        list.truncate(prova);
        let (pw, ph) = (tw + s(56.0), s(58.0));
        let (px, py) = ((width - pw) * 0.5, height - ph - s(92.0));
        list.glow(px + pw * 0.5, py + ph * 0.5, pw * 0.6, ph * 1.4, alpha(crate::glass::INK, 0.85));
        list.bordered(px, py, pw, ph, alpha(crate::glass::INK, 0.92), alpha(crate::glass::WHITE, 0.60), s(1.5), ph * 0.5);
        list.prompt(fonte, ui, px + s(28.0), py + (ph - fonte.line_height) * 0.5, &texto, crate::glass::WHITE);
    }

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

    /* O LOGIN DO XBOX POR CIMA DE QUALQUER TELA: o botão de entrar existe na Home do
     * console e na biblioteca, e o código tem que aparecer onde a pessoa estiver. */
    if !ui.xbox_codigo.is_empty() {
        let s = crate::library_screen::frame(width, height).s;
        crate::library_screen::login_xbox(&mut list, atlas, fonts, ui, width, height, s, source_tint(3));
    }

    /* A CHAMADA DO WHATSAPP E A MENSAGEM NOVA, por cima de qualquer tela: quem liga
     * não espera a pessoa abrir a aba de amigos. */
    crate::social_screen::por_cima(&mut list, theme, atlas, fonts, ui, width, height);
    crate::party_screen::por_cima(&mut list, theme, atlas, fonts, ui, width, height);
    // O download do perfil, com a porcentagem, em qualquer tela.
    crate::perfil_screen::aviso_download(&mut list, theme, atlas, fonts, ui, width, height);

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
    if ui.screen == Screen::Social {
        crate::social_screen::draw(list, theme, atlas, fonts, ui, width, height);
        return true;
    }
    if ui.screen == Screen::Perfil {
        crate::perfil_screen::draw(list, theme, atlas, fonts, ui, width, height);
        return true;
    }
    if ui.screen == Screen::Mods {
        crate::mods_screen::draw(list, theme, atlas, fonts, ui, width, height);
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
            let start = list.mark();
            detail(
                list, theme, atlas, fonts, library, game, ui, width, height,
            );
            /* A FICHA NASCE DO QUE FOI CLICADO: a página inteira cresce a partir da capa
             * (ou do centro, vindo da Home), de 90% a 100%, acendendo, com a mesma curva de
             * mola, e um clarão curto no ponto do toque. É o "senti que cliquei": o estado
             * já mudou no quadro do A, e o movimento conta isso ao olho. */
            let m = &ui.motion;
            if m.screen_in.running() {
                let p = m.screen_in.spring(0.0, crate::motion::SCREEN_IN);
                let (ox, oy) = if m.voo.running() {
                    let r = m.voo_de;
                    (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
                } else {
                    (width * 0.5, height * 0.5)
                };
                list.scale_from(start, ox, oy, 0.90 + 0.10 * p);
                list.shift_fade(start, 0.0, 0.0, p.max(0.0));
                let flash = (1.0 - p).max(0.0);
                list.glow(ox, oy, width * 0.32, height * 0.40, alpha(crate::glass::WHITE, 0.22 * flash));
            }
            return false;
        }
    }

    if ui.screen == Screen::UiBridge {
        crate::glass::backdrop_with_art(list, width, height, source_tint(ui.source_filter), ui.source_filter as f32 / (SOURCES.len() - 1) as f32,
            if ui.console_art { 0.30 } else { 0.0 });
        bridge_screen(list, theme, atlas, fonts, ui, width, height);
        return true;
    }

    /* A FILA DE DOWNLOADS É ABA, COMO AS CONFIGURAÇÕES: a barra do alto fica,
     * porque é ela que diz onde a pessoa está e como voltar. */
    if ui.screen == Screen::Downloads {
        crate::library_screen::draw_downloads(list, theme, atlas, fonts, library, ui, width, height);
        return true;
    }

    crate::library_screen::draw_library(list, theme, atlas, fonts, library, visible, ui, width, height);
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
/// A marca da Steam num disco de diâmetro `d`: o anel grande, o braço e o pino.
///
/// DESENHADA COM CÍRCULOS porque a fonte de ícones do sistema não tem marca de loja
/// nenhuma, e trazer uma imagem para um desenho de vinte pixels seria uma textura a
/// mais na ficha. `cor` é o disco; `fundo`, o recorte (a cor de trás).
fn steam_mark(list: &mut QuadList, x: f32, y: f32, d: f32, cor: Color, fundo: Color) {
    let mut c = |cx: f32, cy: f32, r: f32, fill: Color| list.rect(x + (cx - r) * d, y + (cy - r) * d, r * 2.0 * d, r * 2.0 * d, fill, r * d);
    c(0.5, 0.5, 0.5, cor);
    // O braço, do anel grande até o pino, e a cauda que sai pela borda esquerda.
    for k in 0..=8 {
        let t = k as f32 / 8.0;
        c(crate::motion::mix(0.60, 0.36, t), crate::motion::mix(0.42, 0.66, t), 0.070, fundo);
        c(crate::motion::mix(0.34, 0.03, t), crate::motion::mix(0.67, 0.54, t), 0.062, fundo);
    }
    // O anel grande: aro escuro, miolo claro, centro escuro.
    c(0.645, 0.375, 0.200, fundo);
    c(0.645, 0.375, 0.140, cor);
    c(0.645, 0.375, 0.085, fundo);
    // O pino.
    c(0.345, 0.665, 0.130, fundo);
    c(0.345, 0.665, 0.070, cor);
}

/// O pôster da ficha (a capa, quando não há arte horizontal): a altura como fração da
/// tela e o topo em unidades de 1600. O voo da capa pousa neste mesmo retângulo.
const POSTER_H: f32 = 0.555;
const POSTER_Y: f32 = 104.0;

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
    // A cor de destaque é a da Home, para a ficha ser a mesma casa; a loja continua na
    // pílula do canto.
    let light = HOME_ACCENT;
    // Crescer no foco, afundar no toque: a mesma reação dos botões da Home.
    let pop = 1.04 - 0.07 * crate::motion::bump(ui.motion.press.linear(0.0, crate::motion::PRESS));
    let ink = crate::glass::INK;
    let white = crate::glass::WHITE;
    let text_c = crate::glass::TEXT;
    let soft = crate::glass::SOFT;
    let faint = crate::glass::FAINT;
    let info = ui.detail_info.as_ref();
    let micro = atlas.font(fonts.micro);
    let bold = atlas.font(fonts.chip_bold);
    let lead = atlas.font(fonts.chip);
    let icons = atlas.font(fonts.system_icons);
    let hero_font = atlas.font(fonts.hero_title);
    // Onde a ficha começa na lista: o menu de download a faz recuar.
    let page = list.mark();

    /* ---------------- arte de fundo ----------------
     * Com a arte horizontal da loja: ela cobre a tela e entra ampliada, assentando
     * (`HERO_IN`). Sem ela: a capa inteira, nítida, como um pôster à direita, sobre
     * ela mesma ampliada e escura — nunca esticada para caber. */
    let m = &ui.motion;
    let tp = m.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    let hero_p = if ui.detail_hero { m.hero_swap.ease(0.0, crate::motion::HERO_SWAP) } else { 0.0 };
    list.rect(0.0, 0.0, width, height, ink, 0.0);
    let art_h = height * 0.82;
    let slice = library.cover[game];
    let (from, to) = cover_colors(library.title(game));
    if hero_p < 1.0 {
        if slice >= 0 {
            // A tela inteira, e não só a metade direita: a leitura da esquerda já escurece
            // o lado do texto, e uma emenda no meio da tela aparecia como um degrau.
            list.cover_fill(0.0, 0.0, width, art_h, slice as u32, 0.0);
            list.rect(0.0, 0.0, width, art_h, alpha(ink, 0.66), 0.0);
        } else {
            list.ramp(0.0, 0.0, width, art_h, alpha(from, 0.0), alpha(to, 0.55), 0.0);
        }
        // O pôster: a capa inteira, com luz da cor dela por trás e sombra embaixo.
        let ph = height * POSTER_H;
        let pw = (ph * 2.0 / 3.0).round();
        let px = width - s(150.0) - pw;
        let py = s(POSTER_Y);
        // Enquanto a capa voa da grade, quem desenha o pôster é ela (no fim da ficha).
        // E sai com a página de conquistas, que precisa da largura toda.
        let fade = if m.voo.running() { 0.0 } else { (1.0 - hero_p) * (1.0 - tp) };
        let at = list.mark();
        list.glow(px + pw * 0.5, py + ph * 0.45, pw * 1.25, ph * 0.80, alpha(crate::motion::mix_color(from, to, 0.5), 0.55));
        list.glow(px + pw * 0.5, py + ph * 0.96, pw * 0.85, ph * 0.16, alpha(ink, 0.85));
        if slice >= 0 {
            list.cover(px, py, pw, ph, slice as u32, s(20.0));
        } else {
            list.ramp(px, py, pw, ph, from, to, s(20.0));
            let font = atlas.font(fonts.hero_title);
            let lines = font.wrap(library.title(game), pw - s(48.0), 3);
            let mut ty = py + ph - s(28.0) - font.line_height * lines.len() as f32;
            for line in &lines {
                list.text(font, px + s(24.0), ty, line, white);
                ty += font.line_height;
            }
        }
        list.glass(px, py, pw, ph, crate::glass::INK_CLEAR, alpha(white, 0.28), s(1.3), s(20.0));
        list.shift_fade(at, 0.0, 0.0, fade);
    }
    // A arte anterior sumindo e a deste jogo acendendo, cada uma na sua vaga.
    let _ = list.hero_art(ui, 0.0, 0.0, width, art_h, 1.0, 0.72, 0.0);
    // A galeria no palco: o trailer tocando (mudo, em laço) ou a captura escolhida, por
    // cima da arte. Cada item novo acende e assenta de um leve zoom.
    if ui.media_ready && ui.media_count > 0 {
        let p = m.media_in.ease(0.0, crate::motion::MEDIA_IN);
        let at = list.mark();
        list.media(0.0, 0.0, width, art_h, p, 0.70, 0.0);
        list.scale_from(at, width * 0.62, art_h * 0.42, 1.0 + 0.03 * (1.0 - p));
    }
    // Leitura: escuro sólido na faixa do texto, desvanecendo até o meio. A
    // emenda cai num pixel inteiro: no meio de um, as duas bordas suavizadas
    // somavam menos que o todo e sobrava uma linha clara.
    let split = (width * 0.14).round();
    list.rect(0.0, 0.0, split, art_h, alpha(ink, 0.94), 0.0);
    list.ramp(split, 0.0, (width * 0.56).round(), art_h, alpha(ink, 0.94), alpha(ink, 0.0), 0.0);
    // Um segundo véu, curto, só sob o texto: a arte clara não come as letras, e o
    // lado direito continua aceso.
    list.ramp(0.0, 0.0, (width * 0.50).round(), art_h, alpha(ink, 0.58), alpha(ink, 0.0), 0.0);
    // Base fundindo no preto, começando cedo: os cartões pousam sobre a arte apagando,
    // e não numa faixa preta separada.
    list.shade(0.0, art_h * 0.34, width, art_h * 0.66 + 1.0, ink, 0.0);
    list.rect(0.0, art_h, width, height - art_h, ink, 0.0);
    // A luz da casa, baixa e larga, atrás dos botões: dá chão à coluna.
    list.glow(width * 0.20, height * 0.70, width * 0.34, height * 0.26, alpha(light, 0.075));

    /* ---------------- topo ---------------- */
    let back_font = bold;
    let back_w = back_font.measure(" Voltar") + back_font.line_height * 1.2 + s(28.0);
    let back_h = s(44.0);
    list.glass(s(40.0), s(36.0), back_w, back_h, alpha(white, 0.06), alpha(white, 0.22), s(1.0), back_h * 0.5);
    list.prompt(back_font, ui, s(54.0), s(36.0) + (back_h - back_font.line_height) * 0.5, "[B] Voltar", text_c);
    /* A LOJA NO CANTO OPOSTO, com a marca dela quando é a Steam; à esquerda dela, o que
     * se sabe do jogo no disco: a API gráfica e o tamanho da pasta. Chegam depois da
     * ficha (são lidos do disco numa thread), e cada pílula só existe com o dado. */
    let store = source.label().to_uppercase();
    let (pill_y, pill_h) = (s(40.0), s(36.0));
    let marca = if source == Source::Steam { s(22.0) + s(9.0) } else { 0.0 };
    let store_w = micro.measure(&store) + s(30.0) + marca;
    let mut right = width - s(40.0);
    list.glass(right - store_w, pill_y, store_w, pill_h, alpha(light, 0.28), alpha(white, 0.35), s(1.0), pill_h * 0.5);
    if marca > 0.0 {
        steam_mark(list, right - store_w + s(12.0), pill_y + (pill_h - s(22.0)) * 0.5, s(22.0), white, crate::motion::mix_color(ink, light, 0.32));
    }
    list.text_centered_y(micro, right - store_w + s(15.0) + marca, pill_y, pill_h, &store, white);
    right -= store_w + s(10.0);
    if source != Source::Catalogue {
        for (glifo, texto) in [(crate::system_icons::MONITOR, ui.detail_api.as_str()), (crate::system_icons::FOLDER, ui.detail_tamanho.as_str())] {
            if texto.is_empty() { continue; }
            let w = micro.measure(texto) + s(30.0) + s(28.0);
            list.glass(right - w, pill_y, w, pill_h, alpha(ink, 0.50), alpha(white, 0.30), s(1.0), pill_h * 0.5);
            crate::settings_screen::symbol(list, icons, glifo, right - w + s(14.0), pill_y + (pill_h - s(20.0)) * 0.5, s(20.0), soft);
            list.text_centered_y(micro, right - w + s(14.0) + s(28.0), pill_y, pill_h, texto, white);
            right -= w + s(10.0);
        }
    }

    /* ---------------- coluna de texto ---------------- */
    let left = s(96.0);
    let column = s(760.0);
    let panel_top = height - s(256.0);
    let mut y = s(132.0);
    // Ainda vindo da loja: o lugar de cada coisa fica marcado, sem texto de espera.
    let loading = ui.detail_appid > 0 && info.is_none();
    let skeleton = |list: &mut QuadList, x: f32, y: f32, w: f32, line: f32| {
        list.rect(x, y + line * 0.22, w, line * 0.56, alpha(white, 0.075), line * 0.28);
    };
    let info_p = m.info_in.ease(0.0, crate::motion::INFO_IN);
    let rise = (1.0 - info_p) * s(12.0);

    // Quem fez e quando: discreto, acima do título.
    let at_eyebrow = list.mark();
    let eyebrow = match info {
        Some(i) => [i.developers.split(',').next().unwrap_or("").trim(), i.year.as_str()]
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| p.to_uppercase())
            .collect::<Vec<_>>()
            .join("   •   "),
        None => source.label().to_uppercase(),
    };
    if loading {
        skeleton(list, left, y, s(220.0), micro.line_height);
    } else {
        // O ponto aceso da Home, e o sobretítulo na cor de destaque.
        let dot_r = s(4.5);
        list.glow(left + dot_r, y + micro.line_height * 0.5, dot_r * 3.0, dot_r * 3.0, alpha(light, 0.7));
        list.rect(left, y + micro.line_height * 0.5 - dot_r, dot_r * 2.0, dot_r * 2.0, light, dot_r);
        list.tracked_text(micro, left + s(20.0), y, &micro.elide(&eyebrow, column - s(20.0)), light, s(4.0));
    }
    list.shift_fade(at_eyebrow, 0.0, rise, info_p);
    y += micro.line_height + s(10.0);

    // O título, grande. Duas linhas no máximo.
    let title = library.title(game).to_owned();
    let title_lines = hero_font.wrap(&title, column, 2);
    let title_cut = title_lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() < title.chars().count();
    for (n, line) in title_lines.iter().enumerate() {
        let shown = if title_cut && n + 1 == title_lines.len() { hero_font.elide(&format!("{line}…"), column) } else { line.clone() };
        // Uma sombra larga e mole por trás: o título lê sobre qualquer arte.
        let tw = hero_font.measure(&shown);
        list.glow(left + tw * 0.5, y + hero_font.line_height * 0.55, tw * 0.62 + s(40.0), hero_font.line_height * 0.62, alpha(ink, 0.60));
        list.text(hero_font, left - s(3.0), y, &shown, white);
        y += hero_font.line_height * 0.92;
    }
    y += s(12.0);
    // O risco de luz: aceso na ponta, apagando para a direita.
    list.glow(left + s(70.0), y + s(1.5), s(70.0), s(9.0), alpha(light, 0.30));
    list.ramp(left, y, s(180.0), s(3.0), light, alpha(light, 0.0), s(1.5));
    y += s(3.0) + s(22.0);
    /* A ABA DE CONQUISTAS VIRA PÁGINA: `tp` é a posição da lente das abas (0 visão geral,
     * 1 conquistas), na mola. Com ela a coluna de texto e os botões saem subindo e
     * apagando, e a barra de abas sobe até debaixo do título: o espaço vira das
     * conquistas, no mesmo gesto do LT/RT. */
    let title_bottom = y;
    let at_column = list.mark();

    // Gêneros e controle, como uma linha de ficha técnica.
    let at_info = list.mark();
    let mut facts: Vec<String> = Vec::new();
    if let Some(i) = info {
        if !i.genres.is_empty() { facts.push(i.genres.clone()); }
        match i.controller { 2 => facts.push("Controle total".into()), 1 => facts.push("Controle parcial".into()), _ => {} }
    }
    if facts.is_empty() {
        facts.push(match source {
            Source::Catalogue => "Disponível nas suas fontes".into(),
            Source::Xbox if library.target(game).starts_with(crate::xbox_loja::PREFIXO) => "Na sua conta Microsoft · o Tungsten baixa direto do Xbox".into(),
            Source::Xbox => "Instalado pelo Xbox".into(),
            Source::Steam => "Instalado pela Steam".into(),
            Source::Local => "Instalado localmente".into(),
            Source::Classics => "Clássico, pelo emulador configurado".into(),
            Source::Recomp => "Port recompilado a partir da sua cópia".into(),
        });
    }
    /* A FICHA TÉCNICA EM PÍLULAS: cada gênero é uma, o suporte a controle outra (acesa,
     * com o ícone). Antes era uma frase corrida com pontos no meio, que sumia sobre a
     * arte. */
    let chip_h = s(36.0);
    if loading {
        for (n, w) in [s(120.0), s(150.0), s(110.0)].into_iter().enumerate() {
            list.rect(left + n as f32 * s(160.0), y, w, chip_h, alpha(white, 0.075), chip_h * 0.5);
        }
    } else if let Some(i) = info.filter(|i| !i.genres.is_empty() || i.controller > 0) {
        let mut x = left;
        let limit = left + column;
        for genero in i.genres.split(['·', ',']).map(str::trim).filter(|g| !g.is_empty()).take(4) {
            let w = micro.measure(genero) + s(32.0);
            if x + w > limit { break; }
            list.glass(x, y, w, chip_h, alpha(white, 0.08), alpha(white, 0.24), s(1.0), chip_h * 0.5);
            list.text_centered_y(micro, x + s(16.0), y, chip_h, genero, text_c);
            x += w + s(10.0);
        }
        let controle = match i.controller { 2 => "Controle total", 1 => "Controle parcial", _ => "" };
        let w = micro.measure(controle) + s(32.0) + s(26.0);
        if !controle.is_empty() && x + w <= limit {
            list.glass(x, y, w, chip_h, alpha(light, 0.16), alpha(light, 0.55), s(1.0), chip_h * 0.5);
            crate::settings_screen::symbol(list, icons, crate::system_icons::GAME, x + s(14.0), y + (chip_h - s(20.0)) * 0.5, s(20.0), light);
            list.text_centered_y(micro, x + s(14.0) + s(28.0), y, chip_h, controle, crate::motion::mix_color(light, white, 0.55));
        }
    } else {
        // Sem ficha da loja: de onde o jogo vem, na mesma pílula das outras.
        let frase = micro.elide(&facts.join("   ·   "), column - s(32.0));
        let w = micro.measure(&frase) + s(32.0);
        list.glass(left, y, w, chip_h, alpha(white, 0.08), alpha(white, 0.24), s(1.0), chip_h * 0.5);
        list.text_centered_y(micro, left + s(16.0), y, chip_h, &frase, text_c);
    }
    y += chip_h + s(16.0);

    // Notas: Metacritic num quadrado sóbrio, avaliações em texto.
    if let Some(i) = info.filter(|i| i.metacritic > 0 || !i.reviews.is_empty()) {
        let row_h = s(34.0);
        let mut x = left;
        if i.metacritic > 0 {
            let tone = if i.metacritic >= 75 { rgb_of(0x66cc33) } else if i.metacritic >= 50 { rgb_of(0xffcc33) } else { rgb_of(0xff0000) };
            let score = i.metacritic.to_string();
            list.glow(x + row_h * 0.5, y + row_h * 0.5, row_h, row_h, alpha(tone, 0.35));
            list.rect(x, y, row_h, row_h, tone, s(9.0));
            list.text_centered_y(bold, x + (row_h - bold.measure(&score)) * 0.5, y, row_h, &score, ink);
            x += row_h + s(10.0);
            list.tracked_text(micro, x, y + (row_h - micro.line_height) * 0.5, "METACRITIC", soft, s(2.0));
            x += micro.measure("METACRITIC") + s(2.0) * 10.0 + s(22.0);
            if !i.reviews.is_empty() {
                list.rect(x, y + row_h * 0.2, s(1.0), row_h * 0.6, alpha(white, 0.22), 0.0);
                x += s(22.0);
            }
        }
        if !i.reviews.is_empty() {
            crate::settings_screen::symbol(list, icons, crate::system_icons::STAR, x, y + (row_h - s(20.0)) * 0.5, s(20.0), rgb_of(0xffcc33));
            x += s(28.0);
            list.text_centered_y(bold, x, y, row_h, &i.reviews, white);
            x += bold.measure(&i.reviews) + s(10.0);
            let rest = format!("{}% de {} na Steam", i.reviews_pct, thousands(i.reviews_total));
            list.text_centered_y(micro, x, y, row_h, &micro.elide(&rest, left + column - x), soft);
        }
        y += row_h + s(18.0);
    }

    /* OS BOTÕES TÊM LUGAR FIXO, ancorados embaixo: a informação que chega depois
     * preenche o espaço de cima e não empurra nada. Antes os botões pulavam. */
    let button_h = s(58.0);
    let y_buttons = panel_top - button_h - s(52.0);
    let dot = s(24.0);
    let y_state = y_buttons - dot - s(22.0);

    // A chamada: a descrição curta, em texto maior, o quanto couber.
    let room_lines = (((y_state - s(14.0) - y) / lead.line_height).floor().max(0.0) as usize).min(3);
    if loading {
        skeleton(list, left, y, column * 0.86, lead.line_height);
        if room_lines > 1 {
            skeleton(list, left, y + lead.line_height, column * 0.58, lead.line_height);
        }
    } else if let Some(desc) = info.map(|i| i.description.as_str()).filter(|d| !d.is_empty() && room_lines > 0) {
        let lines = lead.wrap(desc, column * 0.92, room_lines);
        let cut = lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() < desc.chars().count();
        for (n, line) in lines.iter().enumerate() {
            let shown = if cut && n + 1 == lines.len() { lead.elide(&format!("{line}…"), column * 0.92) } else { line.clone() };
            list.text(lead, left, y, &shown, crate::motion::mix_color(text_c, soft, 0.45));
            y += lead.line_height;
        }
    }
    list.shift_fade(at_info, 0.0, rise, info_p);
    y = y_state;

    // Estado: está na biblioteca, ou de onde dá para baixar.
    let installed = source != Source::Catalogue;
    let state = if installed {
        "Na sua biblioteca".to_string()
    } else {
        let sources: std::collections::BTreeSet<&str> = ui.detail_options.iter().map(|o| o.source.as_str()).collect();
        let n = ui.detail_options.len();
        format!("{n} {} em {} {}", if n == 1 { "opção" } else { "opções" }, sources.len(), if sources.len() == 1 { "fonte" } else { "fontes" })
    };
    {
        // Uma pílula de vidro com a marca dentro, no lugar do ponto solto com texto.
        let tom = if installed { rgb_of(0x4fc36b) } else { light };
        let (ph, pw) = (dot + s(12.0), dot + s(12.0) + s(10.0) + micro.measure(&state) + s(18.0));
        let py = y - s(6.0);
        list.glass(left, py, pw, ph, alpha(tom, 0.13), alpha(tom, 0.45), s(1.0), ph * 0.5);
        list.rect(left + s(6.0), py + s(6.0), dot, dot, tom, dot * 0.5);
        crate::settings_screen::symbol(list, icons, if installed { crate::system_icons::CHECK } else { crate::system_icons::DOWNLOAD }, left + s(11.0), py + s(11.0), dot - s(10.0), ink);
        list.text_centered_y(micro, left + s(6.0) + dot + s(10.0), py, ph, &state, crate::motion::mix_color(tom, white, 0.72));
    }

    /* ---------------- botões ----------------
     * Principal sólido, secundários só com contorno — como nas lojas dos
     * consoles. A ordem é a de `DetailAction::visible`. */
    let running = !ui.running_target.is_empty() && ui.running_target == library.target(game);
    let pela_loja = library.target(game).starts_with(crate::xbox_loja::PREFIXO);
    let baixando_loja = pela_loja && library.baixando.get(game).is_some_and(|&b| b <= 100);
    let pausado_loja = pela_loja && ui.loja_pausados.contains(&library.target(game)[crate::xbox_loja::PREFIXO.len()..]);
    // Um jogo da conta Steam que ainda não está instalado: quem baixa é o cliente Steam.
    let pela_steam = library.target(game).starts_with(crate::steam_loja::PREFIXO);
    let baixando_steam = pela_steam && library.baixando.get(game).is_some_and(|&b| b <= 100);
    // Um jogo da Steam já instalado que ela está atualizando: o botão segue "Jogar", com a barra.
    let atualizando_steam = source == Source::Steam && !pela_steam && library.baixando.get(game).is_some_and(|&b| b <= 100);
    /* UM JOGO DO CATÁLOGO NA FILA: a tarefa entra com o título da ficha (ver o
     * `Enfileirar` em main.rs), então é por ele que se acha. Verde (1) é pronta. */
    let fila_catalogo = (source == Source::Catalogue)
        .then(|| ui.downloads.iter().find(|d| d.cor != 1 && d.titulo.eq_ignore_ascii_case(library.title(game))))
        .flatten();
    let primary_label = if running { "Continuar jogo" } else { match source {
        Source::Catalogue if fila_catalogo.is_some_and(|d| d.cor == 0) => "Baixando…",
        Source::Catalogue => "Baixar",
        Source::Xbox if baixando_loja && pausado_loja => "Retomar",
        Source::Xbox if baixando_loja => "Pausar",
        Source::Xbox if pela_loja && library.baixando.get(game) == Some(&crate::library::INSTALADO) => "Jogar",
        Source::Xbox if pela_loja => "Baixar",
        Source::Steam if baixando_steam => "Baixando…",
        Source::Steam if pela_steam => "Baixar",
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
        "Retomar" => crate::system_icons::DOWNLOAD,
        "Pausar" => crate::system_icons::STOP,
        _ => crate::system_icons::PLAY,
    };
    let mut x = left;
    let primary_w = store_button(list, atlas, fonts, x, y_buttons, button_h, primary_glyph, primary_label, ui.detail_action == 0, true, light, scale, pop);
    // Para o mouse: cada botão da ficha recebe o foco, e o clique é o A nele.
    let ao_botao: fn(&mut UiState, usize) = |ui, i| ui.detail_action = i;
    list.alvo_foco(x, y_buttons, primary_w, button_h, ui.detail_action == 0, ao_botao, 0);
    // O download da conta Microsoft ou da Steam: a barra corre por baixo do próprio botão.
    let pct_loja = library.baixando.get(game).copied().filter(|_| baixando_loja || baixando_steam || atualizando_steam);
    let fracao_barra = pct_loja.map(|p| p as f32 / 100.0).or(fila_catalogo.map(|d| d.fracao.clamp(0.0, 1.0)));
    if let Some(fracao) = fracao_barra {
        // O trilho aparece desde o zero: é ele que diz "há um download aqui".
        let (bh, inset) = (s(6.0), s(14.0));
        let (bx, by, bw) = (x + inset, y_buttons + button_h - bh - s(7.0), primary_w - inset * 2.0);
        list.rect(bx, by, bw, bh, alpha(ink, 0.38), bh * 0.5);
        list.rect(bx, by, (bw * fracao).max(bh), bh, ink, bh * 0.5);
    }
    x += primary_w + s(14.0);
    let (fav_glyph, fav_label) = if library.favorite[game] {
        (crate::system_icons::HEART_FILL, "Favorito")
    } else {
        (crate::system_icons::HEART, "Favoritar")
    };
    let fav_w = store_button(list, atlas, fonts, x, y_buttons, button_h, fav_glyph, fav_label, ui.detail_action == 1, false, light, scale, pop);
    list.alvo_foco(x, y_buttons, fav_w, button_h, ui.detail_action == 1, ao_botao, 1);
    x += fav_w + s(14.0);
    let mut proximo = 2;
    // A versão nova de um jogo da conta Microsoft: o botão fica ao lado do principal.
    if ui.detail_atualizacao.is_some() {
        let w = store_button(list, atlas, fonts, x, y_buttons, button_h, crate::system_icons::DOWNLOAD, "Atualizar", ui.detail_action == proximo, false, light, scale, pop);
        list.alvo_foco(x, y_buttons, w, button_h, ui.detail_action == proximo, ao_botao, proximo);
        x += w + s(14.0);
        proximo += 1;
    }
    if ui.detail_apagavel {
        let rotulo = if ui.apagar_armado { "Apertar de novo para apagar" } else { "Apagar" };
        let apagar_w = store_button(list, atlas, fonts, x, y_buttons, button_h, crate::system_icons::CLOSE, rotulo, ui.detail_action == proximo, false, light, scale, pop);
        list.alvo_foco(x, y_buttons, apagar_w, button_h, ui.detail_action == proximo, ao_botao, proximo);
        x += apagar_w + s(14.0);
        proximo += 1;
    }
    // Os Ajustes do jogo instalado: de onde vem o save, o RenoDX e as conquistas.
    if ui.detail_ajustavel {
        let ajustes_w = store_button(list, atlas, fonts, x, y_buttons, button_h, crate::system_icons::SETTINGS, "Ajustes", ui.detail_action == proximo, false, light, scale, pop);
        list.alvo_foco(x, y_buttons, ajustes_w, button_h, ui.detail_action == proximo, ao_botao, proximo);
    }
    // Uma legenda curta sob os botões: o que o principal vai fazer.
    let caption = if let Some(pct) = pct_loja {
        // A etapa e a velocidade vêm da linha da tela de Downloads (a mesma tarefa).
        let linha = ui.downloads.iter().find(|d| d.alvo == library.target(game));
        let etapa = linha.map(|d| d.falta.as_str()).filter(|e| !e.is_empty());
        let velocidade = linha.map(|d| d.velocidade.as_str()).filter(|v| !v.is_empty());
        let mut legenda = match etapa {
            // Parado por um motivo (jogo aberto, fila pausada): o motivo é a legenda.
            Some(e) if (pela_steam || atualizando_steam) && e != "baixando" => {
                let mut e = e.to_string();
                if let Some(c) = e.get(..1).map(str::to_uppercase) { e.replace_range(..1, &c); }
                format!("{e} · {pct}%")
            }
            _ if atualizando_steam => format!("{} pela Steam · {pct}%", if linha.is_some_and(|d| d.rotulo == "PAUSADA") { "Atualização pausada" } else { "Atualizando" }),
            _ => format!("{} {} · {pct}%", if pausado_loja { "Pausado" } else { "Baixando" }, if pela_steam { "pela Steam" } else { "direto do Xbox" }),
        };
        if let Some(v) = velocidade {
            legenda.push_str(" · ");
            legenda.push_str(v);
        }
        legenda
    } else if let Some(d) = fila_catalogo {
        [d.rotulo.as_str(), d.percentual.as_str(), d.velocidade.as_str(), d.falta.as_str()]
            .iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ")
    } else if let Some((instalada, nova)) = &ui.detail_atualizacao {
        format!("Atualização disponível · {instalada} → {nova}")
    } else if pela_steam {
        "Na sua conta Steam · a Steam baixa e instala".to_string()
    } else if pela_loja && library.baixando.get(game) != Some(&crate::library::INSTALADO) {
        "Na sua conta Microsoft · ainda não baixado".to_string()
    } else if installed {
        match ui.play_history.get(library.target(game)) {
            Some(p) => format!("Última vez: {} · {} {}", p.label, p.sessions, if p.sessions == 1 { "sessão" } else { "sessões" }),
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

    /* ---------------- galeria ----------------
     * Uma cápsula à direita, na linha dos botões: o que está no palco (o trailer ou a
     * imagem N), a posição e os ombros que andam; embaixo, um ponto por item, com o
     * atual aceso e esticado. */
    if ui.media_count > 0 {
        let at = list.mark();
        let cap_h = s(52.0);
        let trailer_now = ui.media_has_trailer && ui.media_index == 0;
        let label = match ui.media_status {
            1 if !ui.media_ready => if trailer_now { "Carregando o trailer…".to_string() } else { "Carregando a imagem…".to_string() },
            3 => "Mídia indisponível".to_string(),
            _ if trailer_now => "Trailer".to_string(),
            _ => format!("Imagem {}", ui.media_index + 1 - ui.media_has_trailer as usize),
        };
        let count = format!("{} / {}", ui.media_index + 1, ui.media_count);
        let glyph = if trailer_now { crate::system_icons::PLAY } else { crate::system_icons::MONITOR };
        let icon_w = s(22.0);
        // A largura das legendas de controle só se sabe desenhando: mede e desfaz.
        let probe = list.mark();
        let lb_w = list.prompt(micro, ui, 0.0, 0.0, "[LB]", white);
        let rb_w = list.prompt(micro, ui, 0.0, 0.0, "[RB]", white);
        list.truncate(probe);
        let cap_w = s(18.0) + lb_w + s(16.0) + icon_w + s(12.0) + bold.measure(&label) + s(18.0) + micro.measure(&count) + s(16.0) + rb_w + s(18.0);
        let cap_x = width - s(96.0) - cap_w;
        let cap_y = y_buttons + (button_h - cap_h) * 0.5;
        list.glass(cap_x, cap_y, cap_w, cap_h, alpha(ink, 0.55), alpha(white, 0.22), s(1.2), cap_h * 0.5);
        let mut px = cap_x + s(18.0);
        px += list.prompt(micro, ui, px, cap_y + (cap_h - micro.line_height) * 0.5, "[LB]", white) + s(16.0);
        crate::settings_screen::symbol(list, icons, glyph, px, cap_y + (cap_h - icon_w) * 0.5, icon_w, if trailer_now { light } else { white });
        px += icon_w + s(12.0);
        list.text_centered_y(bold, px, cap_y, cap_h, &label, white);
        px += bold.measure(&label) + s(18.0);
        list.text_centered_y(micro, px, cap_y, cap_h, &count, soft);
        px += micro.measure(&count) + s(16.0);
        list.prompt(micro, ui, px, cap_y + (cap_h - micro.line_height) * 0.5, "[RB]", white);
        // Os pontos: no máximo dezesseis, o atual aceso e mais largo.
        let n = ui.media_count.min(16);
        let dot_h = s(6.0);
        let gap = s(8.0);
        let on_w = s(26.0);
        let dots_w = (n.saturating_sub(1)) as f32 * (dot_h + gap) + on_w;
        let mut dx = cap_x + cap_w - dots_w;
        let dy = cap_y + cap_h + s(14.0);
        for k in 0..n {
            let on = k == ui.media_index.min(15);
            let w = if on { on_w } else { dot_h };
            list.rect(dx, dy, w, dot_h, if on { light } else { alpha(white, 0.35) }, dot_h * 0.5);
            dx += w + gap;
        }
        let p = m.info_in.ease(0.0, crate::motion::INFO_IN);
        list.shift_fade(at, 0.0, 0.0, p);
    }
    // A coluna de texto, os botões e a galeria saem com a página de conquistas.
    if tp >= 0.999 {
        list.truncate(at_column);
    } else if tp > 0.0 {
        list.shift_fade(at_column, 0.0, -tp * s(36.0), 1.0 - tp);
    }
    // Sobre a arte, um véu mais escuro na página de conquistas: os cartões leem melhor.
    if tp > 0.0 {
        list.rect(0.0, title_bottom - s(6.0), width, height - title_bottom + s(6.0), alpha(ink, 0.55 * tp), 0.0);
    }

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
    /* AS ABAS: uma lâmina de vidro com a lente da cor da loja deslizando entre elas,
     * como as abas da biblioteca. O conteúdo troca deslizando para o lado da aba nova. */
    // A barra desliza (na mola) do pé da ficha até debaixo do título.
    let tab_y = crate::motion::mix(panel_top - s(2.0), title_bottom + s(4.0), tp);
    let tab_h = s(50.0);
    let glyph = s(20.0);
    let pad = s(22.0);
    let widths: Vec<f32> = tabs.iter().map(|l| pad * 2.0 + glyph + s(10.0) + bold.measure(l)).collect();
    let inner = s(5.0);
    let bar_w = widths.iter().sum::<f32>() + inner * 2.0;
    crate::glass::panel(list, left, tab_y, bar_w, tab_h, tab_h * 0.5, scale);
    let at_tab = m.detail_tab.get(ui.detail_tab as f32).clamp(0.0, (tabs.len() - 1) as f32);
    let starts: Vec<f32> = widths.iter().scan(left + inner, |x, w| { let here = *x; *x += w; Some(here) }).collect();
    let i0 = at_tab.floor() as usize;
    let i1 = (i0 + 1).min(tabs.len() - 1);
    let f = at_tab - i0 as f32;
    let lens_x = crate::motion::mix(starts[i0], starts[i1], f);
    let lens_w = crate::motion::mix(widths[i0], widths[i1], f);
    let lens_h = tab_h - inner * 2.0;
    // Líquida: estica no caminho e afina, e volta ao tamanho quando chega.
    let (sx, sy) = crate::motion::stretch(ui.detail_tab as f32 - at_tab);
    let (lens_x, lens_w) = (lens_x - lens_w * (sx - 1.0) * 0.5, lens_w * sx);
    let (lens_dy, lens_h) = (lens_h * (1.0 - sy) * 0.5, lens_h * sy);
    // A lente branca da Home: as letras sob ela escurecem.
    list.glow(lens_x + lens_w * 0.5, tab_y + inner + lens_dy + lens_h * 0.5, lens_w * 0.7, lens_h * 1.3, alpha(white, 0.14));
    list.glass(lens_x, tab_y + inner + lens_dy, lens_w, lens_h, alpha(white, 0.96), white, 1.2 * scale, lens_h * 0.5);
    for (n, label) in tabs.iter().enumerate() {
        list.alvo_agir(starts[n], tab_y, widths[n], tab_h, |ui, i| { ui.detail_tab = i; ui.achievement_row = 0; }, n);
        let lit = (1.0 - (n as f32 - at_tab).abs()).clamp(0.0, 1.0);
        let color = crate::motion::mix_color(soft, ink, lit);
        let gx = starts[n] + pad;
        let mark = if n == 0 { crate::system_icons::APPS } else { crate::system_icons::CHECK };
        crate::settings_screen::symbol(list, icons, mark, gx, tab_y + (tab_h - glyph) * 0.5, glyph, color);
        list.text_centered_y(bold, gx + glyph + s(10.0), tab_y, tab_h, label, color);
    }
    list.prompt(micro, ui, width - s(96.0) - s(150.0), tab_y + (tab_h - micro.line_height) * 0.5, "[LT] [RT] Abas", faint);

    let area_y = tab_y + tab_h + s(18.0);
    let area_h = height - area_y - s(24.0);
    let area_w = width - left * 2.0;
    let at_area = list.mark();
    match ui.detail_tab {
        0 => overview_cards(list, theme, atlas, fonts, library, game, ui, left, area_y, area_w, area_h, light, scale),
        _ => detail_achievements(list, theme, atlas, fonts, ui, installed, left, area_y, area_w, area_h, light, scale),
    }
    let aba_p = m.aba_in.ease(0.0, crate::motion::ABA_IN);
    list.shift_fade(at_area, m.aba_dir * (1.0 - aba_p) * s(48.0), rise, info_p * aba_p);

    /* ---------------- menu de download ----------------
     * Abre por cima da ficha, que recua um pouco — a profundidade de um menu
     * de console. Fechando, termina de sumir sem segurar a entrada. */
    let motion = &ui.motion;
    let open = if ui.download_sheet || ui.jogo_ajustes {
        motion.sheet_in.ease(0.0, crate::motion::SHEET_IN)
    } else if motion.sheet_out.running() {
        1.0 - motion.sheet_out.linear(0.0, crate::motion::SHEET_OUT)
    } else {
        0.0
    };
    /* A CAPA VOANDO: sai do lugar dela na grade e pousa no pôster. Com a arte grande
     * da loja já na tela, ela some no fim do voo em vez de pousar. */
    if motion.voo.running() {
        let p = motion.voo.ease(0.0, crate::motion::VOO);
        let ph = height * POSTER_H;
        let pw = (ph * 2.0 / 3.0).round();
        let alvo = [width - s(150.0) - pw, s(POSTER_Y), pw, ph];
        let de = motion.voo_de;
        let r: [f32; 4] = std::array::from_fn(|k| crate::motion::mix(de[k], alvo[k], p));
        let some = if ui.detail_hero { 1.0 - ((p - 0.6) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
        let at = list.mark();
        list.glow(r[0] + r[2] * 0.5, r[1] + r[3] * 0.62, r[2] * 0.85, r[3] * 0.62, alpha(ink, 0.70));
        if library.cover[game] >= 0 {
            list.cover(r[0], r[1], r[2], r[3], library.cover[game] as u32, crate::motion::mix(s(14.0), s(20.0), p));
        } else {
            let (from, to) = cover_colors(library.title(game));
            list.ramp(r[0], r[1], r[2], r[3], from, to, crate::motion::mix(s(14.0), s(20.0), p));
        }
        list.glass(r[0], r[1], r[2], r[3], crate::glass::INK_CLEAR, alpha(white, 0.28), s(1.3), crate::motion::mix(s(14.0), s(20.0), p));
        list.shift_fade(at, 0.0, 0.0, some);
    }

    if open > 0.0 && installed && ui.jogo_ajustes {
        list.scale_from(page, width * 0.5, height * 0.5, 1.0 - 0.025 * open);
        ajustes_sheet(list, atlas, fonts, library, game, ui, width, height, light, scale, open);
    } else if open > 0.0 && !installed {
        list.scale_from(page, width * 0.5, height * 0.5, 1.0 - 0.025 * open);
        download_sheet(list, atlas, fonts, library, game, ui, width, height, light, scale, open);
    }
}

/// O texto de uma linha dos Ajustes: (título, detalhe, ícone, marcada).
pub fn ajuste_texto(ui: &UiState, linha: AjusteLinha) -> (String, String, char, Option<bool>) {
    use crate::system_icons as ic;
    match linha {
        AjusteLinha::Save(i) => {
            let rotulo = ui.save_opcoes.get(i).cloned().unwrap_or_default();
            let detalhe = if i == ui.save_escolha { "O jogo abre com este save".to_string() } else { "Aperte A para o jogo abrir com este save".to_string() };
            (rotulo, detalhe, ic::FOLDER, Some(i == ui.save_escolha))
        }
        AjusteLinha::SemSave if ui.save_procurando => (
            "Procurando os saves…".into(),
            "No PC, na Steam, na nuvem do Xbox e nas pastas dos emuladores dos repacks".into(),
            ic::SEARCH,
            None,
        ),
        AjusteLinha::SemSave => (
            "Nenhum save encontrado".into(),
            "Procurei no PC, na Steam, na nuvem do Xbox e nas pastas dos emuladores dos repacks".into(),
            ic::FOLDER,
            None,
        ),
        AjusteLinha::AvisoXbox => {
            // Com o Xbox na lista, o aviso é sobre a cópia (a nuvem não respondeu); sem ele, é o motivo da falta.
            let na_lista = ui.save_opcoes.iter().any(|o| o.starts_with("Xbox"));
            let titulo = if na_lista { "Nuvem do Xbox não conferida" } else { "Sem save do Xbox para escolher" };
            let mut detalhe = ui.save_aviso.clone();
            if let Some(c) = detalhe.chars().next() { detalhe = c.to_uppercase().collect::<String>() + &detalhe[c.len_utf8()..]; }
            (titulo.into(), detalhe, if na_lista { ic::REFRESH } else { ic::CLOSE }, None)
        }
        AjusteLinha::XboxConsultando if ui.save_nuvem_andamento.is_some_and(|(_, total)| total > 0) => {
            let (feito, total) = ui.save_nuvem_andamento.unwrap_or_default();
            let mb = |b: u64| format!("{:.1}", b as f64 / 1_048_576.0).replace('.', ",");
            (
                format!("Baixando o save do Xbox… {:.0}%", feito as f64 * 100.0 / total as f64),
                format!("{} de {} MB · só o que mudou na nuvem vem pela rede", mb(feito.min(total)), mb(total)),
                ic::DOWNLOAD,
                None,
            )
        }
        AjusteLinha::XboxConsultando => (
            "Consultando a nuvem do Xbox…".into(),
            "O que há neste PC já está na lista; o save do Xbox entra ou se atualiza quando a nuvem responder".into(),
            ic::SEARCH,
            None,
        ),
        AjusteLinha::RenoDx => {
            let r = &ui.renodx;
            let consultado = !r.alvo.is_empty();
            let mod_nome = r.mod_nome.clone().unwrap_or_default();
            let tipo = match r.tipo {
                Some(crate::renodx::Tipo::Unreal) => " · mod genérico de Unreal",
                Some(crate::renodx::Tipo::Unity) => " · mod genérico de Unity",
                _ => "",
            };
            let estado_wiki = if r.funciona { "" } else { " · em andamento na wiki" };
            if ui.renodx_ocupado && consultado {
                (if r.instalado { "Removendo o RenoDX…" } else { "Instalando o RenoDX…" }.into(), "Baixando e conferindo o ReShade e o mod".into(), ic::DOWNLOAD, None)
            } else if !consultado {
                ("RenoDX".into(), "Procurando o mod deste jogo…".into(), ic::SEARCH, None)
            } else if r.instalado {
                ("Remover RenoDX".into(), format!("{mod_nome}{tipo} · instalado · no jogo, Home abre o menu"), ic::CLOSE, None)
            } else if r.mod_nome.is_some() && !r.direto {
                ("RenoDX".into(), format!("{mod_nome}: só pela página do autor{}", r.pagina.as_deref().map(|p| format!(" ({p})")).unwrap_or_default()), ic::LINK, None)
            } else if r.mod_nome.is_some() && r.exe.is_some() {
                ("Instalar RenoDX".into(), format!("HDR de verdade · {mod_nome}{tipo}{estado_wiki}"), ic::DOWNLOAD, None)
            } else {
                ("RenoDX".into(), if r.aviso.is_empty() { "Indisponível para este jogo".into() } else { r.aviso.clone() }, ic::MONITOR, None)
            }
        }
        AjusteLinha::Mods => (
            "Nexus Mods".into(),
            "Ver, buscar e instalar mods deste jogo".into(),
            ic::APPS,
            None,
        ),
        AjusteLinha::SyncXbox => (
            match ui.sync_plano {
                Some(p) if p.destrancar > 0 => format!("Destrancar {} conquistas no Xbox (+{} G)", p.destrancar, p.gamerscore),
                _ => "Sincronizar conquistas com o Xbox".into(),
            },
            match ui.sync_plano {
                Some(p) if p.destrancar > 0 => format!("{} já estão no Xbox · {} sem par · não dá para desfazer", p.ja, p.sem_par),
                Some(p) => format!("Nada a destrancar: {} já estão no Xbox · {} sem par", p.ja, p.sem_par),
                None => format!("Contando o que destranca das {} obtidas na Steam…", ui.steam_unlocked.len()),
            },
            ic::REFRESH,
            None,
        ),
    }
}

fn ajustes_sheet(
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
    let title_font = atlas.font(fonts.brand);
    let icons = atlas.font(fonts.system_icons);

    list.rect(0.0, 0.0, width, height, alpha(ink, 0.74 * open), 0.0);

    let linhas = ajustes_linhas(ui);
    // Uma etiqueta antes de cada grupo (SAVE, RENODX, CONQUISTAS).
    let grupo = |l: &AjusteLinha| match l { AjusteLinha::Save(_) | AjusteLinha::SemSave | AjusteLinha::AvisoXbox | AjusteLinha::XboxConsultando => 0, AjusteLinha::RenoDx => 1, AjusteLinha::Mods => 3, AjusteLinha::SyncXbox => 2 };
    let grupos = { let mut g: Vec<u8> = linhas.iter().map(grupo).collect(); g.dedup(); g.len() };
    let pw = s(1000.0).min(width - s(96.0));
    let side = s(36.0);
    let head_h = s(150.0);
    let label_h = micro.line_height + s(14.0);
    let row_h = s(76.0);
    let pitch = row_h + s(8.0);
    let foot_h = s(70.0);
    let ph = head_h + grupos as f32 * (label_h + s(10.0)) + linhas.len() as f32 * pitch + foot_h;
    let px = ((width - pw) * 0.5).round();
    let py = ((height - ph) * 0.5).round().max(s(24.0));
    let radius = s(24.0);
    let body_c: Color = [0.055, 0.063, 0.086, 0.985];
    let lx = px + side;
    let lw = pw - side * 2.0;
    let mark = list.mark();

    list.rect(px, py, pw, ph, body_c, radius);
    if ui.detail_hero {
        list.hero(px, py, pw, head_h, 1.0, 0.72, radius, ui.hero_slice);
        list.ramp(px, py, pw * 0.78, head_h, alpha(body_c, 0.94), alpha(body_c, 0.0), radius);
        list.shade(px, py + head_h * 0.30, pw, head_h * 0.70 + 1.0, body_c, radius);
    } else {
        list.ramp(px, py, pw, head_h, alpha(light, 0.20), alpha(light, 0.0), radius);
    }
    list.bordered(px, py, pw, ph, TRANSPARENT, alpha(white, 0.14), s(1.0), radius);
    list.tracked_text(micro, lx, py + s(36.0), "AJUSTES DO JOGO", light, s(4.0));
    let at = list.mark();
    let close_w = list.prompt(micro, ui, 0.0, py + s(36.0), "[B] Fechar", soft);
    list.shift_fade(at, lx + lw - close_w, 0.0, 1.0);
    list.text(title_font, lx, py + s(66.0), &title_font.elide(library.title(game), lw), white);

    let mut yy = py + head_h;
    let mut ultimo_grupo = 255u8;
    let foco = ui.motion.sheet_row.get(ui.ajuste_linha as f32);
    let mut tops = Vec::with_capacity(linhas.len());
    for (i, l) in linhas.iter().enumerate() {
        let g = grupo(l);
        if g != ultimo_grupo {
            ultimo_grupo = g;
            let nome = match g { 0 => "SAVE", 1 => "RENODX · HDR", 3 => "MODS", _ => "CONQUISTAS" };
            list.tracked_text(micro, lx, yy + s(6.0), nome, faint, s(3.0));
            yy += label_h + s(10.0);
        }
        tops.push(yy);
        let (titulo, detalhe, glifo, marcada) = ajuste_texto(ui, *l);
        let focada = i == ui.ajuste_linha;
        list.alvo_foco(lx, yy, lw, row_h, focada, |ui, i| ui.ajuste_linha = i, i);
        list.rect(lx, yy, lw, row_h, alpha(white, if focada { 0.10 } else { 0.035 }), s(14.0));
        let tile = s(44.0);
        let ty = yy + (row_h - tile) * 0.5;
        list.rect(lx + s(14.0), ty, tile, tile, alpha(light, 0.18), s(12.0));
        crate::settings_screen::symbol(list, icons, glifo, lx + s(14.0) + s(10.0), ty + s(10.0), tile - s(20.0), text_c);
        let nx = lx + s(14.0) + tile + s(18.0);
        let nw = lw - (nx - lx) - s(70.0);
        let bloco = bold.line_height + s(4.0) + micro.line_height;
        let by = yy + (row_h - bloco) * 0.5;
        list.text(bold, nx, by, &bold.elide(&titulo, nw), if focada { white } else { text_c });
        list.text(micro, nx, by + bold.line_height + s(4.0), &micro.elide(&detalhe, nw), soft);
        // A barra do download do save do Xbox, no pé da linha.
        if let (AjusteLinha::XboxConsultando, Some((feito, total))) = (l, ui.save_nuvem_andamento.filter(|a| a.1 > 0)) {
            let (bh, bw) = (s(4.0), lw - (nx - lx) - s(20.0));
            let bary = yy + row_h - s(9.0);
            list.rect(nx, bary, bw, bh, alpha(white, 0.10), bh * 0.5);
            let k = (feito as f32 / total as f32).clamp(0.0, 1.0);
            if k > 0.0 { list.rect(nx, bary, (bw * k).max(bh), bh, light, bh * 0.5); }
        }
        if let Some(on) = marcada {
            let r = s(26.0);
            let cx = lx + lw - s(20.0) - r;
            let cy = yy + (row_h - r) * 0.5;
            list.bordered(cx, cy, r, r, if on { alpha(light, 0.92) } else { TRANSPARENT }, if on { light } else { soft }, s(1.6), r * 0.5);
            if on { crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, cx + s(5.0), cy + s(5.0), r - s(10.0), ink); }
        }
        yy += pitch;
    }
    // A moldura de foco desliza entre as linhas (inclusive por cima das etiquetas).
    if !tops.is_empty() {
        let k = foco.clamp(0.0, (tops.len() - 1) as f32);
        let (a, b) = (k.floor() as usize, k.ceil() as usize);
        let fy = tops[a] + (tops[b] - tops[a]) * (k - a as f32);
        list.bordered(lx, fy, lw, row_h, TRANSPARENT, alpha(white, 0.92), s(2.0), s(14.0));
    }
    let at = list.mark();
    list.prompt(micro, ui, lx, py + ph - foot_h + s(22.0), "[A] Escolher     [DPAD] Navegar     [B] Voltar à ficha", faint);
    list.shift_fade(at, 0.0, 0.0, 1.0);

    let k = 0.965 + 0.035 * open;
    let dy = (1.0 - open) * s(28.0);
    list.scale_from(mark, px + pw * 0.5, py + ph * 0.5, k);
    list.shift_fade(mark, 0.0, dy, open);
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
    pop: f32,
) -> f32 {
    /* O BOTÃO DA HOME: uma pílula. Em repouso é vidro (o principal, tingido da cor de
     * destaque); no foco vira branco sólido com texto escuro e luz por baixo, cresce um
     * pouco (`pop`) e afunda no toque, como um botão de console. */
    let font = atlas.font(fonts.chip_bold);
    let icon = h * 0.40;
    let gap = h * 0.24;
    let pad = h * 0.52;
    let w = (pad * 2.0 + icon + gap + font.measure(label)).max(if primary { h * 4.2 } else { h * 3.0 });
    let radius = h * 0.5;
    let white = crate::glass::WHITE;
    let at = list.mark();
    let ink = if focused {
        list.glow(x + w * 0.5, y + h * 0.62, w * 0.62, h * 1.1, alpha(light, 0.40));
        list.glass(x, y, w, h, alpha(white, 0.97), white, 1.2 * scale, radius);
        crate::glass::INK
    } else if primary {
        list.glass(x, y, w, h, alpha(light, 0.30), alpha(crate::motion::mix_color(light, white, 0.5), 0.75), 1.3 * scale, radius);
        white
    } else {
        list.glass(x, y, w, h, alpha(white, 0.08), alpha(white, 0.30), 1.2 * scale, radius);
        white
    };
    let content = icon + gap + font.measure(label);
    let cx = x + (w - content) * 0.5;
    crate::settings_screen::symbol(list, atlas.font(fonts.system_icons), glyph, cx, y + (h - icon) * 0.5, icon, ink);
    list.text_centered_y(font, cx + icon + gap, y, h, label, ink);
    if focused {
        list.scale_from(at, x + w * 0.5, y + h * 0.5, pop);
    }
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
    let bold = atlas.font(fonts.micro_bold);
    let value_font = atlas.font(fonts.empty_title);
    let body = atlas.font(fonts.sub);
    let icons = atlas.font(fonts.system_icons);
    let info = ui.detail_info.as_ref();
    let installed = library.source[game] != Source::Catalogue;
    let source = library.source[game];
    let (white, soft) = (crate::glass::WHITE, crate::glass::SOFT);
    // Uma cor por assunto: o olho acha o cartão antes de ler o rótulo.
    let azul = rgb_of(0x5aa9ff);
    let violeta = rgb_of(0xb490ff);
    let ambar = rgb_of(0xffc65c);
    // (ícone, cor, rótulo, valor, linha de baixo, progresso 0..1 ou negativo).
    let mut cards: Vec<(char, Color, &str, String, String, f32)> = Vec::new();
    if installed {
        let minutes = library.minutes[game];
        let valor = if minutes >= 60 { format!("{} h", minutes / 60) } else { format!("{minutes} min") };
        let baixo = match ui.play_history.get(library.target(game)) {
            Some(p) => format!("{} · {} {}", p.label, p.sessions, if p.sessions == 1 { "sessão" } else { "sessões" }),
            None if minutes == 0 => "Ainda não jogado".into(),
            None => "Tempo de jogo".into(),
        };
        cards.push((crate::system_icons::GAME, light, "Sua jornada", valor, baixo, -1.0));
    } else if !ui.detail_options.is_empty() {
        // De onde dá para baixar: quantas fontes, e quais.
        let mut names: Vec<&str> = Vec::new();
        for option in &ui.detail_options {
            if !names.contains(&option.source.as_str()) {
                names.push(&option.source);
            }
        }
        let value = format!("{} {}", names.len(), if names.len() == 1 { "fonte" } else { "fontes" });
        cards.push((crate::system_icons::DOWNLOAD, light, "Disponível em", value, names.join(", "), -1.0));
    }
    /* VÁRIOS NÚMEROS LADO A LADO NO MESMO CARTÃO: o tempo para zerar (história, com
     * extras, 100%) e o Metacritic (crítica e usuários). (rótulo do cartão, colunas de
     * (valor, legenda, cor), selo do cabeçalho). */
    let mut colunas_de: Vec<(&str, Vec<(String, String, Color)>, String)> = Vec::new();
    let tom_da_nota = |n: u32| if n >= 75 { rgb_of(0x66cc33) } else if n >= 50 { rgb_of(0xffcc33) } else { rgb_of(0xff5544) };
    if let Some(i) = info {
        // Quanto tempo leva para terminar, do HowLongToBeat.
        if !i.hltb.is_empty() {
            cards.push((crate::system_icons::CLOCK, azul, "Tempo para zerar", String::new(), String::new(), -1.0));
            colunas_de.push(("Tempo para zerar", i.hltb.iter().map(|(rotulo, duracao)| (duracao.clone(), rotulo.clone(), white)).collect(), "HLTB".into()));
        }
        if i.metacritic > 0 {
            let tom = tom_da_nota(i.metacritic as u32);
            let criticas = if i.meta_criticas > 0 { format!("{} críticas", i.meta_criticas) } else { "Crítica".to_string() };
            if i.meta_usuarios > 0 {
                // A nota da crítica e a dos usuários (de 0 a 10), cada uma na sua cor.
                let u = i.meta_usuarios as u32;
                cards.push((crate::system_icons::STAR, tom, "Metacritic", String::new(), String::new(), -1.0));
                colunas_de.push(("Metacritic", vec![
                    (i.metacritic.to_string(), criticas, tom),
                    (format!("{},{}", u / 10, u % 10), format!("{} notas", thousands(i.meta_avaliacoes)), tom_da_nota(u)),
                ], if i.meta_must { "Must-play".into() } else { i.meta_frase.clone() }));
            } else {
                let baixo = if !i.meta_frase.is_empty() { i.meta_frase.clone() } else if i.meta_criticas > 0 { criticas } else { "Nota da crítica".into() };
                cards.push((crate::system_icons::STAR, tom, "Metacritic", i.metacritic.to_string(), baixo, i.metacritic as f32 / 100.0));
            }
        }
        if !i.reviews.is_empty() {
            cards.push((crate::system_icons::PEOPLE, azul, "Jogadores na Steam", format!("{}%", i.reviews_pct), i.reviews.clone(), i.reviews_pct as f32 / 100.0));
        }
        if !i.developers.is_empty() {
            let by = if i.publishers.is_empty() || i.publishers == i.developers { "Desenvolvimento e distribuição".to_string() } else { format!("Distribuição: {}", i.publishers) };
            cards.push((crate::system_icons::APPS, violeta, "Estúdio", i.developers.clone(), by, -1.0));
        }
        if !i.release.is_empty() || !i.year.is_empty() {
            let (valor, baixo) = if i.release.is_empty() { (i.year.clone(), "Ano de lançamento".to_string()) } else { (i.release.clone(), "Data de lançamento".to_string()) };
            cards.push((crate::system_icons::CALENDAR, ambar, "Lançamento", valor, baixo, -1.0));
        }
    }
    // Sem nada da loja, a prateleira não fica com um cartão só: de onde o jogo vem.
    if installed && cards.len() < 2 && !(info.is_none() && ui.detail_appid > 0) {
        let de = match source {
            Source::Xbox => "Conta Microsoft",
            Source::Steam => "Biblioteca da Steam",
            Source::Local => "Instalado neste PC",
            Source::Classics => "Pelo emulador configurado",
            Source::Recomp => "Port recompilado",
            Source::Catalogue => "",
        };
        cards.push((crate::system_icons::LIBRARY, azul, "Origem", source.label().to_string(), de.into(), -1.0));
    }
    /* AS CONQUISTAS: as lidas do jogo, os números da biblioteca, ou a loja. Jogo da
     * biblioteca que ainda não tem número próprio (nunca aberto) usa o total da loja,
     * em vez de sumir com o painel. */
    let da_loja = info.map(|i| i.achievements_total as usize).unwrap_or(0);
    let (done, total, com_progresso) = if installed && !ui.achievements.is_empty() {
        (ui.achievements.iter().filter(|a| a.unlocked).count(), ui.achievements.len(), true)
    } else if installed && library.total[game] > 0 {
        (library.unlocked[game] as usize, library.total[game] as usize, true)
    } else {
        (0, da_loja.max(ui.achievements.len()), false)
    };
    let panel = total > 0;
    let card_h = h.min(s(176.0));
    let gap = s(16.0);
    let radius = s(24.0);
    if info.is_none() && ui.detail_appid > 0 {
        // A loja ainda não respondeu: o lugar dos cartões, sem conteúdo inventado.
        let start = cards.len();
        let card_w = (w - gap * 4.0) / 5.0;
        for n in start..start + 3 {
            let cx = x + n as f32 * (card_w + gap);
            list.rect(cx, y, card_w, card_h, alpha(white, 0.035), radius);
            list.rect(cx + s(22.0), y + s(22.0), s(40.0), s(40.0), alpha(white, 0.07), s(20.0));
            list.rect(cx + s(74.0), y + s(36.0), card_w * 0.36, s(12.0), alpha(white, 0.07), s(6.0));
            list.rect(cx + s(22.0), y + s(82.0), card_w * 0.62, s(28.0), alpha(white, 0.07), s(8.0));
        }
        if start == 0 {
            return;
        }
    } else if cards.is_empty() && !panel {
        list.text(body, x, y + s(10.0), "Sem informações de loja para este título.", soft);
        return;
    }
    /* CINCO COLUNAS, E NADA DE BURACO À DIREITA: os cartões têm a largura de uma
     * coluna, e o painel de conquistas fica com tudo o que sobrar (duas no mínimo).
     * Sem painel, os cartões repartem a largura inteira. */
    cards.truncate(if panel { 3 } else { 5 });
    let unit = (w - gap * 4.0) / 5.0;
    let n_cards = cards.len().max(1) as f32;
    let card_w = if panel { unit } else { ((w - gap * (n_cards - 1.0)) / n_cards).min(unit * 1.6) };
    // Os cartões chegam um depois do outro, subindo.
    let entra = |n: usize| ui.motion.info_in.ease(n as f32 * 0.045, crate::motion::INFO_IN);
    for (n, (glyph, tom, label, value, sub, progress)) in cards.iter().enumerate() {
        let cx = x + n as f32 * (card_w + gap);
        let at = list.mark();
        // Vidro, com a cor do assunto subindo do canto do ícone.
        list.glass(cx, y, card_w, card_h, alpha(white, 0.055), alpha(white, 0.20), s(1.1), radius);
        list.glow(cx + s(44.0), y + s(40.0), s(110.0), s(70.0), alpha(*tom, 0.13));
        let pad = s(22.0);
        let orb = s(40.0);
        list.glass(cx + pad, y + s(20.0), orb, orb, alpha(*tom, 0.20), alpha(*tom, 0.60), s(1.0), orb * 0.5);
        crate::settings_screen::symbol(list, icons, *glyph, cx + pad + orb * 0.25, y + s(20.0) + orb * 0.25, orb * 0.5, crate::motion::mix_color(*tom, white, 0.35));
        let varias = colunas_de.iter().find(|c| c.0 == *label);
        // O selo do cabeçalho ("HLTB", "Must-play") só entra inteiro: cortado, some.
        let rotulo_x = cx + pad + orb + s(12.0);
        let selo = varias.map(|c| c.2.as_str()).filter(|t| !t.is_empty() && rotulo_x + micro.measure(label) + s(14.0) + micro.measure(t) <= cx + card_w - pad);
        let selo_w = selo.map(|t| micro.measure(t) + s(14.0)).unwrap_or(0.0);
        if let Some(t) = selo {
            list.text_centered_y(micro, cx + card_w - pad - micro.measure(t), y + s(20.0), orb, t, crate::motion::mix_color(*tom, soft, 0.5));
        }
        list.text_centered_y(micro, rotulo_x, y + s(20.0), orb, &micro.elide(label, card_w - pad * 2.0 - orb - s(12.0) - selo_w), soft);
        let vy = y + s(20.0) + orb + s(12.0);
        if let Some((_, colunas, _)) = varias.filter(|c| c.1.len() != 2) {
            /* TRÊS VALORES VIRAM LINHAS: "História ........ 28½ h". Lado a lado, num
             * cartão de uma coluna, as durações eram cortadas ("28…"). */
            let linha_h = ((y + card_h - s(14.0) - vy + s(6.0)) / colunas.len().max(1) as f32).min(micro.line_height + s(6.0));
            for (k, (valor, legenda, cor)) in colunas.iter().enumerate() {
                let ly = vy - s(6.0) + k as f32 * linha_h;
                let vw = bold.measure(valor);
                list.text_centered_y(micro, cx + pad, ly, linha_h, &micro.elide(legenda, card_w - pad * 2.0 - vw - s(12.0)), soft);
                list.text_centered_y(bold, cx + card_w - pad - vw, ly, linha_h, valor, *cor);
                if k > 0 {
                    list.rect(cx + pad, ly, card_w - pad * 2.0, s(1.0), alpha(white, 0.09), 0.0);
                }
            }
        } else if let Some((_, colunas, _)) = varias {
            let cw = (card_w - pad * 2.0) / colunas.len().max(1) as f32;
            for (k, (valor, legenda, cor)) in colunas.iter().enumerate() {
                let x0 = cx + pad + k as f32 * cw;
                if k > 0 {
                    // Um fio entre as colunas.
                    list.rect(x0 - s(9.0), vy + s(6.0), s(1.0), value_font.line_height + micro.line_height - s(8.0), alpha(white, 0.14), 0.0);
                }
                list.text(value_font, x0, vy, &value_font.elide(valor, cw - s(12.0)), *cor);
                list.text(micro, x0, vy + value_font.line_height + s(2.0), &micro.elide(legenda, cw - s(12.0)), soft);
            }
        } else {
            list.text(value_font, cx + pad, vy, &value_font.elide(value, card_w - pad * 2.0), white);
            if !sub.is_empty() {
                list.text(micro, cx + pad, vy + value_font.line_height + s(2.0), &micro.elide(sub, card_w - pad * 2.0), soft);
            }
        }
        if *progress >= 0.0 {
            // A barra no pé, da cor do assunto, com a ponta acesa.
            let (bw, bh) = (card_w - pad * 2.0, s(5.0));
            let by = y + card_h - s(18.0);
            let fim = bw * progress.clamp(0.0, 1.0);
            list.rect(cx + pad, by, bw, bh, alpha(white, 0.12), bh * 0.5);
            list.glow(cx + pad + fim, by + bh * 0.5, s(18.0), s(9.0), alpha(*tom, 0.55));
            list.rect(cx + pad, by, fim.max(bh), bh, *tom, bh * 0.5);
        }
        let p = entra(n);
        list.shift_fade(at, 0.0, (1.0 - p) * s(18.0), p);
    }
    if panel {
        let px = x + cards.len() as f32 * (unit + gap);
        let at = list.mark();
        achievements_panel(list, theme, atlas, fonts, ui, com_progresso, done, total, px, y, x + w - px, card_h, light, scale);
        let p = entra(cards.len());
        list.shift_fade(at, 0.0, (1.0 - p) * s(18.0), p);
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
    let orb = s(40.0);
    let ouro = rgb_of(0xffc65c);
    list.glass(x, y, w, h, alpha(white, 0.055), alpha(white, 0.20), s(1.1), s(24.0));
    list.glow(x + s(44.0), y + s(40.0), s(130.0), s(76.0), alpha(ouro, 0.12));
    list.glass(x + pad, y + s(20.0), orb, orb, alpha(ouro, 0.20), alpha(ouro, 0.60), s(1.0), orb * 0.5);
    crate::settings_screen::symbol(list, icons, crate::system_icons::STAR, x + pad + orb * 0.25, y + s(20.0) + orb * 0.25, orb * 0.5, crate::motion::mix_color(ouro, white, 0.35));
    list.text_centered_y(micro, x + pad + orb + s(12.0), y + s(20.0), orb, "Conquistas", soft);
    // O placar numa pílula, à direita do cabeçalho.
    let score = if installed {
        format!("{done} de {total}  ·  {}%", (done * 100 + total / 2) / total.max(1))
    } else {
        // A lista de fora da Steam (console, pelo Exophase) não é "na Steam".
        if crate::launchbox_fichas::e_do_launchbox(ui.detail_appid) { format!("{total} no total") } else { format!("{total} na Steam") }
    };
    if installed || !ui.achievements.is_empty() {
        let (sw, sh) = (bold.measure(&score) + s(28.0), s(34.0));
        list.glass(x + w - pad - sw, y + s(23.0), sw, sh, alpha(white, 0.08), alpha(white, 0.22), s(1.0), sh * 0.5);
        list.text_centered_y(bold, x + w - pad - sw + s(14.0), y + s(23.0), sh, &score, white);
    }

    let badge_y = y + s(20.0) + orb + s(14.0);
    let floor_y = if installed { y + h - s(18.0) } else { y + h - s(12.0) - micro.line_height };
    let badge = (floor_y - badge_y - s(12.0)).clamp(s(24.0), s(64.0));
    let gap = s(10.0);
    if ui.achievements.is_empty() {
        // Só os números: a lista ainda não chegou, ou a loja não destaca nenhuma.
        let value = if installed { format!("{done} / {total}") } else { total.to_string() };
        list.text(value_font, x + pad, badge_y, &value, white);
        /* À direita do número, as vagas das conquistas, apagadas: o cartão largo não
         * fica com um número sozinho num canto, e diz o que ainda há para obter. */
        let vaga = (floor_y - badge_y - s(12.0)).clamp(s(24.0), s(52.0));
        let de = x + pad + value_font.measure(&value) + s(28.0);
        let cabem = (((x + w - pad - de + gap) / (vaga + gap)).floor().max(0.0) as usize).min(total);
        for n in 0..cabem {
            let bx = de + n as f32 * (vaga + gap);
            // As últimas vão sumindo: a fila continua para além do cartão.
            let some = 1.0 - (n as f32 / cabem.max(1) as f32).powi(2) * 0.75;
            list.glass(bx, badge_y, vaga, vaga, alpha(white, 0.05 * some), alpha(white, 0.18 * some), s(1.0), s(12.0));
            crate::settings_screen::symbol(list, icons, crate::system_icons::STAR, bx + vaga * 0.3, badge_y + vaga * 0.3, vaga * 0.4, alpha(white, 0.22 * some));
        }
    } else {
        let fit = (((w - pad * 2.0 + gap) / (badge + gap)).floor() as usize).max(1);
        let count = if ui.achievements.len() > fit { fit - 1 } else { ui.achievements.len() };
        for (n, a) in ui.achievements.iter().take(count).enumerate() {
            let bx = x + pad + n as f32 * (badge + gap);
            let lit = a.unlocked || !installed;
            if a.icon >= 0 && !(a.secret && !a.unlocked) {
                list.icon(bx, badge_y, badge, badge, a.icon as u32, s(12.0));
                if !lit {
                    list.rect(bx, badge_y, badge, badge, alpha(theme.background, 0.66), s(12.0));
                } else {
                    list.bordered(bx, badge_y, badge, badge, TRANSPARENT, alpha(white, 0.30), s(1.0), s(12.0));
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
        let fim = (w - pad * 2.0) * progress.clamp(0.0, 1.0);
        list.rect(x + pad, floor_y, w - pad * 2.0, s(5.0), alpha(white, 0.12), s(2.5));
        if progress > 0.0 {
            list.glow(x + pad + fim, floor_y + s(2.5), s(18.0), s(9.0), alpha(light, 0.55));
            list.rect(x + pad, floor_y, fim.max(s(5.0)), s(5.0), light, s(2.5));
        }
    } else {
        let fora = crate::launchbox_fichas::e_do_launchbox(ui.detail_appid);
        let line = match (ui.achievements.is_empty(), fora) {
            (true, false) => "Para desbloquear · listadas na loja Steam",
            (false, false) => "Destaques da loja Steam",
            (_, true) => "Troféus e conquistas · Exophase",
        };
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
    let pop = 1.04 - 0.07 * crate::motion::bump(ui.motion.press.linear(0.0, crate::motion::PRESS));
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
        list.hero(px, py, pw, head_h, 1.0, 0.72, radius, ui.hero_slice);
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
                l.alvo_clique(lx, ry, lw, row_h, focused, |ui, i| ui.detail_option = i, i);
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
    let button_w = store_button(list, atlas, fonts, 0.0, button_y, button_h, crate::system_icons::DOWNLOAD, &label, true, true, if via_debrid { rd_tone } else { light }, scale, pop);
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
pub(crate) fn detail_achievements(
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
    /* A PÁGINA DE CONQUISTAS, como a de um console:
     *
     * À esquerda, o progresso num relance: um anel (como os do Apple Fitness) que se
     * enche ao entrar na aba, a porcentagem grande no meio e, embaixo, quantas foram,
     * quantas faltam e o gamerscore. À direita, os cartões grandes, três por fileira (a
     * mesma conta da navegação, que rola de fileira em fileira): ícone, nome, a descrição
     * em até duas linhas e o selo de obtida com a data. Secreta e não obtida não revela
     * nada. Os cartões entram em cascata junto com o anel. */
    let _ = theme;
    let s = |v: f32| v * scale;
    let (white, ink, soft, faint) = (crate::glass::WHITE, crate::glass::INK, crate::glass::SOFT, crate::glass::FAINT);
    let micro = atlas.font(fonts.micro);
    let micro_bold = atlas.font(fonts.micro_bold);
    let name_font = atlas.font(fonts.chip_bold);
    let big = atlas.font(fonts.detail_title);
    let icons = atlas.font(fonts.system_icons);
    let m = &ui.motion;
    let arrive = m.conquistas_in.spring(0.0, crate::motion::CONQUISTAS_IN);

    let store_total = ui.detail_info.as_ref().map(|i| i.achievements_total as usize).unwrap_or(0);
    let listed = ui.achievements.len();
    let total = if installed && listed > 0 { listed } else { store_total.max(listed) };
    let done = if installed { ui.achievements.iter().filter(|a| a.unlocked).count() } else { 0 };
    let gs_total: u32 = ui.achievements.iter().map(|a| a.gamerscore).sum();
    let gs_done: u32 = ui.achievements.iter().filter(|a| a.unlocked).map(|a| a.gamerscore).sum();
    let pct = if total > 0 { done as f32 / total as f32 } else { 0.0 };
    // Instalado e a lista ainda não chegou: o progresso não é zero, é desconhecido.
    let reading = installed && listed == 0 && store_total > 0;

    /* ---------------- o progresso ---------------- */
    let card_w = s(330.0);
    // A grade ocupa a altura toda em fileiras inteiras, e o painel do anel tem a mesma
    // altura dela: as duas colunas terminam na mesma linha.
    let gap = s(14.0);
    let rows = ((h + gap) / (s(112.0) + gap)).floor().max(1.0) as usize;
    let row_h = ((h + gap) / rows as f32 - gap).min(s(150.0));
    let grid_h = rows as f32 * (row_h + gap) - gap;
    let card_h = if ui.achievements.is_empty() { h.min(s(560.0)) } else { grid_h };
    let at_card = list.mark();
    list.glass(x, y, card_w, card_h, alpha(ink, 0.58), alpha(white, 0.16), s(1.2), s(28.0));
    let (cx, cy, r) = (x + card_w * 0.5, y + s(150.0), s(96.0));
    // O anel: setenta e dois pontos; os acesos são o progresso, que se enche ao entrar.
    let shown = pct * arrive;
    let dots = 72;
    let lit_dots = (shown * dots as f32).round() as usize;
    list.glow(cx, cy, r * 1.45, r * 1.45, alpha(light, 0.10 + 0.22 * shown));
    for k in 0..dots {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 / dots as f32 * std::f32::consts::TAU;
        let on = k < lit_dots;
        let d = if on { s(10.0) } else { s(7.0) };
        let color = if on { crate::motion::mix_color(light, white, 0.12 * (k as f32 / dots as f32)) } else { alpha(white, 0.13) };
        list.rect(cx + a.cos() * r - d * 0.5, cy + a.sin() * r - d * 0.5, d, d, color, d * 0.5);
    }
    // A ponta acesa do anel brilha: é onde o progresso parou.
    if lit_dots > 0 {
        let a = -std::f32::consts::FRAC_PI_2 + (lit_dots - 1) as f32 / dots as f32 * std::f32::consts::TAU;
        list.glow(cx + a.cos() * r, cy + a.sin() * r, s(22.0), s(22.0), alpha(light, 0.8));
    }
    let pct_text = if total == 0 || reading { "—".to_string() } else { format!("{}%", (shown * 100.0).round() as u32) };
    list.text(big, cx - big.measure(&pct_text) * 0.5, cy - big.line_height * 0.62, &pct_text, white);
    let sub = if reading { "lendo" } else if total == 0 { "sem conquistas" } else if done == total { "completo" } else { "concluído" };
    list.text(micro, cx - micro.measure(sub) * 0.5, cy + big.line_height * 0.30, sub, soft);
    // Os números embaixo do anel.
    let mut ty = cy + r + s(44.0);
    let line = |list: &mut QuadList, ty: &mut f32, label: &str, value: &str, color: Color| {
        list.text(micro, x + s(30.0), *ty, label, faint);
        list.text(name_font, x + card_w - s(30.0) - name_font.measure(value), *ty - (name_font.line_height - micro.line_height) * 0.5, value, color);
        *ty += s(44.0);
    };
    if reading {
        line(list, &mut ty, "Na Steam", &total.to_string(), white);
    } else if total > 0 {
        line(list, &mut ty, "Obtidas", &format!("{done} de {total}"), white);
        line(list, &mut ty, "Faltam", &(total - done).to_string(), white);
        if gs_total > 0 {
            line(list, &mut ty, "Gamerscore", &format!("{gs_done} / {gs_total} G"), light);
        }
    }
    let note = if !installed && total > 0 {
        "Instale e jogue para acompanhar o seu progresso aqui."
    } else if total == 0 {
        "Este jogo não tem conquistas conhecidas."
    } else if done == total {
        "Todas obtidas. Parabéns!"
    } else {
        ""
    };
    if !note.is_empty() {
        let mut ny = y + card_h - s(30.0) - micro.line_height * 2.0;
        for l in micro.wrap(note, card_w - s(60.0), 2) {
            list.text(micro, x + s(30.0), ny, &l, soft);
            ny += micro.line_height;
        }
    }
    list.shift_fade(at_card, -(1.0 - arrive) * s(30.0), 0.0, arrive.max(0.15));

    /* ---------------- os cartões ---------------- */
    let gx = x + card_w + s(26.0);
    let gw = w - card_w - s(26.0);
    if ui.achievements.is_empty() {
        let at = list.mark();
        let msg = if store_total > 0 {
            if crate::launchbox_fichas::e_do_launchbox(ui.detail_appid) { format!("{store_total} conquistas") } else { format!("{store_total} conquistas na Steam") }
        } else {
            "Nenhuma conquista para mostrar".to_string()
        };
        let hint = if store_total == 0 {
            "Quando o jogo tiver conquistas, elas aparecem aqui."
        } else if installed {
            "Lendo a lista na Steam. Ela aparece aqui em instantes."
        } else {
            "A lista completa aparece quando o jogo estiver instalado pela Steam."
        };
        list.glass(gx, y, gw, s(150.0), alpha(white, 0.04), alpha(white, 0.12), s(1.1), s(24.0));
        list.text(name_font, gx + s(32.0), y + s(40.0), &msg, white);
        list.text(micro, gx + s(32.0), y + s(40.0) + name_font.line_height + s(6.0),
            hint, soft);
        list.shift_fade(at, 0.0, (1.0 - arrive) * s(24.0), arrive);
        return;
    }
    let columns = 3usize;
    let col_w = (gw - gap * (columns - 1) as f32) / columns as f32;
    let total_rows = listed.div_ceil(columns);
    ui.achievement_rows_fit.set(rows);
    let first_row = ui.achievement_row.min(total_rows.saturating_sub(rows));
    for (index, a) in ui.achievements.iter().enumerate().skip(first_row * columns).take(rows * columns) {
        let local = index - first_row * columns;
        let ax = gx + (local % columns) as f32 * (col_w + gap);
        let ay = y + (local / columns) as f32 * (row_h + gap);
        let at = list.mark();
        let got = a.unlocked && installed;
        let hidden = a.secret && !a.unlocked;
        if got {
            list.glow(ax + col_w * 0.5, ay + row_h * 0.5, col_w * 0.55, row_h * 0.8, alpha(light, 0.10));
            list.glass(ax, ay, col_w, row_h, alpha(light, 0.13), alpha(light, 0.50), s(1.2), s(20.0));
        } else {
            list.glass(ax, ay, col_w, row_h, alpha(white, 0.045), alpha(white, 0.13), s(1.1), s(20.0));
        }
        // O ícone, grande. Bloqueada: apagada.
        let badge = s(76.0);
        let (bx, by) = (ax + s(16.0), ay + (row_h - badge) * 0.5);
        if a.icon >= 0 && !hidden {
            list.icon(bx, by, badge, badge, a.icon as u32, s(16.0));
            if !got && installed {
                list.rect(bx, by, badge, badge, alpha(ink, 0.62), s(16.0));
            }
        } else {
            list.glass(bx, by, badge, badge, alpha(white, 0.06), alpha(white, 0.18), s(1.0), s(16.0));
            let gsz = s(30.0);
            crate::settings_screen::symbol(list, icons, if hidden { crate::system_icons::CLOSE } else { crate::system_icons::CHECK },
                bx + (badge - gsz) * 0.5, by + (badge - gsz) * 0.5, gsz, alpha(white, 0.35));
        }
        // O selo à direita: obtida (com o traço de luz) ou o gamerscore.
        let right = s(16.0);
        let mut tw = col_w - (badge + s(32.0)) - right;
        if got {
            let d = s(30.0);
            let (sx, sy) = (ax + col_w - right - d, ay + s(14.0));
            list.glass(sx, sy, d, d, alpha(light, 0.95), alpha(white, 0.9), s(1.0), d * 0.5);
            crate::settings_screen::symbol(list, icons, crate::system_icons::CHECK, sx + d * 0.22, sy + d * 0.22, d * 0.56, ink);
            tw -= d + s(8.0);
        } else if a.gamerscore > 0 {
            let g = format!("{} G", a.gamerscore);
            let gwid = micro_bold.measure(&g) + s(18.0);
            list.glass(ax + col_w - right - gwid, ay + s(16.0), gwid, s(28.0), alpha(white, 0.08), alpha(white, 0.2), s(1.0), s(14.0));
            list.text(micro_bold, ax + col_w - right - gwid + s(9.0), ay + s(16.0) + (s(28.0) - micro_bold.line_height) * 0.5, &g, soft);
            tw -= gwid + s(8.0);
        }
        let tx = bx + badge + s(16.0);
        let (name, desc) = if hidden {
            ("Conquista secreta".to_string(), "Continue jogando para descobrir.".to_string())
        } else if !installed {
            (a.name.clone(), "Destaque na loja Steam".to_string())
        } else {
            (a.name.clone(), a.description.clone())
        };
        // O texto centrado na altura do cartão.
        let dated = got && !a.unlocked_on.is_empty();
        let dw = col_w - (tx - ax) - right;
        let desc_lines = micro.wrap(&desc, dw, if dated { 1 } else { 2 });
        let block = name_font.line_height + s(2.0) + micro.line_height * desc_lines.len() as f32
            + if dated { s(8.0) + micro_bold.line_height } else { 0.0 };
        let mut ty = ay + ((row_h - block) * 0.5).max(s(16.0));
        list.text(name_font, tx, ty, &name_font.elide(&name, tw), if got || !installed { white } else { soft });
        ty += name_font.line_height + s(2.0);
        for l in &desc_lines {
            list.text(micro, tx, ty, l, faint);
            ty += micro.line_height;
        }
        if dated {
            list.text(micro_bold, tx, ty + s(8.0), &format!("Obtida em {}", a.unlocked_on), light);
        }
        // Em cascata, junto com o anel.
        let p = m.conquistas_in.spring(local as f32 * 0.025, crate::motion::CONQUISTAS_IN - 0.35);
        if p < 1.0 {
            list.shift_fade(at, 0.0, (1.0 - p) * s(26.0), p);
        }
    }
    // A barra de rolagem: onde a janela está na lista inteira.
    if total_rows > rows {
        let track_x = gx + gw + s(10.0);
        let track_h = rows as f32 * (row_h + gap) - gap;
        list.rect(track_x, y, s(4.0), track_h, alpha(white, 0.10), s(2.0));
        let thumb_h = (track_h * rows as f32 / total_rows as f32).max(s(30.0));
        let thumb_y = y + (track_h - thumb_h) * first_row as f32 / (total_rows - rows) as f32;
        list.rect(track_x, thumb_y, s(4.0), thumb_h, light, s(2.0));
    }
}

/* ------------------------------------------------------------------ */
/* Configurações                                                      */
/* ------------------------------------------------------------------ */

/* ------------------------------------------------------------------ */
/* A fila de downloads                                                */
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
    /// O estilo da notificação de conquista.
    Notificacoes,
    Controle,
    Aplicativos,
    Xbox,
    /// A biblioteca, os downloads e o PC pelo celular, na rede de casa.
    Celular,
    Sistema,
    Emulators,
    /// Qual monitor é o do console, e jogos sempre nele.
    Tela,
    /// VBS, assinatura de drivers e Secure Boot.
    Seguranca,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 13] = [
        SettingsSection::Fontes,
        SettingsSection::Debrid,
        SettingsSection::Downloads,
        SettingsSection::Som,
        SettingsSection::Notificacoes,
        SettingsSection::Controle,
        SettingsSection::Aplicativos,
        SettingsSection::Xbox,
        SettingsSection::Celular,
        SettingsSection::Sistema,
        SettingsSection::Emulators,
        SettingsSection::Tela,
        SettingsSection::Seguranca,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SettingsSection::Fontes => "Fontes",
            SettingsSection::Debrid => "Real-Debrid",
            SettingsSection::Downloads => "Downloads",
            SettingsSection::Som => "Som e movimento",
            SettingsSection::Notificacoes => "Notificações",
            SettingsSection::Controle => "Controle e aparelhos",
            SettingsSection::Aplicativos => "Aplicativos",
            SettingsSection::Xbox => "Xbox",
            SettingsSection::Celular => "Celular",
            SettingsSection::Sistema => "Sistema",
            SettingsSection::Emulators => "Clássicos",
            SettingsSection::Tela => "Tela",
            SettingsSection::Seguranca => "Segurança",
        }
    }

    /// A frase que diz o que a seção é. Um título sozinho obriga a pessoa a
    /// entrar para descobrir; a frase responde antes.
    pub fn blurb(self) -> &'static str {
        match self {
            SettingsSection::Fontes => "Listas de titulos publicadas em JSON",
            SettingsSection::Debrid => "A conta que baixa por link direto",
            SettingsSection::Downloads => "Onde os arquivos sao gravados",
            SettingsSection::Som => "O clique e o movimento da navegacao",
            SettingsSection::Notificacoes => "O estilo da conquista desbloqueada",
            SettingsSection::Controle => "Botões, e cada aparelho na sua tela",
            SettingsSection::Aplicativos => "Use launchers com o controle",
            SettingsSection::Xbox => "Conta e validade da sessão",
            SettingsSection::Celular => "Biblioteca e downloads no celular",
            SettingsSection::Sistema => "Diagnóstico e recuperação do painel",
            SettingsSection::Emulators => "Emuladores e jogos instalados",
            SettingsSection::Tela => "Onde o console e os jogos aparecem",
            SettingsSection::Seguranca => "VBS, drivers sem assinatura e Secure Boot",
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
            SettingsSection::Som => 4,
            // Um estilo por linha, e o teste.
            SettingsSection::Notificacoes => crate::toast_estilos::Estilo::TODOS.len() + 1,
            SettingsSection::Controle => 4,
            SettingsSection::Aplicativos => 4,
            // Mais uma linha por conta guardada: ver `settings_screen::action_count`.
            SettingsSection::Xbox => crate::settings_screen::XBOX_ACTIONS,
            // Recuperação, configurações, encerrar e iniciar com o Windows.
            SettingsSection::Celular => 1,
            SettingsSection::Sistema => 4,
            SettingsSection::Emulators => 1,
            // Mais um por monitor ligado: ver `settings_screen::action_count`.
            SettingsSection::Tela => 1,
            // VBS, assinatura, Secure Boot, preparar o crack e reiniciar.
            SettingsSection::Seguranca => 5,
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
        list.alvo_clique(x,y,w,row_h,selected,|ui,i|ui.bridge.selected=i,index);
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
    list.prompt(small,ui,left,height-s(60.0),"[LB] Teclado    [RB] Mouse    PS / Xbox: voltar ao Tungsten",theme.muted_text);
}

/* ------------------------------------------------------------------ */
/* Cabeçalho                                                          */
/* ------------------------------------------------------------------ */

/// O verbo do botão principal de um jogo que a Vitrine baixou.
///
/// PURA E SEM ALOCAÇÃO: devolve `&'static str`, e é chamada uma vez por quadro
/// da ficha. Ver a nota no chamador para o porquê de existir.
pub fn rotulo_local(alvo: &str) -> &'static str {
    let baixo = alvo.to_ascii_lowercase();
    let nome = baixo.rsplit(['/', '\\']).next().unwrap_or(&baixo);
    let parece_setup = (nome.contains("setup") || nome.contains("install")) && !nome.contains("unins");
    if nome.ends_with(".msi") || (nome.ends_with(".exe") && parece_setup) {
        // O instalador roda porque ALGUÉM ESCOLHEU E APERTOU. Nada automático.
        return "INSTALAR";
    }
    if nome.ends_with(".exe") {
        return "\u{25b6} JOGAR";
    }
    "ABRIR A PASTA"
}

/// As abas de fonte, e o que cada uma filtra. `None` e "todas".
pub const SOURCES: [(&str, Option<Source>); 6] = [
    ("Biblioteca", None),
    ("Steam", Some(Source::Steam)),
    ("Xbox", Some(Source::Xbox)),
    ("Catálogo", Some(Source::Catalogue)),
    ("Clássicos", Some(Source::Classics)),
    // A aba Recomp desenha a lista de ports (ver `recomp_screen`); o filtro é dos já instalados.
    ("Recomp", Some(Source::Recomp)),
];

/// A luz de cada aba: Biblioteca lavanda, Steam azul, Xbox verde, Catálogo
/// ciano, Clássicos laranja — a mesma paleta das configurações.
pub fn source_tint(index: usize) -> Color {
    crate::glass::tint(match index {
        0 => 4,
        1 => 0,
        2 => 6,
        3 => 2,
        4 => 8,
        _ => 3,
    })
}

/// Duas cores estáveis derivadas do título, para a capa provisória.
///
/// Estável importa: a mesma capa tem que ter a mesma cor entre execuções, ou a
/// grade "pisca" de cor a cada abertura. Uma soma de bytes resolve, e o custo é
/// nenhum comparado a guardar isso em disco.
pub(crate) fn cover_colors(title: &str) -> (Color, Color) {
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
    /// Uma mensagem para um amigo do Xbox.
    Chat,
    /// O gamertag de alguém para adicionar como amigo.
    BuscarAmigo,
    /// Onde está a cópia do jogo para um port da aba Recomp.
    RecompCaminho,
    /// A busca da aba Recomp.
    RecompBusca,
    /// A busca da tela de mods do Nexus.
    ModsBusca,
    /// A chave pessoal da conta Nexus Mods (colar é o caminho; digitar é o que sobra).
    NexusChave,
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
    /// A pessoa está digitando no teclado de verdade: o da tela não aparece. No chat,
    /// nada é desenhado (o texto vai na caixa de escrever da conversa); nos outros
    /// campos fica só o campo, sem as teclas. Um botão do controle traz as teclas de volta.
    pub fisico: bool,
}

impl Keyboard {
    pub fn new(target: Typing) -> Self {
        Self {
            row: 1,
            col: 0,
            shift: false,
            symbols: false,
            target,
            fisico: false,
        }
    }

    /// Aberto por uma tecla do teclado de verdade: as teclas da tela não aparecem.
    pub fn fisico(target: Typing) -> Self {
        Self { fisico: true, ..Self::new(target) }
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
    // No chat, com o teclado de verdade, a conversa já mostra o que se escreve: nada por cima.
    if board.fisico && board.target == Typing::Chat {
        return;
    }
    let palette = Theme { accent: crate::theme::rgb(0xe9f0fa), background: crate::theme::rgb(0x090f1a), dark_background: crate::theme::rgb(0x111c2d), lighter_background: crate::theme::rgb(0x233349), ..Theme::omakade_dark() };
    let theme = if matches!(ui.screen, Screen::Settings | Screen::SystemPanel) { &palette } else { theme };
    let s = |value: f32| value * (width / 1600.0);

    /* O FUNDO ESCURECE A TELA INTEIRA. Sem isso a grade continua legível atrás
     * e disputa a atenção com o que a pessoa está digitando — e o teclado passa
     * a parecer um pedaço da tela em vez de a coisa que está na frente. */
    // No chat, a conversa continua aparecendo em cima: o teclado fica no pé da tela.
    let no_chat = board.target == Typing::Chat;
    list.rect(0.0, 0.0, width, height, alpha(theme.background, if no_chat { 0.55 } else { 0.88 }), 0.0);

    let key_w = s(76.0);
    let key_h = s(64.0);
    let gap = s(8.0);
    let cols = KEYS[0].chars().count() as f32;
    let board_w = cols * key_w + (cols - 1.0) * gap;
    let board_h = KEYS.len() as f32 * key_h + (KEYS.len() as f32 - 1.0) * gap;

    let left = (width - board_w) * 0.5;
    let top = if no_chat { height - board_h - s(104.0) } else { (height - board_h) * 0.5 + s(56.0) };

    // O que já foi digitado, acima do teclado e no tamanho de título: é o que a
    // pessoa está conferindo, não o teclado.
    let field_h = s(72.0);
    let field_y = top - field_h - s(40.0);
    // Superfície opaca: a categoria atrás não compete com o campo em edição.
    // Uma lâmina quase opaca: o vidro aparece no aro e no reflexo, não na leitura.
    // Com o teclado de verdade, a lâmina é só a do campo: as teclas não são desenhadas.
    list.glass(left - s(28.0), field_y - s(76.0), board_w + s(56.0),
        if board.fisico { field_h + s(76.0 + 74.0) } else { board_h + field_h + s(190.0) }, alpha(theme.dark_background, 0.94),
        alpha(crate::glass::WHITE, 0.24), s(1.3), s(28.0));
    let heading = match board.target {
        Typing::SystemText if ui.system.remote_login.step>0 => ui.system.remote_login.title(),
        Typing::SystemText if ui.system.remote_peer => "ID do outro computador",
        Typing::SystemText => match ui.system.ra_step { 1 => "Usuário do RetroAchievements", 2 => "Senha do RetroAchievements", _ => if ui.system.update_token{"Chave do GitHub"}else{"Senha do Wi-Fi"} },
        Typing::BridgeText => "Teclado do aplicativo",
        Typing::Search => "Buscar jogos",
        Typing::SourceUrl => "Adicionar fonte",
        Typing::DebridToken => "Chave do Real-Debrid",
        Typing::DownloadFolder => "Pasta dos downloads",
        Typing::Chat => "Mensagem",
        Typing::BuscarAmigo => "Adicionar amigo",
        Typing::RecompCaminho => "Onde está a sua cópia do jogo",
        Typing::RecompBusca => "Buscar ports",
        Typing::ModsBusca => "Buscar mods",
        Typing::NexusChave => "Chave da conta Nexus Mods",
    };
    // Respondendo: o título diz a quem e o começo da mensagem citada.
    let resposta = ui.social.respondendo.as_ref().filter(|_| no_chat).map(|(_, autor, citado)| {
        atlas.font(fonts.brand).elide(&format!("Respondendo a {autor}: {}", citado.lines().next().unwrap_or("")), board_w)
    });
    list.text(atlas.font(fonts.brand), left, field_y - s(56.0), resposta.as_deref().unwrap_or(heading), theme.bright_foreground);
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
            Typing::SystemText if ui.system.remote_login.step>0 => ui.system.remote_login.hint(),
            Typing::SystemText if ui.system.remote_peer => "Peer ID mostrado no Parsec...",
            Typing::SystemText => match ui.system.ra_step { 1 => "Seu usuário...", 2 => "Sua senha (só o token fica guardado)...", _ => if ui.system.update_token{"Token com acesso de leitura ao repositório..."}else{"Digite a senha da rede..."} },
            Typing::BridgeText => "Digite para o aplicativo...",
            Typing::Search => "buscar...",
            Typing::SourceUrl => "https://...",
            Typing::DebridToken => "Digite sua chave de API...",
            Typing::DownloadFolder => "Exemplo: D:\\Jogos",
            Typing::Chat => "Escreva e aperte Enter (ou Menu) para enviar...",
            Typing::BuscarAmigo => "Gamertag...",
            Typing::RecompCaminho => "Exemplo: D:\\ROMs\\racer.z64 ou D:\\Jogos\\RA2",
            Typing::RecompBusca => "O nome do port, do jogo ou da plataforma...",
            Typing::ModsBusca => "O nome do mod...",
            Typing::NexusChave => "A chave de nexusmods.com, sua conta, aba API...",
        }
    } else {
        text
    };
    let hidden;
    let shown = if ((board.target == Typing::SystemText && ui.system.ra_step != 1 && !ui.system.remote_peer && !matches!(ui.system.remote_login.step, 1 | 3)) || board.target == Typing::DebridToken || board.target == Typing::NexusChave || (board.target == Typing::BridgeText && ui.bridge.editing.as_ref().is_some_and(|v|v.3))) && !text.is_empty() {
        hidden = "•".repeat(text.chars().count());
        hidden.as_str()
    } else { shown };
    /* O FIM DO TEXTO É O QUE IMPORTA AO DIGITAR: texto longo mostra o final, com
     * "…" no começo, e o cursor fica logo depois da última letra — espaço incluído,
     * para o espaço digitado aparecer andando. */
    let limite = board_w - s(60.0);
    let shown = if text.is_empty() || title.measure(shown) <= limite {
        shown.to_string()
    } else {
        let reticencias = title.glyph('…').advance;
        let mut largura = 0.0;
        let mut inicio = shown.len();
        for (i, c) in shown.char_indices().rev() {
            let a = title.glyph(c).advance;
            if largura + a + reticencias > limite {
                break;
            }
            largura += a;
            inicio = i;
        }
        format!("…{}", &shown[inicio..])
    };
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
    let cursor_x = left + s(20.0) + if text.is_empty() { 0.0 } else { title.measure(&shown) + s(2.0) };
    let cursor_h = title.line_height * 0.78;
    list.rect(cursor_x, field_y + (field_h - cursor_h) * 0.5, s(3.0), cursor_h, theme.accent, s(1.5));

    if board.fisico {
        list.text(atlas.font(fonts.micro), left, field_y + field_h + s(22.0),
            "Enter confirma · Esc cancela · um botão do controle abre o teclado na tela", theme.muted_text);
        return;
    }
    let face = atlas.font(fonts.detail_value);
    // As teclas em repouso, depois a lente que desliza, depois as letras.
    let key_xy = |col: f32, row: f32| (left + col * (key_w + gap), top + row * (key_h + gap));
    for (row_index, row) in board.rows().iter().enumerate() {
        for col_index in 0..row.chars().count() {
            let (x, y) = key_xy(col_index as f32, row_index as f32);
            list.glass(x, y, key_w, key_h, alpha(theme.lighter_background, 0.55),
                alpha(theme.foreground, 0.16), 1.0, s(12.0));
            // Para o mouse: a tecla recebe o foco e o clique a digita (linha * 100 + coluna).
            list.alvo_foco(x - gap * 0.5, y - gap * 0.5, key_w + gap, key_h + gap, board.row == row_index && board.col == col_index,
                |ui, i| if let Some(b) = ui.keyboard.as_mut() { b.row = i / 100; b.col = i % 100; }, row_index * 100 + col_index);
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
        Typing::Chat => &ui.social.rascunho,
        Typing::BuscarAmigo => &ui.social.busca_texto,
        Typing::RecompCaminho => &ui.recomp_caminho,
        Typing::RecompBusca => &ui.recomp_busca,
        Typing::ModsBusca => &ui.mods.rascunho,
        Typing::NexusChave => &ui.mods.chave,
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

#[cfg(test)]
mod testes_do_mouse {
    use super::*;

    fn lista(slots: &mut [Quad]) -> QuadList<'_> {
        alvos_comecar(1600.0, 900.0);
        QuadList::new(slots)
    }

    #[test]
    fn o_alvo_de_cima_ganha_e_o_veu_cobre_os_de_baixo() {
        let mut slots = vec![Quad::default(); 64];
        let mut l = lista(&mut slots);
        l.alvo_foco(100.0, 100.0, 200.0, 50.0, false, |ui, i| ui.selected = i, 3);
        l.alvo_clique(150.0, 100.0, 50.0, 50.0, true, |ui, i| ui.selected = i, 7);
        assert!(alvos_tem_itens());
        // Onde os dois se cobrem, vale o último desenhado.
        assert!(matches!(alvo_em(160.0, 120.0).map(|a| a.gesto), Some(Gesto::Foco { i: 7, focado: true, passar: false, .. })));
        assert!(matches!(alvo_em(110.0, 120.0).map(|a| a.gesto), Some(Gesto::Foco { i: 3, passar: true, .. })));
        assert!(alvo_em(90.0, 120.0).is_none() && alvo_em(110.0, 150.0).is_none());
        // `ir` põe o foco no item.
        let mut ui = UiState::default();
        if let Some(Gesto::Foco { ir, i, .. }) = alvo_em(110.0, 120.0).map(|a| a.gesto) { ir(&mut ui, i) }
        assert_eq!(ui.selected, 3);
        // Um véu fraco (o brilho de uma entrada) não cobre; a folha por cima, sim.
        l.rect(0.0, 0.0, 1600.0, 900.0, [0.0, 0.0, 0.0, 0.1], 0.0);
        assert!(alvo_em(110.0, 120.0).is_some());
        l.rect(0.0, 0.0, 1600.0, 900.0, [0.0, 0.0, 0.0, 0.7], 0.0);
        assert!(alvo_em(110.0, 120.0).is_none() && !alvos_tem_itens());
        l.alvo_passos(10.0, 10.0, 20.0, 20.0, 0, 2);
        assert!(matches!(alvo_em(15.0, 15.0).map(|a| a.gesto), Some(Gesto::Passos { dx: 0, dy: 2, so_andar: false })));
    }

    #[test]
    fn o_alvo_some_fora_da_faixa_recortada_e_anda_com_o_bloco() {
        let mut slots = vec![Quad::default(); 64];
        let mut l = lista(&mut slots);
        l.set_clip_band(200.0, 400.0);
        l.clipped(|l| {
            l.alvo_passos(0.0, 150.0, 100.0, 100.0, 0, 0);
            l.alvo_passos(0.0, 500.0, 100.0, 100.0, 0, 1);
        });
        // Só a parte dentro da faixa responde; o que está inteiro fora, não.
        assert!(alvo_em(50.0, 180.0).is_none() && alvo_em(50.0, 220.0).is_some());
        assert!(alvo_em(50.0, 550.0).is_none());
        // O bloco deslocado depois leva os alvos dele.
        let marca = l.mark();
        l.rect(0.0, 0.0, 10.0, 10.0, [1.0; 4], 0.0);
        l.alvo_agir(600.0, 600.0, 50.0, 50.0, |_, _| {}, 0);
        l.shift_fade(marca, 100.0, 0.0, 1.0);
        assert!(alvo_em(620.0, 620.0).is_none() && alvo_em(720.0, 620.0).is_some());
        // Uma aba que só troca não conta como item: a tela continua "sem itens".
        alvos_cobrir();
        l.alvo_agir(0.0, 0.0, 10.0, 10.0, |_, _| {}, 0);
        assert!(!alvos_tem_itens());
    }
}
