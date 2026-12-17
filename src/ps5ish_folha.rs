//! AS IMAGENS DO PS5ISH: os ícones e a foto de fundo do próprio tema, os arquivos originais
//! dele (versão 5.0.3, licença MIT, em `assets/temas/ps5ish/imagens`), sem redesenhar nada.
//!
//! O TAMANHO É O DO ORIGINAL. Cada imagem entra no tamanho em que o XAML a desenha (a lupa
//! com 30 de largura, a engrenagem com 33, as taças com 30...), na régua de 1080 linhas, e é
//! reduzida UMA vez, no tamanho exato em pixels da tela, pelo mesmo filtro que o tema pede
//! ao WPF (`BitmapScalingMode="Fant"`). Na tela, cada pixel da folha cai num pixel da
//! janela: nada de a placa reamostrar o ícone a cada quadro.
//!
//! A FOLHA tem as duas fotos do tema em cima (2560×1080 cada: a da grade, de "todos os
//! jogos", e a da loja) e os ícones embaixo. Uma textura só, montada na primeira vez que o
//! tema aparece e de novo só quando a altura da janela muda.

use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// A largura da folha: a das fotos, múltipla de 64 (ver `midia::MediaTexture`).
pub const W: u32 = 2560;
/// A altura de cada foto, no tamanho do arquivo.
const FOTO_H: u32 = 1080;
/// As fotos ocupam as linhas de cima; os ícones vêm daqui para baixo.
const ICONES_Y: u32 = FOTO_H * 2;
pub const H: u32 = ICONES_Y + 456;
/// Acima de 4K os ícones são ampliados pela placa: a folha não cresce além disto.
pub const ESCALA_MAX: f32 = 2.0;

macro_rules! imagem {
    ($nome:literal) => {
        include_bytes!(concat!("../assets/temas/ps5ish/imagens/", $nome))
    };
}

/// Os ícones, na ordem de `TABELA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Img {
    Busca,
    BuscaEscura,
    Ajustes,
    AjustesEscuro,
    Perfil,
    Loja105,
    Loja168,
    Mais105,
    Mais168,
    Voltar,
    Ouro,
    // A Steam não tem troféus de prata e bronze, e o botão de filtro da grade não recebe o
    // foco no Tungsten (é o atalho do controle): estes três ficam na folha sem uso, por ora.
    #[allow(dead_code)]
    Prata,
    #[allow(dead_code)]
    Bronze,
    Trofeus,
    Instalar,
    Filtros,
    #[allow(dead_code)]
    FiltrosEscuro,
    Steam,
    Pc,
    Abertura,
}

pub const N: usize = Img::Abertura as usize + 1;

/// (arquivo, largura e altura em que o original desenha, na régua de 1080).
///
/// A altura vem da proporção do arquivo quando o XAML só dá a largura, como o WPF faz.
const TABELA: [(&[u8], f32, f32); N] = [
    // `Width="30"` e `Width="33"` nos botões do alto (Main.xaml).
    (imagem!("PS5_SearchIcon.png"), 30.0, 30.0),
    (imagem!("PS5_SearchIcon_Dark.png"), 30.0, 30.0),
    (imagem!("settings.png"), 33.0, 33.0),
    (imagem!("settings_dark.png"), 33.0, 33.0),
    // `Width="45"`: a foto do perfil que vem com o tema.
    (imagem!("ProfilePicture.png"), 45.0, 45.0),
    // A loja: 105 de largura (Constants.xaml), e 168 quando o bloco cresce no foco.
    (imagem!("PlaystationStore.png"), 105.0, 105.0 * 211.0 / 212.0),
    (imagem!("PlaystationStore.png"), 168.0, 168.0 * 211.0 / 212.0),
    // "Mais jogos": a largura do bloco (Button.xaml); na grade, o bloco vira a volta à
    // fileira (`BackToRowPNG`), pequeno no canto.
    (imagem!("MoreGames.png"), 105.0, 105.0),
    (imagem!("MoreGames.png"), 168.0, 168.0),
    (imagem!("BackToRow.png"), 80.0, 80.0),
    // As taças: `Width="30"` (Main.xaml e GameDetails.xaml), 142×172 no arquivo.
    (imagem!("Trophy_Gold.png"), 30.0, 30.0 * 172.0 / 142.0),
    (imagem!("Trophy_Silver.png"), 30.0, 30.0 * 172.0 / 142.0),
    (imagem!("Trophy_Bronze.png"), 30.0, 30.0 * 172.0 / 142.0),
    // O fundo listrado do cartão de progresso, esticado nos 365×150 dele.
    (imagem!("Trophies.png"), 365.0, 150.0),
    // A seta de "não instalado": uniforme numa caixa de 20×20.
    (imagem!("install.png"), 20.0 * 76.0 / 142.0, 20.0),
    // O botão de filtro da grade: `Width="80"`.
    (imagem!("PS5_Filters.png"), 80.0, 80.0 * 143.0 / 144.0),
    (imagem!("PS5_Filters_Dark.png"), 80.0, 80.0 * 143.0 / 144.0),
    // O ícone da plataforma ao lado do nome: `Height="35"`, 155×67 no arquivo.
    (imagem!("Plataforma_Steam.png"), 35.0 * 155.0 / 67.0, 35.0),
    (imagem!("Plataforma_PC.png"), 35.0 * 155.0 / 67.0, 35.0),
    // O logotipo da abertura (`AnimatedIntro`): 80×80, `UniformToFill` de um quadrado.
    (imagem!("IntroLogo.png"), 80.0, 80.0),
];

