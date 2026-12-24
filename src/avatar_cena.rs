//! O que o avatar veste e o que ele faz: o guarda-roupa do editor e o vaivém das animações.

use crate::avatar_dados::*;
use crate::avatar_figura::*;
use std::collections::HashSet;
use std::sync::Arc;

/// Uma seção do editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secao { Corpo, Cabelo, Olhos, Sobrancelhas, Boca, Nariz, Queixo, Orelhas, Barba, Pintura, Sombra, Camisas, Calcas, Trajes, Sapatos, Chapeus, Oculos, Luvas, Pulso, Brincos, Aneis, Cores }

pub const SECOES: [(Secao, &str); 22] = [
    (Secao::Corpo, "Corpo"), (Secao::Cores, "Cores"), (Secao::Cabelo, "Cabelo"), (Secao::Olhos, "Olhos"), (Secao::Sobrancelhas, "Sobrancelhas"),
    (Secao::Boca, "Boca"), (Secao::Nariz, "Nariz"), (Secao::Queixo, "Queixo"), (Secao::Orelhas, "Orelhas"), (Secao::Barba, "Barba"),
    (Secao::Pintura, "Pintura e marcas"), (Secao::Sombra, "Sombra dos olhos"), (Secao::Camisas, "Camisas"), (Secao::Calcas, "Calças e saias"),
    (Secao::Trajes, "Trajes"), (Secao::Sapatos, "Sapatos"), (Secao::Chapeus, "Chapéus"), (Secao::Oculos, "Óculos"), (Secao::Luvas, "Luvas"),
    (Secao::Pulso, "Pulso"), (Secao::Brincos, "Brincos"), (Secao::Aneis, "Anéis"),
];

/// As cores que se escolhem à parte, e o lugar delas na descrição.
pub const CORES: [(&str, usize, &[u32]); 7] = [
    ("Pele", cor::PELE, &[0xFFFFE0C4, 0xFFF5CDA8, 0xFFECBC98, 0xFFDCAD8F, 0xFFD09A72, 0xFFC08A5E, 0xFFA8734A, 0xFF8D5A38, 0xFF74472B, 0xFF5B3620, 0xFF442717, 0xFF311C12]),
    ("Cabelo", cor::CABELO, CABELOS),
    ("Sobrancelhas", cor::SOBRANCELHA, CABELOS),
    ("Barba", cor::BARBA, CABELOS),
    ("Olhos", cor::OLHOS, &[0xFF5B3A1E, 0xFF7A5230, 0xFF8E6F3E, 0xFF727F35, 0xFF3F7A3A, 0xFF2F7F78, 0xFF3E78B5, 0xFF5395CA, 0xFF7E93A6, 0xFF5C5F66, 0xFF6B4A8C, 0xFF9A2A2A]),
    ("Boca", cor::BOCA, &[0xFFB56157, 0xFFC97468, 0xFFA04F48, 0xFF7F3B34, 0xFFD98880, 0xFFC4405A, 0xFFB01E3C, 0xFF8C1C44, 0xFF6E2A3E, 0xFFD46A9A]),
    ("Sombra dos olhos", cor::SOMBRA, &[0xFF5395CA, 0xFF3F6FB0, 0xFF6B4A8C, 0xFFB05A9A, 0xFFCF5969, 0xFF3F8A5A, 0xFF8C6A3A, 0xFF4A4A50, 0xFF1E1E22]),
];
const CABELOS: &[u32] = &[0xFF16110F, 0xFF2B1D15, 0xFF4D331F, 0xFF6A4526, 0xFF8A5A2C, 0xFFA8763C, 0xFFC99A52, 0xFFE2C07A, 0xFFF0DCA8, 0xFF8E3B1C, 0xFFB5501F, 0xFF7C7C80, 0xFFC8C8CC, 0xFFF2F2F2, 0xFF2C4FA0, 0xFF3C8A4A, 0xFF9A2F7A, 0xFFB8202C];

impl Secao {
    /// O lugar que ela veste. O corpo e as cores não são peças de vestir.
    fn mascara(self) -> u32 {
        match self {
            Secao::Corpo => lugar::CORPO,
            Secao::Cores => 0,
            Secao::Cabelo => lugar::CABELO,
            Secao::Olhos => lugar::OLHOS,
            Secao::Sobrancelhas => lugar::SOBRANCELHA,
            Secao::Boca => lugar::BOCA,
            Secao::Nariz => lugar::NARIZ,
            Secao::Queixo => lugar::QUEIXO,
            Secao::Orelhas => lugar::ORELHA,
            Secao::Barba => lugar::BARBA,
            Secao::Pintura => lugar::PELE,
            Secao::Sombra => lugar::SOMBRA,
            Secao::Camisas => lugar::CAMISA,
            Secao::Calcas => lugar::CALCA,
            Secao::Trajes => lugar::CAMISA | lugar::CALCA,
            Secao::Sapatos => lugar::SAPATO,
            Secao::Chapeus => lugar::CHAPEU,
            Secao::Oculos => lugar::OCULOS,
            Secao::Luvas => lugar::LUVA,
            Secao::Pulso => lugar::PULSO,
            Secao::Brincos => lugar::BRINCO,
            Secao::Aneis => lugar::ANEL,
        }
    }

