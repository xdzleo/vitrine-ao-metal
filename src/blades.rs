//! O tema Xbox 360 Blades: a primeira dash do Xbox 360, a das cinco lâminas, como o DashX360, de
//! zivvoz, a refez para o PC.
//!
//! Projeto original: zivvoz / DashX360 (https://github.com/ZivvoZ/dashx360), inspirado nas dashes
//! do Xbox 360, da Microsoft. As medidas, os tempos e as curvas daqui são os do XAML e do código
//! dele: o meio da lâmina (`BladeCenterHost.cs`), as lâminas dos lados e a troca entre elas
//! (`BladesArtworkHost.cs`), os menus (`MainWindow.xaml`, `BladesDashboardOverlay`), a entrada
//! (`RunBladesStartupTimelineAsync`) e o guia (`BladesGuideWindow.xaml`).
//!
//! NADA DA MICROSOFT VEM EMBUTIDO: as lâminas, os ícones e os sons são do pacote dele, que a
//! pessoa baixa pelas Configurações (ver `dashx.rs`). Sem o pacote, as lâminas são uma conta
//! (`lamina_propria`) e os ícones são os do Windows.
//!
//! As lâminas são medidas na régua de 1920 do original (`u`), e o conteúdo na de 1280, com a
//! folga de cada lâmina (`FOLGA`). As listas de jogos e a lógica da página do jogo são as da
//! Metro (`x360.rs`).

use crate::{
    console_model::{Action, Input, Page, PowerAction},
    controller_glyphs::{Button, Family},
    dashx, system_icons as icon,
    layout::{self, Fonts, QuadList, Screen, SettingsSection, UiState},
    library::Library,
    pano360::{sai, Anima, Fam::*, Pano, NADA, PRETO},
    ps5ish::{argb, BRANCO},
    ps5ish_folha::{ler_peca, Lugar, Peca},
    text::Atlas,
    theme::{alpha, Color, Theme},
    x360::{self, Item, Opcao, Parte},
};

/* ------------------------------------------------------------------ */
/* As lâminas                                                         */
/* ------------------------------------------------------------------ */

const N: usize = 5;
const LOJA: usize = 0;
const LIVE: usize = 1;
const JOGOS: usize = 2;
const MIDIA: usize = 3;
const SISTEMA: usize = 4;

const PASTAS: [&str; N] = ["marketplace", "xbox live", "games", "media", "system"];
const TITULOS: [&str; N] = ["Loja", "Xbox LIVE", "Jogos", "Mídia", "Sistema"];
/// O que está escrito nas lâminas feitas aqui.
const ROTULOS: [&str; N] = ["loja", "xbox live", "jogos", "mídia", "sistema"];
/// A cor do meio de cada uma (`BladeCenterLayout.BaseColor`).
const CORES: [Color; N] = [argb(0xffde5b0f), argb(0xffda9739), argb(0xff2fb22f), argb(0xff2596dc), argb(0xff905bd4)];
/// Quanto o conteúdo anda para o lado em cada lâmina, na régua de 1920.
const FOLGA: [f32; N] = [-50.0, 20.0, 70.0, 112.0, 215.0];

/// Onde cada imagem do pacote tem desenho: (a esquerda, a largura), na lâmina da linha em foco.
/// As duas últimas são as sobras dos lados.
const FITAS: [[(u32, u32); 7]; N] = [
    [(38, 188), (1450, 176), (1535, 157), (1607, 159), (1679, 160), (0, 125), (1705, 215)],
    [(47, 151), (116, 160), (1519, 153), (1589, 155), (1660, 151), (0, 148), (1655, 265)],
    [(48, 149), (114, 152), (183, 179), (1585, 158), (1652, 155), (0, 131), (1655, 265)],
    [(47, 148), (116, 149), (184, 152), (257, 170), (1657, 165), (0, 148), (1705, 215)],
    [(45, 157), (119, 151), (192, 148), (257, 152), (324, 188), (0, 148), (1705, 215)],
];

/// O meio da prata, de 40 em 40 linhas, a partir da esquerda da lâmina: por onde a cor de uma
/// troca pela da outra. A que chega à esquerda, e a que volta para a direita.
const CORTE_ESQ: [f32; 27] = [64.0, 69.0, 74.0, 78.0, 58.0, 58.0, 61.0, 64.0, 67.0, 69.0, 70.0, 72.0, 73.0, 73.0, 73.0, 72.0, 70.0, 69.0, 69.0, 78.0, 83.0, 83.0, 79.0, 74.0, 69.0, 63.0, 57.0];
const CORTE_DIR: [f32; 27] = [97.0, 91.0, 86.0, 82.0, 77.0, 74.0, 71.0, 68.0, 66.0, 64.0, 62.0, 61.0, 61.0, 60.0, 61.0, 62.0, 63.0, 64.0, 66.0, 69.0, 72.0, 76.0, 80.0, 85.0, 91.0, 97.0, 103.0];

/// As faixas escuras de cima e de baixo (`FocusedOverlays`): a esquerda e a direita delas.
const FAIXAS: [[(u32, u32); 2]; N] = [
    [(167, 1515), (160, 1520)], [(224, 1577), (217, 1577)], [(304, 1641), (299, 1647)], [(372, 1717), (367, 1723)], [(456, 1756), (450, 1756)],
];
const FAIXA_CIMA: u32 = 129;
const FAIXA_BAIXO: u32 = 897;

/// A régua de 1920 do original na de 1280 do `Pano`.
fn u(v: f32) -> f32 { v / 1.5 }

/* ------------------------------------------------------------------ */
/* As imagens                                                          */
/* ------------------------------------------------------------------ */

/// Os desenhos do pacote além das lâminas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Ico {
    Amigo, G, Live, Xbox, Biblioteca, Conquistas, Jogados, Musica, Imagens, Videos, LojaVideos, Centro,
    Console, Familia, Memoria, Rede, Camera, Inicial, LojaJogos, Novidades, Resgatar, Downloads, Conta, Dentro, Conversa,
}
const N_ICO: usize = Ico::Conversa as usize + 1;

/// O arquivo, o tamanho em que o original o desenha (na régua de 1280) e o desenho do Windows
/// que vai no lugar dele.
const ICOS: [(&str, f32, f32, char); N_ICO] = [
    ("Blades/ProvidedIconsFit/xbox live/Friends.png", 30.0, 30.0, icon::PEOPLE),
    ("Blades/ProvidedIcons/profile/GScore.png", 24.0, 24.0, ' '),
    ("Blades/ProvidedIcons/livelogo.png", 160.0, 100.0, ' '),
    ("Misc/xbox-360-1.png", 330.0, 132.0, ' '),
    ("Blades/ProvidedIconsFit/games/Games Library.png", 30.0, 30.0, icon::GAME),
    ("Blades/ProvidedIconsFit/games/Achievements.png", 30.0, 30.0, icon::STAR),
    ("Blades/ProvidedIconsFit/games/Played Games.png", 30.0, 30.0, icon::CLOCK),
    ("Blades/ProvidedIconsFit/media/music.png", 30.0, 30.0, '\u{ec4f}'),
    ("Blades/ProvidedIconsFit/media/pictures.png", 30.0, 30.0, icon::CAMERA),
    ("Blades/ProvidedIconsFit/media/videos.png", 30.0, 30.0, icon::VIDEO),
    ("Blades/ProvidedIconsFit/media/video store.png", 40.0, 40.0, icon::SHOP),
    ("Blades/ProvidedIconsFit/media/media center.png", 30.0, 30.0, icon::APPS),
    ("Blades/ProvidedIconsFit/system/console settings.png", 30.0, 30.0, icon::SETTINGS),
    ("Blades/ProvidedIconsFit/system/family settings.png", 30.0, 30.0, icon::KEY),
    ("Blades/ProvidedIconsFit/system/memory.png", 30.0, 30.0, icon::DOWNLOAD),
    ("Blades/ProvidedIconsFit/system/network settings.png", 30.0, 30.0, icon::WIFI),
    ("Blades/ProvidedIconsFit/system/XBOX LIVE Vision.png", 30.0, 30.0, icon::GAME),
    ("Blades/ProvidedIconsFit/system/initial setup.png", 30.0, 30.0, icon::MONITOR),
    ("Blades/ProvidedIconsFit/marketplace/game store.png", 40.0, 40.0, icon::SHOP),
    ("Blades/ProvidedIconsFit/marketplace/new arrivals.png", 40.0, 40.0, icon::STAR),
    ("Blades/ProvidedIconsFit/marketplace/redeem code.png", 30.0, 30.0, icon::LINK),
    ("Blades/ProvidedIconsFit/marketplace/active downloads.png", 40.0, 40.0, icon::DOWNLOAD),
    ("Blades/ProvidedIconsFit/marketplace/account management.png", 30.0, 30.0, icon::ACCOUNT),
    ("Blades/ProvidedIconsFit/xbox live/dashcomm__ico_64x_InsideXbox.png", 30.0, 30.0, icon::ACCOUNT),
    ("Blades/ProvidedIconsFit/xbox live/chat and im.png", 30.0, 30.0, icon::PEOPLE),
];

const DE_FITAS: usize = 0;
const DE_FAIXAS: usize = N * 7;
const DE_PROPRIAS: usize = DE_FAIXAS + N * 2;
/// As feitas aqui: a prata da esquerda, a da direita, e a da esquerda em cada cor.
const PROPRIAS: usize = 2 + N;
const DE_CORTINAS: usize = DE_PROPRIAS + PROPRIAS;
const DE_GUIA: usize = DE_CORTINAS + 2;
const DE_ICOS: usize = DE_GUIA + 1;

/// As imagens do tema, na ordem das constantes de cima.
pub fn pecas(s: f32) -> Vec<Option<Peca>> {
    let tema = crate::temas::Tema::Blades;
    let ler = |rel: &str, corte: [u32; 4], caixa: (u32, u32)| dashx::arquivo(tema, rel).and_then(|a| ler_peca(&a, Some(corte), caixa));
    let mut v: Vec<Option<Peca>> = Vec::new();
    for (f, foco) in PASTAS.iter().enumerate() {
        for (k, &(x, w)) in FITAS[f].iter().enumerate() {
            let nome = match k {
                5 => format!("{foco} focused left runner"),
                6 => format!("{foco} focused right runner"),
                // O único com outro nome no original.
                0 if f == MIDIA => "marketplace".into(),
                _ => format!("{} blade", PASTAS[k]),
            };
            v.push(ler(&format!("Blades/Separated/{foco} focused/{nome}.png"), [x, 0, w, 1080], (w, 1080)));
        }
    }
    for (f, nome) in ["Marketplace", "XboxLive", "Games", "Media", "System"].iter().enumerate() {
        for (n, onde) in ["Top", "Bottom"].iter().enumerate() {
            let (x, fim) = FAIXAS[f][n];
            let (y, h) = if n == 0 { (0, FAIXA_CIMA) } else { (FAIXA_BAIXO, 1080 - FAIXA_BAIXO) };
            let caixa = ((fim - x) / 2, h.div_ceil(2));
            v.push(ler(&format!("Blades/FocusedOverlays/{nome}Focused{onde}.png"), [x, y, fim - x, h], caixa).map(|p| tingir(p, CORES[f], n == 1)));
        }
    }
    // Faltando uma lâmina do pacote, valem todas as daqui: metade de cada não combina.
    let inteiro = v[..DE_FAIXAS].iter().all(Option::is_some);
    if !inteiro { v[..DE_FAIXAS].iter_mut().for_each(|p| *p = None); }
    for k in 0..PROPRIAS {
        v.push((!inteiro).then(|| lamina_propria(k == 1, (k >= 2).then(|| CORES[k - 2]))));
    }
    v.push(ler("Blades/Startup/anim-left-runner.png", [639, 0, 100, 1080], (100, 1080)));
    v.push(ler("Blades/Startup/anim-right-runner.png", [1203, 0, 100, 1080], (100, 1080)));
    v.push(Some(beira_do_guia(((720.0 * 1.5 * s).round() as usize).min(1440))));
    for &(arq, w, h, _) in &ICOS {
        let caixa = ((w * 1.5 * s).round() as u32, (h * 1.5 * s).round() as u32);
        v.push(dashx::arquivo(tema, arq).and_then(|a| ler_peca(&a, None, caixa)));
    }
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct Imagens(Vec<Option<Lugar>>);

impl Imagens {
    pub fn de(l: Vec<Option<Lugar>>) -> Imagens { Imagens(l) }
    fn um(&self, k: usize) -> Option<Lugar> { self.0.get(k).copied().flatten() }
    /// A lâmina `k` com a `foco` aberta, do pacote.
    fn fita(&self, foco: usize, k: usize) -> Option<Lugar> { self.um(DE_FITAS + foco * 7 + k) }
    fn propria(&self, foco: usize, k: usize) -> Option<Lugar> {
        self.um(DE_PROPRIAS + if k == foco { 2 + k } else { usize::from(k > foco) })
    }
    fn faixa(&self, foco: usize, n: usize) -> Option<Lugar> { self.um(DE_FAIXAS + foco * 2 + n) }
    fn ico(&self, i: Ico) -> Option<Lugar> { self.um(DE_ICOS + i as usize) }
}

fn mistura(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
fn para_cor(c: Color, d: Color, t: f32) -> Color { [mistura(c[0], d[0], t), mistura(c[1], d[1], t), mistura(c[2], d[2], t), c[3]] }

/// O preto que cada faixa tem na altura `t` dela.
fn escuro_da_faixa(embaixo: bool, t: f32) -> f32 {
    let (a, m, onde, b) = if embaixo { (0.12, 0.22, 0.50, 0.34) } else { (0.18, 0.12, 0.48, 0.24) };
    if t < onde { mistura(a, m, t / onde) } else { mistura(m, b, (t - onde) / (1.0 - onde)) }
}

/// A máscara de uma faixa vira a faixa: a cor da lâmina escurecida, na força do original.
fn tingir(mut p: Peca, cor: Color, embaixo: bool) -> Peca {
    let forca = if embaixo { 0.48 } else { 0.52 };
    let (w, h) = (p.w as usize, p.h as usize);
    for y in 0..h {
        let c = para_cor(cor, PRETO, escuro_da_faixa(embaixo, (y as f32 + 0.5) / h as f32));
        for px in p.px[y * w * 4..(y + 1) * w * 4].chunks_exact_mut(4) {
            let a = px[3] as f32 / 255.0 * forca;
            for (k, &v) in [c[2], c[1], c[0]].iter().enumerate() { px[k] = (v * a * 255.0).round() as u8; }
            px[3] = (a * 255.0).round() as u8;
        }
    }
    p
}

/// O arco das lâminas: 0 nas pontas, 1 no meio da altura.
fn arco(y: f32) -> f32 { 1.0 - ((y - 540.0) / 540.0).powi(2) }

/// Uma lâmina feita aqui, para quando o pacote não está: a prata em arco, a chapa do nome e a
/// sombra. `cor`: a em foco, com a chapa de vidro na cor dela.
fn lamina_propria(direita: bool, cor: Option<Color>) -> Peca {
    let (w, h) = (if cor.is_some() { 180usize } else { 152 }, 1080usize);
    let mut px = vec![0u8; w * h * 4];
    let topo = if cor.is_some() { 178.0 } else { 220.0 };
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let esq = 18.0 + 47.0 * arco(fy);
        let dir = esq + if cor.is_some() { 82.0 } else { 74.0 };
        // Onde a chapa começa: a prata é larga em cima e embaixo, e fina ao lado dela.
        let fino = esq + 15.0;
        let largo = esq + 54.0;
        let chapa = if fy < topo { largo + 10.0 } else if fy < 720.0 { fino } else { mistura(fino, largo, ((fy - 720.0) / 110.0).clamp(0.0, 1.0)) };
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let dentro = (fx - esq + 0.5).clamp(0.0, 1.0) * (dir - fx + 0.5).clamp(0.0, 1.0);
            let t = (fx - esq) / (dir - esq);
            // A sombra dos dois lados.
            let longe = if fx < esq { (esq - fx) / 12.0 } else { (fx - dir) / 26.0 }.clamp(0.0, 1.0);
            let sombra = (1.0 - longe).powi(2) * if fx < esq { 0.30 } else { 0.62 };
            let na_chapa = (fx - chapa + 0.5).clamp(0.0, 1.0);
            let prata = 243.0 - 26.0 * (t - 0.35).abs() - if t > 0.9 { 60.0 * (t - 0.9) / 0.1 } else { 0.0 };
            let (mut c, mut a) = ([prata, prata, prata + 1.0], 1.0);
            if na_chapa > 0.0 {
                let desce = ((fy - 430.0) / 290.0).clamp(0.0, 1.0);
                let (cc, ca) = match cor {
                    None => { let v = 222.0 - 62.0 * desce; ([v, v, v], 1.0) }
                    Some(k) => {
                        let brilho = (1.0 - ((fy - 800.0) / 90.0).abs()).max(0.0) * (1.0 - t) * 0.9 + (1.0 - (fy - topo) / 120.0).clamp(0.0, 1.0) * 0.25;
                        let v = |n: usize| mistura(k[n] * 255.0 * (0.86 - 0.16 * t), 255.0, brilho);
                        ([v(0), v(1), v(2)], 0.92)
                    }
                };
                // Um risco escuro separa a chapa da prata.
                let risco = 1.0 - 0.45 * (1.0 - ((fx - chapa).abs() / 2.0).min(1.0));
                for n in 0..3 { c[n] = mistura(c[n], cc[n], na_chapa) * risco; }
                a = mistura(1.0, ca, na_chapa);
            }
            let alfa = dentro * a + (1.0 - dentro) * sombra;
            let onde = (y * w + if direita { w - 1 - x } else { x }) * 4;
            for (n, &k) in [2, 1, 0].iter().enumerate() { px[onde + n] = (c[k] * dentro * a).round().clamp(0.0, 255.0) as u8; }
            px[onde + 3] = (alfa * 255.0).round() as u8;
        }
    }
    Peca { w: w as u32, h: h as u32, px }
}

