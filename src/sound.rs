//! O som da navegação.
//!
//! POR QUE UM MENU DE CONSOLE FAZ BARULHO: num sofá, a dois metros da tela, com
//! um controle na mão, o som é metade da confirmação de que o aparelho ouviu.
//! Sem ele a pessoa aperta duas vezes por dúvida. É a mesma razão de todo
//! console ter esse clique desde sempre, e não é enfeite.
//!
//! POR QUE XAUDIO2 E NÃO `PlaySound`: o `PlaySound` do winmm toca UM som por
//! vez, corta o anterior, e a chamada custa abrir o dispositivo toda vez. Um
//! clique cortando o outro durante uma rolagem rápida soa quebrado — que é
//! exatamente quando o som mais importa. O XAudio2 é o que os jogos usam para
//! isto: mistura várias vozes, tem latência de milissegundos e não faz nada
//! enquanto está calado.
//!
//! POR QUE OS SONS SÃO SINTETIZADOS E NÃO ARQUIVOS: um clique de interface é
//! meio segundo de uma onda com decaimento rápido. Gerá-lo custa cem linhas e
//! algumas centenas de microssegundos na abertura; embarcá-lo como arquivo
//! custaria arquivos no repositório, um formato para ler, e a impossibilidade
//! de ajustar o timbre sem abrir um editor. Aqui o timbre é um número.
//!
//! O QUE ISTO CUSTA EM REPOUSO, que é a pergunta que este projeto sempre faz: o
//! XAudio2 sobe uma thread de áudio própria que acorda em torno de dez
//! milissegundos. Com o motor parado ela não existe. Ver `Sound::silent`.

#![allow(dead_code)]

use windows::Win32::Media::Audio::XAudio2::*;
use windows::Win32::Media::Audio::{AudioCategory_GameEffects, WAVEFORMATEX, WAVE_FORMAT_PCM};

/// A taxa de amostragem. Quarenta e oito mil é o que a placa de som do Windows
/// usa por padrão; pedir outra coisa faria o sistema reamostrar à toa.
const RATE: u32 = 48_000;

/// Cada som que a interface sabe fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A seleção andou uma casa. É o som mais frequente de todos, então é o
    /// mais curto e o mais discreto — um que incomodasse na décima repetição
    /// estaria errado.
    Move,
    /// Confirmou. Um tom acima do de andar, para a diferença ser óbvia sem
    /// precisar de volume.
    Accept,
    /// Voltou. Um tom abaixo, que é a convenção de "desfazer" em todo lugar.
    Back,
    /// Abriu um jogo. O único com corpo, porque acontece uma vez.
    Launch,
}

impl Cue {
    /// Frequência inicial, decaimento e duração de cada som.
    ///
    /// A DESCIDA DE FREQUÊNCIA É O QUE FAZ SOAR COMO CLIQUE em vez de apito: um
    /// tom que cai rápido tem o ataque percussivo que o ouvido lê como toque.
    /// Tom fixo, por mais curto que seja, soa como aviso de erro.
    fn shape(self) -> (f32, f32, f32) {
        match self {
            // (Hz inicial, Hz final, segundos)
            Cue::Move => (1_180.0, 880.0, 0.035),
            Cue::Accept => (880.0, 1_460.0, 0.070),
            Cue::Back => (760.0, 430.0, 0.070),
            Cue::Launch => (420.0, 900.0, 0.180),
        }
    }

    fn all() -> [Cue; 4] {
        [Cue::Move, Cue::Accept, Cue::Back, Cue::Launch]
    }

    fn index(self) -> usize {
        match self {
            Cue::Move => 0,
            Cue::Accept => 1,
            Cue::Back => 2,
            Cue::Launch => 3,
        }
    }
}