    /// Dá para ficar sem.
    pub fn tira(self) -> bool {
        matches!(self, Secao::Barba | Secao::Pintura | Secao::Sombra | Secao::Chapeus | Secao::Oculos | Secao::Luvas | Secao::Pulso | Secao::Brincos | Secao::Aneis | Secao::Nariz | Secao::Queixo | Secao::Orelhas)
    }

    /// Um traço do rosto, e não uma roupa.
    fn do_rosto(self) -> bool { self.mascara() >= lugar::OLHOS }

    /// De perto, o rosto; de longe, o corpo inteiro.
    pub fn de_perto(self) -> bool { self.do_rosto() || matches!(self, Secao::Cabelo | Secao::Chapeus | Secao::Oculos | Secao::Brincos) }
}

/// Qual seção guarda uma peça, pela máscara dela.
fn secao_de(m: u32) -> Option<Secao> {
    use lugar::*;
    let m = m & !0x80_0000;
    Some(match m {
        _ if m & (NA_MAO | MOLDE | CABECA) != 0 || m == 0 => return None,
        CORPO => Secao::Corpo,
        CABELO => Secao::Cabelo,
        OLHOS => Secao::Olhos,
        SOBRANCELHA => Secao::Sobrancelhas,
        BOCA => Secao::Boca,
        BARBA => Secao::Barba,
        PELE => Secao::Pintura,
        SOMBRA => Secao::Sombra,
        NARIZ => Secao::Nariz,
        QUEIXO => Secao::Queixo,
        ORELHA => Secao::Orelhas,
        _ if m & 0x40_0000 != 0 => return None,
        _ if m & CAMISA != 0 && m & CALCA != 0 => Secao::Trajes,
        _ if m & CAMISA != 0 => Secao::Camisas,
        _ if m & CALCA != 0 => Secao::Calcas,
        _ if m & SAPATO != 0 => Secao::Sapatos,
        _ if m & CHAPEU != 0 => Secao::Chapeus,
        _ if m & LUVA != 0 => Secao::Luvas,
        _ if m & OCULOS != 0 => Secao::Oculos,
        _ if m & PULSO != 0 => Secao::Pulso,
        _ if m & BRINCO != 0 => Secao::Brincos,
        _ if m & ANEL != 0 => Secao::Aneis,
        _ => return None,
    })
}

/// Uma peça na lista do editor.
#[derive(Clone, Debug)]
pub struct Opcao { pub numero: u16, pub nome: String, pub secao: Secao, genero: u8, mascara: u32, id: [u8; 16] }

/// Tudo o que dá para vestir, com o nome em português que a própria peça traz.
pub struct Guarda { pub opcoes: Vec<Opcao> }

impl Guarda {
    pub fn de(p: &Pacote) -> Guarda {
        // O cabelo de baixo do chapéu e a outra metade da sombra são par de alguém: não se escolhem.
        let pares: HashSet<u16> = p.pecas.iter().filter_map(|x| x.liga.filter(|l| l.0 == x.mascara).map(|l| l.1)).collect();
        let mut opcoes: Vec<Opcao> = p.pecas.iter().enumerate().filter_map(|(n, x)| {
            let secao = secao_de(x.mascara)?;
            if x.nome.is_empty() || x.nome == "Generic Avatar" || x.nome.ends_with("(Hat)") || pares.contains(&(n as u16)) && secao != Secao::Corpo { return None; }
            let nome = match n { 0 => "Homem".into(), 1 => "Mulher".into(), _ => x.nome.replace("Eye shadow 0", "Sombra ").replace("Eye shadow ", "Sombra ") };
            Some(Opcao { numero: n as u16, nome, secao, genero: x.genero, mascara: x.mascara, id: Descricao::id(x, n) })
        }).collect();
        opcoes.sort_by_key(|o| (o.secao as u8, o.secao != Secao::Corpo && o.secao != Secao::Sombra, if matches!(o.secao, Secao::Corpo | Secao::Sombra) { String::new() } else { o.nome.to_lowercase() }));
        Guarda { opcoes }
    }

