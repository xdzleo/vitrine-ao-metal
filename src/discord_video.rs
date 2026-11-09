//! O vídeo das chamadas do Discord: H.264 no RTP, a câmera, o codificador, o
//! decodificador e o quadro que a tela mostra.
//!
//! QUEM CODIFICA E DECODIFICA É O WINDOWS (Media Foundation), como no trailer da
//! ficha (`midia.rs`): o decodificador H.264 da Microsoft aceita todo perfil que o
//! Discord manda (o app de PC usa o codificador da placa, que costuma sair em High),
//! e o codificador dela sai em Baseline, que todo cliente abre. Sem codec embarcado.
//!
//! O H.264 NO RTP segue a RFC 6184 (modo 1): NAL inteira quando cabe num pacote,
//! fatiada em FU-A quando não cabe, e STAP-A na volta. O relógio é de 90 kHz e o
//! último pacote de cada quadro leva o bit de marca. O DAVE cifra o quadro inteiro
//! ANTES de fatiar (deixando às claras os códigos de início e os cabeçalhos das
//! NALs) e o `davey` já reescreve todo código de início com 4 bytes, como o WebRTC
//! faz na recepção; por isso, na volta, o quadro é remontado com 4 bytes também.
//!
//! A TELA É UMA TEXTURA SÓ, a mesma da mídia (1280×720): os vídeos de quem está na
//! chamada vão lado a lado (ou 2×2) e a câmera desta conta num canto, compostos
//! aqui na CPU. O laço de desenho só copia o quadro pronto (`quadro`).

use std::sync::Mutex;

use windows::core::Interface;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// O tipo de carga do H.264 (e da retransmissão), como os clientes do Discord usam.
pub const PT_H264: u8 = 101;
pub const PT_RTX: u8 = 102;
pub const W: usize = crate::midia::W as usize;
pub const H: usize = crate::midia::H as usize;
/// O tamanho máximo da carga de um pacote de vídeo (a extensão e a cifra vêm por cima).
pub const MTU: usize = 1000;

/* ------------------------------------------------------------------------ */
/* O quadro da tela                                                           */
/* ------------------------------------------------------------------------ */

