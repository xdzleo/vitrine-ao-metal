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
//!
//! OS OUTROS TEMAS usam a mesma folha (`Fotos`): no Xbox a primeira foto são as ondas; no
//! Xbox 360 as fotos dão lugar ao fundo da NXE, ao degradê da página do jogo, às faixas de
//! degradê e ao logotipo (ver `x360.rs`).

use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// A largura da folha: a das fotos, múltipla de 64 (ver `midia::MediaTexture`).
pub const W: u32 = 2560;
/// A altura de cada foto, no tamanho do arquivo.
const FOTO_H: u32 = 1080;
/// As fotos ocupam as linhas de cima; os ícones vêm daqui para baixo.
const ICONES_Y: u32 = FOTO_H * 2;
pub const H: u32 = ICONES_Y + 1080;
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
    Prata,
    Bronze,
    Platina,
    /// A platina e as taças nas listas de troféus, no alto da tela de jogos, no cartão do centro
    /// de controle e na linha do tipo: cada uso no tamanho exato.
    PlatinaLista,
    PlatinaMini,
    OuroLista,
    PrataLista,
    BronzeLista,
    OuroMini,
    PrataMini,
    BronzeMini,
    OuroGrande,
    PrataGrande,
    BronzeGrande,
    OuroCartao,
    PrataCartao,
    BronzeCartao,
    /// As da visão geral do perfil.
    PlatinaPerfil,
    OuroPerfil,
    PrataPerfil,
    BronzePerfil,
    NivelPerfil,
    Nivel,
    NivelMini,
    /// A placa do troféu que ainda não saiu.
    Oculto,
    OcultoGrande,
    Raridade1,
    Raridade2,
    Raridade3,
    Raridade4,
    RaridadeGrande1,
    RaridadeGrande2,
    RaridadeGrande3,
    RaridadeGrande4,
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
    (imagem!("Trophy_Gold.png"), 25.0, 25.0 * TACA),
    (imagem!("Trophy_Silver.png"), 25.0, 25.0 * TACA),
    (imagem!("Trophy_Bronze.png"), 25.0, 25.0 * TACA),
    // A platina, o nível, a placa e as pirâmides são desenhos da casa (`montar_trofeus.py`).
    (imagem!("Trophy_Platinum.png"), 20.4, 20.4 * PLATINA),
    (imagem!("Trophy_Platinum.png"), 49.0, 49.0 * PLATINA),
    (imagem!("Trophy_Platinum.png"), 16.4, 16.4 * PLATINA),
    (imagem!("Trophy_Gold.png"), 41.0, 41.0 * TACA),
    (imagem!("Trophy_Silver.png"), 41.0, 41.0 * TACA),
    (imagem!("Trophy_Bronze.png"), 41.0, 41.0 * TACA),
    (imagem!("Trophy_Gold.png"), 21.0, 21.0 * TACA),
    (imagem!("Trophy_Silver.png"), 21.0, 21.0 * TACA),
    (imagem!("Trophy_Bronze.png"), 21.0, 21.0 * TACA),
    (imagem!("Trophy_Gold.png"), 60.0, 60.0 * TACA),
    (imagem!("Trophy_Silver.png"), 60.0, 60.0 * TACA),
    (imagem!("Trophy_Bronze.png"), 60.0, 60.0 * TACA),
    (imagem!("Trophy_Gold.png"), 90.0, 90.0 * TACA),
    (imagem!("Trophy_Silver.png"), 62.5, 62.5 * TACA),
    (imagem!("Trophy_Bronze.png"), 62.5, 62.5 * TACA),
    (imagem!("Trophy_Platinum.png"), 24.0, 24.0 * PLATINA),
    (imagem!("Trophy_Gold.png"), 30.0, 30.0 * TACA),
    (imagem!("Trophy_Silver.png"), 30.0, 30.0 * TACA),
    (imagem!("Trophy_Bronze.png"), 30.0, 30.0 * TACA),
    (imagem!("Nivel.png"), 54.0, 54.0 * 256.0 / 272.0),
    (imagem!("Nivel.png"), 68.0, 64.0),
    (imagem!("Nivel.png"), 34.0, 32.0),
    (imagem!("Trofeu_Oculto.png"), 118.0, 118.0),
    (imagem!("Trofeu_Oculto.png"), 184.0, 184.0),
    (imagem!("Raridade_1.png"), 23.4, 23.4 * PIRAMIDE),
    (imagem!("Raridade_2.png"), 23.4, 23.4 * PIRAMIDE),
    (imagem!("Raridade_3.png"), 23.4, 23.4 * PIRAMIDE),
    (imagem!("Raridade_4.png"), 23.4, 23.4 * PIRAMIDE),
    (imagem!("Raridade_1.png"), 48.0, 48.0 * PIRAMIDE),
    (imagem!("Raridade_2.png"), 48.0, 48.0 * PIRAMIDE),
    (imagem!("Raridade_3.png"), 48.0, 48.0 * PIRAMIDE),
    (imagem!("Raridade_4.png"), 48.0, 48.0 * PIRAMIDE),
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