/// A largura, na régua de 720 linhas, da beira do guia que vem pronta.
const BEIRA: f32 = 112.0;

/// Uma linha de pontos, com as curvas (`Q`) desfeitas em pedaços.
fn linha(pontos: &[([f32; 2], Option<[f32; 2]>)]) -> Vec<[f32; 2]> {
    let mut v: Vec<[f32; 2]> = Vec::new();
    for &(p, meio) in pontos {
        if let (Some(m), Some(&a)) = (meio, v.last()) {
            for n in 1..12 {
                let t = n as f32 / 12.0;
                let q = |k: usize| (1.0 - t).powi(2) * a[k] + 2.0 * t * (1.0 - t) * m[k] + t * t * p[k];
                v.push([q(0), q(1)]);
            }
        }
        v.push(p);
    }
    v
}

/// O `x` da linha na altura `y`.
fn na_altura(l: &[[f32; 2]], y: f32) -> f32 {
    for p in l.windows(2) {
        let (a, b) = (p[0], p[1]);
        if (a[1]..=b[1]).contains(&y) && b[1] > a[1] { return a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]); }
    }
    l.last().map_or(0.0, |p| p[0])
}

/// A distância de um ponto à linha.
fn longe_da(l: &[[f32; 2]], x: f32, y: f32) -> f32 {
    l.windows(2).map(|p| {
        let (a, b) = (p[0], p[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
    }).fold(f32::MAX, f32::min)
}

/// A beira direita do guia (`BladesGuideChrome`), com `alto` linhas. O resto do painel é reto.
fn beira_do_guia(alto: usize) -> Peca {
    let k = 720.0 / alto as f32;
    let largo = (BEIRA / k).round() as usize;
    let w = BEIRA;
    let corpo = linha(&[([w - 16.0, 0.0], None), ([w - 29.0, 86.0], None), ([w - 10.0, 98.0], Some([w - 10.0, 86.0])), ([w - 24.0, 462.0], None),
        ([w - 38.0, 517.0], Some([w - 22.0, 482.0])), ([w - 16.0, 720.0], Some([w - 60.0, 550.0]))]);
    let tampa = linha(&[([w - 39.0, 0.0], None), ([w - 55.0, 76.0], None), ([w - 88.0, 95.0], Some([w - 57.0, 95.0])), ([w - BEIRA, 95.0], None)]);
    let fio = linha(&[([w - 31.0, 0.0], None), ([w - 45.0, 84.0], None), ([w - 61.0, 464.0], Some([w - 67.0, 250.0])), ([w - 56.0, 552.0], Some([w - 60.0, 507.0])), ([w - 31.0, 720.0], Some([w - 48.0, 638.0]))]);
    let mut px = vec![0u8; largo * alto * 4];
    let cobre = |d: f32| (d / k + 0.5).clamp(0.0, 1.0);
    for y in 0..alto {
        let fy = (y as f32 + 0.5) * k;
        let (fim, fim_tampa) = (na_altura(&corpo, fy), if fy < 95.0 { na_altura(&tampa, fy) } else { -9.0 });
        for x in 0..largo {
            let fx = (x as f32 + 0.5) * k;
            // O ouro: `#D8A91D` na ponta.
            let mut c = ouro(1.0 - (w - fx) / 560.0);
            let mut pinta = |cor: Color, a: f32| { for n in 0..3 { c[n] = mistura(c[n], cor[n], a); } };
            if fy < 95.0 { pinta(bronze(fy / 95.0), cobre(fim_tampa - fx)); }
            if fy > 574.0 { pinta(bronze((fy - 574.0) / 146.0), 1.0); }
            if fy < 96.0 { pinta(argb(0xffe8e9ca), cobre(1.0 - longe_da(&tampa, fx, fy))); }
            if fx < w - 57.0 { pinta(argb(0xffe3e7c7), cobre(1.0 - (fy - 574.0).abs())); }
            pinta(argb(0xfffaf2b9), cobre(1.5 - longe_da(&fio, fx, fy)));
            pinta(argb(0xff5b552e), cobre(1.5 - longe_da(&fio, fx + 5.0, fy)));
            let borda = longe_da(&corpo, fx, fy);
            pinta(argb(0xff46432f), cobre(1.5 - borda));
            let a = cobre(fim - fx).max(cobre(1.5 - borda));
            let onde = (y * largo + x) * 4;
            for (n, &q) in [2, 1, 0].iter().enumerate() { px[onde + n] = (c[q] * a * 255.0).round() as u8; }
            px[onde + 3] = (a * 255.0).round() as u8;
        }
    }
    Peca { w: largo as u32, h: alto as u32, px }
}

/// O dourado do guia, da esquerda (0) à direita (1).
fn ouro(t: f32) -> Color {
    let (a, b, c) = (argb(0xfff4c31d), argb(0xffffd839), argb(0xffd8a91d));
    if t < 0.6 { para_cor(a, b, t / 0.6) } else { para_cor(b, c, (t - 0.6) / 0.4) }
}
/// O escuro do alto e do pé dele, de cima (0) para baixo (1).
fn bronze(t: f32) -> Color {
    let (a, b, c) = (argb(0xff403c1f), argb(0xffa68b0d), argb(0xffe6bb0f));
    if t < 0.5 { para_cor(a, b, t * 2.0) } else { para_cor(b, c, t * 2.0 - 1.0) }
}

/* ------------------------------------------------------------------ */
/* Os menus                                                            */
/* ------------------------------------------------------------------ */

/// O que uma linha faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Faz {
    Dela(x360::Alvo),
    GamePass,
    Tarefas,
    /// As listas de jogos.
    Estante,
    Lista(&'static str),
    /// Os programas de um assunto (`x360.programas`).
    Programas(usize),
}

#[derive(Clone, Debug)]
struct Linha { ico: Option<Ico>, glifo: char, nome: String, valor: String, texto: String, faz: Faz }

fn linha_de(ico: Ico, nome: &str, texto: &str, faz: Faz) -> Linha {
    Linha { ico: Some(ico), glifo: ICOS[ico as usize].3, nome: nome.into(), valor: String::new(), texto: texto.into(), faz }
}

/// O menu de cada lâmina.
fn menu(ui: &UiState, b: usize) -> Vec<Linha> {
    use x360::Alvo as A;
    use SettingsSection as S;
    match b {
        LOJA => vec![
            linha_de(Ico::LojaJogos, "Catálogo", "Todos os jogos das suas fontes, com capa, nota e tamanho.", Faz::Dela(A::Catalogo)),
            linha_de(Ico::Novidades, "Game Pass", "Os jogos da sua conta do Xbox e do Game Pass no PC.", Faz::GamePass),
            linha_de(Ico::LojaVideos, "Aplicativos", "Os programas instalados neste PC.", Faz::Dela(A::Apps)),
            linha_de(Ico::Downloads, "Downloads ativos", "O que está baixando e o que espera a vez.", Faz::Dela(A::Downloads)),
            Linha { ico: None, glifo: icon::SEARCH, ..linha_de(Ico::LojaJogos, "Buscar", "Procure um jogo pelo nome.", Faz::Dela(A::Buscar)) },
            linha_de(Ico::Resgatar, "Fontes", "De onde vêm os jogos do catálogo.", Faz::Dela(A::Secao(S::Fontes))),
            linha_de(Ico::Conta, "Gerenciar conta", "Entre ou troque a conta do Xbox.", Faz::Dela(A::Secao(S::Xbox))),
        ],
        LIVE => {
            let on = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
            let quantos = match on { 0 => "Veja quem está online e converse.".to_string(), 1 => "1 amigo está online agora.".into(), n => format!("{n} amigos estão online agora.") };
            vec![
                linha_de(Ico::Dentro, "Meu perfil", "Seus jogos, seus pontos e as últimas conquistas.", Faz::Dela(A::Perfil)),
                Linha { texto: quantos, ..linha_de(Ico::Amigo, "Amigos e chat", "", Faz::Dela(A::Amigos)) },
                linha_de(Ico::Conversa, "Conta do Xbox", "Entre para jogar com os amigos, mandar os saves e ganhar conquistas.", Faz::Dela(A::Secao(S::Xbox))),
            ]
        }
        JOGOS => vec![
            linha_de(Ico::Biblioteca, "Biblioteca de jogos", "Todos os seus jogos, por lista.", Faz::Estante),
            linha_de(Ico::Conquistas, "Conquistas", "O que você já desbloqueou, das mais novas às mais antigas.", Faz::Dela(A::Perfil)),
            linha_de(Ico::Jogados, "Jogados recentemente", "Volte de onde parou.", Faz::Lista(x360::RECENTES)),
        ],
        MIDIA => vec![
            linha_de(Ico::Musica, "Música", "Os programas de música deste PC.", Faz::Programas(1)),
            linha_de(Ico::Videos, "Vídeos", "Filmes, séries e transmissões.", Faz::Programas(0)),
            linha_de(Ico::Centro, "Internet e outros", "Navegadores e o que mais você usa.", Faz::Programas(2)),
            linha_de(Ico::LojaVideos, "Todos os aplicativos", "A lista completa, em ordem.", Faz::Dela(A::Apps)),
            Linha { ico: None, glifo: icon::VOLUME, ..linha_de(Ico::Imagens, "Som do PC", "Volume, sons e movimento da dash.", Faz::Dela(A::Secao(S::Som))) },
        ],
        _ => vec![
            linha_de(Ico::Console, "Configurações do console", "Desempenho, inicialização e atualização do Matrix.", Faz::Dela(A::Secao(S::Sistema))),
            linha_de(Ico::Inicial, "Tela", "Em qual tela o console aparece e onde os jogos abrem.", Faz::Dela(A::Secao(S::Tela))),
            linha_de(Ico::Familia, "Segurança", "As proteções do Windows que os jogos pedem.", Faz::Dela(A::Secao(S::Seguranca))),
            linha_de(Ico::Memoria, "Downloads e discos", "Onde os jogos ficam e quanto da rede eles usam.", Faz::Dela(A::Secao(S::Downloads))),
            linha_de(Ico::Rede, "Celular", "A biblioteca no celular, pela rede de casa.", Faz::Dela(A::Secao(S::Celular))),
            linha_de(Ico::Camera, "Controle", "Os botões, a vibração e o mouse pelo controle.", Faz::Dela(A::Secao(S::Controle))),
            Linha { ico: None, glifo: icon::MONITOR, ..linha_de(Ico::Console, "Gerenciador de tarefas", "O que está aberto e quanto cada coisa usa.", Faz::Tarefas) },
            Linha { ico: None, glifo: '\u{e790}', ..linha_de(Ico::Console, "Temas e aparência", "Troque a dash do Matrix.", Faz::Dela(A::Secao(S::Temas))) },
            Linha { ico: None, glifo: icon::POWER, ..linha_de(Ico::Console, "Desligar", "Desligar, reiniciar, suspender ou sair do Matrix.", Faz::Dela(A::Desligar)) },
        ],
    }
}

/// Em que lâminas a bandeja aparece.
fn tem_bandeja(b: usize) -> bool { matches!(b, LIVE | JOGOS | MIDIA) }

/// Onde a lista de cada lâmina começa e a altura de cada linha (`y`, na régua de 1280).
fn altura_da_linha(b: usize, k: usize) -> (f32, f32) {
    match b {
        LOJA if k < 4 => (112.0 + 74.0 * k as f32, 74.0),
        LOJA => (112.0 + 74.0 * 4.0 + 56.0 * (k - 4) as f32, 56.0),
        LIVE => (256.0 + 42.0 * k as f32, 42.0),
        SISTEMA => (118.0 + 42.0 * k as f32, 42.0),
        _ => (266.0 + 42.0 * k as f32, 42.0),
    }
}

/// O que está aberto por cima da lâmina.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tela {
    Raiz,
    /// As listas de jogos, uma por linha.
    Estante,
    /// Os jogos de uma lista.
    Jogos,
    /// Os programas de um assunto.
    Programas(usize),
}

/* ------------------------------------------------------------------ */
/* Estado                                                             */
/* ------------------------------------------------------------------ */

const FAZ_TEMPO: f32 = 99.0;
/// A troca de lâmina: ela anda em 0,2 s, e o conteúdo novo aparece até 0,333.
const NAV_ANDA: f32 = 0.200;
const NAV_FIM: f32 = 0.333;
/// A entrada da dash.
const ABRE: f32 = 1.167;
/// O menu que abre: o conteúdo some, as lâminas saem, o novo aparece.
const SAI: f32 = 0.100;
const EXPANDE: f32 = 0.300;
const ENTRA: f32 = 0.180;

#[derive(Clone, Debug)]
pub struct Estado {
    lamina: usize,
    /// A linha em foco; a troca de lâmina volta à primeira.
    sel: usize,
    /// O foco está na bandeja.
    bandeja: bool,
    /// A troca que está na tela: de qual, para qual, e há quanto tempo.
    nav: (usize, usize, f32),
    abre_t: f32,
    espera_t: f32,

    tela: Tela,
    antes: Tela,
    tela_t: f32,
    estante: usize,
    lista: &'static str,
    itens: Vec<u32>,
    item: usize,
    /// O jogo em foco: a lista refeita não tira o foco dele.
    jogo: u32,
    /// A lista foi aberta pela estante: o B volta a ela.
    da_estante: bool,
    programa: usize,
    rola: Anima,

    /* o guia */
    no_guia: bool,
    g_pagina: usize,
    /// A linha do guia e, nas fileiras de botões, a coluna.
    g_linha: usize,
    g_coluna: usize,
    g_item: [usize; 3],
    g_t: f32,
    g_pagina_t: f32,
    g_antes: usize,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            lamina: JOGOS, sel: 0, bandeja: false, nav: (JOGOS, JOGOS, FAZ_TEMPO), abre_t: 0.0, espera_t: 0.0,
            tela: Tela::Raiz, antes: Tela::Raiz, tela_t: FAZ_TEMPO, estante: 0, lista: x360::TODOS, itens: Vec::new(), item: 0, jogo: u32::MAX, da_estante: false, programa: 0, rola: Anima::em(0.0),
            no_guia: false, g_pagina: 0, g_linha: 1, g_coluna: 0, g_item: [0; 3], g_t: 0.0, g_pagina_t: FAZ_TEMPO, g_antes: 0,
        }
    }
}

impl Estado {
    /// A abertura do Tungsten ainda está na tela: a entrada das lâminas começa depois dela.
    pub fn de_novo(&mut self) { self.abre_t = 0.0; }
}

/// Os segundos da luz que anda. Parada para quem desligou o movimento.
fn segundos(ui: &UiState) -> f32 {
    static COMECO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    if ui.motion.reduced { return 4.0; }
    // Uma volta por hora: a conta do sombreador não perde a precisão.
    (COMECO.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() % 3600.0) as f32
}

/// A tela pede quadros mesmo parada: a luz da lâmina e os anéis andam.
pub fn vivo(ui: &UiState) -> bool {
    !ui.motion.reduced && match ui.screen {
        Screen::Console => matches!(ui.console.page, Page::Home | Page::Quick),
        Screen::Detail => !ui.download_sheet && !ui.jogo_ajustes && !ui.ps5.zoom && ui.detail_tab == 0,
        _ => false,
    }
}

pub fn jogo_em_foco(ui: &UiState) -> Option<u32> {
    let e = &ui.blades;
    if e.tela == Tela::Jogos { e.itens.get(e.item).copied() } else { None }
}

pub fn destaque(ui: &UiState) -> u32 {
    jogo_em_foco(ui).or_else(|| x360::vitrine(ui).first().copied()).unwrap_or(u32::MAX)
}

fn refazer_lista(ui: &mut UiState) {
    let v = x360::lista(ui, ui.blades.lista).to_vec();
    let e = &mut ui.blades;
    if v.get(e.item) != Some(&e.jogo) {
        if let Some(p) = v.iter().position(|&g| g == e.jogo) { e.item = p; }
    }
    e.item = e.item.min(v.len().saturating_sub(1));
    e.jogo = v.get(e.item).copied().unwrap_or(u32::MAX);
    e.itens = v;
}

fn ir_para_tela(ui: &mut UiState, t: Tela) {
    let e = &mut ui.blades;
    if e.tela == t { return; }
    (e.antes, e.tela, e.tela_t) = (e.tela, t, 0.0);
    e.rola.pular(0.0);
}

fn abrir_lista(ui: &mut UiState, nome: &'static str, da_estante: bool) {
    let e = &mut ui.blades;
    (e.lista, e.item, e.jogo, e.da_estante) = (nome, 0, u32::MAX, da_estante);
    refazer_lista(ui);
    ir_para_tela(ui, Tela::Jogos);
}

/// O Início apareceu, ou as listas foram refeitas: o foco nunca fica num lugar que sumiu.
pub fn chegar(ui: &mut UiState) {
    // Os programas por assunto são os da Metro.
    x360::chegar(ui);
    let b = ui.blades.lamina.min(N - 1);
    let n = menu(ui, b).len();
    let listas = ui.x360_listas.len();
    let programas = match ui.blades.tela { Tela::Programas(k) => ui.x360.programas[k.min(2)].len(), _ => 0 };
    let e = &mut ui.blades;
    (e.lamina, e.sel) = (b, e.sel.min(n - 1));
    e.bandeja &= tem_bandeja(b);
    e.estante = e.estante.min(listas.saturating_sub(1));
    e.programa = e.programa.min(programas.saturating_sub(1));
    if e.tela == Tela::Jogos { refazer_lista(ui); }
}

