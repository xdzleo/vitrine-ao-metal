//! O som das chamadas do WhatsApp: microfone, alto-falante e o toque.
//!
//! O MOTOR DA CHAMADA FALA 16 kHz MONO, em quadros de 960 amostras (60 ms). O
//! aparelho fala a taxa e os canais dele. Dois fluxos do `cpal` (WASAPI) fazem a
//! ponte, como no exemplo de VoIP da `whatsapp-rust`:
//!
//!   microfone:    aparelho → mono → reamostra para 16 kHz → quadros de 960 → canal
//!   alto-falante: canal → reamostra para a taxa do aparelho → anel → aparelho
//!
//! O CALLBACK DE ÁUDIO NÃO ALOCA NEM ESPERA: só mistura para mono e empurra num
//! anel sem trava. Mandar para um canal de dentro do callback do WASAPI pode
//! travar a captura em silêncio. Cada `Stream` mora numa linha própria, que solta
//! o aparelho quando a chamada larga o canal.
//!
//! ECO: sem fone, o que sai da caixa volta pelo microfone. Um supressor simples
//! abaixa o microfone enquanto a caixa toca alto e a pessoa daqui não fala mais
//! alto que ela. Não é o cancelador do WebRTC, mas tira o eco do caso comum;
//! com fone de ouvido, nada disso entra em ação.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat, I24, U24};
use ringbuf::traits::{Consumer as _, Observer as _, Producer as _, Split as _};
use ringbuf::HeapRb;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const QUADRO: usize = 960;
const TAXA: u32 = 16_000;

type Resultado<T> = Result<T, String>;

/// O que a caixa tocou por último: o nível e quando, para o supressor de eco.
#[derive(Clone)]
pub struct Eco {
    inicio: Instant,
    /// (milissegundos desde `inicio`) << 16 | nível RMS.
    ultimo: Arc<AtomicU64>,
}

impl Default for Eco {
    fn default() -> Self {
        Self { inicio: Instant::now(), ultimo: Arc::default() }
    }
}

impl Eco {
    fn tocou(&self, rms: u16) {
        let ms = self.inicio.elapsed().as_millis() as u64;
        self.ultimo.store((ms << 16) | rms as u64, Ordering::Relaxed);
    }

    /// O nível da caixa nos últimos 400 ms (o eco chega com o atraso do aparelho).
    fn recente(&self) -> u16 {
        let v = self.ultimo.load(Ordering::Relaxed);
        let ms = self.inicio.elapsed().as_millis() as u64;
        if ms.saturating_sub(v >> 16) < 400 { (v & 0xffff) as u16 } else { 0 }
    }
}

fn rms(quadro: &[i16]) -> u16 {
    if quadro.is_empty() {
        return 0;
    }
    let soma: f64 = quadro.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (soma / quadro.len() as f64).sqrt().min(u16::MAX as f64) as u16
}

/// Abaixa o microfone quando o que ele ouve é, provavelmente, a caixa.
fn suprimir_eco(quadro: &mut [i16], caixa: u16) {
    if caixa < 300 {
        return;
    }
    let mic = rms(quadro);
    // Falando mais alto que a caixa: é a pessoa daqui, passa inteiro.
    if mic as u32 > caixa as u32 * 2 {
        return;
    }
    for s in quadro.iter_mut() {
        *s = (*s as i32 / 8) as i16;
    }
}

/// Reamostragem linear de `src` (em `de`) para `para`, guardando a posição fracionária
/// entre blocos para a emenda não estalar.
fn reamostrar(src: &[i16], de: u32, para: u32, pos: &mut f64, out: &mut Vec<i16>) {
    if src.is_empty() {
        return;
    }
    let passo = de as f64 / para as f64;
    let mut p = *pos;
    while p < src.len() as f64 {
        let i = p as usize;
        let frac = p - i as f64;
        let a = src[i] as f64;
        let b = if i + 1 < src.len() { src[i + 1] as f64 } else { a };
        out.push((a + (b - a) * frac).round() as i16);
        p += passo;
    }
    *pos = p - src.len() as f64;
}

