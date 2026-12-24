//! A abertura: o relógio, o pular e a preferência. O desenho do tema Matrix está em
//! `matrix_intro.rs` (som em `matrix_som.rs`); aqui fica também o do tema Xbox.
//!
//! O QUE ELA NÃO FAZ: segurar a abertura. A biblioteca carrega e desenha por baixo
//! desde o primeiro quadro; a abertura é só o que fica por cima. Qualquer botão pula
//! para a saída. A textura da marca (três camadas de 1024x640, ver `console_art::BOOT_KEYS`)
//! sobe em segundo plano depois do primeiro quadro; o relógio só anda quando ela
//! chega (ou depois de `ESPERA_MAX`, e aí a esfera do Xbox vem sem a marca). A intro do
//! Matrix não usa textura, mas espera igual: é nessa hora que o disco está mais ocupado.
//!
//! NO TEMA XBOX o roteiro é outro (`desenhar_esfera`, som em `sound::render_abertura_xbox`): no
//! estilo da do Series X|S, com a esfera que surge do escuro e acende por dentro. A marca
//! gravada nela é o M do Matrix, e não a da Microsoft; a esfera é conta do shader (modo -2).
//!
//! | tempo       | o que acontece                                                   |
//! |-------------|------------------------------------------------------------------|
//! | 0,30 – 1,20 | um ponto de luz verde nasce no meio do preto e respira           |
//! | 0,90 – 2,00 | a esfera surge, com a luz dando a volta na borda dela            |
//! | 2,00        | ela acende por dentro: o clarão, a onda de luz e o grave do som  |
//! | 2,60 – 3,20 | M A T R I X                                                      |
//! | 3,90 – 4,70 | a câmera atravessa a luz e o Início aparece por trás             |
use std::time::Instant;

use crate::layout::{Fonts, Quad, QuadList};
use crate::text::Atlas;

use crate::matrix_intro::{DURACAO, SAIDA};
/// Os tempos da abertura do tema Xbox.
pub const X_ACENDE: f32 = 2.0;
pub const X_SAIDA: f32 = 3.9;
pub const X_DURACAO: f32 = 4.7;
/// Pulando, a saída é mais curta.
const SAIDA_PULANDO: f32 = 0.32;
/// Quanto esperar a textura antes de seguir sem ela.
const ESPERA_MAX: f32 = 0.6;
pub const NOME: &str = "MATRIX";

fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn entre(t: f32, de: f32, ate: f32) -> f32 {
    ((t - de) / (ate - de)).clamp(0.0, 1.0)
}

pub struct Abertura {
    ligada: bool,
    criada: Instant,
    /// O relógio da animação começou (textura pronta, ou cansou de esperar).
    inicio: Option<Instant>,
    sem_textura: bool,
    /// Pulou: o tempo do relógio em que a saída começou.
    saida_em: Option<f32>,
    som_tocado: bool,
    /// Só nas capturas (`--abertura-em`): o relógio parado neste instante.
    fixo: Option<f32>,
    /// A do tema Xbox.
    xbox: bool,
    /// A intro de fora (ver `pacote_tema.rs`): no lugar da desenhada, até o fim do vídeo.
    video: Option<std::path::PathBuf>,
    /// Sem o vídeo, não há outra abertura para mostrar (o PS5ish tem a dele).
    so_video: bool,
    /// O vídeo para aqui, em segundos, e não no fim dele.
    ate: Option<f32>,
}

impl Abertura {
    pub fn nova(ligada: bool) -> Self {
        Self { ligada, criada: Instant::now(), inicio: None, sem_textura: false, saida_em: None, som_tocado: false, fixo: None, xbox: false, video: None, so_video: false, ate: None }
    }

    /// A abertura parada no instante `t`, para conferir um quadro (`--shot`).
    pub fn congelada(t: f32) -> Self {
        Self { inicio: Some(Instant::now()), fixo: Some(t), ..Self::nova(true) }
    }

    /// A abertura do tema Xbox no lugar da do Matrix.
    pub fn do_xbox(self, xbox: bool) -> Self {
        Self { xbox, ..self }
    }

