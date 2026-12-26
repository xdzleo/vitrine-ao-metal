//! As artes de um jogo de fora nos tamanhos e no jeito das artes nativas da Steam.
//!
//! O QUE UM JOGO NATIVO TEM (medido no `appcache/librarycache` do cliente):
//! - capa em pé, 600×900, cobrindo tudo;
//! - capa deitada (`library_header`), 920×430: a arte com o logo por cima;
//! - arte de fundo (`library_hero`), 1920×620 ou 3840×1240, SEM texto nenhum;
//! - logo, PNG transparente, com posição e tamanho próprios;
//! - ícone, quadrado e pequeno.
//!
//! JOGO QUE A LOJA TEM usa os arquivos dela, sem mexer em um byte. Aqui se monta o resto: a
//! caixa de um clássico (de proporção qualquer) numa capa 2:3, a arte de fundo cortada na
//! faixa, a deitada com o logo no meio, o logo sem as margens vazias.

use crate::atalhos::cobrir;
use crate::covers::{decode_to_rgba, image_size, init_com};

/// Uma imagem pronta: os bytes e a extensão com que a Steam a lê.
#[derive(Clone, Debug, PartialEq)]
pub struct Arte { pub bytes: Vec<u8>, pub ext: &'static str }

/// O arquivo como veio, se for uma imagem que a Steam lê.
pub fn como_veio(bytes: Vec<u8>) -> Option<Arte> {
    let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) { "jpg" } else { return None };
    init_com();
    image_size(&bytes).ok()?;
    Some(Arte { bytes, ext })
}

/// A imagem em RGBA cobrindo `w`×`h` sem esticar: o que sobra é cortado. `alto`: onde fica o
/// corte na vertical (0 mantém o topo, 0,5 o meio).
fn cobrindo(bytes: &[u8], w: u32, h: u32, alto: f32) -> Option<Vec<u8>> {
    init_com();
    let (sw, sh) = image_size(bytes).ok()?;
    let escala = (w as f64 / sw as f64).max(h as f64 / sh as f64);
    let (lw, lh) = (((sw as f64 * escala).round() as u32).max(w), ((sh as f64 * escala).round() as u32).max(h));
    // Uma tira de 1 por 10 mil pixels viraria uma imagem gigante.
    if lw as u64 * lh as u64 > 64 * 1024 * 1024 { return None; }
    let px = decode_to_rgba(bytes, lw, lh).ok()?;
    let (x0, y0) = ((lw - w) / 2, ((lh - h) as f32 * alto) as u32);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let i = (((y0 + y) * lw + x0) * 4) as usize;
        out.extend_from_slice(&px[i..i + (w * 4) as usize]);
    }
    Some(out)
}

/// A imagem bem borrada cobrindo `w`×`h`, em RGB.
fn borrada(bytes: &[u8], w: u32, h: u32, luz: f32) -> Option<Vec<u8>> {
    // Reduzida a poucos pixels na proporção do destino e esticada: um borrão largo e barato.
    let (pw, ph) = if w >= h { (24, (24 * h / w).max(6)) } else { ((24 * w / h).max(6), 24) };
    let pequena = cobrindo(bytes, pw, ph, 0.4)?;
    Some(cobrir(&pequena, pw, ph, w, h, luz))
}

fn rgb(rgba: &[u8]) -> Vec<u8> { rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() }

/// Põe `src` (RGBA, `w`×`h`) por cima do quadro RGB de largura `lw`, com a transparência dela.
fn por_cima(quadro: &mut [u8], lw: u32, src: &[u8], w: u32, h: u32, x0: u32, y0: u32) {
    for y in 0..h {
        for x in 0..w {
            let s = ((y * w + x) * 4) as usize;
            let d = (((y0 + y) * lw + x0 + x) * 3) as usize;
            let a = src[s + 3] as u32;
            if a == 0 || d + 3 > quadro.len() { continue; }
            for k in 0..3 { quadro[d + k] = ((src[s + k] as u32 * a + quadro[d + k] as u32 * (255 - a) + 127) / 255) as u8; }
        }
    }
}

fn jpeg(w: u32, h: u32, rgb: &[u8]) -> Option<Arte> {
    // O WIC grava em arquivo; o nome leva a thread, porque os testes rodam juntos.
    let temp = std::env::temp_dir().join(format!("matrix-arte-{}-{:?}.jpg", std::process::id(), std::thread::current().id()));
    let ok = crate::atalhos::gravar_jpeg(&temp, w, h, rgb);
    let bytes = std::fs::read(&temp).ok().filter(|b| ok && !b.is_empty());
    let _ = std::fs::remove_file(&temp);
    bytes.map(|bytes| Arte { bytes, ext: "jpg" })
}

