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

/// As larguras do atlas, na ordem: vale a primeira em que todas as variantes da tela cabem sem
/// passar de `ALTURA_MAX`, o máximo de uma textura. A altura é a que as letras ocupam.
const LARGURAS: [u32; 2] = [4096, 8192];
const ALTURA_MAX: u32 = 16384;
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
/// Os títulos do tema Matrix: a Chakra Petch (OFL), de cantos cortados, montada por
/// `montar_titulo.py`. Cada peso é uma família.
pub const TITULO: &str = "Vitrine Titulo";
pub const TITULO_FORTE: &str = "Vitrine Titulo Forte";
const LETRAS: [&[u8]; 9] = [
    include_bytes!("../assets/console/fontes/tungsten-sans-regular.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-medium.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-semibold.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-sans-bold.ttf"),
    // A Lato Bold (OFL) dos rótulos do tema PS5ish.
    include_bytes!("../assets/console/fontes/lato-bold.ttf"),
    // As duas do tema PS5ish, cortadas da Open Sans variável (OFL) por `montar_ps.py`: a fina
    // dos textos e a forte dos títulos, no peso que a dash do console usa.
    include_bytes!("../assets/console/fontes/tungsten-ps-fina.ttf"),
    include_bytes!("../assets/console/fontes/tungsten-ps-forte.ttf"),
    include_bytes!("../assets/console/fontes/titulo-media.ttf"),
    include_bytes!("../assets/console/fontes/titulo-forte.ttf"),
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
    /// O passo das letras tem fração de pixel (as do tema PS5ish): a caneta não anda em pixels
    /// inteiros, e cada letra é desenhada no meio pixel mais perto dela.
    fracao: bool,
    meias: Option<Box<[Glyph; 256]>>,
}

/// Onde fica, em `Font::glyphs`, a mesma letra desenhada meio pixel à direita.
fn meia(ch: char) -> char { char::from_u32(0x10_0000 + (ch as u32 & 0xffff)).unwrap_or(ch) }
/// Acima deste tamanho meio pixel não se nota, e a segunda cópia só ocuparia o atlas.
const MEIA_ATE: u32 = 48;

/// As letras do tema PS5ish, com o espaçamento de verdade em vez do arredondado do GDI.
fn com_fracao(familia: Option<&str>) -> bool { familia == Some(crate::ps5ish::FINA) || familia == Some(crate::ps5ish::FORTE) }

impl Font {
    pub fn glyph(&self, ch: char) -> Glyph {
        let code = ch as u32;
        if code < 256 {
            return self.latin[code as usize];
        }
        *self.glyphs.get(&ch).unwrap_or(&self.fallback)
    }

