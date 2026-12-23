//! A abertura do Tungsten: o filamento corre pelo W, o W inteiro vira brasa e a tela inicial
//! surge por trás.
//!
//! O ROTEIRO (segundos, o som em `sound::render_abertura` segue o mesmo relógio):
//!
//! | tempo       | o que acontece                                                   |
//! |-------------|------------------------------------------------------------------|
//! | 0,00 – 0,60 | escuro; uma faísca pisca onde o filamento começa (esquentando)   |
//! | 0,60 – 1,45 | o filamento acende em brasa pelo W, com a ponta branca e faíscas |
//! | 1,35 – 1,90 | o W enche de brasa; 1,40 é o impacto grave do som              |
//! | 1,55 – 2,30 | um reflexo atravessa o W                                         |
//! | 1,85 – 2,45 | T U N G S T E N, letra por letra                                 |
//! | 2,80 – 3,40 | tudo cresce um pouco e some; a tela inicial aparece por trás     |
//!
//! O QUE ELA NÃO FAZ: segurar a abertura. A biblioteca carrega e desenha por baixo
//! desde o primeiro quadro; a abertura é só o que fica por cima. Qualquer botão pula
//! para a saída. A textura (três camadas de 1024x640, ver `console_art::BOOT_KEYS`)
//! sobe em segundo plano depois do primeiro quadro; o relógio só anda quando ela
//! chega (ou depois de `ESPERA_MAX`, e aí a abertura vem sem o W).
//!
//! POR QUE UMA TEXTURA COM "ORDEM": o desenho só faz retângulos alinhados, e o W é
//! feito de diagonais. A terceira camada guarda, em cada pixel, em que ponto do
//! filamento (0 a 1) ele acende; o shader (modo -1) acende tudo o que está abaixo
//! do progresso. Assim a brasa corre pelo W numa única quad.
//!
//! NO TEMA XBOX o roteiro é outro (`desenhar_esfera`, som em `sound::render_abertura_xbox`): no
//! estilo da do Series X|S, com a esfera que surge do escuro e acende por dentro. A marca
//! gravada nela é o W do Tungsten, e não a da Microsoft; a esfera é conta do shader (modo -2).
//!
//! | tempo       | o que acontece                                                   |
//! |-------------|------------------------------------------------------------------|
//! | 0,30 – 1,20 | um ponto de luz verde nasce no meio do preto e respira           |
//! | 0,90 – 2,00 | a esfera surge, com a luz dando a volta na borda dela            |
//! | 2,00        | ela acende por dentro: o clarão, a onda de luz e o grave do som  |
//! | 2,60 – 3,20 | T U N G S T E N                                                  |
//! | 3,90 – 4,70 | a câmera atravessa a luz e o Início aparece por trás             |
use std::time::Instant;

use crate::layout::{Fonts, Quad, QuadList};
use crate::text::Atlas;

pub const FAISCA: f32 = 0.25;
pub const IGNICAO: f32 = 0.60;
pub const IGNICAO_FIM: f32 = 1.45;
pub const METAL: f32 = 1.35;
pub const BATIDA: f32 = 1.40;
pub const REFLEXO: f32 = 1.55;
pub const PALAVRA: f32 = 1.85;
pub const SAIDA: f32 = 2.80;
pub const DURACAO: f32 = 3.40;
/// Os tempos da abertura do tema Xbox.
pub const X_ACENDE: f32 = 2.0;
pub const X_SAIDA: f32 = 3.9;
pub const X_DURACAO: f32 = 4.7;
/// Pulando, a saída é mais curta.
const SAIDA_PULANDO: f32 = 0.32;
/// Quanto esperar a textura antes de seguir sem o W.
const ESPERA_MAX: f32 = 0.6;
pub const NOME: &str = "TUNGSTEN";

/// O filamento na textura (0..1), e onde cada canto cai no comprimento dele.
/// Saem de `assets/console/fonte-icone/abertura_camadas.py`.
const CAMINHO: [(f32, f32); 5] = [(0.2133, 0.1666), (0.353, 0.8071), (0.5, 0.3554), (0.647, 0.8071), (0.7867, 0.1666)];
const ACUM: [f32; 5] = [0.0, 0.2856, 0.5, 0.7144, 1.0];

/// O ponto do filamento no progresso `p` (0..1), em coordenadas da textura.
pub fn ponto(p: f32) -> (f32, f32) {
    let p = p.clamp(0.0, 1.0);
    let i = (1..ACUM.len()).find(|&i| p <= ACUM[i]).unwrap_or(ACUM.len() - 1);
    let f = (p - ACUM[i - 1]) / (ACUM[i] - ACUM[i - 1]).max(1e-6);
    let (a, b) = (CAMINHO[i - 1], CAMINHO[i]);
    // Nesta forma as pontas saem exatas (f = 0 e f = 1), sem resto de arredondamento.
    (a.0 * (1.0 - f) + b.0 * f, a.1 * (1.0 - f) + b.1 * f)
}

fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn entre(t: f32, de: f32, ate: f32) -> f32 {
    ((t - de) / (ate - de)).clamp(0.0, 1.0)
}

/// Um sorteio fixo por número: as faíscas caem sempre do mesmo jeito.
fn sorteio(k: u32, canal: u32) -> f32 {
    let mut x = k.wrapping_mul(0x9E37_79B9) ^ canal.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

/// O brilho da faísca antes de acender: pisca como um filamento esquentando.
fn esquentando(t: f32) -> f32 {
    const PASSOS: [f32; 7] = [0.0, 0.75, 0.12, 0.9, 0.3, 0.6, 1.0];
    if t < FAISCA {
        return 0.0;
    }
    let x = entre(t, FAISCA, IGNICAO) * (PASSOS.len() - 1) as f32;
    let i = (x as usize).min(PASSOS.len() - 2);
    let f = suave(x - i as f32);
    PASSOS[i] + (PASSOS[i + 1] - PASSOS[i]) * f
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

    /// A abertura do tema Xbox no lugar da do Tungsten.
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
        let s = h / 1080.0;
        // A saída: 0 antes, 1 no fim.
        let ini = self.comeco_da_saida();
        let saida = suave(entre(t, ini, self.fim()));
        // O fundo esconde a tela inicial até a saída.
        list.rect(0.0, 0.0, w, h, [0.010, 0.010, 0.013, 1.0 - saida], 0.0);
        if self.inicio.is_none() {
            return;
        }

        let marca = list.mark();
        let (cx, cy) = (w * 0.5, h * 0.43);
        let alt = h * 0.42;
        let larg = alt * (crate::console_art::BOOT_W as f32 / crate::console_art::BOOT_H as f32);
        let (x0, y0) = (cx - larg * 0.5, cy - alt * 0.5);
        let na_tela = |(u, v): (f32, f32)| (x0 + u * larg, y0 + v * alt);

        let calor_inicio = esquentando(t);
        let prog = suave(entre(t, IGNICAO, IGNICAO_FIM));
        let batida = if t >= BATIDA { (-(t - BATIDA) * 6.0).exp() } else { 0.0 };
        let calor = if t < IGNICAO { calor_inicio } else { 1.0 + 0.35 * batida };
        let metal = suave(entre(t, METAL, METAL + 0.55));
        let reflexo = -0.4 + 1.6 * entre(t, REFLEXO, REFLEXO + 0.75);

        // A luz quente atrás do W, mais forte na batida.
        let quente = if t < IGNICAO { calor_inicio * 0.25 } else { 0.35 + 0.25 * batida };
        list.glow(cx, cy, larg * 0.75, alt * 1.1, [1.0, 0.38, 0.08, 0.20 * quente]);

        // O W: metal, filamento e reflexo numa quad (modo -1 no shader).
        if let Some([a, b, c]) = camadas.filter(|_| !self.sem_textura) {
            list.push(Quad {
                rect: [x0, y0, larg, alt],
                fill: [if t < IGNICAO { 0.0 } else { prog + 0.002 }, metal, reflexo, 1.0],
                border: [a as f32, b as f32, c as f32, calor],
                params: [0.0, 0.0, -1.0, 0.0],
                uv: [0.0; 4],
            });
        }

        // A faísca do começo e a ponta acesa que corre pelo filamento.
        if t < IGNICAO {
            let (px, py) = na_tela(ponto(0.0));
            list.glow(px, py, 40.0 * s, 40.0 * s, [1.0, 0.55, 0.15, 0.9 * calor_inicio]);
            list.glow(px, py, 10.0 * s, 10.0 * s, [1.0, 0.95, 0.85, calor_inicio]);
        } else if t < IGNICAO_FIM + 0.12 {
            let some = 1.0 - entre(t, IGNICAO_FIM, IGNICAO_FIM + 0.12);
            let (px, py) = na_tela(ponto(prog));
            list.glow(px, py, 70.0 * s, 70.0 * s, [1.0, 0.5, 0.12, 0.55 * some]);
            list.glow(px, py, 16.0 * s, 16.0 * s, [1.0, 0.97, 0.9, some]);
        }

        // Faíscas: soltas pela ponta enquanto ela corre, caem e apagam.
        const FAISCAS: u32 = 22;
        const VIDA: f32 = 0.55;
        for k in 0..FAISCAS {
            let te = IGNICAO + (IGNICAO_FIM - IGNICAO) * (k as f32 + sorteio(k, 9) * 0.6) / FAISCAS as f32;
            let idade = t - te;
            if !(0.0..VIDA).contains(&idade) {
                continue;
            }
            let (px, py) = na_tela(ponto(suave(entre(te, IGNICAO, IGNICAO_FIM))));
            let vx = (sorteio(k, 1) - 0.5) * 1.3 * alt;
            let vy = -(0.25 + sorteio(k, 2) * 0.75) * alt;
            let x = px + vx * idade;
            let y = py + vy * idade + 0.5 * 2.6 * alt * idade * idade;
            let vida = 1.0 - idade / VIDA;
            let r = (3.0 + sorteio(k, 3) * 4.0) * s;
            list.glow(x, y, r * 3.0, r * 3.0, [1.0, 0.45, 0.1, 0.45 * vida]);
            list.glow(x, y, r, r, [1.0, 0.9, 0.7, vida]);
        }

        // T U N G S T E N, letra por letra, o espaço entre elas fechando.
        let fonte = atlas.font(fonts.settings_title);
        let palavra = entre(t, PALAVRA, PALAVRA + 0.6);
        if palavra > 0.0 {
            let espaco = fonte.line_height * (0.95 - 0.45 * suave(palavra));
            let letras: Vec<char> = NOME.chars().collect();
            let largura: f32 = letras.iter().map(|&c| fonte.glyph(c).advance).sum::<f32>() + espaco * (letras.len() - 1) as f32;
            let y = cy + alt * 0.58;
            let mut x = cx - largura * 0.5;
            for (i, ch) in letras.iter().enumerate() {
                let a = suave(entre(t, PALAVRA + i as f32 * 0.045, PALAVRA + i as f32 * 0.045 + 0.28));
                list.text(fonte, x, y, &ch.to_string(), [1.0, 0.93, 0.86, a]);
                x += fonte.glyph(*ch).advance + espaco;
            }
            // O traço embaixo, em brasa, abrindo do centro.
            let traco = suave(entre(t, PALAVRA + 0.2, PALAVRA + 0.7)) * largura * 0.32;
            list.rect(cx - traco * 0.5, y + fonte.line_height + 14.0 * s, traco, 2.0 * s, [1.0, 0.45, 0.1, 0.85], 1.0 * s);
        }

        // A saída: tudo cresce um pouco e some; um clarão quente abre por cima.
        if saida > 0.0 {
            // O W some antes do fundo: os dois juntos pela metade embolam com a tela inicial.
            list.scale_from(marca, cx, cy, 1.0 + 0.08 * saida);
            list.shift_fade(marca, 0.0, 0.0, (1.0 - saida * 1.8).max(0.0));
            let abre = 0.4 + 1.2 * saida;
            list.glow(cx, cy, w * abre, h * abre, [1.0, 0.45, 0.12, 0.18 * (1.0 - saida) * saida * 4.0]);
        }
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
    fn o_caminho_comeca_passa_pelo_pico_e_termina() {
        assert_eq!(ponto(0.0), CAMINHO[0]);
        assert_eq!(ponto(1.0), CAMINHO[4]);
        let (x, y) = ponto(0.5);
        assert!((x - 0.5).abs() < 1e-4 && (y - CAMINHO[2].1).abs() < 1e-4, "no meio, o pico do W");
        // Anda sem pular: pontos vizinhos ficam perto.
        let mut antes = ponto(0.0);
        for i in 1..=200 {
            let p = ponto(i as f32 / 200.0);
            assert!(((p.0 - antes.0).powi(2) + (p.1 - antes.1).powi(2)).sqrt() < 0.02);
            antes = p;
        }
    }

    #[test]
    fn o_roteiro_esta_em_ordem() {
        assert!(FAISCA < IGNICAO && IGNICAO < METAL && METAL < BATIDA && BATIDA < IGNICAO_FIM);
        assert!(IGNICAO_FIM < PALAVRA && PALAVRA < SAIDA && SAIDA < DURACAO);
        assert!((DURACAO - crate::sound::ABERTURA_S).abs() < 1e-6, "o som acompanha a animação");
        assert!(X_ACENDE < X_SAIDA && X_SAIDA < X_DURACAO);
        assert_eq!(crate::sound::render_abertura_xbox().len(), (48_000.0 * X_DURACAO) as usize);
        let a = Abertura::congelada(X_SAIDA - 0.1).do_xbox(true);
        assert!(a.cobrindo(), "no tema Xbox a saída é mais tarde");
    }

    #[test]
    fn a_faisca_pisca_e_acende() {
        assert_eq!(esquentando(0.0), 0.0);
        assert!((esquentando(IGNICAO) - 1.0).abs() < 1e-5);
        let amostras: Vec<f32> = (0..50).map(|i| esquentando(FAISCA + (IGNICAO - FAISCA) * i as f32 / 49.0)).collect();
        let desce = amostras.windows(2).any(|w| w[1] < w[0] - 0.05);
        assert!(desce, "pisca: apaga um pouco antes de acender");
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