static TELA: Mutex<Option<Vec<u8>>> = Mutex::new(None);
/// Assistindo a transmissão de alguém: ela toma a tela, e o vídeo da chamada espera.
static ASSISTINDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn assistindo() -> bool {
    ASSISTINDO.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn marcar_assistindo(sim: bool) {
    ASSISTINDO.store(sim, std::sync::atomic::Ordering::Relaxed);
}

/// O último quadro composto (BGRA 1280×720), se há um novo.
pub fn quadro() -> Option<Vec<u8>> {
    TELA.lock().unwrap_or_else(|e| e.into_inner()).take()
}

pub fn publicar(bgra: Vec<u8>) {
    *TELA.lock().unwrap_or_else(|e| e.into_inner()) = Some(bgra);
    crate::wake::notify();
}

/* ------------------------------------------------------------------------ */
/* H.264 no RTP                                                               */
/* ------------------------------------------------------------------------ */

/// As NALs de um quadro Annex-B (sem os códigos de início).
pub fn nals(f: &[u8]) -> Vec<&[u8]> {
    let mut inicios = Vec::new();
    let mut i = 0;
    while i + 3 <= f.len() {
        if f[i] == 0 && f[i + 1] == 0 && f[i + 2] == 1 {
            inicios.push((i, i + 3));
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut saida = Vec::with_capacity(inicios.len());
    for (k, &(_, comeco)) in inicios.iter().enumerate() {
        let mut fim = inicios.get(k + 1).map(|p| p.0).unwrap_or(f.len());
        // O zero a mais de um código de 4 bytes é do próximo início, não desta NAL.
        if k + 1 < inicios.len() && fim > comeco && f[fim - 1] == 0 {
            fim -= 1;
        }
        if fim > comeco {
            saida.push(&f[comeco..fim]);
        }
    }
    saida
}

/// As cargas RTP de um quadro: NAL inteira ou FU-A.
pub fn empacotar(f: &[u8], mtu: usize) -> Vec<Vec<u8>> {
    let mut saida = Vec::new();
    for nal in nals(f) {
        if nal.len() <= mtu {
            saida.push(nal.to_vec());
            continue;
        }
        let indicador = (nal[0] & 0xE0) | 28;
        let tipo = nal[0] & 0x1F;
        let mut resto = &nal[1..];
        let mut primeiro = true;
        while !resto.is_empty() {
            let n = resto.len().min(mtu - 2);
            let ultimo = n == resto.len();
            let cabeca = if primeiro { 0x80 } else { 0 } | if ultimo { 0x40 } else { 0 } | tipo;
            let mut p = Vec::with_capacity(n + 2);
            p.push(indicador);
            p.push(cabeca);
            p.extend_from_slice(&resto[..n]);
            saida.push(p);
            resto = &resto[n..];
            primeiro = false;
        }
    }
    saida
}

const INICIO: [u8; 4] = [0, 0, 0, 1];

/// Remonta os quadros de um SSRC a partir dos pacotes.
#[derive(Default)]
pub struct Montador {
    carimbo: Option<u32>,
    proximo: Option<u16>,
    quadro: Vec<u8>,
    fu: Option<Vec<u8>>,
    perdeu: bool,
}

pub struct Remontado {
    /// O quadro (Annex-B), quando completo.
    pub quadro: Option<Vec<u8>>,
    /// Faltou pacote: vale pedir um quadro-chave.
    pub perda: bool,
}

impl Montador {
    pub fn pacote(&mut self, seq: u16, carimbo: u32, marca: bool, carga: &[u8]) -> Remontado {
        let mut perda = false;
        if self.carimbo != Some(carimbo) {
            if self.carimbo.is_some() && !self.quadro.is_empty() {
                perda = true; // o quadro de antes não fechou
            }
            self.carimbo = Some(carimbo);
            self.quadro.clear();
            self.fu = None;
            self.perdeu = false;
        }
        if let Some(e) = self.proximo {
            if seq != e {
                self.perdeu = true;
                perda = true;
            }
        }
        self.proximo = Some(seq.wrapping_add(1));
        if carga.is_empty() {
            return Remontado { quadro: None, perda };
        }
        match carga[0] & 0x1F {
            1..=23 => {
                self.quadro.extend_from_slice(&INICIO);
                self.quadro.extend_from_slice(carga);
            }
            24 => {
                // STAP-A: [tamanho u16][NAL]...
                let mut r = &carga[1..];
                while r.len() >= 2 {
                    let n = u16::from_be_bytes([r[0], r[1]]) as usize;
                    if r.len() < 2 + n {
                        self.perdeu = true;
                        break;
                    }
                    self.quadro.extend_from_slice(&INICIO);
                    self.quadro.extend_from_slice(&r[2..2 + n]);
                    r = &r[2 + n..];
                }
            }
            28 if carga.len() >= 2 => {
                let (s, e) = (carga[1] & 0x80 != 0, carga[1] & 0x40 != 0);
                if s {
                    let mut nal = vec![(carga[0] & 0xE0) | (carga[1] & 0x1F)];
                    nal.extend_from_slice(&carga[2..]);
                    self.fu = Some(nal);
                } else if let Some(nal) = self.fu.as_mut() {
                    nal.extend_from_slice(&carga[2..]);
                } else {
                    self.perdeu = true; // pegou o meio de uma NAL
                }
                if e {
                    if let Some(nal) = self.fu.take() {
                        self.quadro.extend_from_slice(&INICIO);
                        self.quadro.extend_from_slice(&nal);
                    }
                }
            }
            _ => {}
        }
        if !marca {
            return Remontado { quadro: None, perda };
        }
        let pronto = !self.perdeu && self.fu.is_none() && !self.quadro.is_empty();
        let quadro = std::mem::take(&mut self.quadro);
        self.carimbo = None;
        self.fu = None;
        Remontado { quadro: pronto.then_some(quadro), perda: perda || !pronto }
    }
}

/// O quadro tem uma fatia IDR (é quadro-chave).
pub fn tem_idr(f: &[u8]) -> bool {
    nals(f).iter().any(|n| n[0] & 0x1F == 5)
}

/* ------------------------------------------------------------------------ */
/* NV12 → a tela                                                              */
/* ------------------------------------------------------------------------ */

/// Um quadro NV12: o plano Y (`linhas` de `pitch` bytes) e logo depois o UV.
#[derive(Clone)]
pub struct Nv12 {
    pub w: usize,
    pub h: usize,
    pub pitch: usize,
    pub linhas: usize,
    pub dados: Vec<u8>,
}

impl Nv12 {
    fn yuv(&self, x: usize, y: usize) -> (i32, i32, i32) {
        let yy = self.dados.get(y * self.pitch + x).copied().unwrap_or(16) as i32;
        let uv = self.pitch * self.linhas + (y / 2) * self.pitch + (x & !1);
        let u = self.dados.get(uv).copied().unwrap_or(128) as i32;
        let v = self.dados.get(uv + 1).copied().unwrap_or(128) as i32;
        (yy, u, v)
    }
}

/// BT.601 de faixa limitada, em inteiros.
fn bgra(y: i32, u: i32, v: i32) -> [u8; 4] {
    let c = (y - 16).max(0) * 298;
    let d = u - 128;
    let e = v - 128;
    let r = ((c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
    let g = ((c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
    let b = ((c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
    [b, g, r, 255]
}

/// Desenha `q` dentro do retângulo, inteiro e sem deformar (barras pretas).
fn desenhar(tela: &mut [u8], (rx, ry, rw, rh): (usize, usize, usize, usize), q: &Nv12) {
    if q.w == 0 || q.h == 0 || rw == 0 || rh == 0 {
        return;
    }
    let escala = (rw as f32 / q.w as f32).min(rh as f32 / q.h as f32);
    let (dw, dh) = (((q.w as f32 * escala) as usize).max(1).min(rw), ((q.h as f32 * escala) as usize).max(1).min(rh));
    let (ox, oy) = (rx + (rw - dw) / 2, ry + (rh - dh) / 2);
    for dy in 0..dh {
        let sy = dy * q.h / dh;
        let linha = &mut tela[((oy + dy) * W + ox) * 4..((oy + dy) * W + ox + dw) * 4];
        for dx in 0..dw {
            let sx = dx * q.w / dw;
            let (y, u, v) = q.yuv(sx, sy);
            linha[dx * 4..dx * 4 + 4].copy_from_slice(&bgra(y, u, v));
        }
    }
}

/// A tela da chamada: os vídeos dos outros em grade e a câmera desta conta num
/// canto (ou sozinha, quando ninguém mais mostra vídeo).
pub fn compor(remotos: &[&Nv12], eu: Option<&Nv12>) -> Vec<u8> {
    let mut tela = vec![0u8; W * H * 4];
    for px in tela.chunks_exact_mut(4) {
        px.copy_from_slice(&[18, 14, 12, 255]);
    }
    let n = remotos.len();
    let (colunas, linhas) = match n {
        0 => (0, 0),
        1 => (1, 1),
        2 => (2, 1),
        3 | 4 => (2, 2),
        n => (3, n.div_ceil(3)),
    };
    for (i, q) in remotos.iter().enumerate() {
        let (cw, ch) = (W / colunas, H / linhas);
        let (c, l) = (i % colunas, i / colunas);
        desenhar(&mut tela, (c * cw + 4, l * ch + 4, cw - 8, ch - 8), q);
    }
    if let Some(q) = eu {
        if n == 0 {
            desenhar(&mut tela, (0, 0, W, H), q);
        } else {
            let (pw, ph) = (W / 4, H / 4);
            desenhar(&mut tela, (W - pw - 16, H - ph - 16, pw, ph), q);
        }
    }
    tela
}

/* ------------------------------------------------------------------------ */
/* Media Foundation                                                           */
/* ------------------------------------------------------------------------ */

fn mf(e: windows::core::Error) -> String {
    format!("Media Foundation: {e}")
}

/// COM e Media Foundation nesta linha (cada linha do vídeo chama uma vez).
pub fn iniciar() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    }
}

fn par(a: u32, b: u32) -> u64 {
    ((a as u64) << 32) | b as u64
}

unsafe fn amostra(dados: &[u8], tempo: i64, duracao: i64) -> windows::core::Result<IMFSample> {
    let buf = MFCreateMemoryBuffer(dados.len() as u32)?;
    let mut p = std::ptr::null_mut();
    buf.Lock(&mut p, None, None)?;
    std::ptr::copy_nonoverlapping(dados.as_ptr(), p, dados.len());
    buf.Unlock()?;
    buf.SetCurrentLength(dados.len() as u32)?;
    let s = MFCreateSample()?;
    s.AddBuffer(&buf)?;
    s.SetSampleTime(tempo)?;
    s.SetSampleDuration(duracao)?;
    Ok(s)
}

unsafe fn bytes_da_amostra(s: &IMFSample) -> windows::core::Result<Vec<u8>> {
    let buf = s.ConvertToContiguousBuffer()?;
    let mut p = std::ptr::null_mut();
    let mut n = 0u32;
    buf.Lock(&mut p, None, Some(&mut n))?;
    let v = std::slice::from_raw_parts(p, n as usize).to_vec();
    buf.Unlock()?;
    Ok(v)
}

/// Uma saída de um MFT síncrono: `Ok(None)` quando ele quer mais entrada.
unsafe fn tirar(mft: &IMFTransform, fornece: bool, tamanho: u32) -> windows::core::Result<Option<IMFSample>> {
    let nossa = if fornece {
        None
    } else {
        let buf = MFCreateMemoryBuffer(tamanho.max(1))?;
        let s = MFCreateSample()?;
        s.AddBuffer(&buf)?;
        Some(s)
    };
    let mut saida = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: std::mem::ManuallyDrop::new(nossa), dwStatus: 0, pEvents: std::mem::ManuallyDrop::new(None) }];
    let mut status = 0u32;
    let r = mft.ProcessOutput(0, &mut saida, &mut status);
    let amostra = std::mem::ManuallyDrop::into_inner(std::mem::replace(&mut saida[0].pSample, std::mem::ManuallyDrop::new(None)));
    let _ = std::mem::ManuallyDrop::into_inner(std::mem::replace(&mut saida[0].pEvents, std::mem::ManuallyDrop::new(None)));
    match r {
        Ok(()) => Ok(amostra),
        Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(None),
        Err(e) => Err(e),
    }
}

/// O decodificador H.264 do Windows, saindo em NV12.
pub struct Decodificador {
    mft: IMFTransform,
    w: usize,
    h: usize,
    linhas: usize,
    fornece: bool,
    tamanho: u32,
    tempo: i64,
}

impl Decodificador {
    pub fn novo() -> Result<Self, String> {
        unsafe {
            let mft: IMFTransform = CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER).map_err(mf)?;
            if let Ok(a) = mft.GetAttributes() {
                let _ = a.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            let t = MFCreateMediaType().map_err(mf)?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(mf)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(mf)?;
            mft.SetInputType(0, &t, 0).map_err(mf)?;
            let mut d = Self { mft, w: 0, h: 0, linhas: 0, fornece: false, tamanho: 0, tempo: 0 };
            d.saida().map_err(mf)?;
            let _ = d.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = d.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            Ok(d)
        }
    }

    /// Escolhe o NV12 entre as saídas (no começo e a cada troca de formato).
    unsafe fn saida(&mut self) -> windows::core::Result<()> {
        let mut i = 0;
        loop {
            let t = self.mft.GetOutputAvailableType(0, i)?;
            if t.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 {
                self.mft.SetOutputType(0, &t, 0)?;
                let tam = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                self.w = (tam >> 32) as usize;
                self.linhas = (tam & 0xFFFF_FFFF) as usize;
                self.h = self.linhas;
                // A área que se vê: o 1080 que o decodificador entrega como 1088.
                let mut area = MFVideoArea::default();
                let mut n = 0u32;
                if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, std::slice::from_raw_parts_mut(&mut area as *mut _ as *mut u8, std::mem::size_of::<MFVideoArea>()), Some(&mut n)).is_ok() && area.Area.cy > 0 {
                    self.w = (area.Area.cx as usize).min(self.w);
                    self.h = (area.Area.cy as usize).min(self.h);
                }
                let info = self.mft.GetOutputStreamInfo(0)?;
                self.fornece = info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
                self.tamanho = info.cbSize;
                return Ok(());
            }
            i += 1;
        }
    }

    /// Um quadro Annex-B entra; os quadros prontos saem (pode ser nenhum).
    pub fn decodificar(&mut self, quadro: &[u8]) -> Vec<Nv12> {
        let mut prontos = Vec::new();
        unsafe {
            let Ok(s) = amostra(quadro, self.tempo, 333_333) else { return prontos };
            self.tempo += 333_333;
            if let Err(e) = self.mft.ProcessInput(0, &s, 0) {
                if e.code() != MF_E_NOTACCEPTING {
                    return prontos;
                }
                self.esvaziar(&mut prontos);
                let _ = self.mft.ProcessInput(0, &s, 0);
            }
            self.esvaziar(&mut prontos);
        }
        prontos
    }

    unsafe fn esvaziar(&mut self, prontos: &mut Vec<Nv12>) {
        for _ in 0..8 {
            match tirar(&self.mft, self.fornece, self.tamanho) {
                Ok(Some(s)) => {
                    if let Some(q) = self.ler(&s) {
                        prontos.push(q);
                    }
                }
                Ok(None) => return,
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    if self.saida().is_err() {
                        return;
                    }
                }
                Err(_) => return,
            }
        }
    }

    unsafe fn ler(&self, s: &IMFSample) -> Option<Nv12> {
        let buf = s.ConvertToContiguousBuffer().ok()?;
        if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
            let mut p = std::ptr::null_mut();
            let mut pitch = 0i32;
            if b2.Lock2D(&mut p, &mut pitch).is_ok() {
                let pitch = pitch.unsigned_abs() as usize;
                let n = pitch * self.linhas * 3 / 2;
                let dados = std::slice::from_raw_parts(p, n).to_vec();
                let _ = b2.Unlock2D();
                return Some(Nv12 { w: self.w, h: self.h, pitch, linhas: self.linhas, dados });
            }
        }
        let dados = bytes_da_amostra(s).ok()?;
        let pitch = self.w.max(1);
        let linhas = (dados.len() * 2 / 3) / pitch;
        Some(Nv12 { w: self.w, h: self.h.min(linhas), pitch, linhas, dados })
    }
}

/// O codificador H.264 do Windows (o de software, síncrono): NV12 entra, Annex-B sai.
pub struct Codificador {
    mft: IMFTransform,
    api: Option<ICodecAPI>,
    cabecalho: Vec<u8>,
    fornece: bool,
    tamanho: u32,
    tempo: i64,
    duracao: i64,
}

impl Codificador {
    pub fn novo(w: u32, h: u32, fps: u32, bits: u32) -> Result<Self, String> {
        unsafe {
            let mft: IMFTransform = CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER).map_err(mf)?;
            let saida = MFCreateMediaType().map_err(mf)?;
            saida.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(mf)?;
            saida.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(mf)?;
            saida.SetUINT32(&MF_MT_AVG_BITRATE, bits).map_err(mf)?;
            saida.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h)).map_err(mf)?;
            saida.SetUINT64(&MF_MT_FRAME_RATE, par(fps, 1)).map_err(mf)?;
            saida.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1)).map_err(mf)?;
            saida.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(mf)?;
            saida.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32).map_err(mf)?;
            mft.SetOutputType(0, &saida, 0).map_err(mf)?;
            let entrada = MFCreateMediaType().map_err(mf)?;
            entrada.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(mf)?;
            entrada.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(mf)?;
            entrada.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h)).map_err(mf)?;
            entrada.SetUINT64(&MF_MT_FRAME_RATE, par(fps, 1)).map_err(mf)?;
            entrada.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1)).map_err(mf)?;
            entrada.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(mf)?;
            mft.SetInputType(0, &entrada, 0).map_err(mf)?;
            // Baixa latência, taxa constante e um quadro-chave a cada 2 s.
            let api = mft.cast::<ICodecAPI>().ok();
            if let Some(a) = &api {
                let _ = a.SetValue(&CODECAPI_AVLowLatencyMode, &windows::core::VARIANT::from(true));
                let _ = a.SetValue(&CODECAPI_AVEncCommonRateControlMode, &windows::core::VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32));
                let _ = a.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &windows::core::VARIANT::from(bits));
                let _ = a.SetValue(&CODECAPI_AVEncMPVGOPSize, &windows::core::VARIANT::from(fps * 2));
            }
            // O SPS e o PPS, para pôr na frente de quadro-chave que vier sem eles.
            let mut cabecalho = Vec::new();
            if let Ok(t) = mft.GetOutputCurrentType(0) {
                let n = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).unwrap_or(0);
                if n > 0 {
                    cabecalho = vec![0u8; n as usize];
                    let _ = t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut cabecalho, None);
                }
            }
            let info = mft.GetOutputStreamInfo(0).map_err(mf)?;
            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            Ok(Self {
                fornece: info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0,
                tamanho: info.cbSize.max(w * h * 2),
                mft,
                api,
                cabecalho,
                tempo: 0,
                duracao: 10_000_000 / fps.max(1) as i64,
            })
        }
    }

    /// Um quadro NV12 entra; os quadros H.264 (Annex-B) saem.
    pub fn codificar(&mut self, nv12: &[u8], chave: bool) -> Vec<Vec<u8>> {
        let mut saida = Vec::new();
        unsafe {
            if chave {
                if let Some(a) = &self.api {
                    let _ = a.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &windows::core::VARIANT::from(1u32));
                }
            }
            let Ok(s) = amostra(nv12, self.tempo, self.duracao) else { return saida };
            self.tempo += self.duracao;
            if self.mft.ProcessInput(0, &s, 0).is_err() {
                return saida;
            }
            for _ in 0..4 {
                match tirar(&self.mft, self.fornece, self.tamanho) {
                    Ok(Some(s)) => {
                        let Ok(mut f) = bytes_da_amostra(&s) else { continue };
                        if f.is_empty() {
                            continue;
                        }
                        let idr = tem_idr(&f);
                        if idr && !nals(&f).iter().any(|n| n[0] & 0x1F == 7) && !self.cabecalho.is_empty() {
                            let mut com = self.cabecalho.clone();
                            com.append(&mut f);
                            f = com;
                        }
                        saida.push(f);
                    }
                    _ => break,
                }
            }
        }
        saida
    }
}

