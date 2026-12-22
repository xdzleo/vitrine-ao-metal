//! AS ARTES LARGAS DA LOJA DO TEMA XBOX (`xbox_vitrine.rs`): a do destaque e dos blocos da casa
//! e as capturas da ficha, prontas no disco para a placa ler.
//!
//! Vão para o mesmo cache da arte larga da ficha (`heroes`, 1536×496 em BC7). A captura é 16:9
//! e entra ACHATADA nesse tamanho: a tela a desenha de novo em 16:9, e o vetor de artes da
//! placa continua um só.
//!
//! AS CAPTURAS TÊM LIMITE no disco: são 760 KB cada, e uma pessoa que abre cem fichas por
//! semana encheria gigabytes. Ficam as últimas `GUARDADAS`; as mais velhas saem.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

const GUARDADAS: usize = 240;
const LIMITE: usize = 24 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arte {
    /// A arte larga do jogo; `fundo` é o endereço dela quando não é da Steam.
    Jogo { appid: u32, fundo: String },
    Captura(String),
}

impl Arte {
    pub fn chave(&self) -> String {
        match self {
            Arte::Jogo { appid, .. } => crate::sources::hero_key(*appid),
            Arte::Captura(url) => format!("captura:{url}"),
        }
    }
}

pub struct Servico {
    tx: mpsc::Sender<Vec<Arte>>,
    rx: mpsc::Receiver<()>,
}

impl Servico {
    pub fn start(raiz: PathBuf) -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-artes-loja".into()).spawn(move || rodar(raiz, pedidos, manda));
        Servico { tx, rx }
    }

    /// O que está à vista, na ordem da pressa. O pedido novo toma o lugar do anterior.
    pub fn pedir(&self, artes: Vec<Arte>) { let _ = self.tx.send(artes); }

    /// Alguma arte ficou pronta desde a última pergunta?
    pub fn chegou(&self) -> bool { self.rx.try_iter().count() > 0 }
}

fn rodar(raiz: PathBuf, pedidos: mpsc::Receiver<Vec<Arte>>, manda: mpsc::Sender<()>) {
    crate::covers::init_com();
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let cache = crate::sources::hero_cache(&raiz);
    // Quem falhou nesta abertura não é tentado a cada passo do foco.
    let mut tentadas = std::collections::HashSet::new();
    let mut proxima = None;
    while let Some(lista) = proxima.take().or_else(|| pedidos.recv().ok()) {
        let lista = pedidos.try_iter().last().unwrap_or(lista);
        for arte in lista {
            let chave = arte.chave();
            if cache.has(&chave) || !tentadas.insert(chave.clone()) { continue; }
            let pronta = match &arte {
                Arte::Jogo { appid, fundo } => rt.block_on(crate::sources::ensure_hero(&raiz, *appid, fundo)),
                Arte::Captura(url) => match rt.block_on(baixar(&cliente, url)) {
                    Some(bytes) => crate::covers::prepare_sized(&bytes, crate::layout::HERO_W, crate::layout::HERO_H).is_ok_and(|b| cache.put(&chave, &b).is_ok()),
                    None => false,
                },
            };
            if pronta {
                if matches!(arte, Arte::Captura(_)) { podar(&raiz, &chave); }
                if manda.send(()).is_err() { return; }
                crate::wake::notify();
            }
            proxima = pedidos.try_iter().last();
            if proxima.is_some() { break; }
        }
    }
}

async fn baixar(cliente: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let r = cliente.get(url).send().await.ok().filter(|r| r.status().is_success())?;
    if r.content_length().is_some_and(|n| n as usize > LIMITE) { return None; }
    r.bytes().await.ok().filter(|b| b.len() <= LIMITE).map(|b| b.to_vec())
}

/// Anota a captura nova e apaga as que passaram do limite, da mais velha.
fn podar(raiz: &Path, chave: &str) {
    let lista = raiz.join("heroes").join("capturas.txt");
    let nome = crate::covers::Cache::file_name(chave);
    let mut nomes: Vec<String> = std::fs::read_to_string(&lista).unwrap_or_default().lines().filter(|l| !l.is_empty() && **l != *nome).map(String::from).collect();
    nomes.push(nome);
    let sobra = nomes.len().saturating_sub(GUARDADAS);
    if sobra > 0 {
        let saem: std::collections::HashSet<String> = nomes.drain(..sobra).collect();
        for arquivo in crate::sources::hero_cache(raiz).files() {
            if arquivo.file_stem().and_then(|s| s.to_str()).is_some_and(|s| saem.contains(s)) { let _ = std::fs::remove_file(arquivo); }
        }
    }
    let _ = std::fs::write(lista, nomes.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_capturas_velhas_saem_e_a_arte_dos_jogos_fica() {
        let raiz = std::env::temp_dir().join(format!("vitrine-artes-loja-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(raiz.join("heroes")).unwrap();
        let cache = crate::sources::hero_cache(&raiz);
        let blocos = vec![0u8; (crate::layout::HERO_W * crate::layout::HERO_H) as usize];
        let jogo = Arte::Jogo { appid: 10, fundo: String::new() }.chave();
        cache.put(&jogo, &blocos).unwrap();
        // Só as três primeiras existem de verdade: o resto é a anotação delas.
        let chaves: Vec<String> = (0..GUARDADAS + 2).map(|n| Arte::Captura(format!("https://x/{n}.jpg")).chave()).collect();
        for c in &chaves[..3] { cache.put(c, &blocos).unwrap(); }
        for c in &chaves { podar(&raiz, c); }
        assert!(cache.has(&jogo) && !cache.has(&chaves[0]) && !cache.has(&chaves[1]) && cache.has(&chaves[2]));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