/// O microfone padrão do Windows, em quadros de 960 amostras a 16 kHz.
/// Diagnóstico: uma fala (16 kHz mono) que vai para a chamada no lugar do microfone,
/// e a posição nela. Vazia, o microfone passa normal.
static FALA: std::sync::Mutex<Option<(Vec<i16>, usize)>> = std::sync::Mutex::new(None);

/// Toca `amostras` na chamada no lugar do microfone, até acabar (`--whatsapp-ligar`).
pub fn falar(amostras: Vec<i16>) {
    *FALA.lock().unwrap_or_else(|e| e.into_inner()) = Some((amostras, 0));
}

/// A fala de `falar` ainda está tocando.
pub fn falando() -> bool {
    FALA.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Troca o quadro do microfone pelo próximo pedaço da fala, se há uma tocando.
fn trocar_pela_fala(quadro: &mut [i16]) {
    let mut fala = FALA.lock().unwrap_or_else(|e| e.into_inner());
    let Some((amostras, pos)) = fala.as_mut() else { return };
    let fim = (*pos + quadro.len()).min(amostras.len());
    let n = fim - *pos;
    quadro[..n].copy_from_slice(&amostras[*pos..fim]);
    quadro[n..].fill(0);
    *pos = fim;
    if *pos >= amostras.len() {
        *fala = None;
    }
}

pub fn microfone(eco: Eco) -> Resultado<async_channel::Receiver<Vec<i16>>> {
    let host = cpal::default_host();
    /* SEM MICROFONE A CHAMADA SAI DO MESMO JEITO, mandando silêncio: a pessoa ouve o
     * outro lado (e a fala do diagnóstico entra no lugar do silêncio). Recusar a chamada
     * inteira por falta de microfone tirava até o ouvir. */
    let Some(device) = host.default_input_device() else {
        eprintln!("whatsapp: nenhum microfone no Windows; a chamada vai sem voz deste lado");
        let (tx, rx) = async_channel::bounded::<Vec<i16>>(3);
        tokio::spawn(async move {
            let mut passo = tokio::time::interval(Duration::from_millis((QUADRO as u64 * 1000) / TAXA as u64));
            while !tx.is_closed() {
                passo.tick().await;
                let mut quadro = vec![0i16; QUADRO];
                trocar_pela_fala(&mut quadro);
                let _ = tx.try_send(quadro);
            }
        });
        return Ok(rx);
    };
    let suportado = device.default_input_config().map_err(|e| format!("O microfone não abriu: {e}"))?;
    let formato = suportado.sample_format();
    let config: cpal::StreamConfig = suportado.into();
    let taxa = config.sample_rate;
    let canais = config.channels as usize;

    let (tx, rx) = async_channel::bounded::<Vec<i16>>(3);
    let anel = HeapRb::<i16>::new(taxa as usize);
    let (prod, mut cons) = anel.split();
    let vivo = Arc::new(AtomicBool::new(true));
    let pico = Arc::new(AtomicI32::new(0));

    // Anel → 16 kHz → quadros → canal.
    {
        let (vivo, pico, tx) = (vivo.clone(), pico.clone(), tx.clone());
        tokio::spawn(async move {
            let mut lido = vec![0i16; (taxa as usize / 4).max(QUADRO)];
            let mut acc: Vec<i16> = Vec::with_capacity(QUADRO * 2);
            let mut pos = 0.0f64;
            while vivo.load(Ordering::Relaxed) && !tx.is_closed() {
                let n = cons.pop_slice(&mut lido);
                if n == 0 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    continue;
                }
                reamostrar(&lido[..n], taxa, TAXA, &mut pos, &mut acc);
                while acc.len() >= QUADRO {
                    let resto = acc.split_off(QUADRO);
                    let mut quadro = std::mem::replace(&mut acc, resto);
                    pico.fetch_max(quadro.iter().map(|s| (*s as i32).abs()).max().unwrap_or(0), Ordering::Relaxed);
                    suprimir_eco(&mut quadro, eco.recente());
                    trocar_pela_fala(&mut quadro);
                    // Cheio: o motor não deu conta; perder um quadro é o comportamento certo em voz.
                    let _ = tx.try_send(quadro);
                }
            }
        });
    }

    let fim = tx.clone();
    let vivo_linha = vivo;
    let _ = std::thread::Builder::new().name("vitrine-whatsapp-mic".into()).spawn(move || {
        match fluxo_de_entrada(&device, &config, formato, canais, prod) {
            Ok(stream) => {
                if stream.play().is_ok() {
                    while !fim.is_closed() && vivo_linha.load(Ordering::Relaxed) {
                        std::thread::park_timeout(Duration::from_millis(250));
                    }
                }
            }
            Err(e) => eprintln!("whatsapp: microfone: {e}"),
        }
        vivo_linha.store(false, Ordering::Relaxed);
    });
    Ok(rx)
}