/// A câmera do Windows (Media Foundation), entregando NV12.
pub struct Camera {
    leitor: IMFSourceReader,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
}

impl Camera {
    pub fn abrir() -> Result<Self, String> {
        unsafe {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 1).map_err(mf)?;
            let attrs = attrs.ok_or("Media Foundation sem atributos")?;
            attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID).map_err(mf)?;
            let mut lista: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut n = 0u32;
            MFEnumDeviceSources(&attrs, &mut lista, &mut n).map_err(mf)?;
            if n == 0 || lista.is_null() {
                if !lista.is_null() {
                    CoTaskMemFree(Some(lista as *const _));
                }
                return Err("Nenhuma câmera encontrada no Windows.".into());
            }
            let dispositivos = std::slice::from_raw_parts_mut(lista, n as usize);
            let primeira = dispositivos[0].clone();
            for d in dispositivos.iter_mut() {
                *d = None;
            }
            CoTaskMemFree(Some(lista as *const _));
            let ativ = primeira.ok_or("Nenhuma câmera encontrada no Windows.")?;
            let fonte: IMFMediaSource = ativ.ActivateObject().map_err(|e| format!("A câmera não abriu ({e}). Outro app pode estar usando."))?;
            let mut ra: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut ra, 1).map_err(mf)?;
            let ra = ra.ok_or("Media Foundation sem atributos")?;
            // Converte (e redimensiona) para NV12 seja qual for o formato da câmera (YUY2, MJPG...).
            ra.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).map_err(mf)?;
            let leitor = MFCreateSourceReaderFromMediaSource(&fonte, &ra).map_err(mf)?;
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            // O maior modo até 1280×720 com 15 quadros ou mais.
            let (mut w, mut h, mut fps) = (640u32, 480u32, 30u32);
            let mut melhor = 0u64;
            let mut i = 0;
            while let Ok(t) = leitor.GetNativeMediaType(stream, i) {
                i += 1;
                let tam = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                let (tw, th) = ((tam >> 32) as u32, tam as u32);
                let taxa = t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
                let f = if taxa as u32 == 0 { 0 } else { ((taxa >> 32) as u32) / (taxa as u32) };
                let nota = (tw as u64) * (th as u64) * 100 + f.min(30) as u64;
                if tw <= 1280 && th <= 720 && f >= 15 && nota > melhor {
                    melhor = nota;
                    (w, h, fps) = (tw, th, f.min(30));
                }
            }
            // O codificador quer lados múltiplos de 16.
            w &= !15;
            h &= !15;
            let t = MFCreateMediaType().map_err(mf)?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(mf)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(mf)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h)).map_err(mf)?;
            t.SetUINT64(&MF_MT_FRAME_RATE, par(fps, 1)).map_err(mf)?;
            leitor.SetCurrentMediaType(stream, None, &t).map_err(|e| format!("A câmera não aceitou {w}×{h}: {e}"))?;
            Ok(Self { leitor, w, h, fps })
        }
    }

    /// O próximo quadro (espera a câmera), NV12 compacto (`w × h × 1,5`).
    pub fn ler(&mut self) -> Result<Option<Nv12>, String> {
        unsafe {
            let mut flags = 0u32;
            let mut s: Option<IMFSample> = None;
            self.leitor
                .ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0, None, Some(&mut flags), None, Some(&mut s))
                .map_err(mf)?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("A câmera parou.".into());
            }
            let Some(s) = s else { return Ok(None) };
            let (w, h) = (self.w as usize, self.h as usize);
            let buf = s.ConvertToContiguousBuffer().map_err(mf)?;
            let mut dados = vec![0u8; w * h * 3 / 2];
            if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
                let mut p = std::ptr::null_mut();
                let mut pitch = 0i32;
                if b2.Lock2D(&mut p, &mut pitch).is_ok() {
                    // Tira o enchimento de cada linha: o codificador quer o quadro compacto.
                    let pitch = pitch.unsigned_abs() as usize;
                    for y in 0..h * 3 / 2 {
                        let src = std::slice::from_raw_parts(p.add(y * pitch), w);
                        dados[y * w..y * w + w].copy_from_slice(src);
                    }
                    let _ = b2.Unlock2D();
                    return Ok(Some(Nv12 { w, h, pitch: w, linhas: h, dados }));
                }
            }
            let v = bytes_da_amostra(&s).map_err(mf)?;
            let n = v.len().min(dados.len());
            dados[..n].copy_from_slice(&v[..n]);
            Ok(Some(Nv12 { w, h, pitch: w, linhas: h, dados }))
        }
    }
}