/// Um PNG RGBA de 8 bits.
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut linhas = Vec::with_capacity((h * (w * 4 + 1)) as usize);
    for l in rgba.chunks_exact((w * 4) as usize) { linhas.push(0); linhas.extend_from_slice(l); }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(&linhas);
    let idat = z.finish().unwrap_or_default();
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut parte = |tipo: &[u8; 4], dados: &[u8]| {
        out.extend_from_slice(&(dados.len() as u32).to_be_bytes());
        let mut corpo = tipo.to_vec();
        corpo.extend_from_slice(dados);
        out.extend_from_slice(&corpo);
        out.extend_from_slice(&crate::atalhos::crc32(&corpo).to_be_bytes());
    };
    let mut cab = Vec::new();
    cab.extend_from_slice(&w.to_be_bytes());
    cab.extend_from_slice(&h.to_be_bytes());
    cab.extend_from_slice(&[8, 6, 0, 0, 0]);
    parte(b"IHDR", &cab);
    parte(b"IDAT", &idat);
    parte(b"IEND", &[]);
    out
}

/// A capa em pé, 600×900. Uma caixa quase 2:3 (DVD, PS2, PS3) é cortada um fio; a quadrada do
/// PS1 e a deitada do Super Nintendo entram inteiras, sobre a própria arte desfocada.
pub fn em_pe(bytes: &[u8]) -> Option<Arte> {
    init_com();
    let (sw, sh) = image_size(bytes).ok()?;
    let aspecto = sw as f32 / sh as f32;
    if (0.60..=0.76).contains(&aspecto) { return jpeg(600, 900, &rgb(&cobrindo(bytes, 600, 900, 0.5)?)); }
    let mut quadro = borrada(bytes, 600, 900, 0.45)?;
    let (w, h) = if aspecto > 0.6667 { (600, ((600.0 / aspecto).round() as u32).clamp(1, 900)) } else { (((900.0 * aspecto).round() as u32).clamp(1, 600), 900) };
    let nitida = decode_to_rgba(bytes, w, h).ok()?;
    por_cima(&mut quadro, 600, &nitida, w, h, (600 - w) / 2, (900 - h) / 2);
    jpeg(600, 900, &quadro)
}

/// A arte de fundo, na faixa da biblioteca. `texto`: a imagem tem título impresso (é a capa),
/// e aí entra desfocada, porque a arte de fundo nativa nunca tem texto.
pub fn fundo(bytes: &[u8], texto: bool) -> Option<Arte> {
    init_com();
    if texto { return jpeg(1920, 620, &borrada(bytes, 1920, 620, 0.62)?); }
    let (sw, sh) = image_size(bytes).ok()?;
    let (w, h) = if sw >= 3840 && sh >= 1240 { (3840, 1240) } else { (1920, 620) };
    // Um pouco acima do meio: é onde ficam os rostos nas artes de 16:9.
    jpeg(w, h, &rgb(&cobrindo(bytes, w, h, 0.38)?))
}

/// A capa deitada, 920×430, como as da loja: a arte com o logo por cima. Sem logo, a capa em
/// pé nítida no meio; sem capa, só a arte.
pub fn deitada(arte: &[u8], logo: Option<&[u8]>, capa: Option<&[u8]>) -> Option<Arte> {
    const W: u32 = 920;
    const H: u32 = 430;
    let logo = logo.and_then(|l| encaixar(l, 620, 250));
    let mut quadro = if logo.is_some() || capa.is_none() { rgb(&cobrindo(arte, W, H, 0.38)?) } else { borrada(arte, W, H, 0.55)? };
    if let Some((px, w, h)) = logo {
        // Uma sombra de leve atrás do logo: um logo branco sobre céu claro não se lê.
        for (i, p) in quadro.chunks_exact_mut(3).enumerate() {
            let (x, y) = ((i as u32 % W) as f32 / W as f32 - 0.5, (i as u32 / W) as f32 / H as f32 - 0.5);
            let luz = 1.0 - 0.45 * (1.0 - (x * x * 3.0 + y * y * 5.0)).clamp(0.0, 1.0);
            for c in p { *c = (*c as f32 * luz) as u8; }
        }
        por_cima(&mut quadro, W, &px, w, h, (W - w) / 2, (H - h) / 2);
    } else if let Some((px, w, h)) = capa.and_then(|c| encaixar(c, 600, H)) {
        por_cima(&mut quadro, W, &px, w, h, (W - w) / 2, 0);
    }
    jpeg(W, H, &quadro)
}

/// A imagem inteira no maior tamanho que cabe em `mw`×`mh`: (RGBA, largura, altura).
fn encaixar(bytes: &[u8], mw: u32, mh: u32) -> Option<(Vec<u8>, u32, u32)> {
    init_com();
    let (sw, sh) = image_size(bytes).ok()?;
    let e = (mw as f64 / sw as f64).min(mh as f64 / sh as f64);
    let (w, h) = (((sw as f64 * e).round() as u32).clamp(1, mw), ((sh as f64 * e).round() as u32).clamp(1, mh));
    decode_to_rgba(bytes, w, h).ok().map(|px| (px, w, h))
}