const FUNDO: &[u8] = imagem!("GameGrid21-9.jpg");
/// A página da loja do original: a foto inteira, com os textos e as capas que ela traz.
const LOJA: &[u8] = imagem!("StoreBackground.jpg");

/// O tamanho em que o original desenha a imagem, na régua de 1080.
pub fn tamanho(i: Img) -> (f32, f32) {
    let (_, w, h) = TABELA[i as usize];
    (w, h)
}

/// As duas fotos como o XAML as põe: `Width="2580"` e `Stretch="Fill"`, na altura inteira
/// da tela e no meio dela.
pub const FOTO_LARGURA: f32 = 2580.0;

/// Onde cada imagem ficou na folha: o recorte em `uv` e o tamanho em pixels da tela.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lugar {
    pub uv: [f32; 4],
    pub px: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Onde {
    /// A altura da janela para a qual a folha foi montada.
    pub altura: u32,
    /// No tema Xbox a primeira foto são as ondas verdes (`xboxish::ondas`).
    pub ondas: bool,
    pub img: [Lugar; N],
    /// A foto de fundo da grade.
    pub fundo: [f32; 4],
    /// A foto da página da loja.
    pub loja: [f32; 4],
}

/// A folha montada: BGRA com o alfa multiplicado, `W`×`H`.
pub struct Folha {
    pub bgra: Vec<u8>,
    pub onde: Onde,
}

/// O tamanho em pixels de cada imagem numa janela de `altura` linhas.
fn tamanhos(altura: u32) -> [(u32, u32); N] {
    let s = (altura as f32 / 1080.0).clamp(0.25, ESCALA_MAX);
    TABELA.map(|(_, w, h)| (((w * s).round() as u32).max(1), ((h * s).round() as u32).max(1)))
}

/// As posições: prateleiras de baixo da foto, as mais altas primeiro, dois pixels de folga
/// para a filtragem da placa não puxar o vizinho.
fn arrumar(tam: &[(u32, u32); N]) -> Option<[(u32, u32); N]> {
    let mut ordem: Vec<usize> = (0..N).collect();
    ordem.sort_by_key(|&i| std::cmp::Reverse(tam[i].1));
    let mut pos = [(0u32, 0u32); N];
    let (mut x, mut y, mut alto) = (2u32, ICONES_Y + 2, 0u32);
    for i in ordem {
        let (w, h) = tam[i];
        if x + w + 2 > W {
            (x, y) = (2, y + alto + 2);
            alto = 0;
        }
        if y + h + 2 > H || w + 4 > W {
            return None;
        }
        pos[i] = (x, y);
        x += w + 2;
        alto = alto.max(h);
    }
    Some(pos)
}

/// Decodifica e reduz para `w`×`h` com o filtro Fant, já com o alfa multiplicado (reduzir
/// antes de multiplicar deixaria a borda dos ícones com um halo escuro).
fn reduzir(bytes: &[u8], w: u32, h: u32) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        let mut owned = bytes.to_vec();
        stream.InitializeFromMemory(&mut owned)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let frame = decoder.GetFrame(0)?;
        let pbgra = factory.CreateFormatConverter()?;
        pbgra.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let (fw, fh) = { let (mut a, mut b) = (0, 0); frame.GetSize(&mut a, &mut b)?; (a, b) };
        if (fw, fh) == (w, h) {
            pbgra.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        } else {
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&pbgra, w, h, WICBitmapInterpolationModeFant)?;
            scaler.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        }
        Ok(pixels)
    }
}