/* ------------------------------------------------------------------------ */
/* A tela (Go Live)                                                           */
/* ------------------------------------------------------------------------ */

/// BGRA (com `passo` bytes por linha) → NV12 de `w × h`, reduzindo pelo vizinho mais
/// próximo. BT.601 de faixa limitada, o que o H.264 espera.
pub fn bgra_para_nv12(bgra: &[u8], sw: usize, sh: usize, passo: usize, w: usize, h: usize) -> Nv12 {
    let mut d = vec![0u8; w * h * 3 / 2];
    let px = |x: usize, y: usize| -> (i32, i32, i32) {
        let i = (y * sh / h) * passo + (x * sw / w) * 4;
        match bgra.get(i..i + 3) {
            Some(p) => (p[2] as i32, p[1] as i32, p[0] as i32),
            None => (0, 0, 0),
        }
    };
    for y in 0..h {
        for x in 0..w {
            let (r, g, b) = px(x, y);
            d[y * w + x] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
        }
    }
    let uv = w * h;
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let (r, g, b) = px(x, y);
            let i = uv + (y / 2) * w + x;
            d[i] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
            d[i + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
        }
    }
    Nv12 { w, h, pitch: w, linhas: h, dados: d }
}

/// O tamanho da transmissão: a tela inteira, reduzida para caber em 1280×720 sem
/// deformar, com lados múltiplos de 16 (o codificador quer assim).
pub fn tamanho_da_transmissao(sw: u32, sh: u32) -> (u32, u32) {
    let escala = (1280.0 / sw.max(1) as f32).min(720.0 / sh.max(1) as f32).min(1.0);
    let w = ((sw as f32 * escala).round() as u32 & !15).max(16);
    let h = ((sh as f32 * escala).round() as u32 & !15).max(16);
    (w, h)
}