    /// O desenho de `ch` para a caneta em `pen`, e onde ele começa.
    pub fn na_caneta(&self, ch: char, pen: f32) -> (Glyph, f32) {
        if !self.fracao { return (self.glyph(ch), pen); }
        if self.meias.is_none() { return (self.glyph(ch), pen.round()); }
        let metades = (pen * 2.0).round();
        let inteiro = (metades * 0.5).floor();
        if metades * 0.5 == inteiro { return (self.glyph(ch), inteiro); }
        let g = match (&self.meias, ch as u32) {
            (Some(m), c) if c < 256 => m[c as usize],
            _ => self.glyphs.get(&meia(ch)).copied().unwrap_or_else(|| self.glyph(ch)),
        };
        (g, inteiro)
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

/// Uma variante a desenhar: as letras dela, a fonte do GDI e as medidas da linha.
struct Pedido { key: FontKey, letras: Vec<char>, logfont: LOGFONTW, linha: f32, ascent: f32 }

/// Uma letra desenhada: a tinta e quanto a caneta anda. `meia`: a cópia meio pixel à direita.
struct Letra { ch: char, meia: bool, passo: f32, tinta: Tinta }

/// Rasteriza todas as variantes pedidas num atlas só.
///
/// A família é procurada na ordem dada; a primeira instalada vence. O Omakade
/// pede "monospace" ao sistema, e no Windows o equivalente é o Consolas.
///
/// AS LETRAS SÃO DESENHADAS UMA VEZ, em várias threads, e só depois se escolhe a textura. Antes
/// cada tamanho de textura era tentado desenhando tudo de novo, em fila: em 4K, nove vezes,
/// seis segundos na primeira abertura de cada versão. E cada letra ocupava a linha inteira, com
/// o vazio em volta: a textura de 4K tinha 134 MB, relidos e copiados para a placa em toda
/// abertura. Agora entra só a tinta (`Tinta`), e as letras vão por altura, sem prateleira vazia.
pub fn build(families: &[&str], keys: &[FontKey]) -> windows::core::Result<Atlas> {
    let pedidos = unsafe { pedidos(families, keys) };
    let desenhadas = unsafe { desenhar(&pedidos) }?;
    crate::boot_mark("[atlas] letras desenhadas");
    arrumar(keys, &pedidos, &desenhadas)
        .ok_or_else(|| windows::core::Error::new(windows::Win32::Foundation::E_OUTOFMEMORY, "o atlas de letras não coube na maior textura"))
}

/// O que desenhar para cada variante, uma vez cada (temas diferentes pedem a mesma).
unsafe fn pedidos(families: &[&str], keys: &[FontKey]) -> Vec<Pedido> {
    let screen = GetDC(None);
    let dc = HDC(CreateCompatibleDC(screen).0);
    ReleaseDC(None, screen);

    registrar_fontes();
    let family = pick_family(dc, families);
    let chars = charset();
    let symbols = { pick_family(dc, &[crate::system_icons::FONT, crate::system_icons::RESERVA, "Segoe MDL2 Assets"]) };

    let finos = { pick_family(dc, FINOS) };
    // Os do guia e do teclado do Xbox só nos dois tamanhos dele: o menor é do menu do PS5ish.
    let mut chars_finos: Vec<char> = crate::system_icons::GLYPHS.to_vec();
    let menor_fino = keys.iter().filter(|k| k.family == Some(crate::system_icons::RESERVA)).map(|k| k.px).min();
    for c in crate::xboxish::DO_WINDOWS.iter().chain(&crate::xboxish::DO_TECLADO) { if !chars_finos.contains(c) { chars_finos.push(*c); } }
    let chars_titulo: Vec<char> = crate::xboxish::DO_TITULO.chars().collect();
    // A do título do teclado e a hora da troca de aplicativo.
    let chars_meia: Vec<char> = crate::xboxish::DO_TITULO.chars().chain("0123456789:".chars()).collect();
    let chars_loja: Vec<char> = crate::xboxish::DA_LOJA.chars().collect();
    // A maior das seminegritas só escreve o título das páginas.
    let so_titulo = keys.iter().filter(|k| k.family == Some(crate::xboxish::LOJA_MEIA)).map(|k| k.px).max();

    let mut out: Vec<Pedido> = Vec::with_capacity(keys.len());
    for key in keys {
        if out.iter().any(|p| p.key == *key) { continue; }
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
            else if key.family == Some(crate::ps5_icones::FONT) { crate::ps5_icones::GLYPHS }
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
        let antes = SelectObject(dc, HGDIOBJ(font.0));
        let mut metrics = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, antes);
        let _ = DeleteObject(HGDIOBJ(font.0));
        out.push(Pedido { key: *key, letras: chars.to_vec(), logfont, linha: metrics.tmHeight as f32, ascent: metrics.tmAscent as f32 });
    }
    let _ = DeleteDC(dc);
    out
}

/// As letras de cada pedido, na ordem. Cada thread tem as folhas dela.
unsafe fn desenhar(pedidos: &[Pedido]) -> windows::core::Result<Vec<Vec<Letra>>> {
    const POR_VEZ: usize = 32;
    let pedacos: Vec<(usize, &[char])> = pedidos.iter().enumerate().flat_map(|(i, p)| p.letras.chunks(POR_VEZ).map(move |c| (i, c))).collect();
    let prontos = crate::installed::em_paralelo(&pedacos, |&(i, letras)| -> windows::core::Result<Vec<Letra>> {
        let p = &pedidos[i];
        if !com_fracao(p.key.family) { return folha_inteira(&p.logfont, letras); }
        let rascunho = Rascunho::novo(&p.logfont)?;
        let mut out = Vec::with_capacity(letras.len() * 2);
        for &ch in letras {
            let (passo, [no_pixel, no_meio]) = rascunho.letra(ch, p.key.px);
            out.push(Letra { ch, meia: false, passo, tinta: no_pixel });
            if p.key.px <= MEIA_ATE { out.push(Letra { ch, meia: true, passo, tinta: no_meio }); }
        }
        Ok(out)
    });
    let mut out: Vec<Vec<Letra>> = pedidos.iter().map(|_| Vec::new()).collect();
    for (&(i, _), letras) in pedacos.iter().zip(prontos) { out[i].extend(letras?); }
    Ok(out)
}

/// As letras de passo inteiro: uma por vez na folha, cada uma na célula que o GDI mede.
unsafe fn folha_inteira(logfont: &LOGFONTW, letras: &[char]) -> windows::core::Result<Vec<Letra>> {
    let screen = GetDC(None);
    let dc = HDC(CreateCompatibleDC(screen).0);
    ReleaseDC(None, screen);
    let font = CreateFontIndirectW(logfont);
    let fonte_antes = SelectObject(dc, HGDIOBJ(font.0));
    let medidas: Vec<SIZE> = letras.iter().map(|ch| {
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, ch.encode_utf16(&mut [0; 2]), &mut size);
        size
    }).collect();
    let largura = medidas.iter().map(|s| s.cx).max().unwrap_or(0).max(0) + PAD * 2;
    let altura = medidas.iter().map(|s| s.cy).max().unwrap_or(0).max(0) + PAD * 2;