/// Gera as amostras de um som, em PCM de 16 bits e um canal.
///
/// O ENVELOPE É UMA EXPONENCIAL, e o ataque tem dois milissegundos de subida.
/// Sem a subida a onda começa num degrau, e degrau em áudio é um estalo — o
/// mesmo defeito de um cabo mal encaixado. Dois milissegundos são inaudíveis
/// como ataque e suficientes para não estalar.
fn render(cue: Cue) -> Vec<i16> {
    let (from, to, seconds) = cue.shape();
    let total = (RATE as f32 * seconds) as usize;
    let attack = (RATE as f32 * 0.002) as usize;

    let mut out = Vec::with_capacity(total);
    let mut phase = 0.0f32;

    for index in 0..total {
        let t = index as f32 / total as f32;

        // A frequência desce (ou sobe) de forma exponencial, que é como o
        // ouvido percebe altura — linearmente soaria como uma sirene.
        let hz = from * (to / from).powf(t);
        phase += hz / RATE as f32;
        if phase >= 1.0 {
            phase -= 1.0;
        }

        /* O TIMBRE É UMA SENOIDE COM UM POUCO DA OITAVA ACIMA. A senoide pura
         * soa mole numa televisão, que é onde isto vai tocar; a oitava dá o
         * brilho que atravessa o alto-falante de painel sem precisar de
         * volume. */
        let wave = (phase * std::f32::consts::TAU).sin()
            + 0.28 * (phase * 2.0 * std::f32::consts::TAU).sin();

        let envelope = if index < attack {
            index as f32 / attack as f32
        } else {
            (-6.0 * t).exp()
        };

        // Meia escala: o som de interface entra por baixo do que já estiver
        // tocando, e não por cima.
        let sample = wave * envelope * 0.32;
        out.push((sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
    }

    out
}

/* ------------------------------------------------------------------------ */
/* O som da abertura                                                         */
/* ------------------------------------------------------------------------ */

/// A duração do som da abertura, em segundos: acompanha `abertura::DURACAO`.
pub const ABERTURA_S: f32 = 3.4;

/// O som da abertura do Tungsten, sincronizado com a animação (ver `abertura.rs`):
///
/// - 0 a 1,4 s: o zumbido elétrico de um filamento recebendo corrente (60 Hz e
///   harmônicos), crescendo; depois fica baixinho até a saída;
/// - 0,6 a 1,45 s: o chiado da brasa correndo pelo W (ruído filtrado, baixo);
/// - 1,40 s: o impacto do metal, grave e seco: um "tum" que cai de 70 para 38 Hz,
///   sem ressonância nem nota (o sino de antes foi recusado: nada de tom tocando no fim);
/// - 2,8 s ao fim: um sopro de ar que acompanha a tela inicial aparecendo.
///
/// Gerado numa thread na abertura do processo (custa alguns milissegundos), nunca
/// no caminho do primeiro quadro.
pub fn render_abertura() -> Vec<i16> {
    use std::f32::consts::TAU;
    let total = (RATE as f32 * ABERTURA_S) as usize;
    let mut out = Vec::with_capacity(total);
    let rate = RATE as f32;
    // Ruído determinístico (sem depender de sorteio do sistema).
    let mut semente = 0x2600_7400u32;
    let mut ruido = move || {
        semente ^= semente << 13;
        semente ^= semente >> 17;
        semente ^= semente << 5;
        semente as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let (mut lp1, mut lp2) = (0.0f32, 0.0f32);
    let batida = 1.40f32;
    let saida = 2.80f32;
    let mut fase_tum = 0.0f32;
    let (mut ar1, mut ar2) = (0.0f32, 0.0f32);
    let mut grave = 0.0f32;
    for n in 0..total {
        let t = n as f32 / rate;
        let mut v = 0.0f32;
        // Zumbido: sobe até a batida, baixa para um fio e some na saída.
        let sobe = (t / 1.3).min(1.0).powf(1.6);
        let baixa = 1.0 - 0.75 * ((t - batida) / 0.4).clamp(0.0, 1.0);
        let some = 1.0 - ((t - saida) / 0.5).clamp(0.0, 1.0);
        let hum_env = sobe * baixa * some;
        let hum = (TAU * 60.0 * t).sin() * 0.55 + (TAU * 120.0 * t).sin() * 0.35 + (TAU * 180.0 * t).sin() * 0.12;
        v += hum * hum_env * 0.16;
        // Chiado da brasa.
        let chiado_env = ((t - 0.6) / 0.08).clamp(0.0, 1.0) * (1.0 - ((t - 1.45) / 0.12).clamp(0.0, 1.0));
        let r = ruido();
        lp1 += (r - lp1) * 0.35;
        lp2 += (lp1 - lp2) * 0.35;
        let crepita = if ruido() > 0.995 { ruido() * 3.0 } else { 0.0 };
        v += ((lp1 - lp2) * 2.2 + crepita * 0.25) * chiado_env * 0.10;
        // O impacto: um "tum" grave que cai de tom, mais um estalo abafado de ruído.
        if t >= batida {
            let tb = t - batida;
            let ataque = (tb / 0.003).min(1.0);
            let hz = 38.0 + 32.0 * (-tb * 18.0).exp();
            fase_tum += hz / rate;
            v += (TAU * fase_tum).sin() * (-tb * 6.5).exp() * ataque * 0.55;
            grave += (ruido() - grave) * 0.04;
            v += grave * (-tb * 30.0).exp() * ataque * 1.6;
        }
        // O sopro da saída: ar filtrado que sobe e some com a tela.
        if t >= saida {
            let ts = (t - saida) / (ABERTURA_S - saida);
            let env = (ts * std::f32::consts::PI).sin().max(0.0);
            ar1 += (ruido() - ar1) * 0.12;
            ar2 += (ar1 - ar2) * 0.12;
            v += ar2 * env * 0.35;
        }
        // Começa e termina no zero (ver os testes: degrau é estalo).
        let borda = (t / 0.01).min(1.0) * ((ABERTURA_S - t) / 0.05).clamp(0.0, 1.0);
        out.push(((v * borda).clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
    }
    out
}

/// O som da abertura do tema Xbox, no relógio de `abertura::desenhar_esfera`: um sopro que se
/// aproxima e sobe com a esfera; aos 2 s ela acende, com um grave fundo e um acorde macio que
/// abre e se desfaz; e o ar da passagem para o Início. Tudo síntese, nada gravado do console.
pub fn render_abertura_xbox() -> Vec<i16> {
    use std::f32::consts::{PI, TAU};
    use crate::abertura::{X_ACENDE, X_DURACAO, X_SAIDA};
    let rate = RATE as f32;
    let total = (rate * X_DURACAO) as usize;
    let mut semente = 0x1b07_c107u32;
    let mut ruido = move || {
        semente ^= semente << 13;
        semente ^= semente >> 17;
        semente ^= semente << 5;
        semente as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    // Ré aberto: a quinta e a nona, sem terça. Cada voz são dois senos um nada desafinados.
    const VOZES: [(f32, f32); 6] = [(73.42, 0.34), (110.0, 0.24), (146.83, 0.22), (220.0, 0.15), (329.63, 0.09), (440.0, 0.05)];
    let mut fases = [[0.0f32; 2]; VOZES.len()];
    let (mut sub, mut baixo, mut banda) = (0.0f32, 0.0f32, 0.0f32);
    let (mut ar1, mut ar2) = (0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(total);
    for n in 0..total {
        let t = n as f32 / rate;
        let mut v = 0.0f32;
        // O sopro: ruído numa banda que sobe de 180 a 1500 Hz, cada vez mais perto.
        let perto = ((t - 0.25) / (X_ACENDE - 0.25)).clamp(0.0, 1.0);
        let corta = 1.0 - ((t - X_ACENDE) / 0.35).clamp(0.0, 1.0);
        let f = 2.0 * (PI * (180.0 + 1320.0 * perto * perto) / rate).sin();
        baixo += f * banda;
        let alto = ruido() - baixo - 0.55 * banda;
        banda += f * alto;
        v += banda * perto.powf(2.2) * corta * 0.20;
        // O grave que cresce por baixo, e cai de tom quando ela acende.
        let hz = if t < X_ACENDE { 41.0 + 14.0 * perto } else { 36.0 + 30.0 * (-(t - X_ACENDE) * 9.0).exp() };
        sub = (sub + hz / rate).fract();
        let env = if t < X_ACENDE { perto.powf(1.5) * 0.22 } else { 0.22 + 0.40 * ((t - X_ACENDE) / 0.02).min(1.0) * (-(t - X_ACENDE) * 2.4).exp() };
        let some = 1.0 - ((t - 3.0) / 1.4).clamp(0.0, 1.0);
        v += (TAU * sub).sin() * env * some;
        // O acorde.
        if t >= X_ACENDE {
            let ta = t - X_ACENDE;
            for (k, (hz, forca)) in VOZES.into_iter().enumerate() {
                let entra = (ta / (0.05 + 0.10 * k as f32)).min(1.0);
                let cai = (-ta * (0.75 + 0.22 * k as f32)).exp();
                for (d, fase) in [0.9985f32, 1.0015].into_iter().zip(&mut fases[k]) {
                    *fase = (*fase + hz * d / rate).fract();
                    v += (TAU * *fase).sin() * forca * 0.5 * entra * entra * cai * 0.62;
                }
            }
        }
        if t >= X_SAIDA {
            let ts = (t - X_SAIDA) / (X_DURACAO - X_SAIDA);
            ar1 += (ruido() - ar1) * 0.10;
            ar2 += (ar1 - ar2) * 0.10;
            v += ar2 * (ts * PI).sin().max(0.0) * 0.45;
        }
        let borda = (t / 0.01).min(1.0) * ((X_DURACAO - t) / 0.25).clamp(0.0, 1.0);
        out.push(((v * borda * 0.85).tanh() * i16::MAX as f32) as i16);
    }
    out
}

/* ------------------------------------------------------------------------ */
/* Os sons do PS5ish                                                         */
/* ------------------------------------------------------------------------ */

/// Os dois sons de interface do tema PS5ish (a pasta `audio` dele), os arquivos originais.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoTema {
    /// `navigation.wav`: o Playnite toca a cada vez que o foco muda de lugar.
    Navegar,
    /// `activation.wav`: quando um botão de ligar e desligar muda (o "todos os jogos").
    Ativar,
}

const NAVEGAR_WAV: &[u8] = include_bytes!("../assets/temas/ps5ish/sons/navigation.wav");
const ATIVAR_WAV: &[u8] = include_bytes!("../assets/temas/ps5ish/sons/activation.wav");

impl DoTema {
    fn wav(self) -> &'static [u8] {
        match self {
            DoTema::Navegar => NAVEGAR_WAV,
            DoTema::Ativar => ATIVAR_WAV,
        }
    }
}

/// Os canais do SDL_mixer, que é o que o Playnite usa (`MIX_CHANNELS`).
const CANAIS_DO_TEMA: usize = 8;
/// `InterfaceVolume` e `BackgroundVolume` de fábrica do Playnite (`FullscreenSettings`).
pub const VOLUME_DA_INTERFACE: f32 = 0.5;
pub const VOLUME_DA_MUSICA: f32 = 0.3;

/// O volume como o Playnite o entrega ao SDL_mixer (`AudioEngine.GetVolume`): ao quadrado
/// e arredondado para cima nos 128 passos do mixer.
pub fn volume_do_playnite(v: f32) -> f32 {
    (128.0 * v * v).ceil() / 128.0
}

/// O formato e as amostras de um WAV PCM (os blocos `fmt ` e `data`).
fn ler_wav(bytes: &'static [u8]) -> Option<(WAVEFORMATEX, &'static [u8])> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let (mut formato, mut dados) = (None, None);
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let tam = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().ok()?) as usize;
        let corpo = bytes.get(i + 8..(i + 8 + tam).min(bytes.len()))?;
        match id {
            b"fmt " if corpo.len() >= 16 => {
                let u16_em = |k: usize| u16::from_le_bytes([corpo[k], corpo[k + 1]]);
                let u32_em = |k: usize| u32::from_le_bytes([corpo[k], corpo[k + 1], corpo[k + 2], corpo[k + 3]]);
                if u16_em(0) != WAVE_FORMAT_PCM as u16 {
                    return None;
                }
                formato = Some(WAVEFORMATEX {
                    wFormatTag: WAVE_FORMAT_PCM as u16,
                    nChannels: u16_em(2),
                    nSamplesPerSec: u32_em(4),
                    nAvgBytesPerSec: u32_em(8),
                    nBlockAlign: u16_em(12),
                    wBitsPerSample: u16_em(14),
                    cbSize: 0,
                });
            }
            b"data" => dados = Some(corpo),
            _ => {}
        }
        i += 8 + tam + (tam & 1);
    }
    Some((formato?, dados?))
}

pub struct Sound {
    engine: IXAudio2,
    // A voz principal precisa viver enquanto o motor viver; soltá-la cala tudo.
    _master: IXAudio2MasteringVoice,
    /// Uma voz por som, já com o formato certo.
    voices: Vec<IXAudio2SourceVoice>,
    /// As amostras. Elas têm que viver enquanto a voz puder tocá-las, porque o
    /// XAudio2 guarda o PONTEIRO e não uma cópia.
    samples: Vec<Vec<i16>>,
    /// A voz das amostras de fora (o som da abertura).
    livre: Option<IXAudio2SourceVoice>,
    /// Os canais dos sons do PS5ish (ver `DoTema`).
    tema: Vec<IXAudio2SourceVoice>,
    /// Os do console (`sons_xbox.rs`): dois canais, 48 kHz, um por cima do outro.
    console: Vec<IXAudio2SourceVoice>,
    enabled: bool,
    /// Os sons do pacote do tema (ver `pacote_tema.rs`), no lugar dos da casa.
    proprios: [Option<&'static [i16]>; 4],
}

impl Sound {
    /// Liga o motor de áudio, ou `None` quando não há saída.
    ///
    /// Não ter som não é erro: uma máquina sem placa de som, ou com o
    /// dispositivo ocupado, continua abrindo o menu igual. O que não pode é
    /// impedir o programa de abrir.
    pub fn new() -> Option<Self> {
        unsafe {
            let mut engine: Option<IXAudio2> = None;
            /* A VERSÃO PEDIDA É A DO WINDOWS 10, que é o que garante o
             * `xaudio2_9` embutido no sistema. Sem o número, a criação escolhe
             * uma versão antiga que pode não existir na máquina. */
            const NTDDI_WIN10: u32 = 0x0A000000;
            XAudio2CreateWithVersionInfo(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR, NTDDI_WIN10)
                .ok()?;
            let engine = engine?;

            let mut master: Option<IXAudio2MasteringVoice> = None;
            engine
                .CreateMasteringVoice(
                    &mut master,
                    0,
                    0,
                    0,
                    None,
                    None,
                    AudioCategory_GameEffects,
                )
                .ok()?;
            let master = master?;

            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };

            let mut samples = Vec::new();
            let mut voices = Vec::new();
            for cue in Cue::all() {
                samples.push(render(cue));

                let mut voice: Option<IXAudio2SourceVoice> = None;
                engine
                    .CreateSourceVoice(&mut voice, &format, 0, 2.0, None, None, None)
                    .ok()?;
                let voice = voice?;
                voice.Start(0, XAUDIO2_COMMIT_NOW).ok()?;
                voices.push(voice);
            }

            let mut livre: Option<IXAudio2SourceVoice> = None;
            let livre = engine
                .CreateSourceVoice(&mut livre, &format, 0, 2.0, None, None, None)
                .ok()
                .and(livre)
                .filter(|v| v.Start(0, XAUDIO2_COMMIT_NOW).is_ok());

            // Os do tema: os dois WAV têm o mesmo formato (o teste confere), então os canais servem a ambos.
            let mut tema = Vec::new();
            if let Some((formato, _)) = ler_wav(NAVEGAR_WAV) {
                for _ in 0..CANAIS_DO_TEMA {
                    let mut voz: Option<IXAudio2SourceVoice> = None;
                    let ok = engine.CreateSourceVoice(&mut voz, &formato, 0, 2.0, None, None, None).is_ok();
                    if let Some(voz) = voz.filter(|_| ok) {
                        let _ = voz.SetVolume(volume_do_playnite(VOLUME_DA_INTERFACE), XAUDIO2_COMMIT_NOW);
                        if voz.Start(0, XAUDIO2_COMMIT_NOW).is_ok() { tema.push(voz); }
                    }
                }
            }

            let estereo = WAVEFORMATEX { nChannels: 2, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, ..format };
            let mut console = Vec::new();
            for _ in 0..CANAIS_DO_TEMA {
                let mut voz: Option<IXAudio2SourceVoice> = None;
                let ok = engine.CreateSourceVoice(&mut voz, &estereo, 0, 2.0, None, None, None).is_ok();
                if let Some(voz) = voz.filter(|_| ok) {
                    if voz.Start(0, XAUDIO2_COMMIT_NOW).is_ok() { console.push(voz); }
                }
            }

            Some(Self {
                engine,
                _master: master,
                voices,
                samples,
                livre,
                tema,
                console,
                enabled: true,
                proprios: [None; 4],
            })
        }
    }

    /// Troca os sons da interface pelos do pacote do tema (`None` volta aos da casa). Ficam na
    /// memória até o fim: o XAudio2 guarda o ponteiro, e a troca só acontece à mão.
    pub fn usar_proprios(&mut self, sons: [Option<Vec<i16>>; 4]) {
        self.proprios = sons.map(|s| s.map(|s| &*Box::leak(s.into_boxed_slice())));
    }

    pub fn tem_proprios(&self) -> bool {
        self.proprios.iter().any(Option::is_some)
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Liga e desliga o som.
    ///
    /// DESLIGAR PARA O MOTOR DE VERDADE, e não só baixa o volume. Um motor
    /// tocando em silêncio continua com a thread de áudio acordando dez vezes
    /// por segundo, e este programa mede o próprio repouso — som desligado tem
    /// que custar zero, não "quase zero".
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.enabled {
            return;
        }
        self.enabled = on;
        unsafe {
            if on {
                let _ = self.engine.StartEngine();
            } else {
                self.engine.StopEngine();
            }
        }
    }

    /// Toca um som. Não espera nada e nunca falha de forma visível.
    ///
    /// SEM FILA E SEM CORTE: cada som tem a própria voz, então dois seguidos se
    /// sobrepõem em vez de um matar o outro. Numa rolagem rápida é a diferença
    /// entre um chiado contínuo e uma sequência de cliques.
    pub fn play(&self, cue: Cue) {
        if !self.enabled {
            return;
        }
        let index = cue.index();
        let Some(voice) = self.voices.get(index) else {
            return;
        };
        let Some(samples) = self.proprios[index].or(self.samples.get(index).map(Vec::as_slice)) else {
            return;
        };

        unsafe {
            /* `FlushSourceBuffers` antes de enfileirar: sem isso, apertar o
             * direcional depressa empilha dezenas de cópias do mesmo clique e
             * elas tocam todas, uma atrás da outra, muito depois de a pessoa ter
             * parado. O som tem que acompanhar o dedo, não a fila. */
            let _ = voice.FlushSourceBuffers();
            let buffer = XAUDIO2_BUFFER {
                Flags: XAUDIO2_END_OF_STREAM,
                AudioBytes: (samples.len() * 2) as u32,
                pAudioData: samples.as_ptr() as *const u8,
                PlayBegin: 0,
                PlayLength: 0,
                LoopBegin: 0,
                LoopLength: 0,
                LoopCount: 0,
                pContext: std::ptr::null_mut(),
            };
            let _ = voice.SubmitSourceBuffer(&buffer, None);
        }
    }
}

impl Sound {
    /// Toca amostras de fora (16 bits, um canal, 48 kHz). `'static` porque o XAudio2
    /// guarda o ponteiro, não uma cópia.
    pub fn play_pcm(&self, samples: &'static [i16]) {
        if !self.enabled || samples.is_empty() {
            return;
        }
        let Some(voice) = &self.livre else { return };
        unsafe {
            let _ = voice.FlushSourceBuffers();
            let buffer = XAUDIO2_BUFFER {
                Flags: XAUDIO2_END_OF_STREAM,
                AudioBytes: (samples.len() * 2) as u32,
                pAudioData: samples.as_ptr() as *const u8,
                PlayBegin: 0,
                PlayLength: 0,
                LoopBegin: 0,
                LoopLength: 0,
                LoopCount: 0,
                pContext: std::ptr::null_mut(),
            };
            let _ = voice.SubmitSourceBuffer(&buffer, None);
        }
    }

    /// Toca um som do PS5ish como o Playnite: num canal livre, por cima do que já estiver
    /// tocando (`Mix_PlayChannel(-1, ...)`); com os oito ocupados, não toca.
    pub fn tocar_tema(&self, qual: DoTema) {
        if !self.enabled {
            return;
        }
        let Some((_, dados)) = ler_wav(qual.wav()) else { return };
        let livre = self.tema.iter().find(|voz| unsafe {
            let mut estado = XAUDIO2_VOICE_STATE::default();
            voz.GetState(&mut estado, XAUDIO2_VOICE_NOSAMPLESPLAYED);
            let fila = { estado.BuffersQueued };
            fila == 0
        });
        let Some(voz) = livre else { return };
        unsafe {
            let buffer = XAUDIO2_BUFFER {
                Flags: XAUDIO2_END_OF_STREAM,
                AudioBytes: dados.len() as u32,
                pAudioData: dados.as_ptr(),
                PlayBegin: 0,
                PlayLength: 0,
                LoopBegin: 0,
                LoopLength: 0,
                LoopCount: 0,
                pContext: std::ptr::null_mut(),
            };
            let _ = voz.SubmitSourceBuffer(&buffer, None);
        }
    }

    /// Toca um som do console, por cima dos que ainda soam. `false`: não há esse som neste PC.
    pub fn tocar_console(&self, qual: crate::sons_xbox::Som) -> bool {
        let Some((amostras, volume)) = crate::sons_xbox::amostras(qual) else { return false };
        self.tocar_amostras(amostras, volume);
        true
    }

    /// Toca amostras prontas (48 kHz, estéreo) numa das vozes do console.
    pub fn tocar_amostras(&self, amostras: &'static [i16], volume: f32) {
        if !self.enabled { return; }
        let livre = self.console.iter().find(|voz| unsafe {
            let mut estado = XAUDIO2_VOICE_STATE::default();
            voz.GetState(&mut estado, XAUDIO2_VOICE_NOSAMPLESPLAYED);
            let fila = { estado.BuffersQueued };
            fila == 0
        });
        // Com todos ocupados, este fica mudo: já há oito soando.
        let Some(voz) = livre else { return };
        unsafe {
            let buffer = XAUDIO2_BUFFER {
                Flags: XAUDIO2_END_OF_STREAM,
                AudioBytes: std::mem::size_of_val(amostras) as u32,
                pAudioData: amostras.as_ptr() as *const u8,
                ..Default::default()
            };
            let _ = voz.SetVolume(volume, XAUDIO2_COMMIT_NOW);
            let _ = voz.SubmitSourceBuffer(&buffer, None);
        }
    }

    /// Para o som de fora (a abertura pulada).
    pub fn stop_pcm(&self) {
        if let Some(voice) = &self.livre {
            unsafe {
                let _ = voice.FlushSourceBuffers();
            }
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // As vozes apontam para `samples`; pará-las antes de o vetor sair de
        // cena é o que garante que o motor não leia memória liberada.
        unsafe {
            for voice in self.voices.iter().chain(self.livre.iter()).chain(&self.tema).chain(&self.console) {
                voice.Stop(0, XAUDIO2_COMMIT_NOW).ok();
                let _ = voice.FlushSourceBuffers();
            }
            self.engine.StopEngine();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O som gerado tem que ter a duração pedida e caber na escala.
    #[test]
    fn a_forma_do_som_bate_com_o_pedido() {
        for cue in Cue::all() {
            let (_, _, seconds) = cue.shape();
            let samples = render(cue);
            let expected = (RATE as f32 * seconds) as usize;
            assert_eq!(samples.len(), expected, "{cue:?} com duração errada");
            assert!(!samples.is_empty());
        }
    }

    /// O COMEÇO TEM QUE SUBIR DO ZERO.
    ///
    /// Uma onda que começa no pico é um degrau, e degrau em áudio é estalo — o
    /// mesmo som de um cabo mal encaixado. É o defeito mais fácil de introduzir
    /// aqui e o mais difícil de atribuir depois, porque ele não aparece em
    /// nenhum número: aparece no alto-falante.
    #[test]
    fn nao_comeca_num_degrau() {
        for cue in Cue::all() {
            let samples = render(cue);
            let first = samples[0].unsigned_abs();
            let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(
                first * 20 < peak.max(1),
                "{cue:?} comeca em {first} com pico {peak}: isso estala"
            );
        }
    }

    #[test]
    fn os_sons_do_tema_saem_dos_arquivos_originais_no_mesmo_formato() {
        let (nav, dados_nav) = ler_wav(NAVEGAR_WAV).expect("navigation.wav");
        let (ati, dados_ati) = ler_wav(ATIVAR_WAV).expect("activation.wav");
        // Copiados para o mesmo formato: os canais do tema servem aos dois.
        for f in [nav, ati] {
            assert_eq!((f.nChannels, f.nSamplesPerSec, f.wBitsPerSample, f.nBlockAlign), (2, 44_100, 16, 4));
        }
        // 0,158 s e 0,673 s, como os arquivos do tema.
        assert_eq!(dados_nav.len() / 4, 6976);
        assert_eq!(dados_ati.len() / 4, 29_696);
        // O volume de fábrica do Playnite: 0,5 vira 32/128, e 0,3 vira 12/128.
        assert_eq!(volume_do_playnite(VOLUME_DA_INTERFACE), 0.25);
        assert_eq!(volume_do_playnite(VOLUME_DA_MUSICA), 12.0 / 128.0);
    }

    #[test]
    fn o_som_da_abertura_comeca_e_termina_no_zero_e_tem_a_batida() {
        let s = render_abertura();
        assert_eq!(s.len(), (RATE as f32 * ABERTURA_S) as usize);
        let pico = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(pico > 8000, "audível: pico {pico}");
        assert!(s[0].unsigned_abs() * 20 < pico && s[s.len() - 1].unsigned_abs() * 20 < pico, "sem estalo nas pontas");
        // O impacto (1,40 s) soa acima do zumbido.
        let em = |t: f32| (RATE as f32 * t) as usize;
        let antes = s[em(1.2)..em(1.38)].iter().map(|v| v.unsigned_abs()).max().unwrap();
        let depois = s[em(1.40)..em(1.5)].iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(depois > antes, "o impacto soa acima do zumbido ({depois} > {antes})");
        // Sem tom tocando no fim: o último meio segundo é bem mais baixo que o impacto.
        let fim = s[em(2.9)..].iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(fim * 3 < depois, "o fim é só o sopro ({fim} contra {depois})");
    }

    #[test]
    fn o_som_da_abertura_do_xbox_cresce_acende_e_some() {
        let s = render_abertura_xbox();
        let em = |t: f32| (RATE as f32 * t) as usize;
        let forca = |a: f32, b: f32| { let v = &s[em(a)..em(b)]; (v.iter().map(|x| (*x as f32).powi(2)).sum::<f32>() / v.len() as f32).sqrt() };
        assert!(forca(0.3, 0.8) < forca(1.4, 1.9) && forca(1.4, 1.9) < forca(2.05, 2.5), "{} {} {}", forca(0.3, 0.8), forca(1.4, 1.9), forca(2.05, 2.5));
        assert!(forca(4.4, 4.69) * 5.0 < forca(2.05, 2.5));
        let pico = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!((9000..31_500).contains(&pico), "audível e sem estourar: {pico}");
        // Degrau é estalo: nenhuma amostra pula longe da vizinha.
        assert!(s.windows(2).all(|p| (p[1] as i32 - p[0] as i32).abs() < 9000) && s[0] == 0);
    }

    /// Grava o som da abertura num WAV, para ouvir fora do app.
    /// `VITRINE_WAV=caminho.wav cargo test -- --ignored grava_o_som_da_abertura`.
    #[test]
    #[ignore]
    fn grava_o_som_da_abertura() {
        let caminho = std::env::var_os("VITRINE_WAV").expect("VITRINE_WAV");
        let s = if std::env::var_os("VITRINE_WAV_XBOX").is_some() { render_abertura_xbox() } else { render_abertura() };
        let dados = (s.len() * 2) as u32;
        let mut w = Vec::with_capacity(44 + dados as usize);
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + dados).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&RATE.to_le_bytes());
        w.extend_from_slice(&(RATE * 2).to_le_bytes());
        w.extend_from_slice(&2u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&dados.to_le_bytes());
        for v in s {
            w.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(caminho, w).unwrap();
    }

    /// E tem que terminar perto do zero, pelo mesmo motivo.
    #[test]
    fn termina_desaparecendo() {
        for cue in Cue::all() {
            let samples = render(cue);
            let last = samples[samples.len() - 1].unsigned_abs();
            let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(last * 4 < peak.max(1), "{cue:?} termina cortado em {last}");
        }
    }
}