fn fluxo_de_entrada<P>(device: &cpal::Device, config: &cpal::StreamConfig, formato: SampleFormat, canais: usize, mut prod: P) -> Resultado<cpal::Stream>
where
    P: ringbuf::traits::Producer<Item = i16> + Send + 'static,
{
    macro_rules! abrir {
        ($t:ty) => {{
            let mut mono: Vec<i16> = Vec::with_capacity(4096);
            device
                .build_input_stream(
                    config.clone(),
                    move |dados: &[$t], _| {
                        mono.clear();
                        for quadro in dados.chunks(canais) {
                            let soma: i32 = quadro.iter().map(|&s| i16::from_sample(s) as i32).sum();
                            mono.push((soma / canais as i32) as i16);
                        }
                        let _ = prod.push_slice(&mono);
                    },
                    |e| eprintln!("whatsapp: erro no microfone: {e}"),
                    None,
                )
                .map_err(|e| format!("O microfone não abriu: {e}"))
        }};
    }
    match formato {
        SampleFormat::I8 => abrir!(i8),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U8 => abrir!(u8),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::U32 => abrir!(u32),
        SampleFormat::I24 => abrir!(I24),
        SampleFormat::U24 => abrir!(U24),
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        outro => Err(format!("Formato de microfone sem suporte: {outro:?}")),
    }
}

/// O alto-falante padrão do Windows: quadros de 16 kHz entram pelo canal.
pub fn alto_falante(eco: Eco) -> Resultado<async_channel::Sender<Vec<i16>>> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("Nenhum alto-falante encontrado no Windows.")?;
    let suportado = device.default_output_config().map_err(|e| format!("O alto-falante não abriu: {e}"))?;
    let formato = suportado.sample_format();
    let config: cpal::StreamConfig = suportado.into();
    let taxa = config.sample_rate;
    let canais = config.channels as usize;

    let anel = HeapRb::<i16>::new(taxa as usize);
    let (mut prod, cons) = anel.split();
    // ~100 ms de silêncio na frente: o WASAPI puxa a cada 10 ms e o canal chega a
    // cada 60; sem folga, qualquer atraso do agendador vira picote.
    let _ = prod.push_slice(&vec![0i16; taxa as usize / 10]);

    let (tx, rx) = async_channel::bounded::<Vec<i16>>(64);
    let acabou = Arc::new(AtomicBool::new(false));
    {
        let acabou = acabou.clone();
        tokio::spawn(async move {
            let mut saida: Vec<i16> = Vec::with_capacity(8192);
            let mut pos = 0.0f64;
            while let Ok(quadro) = rx.recv().await {
                eco.tocou(rms(&quadro));
                saida.clear();
                reamostrar(&quadro, TAXA, taxa, &mut pos, &mut saida);
                let _ = prod.push_slice(&saida);
            }
            acabou.store(true, Ordering::Relaxed);
        });
    }
    let _ = std::thread::Builder::new().name("vitrine-whatsapp-som".into()).spawn(move || {
        let stream = match fluxo_de_saida(&device, &config, formato, canais, cons) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("whatsapp: alto-falante: {e}");
                return;
            }
        };
        if stream.play().is_err() {
            return;
        }
        while !acabou.load(Ordering::Relaxed) {
            std::thread::park_timeout(Duration::from_millis(250));
        }
    });
    Ok(tx)
}

