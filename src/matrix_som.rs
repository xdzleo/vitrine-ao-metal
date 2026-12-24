//! Os sons do tema Matrix (ver `matrix.rs`): o da intro e os quatro da navegação. Tudo síntese
//! feita aqui, nada gravado.
//!
//! UM TIMBRE SÓ, o de uma célula que acende: uma nota curta de vidro, sem ataque duro, sobre a
//! mesma escala de ré. Andar é uma célula; confirmar são duas subindo; voltar, as duas descendo;
//! abrir um jogo, quatro. Na intro cada célula do M toca a nota da altura dela, então a
//! melodia desenha a marca: sobe a haste, desce e sobe o V, desce a outra haste.

use crate::matrix_intro::{BATIDA, CAMINHO, DURACAO, SAIDA};

const RATE: f32 = 48_000.0;
/// Ré, fá sustenido, lá, si e ré: a linha 0 da marca (em cima) é a mais aguda.
const LINHAS: [f32; 5] = [587.33, 493.88, 440.0, 369.99, 293.66];

/// Uma célula acendendo em `em` segundos: o fundamental, a oitava e um sino que morre primeiro.
fn celula(v: &mut [f32], em: f32, hz: f32, forca: f32, dura: f32) {
    use std::f32::consts::TAU;
    let de = (em * RATE) as usize;
    let n = ((dura * 7.0) * RATE) as usize;
    for (k, s) in v.iter_mut().skip(de).take(n).enumerate() {
        let t = k as f32 / RATE;
        let entra = (t / 0.0035).min(1.0);
        let entra = entra * entra * (3.0 - 2.0 * entra);
        let sino = (TAU * hz * 2.76 * t).sin() * (-t / (dura * 0.22)).exp() * 0.20;
        let corpo = (TAU * hz * t + 0.55 * (TAU * hz * 2.0 * t).sin() * (-t / (dura * 0.4)).exp()).sin();
        *s += (corpo + 0.22 * (TAU * hz * 2.0 * t).sin() * (-t / (dura * 0.5)).exp() + sino) * (-t / dura).exp() * entra * forca;
    }
}

/// O eco curto que dá tamanho à sala, somado no lugar.
fn sala(v: &mut [f32], atrasos: &[(f32, f32)]) {
    let seco = v.to_vec();
    for (atraso, forca) in atrasos {
        let d = (atraso * RATE) as usize;
        let mut suave = 0.0;
        for i in d..v.len() {
            suave += (seco[i - d] - suave) * 0.28;
            v[i] += suave * forca;
        }
    }
}

/// Passa para 16 bits, com as pontas no zero (degrau é estalo).
fn fechar(v: Vec<f32>, some: f32) -> Vec<i16> {
    let fim = v.len() as f32 / RATE;
    v.into_iter().enumerate().map(|(i, x)| {
        let t = i as f32 / RATE;
        let borda = (t / 0.0015).min(1.0) * ((fim - t) / some).clamp(0.0, 1.0);
        ((x * borda).tanh() * i16::MAX as f32) as i16
    }).collect()
}

/// Os sons da navegação, na ordem de `sound::Cue`: andar, confirmar, voltar, abrir um jogo.
pub fn navegacao() -> [Vec<i16>; 4] {
    let novo = |s: f32| vec![0.0f32; (s * RATE) as usize];
    // Andar é o som de todos os segundos: curto, baixo e sem grave.
    let mut andar = novo(0.075);
    celula(&mut andar, 0.0, 1174.66, 0.13, 0.013);
    let mut confirmar = novo(0.30);
    celula(&mut confirmar, 0.0, 587.33, 0.17, 0.045);
    celula(&mut confirmar, 0.052, 880.0, 0.19, 0.060);
    sala(&mut confirmar, &[(0.061, 0.16)]);
    let mut voltar = novo(0.26);
    celula(&mut voltar, 0.0, 659.26, 0.15, 0.036);
    celula(&mut voltar, 0.050, 440.0, 0.17, 0.052);
    sala(&mut voltar, &[(0.061, 0.12)]);
    let mut abrir = novo(1.05);
    for (k, hz) in [293.66, 440.0, 587.33, 880.0].into_iter().enumerate() {
        celula(&mut abrir, 0.062 * k as f32, hz, 0.14, 0.11 + 0.035 * k as f32);
    }
    celula(&mut abrir, 0.186, 146.83, 0.16, 0.16);
    sala(&mut abrir, &[(0.083, 0.22), (0.171, 0.14)]);
    [fechar(andar, 0.012), fechar(confirmar, 0.05), fechar(voltar, 0.05), fechar(abrir, 0.25)]
}