    pub fn da_secao(&self, s: Secao, mulher: bool) -> Vec<&Opcao> {
        let g = if mulher { 2 } else { 1 };
        self.opcoes.iter().filter(|o| o.secao == s && (s == Secao::Corpo || o.genero & g != 0)).collect()
    }

    /// A opção que o avatar está usando nesta seção.
    pub fn em_uso(&self, d: &Descricao, s: Secao) -> Option<u16> {
        let usa = |id: &[u8; 16]| self.opcoes.iter().find(|o| o.secao == s && o.id == *id).map(|o| o.numero);
        if s.do_rosto() { d.tracos().iter().find_map(usa) } else { d.itens().iter().find_map(|i| usa(&i.id)) }
    }

    /// Veste (ou, com `None`, tira) uma peça. O que ocupava o lugar dela sai.
    pub fn veste(&self, d: &mut Descricao, s: Secao, numero: Option<u16>) {
        let nova = numero.and_then(|n| self.opcoes.iter().find(|o| o.numero == n && o.secao == s));
        if numero.is_some() && nova.is_none() { return; }
        if s == Secao::Corpo {
            if let Some(o) = nova.filter(|o| (o.numero == 1) != d.mulher()) { *d = self.padrao(o.numero == 1, d.cor(cor::PELE) as u64, Some(d)); }
            return;
        }
        if s.do_rosto() {
            let mut v = d.tracos();
            v.retain(|id| u32::from_be_bytes([id[0], id[1], id[2], id[3]]) != s.mascara());
            v.extend(nova.map(|o| o.id));
            v.truncate(Descricao::CABEM);
            d.poe_tracos(&v);
            return;
        }
        let ocupa = nova.map_or(s.mascara(), |o| o.mascara) & 0xFFFF;
        let mut v = d.itens();
        v.retain(|i| i.lugares & ocupa == 0);
        v.extend(nova.map(|o| Item { id: o.id, lugares: ocupa, cores: [0; 3] }));
        // Quem tira o traje não fica sem roupa.
        for (onde, sec) in [(lugar::CAMISA, Secao::Camisas), (lugar::CALCA, Secao::Calcas), (lugar::SAPATO, Secao::Sapatos), (lugar::CABELO, Secao::Cabelo)] {
            if v.iter().any(|i| i.lugares & onde != 0) { continue; }
            if let Some(o) = self.da_secao(sec, d.mulher()).first() { v.push(Item { id: o.id, lugares: o.mascara & 0xFFFF, cores: [0; 3] }); }
        }
        v.truncate(Descricao::CABEM);
        d.poe_itens(&v);
    }

    /// Um avatar pronto, sempre o mesmo para a mesma semente. `de` empresta as cores.
    pub fn padrao(&self, mulher: bool, semente: u64, de: Option<&Descricao>) -> Descricao {
        let mut s = semente ^ 0x9E37_79B9_7F4A_7C15;
        let mut sorteio = |n: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; if n == 0 { 0 } else { (s >> 16) as usize % n } };
        let g = if mulher { 2 } else { 1 };
        let mut d = Descricao::nova();
        let corpo = self.opcoes.iter().find(|o| o.secao == Secao::Corpo && (o.numero == 1) == mulher);
        let mut itens: Vec<Item> = corpo.map(|o| Item { id: o.id, lugares: lugar::CORPO, cores: [0; 3] }).into_iter().collect();
        // A cabeça é uma só: a peça 2 do pacote.
        let mut cabeca = [0u8; 16];
        cabeca[..8].copy_from_slice(&[0, 0, 0, 1, 0, 2, 0, 3]);
        cabeca[8..].copy_from_slice(&[0xC1, 0xC8, 0xF1, 0x09, 0xA1, 0x9C, 0xB2, 0xE0]);
        itens.push(Item { id: cabeca, lugares: lugar::CABECA, cores: [0; 3] });
        for sec in [Secao::Cabelo, Secao::Camisas, Secao::Calcas, Secao::Sapatos] {
            let v = self.da_secao(sec, mulher);
            // O cabelo serve nos dois corpos; a metade do fim da lista do console é a comprida.
            let v: Vec<_> = if sec == Secao::Cabelo { v.into_iter().filter(|o| (o.numero >= 500) == mulher && o.numero != 430).collect() } else { v.into_iter().filter(|o| o.genero == g).collect() };
            if let Some(o) = v.get(sorteio(v.len())) { itens.push(Item { id: o.id, lugares: o.mascara & 0xFFFF, cores: [0; 3] }); }
        }
        let mut tracos = Vec::new();
        for sec in [Secao::Olhos, Secao::Sobrancelhas, Secao::Boca] {
            let v = self.da_secao(sec, mulher);
            if let Some(o) = v.get(sorteio(v.len())) { tracos.push(o.id); }
        }
        d.poe_itens(&itens);
        d.poe_tracos(&tracos);
        let cabelo = CABELOS[sorteio(10)];
        let cores = [CORES[0].2[sorteio(9)], cabelo, CORES[5].2[0], CORES[4].2[sorteio(9)], cabelo, CORES[6].2[0], cabelo, 0xFFCF5969, 0xFFCF5969];
        for (k, c) in cores.into_iter().enumerate() { d.poe_cor(k, de.map_or(c, |d| d.cor(k))); }
        d
    }
}