/// A tela principal, pela duplicação da área de trabalho do Windows (DXGI). Entrega
/// NV12 já reduzido, no máximo 30 vezes por segundo; com a tela parada, repete o
/// último quadro (quem assiste não fica sem imagem).
pub struct CapturaTela {
    ctx: windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    dup: windows::Win32::Graphics::Dxgi::IDXGIOutputDuplication,
    copia: Option<windows::Win32::Graphics::Direct3D11::ID3D11Texture2D>,
    sw: u32,
    sh: u32,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    ultimo: Option<Nv12>,
    proximo: std::time::Instant,
}

impl CapturaTela {
    pub fn abrir() -> Result<Self, String> {
        use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*};
        unsafe {
            let mut dev: Option<ID3D11Device> = None;
            let mut ctx: Option<ID3D11DeviceContext> = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))
                .map_err(|e| format!("A placa de vídeo não abriu para capturar a tela ({e})."))?;
            let (dev, ctx) = (dev.ok_or("sem Direct3D 11")?, ctx.ok_or("sem Direct3D 11")?);
            let dxgi: IDXGIDevice = dev.cast().map_err(|e| e.to_string())?;
            let saida: IDXGIOutput1 = dxgi.GetAdapter().and_then(|a| a.EnumOutputs(0)).and_then(|o| o.cast()).map_err(|e| format!("Nenhuma tela para capturar ({e})."))?;
            let dup = saida.DuplicateOutput(&dev).map_err(|e| format!("O Windows não deixou capturar a tela ({e})."))?;
            let desc = dup.GetDesc();
            let (sw, sh) = (desc.ModeDesc.Width, desc.ModeDesc.Height);
            let (w, h) = tamanho_da_transmissao(sw, sh);
            Ok(Self { ctx, dup, copia: None, sw, sh, w, h, fps: 30, ultimo: None, proximo: std::time::Instant::now() })
        }
    }

    pub fn ler(&mut self) -> Result<Option<Nv12>, String> {
        use windows::Win32::Graphics::{Direct3D11::*, Dxgi::*};
        // No máximo 30 quadros por segundo, mesmo num monitor de 144 Hz.
        let agora = std::time::Instant::now();
        if self.proximo > agora {
            std::thread::sleep(self.proximo - agora);
        }
        self.proximo = std::time::Instant::now() + std::time::Duration::from_millis(1000 / self.fps as u64);
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut recurso: Option<IDXGIResource> = None;
            if let Err(e) = self.dup.AcquireNextFrame(30, &mut info, &mut recurso) {
                if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(self.ultimo.clone());
                }
                return Err(if e.code() == DXGI_ERROR_ACCESS_LOST { "A captura da tela foi interrompida (troca de resolução ou tela protegida).".into() } else { format!("A captura da tela parou ({e}).") });
            }
            let quadro = (|| -> Result<Option<Nv12>, String> {
                let tex: ID3D11Texture2D = recurso.ok_or("sem quadro")?.cast().map_err(|e| e.to_string())?;
                if self.copia.is_none() {
                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                    tex.GetDesc(&mut desc);
                    desc.Usage = D3D11_USAGE_STAGING;
                    desc.BindFlags = 0;
                    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                    desc.MiscFlags = 0;
                    desc.MipLevels = 1;
                    desc.ArraySize = 1;
                    let mut copia = None;
                    self.ctx.GetDevice().map_err(|e| e.to_string())?.CreateTexture2D(&desc, None, Some(&mut copia)).map_err(|e| e.to_string())?;
                    self.copia = copia;
                }
                let copia = self.copia.as_ref().ok_or("sem textura")?;
                self.ctx.CopyResource(copia, &tex);
                let mut mapa = D3D11_MAPPED_SUBRESOURCE::default();
                self.ctx.Map(copia, 0, D3D11_MAP_READ, 0, Some(&mut mapa)).map_err(|e| e.to_string())?;
                let passo = mapa.RowPitch as usize;
                let bgra = std::slice::from_raw_parts(mapa.pData as *const u8, passo * self.sh as usize);
                let q = bgra_para_nv12(bgra, self.sw as usize, self.sh as usize, passo, self.w as usize, self.h as usize);
                self.ctx.Unmap(copia, 0);
                Ok(Some(q))
            })();
            let _ = self.dup.ReleaseFrame();
            let q = quadro?;
            if q.is_some() {
                self.ultimo = q.clone();
            }
            Ok(q)
        }
    }
}