    /// Com uma intro de fora. Só vale com a abertura ligada.
    pub fn com_video(self, video: Option<std::path::PathBuf>, so_video: bool, ate: Option<f32>) -> Self {
        Self { video: video.filter(|_| self.ligada), so_video, ate, ..self }
    }

    /// O vídeo que o tocador tem de estar tocando agora.
    pub fn video(&self) -> Option<&std::path::Path> {
        self.video.as_deref().filter(|_| self.ativa())
    }

    /// O volume do vídeo: some junto com a imagem na saída.
    pub fn volume(&self) -> f32 {
        1.0 - entre(self.tempo(), self.comeco_da_saida(), self.fim())
    }

    /// O que o tocador disse do vídeo neste quadro. Um vídeo que não abre (ou demora demais
    /// para dar o primeiro quadro) dá lugar à abertura desenhada.
    pub fn video_andou(&mut self, tem_quadro: bool, falhou: bool, acabou: bool) {
        if self.video.is_none() { return; }
        if self.inicio.is_none() {
            if falhou || (acabou && !tem_quadro) || self.criada.elapsed().as_secs_f32() > 5.0 {
                self.video = None;
                self.criada = Instant::now();
                if self.so_video { self.ligada = false; }
            } else if tem_quadro {
                self.inicio = Some(Instant::now());
            }
        } else if (acabou || falhou || self.ate.is_some_and(|a| self.tempo() >= a)) && self.saida_em.is_none() {
            self.saida_em = Some(self.tempo());
        }
    }

    /// Ainda há algo da abertura na tela.
    pub fn ativa(&self) -> bool {
        self.ligada && self.tempo() < self.fim()
    }

    /// Ainda cobre a tela inteira (antes da saída): a entrada é dela.
    pub fn cobrindo(&self) -> bool {
        self.ativa() && self.tempo() < self.comeco_da_saida()
    }

    fn tempo(&self) -> f32 {
        if let Some(t) = self.fixo {
            return t;
        }
        self.inicio.map_or(0.0, |i| i.elapsed().as_secs_f32())
    }

    fn comeco_da_saida(&self) -> f32 {
        self.saida_em.unwrap_or(if self.video.is_some() { f32::MAX } else if self.xbox { X_SAIDA } else { SAIDA })
    }

    fn fim(&self) -> f32 {
        match self.saida_em {
            Some(t) => t + SAIDA_PULANDO,
            None if self.video.is_some() => f32::MAX,
            None if self.xbox => X_DURACAO,
            None => DURACAO,
        }
    }

    /// Qualquer botão: vai para a saída (curta).
    pub fn pular(&mut self) {
        if self.saida_em.is_none() && self.cobrindo() {
            self.saida_em = Some(self.tempo().max(0.0));
            if self.inicio.is_none() {
                self.inicio = Some(Instant::now());
            }
        }
    }

    pub fn pulou(&self) -> bool {
        self.saida_em.is_some()
    }

    /// Anda o relógio: começa quando a textura chegou, ou depois de `ESPERA_MAX`.
    /// Devolve `true` no quadro em que o relógio começa (é quando o som toca).
    pub fn andar(&mut self, textura_pronta: bool) -> bool {
        if !self.ligada || self.inicio.is_some() || self.video.is_some() {
            return false;
        }
        let esperou = self.criada.elapsed().as_secs_f32();
        if textura_pronta || esperou >= ESPERA_MAX {
            self.sem_textura = !textura_pronta;
            self.inicio = Some(Instant::now());
            self.som_tocado = true;
            return true;
        }
        false
    }

    /// Desenha por cima de tudo. `camadas`: as vagas das três camadas na textura.
    pub fn desenhar(&self, list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, w: f32, h: f32, camadas: Option<[i32; 3]>) {
        if !self.ativa() {
            return;
        }
        if self.video.is_some() {
            let fica = 1.0 - suave(entre(self.tempo(), self.comeco_da_saida(), self.fim()));
            list.cores_exatas(|list| {
                list.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.0, fica], 0.0);
                if self.inicio.is_some() { list.media(0.0, 0.0, w, h, fica, 0.5, 0.0); }
            });
            return;
        }
        if self.xbox {
            list.cores_exatas(|list| self.desenhar_esfera(list, atlas, fonts, w, h, camadas));
            return;
        }
        let t = self.tempo();
        // A saída: 0 antes, 1 no fim.
        let saida = suave(entre(t, self.comeco_da_saida(), self.fim()));
        list.cores_exatas(|list| crate::matrix_intro::desenha(list, atlas, fonts, w, h, t, saida));
    }
}