    // 32 bits por pixel, de cima para baixo, para que a linha 0 seja a de cima.
    let mut header = BITMAPINFO::default();
    header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    (header.bmiHeader.biWidth, header.bmiHeader.biHeight) = (largura, -altura);
    (header.bmiHeader.biPlanes, header.bmiHeader.biBitCount) = (1, 32);
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bitmap = match CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(b) => b,
        Err(e) => {
            SelectObject(dc, fonte_antes);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = DeleteDC(dc);
            return Err(e);
        }
    };
    let bitmap_antes = SelectObject(dc, HGDIOBJ(bitmap.0));
    // Fundo preto, texto branco: o canal de cor vira a cobertura do glifo.
    SetTextColor(dc, COLORREF(0x00ff_ffff));
    SetBkColor(dc, COLORREF(0x0000_0000));
    SetBkMode(dc, OPAQUE);
    SetTextAlign(dc, TA_LEFT | TA_TOP);

    let out = letras.iter().zip(&medidas).map(|(&ch, size)| {
        let mut buffer = [0u16; 2];
        let encoded: &[u16] = ch.encode_utf16(&mut buffer);
        let (w, h) = (size.cx + PAD * 2, size.cy + PAD * 2);
        let _ = PatBlt(dc, 0, 0, largura, altura, BLACKNESS);
        // Fontes substitutas podem exceder a célula medida: o que passa dela não entra.
        let clip = RECT { left: 0, top: 0, right: w, bottom: h };
        let _ = ExtTextOutW(dc, PAD, PAD, ETO_CLIPPED, Some(&clip), PCWSTR(encoded.as_ptr()), encoded.len() as u32, None);
        // O GDI agrupa os desenhos: sem isto a CPU leria a letra pela metade.
        let _ = GdiFlush();
        let linhas: Vec<&[u32]> = (0..h).map(|y| std::slice::from_raw_parts((bits as *const u32).add((y * largura) as usize), w as usize)).collect();
        Letra { ch, meia: false, passo: size.cx as f32, tinta: Tinta::inteira(&linhas) }
    }).collect();

    SelectObject(dc, bitmap_antes);
    SelectObject(dc, fonte_antes);
    for o in [HGDIOBJ(bitmap.0), HGDIOBJ(font.0)] { let _ = DeleteObject(o); }
    let _ = DeleteDC(dc);
    Ok(out)
}

/// Escolhe a textura e põe as letras nela, das mais altas às mais baixas. `None`: não coube.
fn arrumar(keys: &[FontKey], pedidos: &[Pedido], desenhadas: &[Vec<Letra>]) -> Option<Atlas> {
    let mut ordem: Vec<(usize, usize)> = desenhadas.iter().enumerate()
        .flat_map(|(p, l)| l.iter().enumerate().filter(|(_, l)| l.tinta.w > 0).map(move |(i, _)| (p, i))).collect();
    ordem.sort_by_key(|&(p, i)| std::cmp::Reverse((desenhadas[p][i].tinta.h, desenhadas[p][i].tinta.w)));
    let (lado, altura, lugares) = LARGURAS.into_iter().find_map(|lado| {
        let (mut x, mut y, mut prateleira) = (0usize, 0usize, 0usize);
        let mut lugares = Vec::with_capacity(ordem.len());
        for &(p, i) in &ordem {
            let t = &desenhadas[p][i].tinta;
            if t.w > lado as usize { return None; }
            if x + t.w > lado as usize { (x, y, prateleira) = (0, y + prateleira + 1, 0); }
            lugares.push((x, y));
            x += t.w + 1;
            prateleira = prateleira.max(t.h);
        }
        let altura = (y + prateleira).max(1).next_multiple_of(64) as u32;
        (altura <= ALTURA_MAX).then_some((lado, altura, lugares))
    })?;

    let mut coverage = vec![0u8; lado as usize * altura as usize];
    let mut glyphs: Vec<HashMap<char, Glyph>> = desenhadas.iter().map(|l| HashMap::with_capacity(l.len())).collect();
    let chave = |l: &Letra| if l.meia { meia(l.ch) } else { l.ch };
    // As sem tinta (os espaços) só andam a caneta.
    for (p, letras) in desenhadas.iter().enumerate() {
        for l in letras.iter().filter(|l| l.tinta.w == 0) { glyphs[p].insert(chave(l), Glyph { advance: l.passo, ..Default::default() }); }
    }
    for (&(p, i), &(x, y)) in ordem.iter().zip(&lugares) {
        let l = &desenhadas[p][i];
        let t = &l.tinta;
        for linha in 0..t.h {
            let de = (y + linha) * lado as usize + x;
            coverage[de..de + t.w].copy_from_slice(&t.tinta[linha * t.w..(linha + 1) * t.w]);
        }
        glyphs[p].insert(chave(l), Glyph {
            u0: x as f32 / lado as f32, v0: y as f32 / altura as f32,
            u1: (x + t.w) as f32 / lado as f32, v1: (y + t.h) as f32 / altura as f32,
            w: t.w as f32, h: t.h as f32, left: t.x as f32, top: t.y as f32, advance: l.passo,
        });
    }
    let fonts = keys.iter().map(|k| {
        let p = pedidos.iter().position(|p| p.key == *k).expect("toda variante tem pedido");
        let fallback = glyphs[p].get(&' ').copied().unwrap_or_default();
        Font::from_parts(k.px, pedidos[p].linha, pedidos[p].ascent, glyphs[p].clone(), fallback)
    }).collect();
    Some(Atlas { side: lado, altura, coverage, fonts })
}

