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

/// Largura do atlas. A altura é a menor de `ALTURAS` em que todas as variantes da tela
/// cabem: em 1080p a primeira sobra, e em 4K (a letra é o dobro) ela já não bastava.
const ATLAS_SIDE: u32 = 4096;
const ALTURAS: [u32; 6] = [2048, 4096, 6144, 8192, 12288, 16384];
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

/// A letra da Tungsten (`assets/console/fontes`): a Barlow, que nasceu das placas de
/// estrada e por isso se lê de longe, com algarismos de largura fixa. Vai dentro do
/// executável e só existe neste processo; sem ela, o Segoe UI desenha no lugar.
pub const FAMILIA: &str = "Tungsten Sans";
const LETRAS: [&[u8]; 5] = [
    include_bytes!("../assets/console/fontes/tungsten-sans-regular.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-medium.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-semibold.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-bold.ttf"),
    // A Lato Bold (OFL) dos rótulos do tema PS5ish.
    include_bytes!("../assets/console/fontes/lato-bold.ttf"),
];

/// O GDI só junta Regular e Bold numa família: os pesos do meio são famílias à parte, e
/// pedir 600 à família base daria um negrito falso.
fn face_do_peso(familia: &[u16], peso: Weight) -> Vec<u16> {
    let sufixo = match peso {
        Weight::Medium => " Medium",
        Weight::DemiBold => " SemiBold",
        _ => return familia.to_vec(),
    };
    let nome: Vec<u16> = FAMILIA.encode_utf16().collect();
    if familia.split(|u| *u == 0).next() != Some(&nome[..]) {
        return familia.to_vec();
    }
    nome.into_iter().chain(sufixo.encode_utf16()).chain(std::iter::once(0)).collect()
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
        // As linhas acabaram com texto sobrando.
        let mut sobrou = false;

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
                    sobrou = true;
                    break;
                }
            }
        }

        if lines.len() < max_lines && !current.is_empty() {
            lines.push(current);
            current = String::new();
        }

        /* A ÚLTIMA LINHA HERDA O QUE NÃO COUBE, e é ela que ganha a elipse. Sem herdar, a
         * linha guardada sempre cabia, o `elide` não mudava nada e o resto do título sumia
         * sem reticências ("… Skyrim Special Edition" sem o "Anniversary" nem "…"). */
        if lines.len() == max_lines {
            if let Some(last) = lines.last_mut() {
                *last = if sobrou { self.elide(&format!("{last} {current}"), limit) } else { self.elide(last, limit) };
            }
        }
        lines
    }
}

/// A textura com todos os glifos, mais as variantes que apontam para dentro dela.
pub struct Atlas {
    /// A largura da textura; a altura é `altura`.
    pub side: u32,
    pub altura: u32,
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
pub(crate) fn charset() -> Vec<char> {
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
        '\u{2192}', // → caminho dentro das Configurações
        // Pontuação e marcas dos nomes de jogos.
        '\u{2013}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2122}',
    ]);
    chars
}

/// Rasteriza todas as variantes pedidas num atlas só.
///
/// A família é procurada na ordem dada; a primeira instalada vence. O Omakade
/// pede "monospace" ao sistema, e no Windows o equivalente é o Consolas.
pub fn build(families: &[&str], keys: &[FontKey]) -> windows::core::Result<Atlas> {
    for altura in ALTURAS {
        if let Some(atlas) = unsafe { build_inner(families, keys, altura) }? {
            return Ok(atlas);
        }
    }
    Err(windows::core::Error::new(windows::Win32::Foundation::E_OUTOFMEMORY, "o atlas de letras não coube na maior textura"))
}

