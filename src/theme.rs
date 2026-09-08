//! As cores e as medidas da interface, num lugar só.
//!
//! Os valores são os do tema escuro padrão do Omakade, lidos do código dele —
//! não estimados de uma captura de tela. A referência visual é aquela, então a
//! paleta tem que ser a mesma até o último dígito, senão a diferença aparece
//! nos tons de fundo, que é onde o olho mais percebe.
//!
//! A cadeia de troca é `R8G8B8A8_UNORM`, sem correção de gama automática. Isso
//! é intencional: o valor do hexadecimal dividido por 255 vai para a tela como
//! está, que é exatamente o que o Qt faz do outro lado. Trocar por um formato
//! sRGB clarearia tudo e quebraria a paridade.

/// Uma cor no formato que o shader consome: componentes de 0 a 1, alfa direto
/// (o shader é quem multiplica, porque a mistura é pré-multiplicada).
pub type Color = [f32; 4];

/// De `0xRRGGBB` para a cor opaca correspondente.
pub fn rgb(hex: u32) -> Color {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    ]
}

/// A mesma cor com outra opacidade. É o `alpha()` que o QML usa em quase todo
/// componente, e aparece tanto aqui quanto lá porque a interface é construída
/// em camadas translúcidas sobre o fundo.
pub fn alpha(color: Color, a: f32) -> Color {
    [color[0], color[1], color[2], a]
}

pub const TRANSPARENT: Color = [0.0, 0.0, 0.0, 0.0];

pub struct Theme {
    pub name: &'static str,
    pub accent: Color,
    pub selection: Color,
    pub muted: Color,
    pub background: Color,
    pub dark_background: Color,
    pub darker_background: Color,
    pub lighter_background: Color,
    pub foreground: Color,
    pub dark_foreground: Color,
    pub light_foreground: Color,
    pub bright_foreground: Color,
    pub muted_text: Color,
    pub red: Color,
    pub yellow: Color,
    pub green: Color,
    pub cyan: Color,
    pub blue: Color,
    pub magenta: Color,
    /// Raio de canto base. No Omakade vem do compositor (Hyprland); aqui é
    /// nosso, mas o valor de partida é o mesmo.
    pub corner_radius: f32,
}

impl Theme {
    /// "Omakade Dark" — o tema usado quando não há tema do sistema para ler.
    /// É o das capturas de referência.
    pub fn omakade_dark() -> Self {
        let dark_foreground = rgb(0xaab3c5);
        Self {
            name: "SEU ESPAÇO DE JOGAR",
            accent: rgb(0xc5b6ff),
            selection: rgb(0x35304f),
            muted: rgb(0x616b80),
            background: rgb(0x10131c),
            dark_background: rgb(0x0c0f17),
            darker_background: rgb(0x070910),
            lighter_background: rgb(0x202633),
            foreground: rgb(0xe4e8f2),
            dark_foreground,
            light_foreground: rgb(0xeff1f9),
            bright_foreground: rgb(0xffffff),
            // No Omakade `mutedText` é literalmente o `darkForeground`.
            muted_text: dark_foreground,
            red: rgb(0xff7166),
            yellow: rgb(0xe5c736),
            green: rgb(0x63b07a),
            cyan: rgb(0x8cd3cb),
            blue: rgb(0x7da6ff),
            magenta: rgb(0xd2689c),
            corner_radius: 14.0,
        }
    }
}

/// Medidas fixas da interface.
///
/// Cada número aqui foi tirado do QML correspondente do Omakade. Os nomes
/// dizem de onde vieram para que a conferência lado a lado seja possível sem
/// abrir os dois projetos.
pub mod metrics {
    /// Mantém a composição existente até 1440p e amplia as caixas junto das
    /// fontes em telas maiores. As dimensões continuam em pixels nativos.
    pub fn spacing_scale(width: f32) -> f32 {
        (width / 2560.0).max(1.0)
    }