pub fn a_vista(ui: &UiState) -> Vec<u32> {
    let e = &ui.blades;
    if e.tela != Tela::Jogos { return x360::vitrine(ui).into_iter().take(4).collect(); }
    let n = e.itens.len();
    e.itens[e.item.saturating_sub(2).min(n)..(e.item + 4).min(n)].to_vec()
}

/// As capas das linhas à vista, e das que vêm logo depois.
pub fn capas(ui: &UiState) -> &[u32] {
    let e = &ui.blades;
    if e.tela != Tela::Jogos { return &[]; }
    let n = e.itens.len();
    &e.itens[e.item.saturating_sub(12).min(n)..(e.item + 20).min(n)]
}

/// O que o foco é agora, para o som saber o que mudou (`xbox_sons::ouvido`).
pub fn pulso(ui: &UiState) -> u64 {
    let e = &ui.blades;
    let partes = [
        e.sel, e.bandeja as usize, e.estante, e.item, e.lista.len(), e.programa,
        e.g_pagina, e.g_linha, e.g_coluna, e.g_item[e.g_pagina.min(2)],
        ui.x360.botao, ui.x360.extra, ui.x360.descricao, ui.x360.parte as usize,
    ];
    partes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &p| (h ^ p as u64).wrapping_mul(0x100_0000_01b3))
}

/// A lâmina de agora; no guia, que não tem abas, nenhuma muda.
pub fn aba_de_agora(ui: &UiState) -> (u8, usize) {
    if no_guia(ui) { (14, 0) } else { (13, ui.blades.lamina) }
}

pub fn camadas(ui: &UiState) -> u8 {
    if ui.screen != Screen::Console || ui.console.page != Page::Home { return 0; }
    let e = &ui.blades;
    match e.tela { Tela::Raiz => 0, Tela::Jogos if e.da_estante => 2, _ => 1 }
}

fn no_guia(ui: &UiState) -> bool { x360::no_guia(ui) }

/// Quantas linhas cabem na tela de agora, e a altura de cada uma.
fn janela(t: Tela) -> (f32, f32) {
    match t { Tela::Jogos => (382.0, 56.0), Tela::Programas(_) => (414.0, 70.0), _ => (498.0, 80.0) }
}

/// Avança o que o tempo muda. Devolve se ainda há o que andar.
pub fn animar(ui: &mut UiState, dt: f32) -> bool {
    let guia = no_guia(ui);
    let console = ui.screen == Screen::Console;
    let em_pagina_do_guia = console && !matches!(ui.console.page, Page::Home | Page::Quick | Page::Switcher | Page::Tarefas | Page::Apps);
    let no_inicio = console && ui.console.page == Page::Home;
    let parado = ui.motion.reduced;
    let montada = imagens(ui).is_some();
    // A página do jogo usa os tempos da Metro.
    let mut anda = x360::animar(ui, dt);
    let e = &mut ui.blades;
    let dt = if parado { FAZ_TEMPO } else { dt };
    let mut correr = |t: &mut f32, fim: f32, vale: bool| {
        if vale && *t < fim { *t += dt; anda = true; }
    };

    if guia && !e.no_guia { (e.g_pagina, e.g_antes, e.g_linha, e.g_coluna, e.g_item, e.g_t, e.g_pagina_t) = (0, 0, 1, 0, [0; 3], 0.0, FAZ_TEMPO); }
    e.no_guia = guia || em_pagina_do_guia || (e.no_guia && !console);
    correr(&mut e.g_t, 0.46, guia);
    correr(&mut e.g_pagina_t, 0.56, guia);

    // O guia também: ele abre por cima da dash mesmo sem o Início ter aparecido antes.
    // As lâminas só começam a abrir quando as imagens delas chegam (ou depois de 3 s).
    if !montada { correr(&mut e.espera_t, 3.0, no_inicio || guia); }
    let pronta = montada || e.espera_t >= 3.0;
    correr(&mut e.abre_t, ABRE, (no_inicio || guia) && pronta);
    correr(&mut e.tela_t, SAI + EXPANDE + ENTRA, no_inicio);
    // Uma troca pedida no meio da outra espera a que anda chegar.
    if e.nav.1 != e.lamina && e.nav.2 >= NAV_ANDA { e.nav = (e.nav.1, e.lamina, 0.0); }
    correr(&mut e.nav.2, NAV_FIM, no_inicio);
    anda |= no_inicio && e.nav.1 != e.lamina;

    let (alto, linha) = janela(e.tela);
    let sel = match e.tela { Tela::Estante => e.estante, Tela::Jogos => e.item, Tela::Programas(_) => e.programa, Tela::Raiz => 0 } as f32;
    let (de, cabem) = (e.rola.alvo(), (alto / linha).floor());
    let para = if sel < de { sel } else if sel > de + cabem - 1.0 { sel - cabem + 1.0 } else { de };
    if para != de { e.rola.ir(para, 0.14, sai); }
    if no_inicio { anda |= e.rola.passar(dt); }
    anda
}

/* ------------------------------------------------------------------ */
/* O controle no Início                                               */
/* ------------------------------------------------------------------ */

fn ir_para_lamina(ui: &mut UiState, b: usize) {
    if b >= N || b == ui.blades.lamina { return; }
    let e = &mut ui.blades;
    (e.lamina, e.sel, e.bandeja) = (b, 0, false);
}

fn agir(ui: &mut UiState, faz: Faz) -> Action {
    match faz {
        Faz::Dela(a) => return x360::agir(ui, a),
        Faz::GamePass => return Action::GamePass,
        Faz::Tarefas => { x360::direto(ui, Page::Tarefas); return Action::Tarefas; }
        Faz::Estante => { ui.blades.estante = 0; ir_para_tela(ui, Tela::Estante); }
        Faz::Lista(nome) => abrir_lista(ui, nome, false),
        Faz::Programas(k) => { ui.blades.programa = 0; ir_para_tela(ui, Tela::Programas(k)); }
    }
    Action::None
}

/// A bandeja: volta ao jogo aberto, ou abre os jogos dos consoles.
fn bandeja(ui: &mut UiState) -> Action {
    if x360::jogando(ui) { return Action::Resume; }
    let nome = if x360::lista(ui, x360::CLASSICOS).is_empty() { x360::TODOS } else { x360::CLASSICOS };
    abrir_lista(ui, nome, false);
    Action::None
}

/// Quantas linhas um gatilho pula nas listas.
const PULO: i64 = 10;

/// Um passo do controle no Início. `menu`: o Start (o ≡). `aberto`: o jogo em foco é o que
/// está rodando.
pub fn passo(ui: &mut UiState, i: Input, start: bool, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    chegar(ui);
    let abas = i.tab_next as i32 - i.tab_prev as i32;
    let gatilho = i.filter_next as i64 - i.filter_prev as i64 + i.pagina_baixo as i64 - i.pagina_cima as i64;
    let sobe = i.up as i64;
    let anda = i.down as i64 - sobe + PULO * gatilho;
    let andar = |k: usize, n: usize| (k as i64 + anda).clamp(0, n.saturating_sub(1) as i64) as usize;
    match ui.blades.tela {
        Tela::Raiz => {}
        Tela::Estante => {
            if i.back { ir_para_tela(ui, Tela::Raiz); return Action::None; }
            ui.blades.estante = andar(ui.blades.estante, ui.x360_listas.len());
            if i.accept { if let Some(nome) = ui.x360_listas.get(ui.blades.estante).map(|l| l.0) { abrir_lista(ui, nome, true); } }
            return if start { Action::Settings } else { Action::None };
        }
        Tela::Programas(k) => {
            if i.back { ir_para_tela(ui, Tela::Raiz); return Action::None; }
            let v = &ui.x360.programas[k.min(2)];
            ui.blades.programa = andar(ui.blades.programa, v.len());
            let app = v.get(ui.blades.programa).copied();
            return match app { Some(a) if i.accept => x360::agir(ui, x360::Alvo::App(a)), _ if start => Action::Settings, _ => Action::None };
        }
        Tela::Jogos => return passo_dos_jogos(ui, i, abas, anda, start, aberto),
    }

    let lado = (i.right as i32 - i.left as i32 + abas).signum() + gatilho.signum() as i32;
    if lado != 0 {
        ir_para_lamina(ui, (ui.blades.lamina as i32 + lado.signum()).clamp(0, N as i32 - 1) as usize);
        return Action::None;
    }
    // O B na primeira tela volta à lâmina dos jogos, a de casa.
    if i.back { ir_para_lamina(ui, JOGOS); return Action::None; }
    let b = ui.blades.lamina;
    let v = menu(ui, b);
    if i.down > 0 || i.up > 0 {
        let e = &mut ui.blades;
        // A bandeja é a linha depois da última.
        let fim = v.len() as i64 - 1 + tem_bandeja(b) as i64;
        let de = if e.bandeja { v.len() as i64 } else { e.sel as i64 };
        let para = (de + i.down as i64 - sobe).clamp(0, fim) as usize;
        (e.bandeja, e.sel) = (para == v.len(), para.min(v.len() - 1));
        return Action::None;
    }
    if i.accept { return if ui.blades.bandeja { bandeja(ui) } else { agir(ui, v[ui.blades.sel].faz) }; }
    if i.alternate {
        if x360::jogando(ui) { x360::direto(ui, Page::Confirm(PowerAction::CloseGame)); return Action::None; }
        return x360::agir(ui, x360::Alvo::Entrar);
    }
    if start { Action::Settings } else { Action::None }
}

fn passo_dos_jogos(ui: &mut UiState, i: Input, abas: i32, anda: i64, start: bool, aberto: bool) -> Action {
    if i.back {
        ir_para_tela(ui, if ui.blades.da_estante { Tela::Estante } else { Tela::Raiz });
        return Action::None;
    }
    let lado = (abas + i.right as i32 - i.left as i32).signum();
    if lado != 0 { outra_lista(ui, lado); return Action::None; }
    if anda != 0 {
        let e = &mut ui.blades;
        e.item = (e.item as i64 + anda).clamp(0, e.itens.len().saturating_sub(1) as i64) as usize;
        e.jogo = e.itens.get(e.item).copied().unwrap_or(u32::MAX);
        return Action::None;
    }
    match jogo_em_foco(ui) {
        Some(_) if i.alternate && aberto => Action::Resume,
        Some(jogo) if i.accept || i.alternate || start => Action::Abrir { jogo, jogar: i.alternate },
        None if start => Action::Settings,
        _ => Action::None,
    }
}

fn outra_lista(ui: &mut UiState, passo: i32) {
    let n = ui.x360_listas.len() as i32;
    if n == 0 { return; }
    let k = ui.x360_listas.iter().position(|l| l.0 == ui.blades.lista).map_or(0, |k| (k as i32 + passo).clamp(0, n - 1));
    escolher_lista(ui, k as usize);
}

fn escolher_lista(ui: &mut UiState, k: usize) {
    let Some(nome) = ui.x360_listas.get(k).map(|l| l.0) else { return };
    if nome == ui.blades.lista { return; }
    let e = &mut ui.blades;
    (e.lista, e.item, e.jogo) = (nome, 0, u32::MAX);
    e.rola.pular(0.0);
    refazer_lista(ui);
}

/* ------------------------------------------------------------------ */
/* O desenho das lâminas                                              */
/* ------------------------------------------------------------------ */

const PRATA_DO_LADO: Color = argb(0xffb9bec2);
const TINTA: Color = argb(0xff171717);

fn imagens(ui: &UiState) -> Option<&Imagens> {
    ui.ps5_folha.as_ref().and_then(|o| o.laminas.as_deref())
}

/// Uma altura da régua de 1080 numa tela que pode ser mais alta que 16:9: a lâmina estica.
fn de_alto(p: &Pano, y: f32) -> f32 {
    let (topo, pe) = p.alturas();
    topo + y / 1080.0 * (pe - topo)
}

fn desenho(p: &mut Pano, i: Ico, cx: f32, cy: f32, w: f32, h: f32, op: f32) {
    match imagens(p.ui()).and_then(|m| m.ico(i)) {
        Some(l) => p.imagem(l, cx - w * 0.5, cy - h * 0.5, w, h, op),
        None if i == Ico::Live => {
            // Sem o logotipo do pacote, só o nome.
            p.no_meio((Leve, h * 0.36), cx, cy - h * 0.18, "XBOX", alpha(argb(0xff9fd24a), op));
            p.no_meio((Meia, h * 0.40), cx, cy + h * 0.20, "LIVE", alpha(argb(0xffff8a2a), op));
        }
        None if i == Ico::Xbox => {
            p.no_meio((Leve, 44.0), cx, cy, "XBOX 360", alpha(argb(0xff416a34), op * 0.6));
        }
        None if i == Ico::G => {
            p.ret(cx - w * 0.5, cy - h * 0.5, w, h, w * 0.5, alpha(argb(0xff2a2a26), op));
            p.no_meio((Negrito, h * 0.66), cx, cy, "G", alpha(argb(0xffe8e4d4), op));
        }
        None => p.glifo(ICOS[i as usize].3, cx, cy, w.min(h) * 0.8, alpha(BRANCO, op * 0.94)),
    }
}

/// Um pedaço do meio da lâmina `b`: o retângulo de `x0` a `x1` (na régua de 1280) entre duas
/// alturas da régua de 1080.
fn luz(p: &mut Pano, b: usize, x0: f32, x1: f32, y0: f32, y1: f32, op: f32) {
    if x1 <= x0 { return; }
    let s = segundos(p.ui());
    // O centro do clarão vai e volta em 42 s, com a curva do seno.
    let t = 0.5 - 0.5 * (s / 42.0 * std::f32::consts::PI).cos();
    let r = [p.x(x0), p.y(de_alto(p, y0)), p.l(x1 - x0), p.l(de_alto(p, y1) - de_alto(p, y0))];
    let uv = [x0 / 1280.0, y0 / 1080.0, x1 / 1280.0, y1 / 1080.0];
    p.t.list.lamina(r, 0.0, 0.0, alpha(CORES[b], op), [mistura(0.47, 0.57, t), mistura(0.24, 0.34, t), 0.0], s, uv);
}

/// O meio de uma lâmina, com as faixas de cima e de baixo. `corte`: (fica só o lado esquerdo?,
/// onde a prata está) no meio de uma troca.
fn centro(p: &mut Pano, b: usize, corte: Option<(bool, f32)>, op: f32) {
    let (ini, fim) = p.lados();
    let limites = |k: usize| match corte {
        None => (ini, fim),
        Some((true, x)) => (ini, u(x + corte_da(true)[k])),
        Some((false, x)) => (u(x + corte_da(false)[k]), fim),
    };
    if corte.is_none() { luz(p, b, ini, fim, 0.0, 1080.0, op); } else {
        for k in 0..27 { let (a, z) = limites(k); luz(p, b, a, z, k as f32 * 40.0, (k + 1) as f32 * 40.0, op); }
    }
    let m = imagens(p.ui());
    for n in 0..2 {
        let (x0, x1) = (u(FAIXAS[b][n].0 as f32), u(FAIXAS[b][n].1 as f32));
        let (y0, y1) = if n == 0 { (0.0, FAIXA_CIMA as f32) } else { (FAIXA_BAIXO as f32, 1080.0) };
        let forca = if n == 0 { 0.52 } else { 0.48 } * op;
        // Numa tela mais alta, a faixa continua até a borda.
        let (topo, pe) = p.alturas();
        let (sy, sh) = if n == 0 { (topo, -topo) } else { (720.0, pe - 720.0) };
        if sh > 0.5 && corte.is_none() { p.ret(x0, sy, x1 - x0, sh, 0.0, alpha(para_cor(CORES[b], PRETO, escuro_da_faixa(n == 1, n as f32)), forca)); }
        let pedacos: Vec<usize> = if corte.is_none() { vec![usize::MAX] } else { ((y0 / 40.0) as usize..=((y1 - 1.0) / 40.0) as usize).collect() };
        for k in pedacos {
            let (a, z, ya, yz) = if k == usize::MAX { (x0, x1, y0, y1) } else {
                let (a, z) = limites(k);
                (a.max(x0), z.min(x1), (k as f32 * 40.0).max(y0), ((k + 1) as f32 * 40.0).min(y1))
            };
            if z <= a { continue; }
            match m.and_then(|m| m.faixa(b, n)) {
                Some(l) => {
                    let [u0, v0, u1, v1] = l.dentro();
                    let (tx, ty) = (|x: f32| u0 + (u1 - u0) * (x - x0) / (x1 - x0), |y: f32| v0 + (v1 - v0) * (y - y0) / (y1 - y0));
                    p.folha([tx(a), ty(ya), tx(z), ty(yz)], a, u(ya), z - a, u(yz - ya), op);
                }
                None => {
                    let cor = para_cor(CORES[b], PRETO, escuro_da_faixa(n == 1, ((ya + yz) * 0.5 - y0) / (y1 - y0)));
                    p.ret(a, u(ya), z - a, u(yz - ya), 0.0, alpha(cor, forca));
                }
            }
        }
    }
}

fn corte_da(chega: bool) -> &'static [f32; 27] { if chega { &CORTE_ESQ } else { &CORTE_DIR } }

/// Uma imagem de pé, da altura da tela, com a esquerda em `x` (na régua de 1920).
fn de_pe(p: &mut Pano, l: Lugar, x: f32, w: f32, op: f32) {
    let (topo, pe) = p.alturas();
    p.folha(l.dentro(), u(x), topo, u(w), pe - topo, op);
}