impl Abertura {
    fn desenhar_esfera(&self, list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, w: f32, h: f32, camadas: Option<[i32; 3]>) {
        const VERDE: [f32; 3] = [0.30, 0.95, 0.28];
        let verde = |a: f32| [VERDE[0], VERDE[1], VERDE[2], a.clamp(0.0, 1.0)];
        let branco = |a: f32| [0.93, 1.0, 0.92, a.clamp(0.0, 1.0)];
        let t = self.tempo();
        let s = h / 1080.0;
        let saida = suave(entre(t, self.comeco_da_saida(), self.fim()));
        list.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.0, 1.0 - suave(saida * 1.15)], 0.0);
        if self.inicio.is_none() {
            return;
        }
        let marca = list.mark();
        let (cx, cy) = (w * 0.5, h * 0.44);
        let raio = h * 0.17;

        let nasce = suave(entre(t, 0.30, 1.20));
        let corpo = suave(entre(t, 0.90, 2.00));
        let depois = (t - X_ACENDE).max(0.0);
        let aceso = if t < X_ACENDE { 0.0 } else { suave(depois / 0.22) };
        let clarao = if t < X_ACENDE { 0.0 } else { (-depois * 3.2).exp() };
        let respira = 0.5 + 0.5 * (t * 2.1).sin();

        // O verde que enche o escuro em volta, e o ponto de luz de onde tudo sai.
        list.glow(cx, cy, raio * (2.0 + 3.6 * corpo), raio * (1.6 + 2.6 * corpo), verde(0.10 * nasce + 0.10 * aceso + 0.22 * clarao));
        let ponto = nasce * (1.0 - suave(entre(t, 1.15, 1.9)));
        if ponto > 0.0 {
            list.glow(cx, cy, (120.0 + 60.0 * respira) * s, (120.0 + 60.0 * respira) * s, verde(0.55 * ponto));
            list.glow(cx, cy, 420.0 * s * nasce, 5.0 * s, branco(0.75 * ponto));
            list.glow(cx, cy, 26.0 * s, 26.0 * s, branco(ponto));
        }

        // A esfera, numa quad com folga para o halo (o raio é metade dela).
        if corpo > 0.0 {
            let d = raio * (4.0 + 0.24 * (1.0 - corpo));
            let [a, b, _] = camadas.filter(|_| !self.sem_textura).unwrap_or([-1; 3]);
            list.push(Quad {
                rect: [cx - d * 0.5, cy - d * 0.5, d, d],
                // Corpo, luz de dentro, por onde anda a luz da borda, opacidade.
                fill: [corpo, aceso * (0.92 + 0.08 * respira) + clarao * 0.8, entre(t, 0.90, 3.4) * 5.2 - 2.2, 1.0],
                border: [a as f32, b as f32, 0.0, 0.0],
                params: [0.0, 0.0, -2.0, 0.0],
                uv: [0.0; 4],
            });
        }

        // Ao acender: o clarão, o risco de luz de lado a lado e a onda que se abre.
        if aceso > 0.0 {
            list.glow(cx, cy, raio * 4.6, raio * 4.6, verde(0.60 * clarao));
            list.glow(cx, cy, raio * 1.7, raio * 1.7, branco(0.85 * clarao * clarao));
            list.glow(cx, cy, w * (0.30 + 0.25 * (1.0 - clarao)), 9.0 * s, branco(0.9 * clarao));
            for (atraso, forca) in [(0.0, 0.55), (0.14, 0.30)] {
                let o = entre(t, X_ACENDE + atraso, X_ACENDE + atraso + 1.1);
                if o > 0.0 && o < 1.0 {
                    let r = raio * (1.0 + 5.0 * (1.0 - (1.0 - o).powi(3)));
                    let a = forca * (1.0 - o) * (1.0 - o);
                    for (f, k) in [(8.0, 0.25), (3.0, 0.6), (0.0, 1.0)] {
                        let r = r + f * s;
                        list.bordered(cx - r, cy - r, r * 2.0, r * 2.0, verde(0.0), verde(a * k), (2.0 + f) * s, r);
                    }
                }
            }
        }

        let palavra = entre(t, 2.60, 3.20);
        if palavra > 0.0 {
            let fonte = atlas.font(fonts.settings_title);
            let espaco = fonte.line_height * (0.62 - 0.17 * suave(palavra));
            let letras: Vec<char> = NOME.chars().collect();
            let largura: f32 = letras.iter().map(|&c| fonte.glyph(c).advance).sum::<f32>() + espaco * (letras.len() - 1) as f32;
            let mut x = cx - largura * 0.5;
            for ch in letras {
                list.text(fonte, x, cy + raio * 1.75, &ch.to_string(), [1.0, 1.0, 1.0, suave(palavra)]);
                x += fonte.glyph(ch).advance + espaco;
            }
        }

        if saida > 0.0 {
            list.scale_from(marca, cx, cy, 1.0 + 0.9 * saida * saida);
            list.shift_fade(marca, 0.0, 0.0, (1.0 - saida * 2.4).max(0.0));
            let meio = (saida * std::f32::consts::PI).sin();
            list.glow(cx, cy, w * (0.3 + 0.9 * saida), h * (0.3 + 0.9 * saida), verde(0.30 * meio));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_roteiro_esta_em_ordem() {
        assert!(SAIDA < DURACAO && DURACAO < X_DURACAO);
        assert_eq!(crate::matrix_som::intro().len(), (48_000.0 * DURACAO) as usize, "o som acompanha a animação");
        assert!(X_ACENDE < X_SAIDA && X_SAIDA < X_DURACAO);
        assert_eq!(crate::sound::render_abertura_xbox().len(), (48_000.0 * X_DURACAO) as usize);
        let a = Abertura::congelada(X_SAIDA - 0.1).do_xbox(true);
        assert!(a.cobrindo(), "no tema Xbox a saída é mais tarde");
    }

    #[test]
    fn a_intro_de_fora_manda_no_tempo_e_um_video_ruim_da_lugar_a_desenhada() {
        let nova = |so| Abertura::nova(true).do_xbox(true).com_video(Some("intro.mp4".into()), so, None);
        let mut a = nova(false);
        assert!(a.cobrindo() && a.video().is_some() && !a.andar(true), "o som desenhado não toca");
        a.video_andou(true, false, false);
        assert!(a.cobrindo() && a.volume() == 1.0);
        a.video_andou(true, false, true);
        assert!(!a.cobrindo() && a.ativa(), "acabou o vídeo: a saída");
        let mut a = nova(false);
        a.video_andou(false, true, false);
        assert!(a.video().is_none() && a.cobrindo() && a.andar(true), "não abriu: a esfera");
        let mut a = nova(true);
        a.video_andou(false, true, false);
        assert!(!a.ativa());
        // Com um corte, ele sai antes do fim do vídeo.
        let mut a = Abertura::nova(true).com_video(Some("intro.mp4".into()), true, Some(0.0));
        a.video_andou(true, false, false);
        assert!(!a.pulou());
        a.video_andou(true, false, false);
        assert!(a.pulou());
        assert!(Abertura::nova(false).com_video(Some("intro.mp4".into()), true, None).video().is_none());
    }

    #[test]
    fn desligada_nao_aparece_e_pular_encurta() {
        let a = Abertura::nova(false);
        assert!(!a.ativa());
        let mut a = Abertura::nova(true);
        assert!(a.ativa() && a.cobrindo(), "antes da textura já cobre a tela");
        assert!(a.andar(true), "textura pronta: o relógio começa e o som toca");
        assert!(!a.andar(true), "começa uma vez só");
        a.pular();
        assert!(a.pulou() && !a.cobrindo(), "pulou: a tela inicial já responde");
        assert!(a.fim() <= SAIDA_PULANDO + 0.05);
    }
}