/// Uma folha à parte, com o dobro da largura: dela saem a letra no pixel inteiro e a mesma
/// letra meio pixel à direita, que o GDI sozinho não desenha.
struct Rascunho { dc: HDC, bitmap: HBITMAP, antes: HGDIOBJ, bits: *const u32, letra: HFONT, medida: HFONT }

impl Rascunho {
    const W: i32 = 1400;
    const H: i32 = 640;
    /// O corpo em que os passos são medidos: o da própria fonte, sem arredondamento que se note.
    const CORPO: i32 = 2048;

    unsafe fn novo(l: &LOGFONTW) -> windows::core::Result<Self> {
        let screen = GetDC(None);
        let dc = HDC(CreateCompatibleDC(screen).0);
        ReleaseDC(None, screen);
        let mut header = BITMAPINFO::default();
        header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        (header.bmiHeader.biWidth, header.bmiHeader.biHeight) = (Self::W, -Self::H);
        (header.bmiHeader.biPlanes, header.bmiHeader.biBitCount) = (1, 32);
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let antes = SelectObject(dc, HGDIOBJ(bitmap.0));
        SetTextColor(dc, COLORREF(0x00ff_ffff));
        SetBkMode(dc, TRANSPARENT);
        SetTextAlign(dc, TA_LEFT | TA_TOP);
        SetGraphicsMode(dc, GM_ADVANCED);
        Ok(Self { dc, bitmap, antes, bits: bits as *const u32, letra: CreateFontIndirectW(l), medida: CreateFontIndirectW(&LOGFONTW { lfHeight: -Self::CORPO, ..*l }) })
    }

    /// O passo exato de uma letra e a tinta dela, no pixel inteiro e meio pixel à direita.
    unsafe fn letra(&self, ch: char, px: u32) -> (f32, [Tinta; 2]) {
        let mut buffer = [0u16; 2];
        let encoded: &[u16] = ch.encode_utf16(&mut buffer);
        let mut size = SIZE::default();
        let _ = ModifyWorldTransform(self.dc, None, MWT_IDENTITY);
        SelectObject(self.dc, HGDIOBJ(self.medida.0));
        let _ = GetTextExtentPoint32W(self.dc, encoded, &mut size);
        let advance = size.cx as f32 * px as f32 / Self::CORPO as f32;
        SelectObject(self.dc, HGDIOBJ(self.letra.0));
        let _ = GetTextExtentPoint32W(self.dc, encoded, &mut size);
        // Um pixel a mais: a cópia deslocada termina meio pixel adiante.
        let w = ((advance.ceil() as i32).max(size.cx) + 1 + PAD * 2).min(Self::W / 2 - 2);
        let h = (size.cy + PAD * 2).min(Self::H);
        let _ = PatBlt(self.dc, 0, 0, w * 2 + 2, h, BLACKNESS);
        let dobro = XFORM { eM11: 2.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: 0.0, eDy: 0.0 };
        let _ = SetWorldTransform(self.dc, &dobro);
        let _ = ExtTextOutW(self.dc, PAD, PAD, ETO_OPTIONS(0), None, PCWSTR(encoded.as_ptr()), encoded.len() as u32, None);
        let _ = GdiFlush();
        let linhas: Vec<&[u32]> = (0..h).map(|y| std::slice::from_raw_parts(self.bits.add((y * Self::W) as usize), 2 * w as usize)).collect();
        (advance, [Tinta::nova(&linhas, 0), Tinta::nova(&linhas, 1)])
    }
}

/// A tinta de uma letra sem o vazio em volta, a não ser um pixel para o filtro da placa.
#[derive(Default, Debug, PartialEq)]
struct Tinta { x: i32, y: i32, w: usize, h: usize, tinta: Vec<u8> }

impl Tinta {
    /// `linhas`: a célula inteira, com a letra começando em `PAD`.
    fn inteira(linhas: &[&[u32]]) -> Self {
        let cheia = |l: &&[u32]| l.iter().any(|v| v & 0xff != 0);
        let (Some(y0), Some(y1)) = (linhas.iter().position(cheia), linhas.iter().rposition(cheia)) else { return Self::default() };
        let (mut x0, mut x1) = (usize::MAX, 0);
        for l in &linhas[y0..=y1] {
            if let Some(i) = l.iter().position(|v| v & 0xff != 0) { x0 = x0.min(i); }
            if let Some(i) = l.iter().rposition(|v| v & 0xff != 0) { x1 = x1.max(i); }
        }
        let (w, h) = (x1 - x0 + 3, y1 - y0 + 3);
        let mut tinta = vec![0u8; w * h];
        for (y, l) in linhas[y0..=y1].iter().enumerate() {
            for x in x0..=x1 { tinta[(y + 1) * w + x - x0 + 1] = l[x] as u8; }
        }
        Self { x: x0 as i32 - 1 - PAD, y: y0 as i32 - 1 - PAD, w, h, tinta }
    }

