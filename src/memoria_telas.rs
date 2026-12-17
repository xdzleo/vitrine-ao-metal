//! A TELA QUE SOME E VOLTA: a TV desligada, o cabo que pisca, a troca de resolução.
//!
//! Quando um monitor some, o Windows empurra as janelas dele para outro, e na volta nem
//! sempre as devolve. Aqui fica anotado onde cada uma estava; a tela voltou, elas voltam.
//!
//! SEM BRIGAR: o Windows tenta primeiro (o `ASSENTAR`), e só se mexe na janela que ele
//! deixou fora do lugar. Uma vez só. Janela que a pessoa moveu enquanto a tela estava
//! apagada fica onde ela pôs.
//!
//! A TELA É O APARELHO (o caminho dele no Windows), e não o número nem o HMONITOR, que
//! mudam a cada religada.
//!
//! Aqui só a decisão, sem chamar o Windows: é o que dá para provar sem ter duas telas.
//! Quem lê as janelas e as move é `encaixe`.
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// O arranjo muda em várias etapas, e o Windows reposiciona as janelas no meio delas.
pub const ASSENTAR: Duration = Duration::from_secs(3);

/// A posição de uma janela: o retângulo solto dela e o estado (aberta, maximizada...).
pub type Posicao = [i32; 5];

#[derive(Clone, Debug, PartialEq)]
pub struct Janela {
    pub h: usize,
    /// O número da janela é reaproveitado pelo Windows; com o processo, é a mesma.
    pub pid: u32,
    pub tela: String,
    pub posicao: Posicao,
}

struct Perdida {
    antes: Janela,
    /// Onde o Windows a deixou. Mudou disso, foi a pessoa.
    pouso: Option<(String, Posicao)>,
}

#[derive(Default)]
pub struct Memoria {
    telas: Vec<String>,
    mudou_em: Option<Instant>,
    guardadas: Vec<Janela>,
    sumidas: HashMap<String, Vec<Perdida>>,
}