/// O que a entrada soma a cada lâmina (`ApplyStartupOpenProgress`): as da esquerda saem de trás
/// da cortina esquerda, e as da direita, da direita.
fn curva(t: f32, pontos: &[(f32, f32)]) -> f32 {
    if t <= pontos[0].0 { return pontos[0].1; }
    for p in pontos.windows(2) {
        if t <= p[1].0 { return mistura(p[0].1, p[1].1, (t - p[0].0) / (p[1].0 - p[0].0)); }
    }
    pontos[pontos.len() - 1].1
}
fn entrada_da(k: usize, foco: usize, t: f32) -> f32 {
    const PERTO: &[(f32, f32)] = &[(0.567, 210.0), (0.633, 203.0), (0.667, 194.0), (0.700, 167.0), (0.733, 138.0), (0.767, 111.0), (0.800, 97.0), (0.867, 78.0), (0.933, 59.0), (1.0, 39.0), (1.067, 20.0), (1.133, 3.0), (1.167, 0.0)];
    match k as i32 - foco as i32 {
        0 => curva(t, &[(0.600, -110.0), (0.700, -85.0), (0.767, -38.0), (0.800, -15.0), (0.833, 0.0)]),
        d if d < 0 => curva(t, &[(0.800, -60.0), (1.0, -42.0), (1.067, -26.0), (1.133, -9.0), (1.167, 0.0)]),
        1 => curva(t, PERTO),
        2 => (curva(t, PERTO) - 71.0).max(curva(t, &[(0.833, 20.0), (1.0, 12.0), (1.067, 7.0), (1.100, 4.0), (1.133, 1.0), (1.167, 0.0)])),
        _ => curva(t, &[(0.900, 80.0), (1.0, 68.0), (1.067, 30.0), (1.133, 7.0), (1.167, 0.0)]),
    }
}

/// As lâminas dos dois lados e as sobras: a arte da troca `de` → `para`, em `prog`; `fora`, o
/// quanto elas já saíram para um menu abrir; `t`, a entrada.
fn fitas(p: &mut Pano, de: usize, para: usize, prog: f32, fora: f32, t: f32) {
    let ui = p.ui();
    let Some(m) = imagens(ui) else { return };
    let do_pacote = m.fita(para, 0).is_some();
    let lado = |k: usize| if k <= para { -800.0 } else { 800.0 } * fora;
    let abrindo = curva(t, &[(0.767, 0.0), (0.800, 1.0)]);

    /* as sobras, atrás de todas */
    let (ini, fim) = p.lados();
    let (topo, pe) = p.alturas();
    for (k, l, sinal) in [(5usize, -800.0 * fora, -1.0f32), (6, 800.0 * fora, 1.0)] {
        let (x, w) = (FITAS[para][k].0 as f32, FITAS[para][k].1 as f32);
        if let Some(f) = m.fita(para, k) { de_pe(p, f, x + l, w, abrindo); }
        // Numa tela mais larga, e sem o pacote, a sobra é o cinza liso.
        let (a, z) = if sinal < 0.0 {
            (ini, if do_pacote { u(l) } else { u(FITAS[para][0].0 as f32 + 64.0 + l) })
        } else {
            (if do_pacote { u(1920.0 + l) } else { let u4 = FITAS[para][4]; u(u4.0 as f32 + if para == 4 { 1784.0 - 324.0 } else { 80.0 } + l) }, fim)
        };
        p.ret(a, topo, z - a, pe - topo, 0.0, alpha(PRATA_DO_LADO, abrindo));
    }

    /* as cinco: a que anda por cima, e as outras das mais longe às mais perto da aberta */
    let anda = if para > de { para } else { de };
    let peso = |k: usize| if de != para && k == anda { 100 } else if de == para && k == para { 70 } else { 60 - k.abs_diff(para) as i32 };
    let mut ordem = [0usize, 1, 2, 3, 4];
    ordem.sort_by_key(|&k| peso(k));
    for k in ordem {
        let (x_de, x_para) = (FITAS[de][k].0 as f32, FITAS[para][k].0 as f32);
        let x = x_para + (x_de - x_para) * (1.0 - prog) + lado(k) + if t < ABRE { entrada_da(k, para, t) } else { 0.0 };
        let w = FITAS[para][k].1 as f32;
        if let Some(l) = m.fita(para, k) { de_pe(p, l, x, w, 1.0); } else if let Some(l) = m.propria(para, k) {
            let w = l.px[0];
            de_pe(p, l, x, w, 1.0);
            let nome = ROTULOS[k];
            let letra = (Normal, 24.0);
            let larg = p.mede(letra, nome);
            // Na régua de 1920: o meio da chapa, e o começo do nome.
            let (cx, y) = if k == para { (105.0, 205.0) } else if k > para { (58.0, 250.0) } else { (99.0, 245.0) };
            let (cx, cy) = (u(x + cx), de_alto(p, y) + larg * 0.5);
            p.de_pe(letra, cx, cy, nome, argb(0xff1c1c1c));
        }
        if fora < 0.01 && k != para && t >= ABRE && prog >= 1.0 && ui.blades.tela == Tela::Raiz && !no_guia(ui) {
            p.alvo_agir(u(x + 30.0), topo, u(75.0), pe - topo, ir_para_lamina, k);
        }
    }
}

/// As duas cortinas da entrada, que se afastam do meio.
fn cortinas(p: &mut Pano, t: f32) {
    const ONDE: [(f32, f32, f32); 15] = [
        (0.0, 714.0, 1228.0), (0.0333, 691.0, 1250.0), (0.0667, 649.0, 1290.0), (0.1, 610.0, 1328.0), (0.1667, 533.0, 1402.0), (0.2333, 448.0, 1484.0), (0.3, 396.0, 1534.0),
        (0.3667, 332.0, 1595.0), (0.4333, 271.0, 1653.0), (0.5, 213.0, 1708.0), (0.5667, 177.0, 1739.0), (0.7667, 169.0, 1741.0), (0.9667, 148.0, 1746.0), (1.0667, 128.0, 1749.0), (1.167, 105.0, 1751.0),
    ];
    let k = ONDE.iter().rposition(|p| t >= p.0).unwrap_or(0).min(ONDE.len() - 2);
    let q = (t - ONDE[k].0) / (ONDE[k + 1].0 - ONDE[k].0);
    let (esq, dir) = (mistura(ONDE[k].1, ONDE[k + 1].1, q), mistura(ONDE[k].2, ONDE[k + 1].2, q));
    let suave = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    let op = 1.0 - suave((t - 1.033) / 0.134);
    let (ini, fim) = p.lados();
    let (topo, pe) = p.alturas();
    let m = imagens(p.ui());
    let beira = m.map_or([None, None], |m| [m.um(DE_CORTINAS), m.um(DE_CORTINAS + 1)]);
    let folga = |k: usize| if beira[k].is_some() { 100.0 } else { 0.0 };
    // Um fio por baixo da imagem, para não abrir uma fresta.
    let fio = |k: usize| if beira[k].is_some() { 1.0 } else { 0.0 };
    p.ret(ini, topo, u(esq - folga(0) + fio(0)) - ini, pe - topo, 0.0, alpha(PRATA_DO_LADO, op));
    p.ret(u(dir + folga(1) - fio(1)), topo, fim - u(dir + folga(1) - fio(1)), pe - topo, 0.0, alpha(PRATA_DO_LADO, op));
    if let Some(l) = beira[0] { de_pe(p, l, esq - 100.0, 100.0, op); }
    if let Some(l) = beira[1] { de_pe(p, l, dir, 100.0, op); }
}

/* ------------------------------------------------------------------ */
/* O desenho do Início                                                */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
pub fn inicio(list: &mut QuadList, _theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| corpo(&mut Pano::novo(list, atlas, fonts, ui, w, h), lib, true));
}