// ---- As animações ----------------------------------------------------------------------------

/// Um gesto que se pede.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesto { Acena, Comemora, Palmas, Ri }

/// De pé, parado: as que ficam em roda. São os números delas no pacote.
const DE_PE: [u16; 8] = [3, 4, 5, 39, 40, 41, 42, 43];
/// As que quebram a espera, para os dois, para ela e para ele.
const TIQUES: [u16; 12] = [165, 270, 385, 830, 974, 976, 981, 986, 987, 1088, 1089, 1090];
const DELA: [u16; 4] = [9, 10, 11, 12];
const DELE: [u16; 4] = [19, 20, 21, 38];
/// Quanto dura a passagem de uma para a outra.
const PASSAGEM: f32 = 0.35;

/// O avatar em cena: o corpo, a animação de agora e a próxima piscada.
pub struct Ator {
    pub figura: Figura,
    agora: Option<Arc<Animacao>>,
    desde: f32,
    fim: f32,
    antes: Option<Pose>,
    ultima: Pose,
    numero: u16,
    piscada: f32,
    sorte: u32,
    gesto: Option<Gesto>,
}

impl Ator {
    pub fn novo(figura: Figura, semente: u32) -> Ator {
        Ator { figura, agora: None, desde: 0.0, fim: 0.0, antes: None, ultima: Pose::parada(), numero: 0, piscada: 0.0, sorte: semente | 1, gesto: None }
    }

    /// Troca de roupa sem parar o que estava fazendo.
    pub fn troca(&mut self, figura: Figura) { self.figura = figura; }

    fn sorteia(&mut self, n: usize) -> usize {
        self.sorte ^= self.sorte << 13;
        self.sorte ^= self.sorte >> 17;
        self.sorte ^= self.sorte << 5;
        self.sorte as usize % n.max(1)
    }

    pub fn faz(&mut self, g: Gesto) { self.gesto = Some(g); self.fim = 0.0; }

    /// Como no console, ele entra em cena já fazendo alguma coisa.
    pub fn chega(&mut self) {
        let g = [Gesto::Comemora, Gesto::Acena, Gesto::Palmas][self.sorteia(3)];
        self.faz(g);
    }

    fn proxima(&mut self) -> u16 {
        if let Some(g) = self.gesto.take() {
            return match g { Gesto::Acena => 7, Gesto::Comemora => 8, Gesto::Palmas => 6, Gesto::Ri => if self.figura.mulher { 15 } else { 24 } };
        }
        // Um tique, e depois volta a ficar parado.
        if DE_PE.contains(&self.numero) && self.sorteia(3) > 0 {
            let dele: &[u16] = if self.figura.mulher { &DELA } else { &DELE };
            let k = self.sorteia(TIQUES.len() + dele.len());
            return if k < TIQUES.len() { TIQUES[k] } else { dele[k - TIQUES.len()] };
        }
        DE_PE[self.sorteia(DE_PE.len())]
    }

    /// A pose e o rosto no segundo `t`. `le` abre uma animação do pacote.
    pub fn em(&mut self, t: f32, le: &mut dyn FnMut(u16) -> Option<Arc<Animacao>>) -> (Pose, Rosto) {
        if t >= self.fim || self.agora.is_none() {
            let n = self.proxima();
            self.antes = self.agora.is_some().then(|| self.ultima.clone());
            self.agora = le(n);
            (self.numero, self.desde) = (n, t);
            self.fim = t + self.agora.as_ref().map_or(5.0, |a| (a.dura() - 1.0 / a.por_segundo).max(0.5));
        }
        let mut pose = self.agora.as_ref().map_or_else(Pose::parada, |a| a.em(t - self.desde));
        let k = (t - self.desde) / PASSAGEM;
        match &self.antes {
            Some(a) if k < 1.0 => { let k = k.max(0.0); pose = a.entre(&pose, k * k * (3.0 - 2.0 * k)); }
            _ => self.antes = None,
        }
        self.ultima = pose.clone();
        if t > self.piscada + 0.14 { self.piscada = t + 2.2 + self.sorteia(300) as f32 / 100.0; }
        let mut rosto = Rosto::default();
        if matches!(self.numero, 6 | 7 | 8 | 15 | 24) { (rosto.boca, rosto.sobrancelha) = (quadro::BOCA_FELIZ, 4); }
        if (self.piscada..self.piscada + 0.14).contains(&t) { rosto.olho = quadro::PISCADA; }
        (pose, rosto)
    }