/// `None` quando as letras não couberam em `altura` linhas.
unsafe fn build_inner(families: &[&str], keys: &[FontKey], altura: u32) -> windows::core::Result<Option<Atlas>> {
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(screen);
    ReleaseDC(None, screen);

    // Superfície de rascunho: 32 bits por pixel, de cima para baixo, para que a
    // linha 0 seja a de cima e o índice do byte seja direto.
    let mut header = BITMAPINFO::default();
    header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    header.bmiHeader.biWidth = ATLAS_SIDE as i32;
    header.bmiHeader.biHeight = -(altura as i32);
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
    let _ = PatBlt(HDC(dc.0), 0, 0, ATLAS_SIDE as i32, altura as i32, BLACKNESS);
    SetTextColor(HDC(dc.0), COLORREF(0x00ff_ffff));
    SetBkColor(HDC(dc.0), COLORREF(0x0000_0000));
    SetBkMode(HDC(dc.0), OPAQUE);
    SetTextAlign(HDC(dc.0), TA_LEFT | TA_TOP);

    registrar_fontes();
    let family = pick_family(HDC(dc.0), families);
    let chars = charset();
    let symbols = { pick_family(HDC(dc.0), &[crate::system_icons::FONT, crate::system_icons::RESERVA, "Segoe MDL2 Assets"]) };

    let finos = { pick_family(HDC(dc.0), FINOS) };
    // Os do guia e do teclado do Xbox só nos dois tamanhos dele: o menor é do menu do PS5ish.
    let mut chars_finos: Vec<char> = crate::system_icons::GLYPHS.to_vec();
    let menor_fino = keys.iter().filter(|k| k.family == Some(crate::system_icons::RESERVA)).map(|k| k.px).min();
    for c in crate::xboxish::DO_WINDOWS.iter().chain(&crate::xboxish::DO_TECLADO) { if !chars_finos.contains(c) { chars_finos.push(*c); } }
    let chars_titulo: Vec<char> = crate::xboxish::DO_TITULO.chars().collect();
    // A do título do teclado e a hora da troca de aplicativo.
    let chars_meia: Vec<char> = crate::xboxish::DO_TITULO.chars().chain("0123456789:".chars()).collect();
    let chars_loja: Vec<char> = crate::xboxish::DA_LOJA.chars().collect();
    // A maior das seminegritas só escreve o título das páginas: com todas as letras da loja,
    // o atlas das telas maiores que 4K passava da maior textura.
    let so_titulo = keys.iter().filter(|k| k.family == Some(crate::xboxish::LOJA_MEIA)).map(|k| k.px).max();

    let mut fonts = Vec::with_capacity(keys.len());
    let mut pen_x: i32 = 0;
    let mut pen_y: i32 = 0;
    let mut shelf: i32 = 0;

    for key in keys {
        let override_family = key.family.map(|name|name.encode_utf16().collect::<Vec<_>>());
        let is_symbol = key.family == Some(crate::system_icons::FONT);
        // Os de traço fino do guia: no Windows 10 o Segoe Fluent se chama MDL2, com os mesmos códigos.
        let fino = key.family == Some(crate::system_icons::RESERVA);
        let family = if is_symbol { &symbols } else if fino { &finos } else { override_family.as_ref().unwrap_or(&family) };
        // O Segoe Fluent Icons pedido pelo nome (tema PS5ish) é ícone também: os mesmos códigos.
        let chars: &[char] = if is_symbol { crate::system_icons::GLYPHS } else if fino && Some(key.px) == menor_fino { crate::system_icons::GLYPHS } else if fino { &chars_finos }
            else if key.family == Some(crate::xboxish::FONTE) { crate::xboxish::DA_CASA }
            else if key.family == Some(crate::xboxish::FONTE_GRANDE) { crate::xboxish::MARCAS }
            else if key.family == Some(crate::xboxish::HORA) { crate::xboxish::DA_HORA }
            else if key.family == Some(crate::xboxish::NUMEROS) { &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ',', '%'] }
            else if key.family == Some(crate::xboxish::MEIA_GRANDE) { &chars_meia }
            else if key.family == Some(crate::xboxish::TITULO) { &chars_titulo }
            else if key.family == Some(crate::xboxish::LOJA_MEIA) && Some(key.px) == so_titulo { &chars_titulo }
            else if matches!(key.family, Some(crate::xboxish::LOJA_LISA | crate::xboxish::LOJA_MEIA)) { &chars_loja }
            // Os desenhos dos blocos dos temas Xbox 360.
            else if key.family == Some(crate::pano360::GLIFOS) { crate::pano360::ICONES }
            else if key.family == Some(crate::pano360::DESENHOS) { crate::pano360::DO_GUIA }
            else { &chars };
        let mut logfont = LOGFONTW {
            lfHeight: -(key.px as i32),
            lfWeight: key.weight.gdi(),
            // Suavização em tons de cinza. O ClearType daria três canais, que
            // não servem aqui: a textura guarda um só.
            lfQuality: ANTIALIASED_QUALITY,
            ..Default::default()
        };
        // Os pesos do meio têm família própria; o peso pedido a ela é o normal.
        let face = if is_symbol || override_family.is_some() { family.clone() } else { face_do_peso(family, key.weight) };
        if face != *family { logfont.lfWeight = 400; }
        for (i, unit) in face.iter().enumerate().take(31) {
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
            if pen_y + cell_h > altura as i32 {
                // Não coube: desmonta e devolve, para quem chamou tentar uma textura mais alta.
                SelectObject(HDC(dc.0), previous_font);
                let _ = DeleteObject(HGDIOBJ(font.0));
                SelectObject(HDC(dc.0), previous_bitmap);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                let _ = DeleteDC(dc);
                return Ok(None);
            }

            // Fontes substitutas podem exceder a célula medida. Limite cada
            // rasterização para não contaminar o glifo da prateleira seguinte.
            let clip = RECT { left: pen_x, top: pen_y,
                right: pen_x + cell_w, bottom: pen_y + cell_h };
            let _ = ExtTextOutW(HDC(dc.0), pen_x + PAD, pen_y + PAD,
                ETO_CLIPPED, Some(&clip), PCWSTR(encoded.as_ptr()), encoded.len() as u32, None);

            let glyph = Glyph {
                u0: pen_x as f32 / ATLAS_SIDE as f32,
                v0: pen_y as f32 / altura as f32,
                u1: (pen_x + cell_w) as f32 / ATLAS_SIDE as f32,
                v1: (pen_y + cell_h) as f32 / altura as f32,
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

        fonts.push(Font::from_parts(key.px, metrics.tmHeight as f32, metrics.tmAscent as f32, glyphs, fallback));

        SelectObject(HDC(dc.0), previous_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }

    // GDI pode agrupar TextOutW/PatBlt. Complete o lote antes de ler a memória
    // do DIB na CPU, como exige CreateDIBSection. Sem isso, o atlas pode
    // copiar glifos parcialmente desenhados.
    let _ = GdiFlush();
    // O DIB é BGRA; qualquer canal serve porque o texto foi escrito em branco.
    let pixel_count = (ATLAS_SIDE * altura) as usize;
    let source = std::slice::from_raw_parts(bits as *const u8, pixel_count * 4);
    let mut coverage = vec![0u8; pixel_count];
    for i in 0..pixel_count {
        coverage[i] = source[i * 4];
    }

    SelectObject(HDC(dc.0), previous_bitmap);
    let _ = DeleteObject(HGDIOBJ(bitmap.0));
    let _ = DeleteDC(dc);

    Ok(Some(Atlas {
        side: ATLAS_SIDE,
        altura,
        coverage,
        fonts,
    }))
}

/// Os pictogramas do Tungsten vêm numa fonte própria, dentro do executável
/// (`assets/console/icones`, ver `system_icons`). Ela entra só neste processo:
/// nada é instalado no Windows. Uma vez; se falhar, o Segoe do sistema, que tem
/// os mesmos códigos, desenha no lugar.
pub(crate) fn registrar_fontes() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| unsafe {
        for fonte in [crate::system_icons::ARQUIVO, crate::xboxish::ARQUIVO].into_iter().chain(LETRAS) {
            let mut quantas = 0u32;
            let _ = AddFontMemResourceEx(fonte.as_ptr().cast(), fonte.len() as u32, None, &mut quantas);
        }
    });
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

/* ======================= cache do atlas no disco =======================
 *
 * Rasterizar as vinte variantes custa quase trezentos milissegundos de GDI, e
 * o resultado é sempre o mesmo para as mesmas entradas. Guardar o atlas pronto
 * e relê-lo custa poucos milissegundos — e a releitura roda em paralelo com o
 * driver, então sai da abertura por inteiro.
 *
 * SEM TROCA DE QUALIDADE: o atlas lido é idêntico byte a byte ao rasterizado
 * (há teste para isso). A cópia só vale se a IMPRESSÃO DIGITAL bater, e ela
 * cobre tudo o que pode mudar um pixel ou uma medida: as variantes pedidas, o
 * conjunto de caracteres, o executável (o código que rasteriza), a tabela
 * `head` de cada fonte que o GDI de fato escolheu (versão e checksum do
 * arquivo), as pastas de fontes do sistema e do usuário (instalar ou remover
 * uma fonte muda a substituição) e a suavização do sistema. Qualquer diferença
 * e o atlas é rasterizado de novo e regravado. */

const CACHE_MAGIC: &[u8; 8] = b"VTATLAS3";

/// O atlas do cache se a impressão digital bater; senão rasteriza e grava.
pub fn load_or_build(families: &[&str], keys: &[FontKey], path: Option<&std::path::Path>) -> windows::core::Result<Atlas> {
    let Some(path) = path else { return build(families, keys) };
    let print = unsafe { fingerprint(families, keys) };
    crate::boot_mark("[atlas] impressao digital");
    let bytes = std::fs::read(path).ok();
    crate::boot_mark("[atlas] arquivo lido");
    if let Some(atlas) = bytes.and_then(|bytes| decode(&bytes, &print)) {
        crate::boot_mark("[atlas] decodificado");
        return Ok(atlas);
    }
    let atlas = build(families, keys)?;
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    // Renomear é atômico, escrever não: um arquivo pela metade nunca é lido.
    let temporary = path.with_extension("parcial");
    if std::fs::write(&temporary, encode(&atlas, &print)).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
    Ok(atlas)
}

/// Os ícones de traço fino do Windows, na ordem de preferência.
const FINOS: &[&str] = &[crate::system_icons::RESERVA, "Segoe MDL2 Assets", crate::system_icons::FONT];

unsafe fn fingerprint(families: &[&str], keys: &[FontKey]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(CACHE_MAGIC);
    h.update(ATLAS_SIDE.to_le_bytes());
    h.update(PAD.to_le_bytes());
    for family in families { h.update(family.as_bytes()); h.update([0]); }
    for ch in charset() { h.update((ch as u32).to_le_bytes()); }
    h.update([0xff]);
    for ch in crate::system_icons::GLYPHS { h.update((*ch as u32).to_le_bytes()); }
    h.update([0xfe]);
    for ch in crate::pano360::ICONES.iter().chain(crate::pano360::DO_GUIA) { h.update((*ch as u32).to_le_bytes()); }
    for ch in crate::xboxish::DO_WINDOWS.iter().chain(&crate::xboxish::DO_TECLADO).chain(crate::xboxish::DA_CASA).chain(crate::xboxish::DA_HORA) { h.update((*ch as u32).to_le_bytes()); }
    h.update(crate::xboxish::DO_TITULO.as_bytes());
    h.update(crate::xboxish::DA_LOJA.as_bytes());
    // O executável é o código que rasteriza: outra compilação, outro atlas.
    if let Ok(meta) = std::env::current_exe().and_then(std::fs::metadata) {
        h.update(meta.len().to_le_bytes());
        if let Ok(t) = meta.modified() {
            h.update(t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos().to_le_bytes());
        }
    }
    // Instalar ou remover fonte muda a data da pasta, e com ela a substituição.
    let dirs = [
        std::env::var_os("WINDIR").map(|d| std::path::PathBuf::from(d).join("Fonts")),
        std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Microsoft").join("Windows").join("Fonts")),
    ];
    for dir in dirs.into_iter().flatten() {
        let t = std::fs::metadata(&dir).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        h.update(t.to_le_bytes());
    }
    {
        use windows::Win32::UI::WindowsAndMessaging::*;
        for action in [SPI_GETFONTSMOOTHING, SPI_GETFONTSMOOTHINGTYPE, SPI_GETFONTSMOOTHINGCONTRAST] {
            let mut value: u32 = 0;
            let _ = SystemParametersInfoW(action, 0, Some(&mut value as *mut u32 as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            h.update(value.to_le_bytes());
        }
    }
    // A fonte que o GDI escolhe para cada variante, pelo nome e pelo arquivo.
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(screen);
    ReleaseDC(None, screen);
    registrar_fontes();
    let family = pick_family(dc, families);
    let symbols = { pick_family(dc, &[crate::system_icons::FONT, crate::system_icons::RESERVA, "Segoe MDL2 Assets"]) };
    let finos = { pick_family(dc, FINOS) };
    h.update(units_bytes(&family));
    h.update(units_bytes(&symbols));
    for key in keys {
        h.update(key.px.to_le_bytes());
        h.update(key.weight.gdi().to_le_bytes());
        h.update(key.family.unwrap_or("").as_bytes());
        h.update([0]);
        let override_family = key.family.map(|name| name.encode_utf16().collect::<Vec<_>>());
        let is_symbol = key.family == Some(crate::system_icons::FONT);
        let face = if is_symbol { &symbols } else if key.family == Some(crate::system_icons::RESERVA) { &finos } else { override_family.as_ref().unwrap_or(&family) };
        let mut logfont = LOGFONTW { lfHeight: -(key.px as i32), lfWeight: key.weight.gdi(), lfQuality: ANTIALIASED_QUALITY, ..Default::default() };
        let peso = if is_symbol || override_family.is_some() { face.clone() } else { face_do_peso(face, key.weight) };
        if peso != *face { logfont.lfWeight = 400; }
        for (i, unit) in peso.iter().enumerate().take(31) { logfont.lfFaceName[i] = *unit; }
        let font = CreateFontIndirectW(&logfont);
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        let mut name = [0u16; 64];
        let length = GetTextFaceW(dc, Some(&mut name)) as usize;
        h.update(units_bytes(&name[..length.min(64)]));
        let mut head = [0u8; 54];
        let got = GetFontData(dc, u32::from_le_bytes(*b"head"), 0, Some(head.as_mut_ptr().cast()), head.len() as u32);
        h.update(got.to_le_bytes());
        h.update(head);
        let mut metrics = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut metrics);
        h.update(metrics.tmHeight.to_le_bytes());
        h.update(metrics.tmAscent.to_le_bytes());
        SelectObject(dc, previous);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
    let _ = DeleteDC(dc);
    h.finalize().into()
}

fn units_bytes(units: &[u16]) -> Vec<u8> { units.iter().flat_map(|u| u.to_le_bytes()).collect() }

fn put_glyph(out: &mut Vec<u8>, g: &Glyph) {
    for v in [g.u0, g.v0, g.u1, g.v1, g.w, g.h, g.left, g.top, g.advance] { out.extend(v.to_bits().to_le_bytes()); }
}

fn encode(atlas: &Atlas, print: &[u8; 32]) -> Vec<u8> {
    let side = atlas.side as usize;
    // Só as linhas que têm tinta: o resto da textura é zero e volta como zero.
    let used = (0..atlas.altura as usize).rev()
        .find(|&row| atlas.coverage[row * side..(row + 1) * side].iter().any(|&v| v != 0))
        .map_or(0, |r| r + 1);
    let mut out = Vec::with_capacity(64 + used * side);
    out.extend(CACHE_MAGIC);
    out.extend(print);
    out.extend(atlas.side.to_le_bytes());
    out.extend(atlas.altura.to_le_bytes());
    out.extend((used as u32).to_le_bytes());
    out.extend((atlas.fonts.len() as u32).to_le_bytes());
    for font in &atlas.fonts {
        out.extend(font.px.to_le_bytes());
        out.extend(font.line_height.to_bits().to_le_bytes());
        out.extend(font.ascent.to_bits().to_le_bytes());
        put_glyph(&mut out, &font.fallback);
        let mut glyphs: Vec<_> = font.glyphs.iter().collect();
        glyphs.sort_by_key(|(c, _)| **c);
        out.extend((glyphs.len() as u32).to_le_bytes());
        for (ch, g) in glyphs { out.extend((*ch as u32).to_le_bytes()); put_glyph(&mut out, g); }
    }
    out.extend(&atlas.coverage[..used * side]);
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n { return None; }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn f32(&mut self) -> Option<f32> { Some(f32::from_bits(self.u32()?)) }
    fn glyph(&mut self) -> Option<Glyph> {
        Some(Glyph { u0: self.f32()?, v0: self.f32()?, u1: self.f32()?, v1: self.f32()?,
            w: self.f32()?, h: self.f32()?, left: self.f32()?, top: self.f32()?, advance: self.f32()? })
    }
}

fn decode(bytes: &[u8], print: &[u8; 32]) -> Option<Atlas> {
    let mut r = Reader(bytes);
    if r.take(8)? != CACHE_MAGIC || r.take(32)? != print { return None; }
    let side = r.u32()?;
    if side != ATLAS_SIDE { return None; }
    let altura = r.u32()?;
    if !ALTURAS.contains(&altura) { return None; }
    let used = r.u32()? as usize;
    if used > altura as usize { return None; }
    let count = r.u32()? as usize;
    if count > 1024 { return None; }
    let mut fonts = Vec::with_capacity(count);
    for _ in 0..count {
        let px = r.u32()?;
        let line_height = r.f32()?;
        let ascent = r.f32()?;
        let fallback = r.glyph()?;
        let n = r.u32()? as usize;
        if n > 65536 { return None; }
        let mut glyphs = HashMap::with_capacity(n);
        for _ in 0..n {
            let ch = char::from_u32(r.u32()?)?;
            glyphs.insert(ch, r.glyph()?);
        }
        fonts.push(Font::from_parts(px, line_height, ascent, glyphs, fallback));
    }
    let side_us = side as usize;
    let rows = r.take(used * side_us)?;
    if !r.0.is_empty() { return None; }
    let mut coverage = vec![0u8; side_us * altura as usize];
    coverage[..rows.len()].copy_from_slice(rows);
    Some(Atlas { side, altura, coverage, fonts })
}

impl Font {
    fn from_parts(px: u32, line_height: f32, ascent: f32, glyphs: HashMap<char, Glyph>, fallback: Glyph) -> Font {
        let mut latin = Box::new([fallback; 256]);
        for (code, slot) in latin.iter_mut().enumerate() {
            if let Some(glyph) = char::from_u32(code as u32).and_then(|c| glyphs.get(&c)) {
                *slot = *glyph;
            }
        }
        Font { px, line_height, ascent, glyphs, fallback, latin }
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    fn same_glyph(a: &Glyph, b: &Glyph) -> bool {
        let x = [a.u0, a.v0, a.u1, a.v1, a.w, a.h, a.left, a.top, a.advance];
        let y = [b.u0, b.v0, b.u1, b.v1, b.w, b.h, b.left, b.top, b.advance];
        x.iter().zip(y).all(|(p, q)| p.to_bits() == q.to_bits())
    }

    /// Numa tela grande as letras passam da textura menor: a altura cresce em vez de derrubar o app.
    #[test]
    fn o_atlas_cabe_nas_telas_grandes() {
        for largura in [1280.0, 1920.0, 3840.0, 5120.0, 7680.0] {
            let (atlas, _) = crate::build_atlas(largura).unwrap();
            let lado = atlas.side as usize;
            let usado = atlas.coverage.iter().rposition(|&c| c > 0).unwrap_or(0) / lado + 1;
            println!("{largura}: {usado} de {} linhas", atlas.altura);
            assert!(usado <= atlas.altura as usize);
        }
    }

    /// Os desenhos dos blocos do 360 saem com tinta.
    #[test]
    fn os_desenhos_do_360_tem_tinta() {
        let keys = [
            FontKey { px: 64, weight: Weight::Normal, family: Some(crate::pano360::GLIFOS) },
            FontKey { px: 64, weight: Weight::Normal, family: Some(crate::pano360::DESENHOS) },
        ];
        let atlas = build(&["Segoe UI"], &keys).unwrap();
        for (qual, &ch) in crate::pano360::ICONES.iter().map(|c| (0, c)).chain(crate::pano360::DO_GUIA.iter().map(|c| (1, c))) {
            let f = atlas.font(qual);
            let g = f.glyph(ch);
            let (x0, y0) = ((g.u0 * atlas.side as f32) as usize, (g.v0 * atlas.altura as f32) as usize);
            let tinta: u32 = (y0..y0 + g.h as usize).flat_map(|y| (x0..x0 + g.w as usize).map(move |x| (x, y)))
                .map(|(x, y)| atlas.coverage[y * atlas.side as usize + x] as u32).sum();
            assert!(tinta > 64 * 255 && g.advance > 20.0, "{ch} sem tinta ({tinta}, {})", g.advance);
        }
    }

    #[test]
    fn cached_atlas_is_identical_to_rasterized() {
        let families = ["Segoe UI", "Arial"];
        let keys = [
            FontKey::new(20, Weight::Normal),
            FontKey::new(42, Weight::Bold),
            FontKey { px: 32, weight: Weight::Normal, family: Some(crate::system_icons::FONT) },
        ];
        let built = build(&families, &keys).unwrap();
        let print = unsafe { fingerprint(&families, &keys) };
        let bytes = encode(&built, &print);
        let back = decode(&bytes, &print).expect("cache válido não leu");
        assert!(back.coverage == built.coverage, "cobertura diferente");
        assert_eq!(back.fonts.len(), built.fonts.len());
        for (a, b) in back.fonts.iter().zip(&built.fonts) {
            assert_eq!((a.px, a.line_height.to_bits(), a.ascent.to_bits()), (b.px, b.line_height.to_bits(), b.ascent.to_bits()));
            assert!(same_glyph(&a.fallback, &b.fallback));
            assert_eq!(a.glyphs.len(), b.glyphs.len());
            for (ch, g) in &b.glyphs { assert!(same_glyph(&a.glyphs[ch], g), "glifo {ch:?}"); }
            for i in 0..256 { assert!(same_glyph(&a.latin[i], &b.latin[i])); }
        }
        // Outra impressão digital, ou arquivo truncado: nunca é aceito.
        let mut other = print;
        other[0] ^= 1;
        assert!(decode(&bytes, &other).is_none());
        assert!(decode(&bytes[..bytes.len() - 1], &print).is_none());
        // A rasterização é determinística, que é o que torna o cache válido.
        let again = build(&families, &keys).unwrap();
        assert!(again.coverage == built.coverage, "rasterização não determinística");
        assert_eq!(unsafe { fingerprint(&families, &keys) }, print);
    }

    /// O título que não cabe nas linhas termina em reticências; o que cabe fica inteiro.
    #[test]
    fn o_texto_que_sobra_das_linhas_ganha_reticencias() {
        let atlas = build(&["Segoe UI"], &[FontKey::new(20, Weight::Normal)]).unwrap();
        let f = atlas.font(0);
        let titulo = "The Elder Scrolls V Skyrim Special Edition Anniversary";
        let limite = f.measure("The Elder Scrolls V Skyrim") + 1.0;
        let linhas = f.wrap(titulo, limite, 2);
        assert_eq!(linhas.len(), 2, "{linhas:?}");
        assert_eq!(linhas[0], "The Elder Scrolls V Skyrim");
        assert!(linhas[1].ends_with('…') && linhas[1].starts_with("Special Edition"), "{linhas:?}");
        assert!(f.measure(&linhas[1]) <= limite);
        // Cabe: sem reticências, mesmo ocupando as duas linhas.
        let cabe = f.wrap("The Elder Scrolls V Skyrim Special Edition", limite, 2);
        assert_eq!(cabe, ["The Elder Scrolls V Skyrim", "Special Edition"]);
        assert_eq!(f.wrap("Skyrim", limite, 2), ["Skyrim"]);
        assert_eq!(f.wrap("", limite, 2), Vec::<String>::new());
    }
}