impl Memoria {
    /// Uma olhada: as telas ligadas e as janelas agora. Devolve as que devem voltar, com a
    /// tela e a posição de antes.
    pub fn olhar(&mut self, agora: Instant, telas: &[String], janelas: &[Janela]) -> Vec<Janela> {
        let mut telas = telas.to_vec();
        telas.sort();
        // Nenhuma tela é leitura pela metade (o PC dormindo), não é desligar todas.
        if telas.is_empty() {
            return Vec::new();
        }
        if telas != self.telas {
            for id in self.telas.iter().filter(|t| !telas.contains(t)) {
                let dela: Vec<Perdida> = self.guardadas.iter().filter(|j| j.tela == *id).map(|j| Perdida { antes: j.clone(), pouso: None }).collect();
                // Sumiu de novo antes de assentar: vale o que se sabia da primeira vez.
                if !dela.is_empty() {
                    self.sumidas.entry(id.clone()).or_insert(dela);
                }
            }
            self.guardadas.retain(|j| telas.contains(&j.tela));
            self.telas = telas;
            self.mudou_em = Some(agora);
            return Vec::new();
        }
        if self.mudou_em.is_some_and(|t| agora.duration_since(t) < ASSENTAR) {
            return Vec::new();
        }
        self.mudou_em = None;
        let agora_de = |p: &Janela| janelas.iter().find(|j| j.h == p.h && j.pid == p.pid);
        let mut voltam = Vec::new();
        let voltaram: Vec<String> = self.sumidas.keys().filter(|k| self.telas.contains(k)).cloned().collect();
        for id in voltaram {
            for p in self.sumidas.remove(&id).unwrap_or_default() {
                let Some(j) = agora_de(&p.antes) else { continue };
                let mexida = p.pouso.as_ref().is_some_and(|(t, pos)| *t != j.tela || *pos != j.posicao);
                if j.tela != id && !mexida {
                    voltam.push(p.antes);
                }
            }
        }
        for p in self.sumidas.values_mut().flatten().filter(|p| p.pouso.is_none()) {
            p.pouso = agora_de(&p.antes).map(|j| (j.tela.clone(), j.posicao));
        }
        self.guardadas = if self.telas.len() > 1 { janelas.to_vec() } else { Vec::new() };
        voltam
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(h: usize, tela: &str, x: i32) -> Janela {
        Janela { h, pid: 1, tela: tela.into(), posicao: [x, 0, x + 800, 600, 1] }
    }
    fn t(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }
    struct Cena(Memoria, Instant);
    impl Cena {
        fn nova() -> Self {
            let mut c = Cena(Memoria::default(), Instant::now());
            c.passa(0, &["mesa", "tv"], &[]);
            assert!(c.passa(4, &["mesa", "tv"], &[j(1, "tv", 3000), j(2, "mesa", 10)]).is_empty());
            c
        }
        fn passa(&mut self, s: u64, telas: &[&str], janelas: &[Janela]) -> Vec<Janela> {
            self.1 += Duration::from_secs(s);
            self.0.olhar(self.1, &t(telas), janelas)
        }
    }

    #[test]
    fn a_tv_apaga_e_volta_e_a_janela_vai_para_ela() {
        let mut c = Cena::nova();
        let caidas = [j(1, "mesa", 50), j(2, "mesa", 10)];
        c.passa(1, &["mesa"], &caidas);
        c.passa(4, &["mesa"], &caidas);
        c.passa(60, &["mesa", "tv"], &caidas);
        assert!(c.passa(1, &["mesa", "tv"], &caidas).is_empty(), "o Windows tem a vez primeiro");
        assert_eq!(c.passa(3, &["mesa", "tv"], &caidas), [j(1, "tv", 3000)]);
        assert!(c.passa(1, &["mesa", "tv"], &caidas).is_empty(), "uma vez só");
    }

    #[test]
    fn o_windows_ja_devolveu_ou_a_pessoa_mexeu_nao_toca() {
        let mut c = Cena::nova();
        let caidas = [j(1, "mesa", 50), j(2, "mesa", 10)];
        c.passa(1, &["mesa"], &caidas);
        c.passa(4, &["mesa"], &caidas);
        c.passa(60, &["mesa", "tv"], &caidas);
        assert!(c.passa(4, &["mesa", "tv"], &[j(1, "tv", 3000), j(2, "mesa", 10)]).is_empty());

        let mut c = Cena::nova();
        c.passa(1, &["mesa"], &caidas);
        c.passa(4, &["mesa"], &caidas);
        let mexida = [j(1, "mesa", 400), j(2, "mesa", 10)];
        c.passa(30, &["mesa"], &mexida);
        c.passa(30, &["mesa", "tv"], &mexida);
        assert!(c.passa(4, &["mesa", "tv"], &mexida).is_empty());
    }

    #[test]
    fn o_cabo_que_pisca_e_a_leitura_vazia_nao_perdem_nada() {
        let mut c = Cena::nova();
        let caidas = [j(1, "mesa", 50), j(2, "mesa", 10)];
        for _ in 0..3 {
            c.passa(1, &["mesa"], &caidas);
            c.passa(0, &[], &[]);
            c.passa(1, &["mesa", "tv"], &caidas);
        }
        assert_eq!(c.passa(4, &["mesa", "tv"], &caidas), [j(1, "tv", 3000)]);
    }

    #[test]
    fn janela_fechada_ou_de_outro_programa_com_o_mesmo_numero_fica_de_fora() {
        let mut c = Cena::nova();
        c.passa(1, &["mesa"], &[]);
        c.passa(4, &["mesa"], &[]);
        let outra = [Janela { pid: 99, ..j(1, "mesa", 50) }];
        c.passa(9, &["mesa", "tv"], &outra);
        assert!(c.passa(4, &["mesa", "tv"], &outra).is_empty());
    }
}
