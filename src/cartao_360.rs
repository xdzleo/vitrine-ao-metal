//! O CARTÃO DE JOGO DO TEMA XBOX 360: a arte de fundo do jogo e a faixa escura do nome.
//!
//! No tema do Playnite o cartão do carrossel é o fundo do jogo (`BackgroundImage`, o mesmo
//! da página dele) em `UniformToFill`, com a faixa #DD000000 no pé, onde vai o nome. Aqui o
//! fundo vem de onde a página do jogo o busca (`arte_cheia::arte`, no modo do Playnite), e o
//! cartão sai pronto, com a faixa já assentada, no formato das capas (512×768, BC7, no mesmo
//! cache): o 16:9 no meio da altura, que é o que o `cover_fill_em` do cartão recorta.
//! Feito uma vez por jogo, numa thread de fundo, como a capa quadrada do PS5ish.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

pub use crate::capa_ps5::Jogo;

const W: usize = crate::covers::COVER_WIDTH as usize;
const H: usize = crate::covers::COVER_HEIGHT as usize;
/// O 16:9 do cartão (400×225) na largura da capa, e onde ele começa na altura.
const CH: usize = W * 9 / 16;
const TOPO: usize = (H - CH) / 2;
/// A faixa do nome: 29,29 dos 225 do cartão (a Segoe UI Semibold 13 e 6 em cima e embaixo).
const FAIXA_DE: usize = CH - (CH * 2929 + 11250) / 22500;
/// O #DD000000 da faixa sobre a arte.
const ESCURO: f32 = 1.0 - 221.0 / 255.0;
/// Muda quando a receita muda: os cartões velhos deixam de ser pedidos.
const VERSAO: &str = "x360-cartao-1";

pub fn chave(nome: &str) -> String {
    format!("{VERSAO}:{}", crate::steam::chave(nome))
}

pub struct Servico {
    tx: mpsc::Sender<Vec<Jogo>>,
    rx: mpsc::Receiver<()>,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-cartao-360".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx }
    }

    /// Os jogos à vista, na ordem em que aparecem.
    pub fn pedir(&self, jogos: Vec<Jogo>) {
        let _ = self.tx.send(jogos);
    }

    /// Algum cartão ficou pronto no disco desde a última pergunta?
    pub fn chegou(&self) -> bool {
        self.rx.try_iter().count() > 0
    }
}

fn rodar(pedidos: mpsc::Receiver<Vec<Jogo>>, manda: mpsc::Sender<()>) {
    crate::covers::init_com();
    let cache = crate::covers::Cache::open();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    // O tempo do cliente corre dentro do runtime: criado fora dele, o primeiro pedido trava.
    let Ok(cliente) = rt.block_on(async { reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() }) else { return };
    // Quem já foi tentado nesta abertura (pronto ou sem arte) não é tentado de novo.
    let mut vistos = std::collections::HashSet::new();
    let mut proxima = None;
    while let Some(lista) = proxima.take().or_else(|| pedidos.recv().ok()) {
        let lista = pedidos.try_iter().last().unwrap_or(lista);
        for jogo in lista {
            let key = chave(&jogo.nome);
            if jogo.appid == 0 || !vistos.insert(key.clone()) || cache.get_exists(&key) {
                continue;
            }
            // A falta da arte fica marcada no disco por `arte_cheia::arte`; a rede caída não, e
            // a próxima abertura tenta de novo.
            let arte = rt.block_on(crate::arte_cheia::arte(&cliente, &pasta, jogo.appid, None, true));
            if let Some(rgba) = arte.as_deref().and_then(compor) {
                if cache.put(&key, &crate::bc7::encode(&rgba, W, H)).is_ok() {
                    if manda.send(()).is_err() {
                        return;
                    }
                    crate::wake::notify();
                }
            }
            // Chegou outra lista: ela vem antes do resto desta.
            proxima = pedidos.try_iter().last();
            if proxima.is_some() {
                break;
            }
        }
    }
}

/// A arte cobrindo o 16:9 no meio da altura (`UniformToFill`, centrada), as bordas dela
/// esticadas nas sobras de cima e de baixo, que o cartão não mostra, e a faixa do nome. RGBA
/// de W×H.
pub fn compor(arte: &[u8]) -> Option<Vec<u8>> {
    let (aw, ah) = crate::covers::image_size(arte).ok().filter(|(w, h)| *w > 0 && *h > 0 && *w <= 8192 && *h <= 8192)?;
    let k = (W as f32 / aw as f32).max(CH as f32 / ah as f32);
    let (tw, th) = (((aw as f32 * k).round() as usize).max(W), ((ah as f32 * k).round() as usize).max(CH));
    let fundo = crate::covers::decode_to_rgba(arte, tw as u32, th as u32).ok()?;
    let (x0, y0) = ((tw - W) / 2, (th - CH) / 2);
    let mut out = vec![0u8; W * H * 4];
    for y in 0..H {
        let sy = y.saturating_sub(TOPO).min(CH - 1);
        let de = ((y0 + sy) * tw + x0) * 4;
        let linha = &mut out[y * W * 4..(y + 1) * W * 4];
        linha.copy_from_slice(&fundo[de..de + W * 4]);
        let escuro = if sy >= FAIXA_DE { ESCURO } else { 1.0 };
        for p in linha.chunks_exact_mut(4) {
            if escuro < 1.0 {
                for c in &mut p[..3] {
                    *c = (*c as f32 * escuro).round() as u8;
                }
            }
            p[3] = 255;
        }
    }
    Some(out)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_cartao_tem_a_arte_no_meio_e_a_faixa_no_pe() {
        crate::covers::init_com();
        assert_eq!((CH, TOPO, FAIXA_DE), (288, 240, 251));
        // Uma arte larga de duas cores: azul em cima, amarelo embaixo.
        let mut bmp = Vec::new();
        let (aw, ah) = (1280u32, 720u32);
        let linha = (aw * 3).div_ceil(4) * 4;
        bmp.extend(b"BM");
        bmp.extend((54 + linha * ah).to_le_bytes());
        bmp.extend([0u8; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(aw.to_le_bytes());
        bmp.extend(ah.to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(24u16.to_le_bytes());
        bmp.extend([0u8; 24]);
        // As linhas do BMP vêm de baixo para cima.
        for y in (0..ah).rev() {
            let cor = if y < ah / 2 { [200u8, 60, 20] } else { [20, 220, 240] };
            for _ in 0..aw { bmp.extend(cor); }
            bmp.extend(vec![0u8; (linha - aw * 3) as usize]);
        }
        let c = compor(&bmp).expect("compõe");
        assert_eq!(c.len(), W * H * 4);
        let px = |y: usize| &c[(y * W + W / 2) * 4..][..4];
        assert_eq!(px(TOPO + 10)[..3], [20, 60, 200], "o alto da arte");
        assert_eq!(px(0)[..3], px(TOPO)[..3], "a sobra de cima repete a primeira linha");
        let meio = px(TOPO + 200);
        assert_eq!(meio[..3], [240, 220, 20], "o pé da arte, antes da faixa");
        let faixa = px(TOPO + FAIXA_DE + 5);
        assert!(faixa[0].abs_diff((240.0 * ESCURO) as u8) <= 1 && faixa[3] == 255, "a faixa escura: {faixa:?}");
        assert!(c.chunks_exact(4).all(|p| p[3] == 255), "opaco");
        assert!(compor(b"lixo").is_none());
    }
}