/// `vivo`: o Início é a tela da frente (no guia, ele fica por baixo).
fn corpo(p: &mut Pano, lib: &Library, vivo: bool) {
    let ui = p.ui();
    let e = &ui.blades;
    let (de, para, nt) = e.nav;
    let prog = sai(nt / NAV_ANDA);
    let (de, para) = if nt >= NAV_ANDA { (para, para) } else { (de, para) };
    // As imagens ainda não chegaram: as duas cortinas fechadas.
    if e.abre_t <= 0.0 && imagens(ui).is_none() && !ui.motion.reduced { p.tudo(PRATA_DO_LADO); return; }
    p.tudo(CORES[para]);
    let nasce = { let x = ((e.abre_t - 0.36) / 0.30).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    centro(p, para, None, if e.abre_t < ABRE { nasce } else { 1.0 });
    if de != para {
        // A cor de antes fica do lado de onde a lâmina que anda ainda não passou.
        let chega = para > de;
        let k = if chega { para } else { de };
        let (a, b) = (FITAS[de][k].0 as f32, FITAS[para][k].0 as f32);
        centro(p, de, Some((chega, b + (a - b) * (1.0 - prog))), 1.0);
    }

    /* o que está aberto: o de antes some, as lâminas saem ou voltam, o novo aparece */
    let t = e.tela_t;
    let muda_fundo = (e.tela == Tela::Raiz) != (e.antes == Tela::Raiz);
    let (abre, some) = (e.tela != Tela::Raiz, e.antes != Tela::Raiz);
    let q = sai((t - SAI) / EXPANDE);
    let fora = match (some, abre) { (false, true) => q, (true, false) => 1.0 - q, (true, true) => 1.0, _ => 0.0 };
    let fora = if t >= SAI + EXPANDE { if abre { 1.0 } else { 0.0 } } else { fora };
    let com_menu = if muda_fundo { if abre { t >= SAI } else { t < SAI + EXPANDE } } else { abre };
    if com_menu { fundo_do_menu(p, para); }

    let marca = p.marca();
    let (mostra, op) = if t < SAI { (e.antes, 1.0 - t / SAI) } else { (e.tela, ((t - SAI - if muda_fundo { EXPANDE } else { 0.1 }) / ENTRA).clamp(0.0, 1.0)) };
    let na_nav = if nt < NAV_FIM { ((nt - NAV_ANDA) / (NAV_FIM - NAV_ANDA)).clamp(0.0, 1.0) } else { 1.0 };
    let na_entrada = curva(e.abre_t, &[(0.967, 0.0), (1.0, 0.12), (1.033, 0.36), (1.067, 0.57), (1.1, 0.83), (1.133, 1.0)]);
    let op = op * na_entrada * if mostra == Tela::Raiz { na_nav } else { 1.0 };
    if op > 0.0 {
        match mostra {
            Tela::Raiz => raiz(p, para, vivo),
            Tela::Estante => estante(p, vivo),
            Tela::Jogos => jogos(p, lib, vivo),
            Tela::Programas(k) => programas(p, k, vivo),
        }
        if op < 1.0 { p.apagar(marca, 0.0, 0.0, op); }
    }
    if fora < 1.0 { fitas(p, de, para, if de == para { 1.0 } else { prog }, fora, e.abre_t); }
    if e.abre_t < ABRE { cortinas(p, e.abre_t); }
}

/// Uma linha de menu (`BladesMenuButtonStyle`): o ícone, o nome e o valor. `caixa`: o ícone.
#[allow(clippy::too_many_arguments)]
fn linha_do_menu(p: &mut Pano, r: [f32; 4], foco: bool, nome: &str, valor: &str, tam: f32, texto_x: f32, fundo: Color) {
    let [x, y, w, h] = r;
    if foco {
        p.ret(x, y, w, h, 3.0, argb(0xb4f2f7ef));
        p.ao_lado(x, y, w, h, argb(0xd8ffffff), argb(0x90e2ebdc));
        p.ret(x, y, w, 1.0, 0.0, argb(0xdfffffff));
        p.ret(x, y + h - 2.0, w, 2.0, 0.0, argb(0x44262f24));
    } else {
        p.ret(x, y, w, h, 3.0, fundo);
        p.ret(x, y + h - 1.0, w, 1.0, 0.0, argb(0x6a315c2e));
    }
    let cor = if foco { argb(0xff111111) } else { argb(0xff1b1b1b) };
    let vw = if valor.is_empty() { 0.0 } else { p.na_direita((Normal, tam), x + w - 12.0, y + h * 0.5, valor, cor) + 12.0 };
    p.diz_ate((Normal, tam), x + texto_x, y + h * 0.5, nome, w - texto_x - 10.0 - vw, cor);
}

/// A tela de uma lâmina.
fn raiz(p: &mut Pano, b: usize, vivo: bool) {
    let ui = p.ui();
    let e = &ui.blades;
    let ox = p.ox;
    p.ox += u(FOLGA[b]);
    let v = menu(ui, b);
    let sel = if b == e.lamina { e.sel.min(v.len() - 1) } else { 0 };
    let na_bandeja = e.bandeja && b == e.lamina;
    let item = &v[sel];

    p.diz((Normal, 30.0), 216.5, 71.0, TITULOS[b], argb(0x55000000));
    p.diz((Normal, 30.0), 216.0, 70.0, TITULOS[b], argb(0xf4ffffff));

    /* o lado direito, e o que cada lâmina tem de seu */
    match b {
        LOJA => {
            p.borda(580.0, 112.0, 372.0, 286.0, 4.0, argb(0x74f3d2a9), argb(0xa56e553e), 2.0);
            p.ao_lado(582.0, 114.0, 368.0, 282.0, argb(0x79f5e2c9), argb(0x2cffe4b7));
            aneis(p, [582.0, 114.0, 368.0, 282.0], 3.0, true);
            p.diz_ate((Normal, 25.0), 606.0, 144.0, &item.nome, 322.0, TINTA);
            p.paragrafo((Normal, 19.0), 606.0, 166.0, &item.texto, 320.0, 27.0, 4, TINTA);
            desenho(p, Ico::Live, 580.0 + 372.0 - 20.0 - 71.0, 112.0 + 286.0 - 18.0 - 39.0, 142.0, 78.0, 1.0);
            faixa_live(p, [580.0, 408.0, 372.0, 96.0], argb(0xcc5f6160), 0.0);
        }
        SISTEMA => {
            p.ret(206.0, 108.0, 408.0, 1.0, 0.0, argb(0x653e2c58));
            p.ao_lado(206.0, 118.0, 408.0, 356.0, argb(0x21ffffff), NADA);
            p.ret(624.0, 108.0, 1.0, 486.0, 0.0, argb(0x40ffffff));
            p.ret(625.0, 108.0, 1.0, 486.0, 0.0, argb(0x302b2140));
            p.paragrafo((Normal, 25.0), 650.0, 124.0, &item.nome, 330.0, 33.0, 2, TINTA);
            p.paragrafo((Normal, 19.0), 650.0, 196.0, &item.texto, 335.0, 27.0, 8, TINTA);
        }
        _ => {
            cartao(p);
            if b == LIVE {
                desenho(p, Ico::Live, 704.0 + 95.0, 142.0 + 51.0, 190.0, 102.0, 1.0);
            } else {
                desenho(p, Ico::Xbox, 637.0 + 165.0, 104.0 + 66.0, 330.0, 132.0, 1.0);
            }
            p.ret(620.0, 256.0, 364.0, 2.0, 0.0, argb(0x32345e30));
            // Com um jogo aberto e o foco na bandeja, o lado direito fala dele.
            let (titulo, texto) = if na_bandeja {
                if x360::jogando(ui) { (ui.running_name.clone(), "O jogo está aberto. Aperte A para voltar a ele, ou X para fechar.".to_string()) }
                else { ("Abrir bandeja".into(), "Os jogos dos consoles clássicos.".into()) }
            } else { (item.nome.clone(), item.texto.clone()) };
            p.diz_ate((Normal, 25.0), 624.0, 283.0, &titulo, 370.0, TINTA);
            p.paragrafo((Normal, 24.0), 638.0, 304.0, &texto, 356.0, 32.0, 6, TINTA);
            if b == JOGOS { faixa_live(p, [206.0, 410.0, 392.0, 92.0], argb(0xd45c5f5f), 11.0); }
            if b == LIVE { faixa_live(p, [206.0, 406.0, 392.0, 96.0], argb(0xd85b5c5f), 12.0); }
        }
    }
    /* a lista */
    let w = if b == LOJA { 362.0 } else { 408.0 };
    for (k, l) in v.iter().enumerate() {
        let (y, h) = altura_da_linha(b, k);
        let foco = k == sel && !na_bandeja;
        let grande = b == LOJA;
        let fundo = if grande && k < 4 { argb(0x6ff2d2ae) } else { NADA };
        linha_do_menu(p, [206.0, y, w, h], foco, &l.nome, &l.valor, if grande { 25.0 } else { 21.0 }, 68.0, fundo);
        let lado = if grande && k < 4 { 40.0 } else { 30.0 };
        let (cx, cy) = (206.0 + if grande { 34.0 } else { 38.0 }, y + h * 0.5);
        match l.ico.filter(|&i| imagens(ui).is_some_and(|m| m.ico(i).is_some())) {
            Some(i) => desenho(p, i, cx, cy, lado, lado, 1.0),
            // O desenho do Windows é branco: na linha branca, ele escurece.
            None => p.glifo(l.glifo, cx, cy, lado * 0.85, if foco { argb(0xff7b837a) } else { argb(0xf0ffffff) }),
        }
        if vivo { p.alvo_foco(206.0, y, w, h, foco, |ui, i| (ui.blades.sel, ui.blades.bandeja) = (i, false), k); }
    }

    if tem_bandeja(b) { bandeja_na_tela(p, b, na_bandeja, vivo); }
    rodape(p, vivo);
    p.ox = ox;
}

/// Os anéis que se abrem na ponta de uma faixa (`BladeRingBackground`).
fn aneis(p: &mut Pano, r: [f32; 4], raio: f32, reflexo: bool) {
    let s = segundos(p.ui());
    let q = [p.x(r[0]), p.y(r[1]), p.l(r[2]), p.l(r[3])];
    let raio = p.l(raio);
    p.t.list.lamina(q, raio, 1.0, [1.0, 1.0, 1.0, 0.9], [r[2], r[3], if reflexo { 1.0 } else { 0.0 }], s, [0.0, 0.0, r[2], r[3]]);
}

/// A faixa cinza do Xbox LIVE.
fn faixa_live(p: &mut Pano, r: [f32; 4], cor: Color, lado: f32) {
    let [x, y, w, h] = r;
    p.borda(x, y, w, h, 7.0, cor, argb(0x87434644), 2.0);
    let k = p.escala();
    let q = [p.x(x + 2.0), p.y(y + 2.0), p.l(w - 4.0)];
    p.t.list.shade_do_alto(q[0], q[1], q[2], h * 0.5 * k, argb(0x30ffffff));
    aneis(p, [x + 2.0, y + 2.0, w - 4.0, h - 4.0], 6.0, false);
    desenho(p, Ico::Live, x + w * 0.5 + lado, y + h * 0.5, 176.0, h - 22.0, 1.0);
}

/// O cartão do jogador.
fn cartao(p: &mut Pano) {
    let ui = p.ui();
    let (x, y, w, h) = (206.0, 98.0, 386.0, 140.0);
    p.ret(x, y, w, h, 8.0, argb(0xc4efe6d6));
    p.ret(x + 1.0, y + 1.0, w - 2.0, 36.0, 7.0, argb(0x66f5cc52));
    p.borda(x, y, w, h, 8.0, NADA, argb(0x8a405d3b), 1.2);
    let nome = ui.gamertag.clone().unwrap_or_else(|| "Entrar".into());
    p.diz_ate((Normal, 27.0), x + 13.0, y + 19.0, &nome, w - 60.0, argb(0xff111111));
    desenho(p, Ico::Amigo, x + w - 23.0, y + 18.0, 22.0, 22.0, 0.95);

    /* a foto */
    let (fx, fy) = (x + 15.0, y + 53.0);
    p.borda(fx, fy, 78.0, 78.0, 0.0, argb(0x33ffffff), argb(0x7d5f6a62), 2.0);
    let r = [p.x(fx + 2.0), p.y(fy + 2.0), p.l(74.0)];
    match ui.avatar {
        a if a >= 0 => p.t.list.icon(r[0], r[1], r[2], r[2], a as u32, 0.0),
        _ => { p.ret(fx + 2.0, fy + 2.0, 74.0, 74.0, 0.0, argb(0xff8d9690)); p.glifo(icon::ACCOUNT, fx + 39.0, fy + 39.0, 48.0, BRANCO); }
    }

    /* as três linhas */
    let (tx, fim, l, cor) = (x + 99.0, x + w - 11.0, (Normal, 24.0), argb(0xff101010));
    let linhas = [y + 59.0, y + 87.0, y + 114.0];
    p.diz(l, tx, linhas[0], "Rep", cor);
    for k in 0..5 {
        let cx = fim - 12.0 - 24.0 * k as f32;
        p.glifo(icon::STAR, cx + 0.8, linhas[0] + 0.8, 17.0, argb(0xcc645727));
        p.glifo(icon::STAR, cx, linhas[0], 17.0, argb(0xffd2bd29));
    }
    desenho(p, Ico::G, tx + 12.0, linhas[1] - 2.0, 24.0, 24.0, 1.0);
    p.diz(l, tx + 25.0, linhas[1], "amerscore", cor);
    p.na_direita(l, fim - 5.0, linhas[1], if ui.gamerscore.is_empty() { "0" } else { &ui.gamerscore }, cor);
    p.diz(l, tx, linhas[2], "Zona", cor);
    p.na_direita(l, fim, linhas[2], "Recreação", cor);
}

/// A bandeja, embaixo da lista.
fn bandeja_na_tela(p: &mut Pano, b: usize, foco: bool, vivo: bool) {
    let ui = p.ui();
    let x = match b { MIDIA => 226.0, LIVE => 198.0, _ => 216.0 };
    let y = 523.0;
    let (larg, linha) = (if b == LIVE { 798.0 } else { 788.0 }, argb(0x743b5b2b));
    let forca = if foco { 0.55 } else { 0.0 };
    p.borda(x + 10.0, y + 8.0, larg, 45.0, 22.5, alpha(BRANCO, 0.16 + forca), linha, 2.0);
    let q = [p.x(x + 12.0), p.y(y + 10.0), p.l(larg - 4.0), p.l(20.0)];
    p.t.list.lamina(q, p.l(20.0), 2.0, alpha(BRANCO, 0.30), [0.5, 0.0, 0.62], 1.0, [0.0, 0.0, 1.0, 1.0]);
    p.borda(x, y, 62.0, 62.0, 31.0, alpha(BRANCO, 0.26 + forca * 0.5), linha, 2.0);
    let q = [p.x(x + 2.0), p.y(y + 2.0), p.l(58.0), p.l(58.0)];
    p.t.list.lamina(q, p.l(29.0), 2.0, alpha(BRANCO, 0.42), [0.35, 0.28, 0.6], 0.6, [0.0, 0.0, 1.0, 1.0]);
    // O desenho de ejetar deitado: a seta e a barra.
    let cor = if foco { argb(0xd03b5b2b) } else { linha };
    for k in 0..14 {
        let a = k as f32 / 14.0;
        p.ret(x + 22.0 + k as f32, y + 30.5 - 9.5 * a, 1.05, 19.0 * a, 0.0, cor);
    }
    p.ret(x + 39.0, y + 20.5, 3.0, 20.0, 0.0, cor);
    let nome = if x360::jogando(ui) { format!("Voltar a {}", ui.running_name) } else { "Abrir bandeja".into() };
    p.diz_ate((Normal, 21.0), x + 82.0, y + 28.5, &nome, 672.0, argb(0xff111111));
    if vivo { p.alvo_foco(x, y, 798.0, 62.0, foco, |ui, _| ui.blades.bandeja = true, 0); }
}

/// Um botão do controle de vidro (`BladePadGlyph`). `apagado`: o que só faz par com o outro.
fn bola(p: &mut Pano, b: Button, cx: f32, cy: f32, d: f32, apagado: bool) {
    if apagado {
        p.ret(cx - d * 0.5, cy - d * 0.5, d, d, d * 0.5, argb(0x88a8aca8));
        p.ret(cx - d * 0.30, cy - d * 0.44, d * 0.60, d * 0.40, d * 0.20, argb(0x66ffffff));
        p.no_meio((Meia, d * 0.54), cx, cy, b.fallback(p.ui().controller_icons.resolve(p.ui().controller)), argb(0x99555555));
        return;
    }
    let ps = p.ui().controller_icons.resolve(p.ui().controller) == Family::PlayStation;
    p.ret(cx - d * 0.5 - 0.7, cy - d * 0.5 - 0.7, d + 1.4, d + 1.4, d * 0.5 + 0.7, argb(0xff2b3924));
    p.botao(b, cx - d * 0.5, cy, d);
    if !ps { p.ret(cx - d * 0.32, cy - d * 0.45, d * 0.64, d * 0.36, d * 0.18, argb(0x5cffffff)); }
}

fn sombreado(p: &mut Pano, tam: f32, x: f32, cy: f32, t: &str, direita: bool) {
    let x = if direita { x - p.mede((Normal, tam), t) } else { x };
    p.diz((Normal, tam), x + 0.8, cy + 0.8, t, argb(0x66000000));
    p.diz((Normal, tam), x, cy, t, BRANCO);
}

/// O pé da lâmina: os quatro botões nos lugares deles.
fn rodape(p: &mut Pano, vivo: bool) {
    let ui = p.ui();
    let xis = if x360::jogando(ui) { "Fechar o jogo" } else if ui.gamertag.is_some() { "Meu perfil" } else { "Entrar" };
    bola(p, Button::Search, 262.0, 643.0, 24.0, true);
    bola(p, Button::Alternate, 247.0, 671.0, 24.0, false);
    sombreado(p, 20.0, 274.0, 671.0, xis, false);
    let b = ui.blades.lamina;
    bola(p, Button::Back, 900.0, 643.0, 24.0, b == JOGOS);
    if b != JOGOS { sombreado(p, 20.0, 882.0, 643.0, "Jogos", true); }
    bola(p, Button::Accept, 919.0, 671.0, 24.0, false);
    sombreado(p, 20.0, 897.0, 671.0, "Selecionar", true);
    if vivo {
        let l = p.mede((Normal, 20.0), xis);
        alvo_botao(p, 233.0, 657.0, 45.0 + l, 28.0, Button::Alternate);
        if b != JOGOS { alvo_botao(p, 800.0, 630.0, 114.0, 26.0, Button::Back); }
    }
}

fn alvo_botao(p: &mut Pano, x: f32, y: f32, w: f32, h: f32, b: Button) {
    let r = [p.x(x), p.y(y), p.l(w), p.l(h)];
    p.t.list.alvo(r[0], r[1], r[2], r[3], layout::Gesto::Botao(b));
}

/* ---------------- os menus de dentro ---------------- */

/// O fundo dos menus: a luz da lâmina, mais clara no meio, e as duas faixas escuras.
fn fundo_do_menu(p: &mut Pano, b: usize) {
    let (ini, fim) = p.lados();
    let (topo, pe) = p.alturas();
    let cor = CORES[b];
    luz(p, b, ini, fim, 0.0, 1080.0, 1.0);
    p.tudo(alpha(cor, 0.34));
    let r = [p.x(ini), p.y(topo), p.l(fim - ini), p.l(pe - topo)];
    p.t.list.lamina(r, 0.0, 2.0, alpha(para_cor(cor, BRANCO, 0.45), 0.37), [0.58, 0.33, 0.78], 0.62, [0.0, 0.0, 1.0, 1.0]);
    let faixa = alpha(para_cor(cor, PRETO, 0.38), 0.46);
    p.ret(ini, topo, fim - ini, 90.0 - topo, 0.0, faixa);
    p.ret(ini, 604.0, fim - ini, pe - 604.0, 0.0, faixa);
}

fn topo_do_menu(p: &mut Pano, titulo: &str) {
    let t = p.corta((Normal, 30.0), titulo, 940.0);
    p.diz((Normal, 30.0), 176.5, 69.0, &t, argb(0x55000000));
    p.diz((Normal, 30.0), 176.0, 68.0, &t, argb(0xf4ffffff));
}

fn pe_do_menu(p: &mut Pano, vivo: bool, a: &str, dicas: &[(Button, &str)]) {
    let fim = 1110.0;
    bola(p, Button::Back, fim - 13.0, 640.0, 24.0, false);
    sombreado(p, 22.0, fim - 31.0, 640.0, "Voltar", true);
    if !a.is_empty() {
        bola(p, Button::Accept, fim - 13.0, 671.0, 24.0, false);
        sombreado(p, 22.0, fim - 31.0, 671.0, a, true);
    }
    if vivo { alvo_botao(p, fim - 110.0, 626.0, 112.0, 28.0, Button::Back); }
    p.dicas(176.0, 656.0, 20.0, 18.0, 16.0, BRANCO, dicas);
}

/// Uma lista que rola dentro de uma janela: `desenha(p, n, y, foco)` para cada linha à vista. A
/// que passa da borda some aos poucos.
fn rolando(p: &mut Pano, n: usize, sel: usize, y: f32, alto: f32, linha: f32, mut desenha: impl FnMut(&mut Pano, usize, f32, bool)) {
    let de = p.ui().blades.rola.v();
    let ini = (de - 1.0).max(0.0) as usize;
    for k in ini..n.min(ini + (alto / linha) as usize + 3) {
        let ly = y + (k as f32 - de) * linha;
        // Quanto da linha está dentro da janela.
        let dentro = ((ly + linha).min(y + alto) - ly.max(y)) / linha;
        let op = ((dentro - 0.55) / 0.45).clamp(0.0, 1.0);
        if op <= 0.0 { continue; }
        let marca = p.marca();
        desenha(p, k, ly, k == sel);
        if op < 1.0 { p.apagar(marca, 0.0, 0.0, op); }
    }
}

fn glifo_da_lista(nome: &str) -> char {
    match nome {
        x360::FAVORITOS => icon::HEART_FILL,
        x360::RECENTES => icon::CLOCK,
        x360::CLASSICOS | x360::TODOS => icon::GAME,
        "Instalados" => icon::CHECK,
        "Mais jogados" => icon::STAR,
        _ => icon::LIBRARY,
    }
}

fn texto_da_lista(nome: &str) -> String {
    match nome {
        x360::TODOS => "Todos os jogos da sua biblioteca, em ordem de título.".into(),
        x360::FAVORITOS => "Os que você marcou como favoritos.".into(),
        x360::RECENTES => "Do último que você abriu ao mais antigo.".into(),
        x360::CLASSICOS => "Os jogos dos consoles clássicos, pelos emuladores.".into(),
        "Instalados" => "Os que estão prontos para jogar neste PC.".into(),
        "Mais jogados" => "Os que têm mais horas.".into(),
        outra => format!("Os jogos que vêm de {outra}."),
    }
}

/// `BladesGamesLibraryRootSubmenu`: as listas de jogos.
fn estante(p: &mut Pano, vivo: bool) {
    let ui = p.ui();
    let sel = ui.blades.estante;
    topo_do_menu(p, "Biblioteca de jogos");
    let v = &ui.x360_listas;
    rolando(p, v.len(), sel, 98.0, 498.0, 80.0, |p, k, y, foco| {
        let (x, w, h) = (162.0, 486.0, 72.0);
        p.sombra(x, y + 1.0, w, h, 0.0, 6.0, 0.18);
        p.borda(x, y, w, h, 8.0, if foco { argb(0xeaf4f7f0) } else { argb(0x72d7f0c7) }, argb(0x77315c2e), 2.0);
        p.glifo(glifo_da_lista(v[k].0), x + 16.0 + 20.0, y + h * 0.5, 30.0, if foco { argb(0xff5a7a4a) } else { argb(0xe8ffffff) });
        let vw = p.na_direita((Normal, 27.0), x + w - 16.0, y + h * 0.5, &v[k].1.len().to_string(), TINTA);
        p.diz_ate((Normal, 27.0), x + 82.0, y + h * 0.5, v[k].0, w - 112.0 - vw, TINTA);
        if vivo { p.alvo_foco(x, y, w, h, foco, |ui, i| ui.blades.estante = i, k); }
    });
    if let Some(l) = v.get(sel) {
        p.diz_ate((Normal, 29.0), 674.0, 130.0, l.0, 430.0, TINTA);
        p.paragrafo((Normal, 25.0), 674.0, 164.0, &texto_da_lista(l.0), 430.0, 34.0, 4, TINTA);
    }
    pe_do_menu(p, vivo, "Selecionar", &[]);
}

/// `BladesStandardSubmenu`: os programas de um assunto.
fn programas(p: &mut Pano, k: usize, vivo: bool) {
    let ui = p.ui();
    topo_do_menu(p, ["Vídeos", "Música", "Internet e outros"][k.min(2)]);
    let v = &ui.x360.programas[k.min(2)];
    let sel = ui.blades.programa;
    let icone = |p: &mut Pano, a: &crate::painel_pc::App, cx: f32, cy: f32, d: f32| {
        let r = [p.x(cx - d * 0.5), p.y(cy - d * 0.5), p.l(d)];
        if a.slot >= 0 { p.t.list.icone_solto(r[0], r[1], r[2], a.slot as u32); } else { p.glifo(icon::APPS, cx, cy, d * 0.8, BRANCO); }
    };
    if v.is_empty() {
        p.paragrafo((Normal, 24.0), 176.0, 150.0, if ui.pc.apps.is_empty() { "Lendo os aplicativos do PC…" } else { "Nenhum programa deste assunto." }, 460.0, 32.0, 2, TINTA);
    }
    rolando(p, v.len(), sel, 144.0, 414.0, 70.0, |p, n, y, foco| {
        let Some(a) = ui.pc.apps.get(v[n]) else { return };
        linha_do_menu(p, [164.0, y, 486.0, 70.0], foco, &a.nome, "", 27.0, 80.0, NADA);
        icone(p, a, 164.0 + 14.0 + 21.0, y + 35.0, 42.0);
        if vivo { p.alvo_foco(164.0, y, 486.0, 70.0, foco, |ui, i| ui.blades.programa = i, n); }
    });
    p.borda(672.0, 150.0, 446.0, 384.0, 8.0, argb(0x25ffffff), argb(0x66265a28), 2.0);
    if let Some(a) = v.get(sel).and_then(|&a| ui.pc.apps.get(a)) {
        p.diz_ate((Normal, 28.0), 694.0, 190.0, &a.nome, 402.0, TINTA);
        icone(p, a, 895.0, 350.0, 128.0);
        p.no_meio((Normal, 24.0), 895.0, 470.0, "Abrir agora", TINTA);
    }
    pe_do_menu(p, vivo, "Abrir", &[]);
}

/// Os nomes numa fileira, com o de agora em `x`: os de antes ficam à esquerda dele.
fn fileira(p: &mut Pano, nomes: &[&str], agora: usize, vivo: bool, ir: fn(&mut UiState, usize)) {
    let l = (Normal, 30.0);
    let (y, folga, inicio) = (128.0, 58.0, 170.0);
    let larg: Vec<f32> = nomes.iter().map(|n| p.mede(l, n)).collect();
    // A fileira só anda quando não cabe inteira.
    let total: f32 = larg.iter().sum::<f32>() + folga * nomes.len().saturating_sub(1) as f32;
    let antes: f32 = larg[..agora.min(larg.len())].iter().sum::<f32>() + folga * agora as f32;
    let mut x = inicio - if total > 948.0 { (antes - 160.0).clamp(0.0, total - 948.0) } else { 0.0 };
    for (k, nome) in nomes.iter().enumerate() {
        // Some para quem passa das bordas.
        let op = ((x - inicio + 60.0) / 60.0).clamp(0.0, 1.0) * ((1118.0 + 60.0 - x - larg[k]) / 60.0).clamp(0.0, 1.0);
        if op > 0.0 {
            if k == agora { p.diz(l, x + 1.0, y + 1.0, nome, alpha(argb(0x66222222), 0.4 * op)); }
            p.diz(l, x, y, nome, if k == agora { alpha(BRANCO, op) } else { alpha(argb(0xff1c241a), 0.62 * op) });
            if vivo { p.alvo_agir(x - 8.0, y - 20.0, larg[k] + 16.0, 40.0, ir, k); }
        }
        x += larg[k] + folga;
    }
}

/// `BladesGameLibrarySubmenu`: os jogos de uma lista.
fn jogos(p: &mut Pano, lib: &Library, vivo: bool) {
    let ui = p.ui();
    let e = &ui.blades;
    topo_do_menu(p, "Biblioteca de jogos");
    let nomes: Vec<&str> = ui.x360_listas.iter().map(|l| l.0).collect();
    let agora = nomes.iter().position(|n| *n == e.lista).unwrap_or(0);
    fileira(p, &nomes, agora, vivo, escolher_lista);
    let (x, y, w) = (160.0, 156.0, 488.0);
    if e.itens.is_empty() {
        p.paragrafo((Normal, 24.0), x + 14.0, y + 12.0, if e.lista == x360::FAVORITOS { "Nenhum favorito ainda. Na página de um jogo, escolha Favoritar." } else { "Nenhum jogo nesta lista." }, w - 28.0, 32.0, 3, TINTA);
    }
    rolando(p, e.itens.len(), e.item, y, 382.0, 56.0, |p, n, ly, foco| {
        let g = e.itens[n] as usize;
        if g >= lib.len() { return; }
        linha_do_menu(p, [x, ly, w, 56.0], foco, lib.title(g), "", 24.0, 72.0, NADA);
        p.capa(lib, g, x + 14.0 + 7.0, ly + 7.0, 28.0, 42.0);
        if vivo { p.alvo_foco(x, ly, w, 56.0, foco, |ui, i| { let e = &mut ui.blades; e.item = i; e.jogo = e.itens.get(i).copied().unwrap_or(u32::MAX); }, n); }
    });
    // Onde a lista está, para quem tem centenas de jogos.
    if e.itens.len() > 6 {
        let parte = (6.0 / e.itens.len() as f32).max(0.06);
        let onde = e.rola.v() / (e.itens.len() as f32 - 6.0).max(1.0);
        p.ret(x + w + 6.0, y, 3.0, 382.0, 1.5, argb(0x30000000));
        p.ret(x + w + 6.0, y + 382.0 * (1.0 - parte) * onde.min(1.0), 3.0, 382.0 * parte, 1.5, argb(0xb0ffffff));
    }

    /* o painel do jogo em foco */
    let (px, pw, ph) = (668.0, 450.0, 382.0);
    p.borda(px, y, pw, ph, 8.0, argb(0x30ffffff), argb(0x66265a28), 2.0);
    if let Some(g) = jogo_em_foco(ui).map(|g| g as usize).filter(|&g| g < lib.len()) {
        p.diz_ate((Normal, 27.0), px + 18.0, y + 14.0 + 18.0, lib.title(g), pw - 36.0, TINTA);
        p.ret(px + 1.0, y + 62.0, pw - 2.0, 84.0, 0.0, argb(0x2cffffff));
        p.capa(lib, g, px + 24.0 + 16.0, y + 69.0, 46.0, 69.0);
        p.diz_ate((Normal, 24.0), px + 110.0, y + 88.0, lib.title(g), 320.0, TINTA);
        let aberto = !ui.running_target.is_empty() && ui.running_target == lib.target(g);
        let vindo = lib.vindo(g).map(|q| format!("Baixando · {q}%"));
        p.diz((Normal, 24.0), px + 110.0, y + 121.0, if aberto { "Aberto agora" } else if crate::retomar::guardado(lib.target(g)) { "Guardado no SSD" } else if let Some(v) = &vindo { v } else if lib.instalado(g) { "Jogar agora" } else { "Não instalado" }, TINTA);
        if let Some(q) = lib.vindo(g) {
            p.ret(px + 1.0, y + 142.0, pw - 2.0, 4.0, 0.0, argb(0x30000000));
            p.ret(px + 1.0, y + 142.0, (pw - 2.0) * q as f32 / 100.0, 4.0, 0.0, argb(0xff5aa213));
        }
        let (ax, ay, aw, ah) = (px + 18.0, y + 160.0, 300.0, 168.75);
        p.arte(lib, g as u32, ax, ay, aw, ah, 1.0);
        p.borda(ax, ay, aw, ah, 0.0, NADA, argb(0x66265a28), 1.5);
        let ficha = [
            if lib.minutes[g] > 0 { x360::tempo(lib.minutes[g]) } else { String::new() },
            if lib.plataforma[g].is_empty() { "PC".to_string() } else { lib.plataforma[g].to_string() },
            if lib.favorite[g] { "Favorito".into() } else { String::new() },
        ];
        for (n, t) in ficha.iter().filter(|t| !t.is_empty()).enumerate() { p.diz_ate((Normal, 18.0), ax + aw + 14.0, ay + 12.0 + 28.0 * n as f32, t, 96.0, TINTA); }
        let vez = ui.play_history.get(lib.target(g)).map(|h| h.label.clone())
            .unwrap_or_else(|| if lib.minutes[g] > 0 { String::new() } else { "Nunca jogado".into() });
        p.diz_ate((Normal, 19.0), px + 18.0, y + ph - 26.0, &vez, 320.0, TINTA);
        p.na_direita((Normal, 20.0), px + pw - 18.0, y + ph - 26.0, &format!("{} de {}", e.item + 1, e.itens.len()), TINTA);
    }
    pe_do_menu(p, vivo, "Selecionar", &[(Button::Alternate, "Jogar"), (Button::LeftShoulder, ""), (Button::RightShoulder, "Listas"), (Button::LeftTrigger, ""), (Button::RightTrigger, "Rolar rápido")]);
}

/* ------------------------------------------------------------------ */
/* O guia                                                              */
/* ------------------------------------------------------------------ */

/// As fileiras do guia: os três do alto, dois menus, os seis do meio, o volume, o Início.
const G_ALTO: usize = 0;
const G_JOGO: usize = 1;
const G_PESSOAL: usize = 2;
const G_MEIO: usize = 3;
const G_VOLUME: usize = 4;
const G_INICIO: usize = 5;

fn itens_do_guia(ui: &UiState, pagina: usize) -> Vec<Item> {
    use Item::*;
    if pagina == 2 { return vec![Perfil, Conta, Ajustes, EasyFps, Ventoinhas, Temas, Energia]; }
    let mut v = Vec::new();
    if x360::jogando(ui) {
        v.extend([Retomar, Conquistas]);
        if ui.dlss5.is_some() { v.push(Dlss5); }
        if ui.overlay_jogo { v.push(Overlay); }
        v.push(Fechar);
    }
    if ui.tem_quick_resume { v.push(Guardados); }
    v.extend([Biblioteca, Catalogo, Downloads, Apps, Tarefas, Area]);
    v
}

/// Os seis botões do meio: o ícone, o nome e o que fazem.
fn botoes_do_meio(ui: &UiState) -> [(char, &'static str, Option<Item>, i8); 6] {
    [
        (if ui.audio.muted { icon::MUTE } else { icon::VOLUME }, if ui.audio.muted { "Reativar o som" } else { "Silenciar" }, Some(Item::Mudo), 0),
        ('\u{e738}', "Diminuir o volume", None, -5),
        (icon::ADD, "Aumentar o volume", None, 5),
        (icon::CAMERA, "Capturar imagem", Some(Item::Capturar), 0),
        (if ui.capture.recording { icon::STOP } else { icon::VIDEO }, if ui.capture.recording { "Parar a gravação" } else { "Gravar vídeo" }, Some(Item::Gravar), 0),
        (icon::POWER, "Energia", Some(Item::Energia), 0),
    ]
}

fn botoes_do_alto(ui: &UiState) -> [(char, &'static str, String, Item); 3] {
    let on = ui.social.retrato.amigos.iter().filter(|a| a.online).count();
    [
        (icon::PEOPLE, "Amigos e chat", on.to_string(), Item::Amigos),
        (icon::STAR, "Conquistas", if ui.achievements.is_empty() || !x360::jogando(ui) { String::new() } else { ui.achievements.iter().filter(|a| a.unlocked).count().to_string() }, if x360::jogando(ui) { Item::Conquistas } else { Item::Perfil }),
        (icon::DOWNLOAD, "Downloads", ui.downloads_ativos.to_string(), Item::Downloads),
    ]
}

fn explica(item: Item) -> &'static str {
    match item {
        Item::Retomar => "Volte ao jogo que está aberto.",
        Item::Conquistas => "As conquistas do jogo que está aberto.",
        Item::Dlss5 => "Ajuste o DLSS 5 com o jogo aberto.",
        Item::Guardados => "Experimental: os jogos parados no SSD, para voltar de onde pararam.",
        Item::Overlay => "Abra o menu do próprio jogo por cima dele.",
        Item::Capturar => "Guarde uma imagem do jogo.",
        Item::Gravar => "Grave um vídeo do jogo.",
        Item::Fechar => "Feche o jogo que está aberto.",
        Item::Inicio => "Volte para as lâminas.",
        Item::Biblioteca => "Todos os seus jogos.",
        Item::Catalogo => "Os jogos das suas fontes.",
        Item::Downloads => "O que está baixando agora.",
        Item::Amigos => "Quem está online, e as conversas.",
        Item::Perfil => "Seus jogos, seus pontos e as últimas conquistas.",
        Item::Conta => "Entre, saia ou troque a conta do Xbox.",
        Item::Volume | Item::Mudo => "O som do PC.",
        Item::EasyFps => "Mais quadros por segundo, com um botão.",
        Item::Ventoinhas => "Deixe o PC mais frio ou mais quieto.",
        Item::Ajustes => "Todas as configurações do Matrix.",
        Item::Temas => "Troque a dash.",
        Item::Energia => "Desligar, reiniciar, suspender ou sair.",
        Item::Apps => "Os programas deste PC.",
        Item::Tarefas => "O que está aberto e quanto cada coisa usa.",
        Item::Area => "Vá para a área de trabalho do Windows.",
        Item::Pontos => "Seus pontos, jogo por jogo.",
        Item::Atividade => "As últimas conquistas.",
        Item::Grupo => "Fale com os amigos por voz.",
        Item::Mensagens => "As conversas do Xbox.",
        Item::Conversas => "Discord, WhatsApp, Steam e Ubisoft.",
        Item::Ultimo => "Abra o último jogo de novo.",
        Item::Recentes => "O que você jogou por último.",
        Item::Video => "Os aplicativos de vídeo.",
        Item::Musica => "Os aplicativos de música.",
    }
}

fn abrir_pagina(ui: &mut UiState, k: usize) {
    let e = &mut ui.blades;
    if e.g_pagina == k { return; }
    (e.g_antes, e.g_pagina, e.g_pagina_t) = (e.g_pagina, k, 0.0);
    e.g_item[k.min(2)] = 0;
}

pub fn passo_do_guia(ui: &mut UiState, i: Input, aberto: bool) -> Action {
    if ui.console.busy {
        if !i.back { return Action::None; }
        ui.console.busy = false;
    }
    let pagina = ui.blades.g_pagina;
    if pagina > 0 {
        if i.back { abrir_pagina(ui, 0); return Action::None; }
        let v = itens_do_guia(ui, pagina);
        let k = (ui.blades.g_item[pagina] + i.down as usize).min(v.len() - 1).saturating_sub(i.up as usize);
        ui.blades.g_item[pagina] = k;
        return if i.accept { x360::fazer(ui, v[k]) } else { Action::None };
    }
    if i.back { return if aberto { Action::Resume } else { Action::Previous }; }
    if i.alternate && x360::jogando(ui) { return x360::fazer(ui, Item::Fechar); }
    let e = &mut ui.blades;
    let antes = e.g_linha;
    e.g_linha = (e.g_linha + i.down as usize).min(G_INICIO).saturating_sub(i.up as usize);
    if e.g_linha != antes {
        // A coluna passa de uma fileira à outra na mesma altura.
        e.g_coluna = match (antes, e.g_linha) { (_, G_ALTO) => e.g_coluna.min(2), (_, G_MEIO) => e.g_coluna.min(5), _ => e.g_coluna };
        return Action::None;
    }
    let lado = i.right.min(20) as i32 - i.left.min(20) as i32 + (i.tab_next || i.filter_next) as i32 - (i.tab_prev || i.filter_prev) as i32;
    let linha = e.g_linha;
    if lado != 0 {
        match linha {
            G_ALTO => e.g_coluna = (e.g_coluna as i32 + lado).clamp(0, 2) as usize,
            G_MEIO => e.g_coluna = (e.g_coluna as i32 + lado).clamp(0, 5) as usize,
            G_VOLUME => return Action::Volume((lado * 5).clamp(-100, 100) as i8),
            _ => {}
        }
        return Action::None;
    }
    if !i.accept { return Action::None; }
    let coluna = e.g_coluna;
    match linha {
        G_ALTO => { let b = botoes_do_alto(ui)[coluna.min(2)].3; x360::fazer(ui, b) }
        G_JOGO => { abrir_pagina(ui, 1); Action::None }
        G_PESSOAL => { abrir_pagina(ui, 2); Action::None }
        G_MEIO => match botoes_do_meio(ui)[coluna.min(5)] {
            (_, _, Some(b), _) => x360::fazer(ui, b),
            (.., passo) => Action::Volume(passo),
        },
        G_VOLUME => x360::fazer(ui, Item::Mudo),
        _ => x360::fazer(ui, Item::Inicio),
    }
}

/// O guia já no volume (as Configurações mandam para cá).
pub fn abrir_no_som(ui: &mut UiState) {
    let e = &mut ui.blades;
    (e.g_pagina, e.g_linha, e.no_guia, e.g_t) = (0, G_VOLUME, true, 0.0);
}

/// O guia: o painel dourado que entra pela esquerda, por cima do Início.
#[allow(clippy::too_many_arguments)]
pub fn guia(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, lib: &Library, ui: &UiState, w: f32, h: f32) {
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        let por_cima = crate::jogo_atras::desenhar(p.t.list, ui, w, h);
        if !por_cima { corpo(p, lib, false); }
        p.tudo([0.0, 0.0, 0.0, if por_cima { 0.45 } else { 0.72 } * sai(ui.blades.g_t / 0.22)]);
        layout::alvos_cobrir();
        painel(p);
    });
}