    /// `linhas`: a letra com o dobro da largura. `anda`: quantos meios pixels à direita.
    fn nova(linhas: &[&[u32]], anda: usize) -> Self {
        let cheia = |l: &&[u32]| l.iter().any(|v| v & 0xff != 0);
        let (Some(y0), Some(y1)) = (linhas.iter().position(cheia), linhas.iter().rposition(cheia)) else { return Self::default() };
        let (mut a, mut b) = (usize::MAX, 0);
        for l in &linhas[y0..=y1] {
            if let Some(i) = l.iter().position(|v| v & 0xff != 0) { a = a.min(i); }
            if let Some(i) = l.iter().rposition(|v| v & 0xff != 0) { b = b.max(i); }
        }
        let (x0, x1) = ((a + anda) / 2, (b + anda) / 2);
        let (w, h) = (x1 - x0 + 3, y1 - y0 + 3);
        let mut tinta = vec![0u8; w * h];
        for (y, l) in linhas[y0..=y1].iter().enumerate() {
            let ponto = |i: usize| i.checked_sub(anda).and_then(|i| l.get(i)).map_or(0, |v| v & 0xff);
            for x in x0..=x1 { tinta[(y + 1) * w + x - x0 + 1] = ((ponto(2 * x) + ponto(2 * x + 1) + 1) / 2) as u8; }
        }
        Self { x: x0 as i32 - 1 - PAD, y: y0 as i32 - 1 - PAD, w, h, tinta }
    }
}

impl Drop for Rascunho {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            SelectObject(self.dc, GetStockObject(SYSTEM_FONT));
            for o in [HGDIOBJ(self.bitmap.0), HGDIOBJ(self.letra.0), HGDIOBJ(self.medida.0)] { let _ = DeleteObject(o); }
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A letra de verdade do console é paga e não vem no Tungsten. Quem tem a licença dela põe os
/// arquivos em `%LOCALAPPDATA%\Vitrine\fontes-ps5`, e o tema PS5ish passa a usá-los: um para os
/// textos (Light, ou Roman) e um para os títulos (Bold, ou Medium).
fn letras_da_pessoa(pasta: &std::path::Path) -> [Option<Vec<u8>>; 2] {
    let arquivos: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(pasta).into_iter().flatten().flatten()
        .map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path()))
        .filter(|(n, _)| (n.ends_with(".ttf") || n.ends_with(".otf")) && !n.contains("italic") && !n.contains("condensed")).collect();
    let acha = |pesos: &[&str], familia: &str| pesos.iter().find_map(|p| {
        let (_, caminho) = arquivos.iter().find(|(n, _)| n.contains(p) && !(*p == "light" && n.contains("ultralight")) && !(*p == "bold" && (n.contains("semibold") || n.contains("extrabold"))))?;
        com_nome(&std::fs::read(caminho).ok()?, familia)
    });
    [acha(&["light", "roman", "regular"], crate::ps5ish::FINA), acha(&["bold", "medium"], crate::ps5ish::FORTE)]
}