/// A altura de cada desenho para um de largura.
const TACA: f32 = 172.0 / 142.0;
const PLATINA: f32 = 306.0 / 195.0;
const PIRAMIDE: f32 = 79.0 / 96.0;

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

/// O que vai no lugar das fotos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fotos {
    /// As duas fotos do PS5ish.
    Ps5ish,
    /// As ondas verdes (`xboxish::ondas`) e a foto da loja.
    Xbox,
    /// As imagens da NXE (`X360`).
    Xbox360,
}

impl Fotos {
    pub fn do_tema(tema: crate::temas::Tema) -> Fotos {
        match tema {
            crate::temas::Tema::Xbox => Fotos::Xbox,
            crate::temas::Tema::Xbox360 => Fotos::Xbox360,
            _ => Fotos::Ps5ish,
        }
    }
}

/// As imagens do tema Xbox 360, onde ficaram na folha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct X360 {
    /// O papel de parede, 16:9 (o do pacote, ou `x360::fundo_nxe`).
    pub fundo: [f32; 4],
    /// O degradê na diagonal da página do jogo.
    pub verde: [f32; 4],
    /// As faixas de cima para baixo: o cartão do menu, o painel do guia, o menu do jogo.
    pub faixa_menu: [f32; 4],
    pub faixa_guia: [f32; 4],
    pub faixa_opcoes: [f32; 4],
    /// O logotipo com 28 (a barra do alto) e com 40 (o guia), no tamanho exato da tela.
    pub logo: [Lugar; 2],
    /// O fundo e o logotipo vieram do pacote do tema.
    pub do_pacote: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Onde {
    /// A altura da janela para a qual a folha foi montada.
    pub altura: u32,
    pub fotos: Fotos,
    pub x360: Option<X360>,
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
    reduzir_em(bytes, w, h, false)
}

/// Idem; `cobrir` corta o meio da imagem na proporção de `w`×`h` antes (`UniformToFill`), para
/// uma imagem de outra proporção não sair esticada.
fn reduzir_em(bytes: &[u8], w: u32, h: u32, cobrir: bool) -> windows::core::Result<Vec<u8>> {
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
        let origem: IWICBitmapSource = match recorte(fw, fh, w, h).filter(|_| cobrir) {
            Some(r) => {
                let clip = factory.CreateBitmapClipper()?;
                clip.Initialize(&pbgra, &r)?;
                clip.into()
            }
            None => pbgra.into(),
        };
        let (mut ow, mut oh) = (0, 0);
        origem.GetSize(&mut ow, &mut oh)?;
        if (ow, oh) == (w, h) {
            origem.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        } else {
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&origem, w, h, WICBitmapInterpolationModeFant)?;
            scaler.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        }
        Ok(pixels)
    }
}

/// O meio de uma imagem `fw`×`fh` na proporção de `w`×`h`; `None` quando já está nela.
fn recorte(fw: u32, fh: u32, w: u32, h: u32) -> Option<WICRect> {
    let (a, b) = (fw as u64 * h as u64, fh as u64 * w as u64);
    if fw == 0 || fh == 0 || a.abs_diff(b) * 200 <= a.max(b) {
        return None;
    }
    let (cw, ch) = if a > b { ((fh as u64 * w as u64 / h as u64) as u32, fh) } else { (fw, (fw as u64 * h as u64 / w as u64) as u32) };
    Some(WICRect { X: ((fw - cw) / 2) as i32, Y: ((fh - ch) / 2) as i32, Width: cw.max(1) as i32, Height: ch.max(1) as i32 })
}

/// Copia um bloco BGRA `w`×`h` para a folha em (`x`, `y`).
fn colar(bgra: &mut [u8], px: &[u8], x: u32, y: u32, w: u32, h: u32) {
    for linha in 0..h {
        let de = (linha * w * 4) as usize;
        let para = (((y + linha) * W + x) * 4) as usize;
        bgra[para..para + (w * 4) as usize].copy_from_slice(&px[de..de + (w * 4) as usize]);
    }
}

/// O `uv` de um bloco da folha, meio pixel para dentro de cada lado: a filtragem da placa não
/// puxa o vizinho.
fn dentro(x: u32, y: u32, w: u32, h: u32) -> [f32; 4] {
    let (fw, fh) = (W as f32, H as f32);
    [(x as f32 + 0.5) / fw, (y as f32 + 0.5) / fh, ((x + w) as f32 - 0.5) / fw, ((y + h) as f32 - 0.5) / fh]
}