/// O alto-falante em ESTÉREO, para o som de uma transmissão do Discord: entram
/// quadros de 48 kHz com as amostras intercaladas (esquerda, direita).
pub fn alto_falante_estereo() -> Resultado<async_channel::Sender<Vec<i16>>> {
    const DE: u32 = 48_000;
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("Nenhum alto-falante encontrado no Windows.")?;
    let suportado = device.default_output_config().map_err(|e| format!("O alto-falante não abriu: {e}"))?;
    let formato = suportado.sample_format();
    let config: cpal::StreamConfig = suportado.into();
    let taxa = config.sample_rate;
    let canais = config.channels as usize;
    let anel = HeapRb::<i16>::new(taxa as usize * 2);
    let (mut prod, mut cons) = anel.split();
    let _ = prod.push_slice(&vec![0i16; taxa as usize / 5]);
    let (tx, rx) = async_channel::bounded::<Vec<i16>>(64);
    let acabou = Arc::new(AtomicBool::new(false));
    {
        let acabou = acabou.clone();
        tokio::spawn(async move {
            let (mut pe, mut pd) = (0.0f64, 0.0f64);
            let (mut e, mut d, mut se, mut sd, mut junto) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            while let Ok(quadro) = rx.recv().await {
                e.clear();
                d.clear();
                for par in quadro.chunks_exact(2) {
                    e.push(par[0]);
                    d.push(par[1]);
                }
                se.clear();
                sd.clear();
                reamostrar(&e, DE, taxa, &mut pe, &mut se);
                reamostrar(&d, DE, taxa, &mut pd, &mut sd);
                junto.clear();
                for (l, r) in se.iter().zip(sd.iter()) {
                    junto.push(*l);
                    junto.push(*r);
                }
                // Anel quase cheio: entra só um número par de amostras. Cortar no meio
                // de um par deixaria esquerda e direita trocadas até o fim.
                let cabe = prod.vacant_len() & !1;
                let _ = prod.push_slice(&junto[..junto.len().min(cabe)]);
            }
            acabou.store(true, Ordering::Relaxed);
        });
    }
    let _ = std::thread::Builder::new().name("vitrine-discord-som-tela".into()).spawn(move || {
        macro_rules! abrir {
            ($t:ty) => {{
                device.build_output_stream(
                    config.clone(),
                    move |dados: &mut [$t], _| {
                        for quadro in dados.chunks_mut(canais) {
                            let l = cons.try_pop().unwrap_or(0);
                            let r = cons.try_pop().unwrap_or(0);
                            for (i, s) in quadro.iter_mut().enumerate() {
                                let v = match (canais, i) {
                                    (1, _) => ((l as i32 + r as i32) / 2) as i16,
                                    (_, 0) => l,
                                    (_, 1) => r,
                                    _ => ((l as i32 + r as i32) / 2) as i16,
                                };
                                *s = <$t>::from_sample(v);
                            }
                        }
                    },
                    |e| eprintln!("discord: erro no alto-falante: {e}"),
                    None,
                )
            }};
        }
        let stream = match formato {
            SampleFormat::I16 => abrir!(i16),
            SampleFormat::I32 => abrir!(i32),
            SampleFormat::U16 => abrir!(u16),
            SampleFormat::F32 => abrir!(f32),
            SampleFormat::F64 => abrir!(f64),
            outro => {
                eprintln!("discord: alto-falante em formato sem suporte: {outro:?}");
                return;
            }
        };
        let Ok(stream) = stream else { return };
        if stream.play().is_err() {
            return;
        }
        while !acabou.load(Ordering::Relaxed) {
            std::thread::park_timeout(Duration::from_millis(250));
        }
    });
    Ok(tx)
}

fn fluxo_de_saida<C>(device: &cpal::Device, config: &cpal::StreamConfig, formato: SampleFormat, canais: usize, mut cons: C) -> Resultado<cpal::Stream>
where
    C: ringbuf::traits::Consumer<Item = i16> + Send + 'static,
{
    macro_rules! abrir {
        ($t:ty) => {{
            device
                .build_output_stream(
                    config.clone(),
                    move |dados: &mut [$t], _| {
                        for quadro in dados.chunks_mut(canais) {
                            let v = <$t>::from_sample(cons.try_pop().unwrap_or(0));
                            for s in quadro.iter_mut() {
                                *s = v;
                            }
                        }
                    },
                    |e| eprintln!("whatsapp: erro no alto-falante: {e}"),
                    None,
                )
                .map_err(|e| format!("O alto-falante não abriu: {e}"))
        }};
    }
    match formato {
        SampleFormat::I8 => abrir!(i8),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U8 => abrir!(u8),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::U32 => abrir!(u32),
        SampleFormat::I24 => abrir!(I24),
        SampleFormat::U24 => abrir!(U24),
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        outro => Err(format!("Formato de alto-falante sem suporte: {outro:?}")),
    }
}