/// A mesma fonte com o nome `familia` e as medidas de linha das letras daqui, para as linhas do
/// tema continuarem no lugar. `None` se o arquivo não for uma fonte que se entenda.
fn com_nome(b: &[u8], familia: &str) -> Option<Vec<u8>> {
    let u16_em = |b: &[u8], i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_em = |b: &[u8], i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize);
    if !matches!(b.get(..4)?, [0, 1, 0, 0] | b"OTTO" | b"true") { return None; }
    let mut tabelas: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for i in 0..u16_em(b, 4)? as usize {
        let r = 12 + i * 16;
        let (de, n) = (u32_em(b, r + 8)?, u32_em(b, r + 12)?);
        let nome: [u8; 4] = b.get(r..r + 4)?.try_into().ok()?;
        // A assinatura do arquivo não vale mais depois de mexer nele.
        if &nome != b"DSIG" { tabelas.push((nome, b.get(de..de.checked_add(n)?)?.to_vec())); }
    }
    let tabela = |v: &Vec<([u8; 4], Vec<u8>)>, n: &[u8; 4]| v.iter().position(|t| &t.0 == n);
    let (head, os2, hhea, name) = (tabela(&tabelas, b"head")?, tabela(&tabelas, b"OS/2")?, tabela(&tabelas, b"hhea")?, tabela(&tabelas, b"name")?);
    tabela(&tabelas, b"cmap")?;
    let corpo = u16_em(&tabelas[head].1, 18)? as u32;
    if !(16..=16384).contains(&corpo) || tabelas[head].1.len() < 54 || tabelas[os2].1.len() < 78 || tabelas[hhea].1.len() < 36 { return None; }
    let (sobe, desce) = ((corpo * 2302 / 2048) as u16, (corpo * 651 / 2048) as u16);
    let mut poe = |t: usize, i: usize, v: u16| tabelas[t].1[i..i + 2].copy_from_slice(&v.to_be_bytes());
    poe(head, 44, 0); // sem estilo
    poe(os2, 4, 400);
    poe(os2, 62, 0x40);
    poe(os2, 74, sobe);
    poe(os2, 76, desce);
    poe(hhea, 4, sobe);
    poe(hhea, 6, (desce as i16).wrapping_neg() as u16);
    poe(hhea, 8, 0);
    let utf16 = |s: &str| s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect::<Vec<u8>>();
    let nomes = [(1u16, familia.to_string()), (2, "Regular".into()), (3, familia.into()), (4, familia.into()), (6, familia.replace(' ', ""))];
    let (mut registros, mut textos) = (Vec::new(), Vec::new());
    for (id, texto) in &nomes {
        let t = utf16(texto);
        for v in [3u16, 1, 0x409, *id, t.len() as u16, textos.len() as u16] { registros.extend(v.to_be_bytes()); }
        textos.extend(t);
    }
    let mut novo: Vec<u8> = [0u16, nomes.len() as u16, 6 + registros.len() as u16].iter().flat_map(|v| v.to_be_bytes()).collect();
    novo.extend(registros);
    novo.extend(textos);
    tabelas[name].1 = novo;
    let mut saida = b[..4].to_vec();
    let n = tabelas.len() as u16;
    let log = 15 - n.leading_zeros() as u16;
    let faixa = 16u16 << log;
    for v in [n, faixa, log, (n * 16).wrapping_sub(faixa)] { saida.extend(v.to_be_bytes()); }
    let mut em = 12 + tabelas.len() * 16;
    for (nome, dados) in &tabelas {
        let soma = dados.chunks(4).fold(0u32, |s, c| { let mut q = [0; 4]; q[..c.len()].copy_from_slice(c); s.wrapping_add(u32::from_be_bytes(q)) });
        saida.extend(nome);
        for v in [soma, em as u32, dados.len() as u32] { saida.extend(v.to_be_bytes()); }
        em += dados.len().next_multiple_of(4);
    }
    for (_, dados) in &tabelas {
        saida.extend(dados);
        saida.resize(saida.len().next_multiple_of(4), 0);
    }
    Some(saida)
}

/// Os pictogramas do Tungsten vêm numa fonte própria, dentro do executável
/// (`assets/console/icones`, ver `system_icons`). Ela entra só neste processo:
/// nada é instalado no Windows. Uma vez; se falhar, o Segoe do sistema, que tem
/// os mesmos códigos, desenha no lugar.
pub(crate) fn registrar_fontes() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| unsafe {
        // Nos testes, sempre as da casa.
        let pasta = std::env::var_os("LOCALAPPDATA").filter(|_| !cfg!(test)).map(|d| std::path::PathBuf::from(d).join("Vitrine").join("fontes-ps5"));
        let da_pessoa = pasta.map(|p| letras_da_pessoa(&p)).unwrap_or_default();
        let letras = LETRAS.iter().enumerate().map(|(i, l)| i.checked_sub(5).and_then(|i| da_pessoa.get(i)?.as_deref()).unwrap_or(l));
        for fonte in [crate::system_icons::ARQUIVO, crate::ps5_icones::ARQUIVO, crate::xboxish::ARQUIVO].into_iter().chain(letras) {
            let mut quantas = 0u32;
            let _ = AddFontMemResourceEx(fonte.as_ptr().cast(), fonte.len() as u32, None, &mut quantas);
        }
    });
}

/// A largura de cada letra de `familia`, em partes do corpo e sem o arredondamento do atlas.
pub fn larguras_exatas(familia: &str, chars: impl Iterator<Item = char>) -> HashMap<char, f32> {
    const CORPO: i32 = 2048;
    // SAFETY: a folha e a fonte são criadas, usadas e soltas aqui.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut l = LOGFONTW { lfHeight: -CORPO, lfWeight: 400, ..Default::default() };
        for (i, u) in familia.encode_utf16().take(31).enumerate() { l.lfFaceName[i] = u; }
        let fonte = CreateFontIndirectW(&l);
        let antes = SelectObject(dc, HGDIOBJ(fonte.0));
        let feitas = chars.map(|c| {
            let (mut b, mut size) = ([0u16; 2], SIZE::default());
            let _ = GetTextExtentPoint32W(HDC(dc.0), c.encode_utf16(&mut b), &mut size);
            (c, size.cx as f32 / CORPO as f32)
        }).collect();
        SelectObject(dc, antes);
        let _ = DeleteObject(HGDIOBJ(fonte.0));
        let _ = DeleteDC(dc);
        feitas
    }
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