const G_TINTA: Color = argb(0xff2c2c20);
const G_CLARO: Color = argb(0xfff4f5d9);

fn linha_do_guia(p: &mut Pano, r: [f32; 4], foco: bool) {
    let [x, y, w, h] = r;
    p.ret(x, y, w, h, 2.0, argb(0x08ffffff));
    if foco {
        let meio = w * 0.45;
        p.ao_lado(x, y, meio, h, argb(0xfff7f8ce), argb(0xb5ffffd7));
        p.ao_lado(x + meio, y, w - meio, h, argb(0xb5ffffd7), argb(0x00ffffd7));
    }
    p.ret(x, y + h - 1.0, w, 1.0, 0.0, if foco { argb(0xffbbed6c) } else { argb(0x40837628) });
}

fn botao_do_guia(p: &mut Pano, r: [f32; 4], foco: bool) {
    let [x, y, w, h] = r;
    if foco { p.borda(x, y, w, h, 2.0, argb(0xfff7f8ce), argb(0xffbbed6c), 1.0); return; }
    p.borda(x, y, w, h, 2.0, argb(0x20ffffe8), argb(0x908f842f), 1.0);
    let q = [p.x(x + 1.0), p.y(y + 1.0), p.l(w - 2.0), p.l(h * 0.5)];
    p.t.list.shade_do_alto(q[0], q[1], q[2], q[3], argb(0x55ffffe8));
}

/// A largura do painel: a da página de casa, ou a das outras.
fn largo(k: usize) -> f32 { if k == 0 { 560.0 } else { 924.0 } }