/// Que toque tocar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toque {
    /// Chamada chegando: dois bipes, pausa.
    Chegando,
    /// Chamando alguém: o "tuu... tuu" de espera.
    Chamando,
}

/// Um quadro de 60 ms do toque, no instante `t` (em quadros desde o começo).
pub fn quadro_do_toque(qual: Toque, t: usize) -> Vec<i16> {
    let (ciclo, ligado, freq_a, freq_b, volume) = match qual {
        // 2 s: 0,4 s ligado, 0,2 s pausa, 0,4 s ligado, 1 s pausa.
        Toque::Chegando => (34usize, &[(0usize, 7usize), (10, 17)][..], 880.0f32, 1320.0f32, 5000.0f32),
        // 4 s: 1 s ligado, 3 s pausa (o tom de chamada brasileiro, 425 Hz).
        Toque::Chamando => (67usize, &[(0usize, 17usize)][..], 425.0f32, 425.0f32, 3000.0f32),
    };
    let fase = t % ciclo;
    let soando = ligado.iter().any(|&(a, b)| fase >= a && fase < b);
    if !soando {
        return vec![0; QUADRO];
    }
    let base = t * QUADRO;
    (0..QUADRO)
        .map(|i| {
            let s = (base + i) as f32 / TAXA as f32;
            let tom = (2.0 * std::f32::consts::PI * freq_a * s).sin() * 0.5 + (2.0 * std::f32::consts::PI * freq_b * s).sin() * 0.5;
            (tom * volume) as i16
        })
        .collect()
}

/// Toca o toque até a alça cair.
pub struct Tocando {
    para: Arc<AtomicBool>,
}

impl Drop for Tocando {
    fn drop(&mut self) {
        self.para.store(true, Ordering::Relaxed);
    }
}

pub fn tocar(qual: Toque) -> Option<Tocando> {
    let caixa = alto_falante(Eco::default()).ok()?;
    let para = Arc::new(AtomicBool::new(false));
    let parar = para.clone();
    tokio::spawn(async move {
        let mut t = 0usize;
        let mut ritmo = tokio::time::interval(Duration::from_millis(60));
        // Até 60 s: chamada sem resposta não toca para sempre.
        while !parar.load(Ordering::Relaxed) && t < 1000 {
            ritmo.tick().await;
            if caixa.send(quadro_do_toque(qual, t)).await.is_err() {
                break;
            }
            t += 1;
        }
        drop(caixa);
    });
    Some(Tocando { para })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reamostrar_dobra_e_divide() {
        let src: Vec<i16> = (0..100).collect();
        let (mut pos, mut out) = (0.0, Vec::new());
        reamostrar(&src, 16_000, 32_000, &mut pos, &mut out);
        assert_eq!(out.len(), 200);
        let (mut pos, mut out) = (0.0, Vec::new());
        reamostrar(&src, 48_000, 16_000, &mut pos, &mut out);
        assert_eq!(out.len(), 34);
    }

    #[test]
    fn eco_abaixa_so_quando_a_caixa_toca() {
        let mut fraco = vec![400i16; QUADRO];
        suprimir_eco(&mut fraco, 0);
        assert_eq!(fraco[0], 400, "sem caixa, passa inteiro");
        suprimir_eco(&mut fraco, 2000);
        assert_eq!(fraco[0], 50, "caixa alta e microfone fraco: é eco");
        let mut forte = vec![9000i16; QUADRO];
        suprimir_eco(&mut forte, 2000);
        assert_eq!(forte[0], 9000, "a pessoa falando mais alto que a caixa passa");
    }

    #[test]
    fn toque_tem_som_e_pausa() {
        assert!(quadro_do_toque(Toque::Chegando, 1).iter().any(|&s| s != 0));
        assert!(quadro_do_toque(Toque::Chegando, 25).iter().all(|&s| s == 0));
        assert_eq!(quadro_do_toque(Toque::Chamando, 3).len(), QUADRO);
    }
}