/* ------------------------------------------------------------------------ */
/* O som do PC, para a transmissão                                            */
/* ------------------------------------------------------------------------ */

/// 48 kHz estéreo: o Opus do som da transmissão, como o do Discord.
pub const TAXA_TELA: u32 = 48_000;

#[windows::core::implement(windows::Win32::Media::Audio::IActivateAudioInterfaceCompletionHandler, windows::Win32::System::Com::IAgileObject)]
struct Ativou(Mutex<Option<std::sync::mpsc::Sender<()>>>);

impl windows::Win32::Media::Audio::IActivateAudioInterfaceCompletionHandler_Impl for Ativou_Impl {
    fn ActivateCompleted(&self, _: Option<&windows::Win32::Media::Audio::IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        if let Some(tx) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(());
        }
        Ok(())
    }
}

impl windows::Win32::System::Com::IAgileObject_Impl for Ativou_Impl {}

/// Tudo o que o PC toca, MENOS a própria Vitrine (e o que ela abriu): é o "som do
/// app" do Go Live do Discord. Sem isso, quem está na chamada ouviria a própria voz
/// de volta, saindo da caixa daqui para dentro da transmissão. É a captura por
/// processo do WASAPI (Windows 10 2004 em diante).
pub struct SomDoPc {
    cliente: windows::Win32::Media::Audio::IAudioClient,
    captura: windows::Win32::Media::Audio::IAudioCaptureClient,
    evento: windows::Win32::Foundation::HANDLE,
}

// O cliente de áudio mora na linha que o abriu, mas é ágil: pode ir para outra.
unsafe impl Send for SomDoPc {}

