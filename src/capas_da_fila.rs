//! A capa de cada linha de Downloads.
//!
//! A linha mostrava a capa do cartão do jogo na biblioteca, e ela sumia de três jeitos: a vaga
//! dela na placa ia para outro jogo (só o que está à vista na grade segura a sua); o download
//! terminava e o cartão mudava de alvo, soltando a linha; e, ao reabrir, o catálogo ainda não
//! tinha carregado. Aqui cada linha guarda a capa pelo id dela, também no disco, e a pede à
//! placa por conta própria.
use crate::{covers, layout::DownloadRow, library::{Library, Source}};
use std::{collections::{HashMap, HashSet}, path::PathBuf};

/// Quantas linhas em volta da escolhida têm a capa na placa.
const PERTO: usize = 32;
/// Acima disto, as de downloads que já saíram da fila são esquecidas.
const GUARDADAS: usize = 300;

#[derive(Default)]
pub struct Capas {
    chaves: HashMap<u64, String>,
    arquivo: PathBuf,
    /// Nas capturas e nos testes só se lê.
    grava: bool,
    /// O retrato da fila e da biblioteca na última vez em que as capas foram procuradas.
    visto: u64,
    /// As já pedidas à placa neste ciclo (vazio: pedir de novo).
    na_tela: Vec<(u64, String)>,
    baixando: HashSet<String>,
}