/// Monta a folha para uma janela de `altura` linhas. Roda uma vez por tamanho de janela.
pub fn montar(altura: u32, ondas: bool) -> Option<Folha> {
    crate::covers::init_com();
    let tam = tamanhos(altura);
    let pos = arrumar(&tam)?;
    let mut bgra = vec![0u8; (W * H * 4) as usize];
    for (n, foto) in [FUNDO, LOJA].into_iter().enumerate() {
        let px = if ondas && n == 0 { crate::xboxish::ondas(W as usize, FOTO_H as usize) } else { reduzir(foto, W, FOTO_H).ok()? };
        let de = n * (W * FOTO_H * 4) as usize;
        bgra[de..de + px.len()].copy_from_slice(&px);
    }
    let mut img = [Lugar::default(); N];
    for (i, (bytes, _, _)) in TABELA.iter().enumerate() {
        let ((w, h), (x, y)) = (tam[i], pos[i]);
        let px = reduzir(bytes, w, h).ok()?;
        for linha in 0..h {
            let de = (linha * w * 4) as usize;
            let para = (((y + linha) * W + x) * 4) as usize;
            bgra[para..para + (w * 4) as usize].copy_from_slice(&px[de..de + (w * 4) as usize]);
        }
        img[i] = Lugar {
            uv: [x as f32 / W as f32, y as f32 / H as f32, (x + w) as f32 / W as f32, (y + h) as f32 / H as f32],
            px: [w as f32, h as f32],
        };
    }
    let foto = |n: u32| [0.0, (n * FOTO_H) as f32 / H as f32, 1.0, ((n + 1) * FOTO_H) as f32 / H as f32];
    Some(Folha { bgra, onde: Onde { altura, ondas, img, fundo: foto(0), loja: foto(1) } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_icones_cabem_na_folha_de_720p_ate_4k_sem_se_tocar() {
        for altura in [480, 720, 1080, 1440, 2160, 4320] {
            let tam = tamanhos(altura);
            let pos = arrumar(&tam).unwrap_or_else(|| panic!("não coube em {altura}"));
            for a in 0..N {
                let (ax, ay, aw, ah) = (pos[a].0, pos[a].1, tam[a].0, tam[a].1);
                assert!(ay > ICONES_Y && ax + aw < W && ay + ah < H, "{a} fora da folha em {altura}");
                for b in a + 1..N {
                    let (bx, by, bw, bh) = (pos[b].0, pos[b].1, tam[b].0, tam[b].1);
                    let longe = ax + aw + 2 <= bx || bx + bw + 2 <= ax || ay + ah + 2 <= by || by + bh + 2 <= ay;
                    assert!(longe, "{a} e {b} se tocam em {altura}");
                }
            }
        }
    }

    #[test]
    fn cada_icone_tem_o_tamanho_do_xaml_em_pixels_da_tela() {
        let t = tamanhos(1080);
        assert_eq!(t[Img::Busca as usize], (30, 30));
        assert_eq!(t[Img::Ajustes as usize], (33, 33));
        assert_eq!(t[Img::Perfil as usize], (45, 45));
        assert_eq!(t[Img::Ouro as usize], (30, 36));
        assert_eq!(t[Img::Steam as usize], (81, 35));
        let t = tamanhos(2160);
        assert_eq!(t[Img::Busca as usize], (60, 60));
        assert_eq!(t[Img::Loja168 as usize], (336, 334));
    }

    #[test]
    fn a_folha_sai_dos_arquivos_originais() {
        let f = montar(1080, false).expect("folha");
        assert_eq!(f.bgra.len(), (W * H * 4) as usize);
        // As fotos são opacas; o canto da folha, fora de tudo, é transparente.
        assert_eq!(f.bgra[3], 255);
        // A da loja: o lado esquerdo dela é o cinza quase preto do original (#101112).
        let p = &f.bgra[(((FOTO_H + 540) * W + 100) * 4) as usize..][..4];
        assert!(p[3] == 255 && p[..3].iter().all(|&c| (8..=26).contains(&c)), "{p:?}");
        assert_eq!(f.onde.loja, [0.0, FOTO_H as f32 / H as f32, 1.0, ICONES_Y as f32 / H as f32]);
        assert_eq!(&f.bgra[f.bgra.len() - 4..], &[0, 0, 0, 0]);
        // A lupa clara: branca, com o alfa já multiplicado (nenhum canal passa do alfa).
        let l = f.onde.img[Img::Busca as usize];
        let (x0, y0) = ((l.uv[0] * W as f32) as usize, (l.uv[1] * H as f32) as usize);
        let mut opacos = 0;
        for y in y0..y0 + 30 {
            for x in x0..x0 + 30 {
                let p = &f.bgra[(y * W as usize + x) * 4..][..4];
                assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
                if p[3] == 255 { opacos += 1; assert!(p[0] > 240 && p[2] > 240); }
            }
        }
        assert!(opacos > 40, "a lupa tem miolo opaco: {opacos}");
    }
}