impl SomDoPc {
    pub fn abrir() -> Result<Self, String> {
        use windows::Win32::Media::Audio::*;
        use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId};
        unsafe {
            let params = AUDIOCLIENT_ACTIVATION_PARAMS {
                ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                    ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                        TargetProcessId: GetCurrentProcessId(),
                        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                    },
                },
            };
            // Um PROPVARIANT do tipo VT_BLOB apontando para os parâmetros.
            #[repr(C)]
            struct Blob {
                vt: u16,
                reservado: [u16; 3],
                tamanho: u32,
                _alinha: u32,
                dados: *const u8,
            }
            let blob = Blob { vt: 65, reservado: [0; 3], tamanho: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, _alinha: 0, dados: &params as *const _ as *const u8 };
            let (tx, rx) = std::sync::mpsc::channel();
            let aviso: IActivateAudioInterfaceCompletionHandler = Ativou(Mutex::new(Some(tx))).into();
            let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&blob as *const Blob as *const windows::core::PROPVARIANT), &aviso)
                .map_err(|e| format!("O som do PC não abriu ({e})."))?;
            rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_| "O som do PC não respondeu.".to_string())?;
            let mut hr = windows::core::HRESULT(0);
            let mut unk: Option<windows::core::IUnknown> = None;
            op.GetActivateResult(&mut hr, &mut unk).map_err(|e| e.to_string())?;
            hr.ok().map_err(|e| format!("O som do PC não abriu ({e})."))?;
            let cliente: IAudioClient = unk.ok_or("sem cliente de áudio")?.cast().map_err(|e| e.to_string())?;
            let formato = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 2,
                nSamplesPerSec: TAXA_TELA,
                nAvgBytesPerSec: TAXA_TELA * 4,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            cliente
                .Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 2_000_000, 0, &formato, None)
                .map_err(|e| format!("O som do PC não abriu ({e})."))?;
            let evento = CreateEventW(None, false, false, None).map_err(|e| e.to_string())?;
            cliente.SetEventHandle(evento).map_err(|e| e.to_string())?;
            let captura: IAudioCaptureClient = cliente.GetService().map_err(|e| e.to_string())?;
            cliente.Start().map_err(|e| e.to_string())?;
            Ok(Self { cliente, captura, evento })
        }
    }

    /// Espera até `ms` e devolve o que chegou: 48 kHz estéreo, amostras intercaladas.
    /// Com nada tocando no PC, pode voltar vazio.
    pub fn ler(&mut self, ms: u32) -> Result<Vec<i16>, String> {
        use windows::Win32::Media::Audio::AUDCLNT_BUFFERFLAGS_SILENT;
        let mut saida = Vec::new();
        unsafe {
            let _ = windows::Win32::System::Threading::WaitForSingleObject(self.evento, ms);
            loop {
                let n = self.captura.GetNextPacketSize().map_err(|e| format!("O som do PC parou ({e})."))?;
                if n == 0 {
                    break;
                }
                let mut p = std::ptr::null_mut();
                let mut quadros = 0u32;
                let mut flags = 0u32;
                self.captura.GetBuffer(&mut p, &mut quadros, &mut flags, None, None).map_err(|e| e.to_string())?;
                let amostras = quadros as usize * 2;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    saida.extend(std::iter::repeat_n(0i16, amostras));
                } else {
                    saida.extend_from_slice(std::slice::from_raw_parts(p as *const i16, amostras));
                }
                let _ = self.captura.ReleaseBuffer(quadros);
            }
        }
        Ok(saida)
    }
}

impl Drop for SomDoPc {
    fn drop(&mut self) {
        unsafe {
            let _ = self.cliente.Stop();
            let _ = windows::Win32::Foundation::CloseHandle(self.evento);
        }
    }
}

/// De onde vem o vídeo que esta conta manda.
pub enum Fonte {
    Camera(Camera),
    Tela(CapturaTela),
}

impl Fonte {
    pub fn dimensoes(&self) -> (u32, u32, u32) {
        match self {
            Fonte::Camera(c) => (c.w, c.h, c.fps),
            Fonte::Tela(t) => (t.w, t.h, t.fps),
        }
    }