/// O som da intro, no relógio de `matrix_intro.rs`. Gerado numa thread na abertura do processo.
pub fn intro() -> Vec<i16> {
    use std::f32::consts::{PI, TAU};
    let mut v = vec![0.0f32; (DURACAO * RATE) as usize];
    // As treze células, cada uma na nota da linha dela, um pouco mais fortes a cada passo.
    for (k, &(_, linha, _)) in CAMINHO.iter().enumerate() {
        celula(&mut v, crate::matrix_intro::acende_em(k), LINHAS[linha], 0.085 + 0.006 * k as f32, 0.12);
    }
    // A marca completa: o acorde aberto (ré, lá, ré, mi, lá) que abre e se desfaz.
    for (k, (hz, forca)) in [(146.83, 0.17), (220.0, 0.13), (293.66, 0.12), (659.26, 0.055), (880.0, 0.045)].into_iter().enumerate() {
        celula(&mut v, BATIDA + 0.008 * k as f32, hz, forca, 0.46 - 0.05 * k as f32);
    }
    sala(&mut v, &[(0.107, 0.24), (0.223, 0.17), (0.347, 0.10)]);

    let mut semente = 0x4d61_7472u32;
    let mut ruido = move || {
        semente ^= semente << 13;
        semente ^= semente >> 17;
        semente ^= semente << 5;
        semente as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let (mut chao, mut baixo, mut banda, mut ar1, mut ar2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (i, s) in v.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        // O chão: um grave que cresce com a marca e cai de tom quando ela fecha.
        let cresce = (t / BATIDA).min(1.0);
        let depois = (t - BATIDA).max(0.0);
        let hz = if t < BATIDA { 55.0 + 18.4 * cresce } else { 36.7 + 36.7 * (-depois * 14.0).exp() };
        chao = (chao + hz / RATE).fract();
        let env = if t < BATIDA { 0.10 * cresce * cresce } else { 0.10 * (-depois * 5.0).exp() + 0.46 * (depois / 0.004).min(1.0) * (-depois * 4.2).exp() };
        *s += (TAU * chao).sin() * env;
        // O ar que se aproxima, numa banda que sobe, e some na batida.
        let f = 2.0 * (PI * (300.0 + 2200.0 * cresce * cresce) / RATE).sin();
        baixo += f * banda;
        let alto = ruido() - baixo - 0.7 * banda;
        banda += f * alto;
        *s += banda * cresce.powi(3) * (1.0 - (depois / 0.10).min(1.0)) * 0.055;
        // A tela que se abre: um sopro que passa.
        if t >= SAIDA {
            let k = (t - SAIDA) / (DURACAO - SAIDA);
            ar1 += (ruido() - ar1) * 0.14;
            ar2 += (ar1 - ar2) * 0.14;
            *s += ar2 * (k * PI).sin().max(0.0) * 0.30;
        }
    }
    fechar(v, 0.20)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pico(s: &[i16]) -> u16 { s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) }
    fn forca(s: &[i16]) -> f32 { (s.iter().map(|x| (*x as f32).powi(2)).sum::<f32>() / s.len().max(1) as f32).sqrt() }

    #[test]
    fn os_sons_da_navegacao_nao_estalam_e_o_de_andar_e_o_mais_discreto() {
        let sons = navegacao();
        for (k, s) in sons.iter().enumerate() {
            assert_eq!(s[0], 0, "{k}");
            assert!(s[s.len() - 1].unsigned_abs() < 200, "{k} termina cortado");
            assert!((2500..16_000).contains(&pico(s)), "{k}: pico {}", pico(s));
            assert!(s.windows(2).all(|p| (p[1] as i32 - p[0] as i32).abs() < 4000), "{k}: degrau");
        }
        assert!(sons[0].len() < 48 * 90, "andar não pode sobrar para o passo seguinte");
        assert!((1..4).all(|k| pico(&sons[k]) > pico(&sons[0])));
    }

    #[test]
    fn a_intro_cresce_bate_e_some() {
        let s = intro();
        let em = |t: f32| (t * RATE) as usize;
        assert_eq!(s.len(), em(DURACAO));
        let (antes, bate, fim) = (forca(&s[em(0.5)..em(1.1)]), forca(&s[em(BATIDA)..em(BATIDA + 0.3)]), forca(&s[em(DURACAO - 0.2)..]));
        assert!(bate > antes * 1.4 && fim * 6.0 < bate, "{antes} {bate} {fim}");
        assert!((9000..31_000).contains(&pico(&s)), "{}", pico(&s));
        assert!(s[0] == 0 && s[s.len() - 1].unsigned_abs() < 200);
        assert!(s.windows(2).all(|p| (p[1] as i32 - p[0] as i32).abs() < 6000));
    }

    /// Grava os sons em WAV, para ouvir fora do app: `VITRINE_WAV=<pasta> cargo test -- --ignored grava_os_sons_do_matrix`.
    #[test]
    #[ignore]
    fn grava_os_sons_do_matrix() {
        let pasta = std::path::PathBuf::from(std::env::var_os("VITRINE_WAV").expect("VITRINE_WAV"));
        std::fs::create_dir_all(&pasta).unwrap();
        let [andar, confirmar, voltar, abrir] = navegacao();
        for (nome, s) in [("intro", intro()), ("andar", andar), ("confirmar", confirmar), ("voltar", voltar), ("abrir-jogo", abrir)] {
            std::fs::write(pasta.join(format!("{nome}.wav")), crate::sound::wav(&s)).unwrap();
        }
    }
}
