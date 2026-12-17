//! A ARTE EM TELA CHEIA DO INÍCIO (LB e RB): a arte larga da Steam no tamanho grande
//! (3840×1240), recortada em 16:9 e entregue em 2560×1440.
//!
//! A arte que a Home já tem na placa (1536×496) entra primeiro, na hora; esta chega por cima
//! dela quando termina de baixar e decodificar. Só o último pedido vale: quem passa depressa
//! por cinco jogos não espera os quatro do meio. Parada, a thread adianta os vizinhos para o
//! disco, e a próxima troca não depende da rede.
//!
//! NO TEMA PS5ISH O FUNDO VEM DE ONDE O PLAYNITE O BUSCA para o tema, na mesma ordem do
//! `BackgroundSource.Image` (o padrão do plugin da Steam, `SteamShared/MetadataProvider.cs`):
//! o `page.bg.jpg` da página da loja, depois o `page_bg_generated.jpg` (os dois só abaixo de
//! 10 MB), e só então a arte larga. Cobre a tela centrado na largura e preso no alto, como o
//! `PART_ImageBackground` do tema (`HorizontalAlignment="Center" VerticalAlignment="Top"`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub const W: u32 = 2560;
pub const H: u32 = 1440;
/// De onde sai o recorte: as artes da Steam deixam a esquerda livre para o logotipo.
const FOCO_X: f32 = 0.66;
const LIMITE: usize = 24 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedido {
    pub appid: u32,
    /// A primeira captura da loja, para o jogo que não tem arte larga.
    pub captura: Option<String>,
    /// Os jogos ao lado, para adiantar.
    pub vizinhos: Vec<u32>,
    /// O fundo do PS5ish, como o Playnite o busca (ver o topo do arquivo).
    pub playnite: bool,
}

pub struct Servico {
    tx: mpsc::Sender<Pedido>,
    rx: mpsc::Receiver<(u32, Vec<u8>)>,
    atual: u32,
    playnite: bool,
    com_captura: bool,
    entregue: std::cell::Cell<bool>,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-arte".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx, atual: 0, playnite: false, com_captura: false, entregue: Default::default() }
    }

    pub fn pedir(&mut self, pedido: Pedido) {
        // A ficha pode chegar depois do pedido, e com ela a captura: vale pedir de novo.
        let chegou_captura = pedido.captura.is_some() && !self.com_captura && !self.entregue.get();
        if pedido.appid != 0 && (pedido.appid != self.atual || pedido.playnite != self.playnite || chegou_captura) {
            self.atual = pedido.appid;
            self.playnite = pedido.playnite;
            self.com_captura = pedido.captura.is_some();
            self.entregue.set(false);
            let _ = self.tx.send(pedido);
        }
    }

    /// Saiu da tela cheia: voltar ao mesmo jogo pede de novo.
    pub fn esquecer(&mut self) {
        self.atual = 0;
    }

    /// A imagem pronta do jogo pedido: (appid, BGRA de W×H).
    pub fn pronta(&self) -> Option<(u32, Vec<u8>)> {
        let pronta = self.rx.try_iter().filter(|(a, _)| *a == self.atual).last();
        if pronta.is_some() { self.entregue.set(true); }
        pronta
    }
}

/// Os endereços, na ordem em que valem, e o maior tamanho aceito de cada um.
fn enderecos(appid: u32, playnite: bool) -> Vec<(String, usize)> {
    if playnite {
        // Os mesmos do Playnite, letra por letra.
        let base = format!("https://steamcdn-a.akamaihd.net/steam/apps/{appid}");
        return vec![
            (format!("{base}/page.bg.jpg"), PAGINA_ATE),
            (format!("{base}/page_bg_generated.jpg"), PAGINA_ATE),
            (format!("{base}/library_hero.jpg"), LIMITE),
        ];
    }
    let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    vec![(format!("{base}/library_hero_2x.jpg"), LIMITE), (format!("{base}/library_hero.jpg"), LIMITE)]
}

/// O Playnite só fica com o fundo da página abaixo disto (`Content-Length < 10000000`).
const PAGINA_ATE: usize = 10_000_000 - 1;

fn rodar(pedidos: mpsc::Receiver<Pedido>, manda: mpsc::Sender<(u32, Vec<u8>)>) {
    crate::covers::init_com();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let mut proximo = None;
    while let Some(pedido) = proximo.take().or_else(|| pedidos.recv().ok()) {
        let pedido: Pedido = pedidos.try_iter().last().unwrap_or(pedido);
        let bytes = rt.block_on(arte(&cliente, &pasta, pedido.appid, pedido.captura.as_deref(), pedido.playnite));
        let (fx, fy) = if pedido.playnite { (0.5, 0.0) } else { (FOCO_X, 1.0 / 3.0) };
        if let Some(bgra) = bytes.and_then(|b| recortar(&b, fx, fy)) {
            if manda.send((pedido.appid, bgra)).is_err() {
                return;
            }
            crate::wake::notify();
        }
        for vizinho in &pedido.vizinhos {
            // Chegou outro pedido: ele vem antes.
            proximo = pedidos.try_iter().last();
            if proximo.is_some() {
                break;
            }
            let _ = rt.block_on(arte(&cliente, &pasta, *vizinho, None, pedido.playnite));
        }
    }
}