fn painel(p: &mut Pano) {
    let ui = p.ui();
    let e = &ui.blades;
    let ox = p.ox;
    // O painel sai da borda da tela, e não da régua de 16:9.
    p.ox = 0.0;
    let pt = e.g_pagina_t;
    let larg = mistura(largo(e.g_antes), largo(e.g_pagina), sai((pt - 0.09) / 0.33));
    p.ox += -larg * (1.0 - sai(e.g_t / 0.30));

    /* a chapa */
    let (topo, pe) = p.alturas();
    let reto = larg - BEIRA;
    // A beira que vem pronta começa em `ouro(0.8)`. Os pedaços passam um do outro por um fio,
    // para não abrir uma fresta entre eles.
    p.ao_lado(0.0, topo, reto * 0.75 + 1.0, pe - topo, ouro(0.0), ouro(0.6));
    p.ao_lado(reto * 0.75, topo, reto * 0.25 + 1.0, pe - topo, ouro(0.6), ouro(1.0 - BEIRA / 560.0));
    if topo < 0.0 { p.ret(0.0, topo, reto, -topo, 0.0, bronze(0.0)); }
    for (y, h) in [(0.0, 95.0), (574.0, 146.0)] {
        p.desce(0.0, y, reto, h * 0.5 + 1.0, bronze(0.0), bronze(0.5));
        p.desce(0.0, y + h * 0.5, reto, h * 0.5, bronze(0.5), bronze(1.0));
    }
    if pe > 720.0 { p.ret(0.0, 720.0, reto, pe - 720.0, 0.0, bronze(1.0)); }
    p.ret(0.0, 94.0, reto, 2.0, 0.0, argb(0xffe8e9ca));
    p.ret(0.0, 573.0, reto, 2.0, 0.0, argb(0xffe3e7c7));
    if let Some(l) = imagens(ui).and_then(|m| m.um(DE_GUIA)) { p.folha(l.dentro(), reto, topo, BEIRA, pe - topo, 1.0); }
    p.na_direita((Normal, 21.0), larg - 87.0, 79.0, &ui.console_clock, G_CLARO);
    let nome = ui.gamertag.clone().unwrap_or_else(|| "Matrix".into());
    let nome = p.corta((Normal, 23.0), &nome, 245.0);
    let meio = 249.0 + p.mede((Normal, 23.0), &nome) * 0.5;
    p.de_pe((Normal, 23.0), larg - 42.0, meio, &nome, argb(0xff1a1a12));

    /* o conteúdo: o de antes some em 0,09 s, o painel anda, e o novo aparece */
    let marca = p.marca();
    let (mostra, op) = if pt < 0.09 { (e.g_antes, 1.0 - pt / 0.09) } else { (e.g_pagina, ((pt - 0.42) / 0.13).clamp(0.0, 1.0)) };
    let op = op * ((e.g_t - 0.30) / 0.14).clamp(0.0, 1.0);
    if op > 0.0 {
        if mostra == 0 { casa_do_guia(p); } else { pagina_do_guia(p, mostra); }
        let volta = if mostra > 0 { "Voltar" } else if x360::jogando(ui) { "Ao jogo" } else { "Voltar" };
        let fim = larg - 86.0;
        bola(p, Button::Back, fim - 12.0, 598.0, 23.0, false);
        sombreado(p, 21.0, fim - 27.0, 598.0, volta, true);
        bola(p, Button::Accept, fim - 12.0, 627.0, 23.0, false);
        sombreado(p, 21.0, fim - 27.0, 627.0, "Selecionar", true);
        if mostra == 0 && x360::jogando(ui) {
            bola(p, Button::Alternate, 114.0, 627.0, 23.0, false);
            sombreado(p, 18.0, 129.0, 627.0, "Fechar o jogo", false);
        }
        let recado = [&ui.audio.message, &ui.console.message, &ui.capture.message].into_iter().find(|m| !m.is_empty());
        if let Some(m) = recado { p.diz_ate((Normal, 17.0), 102.0, 662.0, m, larg - 200.0, argb(0xfffff3b0)); }
        if op < 1.0 { p.apagar(marca, 0.0, 0.0, op); }
    }
    p.ox = ox;
}

/// Um alvo do mouse numa fileira do guia: `i` = a fileira × 8 + a coluna.
fn focar(ui: &mut UiState, i: usize) { (ui.blades.g_linha, ui.blades.g_coluna) = (i / 8, i % 8); }

fn casa_do_guia(p: &mut Pano) {
    let ui = p.ui();
    let e = &ui.blades;
    let (x, w) = (102.0, 371.0);
    let l = (Normal, 22.0);

    /* quem está jogando */
    p.borda(x, 109.0, w, 82.0, 3.0, argb(0x18ffffff), argb(0x8097884d), 1.5);
    p.borda(x + 8.0, 119.0, 62.0, 62.0, 0.0, argb(0x18ffffff), argb(0x8097884d), 1.5);
    let r = [p.x(x + 9.5), p.y(120.5), p.l(59.0)];
    match ui.avatar {
        a if a >= 0 => p.t.list.icon(r[0], r[1], r[2], r[2], a as u32, 0.0),
        _ => p.glifo(icon::ACCOUNT, x + 39.0, 150.0, 38.0, G_TINTA),
    }
    p.diz(l, x + 78.0, 132.0, "Gamerscore", G_TINTA);
    p.na_direita(l, x + w - 9.0, 132.0, if ui.gamerscore.is_empty() { "0" } else { &ui.gamerscore }, G_TINTA);
    p.diz(l, x + 78.0, 161.0, "Situação", G_TINTA);
    p.na_direita(l, x + w - 9.0, 161.0, if ui.gamertag.is_some() { "Online" } else { "Sem conta" }, G_TINTA);

    /* a comunidade */
    p.borda(x, 201.0, w, 80.0, 3.0, NADA, argb(0x70958643), 1.0);
    let alto = botoes_do_alto(ui);
    let nome = if e.g_linha == G_ALTO { alto[e.g_coluna.min(2)].1 } else { "Comunidade" };
    p.diz(l, x + 6.0, 218.0, nome, G_TINTA);
    let cada = (w - 12.0) / 3.0;
    for (k, (g, _, n, _)) in alto.into_iter().enumerate() {
        let foco = e.g_linha == G_ALTO && e.g_coluna.min(2) == k;
        let r = [x + 6.0 + cada * k as f32 + 1.0, 240.0, cada - 2.0, 34.0];
        botao_do_guia(p, r, foco);
        let nw = p.mede((Normal, 21.0), &n);
        let folga = if n.is_empty() { 0.0 } else { 22.0 };
        let de = r[0] + (r[2] - 21.0 - folga - nw) * 0.5;
        p.glifo(g, de + 10.5, 257.0, 20.0, G_TINTA);
        p.diz((Normal, 21.0), de + 21.0 + folga, 257.0, &n, G_TINTA);
        p.alvo_foco(r[0], r[1], r[2], r[3], foco, focar, G_ALTO * 8 + k);
    }

    /* os dois menus */
    let jogo = if x360::jogando(ui) { ui.running_name.clone() } else { "Jogos e aplicativos".into() };
    for (k, y, nome) in [(G_JOGO, 286.0, jogo.as_str()), (G_PESSOAL, 328.0, "Ajustes pessoais")] {
        let foco = e.g_linha == k;
        linha_do_guia(p, [x, y, w, 42.0], foco);
        p.diz_ate((Normal, 23.0), x + 8.0, y + 21.0, nome, w - 16.0, G_TINTA);
        p.alvo_foco(x, y, w, 42.0, foco, focar, k * 8);
    }

    /* o som e as capturas */
    p.borda(x, 381.0, w, 92.0, 4.0, NADA, argb(0x80948846), 1.5);
    let cada = (w - 13.0) / 6.0;
    let meio = botoes_do_meio(ui);
    for (k, (g, _, item, _)) in meio.into_iter().enumerate() {
        let foco = e.g_linha == G_MEIO && e.g_coluna.min(5) == k;
        let r = [x + 6.5 + cada * k as f32, 387.5, cada, 34.0];
        botao_do_guia(p, r, foco);
        let forca = if item.is_none_or(|i| x360::pode(ui, i)) { 1.0 } else { 0.4 };
        let cx = r[0] + r[2] * 0.5;
        if g == '\u{e738}' { p.ret(cx - 7.0, 403.5, 14.0, 2.0, 0.0, G_TINTA); } else { p.glifo(g, cx, 404.5, 20.0, alpha(G_TINTA, forca)); }
        p.alvo_foco(r[0], r[1], r[2], r[3], foco, focar, G_MEIO * 8 + k);
    }
    let foco = e.g_linha == G_VOLUME;
    let r = [x + 6.5, 421.5, w - 13.0, 45.0];
    linha_do_guia(p, r, foco);
    let nome = if e.g_linha == G_MEIO { meio[e.g_coluna.min(5)].1 } else { "Volume" };
    p.diz_ate((Normal, 23.0), r[0] + 8.0, r[1] + 17.0, nome, 230.0, G_TINTA);
    let quanto = if !ui.audio.available { "sem som".into() } else if ui.audio.muted { "mudo".to_string() } else { format!("{}%", ui.audio.percent.min(100)) };
    p.na_direita((Normal, 21.0), r[0] + r[2] - 8.0, r[1] + 17.0, &quanto, G_TINTA);
    let cheio = if ui.audio.muted { 0.0 } else { ui.audio.percent.min(100) as f32 / 100.0 };
    p.ret(r[0] + 8.0, r[1] + 36.0, r[2] - 16.0, 4.0, 2.0, argb(0x5083762a));
    p.ret(r[0] + 8.0, r[1] + 36.0, (r[2] - 16.0) * cheio, 4.0, 2.0, argb(0xff6a8f1e));
    p.alvo_foco(r[0], r[1], r[2], r[3], foco, focar, G_VOLUME * 8);

    /* o Início */
    let foco = e.g_linha == G_INICIO;
    p.borda(x, 484.0, w, 77.0, 2.0, if foco { argb(0xffffffff) } else { argb(0xffeef2dd) }, if foco { argb(0xffbbed6c) } else { argb(0x908f842f) }, if foco { 3.0 } else { 1.0 });
    if imagens(ui).is_some_and(|m| m.ico(Ico::Xbox).is_some()) { desenho(p, Ico::Xbox, x + 62.0, 522.5, 160.0, 64.0, 1.0); } else { p.glifo(icon::HOME, x + 50.0, 522.5, 36.0, argb(0xff6fae2c)); }
    p.diz((Normal, 26.0), x + 128.0, 522.5, "Início do Xbox", argb(0xff3e4a2a));
    p.alvo_foco(x, 484.0, w, 77.0, foco, focar, G_INICIO * 8);
}

fn pagina_do_guia(p: &mut Pano, k: usize) {
    let ui = p.ui();
    let titulo = if k == 2 { "Ajustes pessoais" } else { "Jogos e aplicativos" };
    p.diz((Normal, 24.0), 102.0, 77.0, titulo, G_CLARO);
    let v = itens_do_guia(ui, k);
    let sel = ui.blades.g_item[k.min(2)].min(v.len() - 1);
    for (n, &item) in v.iter().enumerate() {
        let y = 111.0 + 42.0 * n as f32;
        linha_do_guia(p, [102.0, y, 366.0, 42.0], n == sel);
        let (_, nome, _) = x360::rotulo(ui, item);
        p.diz_ate((Normal, 23.0), 110.0, y + 21.0, &nome, 350.0, alpha(G_TINTA, if x360::pode(ui, item) { 1.0 } else { 0.4 }));
        p.alvo_foco(102.0, y, 366.0, 42.0, n == sel, |ui, i| { let k = ui.blades.g_pagina.min(2); ui.blades.g_item[k] = i; }, n);
    }
    p.ret(482.0, 111.0, 342.0, 446.0, 3.0, argb(0x186e620f));
    let (g, nome, valor) = x360::rotulo(ui, v[sel]);
    p.glifo(g, 653.0, 200.0, 84.0, argb(0xb02c2c20));
    let y = p.paragrafo((Normal, 24.0), 494.0, 280.0, &nome, 318.0, 31.0, 3, G_TINTA);
    let y = p.paragrafo((Normal, 20.0), 494.0, y + 10.0, explica(v[sel]), 318.0, 27.0, 4, G_TINTA);
    if !valor.is_empty() { p.diz_ate((Meia, 21.0), 494.0, y + 26.0, &valor, 318.0, G_TINTA); }
}

/* ------------------------------------------------------------------ */
/* A página do jogo                                                   */
/* ------------------------------------------------------------------ */

/// A lógica é a da Metro, com os botões numa coluna só.
#[allow(clippy::too_many_arguments)]
pub fn passo_da_ficha(ui: &mut UiState, cima: u32, baixo: u32, esquerda: u32, direita: u32, abas: i32, aceitar: bool) -> bool {
    x360::passo_da_ficha_em(ui, 1, cima, baixo, esquerda, direita, abas, aceitar)
}
pub fn abriu_a_ficha(ui: &mut UiState, abriu: bool) { x360::abriu_a_ficha(ui, abriu); }

/// O original abre o jogo direto da lista; a página dele, aqui, é mais um menu das lâminas.
#[allow(clippy::too_many_arguments)]
pub fn ficha(list: &mut QuadList, theme: &Theme, atlas: &Atlas, fonts: &Fonts, lib: &Library, jogo: usize, ui: &UiState, w: f32, h: f32) {
    let pagina = list.mark();
    let aba = ui.motion.detail_tab.get(ui.detail_tab as f32).clamp(0.0, 1.0);
    list.cores_exatas(|list| {
        let p = &mut Pano::novo(list, atlas, fonts, ui, w, h);
        fundo_do_menu(p, JOGOS);
        if x360::ampliada(p) { return; }
        let de = p.marca();
        corpo_da_ficha(p, lib, jogo, aba < 0.5);
        let op = sai(ui.x360.ficha_t / ENTRA) * (1.0 - aba);
        if op < 1.0 { p.apagar(de, 0.0, 0.0, op); }
    });
    x360::conquistas_da_ficha(list, theme, atlas, fonts, lib, jogo, ui, w, h, aba, pagina);
}

fn corpo_da_ficha(p: &mut Pano, lib: &Library, jogo: usize, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    topo_do_menu(p, lib.title(jogo));
    let partes = x360::partes(ui);
    let nomes: Vec<String> = partes.iter().map(|&q| {
        let n = x360::nome_da_parte(q);
        n.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &n[c.len_utf8()..])
    }).collect();
    let nomes: Vec<&str> = nomes.iter().map(String::as_str).collect();
    let agora = partes.iter().position(|&q| q == e.parte).unwrap_or(0);
    fileira(p, &nomes, agora, vivo, x360::trocar_parte);

    let de = p.marca();
    match e.parte {
        Parte::Geral | Parte::Extras => {
            linhas_da_ficha(p, lib, jogo, vivo);
            painel_do_jogo(p, lib, jogo);
        }
        Parte::Detalhes => detalhes(p, lib, jogo),
        Parte::Galeria => galeria(p),
    }
    p.apagar(de, 0.0, 0.0, sai(e.parte_t.0 / 0.18));
    let a = match e.parte { Parte::Detalhes => "", Parte::Galeria => "Tela inteira", _ => "Selecionar" };
    if vivo { pe_do_menu(p, vivo, a, &[(Button::LeftShoulder, ""), (Button::RightShoulder, "Abas")]); }
}

fn linhas_da_ficha(p: &mut Pano, lib: &Library, jogo: usize, vivo: bool) {
    let ui = p.ui();
    let e = &ui.x360;
    let (x, y, w, h) = (160.0, 156.0, 488.0, 56.0);
    if e.parte == Parte::Extras {
        let v = x360::extras(ui, Some((lib, jogo)));
        let sel = e.extra.min(v.len() - 1);
        for (n, (nome, valor, faz)) in v.iter().enumerate() {
            let ly = y + h * n as f32;
            let g = match faz { None => icon::STAR, Some(Parte::Galeria) => icon::VIDEO, _ => icon::CLOCK };
            linha_do_menu(p, [x, ly, w, h], n == sel, nome, valor, 22.0, 66.0, NADA);
            p.glifo(g, x + 34.0, ly + h * 0.5, 26.0, if n == sel { argb(0xff6d8f5c) } else { argb(0xe8ffffff) });
            if vivo { p.alvo_foco(x, ly, w, h, n == sel, |ui, i| ui.x360.extra = i, n); }
        }
        return;
    }
    let a = layout::acoes_ficha(lib, jogo, ui);
    let ops = x360::opcoes(ui);
    let sel = e.botao.min(ops.len() - 1);
    for (n, &o) in ops.iter().enumerate() {
        let ly = y + h * n as f32;
        let foco = n == sel;
        let nome = x360::nome_da_opcao(ui, lib, jogo, o, a.rotulo);
        let g = match (o, nome.as_str()) {
            (Opcao::Acao(0), _) => a.glifo,
            (Opcao::Conquistas, _) => icon::STAR,
            (_, "Favoritar") => icon::HEART,
            (_, "Desfavoritar") => icon::HEART_FILL,
            (_, "Atualizar") => icon::REFRESH,
            (_, "Entrar na Loja") => icon::ACCOUNT,
            (_, "Baixar sem a conta") => icon::DOWNLOAD,
            (_, "Ajustes do jogo") => icon::SETTINGS,
            _ => icon::CLOSE,
        };
        linha_do_menu(p, [x, ly, w, h], foco, &nome, "", 24.0, 66.0, NADA);
        p.glifo(g, x + 34.0, ly + h * 0.5, 26.0, if foco { argb(0xff6d8f5c) } else { argb(0xe8ffffff) });
        if let (Opcao::Acao(0), Some(f)) = (o, a.fracao) {
            p.ret(x, ly + h - 5.0, w, 4.0, 0.0, argb(0x40000000));
            p.ret(x, ly + h - 5.0, w * f.clamp(0.0, 1.0), 4.0, 0.0, argb(0xff2a7a22));
        }
        if vivo { p.alvo_foco(x, ly, w, h, foco, |ui, i| { ui.apagar_armado = false; ui.x360.botao = i; }, n); }
    }
    let mut ly = y + h * ops.len() as f32 + 12.0;
    let instalado = lib.source[jogo] != crate::library::Source::Catalogue;
    if let Some(pr) = crate::precos::valendo(&ui.precos, lib.appid[jogo]).filter(|q| !instalado && !q.agora.is_empty()) {
        p.diz((Meia, 21.0), x + 10.0, ly + 12.0, &format!("{}  {}", pr.agora, pr.desconto), TINTA);
        ly += 28.0;
    }
    if !a.legenda.is_empty() { p.paragrafo((Normal, 17.0), x + 10.0, ly, &a.legenda, w - 20.0, 22.0, 3, TINTA); }
}