impl Capas {
    pub fn novo(arquivo: PathBuf, grava: bool) -> Self {
        let chaves = std::fs::read(&arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { chaves, arquivo, grava, ..Default::default() }
    }

    /// O ciclo da placa virou, ou chegou capa no disco: pede tudo de novo.
    pub fn de_novo(&mut self) { self.na_tela.clear(); }

    /// Uma capa sabida por fora: vale enquanto nenhum cartão diz outra.
    pub fn semear(&mut self, id: u64, capa: &str) {
        if !capa.is_empty() { self.chaves.entry(id).or_insert_with(|| capa.to_owned()); }
    }

    /// A biblioteca pode ter ganhado capas: procura de novo.
    pub fn procurar(&mut self) { self.visto = 0; }

    /// Aprende as capas das linhas e devolve as que é preciso pedir à placa (vazio: nada mudou).
    pub fn passo(&mut self, linhas: &[DownloadRow], sel: usize, lib: &Library) -> Vec<(u64, String)> {
        if linhas.is_empty() { self.na_tela.clear(); return Vec::new(); }
        let agora = linhas.iter().fold(lib.len() as u64 | 1 << 40, |h, l| l.alvo.bytes().fold(h.rotate_left(7) ^ l.id, |h, b| h.wrapping_mul(0x100_0000_01b3) ^ b as u64)).max(1);
        if agora != self.visto {
            self.visto = agora;
            if self.aprender(linhas, lib) { self.guardar(linhas); }
        }
        let perto = || linhas.iter().skip(sel.saturating_sub(PERTO / 3)).take(PERTO).filter_map(|l| self.chaves.get(&l.id).map(|c| (l.id, c)));
        if perto().eq(self.na_tela.iter().map(|(id, c)| (*id, c))) { return Vec::new(); }
        self.na_tela = perto().map(|(id, c)| (id, c.clone())).collect();
        self.na_tela.clone()
    }

    /// As que ainda não estão no disco nem foram pedidas à rede.
    pub fn faltam(&mut self, pedidas: &[(u64, String)], cache: &covers::Cache) -> Vec<String> {
        let novas: Vec<String> = pedidas.iter().map(|p| &p.1).filter(|c| !self.baixando.contains(*c) && !cache.get_exists(c)).cloned().collect();
        self.baixando.extend(novas.iter().cloned());
        novas
    }

    pub fn na_tela(&self) -> &[(u64, String)] { &self.na_tela }

    fn aprender(&mut self, linhas: &[DownloadRow], lib: &Library) -> bool {
        let mut mudou = false;
        let mut achou = |id: u64, i: usize| {
            let chave = lib.cover_key(i);
            if self.chaves.get(&id).is_none_or(|c| c != chave) { self.chaves.insert(id, chave.to_owned()); mudou = true; }
        };
        let mut pelo_alvo: HashMap<&str, Vec<u64>> = HashMap::new();
        for l in linhas.iter().filter(|l| !l.alvo.is_empty()) { pelo_alvo.entry(&l.alvo).or_default().push(l.id); }
        let mut com_capa: HashSet<u64> = HashSet::new();
        if !pelo_alvo.is_empty() {
            // O tamanho antes: são dezenas de milhares de magnéticos, e embaralhar cada um custa.
            let tamanhos: Vec<usize> = pelo_alvo.keys().map(|a| a.len()).collect();
            for i in (0..lib.len()).filter(|&i| tamanhos.contains(&lib.target(i).len()) && !lib.cover_key(i).is_empty()) {
                for &id in pelo_alvo.get(lib.target(i)).into_iter().flatten() {
                    if com_capa.insert(id) { achou(id, i); }
                }
            }
        }
        // Sem cartão (o download terminou e o alvo mudou): o jogo instalado de mesmo nome. Só
        // para quem não tem capa nenhuma: a que já se sabia é a da versão baixada.
        for l in linhas.iter().filter(|l| !l.titulo.is_empty() && !com_capa.contains(&l.id)) {
            if self.chaves.contains_key(&l.id) { continue; }
            let i = (0..lib.len()).find(|&i| lib.source[i] != Source::Catalogue && !lib.cover_key(i).is_empty() && lib.title(i).eq_ignore_ascii_case(&l.titulo));
            if let Some(i) = i { self.chaves.insert(l.id, lib.cover_key(i).to_owned()); mudou = true; }
        }
        mudou
    }

    fn guardar(&mut self, linhas: &[DownloadRow]) {
        if !self.grava { return; }
        if self.chaves.len() > GUARDADAS {
            let fila: HashSet<u64> = linhas.iter().map(|l| l.id).collect();
            self.chaves.retain(|id, _| fila.contains(id));
        }
        let (arquivo, Ok(dados)) = (self.arquivo.clone(), serde_json::to_vec(&self.chaves)) else { return };
        // Uma gravação por vez, e fora da thread que desenha.
        static GRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _ = std::thread::Builder::new().name("matrix-capas-fila".into()).spawn(move || {
            let _uma = GRAVA.lock().unwrap_or_else(|e| e.into_inner());
            let _ = crate::update_store::atomic(&arquivo, &dados);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha(id: u64, titulo: &str, alvo: &str) -> DownloadRow { DownloadRow { id, titulo: titulo.into(), alvo: alvo.into(), ..Default::default() } }
    fn com(titulo: &str, fonte: Source, alvo: &str, capa: &str) -> Library {
        let mut lib = Library::default();
        let i = lib.push(titulo, fonte, 0, 0);
        lib.set_target(i, alvo);
        lib.set_cover_key(i, capa);
        lib
    }

    /// Os três jeitos em que a capa sumia.
    #[test]
    fn a_capa_fica_com_a_linha() {
        let arquivo = std::env::temp_dir().join(format!("matrix-capas-fila-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&arquivo);
        let mut capas = Capas::novo(arquivo.clone(), true);
        let lib = com("Jogo", Source::Catalogue, "magnet:a", "https://capa/1");
        let baixando = [linha(7, "Jogo", "magnet:a")];
        let certa = [(7, "https://capa/1".to_string())];
        assert_eq!(capas.passo(&baixando, 0, &lib), certa);
        // Nada mudou: nada a pedir. Virou o ciclo da placa: pede de novo, e a vaga continua dela.
        assert!(capas.passo(&baixando, 0, &lib).is_empty());
        capas.de_novo();
        assert_eq!(capas.passo(&baixando, 0, &lib), certa);
        // Terminou: o cartão agora aponta para o jogo no disco, e a linha não o acha mais.
        let pronto = com("Jogo", Source::Local, r"C:\Jogos\jogo.exe", "https://capa/outra");
        capas.passo(&[linha(7, "Jogo", "")], 0, &pronto);
        assert_eq!(capas.na_tela(), certa);
        // Reaberto, com o catálogo ainda por carregar.
        for _ in 0..200 { if arquivo.is_file() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
        let mut depois = Capas::novo(arquivo.clone(), true);
        assert_eq!(depois.passo(&[linha(7, "Jogo", "")], 0, &Library::default()), certa);
        let _ = std::fs::remove_file(&arquivo);
    }

    #[test]
    fn a_capa_que_chega_depois_entra() {
        let mut capas = Capas::novo(PathBuf::new(), false);
        let mut lib = com("Jogo", Source::Catalogue, "magnet:a", "");
        let l = [linha(7, "Jogo", "magnet:a"), linha(8, "Outro", "")];
        assert!(capas.passo(&l, 0, &lib).is_empty());
        lib.set_cover_key(0, "https://capa/1");
        capas.procurar();
        assert_eq!(capas.passo(&l, 0, &lib), [(7, "https://capa/1".to_string())]);
        // O jogo instalado de mesmo nome serve à linha sem cartão.
        let i = lib.push("OUTRO", Source::Local, 0, 0);
        lib.set_cover_key(i, "https://capa/2");
        assert_eq!(capas.passo(&l, 0, &lib).len(), 2);
    }
}