/// O fundo da NXE: 1920×1080, no lugar da primeira foto.
const NXE_W: u32 = 1920;
const NXE_H: u32 = 1080;
/// O degradê da página do jogo, esticado na tela.
const VERDE_W: u32 = 512;
const VERDE_H: u32 = 288;
/// As faixas de degradê: 8 de largura, 256 de altura.
const FAIXA_W: u32 = 8;
const FAIXA_H: u32 = 256;

/// Põe as imagens do 360 no lugar das fotos. `fundo` e `logo`: os arquivos do pacote do tema,
/// se houver.
fn montar_360(bgra: &mut [u8], altura: u32, fundo: Option<&[u8]>, logo: Option<&[u8]>) -> X360 {
    let do_pacote_fundo = fundo.and_then(|b| reduzir_em(b, NXE_W, NXE_H, true).ok());
    let do_pacote = do_pacote_fundo.is_some();
    let px = do_pacote_fundo.unwrap_or_else(|| crate::x360::fundo_nxe(NXE_W as usize, NXE_H as usize));
    colar(bgra, &px, 0, 0, NXE_W, NXE_H);
    let y = FOTO_H;
    colar(bgra, &crate::x360::verde_diagonal(VERDE_W as usize, VERDE_H as usize), 0, y, VERDE_W, VERDE_H);
    let faixas = [&crate::x360::FAIXA_MENU[..], &crate::x360::FAIXA_GUIA[..], &crate::x360::FAIXA_OPCOES[..]];
    let mut uv = [[0.0; 4]; 3];
    for (n, paradas) in faixas.into_iter().enumerate() {
        let x = VERDE_W + 8 + n as u32 * (FAIXA_W + 4);
        colar(bgra, &crate::x360::degrade(FAIXA_W as usize, FAIXA_H as usize, paradas), x, y, FAIXA_W, FAIXA_H);
        uv[n] = dentro(x, y, FAIXA_W, FAIXA_H);
    }
    // O logotipo: 28 e 40 na régua de 1080, no tamanho exato em pixels.
    let s = (altura as f32 / 1080.0).clamp(0.25, ESCALA_MAX);
    let mut logos = [Lugar::default(); 2];
    let mut x = VERDE_W + 8 + 3 * (FAIXA_W + 4) + 4;
    let mut logo_do_pacote = logo.is_some();
    for (n, d) in [28.0f32, 40.0].into_iter().enumerate() {
        let lado = ((d * s).round() as u32).max(1);
        let px = match logo.and_then(|b| reduzir_em(b, lado, lado, true).ok()) {
            Some(px) => px,
            None => { logo_do_pacote = false; crate::x360::orbe(lado as usize) }
        };
        colar(bgra, &px, x, y, lado, lado);
        logos[n] = Lugar { uv: [x as f32 / W as f32, y as f32 / H as f32, (x + lado) as f32 / W as f32, (y + lado) as f32 / H as f32], px: [lado as f32, lado as f32] };
        x += lado + 4;
    }
    X360 {
        fundo: dentro(0, 0, NXE_W, NXE_H),
        verde: dentro(0, y, VERDE_W, VERDE_H),
        faixa_menu: uv[0],
        faixa_guia: uv[1],
        faixa_opcoes: uv[2],
        logo: logos,
        do_pacote: do_pacote || logo_do_pacote,
    }
}

/// Monta a folha para uma janela de `altura` linhas. Roda uma vez por tamanho de janela (e
/// de novo quando o tema ou o pacote dele muda).
pub fn montar(altura: u32, fotos: Fotos) -> Option<Folha> {
    let ler = |p: Option<std::path::PathBuf>| p.and_then(|p| std::fs::read(p).ok());
    let (fundo, logo) = match fotos {
        Fotos::Xbox360 => {
            let tema = crate::temas::Tema::Xbox360;
            (ler(crate::pacote_tema::fundo(tema)), ler(crate::pacote_tema::logo(tema)))
        }
        _ => (None, None),
    };
    montar_com(altura, fotos, fundo.as_deref(), logo.as_deref())
}