/// A arte e o que mais se sabe do jogo, à direita.
fn painel_do_jogo(p: &mut Pano, lib: &Library, jogo: usize) {
    let ui = p.ui();
    let (x, y, w, h) = (668.0, 156.0, 450.0, 436.0);
    p.borda(x, y, w, h, 8.0, argb(0x30ffffff), argb(0x66265a28), 2.0);
    let r = [x + 18.0, y + 18.0, 414.0, 232.9];
    let v = ui.motion.arte_cheia.get(if ui.arte_de != 0 && ui.arte_de == ui.home_appid { 1.0 } else { 0.0 });
    if v < 0.999 { p.arte(lib, jogo as u32, r[0], r[1], r[2], r[3], 1.0); }
    if v > 0.001 {
        let q = [p.x(r[0]), p.y(r[1]), p.l(r[2]), p.l(r[3])];
        p.t.list.arte_cheia(q[0], q[1], q[2], q[3], v);
    }
    p.borda(r[0], r[1], r[2], r[3], 0.0, NADA, argb(0x66265a28), 1.5);
    let mut ly = y + 18.0 + 232.9 + 20.0;
    let info = ui.detail_info.as_ref();
    if let Some(i) = info.filter(|i| i.reviews_total > 0) {
        let cheias = (i.reviews_pct as f32 / 20.0).round() as usize;
        for k in 0..5 { p.glifo(icon::STAR, x + 27.0 + 22.0 * k as f32, ly, 19.0, if k < cheias { argb(0xffd2bd29) } else { argb(0x40000000) }); }
        p.diz_ate((Normal, 17.0), x + 140.0, ly, &format!("{} avaliações", x360::milhar(i.reviews_total)), 200.0, TINTA);
        if i.metacritic > 0 { p.na_direita((Meia, 20.0), x + w - 18.0, ly, &format!("{} crítica", i.metacritic), TINTA); }
        ly += 29.0;
    }
    let mut linhas: Vec<(&str, String)> = vec![("Tempo de jogo", x360::tempo(lib.minutes[jogo]))];
    if let Some(i) = info {
        linhas.push(("Lançamento", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }));
        linhas.push(("Gêneros", i.genres.clone()));
        linhas.push(("Desenvolvedora", i.developers.clone()));
    }
    linhas.push(("Plataforma", if lib.plataforma[jogo].is_empty() { "PC (Windows)".into() } else { lib.plataforma[jogo].to_string() }));
    for (rotulo, valor) in linhas.into_iter().filter(|l| !l.1.is_empty()).take(5) {
        let lw = p.diz((Normal, 18.0), x + 18.0, ly, rotulo, argb(0xb0171717));
        let valor = p.corta((Normal, 18.0), &valor, w - 52.0 - lw);
        p.na_direita((Normal, 18.0), x + w - 18.0, ly, &valor, TINTA);
        ly += 26.0;
    }
}

fn detalhes(p: &mut Pano, lib: &Library, jogo: usize) {
    let ui = p.ui();
    let vazia = crate::sources::GameInfo::default();
    let i = ui.detail_info.as_ref().unwrap_or(&vazia);
    let (y, h) = (156.0, 436.0);
    p.borda(160.0, y, 488.0, h, 8.0, argb(0x72d7f0c7), argb(0x77315c2e), 2.0);
    let plataforma = if lib.plataforma[jogo].is_empty() { "PC (Windows)".to_string() } else { lib.plataforma[jogo].to_string() };
    let controle = ["", "Suporte parcial", "Suporte completo"][i.controller.min(2) as usize].to_string();
    let mut ly = y + 14.0;
    for (rotulo, valor) in [
        ("Desenvolvedora", i.developers.clone()), ("Distribuidora", i.publishers.clone()), ("Gêneros", i.genres.clone()),
        ("Lançamento", if i.release.is_empty() { i.year.clone() } else { i.release.clone() }), ("Plataforma", plataforma), ("Controle", controle),
        ("Conquistas", if i.achievements_total > 0 { i.achievements_total.to_string() } else { String::new() }),
    ] {
        if valor.is_empty() || ly > y + h - 56.0 { continue; }
        p.diz((Normal, 17.0), 178.0, ly + 11.0, rotulo, argb(0xaa171717));
        p.diz_ate((Normal, 21.0), 178.0, ly + 35.0, &valor, 452.0, TINTA);
        ly += 59.0;
    }

    let (x, w) = (668.0, 450.0);
    p.borda(x, y, w, h, 8.0, argb(0x30ffffff), argb(0x66265a28), 2.0);
    p.diz((Normal, 25.0), x + 18.0, y + 30.0, "Descrição", TINTA);
    let l = (Normal, 18.0);
    let linhas = p.quebra(l, if i.description.is_empty() { "Sem descrição." } else { &i.description }, w - 48.0, 200);
    let cabem = 14usize;
    let fim = linhas.len().saturating_sub(cabem);
    ui.x360.descricao_fim.set(fim);
    let de = ui.x360.descricao.min(fim);
    for (n, li) in linhas.iter().skip(de).take(cabem).enumerate() { p.diz(l, x + 18.0, y + 66.0 + 26.0 * n as f32, li, TINTA); }
    if fim > 0 {
        let alto = 26.0 * cabem as f32;
        let parte = cabem as f32 / linhas.len() as f32;
        p.ret(x + w - 14.0, y + 54.0, 3.0, alto, 1.5, argb(0x30000000));
        p.ret(x + w - 14.0, y + 54.0 + alto * (1.0 - parte) * de as f32 / fim as f32, 3.0, alto * parte, 1.5, argb(0xb0ffffff));
    }
}

fn galeria(p: &mut Pano) {
    let ui = p.ui();
    let (x, y, w, h) = (262.0, 156.0, 757.0, 426.0);
    p.borda(x - 8.0, y - 4.0, w + 16.0, h + 12.0, 8.0, argb(0x72d7f0c7), argb(0x77315c2e), 2.0);
    if ui.media_ready {
        let r = [p.x(x), p.y(y + 2.0), p.l(w), p.l(h)];
        p.t.list.media(r[0], r[1], r[2], r[3], ui.motion.media_in.ease(0.0, crate::motion::MEDIA_IN), 0.5, 0.0);
    } else {
        p.no_meio((Normal, 25.0), x + w * 0.5, y + h * 0.5, if ui.media_status == 3 { "Esta imagem não abriu." } else { "Carregando…" }, TINTA);
    }
    for (dx, g) in [(-34.0, '\u{e76b}'), (w + 34.0, icon::CHEVRON)] { p.glifo(g, x + dx, y + h * 0.5, 24.0, argb(0xddffffff)); }
    let tipo = if ui.media_has_trailer && ui.media_index == 0 { "Trailer" } else { "Imagem" };
    p.na_direita((Normal, 20.0), 1110.0, 128.0, &format!("{tipo} {} de {}", ui.media_index + 1, ui.media_count), TINTA);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temas::Tema;

    fn i() -> Input { Input::default() }

    fn ui() -> UiState {
        let mut ui = UiState { tema: Tema::Blades, ..Default::default() };
        ui.x360_listas = vec![(x360::TODOS, (0..40).collect()), (x360::FAVORITOS, Vec::new()), (x360::RECENTES, vec![7, 3, 9])];
        ui.audio.available = true;
        ui.screen = Screen::Console;
        ui.console.open(Page::Home);
        chegar(&mut ui);
        ui
    }

    fn correr(ui: &mut UiState, s: f32) { for _ in 0..(s * 60.0) as usize { animar(ui, 1.0 / 60.0); } }

    #[test]
    fn as_laminas_trocam_uma_a_uma_e_param_nas_pontas() {
        let mut u = ui();
        assert_eq!(u.blades.lamina, JOGOS);
        for (vai, quer) in [(1, MIDIA), (1, SISTEMA), (1, SISTEMA), (-1, MIDIA), (-1, JOGOS), (-1, LIVE), (-1, LOJA), (-1, LOJA)] {
            u.blades.sel = 1;
            let e = if vai > 0 { Input { tab_next: true, ..i() } } else { Input { left: 1, ..i() } };
            let antes = u.blades.lamina;
            assert_eq!(passo(&mut u, e, false, false), Action::None);
            assert_eq!(u.blades.lamina, quer);
            if quer != antes { assert_eq!(u.blades.sel, 0, "a troca volta à primeira linha"); }
        }
        // O B volta para casa.
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert_eq!(u.blades.lamina, JOGOS);
    }

    #[test]
    fn a_troca_pedida_no_meio_de_outra_espera_a_vez() {
        let mut u = ui();
        // Sem a folha, a entrada espera 3 s por ela.
        correr(&mut u, 5.0);
        passo(&mut u, Input { tab_next: true, ..i() }, false, false);
        animar(&mut u, 1.0 / 60.0);
        assert_eq!((u.blades.nav.0, u.blades.nav.1), (JOGOS, MIDIA));
        passo(&mut u, Input { tab_next: true, ..i() }, false, false);
        animar(&mut u, 1.0 / 60.0);
        assert_eq!((u.blades.nav.0, u.blades.nav.1), (JOGOS, MIDIA), "a primeira chega antes");
        correr(&mut u, 0.3);
        assert_eq!((u.blades.nav.0, u.blades.nav.1), (MIDIA, SISTEMA));
        correr(&mut u, 0.5);
        assert!(!animar(&mut u, 1.0 / 60.0), "e tudo para");
    }

    #[test]
    fn a_bandeja_fica_depois_da_ultima_linha() {
        let mut u = ui();
        let n = menu(&u, JOGOS).len();
        for _ in 0..n { passo(&mut u, Input { down: 1, ..i() }, false, false); }
        assert!(u.blades.bandeja);
        passo(&mut u, Input { up: 1, ..i() }, false, false);
        assert!(!u.blades.bandeja && u.blades.sel == n - 1);
        // Na lâmina do sistema ela não existe.
        ir_para_lamina(&mut u, SISTEMA);
        passo(&mut u, Input { down: 50, ..i() }, false, false);
        assert!(!u.blades.bandeja && u.blades.sel == menu(&u, SISTEMA).len() - 1);
        // Com um jogo aberto, ela volta a ele.
        let mut u = ui();
        u.running_name = "Jogo".into();
        u.blades.bandeja = true;
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::Resume);
    }

    #[test]
    fn a_biblioteca_abre_por_lista_e_o_b_desfaz_o_caminho() {
        let mut u = ui();
        passo(&mut u, Input { accept: true, ..i() }, false, false);
        assert_eq!(u.blades.tela, Tela::Estante);
        passo(&mut u, Input { accept: true, ..i() }, false, false);
        assert_eq!((u.blades.tela, u.blades.itens.len()), (Tela::Jogos, 40));
        // O gatilho pula dez, e para no fim.
        passo(&mut u, Input { filter_next: true, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(10));
        for _ in 0..9 { passo(&mut u, Input { pagina_baixo: 1, ..i() }, false, false); }
        assert_eq!(jogo_em_foco(&u), Some(39));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::Abrir { jogo: 39, jogar: false });
        assert_eq!(passo(&mut u, Input { alternate: true, ..i() }, false, false), Action::Abrir { jogo: 39, jogar: true });
        // As listas trocam pelos botões de cima; a vazia não abre nada e não prende.
        passo(&mut u, Input { tab_next: true, ..i() }, false, false);
        assert_eq!((u.blades.lista, jogo_em_foco(&u)), (x360::FAVORITOS, None));
        assert_eq!(passo(&mut u, Input { accept: true, ..i() }, false, false), Action::None);
        for quer in [Tela::Estante, Tela::Raiz] {
            passo(&mut u, Input { back: true, ..i() }, false, false);
            assert_eq!(u.blades.tela, quer);
        }
        // Os recentes abrem direto da lâmina, e o B volta a ela.
        u.blades.sel = 2;
        passo(&mut u, Input { accept: true, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(7));
        passo(&mut u, Input { back: true, ..i() }, false, false);
        assert_eq!(u.blades.tela, Tela::Raiz);
    }

    #[test]
    fn o_foco_segue_o_jogo_quando_a_lista_e_refeita() {
        let mut u = ui();
        abrir_lista(&mut u, x360::RECENTES, false);
        passo(&mut u, Input { down: 1, ..i() }, false, false);
        assert_eq!(jogo_em_foco(&u), Some(3));
        u.x360_listas[2].1 = vec![3, 7, 9];
        chegar(&mut u);
        assert_eq!((jogo_em_foco(&u), u.blades.item), (Some(3), 0));
    }

    #[test]
    fn as_linhas_de_cada_lamina_cabem_no_espaco_delas() {
        let mut u = ui();
        for b in 0..N {
            u.blades.lamina = b;
            let v = menu(&u, b);
            let (y, h) = altura_da_linha(b, v.len() - 1);
            // Até a faixa do Xbox LIVE, até a bandeja, ou até o pé.
            let fim = match b { JOGOS => 410.0, LIVE => 406.0, MIDIA => 523.0, _ => 604.0 };
            assert!(y + h <= fim, "{}: {}", TITULOS[b], y + h);
            for l in &v { assert!(!l.nome.is_empty() && !l.texto.is_empty()); }
        }
    }

    #[test]
    fn o_guia_chega_a_todos_os_itens_e_volta() {
        let mut u = ui();
        u.console.open(Page::Quick);
        animar(&mut u, 1.0 / 60.0);
        assert_eq!((u.blades.g_pagina, u.blades.g_linha), (0, G_JOGO));
        for k in [1, 2] {
            passo_do_guia(&mut u, Input { accept: true, ..i() }, false);
            assert_eq!(u.blades.g_pagina, k);
            let n = itens_do_guia(&u, k).len();
            assert!(n <= 10, "cabem dez linhas");
            passo_do_guia(&mut u, Input { down: 40, ..i() }, false);
            assert_eq!(u.blades.g_item[k], n - 1);
            assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::None);
            assert_eq!(u.blades.g_pagina, 0);
            passo_do_guia(&mut u, Input { down: 1, ..i() }, false);
        }
        assert_eq!(u.blades.g_linha, G_MEIO);
        passo_do_guia(&mut u, Input { right: 2, ..i() }, false);
        assert_eq!(passo_do_guia(&mut u, Input { accept: true, ..i() }, false), Action::Volume(5));
        passo_do_guia(&mut u, Input { down: 1, ..i() }, false);
        assert_eq!(passo_do_guia(&mut u, Input { left: 1, ..i() }, false), Action::Volume(-5));
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, false), Action::Previous);
        assert_eq!(passo_do_guia(&mut u, Input { back: true, ..i() }, true), Action::Resume);
        // Com um jogo aberto e o overlay dele, a página ainda cabe.
        (u.running_name, u.overlay_jogo) = ("Jogo".into(), true);
        assert!(itens_do_guia(&u, 1).len() <= 10);
    }

    #[test]
    fn as_imagens_feitas_aqui_tem_o_alfa_multiplicado() {
        let mut v = vec![beira_do_guia(1080)];
        for k in 0..PROPRIAS { v.push(lamina_propria(k == 1, (k >= 2).then(|| CORES[k - 2]))); }
        for p in v {
            assert_eq!(p.px.len(), (p.w * p.h * 4) as usize);
            assert!(p.px.chunks_exact(4).all(|q| q[0] <= q[3] && q[1] <= q[3] && q[2] <= q[3]));
            assert!(p.px.chunks_exact(4).any(|q| q[3] == 255) && p.px.chunks_exact(4).any(|q| q[3] == 0));
        }
    }

    #[test]
    fn a_entrada_termina_com_as_laminas_no_lugar() {
        for foco in 0..N { for k in 0..N {
            assert_eq!(entrada_da(k, foco, ABRE), 0.0);
            assert_eq!(entrada_da(k, foco, 0.0) > 0.0, k > foco);
        } }
    }

    #[test]
    fn nenhum_gesto_prende_ou_quebra() {
        let mut u = ui();
        let mut n = 7u64;
        let mut sorte = |m: u64| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 33) % m };
        for v in 0..40_000 {
            if v % 911 == 0 { u.x360_listas = (0..sorte(4) as usize).map(|k| ([x360::TODOS, x360::FAVORITOS, x360::RECENTES, "Steam"][k], (0..sorte(30) as u32).collect())).collect(); }
            let mut e = i();
            match sorte(12) { 0 => e.up = 1 + sorte(3) as u32, 1 | 2 => e.down = 1 + sorte(3) as u32, 3 => e.left = 1, 4 => e.right = 1, 5 | 6 => e.accept = true, 7 => e.back = true, 8 => e.tab_next = true, 9 => e.tab_prev = true, 10 => e.filter_next = true, _ => e.alternate = true }
            if u.console.page == Page::Quick { passo_do_guia(&mut u, e, false); } else { passo(&mut u, e, false, false); }
            if sorte(40) == 0 || !matches!(u.console.page, Page::Home | Page::Quick) { u.console.open(if sorte(2) == 0 { Page::Home } else { Page::Quick }); u.console.busy = false; }
            animar(&mut u, 1.0 / 60.0);
            let _ = (pulso(&u), a_vista(&u), capas(&u).len(), destaque(&u), camadas(&u));
        }
    }
}
