//! O som do vídeo aberto na tela cheia (o do WhatsApp).
//!
//! UM SEGUNDO LEITOR DO MESMO ARQUIVO: o Media Foundation decodifica a faixa de áudio
//! para PCM em ponto flutuante, na taxa do alto-falante quando consegue, e uma linha
//! própria empurra num anel sem trava que o `cpal` (WASAPI) puxa. O vídeo segue o
//! relógio da parede e o som o do aparelho; num vídeo de celular, de segundos a poucos
//! minutos, os dois não chegam a se afastar.
//!
//! PAUSA SEM PERDER NADA: parado, o alto-falante recebe silêncio e não tira nada do
//! anel; o leitor, com o anel cheio, espera. Soltar o `Som` (fechar o vídeo, trocar de
//! item) para a linha e solta o aparelho.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};
use ringbuf::traits::{Consumer as _, Observer as _, Producer as _, Split as _};
use ringbuf::HeapRb;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::*;

pub struct Som {
    parar: Arc<AtomicBool>,
}

impl Som {
    /// `volume`: os bits de um `f32` de 0 a 1, que pode mudar com o som tocando.
    pub fn abrir(path: &Path, pausado: Arc<AtomicBool>, volume: Arc<AtomicU32>) -> Self {
        let parar = Arc::new(AtomicBool::new(false));
        let (p, pr) = (path.to_path_buf(), parar.clone());
        let _ = std::thread::Builder::new().name("vitrine-midia-som".into()).spawn(move || {
            if let Err(e) = tocar(&p, &pausado, &volume, &pr) {
                eprintln!("midia: som: {e}");
            }
        });
        Self { parar }
    }
}

impl Drop for Som {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Release);
    }
}

fn tocar(path: &PathBuf, pausado: &Arc<AtomicBool>, volume: &Arc<AtomicU32>, parar: &AtomicBool) -> Result<(), String> {
    let mf = |e: windows::core::Error| format!("{e}");
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(mf)?;
    }
    let r = tocar_com_mf(path, pausado, volume, parar);
    unsafe {
        let _ = MFShutdown();
    }
    r
}

fn tocar_com_mf(path: &PathBuf, pausado: &Arc<AtomicBool>, volume: &Arc<AtomicU32>, parar: &AtomicBool) -> Result<(), String> {
    let mf = |e: windows::core::Error| format!("{e}");
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("nenhum alto-falante")?;
    let suportado = device.default_output_config().map_err(|e| e.to_string())?;
    let formato = suportado.sample_format();
    let config: cpal::StreamConfig = suportado.into();
    let taxa = config.sample_rate;
    let canais = config.channels as usize;

    let (reader, ar, ac) = unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None).map_err(mf)?;
        let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(mf)?;
        // Vídeo sem faixa de som: nada a fazer.
        if reader.SetStreamSelection(audio, true).is_err() {
            return Ok(());
        }
        let pedir = |rate: Option<u32>| -> windows::core::Result<()> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 32)?;
            if let Some(rate) = rate {
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
                t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 8)?;
                t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 8)?;
            }
            reader.SetCurrentMediaType(audio, None, &t)
        };
        // Na taxa do aparelho se o Windows converter; senão, na do arquivo, e a
        // conversão é feita aqui.
        if pedir(Some(taxa)).is_err() {
            pedir(None).map_err(mf)?;
        }
        let atual = reader.GetCurrentMediaType(audio).map_err(mf)?;
        let ar = atual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(mf)?;
        // Taxa zero daria passo zero, e `converter` não sairia nunca do laço, enchendo a saída.
        if ar == 0 {
            return Err("faixa de som sem taxa".into());
        }
        let ac = atual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(mf)?.max(1) as usize;
        (reader, ar, ac)
    };

    let anel = HeapRb::<f32>::new(taxa as usize * canais);
    let (mut prod, mut cons) = anel.split();
    let pausa = pausado.clone();
    let volume = volume.clone();
    // O volume anda até o pedido em 0,2 s, sem estalo.
    let mut ganho = f32::from_bits(volume.load(Ordering::Acquire));
    let degrau = 1.0 / (0.2 * taxa as f32 * canais as f32);
    macro_rules! abrir {
        ($t:ty) => {{
            device
                .build_output_stream(
                    config.clone(),
                    move |dados: &mut [$t], _| {
                        let parado = pausa.load(Ordering::Acquire);
                        let alvo = f32::from_bits(volume.load(Ordering::Acquire));
                        for s in dados.iter_mut() {
                            let v = if parado { 0.0 } else { cons.try_pop().unwrap_or(0.0) };
                            ganho += (alvo - ganho).clamp(-degrau, degrau);
                            *s = <$t>::from_sample(v * ganho);
                        }
                    },
                    |e| eprintln!("midia: alto-falante: {e}"),
                    None,
                )
                .map_err(|e| e.to_string())
        }};
    }
    let stream = match formato {
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        outro => Err(format!("formato sem suporte: {outro:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;

    let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    let mut saida: Vec<f32> = Vec::with_capacity(16_384);
    // Posição fracionária na entrada, para reamostrar sem emenda entre amostras.
    let mut pos = 1.0f64;
    let mut ultimo = vec![0.0f32; ac];
    let passo = ar as f64 / taxa as f64;
    loop {
        if parar.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        unsafe { reader.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut sample)) }.map_err(mf)?;
        // Com erro o leitor não traz amostra nem fim: seguir lendo seria um laço sem fim.
        if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            return Err("o leitor de mídia parou com erro".into());
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            break;
        }
        let Some(sample) = sample else { continue };
        saida.clear();
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer().map_err(mf)?;
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(mf)?;
            let entrada = std::slice::from_raw_parts(ptr as *const f32, len as usize / 4);
            converter(entrada, ac, canais, passo, &mut pos, &mut ultimo, &mut saida);
            let _ = buffer.Unlock();
        }
        let mut feito = 0;
        while feito < saida.len() {
            if parar.load(Ordering::Acquire) {
                return Ok(());
            }
            feito += prod.push_slice(&saida[feito..]);
            if feito < saida.len() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    // O fim do arquivo: espera o anel esvaziar antes de soltar o aparelho.
    while !prod.is_empty() && !parar.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(stream);
    Ok(())
}