    /// Falta um quadro novo: a animação dele anda a uns 20 por segundo.
    pub fn compasso(&self) -> f32 { 1.0 / 20.0 }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn guarda() -> Guarda {
        let mut opcoes = Vec::new();
        let mut poe = |numero: u16, mascara: u32, genero: u8| {
            let p = Peca { nome: format!("Peça {numero}"), mascara, genero, liga: None, ini: 0, tam: 0 };
            opcoes.push(Opcao { numero, nome: p.nome.clone(), secao: secao_de(mascara).unwrap(), genero, mascara, id: Descricao::id(&p, numero as usize) });
        };
        poe(0, lugar::CORPO, 1);
        poe(1, lugar::CORPO, 2);
        for (n, g) in [(10, 1), (20, 2)] {
            for (k, m) in [lugar::CAMISA, lugar::CAMISA, lugar::CALCA, lugar::SAPATO, 0x80_0018].into_iter().enumerate() { poe(n + k as u16, m, g); }
        }
        for (k, m) in [lugar::CABELO, lugar::CHAPEU, lugar::OLHOS, lugar::OLHOS, lugar::BOCA, lugar::SOBRANCELHA].into_iter().enumerate() { poe(30 + k as u16, m, 3); }
        poe(600, lugar::CABELO, 3);
        Guarda { opcoes }
    }

    fn vestido(d: &Descricao) -> u32 { d.itens().iter().fold(0, |a, i| a | i.lugares) }

    #[test]
    fn a_roupa_nova_tira_a_que_ocupava_o_lugar_e_ninguem_fica_sem() {
        let g = guarda();
        for mulher in [false, true] {
            let mut d = g.padrao(mulher, 5, None);
            assert_eq!(d.mulher(), mulher);
            let base = lugar::CORPO | lugar::CABECA | lugar::CABELO | lugar::CAMISA | lugar::CALCA | lugar::SAPATO;
            assert_eq!(vestido(&d), base);
            let n = if mulher { 20 } else { 10 };
            g.veste(&mut d, Secao::Camisas, Some(n + 1));
            assert_eq!(g.em_uso(&d, Secao::Camisas), Some(n + 1));
            // O traje cobre a camisa e a calça; tirado por uma camisa, a calça volta.
            g.veste(&mut d, Secao::Trajes, Some(n + 4));
            assert_eq!((g.em_uso(&d, Secao::Trajes), g.em_uso(&d, Secao::Camisas), g.em_uso(&d, Secao::Calcas)), (Some(n + 4), None, None));
            g.veste(&mut d, Secao::Camisas, Some(n));
            assert_eq!((g.em_uso(&d, Secao::Trajes), g.em_uso(&d, Secao::Camisas), g.em_uso(&d, Secao::Calcas)), (None, Some(n), Some(n + 2)));
            g.veste(&mut d, Secao::Chapeus, Some(31));
            assert_ne!(vestido(&d) & lugar::CHAPEU, 0);
            g.veste(&mut d, Secao::Chapeus, None);
            assert_eq!(vestido(&d), base);
        }
    }

    #[test]
    fn o_traco_novo_troca_o_antigo_e_a_troca_de_corpo_guarda_as_cores() {
        let g = guarda();
        let mut d = g.padrao(false, 9, None);
        g.veste(&mut d, Secao::Olhos, Some(33));
        assert_eq!(g.em_uso(&d, Secao::Olhos), Some(33));
        assert_eq!(d.tracos().len(), 3);
        // Um número de outra seção, ou que não existe, não muda nada.
        let antes = d.clone();
        g.veste(&mut d, Secao::Olhos, Some(31));
        g.veste(&mut d, Secao::Boca, Some(999));
        assert!(d == antes);
        d.poe_cor(cor::PELE, 0xFF11_2233);
        g.veste(&mut d, Secao::Corpo, Some(1));
        assert!(d.mulher() && d.cor(cor::PELE) == 0xFF11_2233);
    }
}
