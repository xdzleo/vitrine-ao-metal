//! O download que vai na frente: os outros cedem a internet a ele, mas só quando isso ajuda.
//!
//! Segurar os outros só adianta se eles disputam a mesma internet. Um torrent de poucos pares
//! anda devagar com ou sem vizinhos, e aí segurar os vizinhos é jogar fora a internet que
//! sobra. Como não dá para saber de antemão, aqui se mede: a velocidade do primeiro com os
//! outros seguros, depois com eles soltos, e fica o que for melhor até a próxima medida.

use std::collections::HashMap;

/// Depois de mudar o limite, a velocidade leva este tempo para assentar (segundos).
const ASSENTA: f64 = 6.0;
const MEDE: f64 = 6.0;
/// Quanto a decisão vale antes de medir de novo.
const FICA: f64 = 90.0;
/// O download que acabou de começar ainda está subindo: mede de novo até parar de subir.
const AINDA_SOBE: f64 = 1.15;
const JANELAS: u8 = 6;
/// O menor limite de quem cede. Abaixo disso os pares desistem dele, e soltar demora.
const PISO: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Fase {
    #[default]
    Parado,
    Segura,
    Solta,
    Fica,
}

#[derive(Default)]
pub struct Controle {
    primeiro: u64,
    fase: Fase,
    /// Os outros estão com limite agora?
    seguros: bool,
    limites: HashMap<u64, u64>,
    desde: f64,
    soma: f64,
    amostras: u32,
    anterior: f64,
    janelas: u8,
    com_eles_seguros: f64,
}

impl Controle {
    fn entrar(&mut self, fase: Fase, agora: f64) {
        self.fase = fase;
        self.desde = agora;
        (self.soma, self.amostras) = (0.0, 0);
    }

    fn segurar(&mut self, outros: &[(u64, f64)]) {
        if !self.seguros {
            self.seguros = true;
            self.limites = outros.iter().map(|&(id, v)| (id, ((v * 0.1) as u64).max(PISO))).collect();
        }
    }

    /// Recebe as velocidades de agora (bytes por segundo) e devolve o limite de cada um dos
    /// outros. Quem não está na lista anda solto.
    pub fn passo(&mut self, agora: f64, primeiro: Option<(u64, f64)>, outros: &[(u64, f64)]) -> &HashMap<u64, u64> {
        let Some((id, velocidade)) = primeiro.filter(|_| !outros.is_empty()) else {
            *self = Self::default();
            return &self.limites;
        };
        if self.fase == Fase::Parado || self.primeiro != id {
            *self = Self { primeiro: id, ..Self::default() };
            self.segurar(outros);
            self.entrar(Fase::Segura, agora);
        }
        let passou = agora - self.desde;
        if self.fase != Fase::Fica && passou >= ASSENTA {
            self.soma += velocidade;
            self.amostras += 1;
        }
        let media = self.soma / f64::from(self.amostras.max(1));
        let mediu = passou >= ASSENTA + MEDE;
        match self.fase {
            Fase::Segura if mediu && media > self.anterior * AINDA_SOBE && self.janelas < JANELAS => {
                self.anterior = media;
                self.janelas += 1;
                self.entrar(Fase::Segura, agora - ASSENTA);
            }
            Fase::Segura if mediu => {
                self.com_eles_seguros = media;
                self.seguros = false;
                self.entrar(Fase::Solta, agora);
            }
            Fase::Solta if mediu => {
                if self.com_eles_seguros > media * 1.1 + 100_000.0 {
                    self.segurar(outros);
                }
                self.entrar(Fase::Fica, agora);
            }
            Fase::Fica if passou >= FICA => {
                self.segurar(outros);
                (self.anterior, self.janelas) = (0.0, 0);
                self.entrar(Fase::Segura, agora);
            }
            _ => {}
        }
        if self.seguros {
            self.limites.retain(|id, _| outros.iter().any(|o| o.0 == *id));
            for &(id, _) in outros {
                self.limites.entry(id).or_insert(PISO);
            }
        } else {
            self.limites.clear();
        }
        &self.limites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MB: f64 = 1e6;

    /// Uma casa de `link` bytes por segundo: quem pede mais do que cabe divide na proporção.
    /// Devolve quanto cada lado fez, em média, em dez minutos.
    fn casa(link: f64, primeiro: f64, outros: &[f64]) -> (f64, f64) {
        let mut c = Controle::default();
        let (mut fez, mut fizeram) = (0.0, 0.0);
        let mut limites: HashMap<u64, u64> = HashMap::new();
        for meio in 0..1200 {
            let quer: Vec<(u64, f64)> = (2u64..).zip(outros).map(|(id, v)| (id, limites.get(&id).map_or(*v, |l| v.min(*l as f64)))).collect();
            let total = primeiro + quer.iter().map(|q| q.1).sum::<f64>();
            let corta = (link / total).min(1.0);
            let dos_outros: Vec<(u64, f64)> = quer.iter().map(|&(id, v)| (id, v * corta)).collect();
            fez += primeiro * corta / 1200.0;
            fizeram += dos_outros.iter().map(|o| o.1).sum::<f64>() / 1200.0;
            limites = c.passo(f64::from(meio) * 0.5, Some((1, primeiro * corta)), &dos_outros).clone();
        }
        (fez, fizeram)
    }

    #[test]
    fn os_outros_cedem_quando_disputam_a_internet() {
        let (primeiro, _) = casa(100.0 * MB, 90.0 * MB, &[90.0 * MB, 90.0 * MB]);
        assert!(primeiro > 70.0 * MB, "sem prioridade seriam 33 MB/s: {primeiro}");
    }

    /// O caso de dois lentos: segurar um não apressa o outro, então ninguém fica seguro.
    #[test]
    fn um_lento_nao_segura_os_outros_a_toa() {
        let (primeiro, outros) = casa(100.0 * MB, 5.0 * MB, &[40.0 * MB]);
        assert!(primeiro > 4.9 * MB, "{primeiro}");
        assert!(outros > 30.0 * MB, "o outro tinha 40 MB/s de sobra: {outros}");
    }

    #[test]
    fn sem_primeiro_ou_sem_outros_ninguem_tem_limite() {
        let mut c = Controle::default();
        assert_eq!(c.passo(0.0, Some((1, 5.0 * MB)), &[(2, 50.0 * MB)]).get(&2), Some(&5_000_000));
        // Quem entra depois também cede.
        assert_eq!(c.passo(1.0, Some((1, 5.0 * MB)), &[(2, 5.0 * MB), (3, 0.0)]).get(&3), Some(&PISO));
        assert!(c.passo(2.0, None, &[(2, 5.0 * MB)]).is_empty());
        assert!(c.passo(3.0, Some((1, 5.0 * MB)), &[]).is_empty());
    }
}
