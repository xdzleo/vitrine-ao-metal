//! A ARTE EM TELA CHEIA DO INÍCIO (LB e RB): a arte larga da Steam no tamanho grande
//! (3840×1240), recortada em 16:9 e entregue em 2560×1440.
//!
//! A arte que a Home já tem na placa (1536×496) entra primeiro, na hora; esta chega por cima
//! dela quando termina de baixar e decodificar. Só o último pedido vale: quem passa depressa
//! por cinco jogos não espera os quatro do meio. Parada, a thread adianta os vizinhos para o
//! disco, e a próxima troca não depende da rede.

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
}

pub struct Servico {
    tx: mpsc::Sender<Pedido>,
    rx: mpsc::Receiver<(u32, Vec<u8>)>,
    atual: u32,
    com_captura: bool,
    entregue: std::cell::Cell<bool>,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-arte".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx, atual: 0, com_captura: false, entregue: Default::default() }
    }

    pub fn pedir(&mut self, pedido: Pedido) {
        // A ficha pode chegar depois do pedido, e com ela a captura: vale pedir de novo.
        let chegou_captura = pedido.captura.is_some() && !self.com_captura && !self.entregue.get();
        if pedido.appid != 0 && (pedido.appid != self.atual || chegou_captura) {
            self.atual = pedido.appid;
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

fn enderecos(appid: u32) -> [String; 2] {
    let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    [format!("{base}/library_hero_2x.jpg"), format!("{base}/library_hero.jpg")]
}

fn rodar(pedidos: mpsc::Receiver<Pedido>, manda: mpsc::Sender<(u32, Vec<u8>)>) {
    crate::covers::init_com();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let mut proximo = None;
    while let Some(pedido) = proximo.take().or_else(|| pedidos.recv().ok()) {
        let pedido: Pedido = pedidos.try_iter().last().unwrap_or(pedido);
        let bytes = rt.block_on(arte(&cliente, &pasta, pedido.appid, pedido.captura.as_deref()));
        if let Some(bgra) = bytes.and_then(|b| recortar(&b)) {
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
            let _ = rt.block_on(arte(&cliente, &pasta, *vizinho, None));
        }
    }
}

/// Os bytes da arte, do disco ou da rede. A que a loja não tem fica marcada com um arquivo
/// vazio, para não ser pedida a cada passada.
async fn arte(cliente: &reqwest::Client, pasta: &Path, appid: u32, captura: Option<&str>) -> Option<Vec<u8>> {
    let arquivo = pasta.join(format!("arte-{appid}.jpg"));
    match std::fs::read(&arquivo) {
        Ok(b) if !b.is_empty() => return Some(b),
        Ok(_) => {}
        Err(_) => {
            let mut faltam = 0;
            for url in enderecos(appid) {
                match baixar(cliente, &url).await {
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
            if faltam == 2 {
                let _ = std::fs::write(&arquivo, b"");
            }
        }
    }
    baixar(cliente, captura?).await.ok()
}

/// `Err(true)`: a loja respondeu que não existe.
async fn baixar(cliente: &reqwest::Client, url: &str) -> Result<Vec<u8>, bool> {
    let r = cliente.get(url).send().await.map_err(|_| false)?;
    if !r.status().is_success() {
        return Err(matches!(r.status().as_u16(), 403 | 404));
    }
    let b = r.bytes().await.map_err(|_| false)?;
    (!b.is_empty() && b.len() <= LIMITE).then(|| b.to_vec()).ok_or(false)
}

/// O tamanho em que a imagem inteira cobre W×H sem deformar, e o canto do recorte.
fn cobrir(w: u32, h: u32) -> (u32, u32, u32, u32) {
    let k = (W as f64 / w as f64).max(H as f64 / h as f64);
    let (tw, th) = (((w as f64 * k).round() as u32).max(W), ((h as f64 * k).round() as u32).max(H));
    (tw, th, ((tw - W) as f32 * FOCO_X) as u32, (th - H) / 3)
}

fn recortar(bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = crate::covers::image_size(bytes).ok().filter(|(w, h)| *w > 0 && *h > 0)?;
    // Uma imagem comprida demais ampliaria para centenas de megabytes.
    if w / h > 6 || h / w > 3 {
        return None;
    }
    let (tw, th, x0, y0) = cobrir(w, h);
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
            let (tw, th, x, y) = cobrir(w, h);
            assert!(tw >= W && th >= H && x + W <= tw && y + H <= th, "{w}x{h}: {tw}x{th} em {x},{y}");
            let torto = (tw as f64 / th as f64) / (w as f64 / h as f64);
            assert!((torto - 1.0).abs() < 0.01, "{w}x{h} deformou {torto}");
        }
        assert_eq!(cobrir(1920, 1080), (W, H, 0, 0));
    }
}