    pub fn ler(&mut self) -> Result<Option<Nv12>, String> {
        match self {
            Fonte::Camera(c) => c.ler(),
            Fonte::Tela(t) => t.ler(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanho_da_transmissao_cabe_em_720p() {
        assert_eq!(tamanho_da_transmissao(1920, 1080), (1280, 720));
        assert_eq!(tamanho_da_transmissao(2560, 1440), (1280, 720));
        assert_eq!(tamanho_da_transmissao(3440, 1440), (1280, 528));
        assert_eq!(tamanho_da_transmissao(1280, 720), (1280, 720));
        assert_eq!(tamanho_da_transmissao(1366, 768), (1280, 720));
    }

    #[test]
    fn bgra_vira_nv12() {
        // Uma tela 4×2: metade branca, metade vermelha.
        let mut bgra = Vec::new();
        for _ in 0..2 {
            bgra.extend_from_slice(&[255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255]);
        }
        let q = bgra_para_nv12(&bgra, 4, 2, 16, 4, 2);
        assert_eq!(q.dados[0], 235, "branco: Y no topo da faixa");
        assert!((80..90).contains(&q.dados[2]), "vermelho: Y baixo");
        assert!(q.dados[8 + 3] > 200, "vermelho: V alto");
    }

    fn quadro_de_teste() -> Vec<u8> {
        let mut f = vec![0, 0, 0, 1, 0x67, 1, 2, 3, 0, 0, 1, 0x68, 4, 5];
        f.extend_from_slice(&[0, 0, 0, 1, 0x65]);
        f.extend((0..3000).map(|i| (i % 251 + 2) as u8)); // NAL grande (vira FU-A), sem códigos de início
        f
    }

    #[test]
    fn nals_separam_pelos_codigos_de_inicio() {
        let f = quadro_de_teste();
        let n = nals(&f);
        assert_eq!(n.len(), 3);
        assert_eq!(n[0], &[0x67, 1, 2, 3]);
        assert_eq!(n[1], &[0x68, 4, 5]);
        assert_eq!(n[2][0], 0x65);
        assert_eq!(n[2].len(), 3001);
        assert!(tem_idr(&f));
    }

    #[test]
    fn empacotar_e_remontar_volta_o_mesmo_quadro() {
        let f = quadro_de_teste();
        let pacotes = empacotar(&f, MTU);
        assert!(pacotes.len() >= 5, "a NAL grande vira várias FU-A");
        assert!(pacotes.iter().all(|p| p.len() <= MTU));
        let mut m = Montador::default();
        let mut saiu = None;
        for (i, p) in pacotes.iter().enumerate() {
            let r = m.pacote(100 + i as u16, 9000, i + 1 == pacotes.len(), p);
            assert!(!r.perda);
            if r.quadro.is_some() {
                saiu = r.quadro;
            }
        }
        // Volta com códigos de 4 bytes, como o WebRTC (e o DAVE) esperam.
        let mut esperado = Vec::new();
        for n in nals(&f) {
            esperado.extend_from_slice(&INICIO);
            esperado.extend_from_slice(n);
        }
        assert_eq!(saiu.unwrap(), esperado);
    }

    #[test]
    fn pacote_perdido_descarta_o_quadro() {
        let f = quadro_de_teste();
        let pacotes = empacotar(&f, MTU);
        let mut m = Montador::default();
        let mut perdas = false;
        for (i, p) in pacotes.iter().enumerate() {
            if i == 2 {
                continue;
            }
            let r = m.pacote(i as u16, 1, i + 1 == pacotes.len(), p);
            assert!(r.quadro.is_none());
            perdas |= r.perda;
        }
        assert!(perdas);
    }

    #[test]
    fn stap_a_abre_em_varias_nals() {
        let mut m = Montador::default();
        let stap = [24u8, 0, 2, 0x67, 9, 0, 1, 0x68];
        let r = m.pacote(1, 5, true, &stap);
        assert_eq!(r.quadro.unwrap(), [0, 0, 0, 1, 0x67, 9, 0, 0, 0, 1, 0x68]);
    }

    #[test]
    fn compor_poe_a_camera_no_canto() {
        let cinza = Nv12 { w: 32, h: 18, pitch: 32, linhas: 18, dados: vec![128; 32 * 18 * 3 / 2] };
        let branco = Nv12 { w: 32, h: 18, pitch: 32, linhas: 18, dados: [vec![235; 32 * 18], vec![128; 32 * 9]].concat() };
        let tela = compor(&[&cinza], Some(&branco));
        assert_eq!(tela.len(), W * H * 4);
        let px = |x: usize, y: usize| &tela[(y * W + x) * 4..(y * W + x) * 4 + 3];
        assert!(px(W / 2, H / 2).iter().all(|c| (120..140).contains(c)), "o vídeo de quem fala no meio");
        assert!(px(W - 40, H - 40).iter().all(|c| *c > 240), "a câmera daqui no canto");
    }

    /// O som do PC de verdade (sem a Vitrine): abre e lê um segundo. Com nada tocando,
    /// chega silêncio (ou nada). `cargo test som_do_pc -- --ignored`.
    #[test]
    #[ignore = "abre o som do PC de verdade"]
    fn som_do_pc_abre_e_le() {
        iniciar();
        let mut som = SomDoPc::abrir().expect("som do PC");
        let mut total = 0usize;
        let mut pico = 0i16;
        let inicio = std::time::Instant::now();
        while inicio.elapsed() < std::time::Duration::from_secs(1) {
            let a = som.ler(50).expect("leitura");
            pico = pico.max(a.iter().map(|s| s.saturating_abs()).max().unwrap_or(0));
            total += a.len();
        }
        eprintln!("{total} amostras em 1 s (48 kHz estéreo = 96000), pico {pico}");
        assert!(total % 2 == 0);
    }

    /// A tela de verdade: captura, codifica como a transmissão, empacota e decodifica.
    /// Nada sai do PC. `cargo test captura_a_tela -- --ignored`.
    #[test]
    #[ignore = "captura a tela de verdade"]
    fn captura_a_tela_e_codifica() {
        iniciar();
        let mut tela = CapturaTela::abrir().expect("captura da tela");
        eprintln!("tela {}x{} → transmissão {}x{}", tela.sw, tela.sh, tela.w, tela.h);
        let mut cod = Codificador::novo(tela.w, tela.h, tela.fps, 2_500_000).expect("codificador");
        let mut dec = Decodificador::novo().expect("decodificador");
        let mut m = Montador::default();
        let (mut seq, mut quadros, mut saidos) = (0u16, 0, Vec::new());
        let inicio = std::time::Instant::now();
        for i in 0..30u32 {
            let Some(q) = tela.ler().expect("quadro da tela") else { continue };
            quadros += 1;
            assert_eq!((q.w, q.h), (tela.w as usize, tela.h as usize));
            for f in cod.codificar(&q.dados, i == 0) {
                let partes = empacotar(&f, MTU);
                for (k, p) in partes.iter().enumerate() {
                    if let Some(f) = m.pacote(seq, i * 3000, k + 1 == partes.len(), p).quadro {
                        saidos.extend(dec.decodificar(&f));
                    }
                    seq = seq.wrapping_add(1);
                }
            }
        }
        eprintln!("{quadros} quadros capturados, {} decodificados, {:?}", saidos.len(), inicio.elapsed());
        assert!(quadros > 0, "a primeira captura sempre entrega um quadro");
        assert!(!saidos.is_empty());
        assert_eq!((saidos[0].w, saidos[0].h), (tela.w as usize, tela.h as usize));
    }

    /// O codificador e o decodificador do Windows, de ponta a ponta, passando pelo RTP.
    #[test]
    fn codifica_empacota_e_decodifica() {
        iniciar();
        let (w, h) = (320usize, 240usize);
        let Ok(mut cod) = Codificador::novo(w as u32, h as u32, 30, 500_000) else {
            eprintln!("sem codificador H.264 neste Windows");
            return;
        };
        let mut dec = Decodificador::novo().expect("decodificador H.264");
        let mut m = Montador::default();
        let mut seq = 0u16;
        let mut decodificados = Vec::new();
        for i in 0..30u32 {
            // Um degradê que anda: dá trabalho ao codificador.
            let mut nv12 = vec![128u8; w * h * 3 / 2];
            for y in 0..h {
                for x in 0..w {
                    nv12[y * w + x] = ((x + y + i as usize * 4) % 220 + 16) as u8;
                }
            }
            for f in cod.codificar(&nv12, i == 0) {
                let pacotes = empacotar(&f, MTU);
                for (k, p) in pacotes.iter().enumerate() {
                    let r = m.pacote(seq, i * 3000, k + 1 == pacotes.len(), p);
                    seq = seq.wrapping_add(1);
                    if let Some(q) = r.quadro {
                        decodificados.extend(dec.decodificar(&q));
                    }
                }
            }
        }
        assert!(!decodificados.is_empty(), "nenhum quadro decodificado");
        let q = &decodificados[0];
        assert_eq!((q.w, q.h), (w, h));
    }
}