/// Os bytes da arte, do disco ou da rede. A que a loja não tem fica marcada com um arquivo
/// vazio, para não ser pedida a cada passada.
pub(crate) async fn arte(cliente: &reqwest::Client, pasta: &Path, appid: u32, captura: Option<&str>, playnite: bool) -> Option<Vec<u8>> {
    let arquivo = pasta.join(format!("{}-{appid}.jpg", if playnite { "fundo" } else { "arte" }));
    match std::fs::read(&arquivo) {
        Ok(b) if !b.is_empty() => return Some(b),
        Ok(_) => {}
        Err(_) => {
            let urls = enderecos(appid, playnite);
            let mut faltam = 0;
            for (url, ate) in &urls {
                match baixar(cliente, url, *ate).await {
                    Ok(b) => {
                        let parcial = arquivo.with_extension("parcial");
                        if std::fs::write(&parcial, &b).is_ok() {
                            let _ = std::fs::rename(&parcial, &arquivo);
                        }
                        return Some(b);
                    }
                    Err(true) => faltam += 1,
                    // A rede falhou: não quer dizer que a arte não existe.
                    Err(false) => return None,
                }
            }
            if faltam == urls.len() {
                let _ = std::fs::write(&arquivo, b"");
            }
        }
    }
    baixar(cliente, captura?, LIMITE).await.ok()
}

/// `Err(true)`: a loja respondeu que não existe (ou passa de `ate`, que conta igual: vale o
/// próximo endereço).
async fn baixar(cliente: &reqwest::Client, url: &str, ate: usize) -> Result<Vec<u8>, bool> {
    let r = cliente.get(url).send().await.map_err(|_| false)?;
    if !r.status().is_success() {
        return Err(matches!(r.status().as_u16(), 403 | 404));
    }
    if r.content_length().is_some_and(|n| n as usize > ate) {
        return Err(true);
    }
    let b = r.bytes().await.map_err(|_| false)?;
    if b.len() > ate {
        return Err(true);
    }
    (!b.is_empty()).then(|| b.to_vec()).ok_or(false)
}

/// O tamanho em que a imagem inteira cobre W×H sem deformar, e o canto do recorte: `fx` e
/// `fy` dizem que parte da sobra fica à esquerda e em cima.
fn cobrir(w: u32, h: u32, fx: f32, fy: f32) -> (u32, u32, u32, u32) {
    let k = (W as f64 / w as f64).max(H as f64 / h as f64);
    let (tw, th) = (((w as f64 * k).round() as u32).max(W), ((h as f64 * k).round() as u32).max(H));
    (tw, th, ((tw - W) as f32 * fx) as u32, ((th - H) as f32 * fy) as u32)
}

fn recortar(bytes: &[u8], fx: f32, fy: f32) -> Option<Vec<u8>> {
    let (w, h) = crate::covers::image_size(bytes).ok().filter(|(w, h)| *w > 0 && *h > 0)?;
    // Uma imagem comprida demais ampliaria para centenas de megabytes.
    if w / h > 6 || h / w > 3 {
        return None;
    }
    let (tw, th, x0, y0) = cobrir(w, h, fx, fy);
    let rgba = crate::covers::decode_to_rgba(bytes, tw, th).ok()?;
    let mut bgra = vec![255u8; (W * H * 4) as usize];
    for y in 0..H as usize {
        let de = ((y0 as usize + y) * tw as usize + x0 as usize) * 4;
        let linha = &rgba[de..de + W as usize * 4];
        for (d, s) in bgra[y * W as usize * 4..].chunks_exact_mut(4).zip(linha.chunks_exact(4)) {
            d[..3].copy_from_slice(&[s[2], s[1], s[0]]);
        }
    }
    Some(bgra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_recorte_cobre_a_tela_sem_deformar_nem_sair_da_imagem() {
        for (w, h) in [(3840, 1240), (1920, 620), (1920, 1080), (1280, 720), (2560, 1440), (600, 900), (1, 1), (3840, 2160)] {
            for (fx, fy) in [(FOCO_X, 1.0 / 3.0), (0.5, 0.0), (1.0, 1.0)] {
                let (tw, th, x, y) = cobrir(w, h, fx, fy);
                assert!(tw >= W && th >= H && x + W <= tw && y + H <= th, "{w}x{h}: {tw}x{th} em {x},{y}");
                let torto = (tw as f64 / th as f64) / (w as f64 / h as f64);
                assert!((torto - 1.0).abs() < 0.01, "{w}x{h} deformou {torto}");
            }
        }
        assert_eq!(cobrir(1920, 1080, FOCO_X, 1.0 / 3.0), (W, H, 0, 0));
        // O fundo da página (1438×810) cobre a tela inteira; mais alto que 16:9, fica preso no alto.
        assert_eq!(cobrir(1438, 810, 0.5, 0.0).2, 0);
        assert_eq!(cobrir(1920, 1200, 0.5, 0.0).3, 0);
    }

    #[test]
    fn no_tema_o_fundo_segue_a_ordem_do_playnite() {
        let u = enderecos(292030, true);
        assert_eq!(u[0].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/page.bg.jpg");
        assert_eq!(u[1].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/page_bg_generated.jpg");
        assert_eq!(u[2].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/library_hero.jpg");
        assert!(u[0].1 < 10_000_000 && u[1].1 < 10_000_000);
        assert!(enderecos(292030, false)[0].0.ends_with("library_hero_2x.jpg"));
    }
}