/// O logo: PNG transparente, sem as margens vazias (a Steam o encosta pelo tamanho do
/// arquivo), no máximo 1280×720. Uma imagem sem transparência não é logo: `None`.
pub fn logo(bytes: &[u8]) -> Option<Arte> {
    init_com();
    let (sw, sh) = image_size(bytes).ok()?;
    let e = (1280.0 / sw as f64).min(720.0 / sh as f64).min(1.0);
    let (w, h) = (((sw as f64 * e).round() as u32).max(1), ((sh as f64 * e).round() as u32).max(1));
    let px = decode_to_rgba(bytes, w, h).ok()?;
    let (mut x0, mut y0, mut x1, mut y1, mut cheios) = (w, h, 0, 0, 0u32);
    for y in 0..h {
        for x in 0..w {
            if px[((y * w + x) * 4 + 3) as usize] > 8 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); cheios += 1; }
        }
    }
    if cheios == 0 || cheios == w * h { return None; }
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut corte = Vec::with_capacity((cw * ch * 4) as usize);
    for y in y0..=y1 { let i = ((y * w + x0) * 4) as usize; corte.extend_from_slice(&px[i..i + (cw * 4) as usize]); }
    Some(Arte { bytes: png(cw, ch, &corte), ext: "png" })
}

/// O ícone de quem não tem um: um quadrado da parte de cima da capa.
pub fn icone(capa: &[u8]) -> Option<Arte> { quadrado(capa, 64, 0.25) }

/// Um quadrado PNG de `lado` pixels (também os ícones das conquistas do pacote).
pub fn quadrado(bytes: &[u8], lado: u32, alto: f32) -> Option<Arte> {
    Some(Arte { bytes: png(lado, lado, &cobrindo(bytes, lado, lado, alto)?), ext: "png" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma imagem com duas metades: esquerda vermelha, direita azul.
    fn cores(w: u32, h: u32) -> Vec<u8> {
        let px: Vec<u8> = (0..w * h).flat_map(|i| if i % w < w / 2 { [220, 20, 20, 255] } else { [20, 20, 220, 255] }).collect();
        png(w, h, &px)
    }

    #[test]
    fn png_volta_igual() {
        let px: Vec<u8> = (0..16 * 9 * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 7 % 251) as u8 }).collect();
        let b = png(16, 9, &px);
        init_com();
        assert_eq!(image_size(&b).unwrap(), (16, 9));
        assert_eq!(decode_to_rgba(&b, 16, 9).unwrap(), px);
    }

    #[test]
    fn tamanhos_das_nativas() {
        init_com();
        for (w, h) in [(600, 900), (1000, 1420), (700, 700), (900, 640), (300, 900)] {
            let a = em_pe(&cores(w, h)).unwrap();
            assert_eq!(image_size(&a.bytes).unwrap(), (600, 900), "{w}x{h}");
        }
        assert_eq!(image_size(&fundo(&cores(1920, 1080), false).unwrap().bytes).unwrap(), (1920, 620));
        assert_eq!(image_size(&fundo(&cores(3840, 2160), false).unwrap().bytes).unwrap(), (3840, 1240));
        assert_eq!(image_size(&fundo(&cores(600, 900), true).unwrap().bytes).unwrap(), (1920, 620));
        for (logo, capa) in [(None, None), (Some(cores(300, 90)), None), (None, Some(cores(600, 900)))] {
            let d = deitada(&cores(1920, 1080), logo.as_deref(), capa.as_deref()).unwrap();
            assert_eq!(image_size(&d.bytes).unwrap(), (920, 430));
        }
        assert_eq!(image_size(&icone(&cores(600, 900)).unwrap().bytes).unwrap(), (64, 64));
        assert!(em_pe(b"isto nao e imagem").is_none());
    }

    #[test]
    fn a_caixa_quadrada_entra_inteira() {
        // Metade vermelha e metade azul na largura toda: nada foi cortado nem esticado.
        let a = em_pe(&cores(700, 700)).unwrap();
        let px = decode_to_rgba(&a.bytes, 600, 900).unwrap();
        let em = |x: u32, y: u32| { let i = ((y * 600 + x) * 4) as usize; (px[i], px[i + 2]) };
        assert!(em(10, 450).0 > 180 && em(590, 450).1 > 180);
        // Fora da faixa da arte é o fundo escuro, e não preto.
        let (r, _) = em(10, 40);
        assert!(r > 30 && r < 160, "{r}");
    }

    #[test]
    fn logo_perde_as_margens_e_foto_nao_e_logo() {
        let (w, h) = (100u32, 60u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); if (20..50).contains(&x) && (10..25).contains(&y) { [255, 255, 255, 255] } else { [0, 0, 0, 0] } }).collect();
        let l = logo(&png(w, h, &px)).unwrap();
        assert_eq!((image_size(&l.bytes).unwrap(), l.ext), ((30, 15), "png"));
        assert!(logo(&cores(50, 50)).is_none(), "sem transparência");
        assert!(logo(&png(4, 4, &[0; 64])).is_none(), "toda transparente");
    }

    #[test]
    fn arquivo_da_loja_nao_muda_um_byte() {
        let b = cores(20, 30);
        assert_eq!(como_veio(b.clone()).unwrap(), Arte { bytes: b, ext: "png" });
        assert!(como_veio(b"<html>erro</html>".to_vec()).is_none());
        assert!(como_veio(vec![0xFF, 0xD8, 0xFF, 0, 0]).is_none(), "começo de JPEG sem imagem");
    }
}
