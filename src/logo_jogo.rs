//! O logotipo do jogo (o `logo.png` da Steam), para os temas que o mostram sobre a arte.
//!
//! Sai da loja uma vez e fica em `midia`. É entregue já com as margens transparentes
//! cortadas, encaixado no pé e à esquerda de uma textura de W×H, com o alfa multiplicado.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// O dobro do espaço que o logotipo ocupa em 1080p (550×220): nítido em 4K. A largura tem
/// que ser múltipla de 64 (ver `midia::MediaTexture`).
pub const W: u32 = 1152;
pub const H: u32 = 448;
const LIMITE: usize = 12 * 1024 * 1024;

pub struct Servico {
    tx: mpsc::Sender<u32>,
    rx: mpsc::Receiver<(u32, Option<Vec<u8>>)>,
    atual: u32,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-logo".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx, atual: 0 }
    }

    pub fn pedir(&mut self, appid: u32) {
        if appid != 0 && appid != self.atual {
            self.atual = appid;
            let _ = self.tx.send(appid);
        }
    }

    /// A resposta do último pedido: (appid, BGRA de W×H, ou `None` se a loja não tem).
    pub fn pronto(&self) -> Option<(u32, Option<Vec<u8>>)> {
        self.rx.try_iter().filter(|(a, _)| *a == self.atual).last()
    }
}

fn rodar(pedidos: mpsc::Receiver<u32>, manda: mpsc::Sender<(u32, Option<Vec<u8>>)>) {
    crate::covers::init_com();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(20)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    while let Ok(appid) = pedidos.recv() {
        // Quem passa depressa por cinco jogos só espera o último.
        let appid = pedidos.try_iter().last().unwrap_or(appid);
        let pronto = rt.block_on(logo(&cliente, &pasta, appid)).and_then(|b| encaixar(&b));
        if manda.send((appid, pronto)).is_err() {
            return;
        }
        crate::wake::notify();
    }
}

pub(crate) async fn logo(cliente: &reqwest::Client, pasta: &Path, appid: u32) -> Option<Vec<u8>> {
    let arquivo = pasta.join(format!("logo-{appid}.png"));
    match crate::arte_cheia::no_disco(&arquivo) {
        crate::arte_cheia::NoDisco::Arte(b) => return Some(b),
        // A loja já disse que este jogo não tem, e a resposta ainda vale. (A loja não diz onde
        // está o logotipo do jogo novo, o do caminho com hash: esse continua sem, e a marca só
        // evita perguntar a cada passada. O tema escreve o nome no lugar, como o Playnite.)
        crate::arte_cheia::NoDisco::Falta => return None,
        crate::arte_cheia::NoDisco::Perguntar => {}
    }
    for nome in ["logo_2x.png", "logo.png"] {
        let url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/{nome}");
        let r = cliente.get(&url).send().await.ok()?;
        if !r.status().is_success() {
            if matches!(r.status().as_u16(), 403 | 404) { continue; }
            return None;
        }
        let b = r.bytes().await.ok()?;
        if b.is_empty() || b.len() > LIMITE { continue; }
        let parcial = arquivo.with_extension("parcial");
        if std::fs::write(&parcial, &b).is_ok() { let _ = std::fs::rename(&parcial, &arquivo); }
        return Some(b.to_vec());
    }
    crate::covers::marcar_falta(&arquivo);
    None
}

/// O retângulo do desenho: onde há alfa de verdade.
pub(crate) fn miolo(rgba: &[u8], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if rgba[(y * w + x) * 4 + 3] > 12 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

fn encaixar(bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = crate::covers::image_size(bytes).ok().filter(|(w, h)| *w > 0 && *h > 0 && *w <= 8192 && *h <= 8192)?;
    let rgba = crate::covers::decode_to_rgba(bytes, w, h).ok()?;
    Some(assentar(&rgba, w as usize, h as usize)?)
}

/// Corta as margens e assenta no pé, à esquerda, sem deformar (média da área ao reduzir).
fn assentar(rgba: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let (mx, my, mw, mh) = miolo(rgba, w, h)?;
    let k = (W as f32 / mw as f32).min(H as f32 / mh as f32).min(2.0);
    let (tw, th) = (((mw as f32 * k) as usize).clamp(1, W as usize), ((mh as f32 * k) as usize).clamp(1, H as usize));
    let mut saida = vec![0u8; (W * H * 4) as usize];
    let topo = H as usize - th;
    for y in 0..th {
        for x in 0..tw {
            let (ax, zx) = (x as f32 / k, (x + 1) as f32 / k);
            let (ay, zy) = (y as f32 / k, (y + 1) as f32 / k);
            let mut soma = [0f32; 4];
            let mut n = 0f32;
            for py in ay as usize..=(zy.ceil() as usize).saturating_sub(1).min(mh - 1) {
                for px in ax as usize..=(zx.ceil() as usize).saturating_sub(1).min(mw - 1) {
                    let p = ((my + py) * w + mx + px) * 4;
                    let a = rgba[p + 3] as f32 / 255.0;
                    for c in 0..3 { soma[c] += rgba[p + c] as f32 * a; }
                    soma[3] += rgba[p + 3] as f32;
                    n += 1.0;
                }
            }
            if n > 0.0 {
                let d = ((topo + y) * W as usize + x) * 4;
                saida[d] = (soma[2] / n) as u8;
                saida[d + 1] = (soma[1] / n) as u8;
                saida[d + 2] = (soma[0] / n) as u8;
                saida[d + 3] = (soma[3] / n) as u8;
            }
        }
    }
    Some(saida)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_logotipo_perde_as_margens_e_assenta_no_pe_a_esquerda() {
        // Um bloco de 40×10 no meio de 100×60 transparente.
        let (w, h) = (100usize, 60usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 20..30 { for x in 30..70 { rgba[(y * w + x) * 4..][..4].copy_from_slice(&[200, 100, 50, 255]); } }
        let b = assentar(&rgba, w, h).unwrap();
        let em = |x: usize, y: usize| b[(y * W as usize + x) * 4 + 3];
        // Amplia no máximo duas vezes: 80×20.
        assert_eq!(em(0, H as usize - 1), 255);
        assert_eq!(em(79, H as usize - 20), 255);
        assert_eq!(em(82, H as usize - 1), 0);
        assert_eq!(em(0, H as usize - 24), 0);
        assert_eq!(&b[((H as usize - 1) * W as usize) * 4..][..3], &[50, 100, 200]);
        assert!(assentar(&vec![0; w * h * 4], w, h).is_none(), "todo transparente não é um logotipo");
    }
}