/// Entrada intercalada de `ac` canais → saída de `canais`, com reamostragem linear
/// (`passo` = taxa de entrada / taxa de saída; 1,0 quando o Windows já converteu).
/// `pos` e `ultimo` atravessam os blocos, para não haver estalo na emenda.
pub(crate) fn converter(entrada: &[f32], ac: usize, canais: usize, passo: f64, pos: &mut f64, ultimo: &mut [f32], saida: &mut Vec<f32>) {
    let quadros = entrada.len() / ac;
    if quadros == 0 {
        return;
    }
    let amostra = |q: isize, c: usize| -> f32 {
        if q < 0 { ultimo[c] } else { entrada[q as usize * ac + c] }
    };
    // `pos` conta a partir do último quadro do bloco anterior (índice -1).
    while *pos < quadros as f64 {
        let i = pos.floor() as isize - 1;
        let frac = (*pos - pos.floor()) as f32;
        for c in 0..canais {
            let ch = c.min(ac - 1);
            // Mono para estéreo repete; estéreo para mais canais repete o último.
            let a = amostra(i, ch);
            let b = amostra((i + 1).min(quadros as isize - 1), ch);
            saida.push(a + (b - a) * frac);
        }
        *pos += passo;
    }
    *pos -= quadros as f64;
    for c in 0..ac {
        ultimo[c] = entrada[(quadros - 1) * ac + c];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_reamostrar_passa_igual_e_mono_vira_estereo() {
        let (mut pos, mut ultimo, mut saida) = (1.0, vec![0.0], Vec::new());
        converter(&[0.1, 0.2, 0.3], 1, 2, 1.0, &mut pos, &mut ultimo, &mut saida);
        // A última amostra de cada bloco sai com o bloco seguinte (precisa do vizinho).
        assert_eq!(saida, [0.1, 0.1, 0.2, 0.2]);
        saida.clear();
        converter(&[0.4, 0.5], 1, 2, 1.0, &mut pos, &mut ultimo, &mut saida);
        assert_eq!(saida, [0.3, 0.3, 0.4, 0.4], "o bloco seguinte continua sem repetir nem pular");
    }

    /// Toca um som do Windows de verdade (sai no alto-falante): o leitor de áudio, a
    /// conversão para a taxa do aparelho e o fim do arquivo.
    #[test]
    #[ignore]
    fn som_de_verdade() {
        let wav = PathBuf::from(r"C:\Windows\Media\Windows Ding.wav");
        let (pausado, parar) = (Arc::new(AtomicBool::new(false)), AtomicBool::new(false));
        let inicio = std::time::Instant::now();
        tocar(&wav, &pausado, &Arc::new(AtomicU32::new(1.0f32.to_bits())), &parar).unwrap();
        let t = inicio.elapsed();
        assert!(t > Duration::from_millis(300) && t < Duration::from_secs(5), "tocou por {t:?}");
    }

    #[test]
    fn de_24k_para_48k_dobra_as_amostras() {
        let (mut pos, mut ultimo, mut saida) = (1.0, vec![0.0, 0.0], Vec::new());
        let entrada: Vec<f32> = (0..100).flat_map(|i| [i as f32, -(i as f32)]).collect();
        converter(&entrada, 2, 2, 0.5, &mut pos, &mut ultimo, &mut saida);
        assert_eq!(saida.len() / 2, 198);
        assert_eq!(&saida[..6], &[0.0, 0.0, 0.5, -0.5, 1.0, -1.0]);
    }
}