const CACHE_MAGIC: &[u8; 8] = b"VTATLAS5";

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
    h.update([0xfd]);
    for ch in crate::ps5_icones::GLYPHS { h.update((*ch as u32).to_le_bytes()); }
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
    let altura = r.u32()?;
    if !LARGURAS.contains(&side) || altura == 0 || altura > ALTURA_MAX { return None; }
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
    let mut coverage = Vec::with_capacity(side_us * altura as usize);
    coverage.extend_from_slice(rows);
    coverage.resize(side_us * altura as usize, 0);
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
        let fracao = glyphs.values().any(|g| g.advance.fract() != 0.0);
        let meias = glyphs.contains_key(&meia('a')).then(|| {
            let mut v = latin.clone();
            for (code, slot) in v.iter_mut().enumerate() {
                if let Some(g) = char::from_u32(code as u32).and_then(|c| glyphs.get(&meia(c))) { *slot = *g; }
            }
            v
        });
        Font { px, line_height, ascent, glyphs, fallback, latin, fracao, meias }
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

    /// Numa tela grande as letras passam da textura menor: ela cresce em vez de derrubar o app.
    #[test]
    fn o_atlas_cabe_nas_telas_grandes() {
        for largura in [1280.0, 1920.0, 3840.0, 5120.0, 7680.0] {
            let quando = std::time::Instant::now();
            let (atlas, _) = crate::build_atlas(largura).unwrap();
            println!("{largura}: {:?}", quando.elapsed());
            let lado = atlas.side as usize;
            let usado = atlas.coverage.iter().rposition(|&c| c > 0).unwrap_or(0) / lado + 1;
            println!("{largura}: {usado} de {} linhas", atlas.altura);
            assert!(usado <= atlas.altura as usize);
        }
    }

    /// Cada letra tem o lugar só dela, com a borda vazia que o filtro da placa pede, e a
    /// variante pedida duas vezes aponta para as mesmas letras.
    #[test]
    fn as_letras_nao_se_encostam_na_textura() {
        let lisa = FontKey { px: 40, weight: Weight::Normal, family: Some(crate::ps5ish::FORTE) };
        let atlas = build(&[FAMILIA, "Segoe UI", "Arial"], &[FontKey::new(20, Weight::Bold), lisa, FontKey::new(20, Weight::Bold)]).unwrap();
        let (lado, altura) = (atlas.side as usize, atlas.altura as usize);
        let mut dono = vec![0u32; lado * altura];
        for (f, fonte) in atlas.fonts[..2].iter().enumerate() {
            assert!(fonte.glyph('A').w > 0.0 && fonte.glyph(' ').w == 0.0 && fonte.glyph(' ').advance > 0.0);
            for (n, g) in fonte.glyphs.values().filter(|g| g.w > 0.0).enumerate() {
                let eu = (f as u32 + 1) << 16 | n as u32;
                let (x, y) = ((g.u0 * lado as f32).round() as usize, (g.v0 * altura as f32).round() as usize);
                let (w, h) = (g.w as usize, g.h as usize);
                for dy in 0..h {
                    for dx in 0..w {
                        let aqui = (y + dy) * lado + x + dx;
                        assert_eq!(dono[aqui], 0);
                        dono[aqui] = eu;
                        if dx == 0 || dy == 0 || dx == w - 1 || dy == h - 1 { assert_eq!(atlas.coverage[aqui], 0); }
                    }
                }
            }
        }
        for ch in charset() { assert!(same_glyph(&atlas.fonts[0].glyph(ch), &atlas.fonts[2].glyph(ch))); }
    }

    /// Os ícones e as letras do PS5ish vêm das fontes daqui, e não de uma substituta.
    #[test]
    fn as_fontes_do_ps5ish_sao_as_da_casa() {
        registrar_fontes();
        for (familia, arquivo) in [(crate::ps5_icones::FONT, crate::ps5_icones::ARQUIVO), (crate::ps5ish::FINA, LETRAS[5]), (crate::ps5ish::FORTE, LETRAS[6])] {
            unsafe {
                let screen = GetDC(None);
                let dc = CreateCompatibleDC(screen);
                ReleaseDC(None, screen);
                let mut logfont = LOGFONTW { lfHeight: -30, lfWeight: 400, lfQuality: ANTIALIASED_QUALITY, ..Default::default() };
                for (i, u) in familia.encode_utf16().enumerate() { logfont.lfFaceName[i] = u; }
                let font = CreateFontIndirectW(&logfont);
                let antes = SelectObject(dc, HGDIOBJ(font.0));
                assert_eq!(GetFontData(dc, 0, 0, None, 0) as usize, arquivo.len(), "{familia}");
                SelectObject(dc, antes);
                let _ = DeleteObject(HGDIOBJ(font.0));
                let _ = DeleteDC(dc);
            }
        }
    }

    /// O passo é o da fonte, com a fração; e a cópia de meio pixel tem a mesma tinta, mais à direita.
    #[test]
    fn as_letras_do_ps5ish_andam_em_fracao_de_pixel() {
        let atlas = build(&["Segoe UI"], &[FontKey { px: 30, weight: Weight::Normal, family: Some(crate::ps5ish::FINA) }, FontKey { px: 60, weight: Weight::Normal, family: Some(crate::ps5ish::FINA) }]).unwrap();
        let (f, grande) = (atlas.font(0), atlas.font(1));
        // Medido no console em 4K: "Set Time Until PS5 Enters Rest Mode", de ponta a ponta.
        assert!((f.measure("Set Time Until PS5 Enters Rest Mode") - 489.0).abs() < 4.0, "{}", f.measure("Set Time Until PS5 Enters Rest Mode"));
        assert!((grande.measure("abc") - 2.0 * f.measure("abc")).abs() < 0.1);
        assert!(grande.meias.is_none() && f.meias.is_some());
        let meio = |g: Glyph| {
            let (x0, y0) = ((g.u0 * atlas.side as f32).round() as usize, (g.v0 * atlas.altura as f32).round() as usize);
            let (mut soma, mut peso) = (0.0, 0.0);
            for y in 0..g.h as usize { for x in 0..g.w as usize { let v = atlas.coverage[(y0 + y) * atlas.side as usize + x0 + x] as f64; soma += v; peso += v * x as f64; } }
            (soma, peso / soma + g.left as f64)
        };
        for ch in ['a', 'l', 'W', 'ç', '8'] {
            let ((a, x), (b, y)) = (meio(f.na_caneta(ch, 10.0).0), meio(f.na_caneta(ch, 10.5).0));
            assert!((a - b).abs() < a * 0.02, "{ch}: a tinta mudou de {a} para {b}");
            assert!((y - x - 0.5).abs() < 0.08, "{ch}: andou {}", y - x);
        }
        assert_eq!((f.na_caneta('a', 10.2).1, f.na_caneta('a', 10.9).1, grande.na_caneta('a', 10.6).1), (10.0, 11.0, 11.0));
    }

    /// Uma fonte da pessoa entra no lugar das nossas, com o nome e a linha delas.
    #[test]
    fn a_fonte_da_pessoa_toma_o_lugar() {
        let pasta = std::env::temp_dir().join(format!("vitrine-fontes-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for (nome, dados) in [("SST-UltraLight.ttf", LETRAS[3]), ("SST-Light.ttf", LETRAS[0]), ("SST-Bold.otf", &b"nada"[..]), ("SST-Medium.ttf", LETRAS[3])] { std::fs::write(pasta.join(nome), dados).unwrap(); }
        let [fina, forte] = letras_da_pessoa(&pasta);
        let _ = std::fs::remove_dir_all(&pasta);
        // O Bold estragado não serve: vale o Medium.
        let _ = forte.expect("o Medium");
        let fonte = com_nome(&fina.unwrap(), "Letra de Teste").unwrap();
        unsafe {
            let mut quantas = 0u32;
            assert!(!AddFontMemResourceEx(fonte.as_ptr().cast(), fonte.len() as u32, None, &mut quantas).is_invalid());
            let dc = CreateCompatibleDC(None);
            let mut l = LOGFONTW { lfHeight: -2048, lfWeight: 400, ..Default::default() };
            for (i, u) in "Letra de Teste".encode_utf16().enumerate() { l.lfFaceName[i] = u; }
            let font = CreateFontIndirectW(&l);
            let antes = SelectObject(dc, HGDIOBJ(font.0));
            let mut m = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut m);
            assert_eq!(GetFontData(dc, 0, 0, None, 0) as usize, fonte.len(), "o Windows achou a fonte pelo nome novo");
            assert!((m.tmAscent - 2302).abs() < 4 && (m.tmDescent - 651).abs() < 4, "{} {}", m.tmAscent, m.tmDescent);
            SelectObject(dc, antes);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = DeleteDC(dc);
        }
        for corte in [0, 3, 11, 40, 200, 5000] { let _ = com_nome(&LETRAS[0][..corte], "x"); }
    }

    /// De U+F000 a U+F0FF o GDI lê o código como o byte baixo dele, e o ícone vinha trocado por
    /// três pontos. Todos têm de sair, com tinta e diferentes do que falta.
    #[test]
    fn os_icones_do_ps5ish_saem_um_a_um() {
        assert!(crate::ps5_icones::GLYPHS.iter().all(|&c| !(0xf000..=0xf0ff).contains(&(c as u32))));
        let atlas = build(&["Segoe UI"], &[FontKey { px: 42, weight: Weight::Normal, family: Some(crate::ps5_icones::FONT) }]).unwrap();
        let desenho = |ch: char| {
            let g = atlas.font(0).glyph(ch);
            let (x0, y0) = ((g.u0 * atlas.side as f32).round() as usize, (g.v0 * atlas.altura as f32).round() as usize);
            (y0..y0 + g.h as usize).flat_map(|y| (x0..x0 + g.w as usize).map(move |x| (x, y))).map(|(x, y)| atlas.coverage[y * atlas.side as usize + x]).collect::<Vec<u8>>()
        };
        let mut vistos = std::collections::HashSet::new();
        for &ch in crate::ps5_icones::GLYPHS {
            let d = desenho(ch);
            assert!(d.iter().map(|&v| v as u32).sum::<u32>() > 20 * 255, "{:x} sem tinta", ch as u32);
            assert!(vistos.insert(d), "{:x} saiu igual a outro", ch as u32);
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
