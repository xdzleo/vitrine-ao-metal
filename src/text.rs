//! Texto: um atlas de glifos rasterizado uma vez, desenhado como quadriláteros.
//!
//! POR QUE ATLAS: desenhar texto é o item mais caro de uma interface, e é o
//! que o navegador fazia de graça. A saída barata é rasterizar cada glifo uma
//! única vez, na inicialização, guardar todos numa textura só, e depois
//! desenhar cada letra como um retângulo que recorta o pedaço certo dela.
//! O custo por quadro vira o mesmo dos cartões — nenhum, porque tudo entra na
//! mesma chamada de desenho.
//!
//! POR QUE O GDI: o Windows já sabe rasterizar as fontes instaladas com
//! sugestão de contorno e suavização. Escrever isso do zero seria trocar um
//! rasterizador maduro por um pior, sem ganho nenhum no laço quente — a
//! rasterização acontece antes do primeiro quadro e nunca mais.
//!
//! O preço: um tamanho de fonte por variante. Escalar um atlas grande para 8px
//! borra, então cada tamanho que a interface usa tem o seu. São poucos, e o
//! custo é milissegundos na abertura.

use std::collections::HashMap;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;

/// Lado do atlas. Cabe folgado o conjunto latino inteiro em todas as variantes
/// que a interface usa; se um dia não couber, o empacotador avisa em vez de
/// escrever por cima.
const ATLAS_SIDE: u32 = 4096;
/// Folga em volta de cada glifo. Evita que o filtro bilinear puxe o vizinho e
/// dá espaço para o excesso de acentos e de itálico.
const PAD: i32 = 2;

/// Peso do traço. Os mesmos que o Omakade usa nos seus textos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Light,
    Normal,
    Medium,
    DemiBold,
    Bold,
}

impl Weight {
    fn gdi(self) -> i32 {
        match self {
            Weight::Light => 300,
            Weight::Normal => 400,
            Weight::Medium => 500,
            Weight::DemiBold => 600,
            Weight::Bold => 700,
        }
    }
}

/// Uma variante de fonte: tamanho em pixels mais peso.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontKey {
    pub px: u32,
    pub weight: Weight,
    pub family: Option<&'static str>,
}

impl FontKey {
    pub fn new(px: u32, weight: Weight) -> Self {
        Self { px, weight, family: None }
    }
}

/// Onde um glifo está no atlas e como posicioná-lo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glyph {
    /// Recorte no atlas, já normalizado de 0 a 1.
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    /// Tamanho do recorte em pixels, que é o tamanho do retângulo desenhado.
    pub w: f32,
    pub h: f32,
    /// Deslocamento do canto do retângulo em relação à posição da caneta.
    pub left: f32,
    pub top: f32,
    /// Quanto a caneta anda depois deste glifo.
    pub advance: f32,
}

/// Os glifos de uma variante, mais as medidas da linha.
pub struct Font {
    pub px: u32,
    pub line_height: f32,
    pub ascent: f32,
    glyphs: HashMap<char, Glyph>,
    fallback: Glyph,
    /// Latin-1 inteiro numa tabela direta. É quase todo texto da interface em
    /// português, e cada letra desenhada passava por um hash; aqui é um índice.
    latin: Box<[Glyph; 256]>,
}

impl Font {
    pub fn glyph(&self, ch: char) -> Glyph {
        let code = ch as u32;
        if code < 256 {
            return self.latin[code as usize];
        }
        *self.glyphs.get(&ch).unwrap_or(&self.fallback)
    }

    /// O atlas tem desenho para este caractere (emoji, por exemplo, não tem).
    pub fn has(&self, ch: char) -> bool {
        (ch as u32) < 256 || self.glyphs.contains_key(&ch)
    }

    /// Largura do texto inteiro, sem desenhar nada. É o que decide elipse e
    /// quebra de linha, então precisa concordar exatamente com o desenho.
    pub fn measure(&self, text: &str) -> f32 {
        text.chars().map(|c| self.glyph(c).advance).sum()
    }

    /// O maior prefixo que cabe em `limit`, com reticências quando sobra texto.
    /// É o `Text.ElideRight` do Qt, que a interface de referência usa em quase
    /// todo rótulo.
    pub fn elide(&self, text: &str, limit: f32) -> String {
        if self.measure(text) <= limit {
            return text.to_string();
        }
        let ellipsis = self.glyph('…').advance;
        let mut width = 0.0;
        let mut out = String::new();
        for ch in text.chars() {
            let advance = self.glyph(ch).advance;
            if width + advance + ellipsis > limit {
                break;
            }
            width += advance;
            out.push(ch);
        }
        out.push('…');
        out
    }

    /// Quebra o texto em no máximo `max_lines` linhas de largura `limit`,
    /// cortando a última com reticências se ainda sobrar.
    pub fn wrap(&self, text: &str, limit: f32, max_lines: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut current = String::new();

        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };

            if self.measure(&candidate) <= limit || current.is_empty() {
                current = candidate;
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
                if lines.len() == max_lines {
                    break;
                }
            }
        }

        if lines.len() < max_lines && !current.is_empty() {
            lines.push(current);
        }

        // A última linha herda o que não coube, e é ela que ganha a elipse.
        if lines.len() == max_lines {
            if let Some(last) = lines.last_mut() {
                *last = self.elide(last, limit);
            }
        }
        lines
    }
}

/// A textura com todos os glifos, mais as variantes que apontam para dentro dela.
pub struct Atlas {
    pub side: u32,
    /// Cobertura de 0 a 255, um byte por pixel. Vai para a GPU como `R8_UNORM`.
    pub coverage: Vec<u8>,
    pub fonts: Vec<Font>,
}

impl Atlas {
    pub fn font(&self, index: usize) -> &Font {
        &self.fonts[index]
    }
}

/// Os caracteres rasterizados: latim básico, o suplemento latino inteiro (que
/// é o que dá conta de português, espanhol, francês e alemão) e os poucos
/// símbolos que a interface usa nominalmente.
fn charset() -> Vec<char> {
    let mut chars: Vec<char> = (0x20u32..=0x7e).filter_map(char::from_u32).collect();
    chars.extend((0xa0u32..=0xff).filter_map(char::from_u32));
    chars.extend([
        '\u{2026}', // … reticências
        '\u{2665}', // ♥ favorito
        '\u{25c7}', // ◇ estado vazio
        '\u{2315}', // ⌕ busca
        '\u{25b6}', // ▶ jogar
        '\u{2190}', // ← voltar
        '\u{2713}', // ✓ conquista obtida
        '\u{2022}', // • separador
        '\u{2014}', // — valor indisponível
    ]);
    chars
}

/// Rasteriza todas as variantes pedidas num atlas só.
///
/// A família é procurada na ordem dada; a primeira instalada vence. O Omakade
/// pede "monospace" ao sistema, e no Windows o equivalente é o Consolas.
pub fn build(families: &[&str], keys: &[FontKey]) -> windows::core::Result<Atlas> {
    unsafe { build_inner(families, keys) }
}