    /// `ColumnLayout.anchors.topMargin` da tela da biblioteca.
    pub const PAGE_TOP: f32 = 32.0;
    /// `anchors.bottomMargin`.
    pub const PAGE_BOTTOM: f32 = 76.0;
    /// `ColumnLayout.spacing` entre as faixas da página.
    pub const SECTION_GAP: f32 = 24.0;

    /// `Math.max(22, root.width * 0.032)`.
    pub fn page_side(width: f32) -> f32 {
        (width * 0.032).max(22.0)
    }

    /// Altura do `GlassButton` compacto e do normal.
    pub const BUTTON_H_COMPACT: f32 = 56.0;
    pub const BUTTON_H: f32 = 42.0;
    pub const BUTTON_MIN_W_COMPACT: f32 = 76.0;
    pub const BUTTON_MIN_W: f32 = 104.0;
    pub const BUTTON_PAD_COMPACT: f32 = 11.0;
    pub const BUTTON_PAD: f32 = 15.0;
    /// Folga total que o texto ganha dentro do botão, além do padding.
    pub const BUTTON_EXTRA_COMPACT: f32 = 40.0;
    pub const BUTTON_EXTRA: f32 = 30.0;

    /// Campo de busca: altura, glifo à esquerda e recuo do texto.
    pub const SEARCH_H: f32 = 64.0;
    pub const SEARCH_ICON_X: f32 = 13.0;
    pub const SEARCH_TEXT_X: f32 = 36.0;

    /// Espaçamentos das faixas, na ordem em que aparecem na página.
    pub const HEADER_GAP: f32 = 18.0;
    pub const BRAND_GAP: f32 = 11.0;
    pub const MODE_GAP: f32 = 5.0;
    pub const SOURCE_ROW_GAP: f32 = 12.0;
    pub const SOURCE_CHIP_GAP: f32 = 10.0;
    pub const ORGANIZE_GAP: f32 = 6.0;

    /// Marca do topo esquerdo.
    pub const BRAND_ICON: f32 = 56.0;

    /// Grade: `Math.floor(width / 210)`, preso entre 2 e 8 colunas.
    pub const GRID_COLUMN_TARGET: f32 = 320.0;
    pub const GRID_MIN_COLUMNS: u32 = 2;
    pub const GRID_MAX_COLUMNS: u32 = 6;
    /// `anchors.rightMargin` da grade — a calha da barra de rolagem.
    pub const GRID_RIGHT: f32 = 20.0;
    /// Sobra da célula sobre a capa: `cellHeight = round(cellWidth*1.5) + 64`.
    pub const CELL_EXTRA_H: f32 = 96.0;
    /// Recuos do cartão dentro da célula.
    pub const CARD_INSET_X: f32 = 14.0;
    pub const CARD_INSET_Y: f32 = 10.0;

    /// Barra de rolagem: trilho, polegar e altura mínima do polegar.
    pub const SCROLL_TRACK_W: f32 = 16.0;
    pub const SCROLL_THUMB_W: f32 = 10.0;
    pub const SCROLL_THUMB_MIN_H: f32 = 52.0;

    /// Corpo do cartão, abaixo da capa.
    pub const CARD_TEXT_TOP: f32 = 10.0;
    pub const CARD_TEXT_GAP: f32 = 3.0;
    pub const CARD_TITLE_PX: f32 = 13.0;
    pub const CARD_SUB_PX: f32 = 10.0;
    pub const CARD_SUB_GAP: f32 = 7.0;

    /// Sobreposição dentro da capa.
    pub const COVER_PAD: f32 = 13.0;
    pub const COVER_TEXT_GAP: f32 = 5.0;
    /// Altura do degradê que escurece o pé da capa, como fração dela.
    pub const COVER_SHADE: f32 = 0.42;
    pub const PROGRESS_H: f32 = 2.0;
    pub const BADGE_MARGIN: f32 = 9.0;
    pub const STATUS_PILL_H: f32 = 25.0;
    pub const STATUS_PILL_PX: f32 = 8.0;
    pub const FAVORITE_BADGE: f32 = 28.0;
}