/// Idem, com os arquivos do pacote do 360 já lidos.
pub fn montar_com(altura: u32, fotos: Fotos, fundo: Option<&[u8]>, logo: Option<&[u8]>) -> Option<Folha> {
    crate::covers::init_com();
    let tam = tamanhos(altura);
    let pos = arrumar(&tam)?;
    let mut bgra = vec![0u8; (W * H * 4) as usize];
    let x360 = match fotos {
        Fotos::Xbox360 => Some(montar_360(&mut bgra, altura, fundo, logo)),
        _ => {
            for (n, foto) in [FUNDO, LOJA].into_iter().enumerate() {
                let px = if fotos == Fotos::Xbox && n == 0 { crate::xboxish::ondas(W as usize, FOTO_H as usize) } else { reduzir(foto, W, FOTO_H).ok()? };
                let de = n * (W * FOTO_H * 4) as usize;
                bgra[de..de + px.len()].copy_from_slice(&px);
            }
            None
        }
    };
    let mut img = [Lugar::default(); N];
    for (i, (bytes, _, _)) in TABELA.iter().enumerate() {
        let ((w, h), (x, y)) = (tam[i], pos[i]);
        let px = reduzir(bytes, w, h).ok()?;
        colar(&mut bgra, &px, x, y, w, h);
        img[i] = Lugar {
            uv: [x as f32 / W as f32, y as f32 / H as f32, (x + w) as f32 / W as f32, (y + h) as f32 / H as f32],
            px: [w as f32, h as f32],
        };
    }
    let foto = |n: u32| [0.0, (n * FOTO_H) as f32 / H as f32, 1.0, ((n + 1) * FOTO_H) as f32 / H as f32];
    Some(Folha { bgra, onde: Onde { altura, fotos, x360, img, fundo: foto(0), loja: foto(1) } })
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
        assert_eq!(t[Img::Ouro as usize], (25, 30));
        assert_eq!(t[Img::Steam as usize], (81, 35));
        let t = tamanhos(2160);
        assert_eq!(t[Img::Busca as usize], (60, 60));
        assert_eq!(t[Img::Loja168 as usize], (336, 334));
    }

    #[test]
    fn a_folha_sai_dos_arquivos_originais() {
        let f = montar(1080, Fotos::Ps5ish).expect("folha");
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
        assert!(f.onde.x360.is_none());
    }

    fn pixel(f: &Folha, uv: [f32; 4], u: f32, v: f32) -> [u8; 4] {
        let x = ((uv[0] + (uv[2] - uv[0]) * u) * W as f32) as usize;
        let y = ((uv[1] + (uv[3] - uv[1]) * v) * H as f32) as usize;
        f.bgra[(y * W as usize + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn no_360_a_folha_tem_o_fundo_os_degrades_e_o_logotipo_sem_nada_da_microsoft() {
        let f = montar_com(1080, Fotos::Xbox360, None, None).expect("folha");
        let p = f.onde.x360.expect("as imagens do 360");
        assert!(!p.do_pacote);
        // O fundo calculado: verde em cima, o chão claro embaixo.
        let alto = pixel(&f, p.fundo, 0.5, 0.1);
        assert!(alto[1] > alto[0] && alto[1] > alto[2] && alto[3] == 255, "{alto:?}");
        let chao = pixel(&f, p.fundo, 0.5, 0.95);
        assert!(chao[0] > 140 && chao[0].abs_diff(chao[2]) < 6, "{chao:?}");
        // As faixas: o cartão do menu começa no #8BC34A; o painel do guia é translúcido.
        assert_eq!(pixel(&f, p.faixa_menu, 0.5, 0.0), [0x4a, 0xc3, 0x8b, 0xff]);
        assert_eq!(pixel(&f, p.faixa_guia, 0.5, 0.5)[3], 0xee);
        // O logotipo no tamanho exato da tela: 28 e 40 em 1080, 56 e 80 em 2160.
        assert_eq!(p.logo.map(|l| l.px), [[28.0, 28.0], [40.0, 40.0]]);
        let f4k = montar_com(2160, Fotos::Xbox360, None, None).expect("folha");
        assert_eq!(f4k.onde.x360.unwrap().logo.map(|l| l.px), [[56.0, 56.0], [80.0, 80.0]]);
        // Os pedaços não se tocam, e o uv fica meio pixel para dentro.
        for uv in [p.fundo, p.verde, p.faixa_menu, p.faixa_guia, p.faixa_opcoes] {
            assert!(uv[0] > 0.0 && uv[2] > uv[0] && uv[3] > uv[1] && uv[3] < ICONES_Y as f32 / H as f32);
        }
        assert!(p.faixa_opcoes[2] * (W as f32) < p.logo[0].uv[0] * W as f32);
    }

    #[test]
    fn o_fundo_do_pacote_entra_cortado_sem_esticar() {
        assert!(recorte(1920, 1080, 1920, 1080).is_none());
        assert!(recorte(1080, 607, 1920, 1080).is_none(), "a foto do tema já é 16:9");
        let r = recorte(2560, 1080, 1920, 1080).expect("21:9 corta os lados");
        assert_eq!((r.X, r.Y, r.Width, r.Height), (320, 0, 1920, 1080));
        let r = recorte(1024, 768, 1920, 1080).expect("4:3 corta em cima e embaixo");
        assert_eq!((r.X, r.Width, r.Height), (0, 1024, 576));
    }
}