unsafe fn build_inner(families: &[&str], keys: &[FontKey]) -> windows::core::Result<Atlas> {
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(screen);
    ReleaseDC(None, screen);

    // Superfície de rascunho: 32 bits por pixel, de cima para baixo, para que a
    // linha 0 seja a de cima e o índice do byte seja direto.
    let mut header = BITMAPINFO::default();
    header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    header.bmiHeader.biWidth = ATLAS_SIDE as i32;
    header.bmiHeader.biHeight = -(ATLAS_SIDE as i32);
    header.bmiHeader.biPlanes = 1;
    header.bmiHeader.biBitCount = 32;
    header.bmiHeader.biCompression = 0; // BI_RGB

    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bitmap = CreateDIBSection(
        HDC(dc.0),
        &header,
        DIB_RGB_COLORS,
        &mut bits,
        None,
        0,
    )?;
    let previous_bitmap = SelectObject(HDC(dc.0), HGDIOBJ(bitmap.0));

    // Fundo preto, texto branco: o canal de cor vira a cobertura do glifo.
    let _ = PatBlt(HDC(dc.0), 0, 0, ATLAS_SIDE as i32, ATLAS_SIDE as i32, BLACKNESS);
    SetTextColor(HDC(dc.0), COLORREF(0x00ff_ffff));
    SetBkColor(HDC(dc.0), COLORREF(0x0000_0000));
    SetBkMode(HDC(dc.0), OPAQUE);
    SetTextAlign(HDC(dc.0), TA_LEFT | TA_TOP);

    let family = pick_family(HDC(dc.0), families);
    let chars = charset();
    let symbols = pick_family(HDC(dc.0), &[crate::system_icons::FONT, "Segoe MDL2 Assets"]);

    let mut fonts = Vec::with_capacity(keys.len());
    let mut pen_x: i32 = 0;
    let mut pen_y: i32 = 0;
    let mut shelf: i32 = 0;

    for key in keys {
        let override_family = key.family.map(|name|name.encode_utf16().collect::<Vec<_>>());
        let is_symbol = key.family == Some(crate::system_icons::FONT);
        let family = if is_symbol { &symbols } else { override_family.as_ref().unwrap_or(&family) };
        let chars: &[char] = if is_symbol { crate::system_icons::GLYPHS } else { &chars };
        let mut logfont = LOGFONTW {
            lfHeight: -(key.px as i32),
            lfWeight: key.weight.gdi(),
            // Suavização em tons de cinza. O ClearType daria três canais, que
            // não servem aqui: a textura guarda um só.
            lfQuality: ANTIALIASED_QUALITY,
            ..Default::default()
        };
        for (i, unit) in family.iter().enumerate().take(31) {
            logfont.lfFaceName[i] = *unit;
        }

        let font = CreateFontIndirectW(&logfont);
        let previous_font = SelectObject(HDC(dc.0), HGDIOBJ(font.0));

        let mut metrics = TEXTMETRICW::default();
        let _ = GetTextMetricsW(HDC(dc.0), &mut metrics);

        let mut glyphs = HashMap::with_capacity(chars.len());
        let mut fallback = Glyph::default();

        for &ch in chars {
            let mut buffer = [0u16; 2];
            let encoded = ch.encode_utf16(&mut buffer);

            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(HDC(dc.0), encoded, &mut size);

            let cell_w = size.cx + PAD * 2;
            let cell_h = size.cy + PAD * 2;

            if pen_x + cell_w > ATLAS_SIDE as i32 {
                pen_x = 0;
                pen_y += shelf + 1;
                shelf = 0;
            }
            if pen_y + cell_h > ATLAS_SIDE as i32 {
                // Ficar sem espaço em silêncio faria glifos se sobreporem, e o
                // sintoma apareceria como letras trocadas na tela — difícil de
                // rastrear. Melhor falhar aqui.
                panic!(
                    "atlas de {ATLAS_SIDE}px cheio em {} variantes; aumente o lado",
                    fonts.len()
                );
            }

            // Fontes substitutas podem exceder a célula medida. Limite cada
            // rasterização para não contaminar o glifo da prateleira seguinte.
            let clip = RECT { left: pen_x, top: pen_y,
                right: pen_x + cell_w, bottom: pen_y + cell_h };
            let _ = ExtTextOutW(HDC(dc.0), pen_x + PAD, pen_y + PAD,
                ETO_CLIPPED, Some(&clip), PCWSTR(encoded.as_ptr()), encoded.len() as u32, None);

            let glyph = Glyph {
                u0: pen_x as f32 / ATLAS_SIDE as f32,
                v0: pen_y as f32 / ATLAS_SIDE as f32,
                u1: (pen_x + cell_w) as f32 / ATLAS_SIDE as f32,
                v1: (pen_y + cell_h) as f32 / ATLAS_SIDE as f32,
                w: cell_w as f32,
                h: cell_h as f32,
                left: -(PAD as f32),
                top: -(PAD as f32),
                advance: size.cx as f32,
            };
            if ch == ' ' {
                fallback = glyph;
            }
            glyphs.insert(ch, glyph);

            pen_x += cell_w + 1;
            shelf = shelf.max(cell_h);
        }

        let mut latin = Box::new([fallback; 256]);
        for (code, slot) in latin.iter_mut().enumerate() {
            if let Some(glyph) = char::from_u32(code as u32).and_then(|c| glyphs.get(&c)) {
                *slot = *glyph;
            }
        }
        fonts.push(Font {
            px: key.px,
            line_height: metrics.tmHeight as f32,
            ascent: metrics.tmAscent as f32,
            glyphs,
            fallback,
            latin,
        });

        SelectObject(HDC(dc.0), previous_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }

    // GDI pode agrupar TextOutW/PatBlt. Complete o lote antes de ler a memória
    // do DIB na CPU, como exige CreateDIBSection. Sem isso, o atlas pode
    // copiar glifos parcialmente desenhados.
    let _ = GdiFlush();
    // O DIB é BGRA; qualquer canal serve porque o texto foi escrito em branco.
    let pixel_count = (ATLAS_SIDE * ATLAS_SIDE) as usize;
    let source = std::slice::from_raw_parts(bits as *const u8, pixel_count * 4);
    let mut coverage = vec![0u8; pixel_count];
    for i in 0..pixel_count {
        coverage[i] = source[i * 4];
    }

    SelectObject(HDC(dc.0), previous_bitmap);
    let _ = DeleteObject(HGDIOBJ(bitmap.0));
    let _ = DeleteDC(dc);

    Ok(Atlas {
        side: ATLAS_SIDE,
        coverage,
        fonts,
    })
}

/// A primeira família instalada da lista, em UTF-16 pronto para o `LOGFONTW`.
unsafe fn pick_family(dc: HDC, families: &[&str]) -> Vec<u16> {
    for family in families {
        let wide: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();

        let mut logfont = LOGFONTW {
            lfHeight: -16,
            ..Default::default()
        };
        for (i, unit) in wide.iter().enumerate().take(31) {
            logfont.lfFaceName[i] = *unit;
        }

        let font = CreateFontIndirectW(&logfont);
        let previous = SelectObject(dc, HGDIOBJ(font.0));

        // O GDI substitui em silêncio a família que não existe. Perguntar o
        // nome de volta é o jeito de saber se veio o que foi pedido.
        let mut name = [0u16; 64];
        let length = GetTextFaceW(dc, Some(&mut name)) as usize;

        SelectObject(dc, previous);
        let _ = DeleteObject(HGDIOBJ(font.0));

        if length > 1 {
            let resolved = String::from_utf16_lossy(&name[..length - 1]);
            if resolved.eq_ignore_ascii_case(family) {
                return wide;
            }
        }
    }

    // Nenhuma das preferidas existe: o GDI escolhe, e o nome vazio faz isso.
    let _ = PCWSTR::null();
    vec![0]
}
