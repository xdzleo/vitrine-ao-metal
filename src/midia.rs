//! A mídia da ficha: o trailer de gameplay e as capturas de tela da loja.
//!
//! O QUE A LOJA DÁ: a Steam não serve mais MP4 inteiro; o trailer vem em DASH, um
//! arquivo de início (`init-stream`) e pedaços de três segundos (`chunk-stream`), todos
//! MP4 fragmentado. Juntar o início com os pedaços, na ordem, dá um MP4 que o próprio
//! Windows toca. As capturas são JPG de 1920×1080.
//!
//! QUEM DECODIFICA: o Windows. O vídeo passa pelo Media Foundation (H.264 por hardware
//! quando a placa tem, sem codec embarcado), e as imagens pelo WIC, o mesmo das capas.
//! Tudo numa thread só dela: o laço de desenho só copia o último quadro pronto para a
//! textura da placa, uma cópia de 3,6 MB quando há quadro novo e nada quando não há.
//!
//! O VÍDEO É MUDO, como a vitrine de uma loja de console: ele toca sozinho atrás da
//! ficha, em laço, e para quando a ficha fecha ou a pessoa troca de imagem.
//!
//! O DISCO GUARDA O QUE JÁ VEIO (`%LOCALAPPDATA%\Vitrine\midia`): a segunda visita a uma
//! ficha toca na hora, sem rede.
//!
//! A MESMA TEXTURA ABRE A FOTO E O VÍDEO DO WHATSAPP (`Item::Foto`, `Item::Video`), da
//! tela cheia da conversa. Esse vídeo tem SOM (um segundo leitor do mesmo arquivo
//! entrega PCM ao alto-falante pelo `cpal`), toca uma vez e pausa. Nada é esticado: o
//! quadro entra inteiro na textura de 16:9, com barras pretas, e o vídeo gravado em pé
//! no celular (girado nos metadados) é desvirado.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{Interface, HSTRING};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Media::MediaFoundation::*;

/// O tamanho da textura da mídia: 720p, o mesmo do trailer escolhido.
pub const W: u32 = 1280;
pub const H: u32 = 720;
const PITCH: usize = W as usize * 4;
/// O maior tamanho de uma captura na placa: o da loja. A ficha a mostra na tela inteira.
const CAPTURA_W: u32 = 1920;
const CAPTURA_H: u32 = 1080;
/// Teto do download de um trailer: nenhum trailer de loja de 720p chega perto.
const MAX_TRAILER: usize = 160 * 1024 * 1024;
const MAX_CHUNKS: u32 = 160;

/// O que a ficha mostra: o trailer (o manifesto DASH) ou uma captura (o JPG).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Trailer(String),
    /// O micro trailer do mesmo manifesto: um MP4 curto, mudo, em laço.
    Micro(String),
    /// O trailer com a faixa de som dele (ver `Player::set_volume`), em laço.
    TrailerSom(String),
    Shot(String),
    /// Uma foto do disco.
    Foto(PathBuf),
    /// Um vídeo do disco, com som, uma vez.
    Video(PathBuf),
    /// Um vídeo do disco, mudo, em laço.
    Laco(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Loading,
    Showing,
    Failed,
    /// O vídeo chegou ao fim (o último quadro fica na tela).
    Ended,
}

struct Frame {
    generation: u64,
    quadro: Quadro,
}

/// Uma imagem pronta para a placa, em BGRA. O vídeo e as fotos vêm em W×H; a captura da
/// loja, no tamanho e na proporção dela.
pub struct Quadro {
    pub bgra: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl Quadro {
    fn de_video(bgra: Vec<u8>) -> Self {
        Self { bgra, w: W, h: H }
    }
}

/* A TROCA DE IMAGEM NA GALERIA. Trocar apagava a imagem da tela, mostrava o fundo do jogo
 * enquanto a nova era lida e acendia a nova do zero: cada LB ou RB dava uma piscada. Agora a
 * de antes fica até a nova estar pronta, a nova sobe na OUTRA vaga da placa e uma passa para
 * a outra. Só vale dentro da mesma ficha: a imagem de um jogo nunca fica atrás de outro. */
#[derive(Default)]
pub struct Palco {
    /// A vaga (0 ou 1) que está na tela.
    pub vaga: usize,
    dona: u32,
    trocando: Option<Instant>,
}

/// Passando disto, a troca avisa que está carregando.
const DEMORA: Duration = Duration::from_millis(700);

impl Palco {
    /// O item pedido mudou. `dona`: o jogo da ficha (0 fora dela); `mostrando`: há imagem na
    /// tela. Devolve se ela continua lá à espera da nova.
    pub fn mudou(&mut self, dona: u32, mostrando: bool, agora: Instant) -> bool {
        let fica = dona != 0 && dona == self.dona && mostrando;
        self.dona = dona;
        self.trocando = fica.then_some(agora);
        fica
    }
    /// O item novo não veio: devolve se a imagem de antes, que esperava por ele, deve sair.
    pub fn falhou(&mut self) -> bool {
        self.trocando.take().is_some()
    }
    /// A imagem nova só entra depois que a passagem anterior terminou: a vaga que ela ocupa
    /// ainda está sumindo na tela.
    pub fn pode_receber(&self, passando: bool) -> bool {
        self.trocando.is_none() || !passando
    }
    /// Um quadro vai para a placa. `true`: é o primeiro da troca, e foi para a outra vaga.
    pub fn chegou(&mut self) -> bool {
        let nova = self.trocando.take().is_some();
        if nova {
            self.vaga = 1 - self.vaga;
        }
        nova
    }
    pub fn demora(&self, agora: Instant) -> bool {
        self.trocando.is_some_and(|t| agora >= t + DEMORA)
    }
    /// Quando a espera vira demora, para o laço acordar.
    pub fn prazo(&self) -> Option<Instant> {
        self.trocando.map(|t| t + DEMORA)
    }
}

struct Shared {
    frame: Mutex<Option<Frame>>,
    status: AtomicU8,
    generation: AtomicU64,
    /// O vídeo do WhatsApp parado pela pessoa.
    paused: Arc<std::sync::atomic::AtomicBool>,
    /// Os bits do volume, de 0 a 1.
    volume: Arc<AtomicU32>,
}

impl Shared {
    fn current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::Acquire) == generation
    }
    fn set_status(&self, generation: u64, status: Status) {
        if self.current(generation) {
            self.status.store(status as u8, Ordering::Release);
            crate::wake::notify();
        }
    }
    /// Publica um quadro, se ele ainda é do item pedido. O anterior, não lido, sai.
    fn publish(&self, generation: u64, quadro: Quadro) {
        if !self.current(generation) {
            return;
        }
        if let Ok(mut slot) = self.frame.lock() {
            *slot = Some(Frame { generation, quadro });
        }
        self.status.store(Status::Showing as u8, Ordering::Release);
        crate::wake::notify();
    }
}

enum Cmd {
    Show(Item, u64),
    Stop,
}

/// O lado da tela: diz o que mostrar e recolhe o quadro pronto.
pub struct Player {
    tx: mpsc::Sender<Cmd>,
    shared: Arc<Shared>,
    current: Option<Item>,
    /// As capturas vizinhas, trazidas ao disco por outra thread (ver `adiantar`).
    vizinhas: Vec<String>,
    adianta: Option<mpsc::Sender<Vec<String>>>,
}

impl Player {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared { frame: Mutex::new(None), status: AtomicU8::new(0), generation: AtomicU64::new(0), paused: Default::default(), volume: Arc::new(AtomicU32::new(1.0f32.to_bits())) });
        let worker = shared.clone();
        let _ = std::thread::Builder::new().name("midia".into()).spawn(move || run(rx, worker));
        Self { tx, shared, current: None, vizinhas: Vec::new(), adianta: None }
    }

    /// As capturas ao lado da que está na tela: baixadas antes de serem pedidas, para o LB e
    /// o RB não esperarem a rede. A thread nasce na primeira ficha; só a última lista vale.
    pub fn adiantar(&mut self, vizinhas: Vec<String>) {
        if vizinhas.is_empty() || vizinhas == self.vizinhas {
            return;
        }
        self.vizinhas = vizinhas.clone();
        let tx = self.adianta.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let _ = std::thread::Builder::new().name("midia-adianta".into()).spawn(move || adiantar(rx));
            tx
        });
        let _ = tx.send(vizinhas);
    }

    /// Pede um item (ou nada). Devolve se mudou: a tela esquece o quadro antigo.
    pub fn show(&mut self, item: Option<Item>) -> bool {
        if self.current == item {
            return false;
        }
        self.current = item.clone();
        self.shared.paused.store(false, Ordering::Release);
        if matches!(item, Some(Item::Video(_))) {
            self.set_volume(1.0);
        }
        let generation = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut slot) = self.shared.frame.lock() {
            *slot = None;
        }
        match item {
            Some(item) => {
                self.shared.status.store(Status::Loading as u8, Ordering::Release);
                let _ = self.tx.send(Cmd::Show(item, generation));
            }
            None => {
                self.shared.status.store(Status::Idle as u8, Ordering::Release);
                let _ = self.tx.send(Cmd::Stop);
            }
        }
        true
    }

    /// Há quadro novo esperando? Barato: o laço pergunta antes de dormir.
    pub fn has_frame(&self) -> bool {
        self.shared.frame.lock().map(|s| s.is_some()).unwrap_or(false)
    }

    /// O quadro novo, se houver e ainda for do item pedido.
    pub fn take(&self) -> Option<Quadro> {
        let frame = self.shared.frame.lock().ok()?.take()?;
        self.shared.current(frame.generation).then_some(frame.quadro)
    }

    pub fn status(&self) -> Status {
        match self.shared.status.load(Ordering::Acquire) {
            1 => Status::Loading,
            2 => Status::Showing,
            3 => Status::Failed,
            4 => Status::Ended,
            _ => Status::Idle,
        }
    }

    /// Pausa ou continua o vídeo (o som junto).
    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Release);
    }

    /// O volume do que está tocando, de 0 a 1.
    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.store(volume.to_bits(), Ordering::Release);
    }

    pub fn paused(&self) -> bool {
        self.shared.paused.load(Ordering::Acquire)
    }

    /// Toca de novo o item atual, do começo.
    pub fn restart(&mut self) {
        if let Some(item) = self.current.take() {
            self.show(Some(item));
        }
    }
}

/* ------------------------------------------------------------------ */
/* A thread                                                           */
/* ------------------------------------------------------------------ */

fn root() -> Option<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?.join("Vitrine").join("midia");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Nome de arquivo estável para um endereço, sem a parte que muda (`?t=`).
fn cache_name(url: &str, ext: &str) -> String {
    let base = url.split('?').next().unwrap_or(url);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in base.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}.{ext}")
}

fn run(rx: mpsc::Receiver<Cmd>, shared: Arc<Shared>) {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Some(client) = cliente() else { return };
    let Some(dir) = root() else { return };
    // Quem já tinha a pasta grande de antes do teto: cabe nele na primeira abertura.
    podar(&dir, CACHE_MAX);
    let mut next: Option<Cmd> = None;
    loop {
        let cmd = match next.take() {
            Some(c) => c,
            None => match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            },
        };
        let (item, generation) = match cmd {
            Cmd::Stop => continue,
            Cmd::Show(item, generation) => (item, generation),
        };
        let result = match &item {
            Item::Shot(url) => show_shot(&rt, &client, &dir, url).map(|quadro| shared.publish(generation, quadro)),
            Item::Trailer(url) => play_trailer(&rt, &client, &dir, url, false, generation, &shared, &rx, &mut next),
            Item::TrailerSom(url) => play_trailer(&rt, &client, &dir, url, true, generation, &shared, &rx, &mut next),
            Item::Micro(url) => play_micro(&rt, &client, &dir, url, generation, &shared, &rx, &mut next),
            Item::Foto(path) => std::fs::read(path)
                .map_err(|e| format!("foto: {e}"))
                .and_then(|bytes| fit_image(&bytes))
                .map(|bgra| shared.publish(generation, Quadro::de_video(bgra))),
            Item::Laco(path) => loop {
                match decode_once(path, generation, &shared, &rx, &mut next, None, false) {
                    Ok(false) => {}
                    Ok(true) => break Ok(()),
                    Err(e) => break Err(e),
                }
            },
            Item::Video(path) => decode_once(path, generation, &shared, &rx, &mut next, Some(path), false).map(|interrupted| {
                if !interrupted {
                    shared.set_status(generation, Status::Ended);
                }
            }),
        };
        if let Err(error) = result {
            eprintln!("midia: {error}");
            shared.set_status(generation, Status::Failed);
        }
    }
    unsafe {
        let _ = MFShutdown();
    }
}

fn cliente() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(40))
        .user_agent("Vitrine/1.9 (+https://store.steampowered.com)")
        .build()
        .ok()
}

/// A thread de `Player::adiantar`: só baixa o que falta no disco.
fn adiantar(rx: mpsc::Receiver<Vec<String>>) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let (Some(client), Some(dir)) = (cliente(), root()) else { return };
    while let Ok(lista) = rx.recv() {
        let mut lista = rx.try_iter().last().unwrap_or(lista);
        while !lista.is_empty() {
            let url = lista.remove(0);
            if !dir.join(cache_name(&url, "jpg")).exists() {
                let _ = captura(&rt, &client, &dir, &url);
            }
            // Andou enquanto isso: as vizinhas agora são outras.
            if let Some(nova) = rx.try_iter().last() {
                lista = nova;
            }
        }
    }
}

async fn get(client: &reqwest::Client, url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let response = client.get(url).send().await.map_err(|e| format!("rede: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("{} em {url}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|e| format!("rede: {e}"))?;
    if bytes.len() > limit {
        return Err("arquivo grande demais".into());
    }
    Ok(bytes.to_vec())
}

/// O arquivo da captura, do disco ou da rede.
fn captura(rt: &tokio::runtime::Runtime, client: &reqwest::Client, dir: &Path, url: &str) -> Result<Vec<u8>, String> {
    let path = dir.join(cache_name(url, "jpg"));
    if let Ok(b) = std::fs::read(&path) {
        tocar(&path);
        return Ok(b);
    }
    let b = rt.block_on(get(client, url, 12 * 1024 * 1024))?;
    // Pelo `.part`: um JPG cortado no meio (o PC desligou) ficava no cache e falhava
    // em toda visita, sem nunca ser baixado de novo.
    let _ = gravar(&path, &b);
    Ok(b)
}

fn show_shot(rt: &tokio::runtime::Runtime, client: &reqwest::Client, dir: &Path, url: &str) -> Result<Quadro, String> {
    abrir_captura(&captura(rt, client, dir, url)?)
}

/// A captura no tamanho dela, até `CAPTURA_W`×`CAPTURA_H`. Ela era esticada para 16:9: a dos
/// Clássicos (4:3, ou em pé) saía deformada, e a de 1080p, borrada pela redução a 720p.
fn abrir_captura(bytes: &[u8]) -> Result<Quadro, String> {
    let (iw, ih) = crate::covers::image_size(bytes).map_err(|e| format!("imagem: {e}"))?;
    if iw == 0 || ih == 0 {
        return Err("imagem vazia".into());
    }
    let k = (CAPTURA_W as f32 / iw as f32).min(CAPTURA_H as f32 / ih as f32).min(1.0);
    let lado = |v: u32| ((v as f32 * k).round() as u32).max(1);
    let (w, h) = (lado(iw), lado(ih));
    let mut bgra = crate::covers::decode_to_rgba(bytes, w, h).map_err(|e| format!("imagem: {e}"))?;
    // RGBA do WIC para o BGRA da textura (o mesmo formato do vídeo).
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Ok(Quadro { bgra, w, h })
}

/// O maior retângulo com a proporção da imagem dentro de W×H, centrado (lados pares).
fn fit(w: usize, h: usize) -> (usize, usize, usize, usize) {
    if w == 0 || h == 0 {
        return (0, 0, W as usize, H as usize);
    }
    let (mut tw, mut th) = (W as usize, H as usize);
    if w * th > h * tw {
        th = (tw * h / w).max(2) & !1;
    } else {
        tw = (th * w / h).max(2) & !1;
    }
    ((W as usize - tw) / 2, (H as usize - th) / 2, tw, th)
}

/// O menor tamanho com a proporção da imagem que enche W×H (lados pares). O canto é zero:
/// quem corta a sobra é `copy_frame`.
fn cobre(w: usize, h: usize) -> (usize, usize, usize, usize) {
    let (bw, bh) = (W as usize, H as usize);
    if w == 0 || h == 0 {
        return (0, 0, bw, bh);
    }
    let par = |v: usize| (v + 1) & !1;
    if w * bh > h * bw { (0, 0, par((bh * w).div_ceil(h)), bh) } else { (0, 0, bw, par((bw * h).div_ceil(w))) }
}

/// Uma foto qualquer inteira na textura, com barras pretas, sem esticar.
fn fit_image(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = crate::covers::image_size(bytes).map_err(|e| format!("imagem: {e}"))?;
    let (x0, y0, tw, th) = fit(w as usize, h as usize);
    let rgba = crate::covers::decode_to_rgba(bytes, tw as u32, th as u32).map_err(|e| format!("imagem: {e}"))?;
    let mut out = vec![0u8; PITCH * H as usize];
    for y in 0..th {
        let src = &rgba[y * tw * 4..(y + 1) * tw * 4];
        let dst = &mut out[(y0 + y) * PITCH + x0 * 4..(y0 + y) * PITCH + (x0 + tw) * 4];
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], 255]);
        }
    }
    Ok(out)
}

/* ---------------- trailer: DASH para MP4 ---------------- */

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

/// `PT1M23.5S` em segundos.
fn iso_seconds(value: &str) -> Option<f64> {
    let rest = value.strip_prefix("PT")?;
    let (mut total, mut number) = (0.0, String::new());
    for c in rest.chars() {
        match c {
            'H' => { total += number.parse::<f64>().ok()? * 3600.0; number.clear(); }
            'M' => { total += number.parse::<f64>().ok()? * 60.0; number.clear(); }
            'S' => { total += number.parse::<f64>().ok()?; number.clear(); }
            _ => number.push(c),
        }
    }
    Some(total)
}

/// Os endereços do início e dos pedaços da versão de vídeo mais perto de 720p, ou do som
/// (`tipo` é o `contentType` do manifesto).
fn dash_plan(mpd: &str, mpd_url: &str, tipo: &str) -> Result<Vec<String>, String> {
    // `attr` já procura o primeiro ` nome="` do texto; cortar um byte antes do achado
    // caía no meio de uma letra acentuada (e no zero, abaixo do começo).
    let total = attr(mpd, "mediaPresentationDuration").and_then(iso_seconds)
        .ok_or("manifesto sem duração")?;
    let video = mpd.split("<AdaptationSet").find(|s| s.contains(&format!("contentType=\"{tipo}\""))).ok_or("manifesto sem essa faixa")?;
    let mut best: Option<(&str, u32)> = None;
    for rep in video.split("<Representation").skip(1) {
        let tag = &rep[..rep.find('>').unwrap_or(rep.len())];
        let Some(height) = attr(tag, "height").and_then(|h| h.parse::<u32>().ok()).or((tipo != "video").then_some(H)) else { continue };
        let score = |h: u32| if h <= H { H - h } else { (h - H) * 4 };
        if best.is_none_or(|(_, b)| score(height) < score(b)) {
            best = Some((rep, height));
        }
    }
    let (rep, _) = best.ok_or("manifesto sem versões de vídeo")?;
    let rep_tag = &rep[..rep.find('>').unwrap_or(rep.len())];
    let id = attr(rep_tag, "id").ok_or("versão sem id")?;
    let tpl_at = rep.find("<SegmentTemplate").ok_or("versão sem modelo")?;
    let tpl = &rep[tpl_at..rep[tpl_at..].find('>').map_or(rep.len(), |e| tpl_at + e)];
    let init = attr(tpl, "initialization").ok_or("sem início")?;
    let media = attr(tpl, "media").ok_or("sem pedaços")?;
    let timescale = attr(tpl, "timescale").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
    let start = attr(tpl, "startNumber").and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
    let count = match attr(tpl, "duration").and_then(|v| v.parse::<f64>().ok()) {
        Some(d) => ((total / (d / timescale)).ceil() as u32).clamp(1, MAX_CHUNKS),
        /* A LINHA DO TEMPO (os trailers do Xbox): cada `<S d=".." r="..">` são 1 + r pedaços
         * de `d`. O `r="-1"` repete até o fim da duração total. */
        None => {
            let corpo = &rep[tpl_at..];
            let linha = corpo.find("<SegmentTimeline").map(|i| &corpo[i..corpo.find("</SegmentTimeline>").unwrap_or(corpo.len())]).ok_or("sem duração do pedaço")?;
            let (mut n, mut tempo) = (0u32, 0.0f64);
            for s in linha.split("<S ").skip(1) {
                let tag = &s[..s.find('>').unwrap_or(s.len())];
                let d = attr(&format!(" {tag}"), "d").and_then(|v| v.parse::<f64>().ok()).ok_or("pedaço sem duração")? / timescale;
                let r = attr(&format!(" {tag}"), "r").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                let vezes = if r < 0 { ((total - tempo) / d).ceil().max(1.0) as u32 } else { r as u32 + 1 };
                n += vezes;
                tempo += d * vezes as f64;
            }
            n.clamp(1, MAX_CHUNKS)
        }
    };
    let base = &mpd_url[..mpd_url.split('?').next().unwrap_or(mpd_url).rfind('/').ok_or("endereço do manifesto")? + 1];
    let fill = |t: &str, n: u32| {
        let t = t.replace("$RepresentationID$", id);
        match (t.find("$Number"), t.find("$Number").and_then(|i| t[i + 1..].find('$').map(|e| i + 1 + e))) {
            (Some(a), Some(b)) => {
                let spec = &t[a + 7..b];
                let width = spec.strip_prefix('%').and_then(|s| s.strip_prefix('0')).and_then(|s| s.strip_suffix('d')).and_then(|w| w.parse::<usize>().ok()).unwrap_or(0);
                format!("{base}{}{:0width$}{}", &t[..a], n, &t[b + 1..])
            }
            _ => format!("{base}{t}"),
        }
    };
    let mut urls = vec![fill(init, 0)];
    urls.extend((start..start + count).map(|n| fill(media, n)));
    Ok(urls)
}

#[allow(clippy::too_many_arguments)]
fn play_trailer(
    rt: &tokio::runtime::Runtime,
    client: &reqwest::Client,
    dir: &Path,
    mpd_url: &str,
    com_som: bool,
    generation: u64,
    shared: &Shared,
    rx: &mpsc::Receiver<Cmd>,
    next: &mut Option<Cmd>,
) -> Result<(), String> {
    let path = dir.join(cache_name(mpd_url, "mp4"));
    // Outro pedido no meio do caminho: guarda e sai, sem erro.
    let interrupted = |next: &mut Option<Cmd>| {
        if let Ok(cmd) = rx.try_recv() {
            *next = Some(cmd);
            return true;
        }
        !shared.current(generation)
    };
    let som = dir.join(cache_name(mpd_url, "som.mp4"));
    // O som que falta não segura o vídeo: sem ele, toca mudo.
    let faixas = [("video", &path), ("audio", &som)];
    for (tipo, path) in faixas.into_iter().take(1 + com_som as usize).filter(|(_, p)| !p.exists()) {
        match baixar_faixa(rt, client, mpd_url, tipo, path, || interrupted(next)) {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(e) if tipo == "audio" => eprintln!("midia: som do trailer: {e}"),
            Err(e) => return Err(e),
        }
    }
    // Toca em laço até outro pedido.
    let som = Some(som.as_path()).filter(|s| com_som && s.exists());
    tocar(&path);
    if let Some(som) = som {
        tocar(som);
    }
    loop {
        if decode_once(&path, generation, shared, rx, next, som, com_som)? {
            return Ok(());
        }
    }
}

/// O micro trailer mora na mesma pasta do manifesto, num MP4 pronto.
fn endereco_micro(mpd_url: &str) -> Option<String> {
    let base = mpd_url.split('?').next()?;
    Some(format!("{}/microtrailer.mp4", &base[..base.rfind('/')?]))
}

#[allow(clippy::too_many_arguments)]
fn play_micro(
    rt: &tokio::runtime::Runtime,
    client: &reqwest::Client,
    dir: &Path,
    mpd_url: &str,
    generation: u64,
    shared: &Shared,
    rx: &mpsc::Receiver<Cmd>,
    next: &mut Option<Cmd>,
) -> Result<(), String> {
    let url = endereco_micro(mpd_url).ok_or("endereço do manifesto")?;
    let path = dir.join(cache_name(&url, "mp4"));
    if !path.exists() {
        gravar(&path, &rt.block_on(get(client, &url, MAX_TRAILER))?)?;
    }
    tocar(&path);
    loop {
        if decode_once(&path, generation, shared, rx, next, None, true)? {
            return Ok(());
        }
    }
}

fn gravar(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Um nome por gravação: a captura da tela e a adiantada podem ser a mesma, ao mesmo tempo.
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let tmp = path.with_extension(format!("{}.part", VEZ.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tmp, bytes).map_err(|e| format!("disco: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("disco: {e}"))?;
    if let Some(dir) = path.parent() {
        podar(dir, CACHE_MAX);
    }
    Ok(())
}

/* O DISCO TEM TETO. Os trailers baixam sozinhos (o foco parado numa capa, o vídeo de fundo
 * da Home), de 20 a 160 MB cada, e sem teto a pasta crescia um trailer por jogo olhado,
 * para sempre: dezenas de gigas em semanas de uso. Passando do teto, saem os usados há
 * mais tempo (`tocar` marca o uso). */
const CACHE_MAX: u64 = 2 * 1024 * 1024 * 1024;

/// O arquivo é desta mídia (`cache_name`, ou a sobra de um `gravar` interrompido)? A pasta
/// é dividida com as artes da ficha, os logos e as marcas de falta, que não são daqui.
fn da_midia(nome: &str) -> bool {
    let Some((base, ext)) = nome.split_once('.') else { return false };
    base.len() == 16 && base.bytes().all(|b| b.is_ascii_hexdigit()) && (matches!(ext, "mp4" | "som.mp4" | "jpg" | "part") || ext.ends_with(".part"))
}

/// Apaga os arquivos da mídia usados há mais tempo até o total caber em `limite`.
fn podar(dir: &Path, limite: u64) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    let mut arquivos: Vec<(std::time::SystemTime, u64, PathBuf)> = entradas
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(da_midia))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = arquivos.iter().map(|a| a.1).sum();
    if total <= limite {
        return;
    }
    arquivos.sort();
    for (_, tamanho, caminho) in arquivos {
        if total <= limite {
            break;
        }
        // Aberto pelo tocador agora: o Windows recusa, e ele fica.
        if std::fs::remove_file(&caminho).is_ok() {
            total -= tamanho;
        }
    }
}

/// Usado agora: vai para o fim da fila de `podar`.
fn tocar(path: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(path) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

/// Uma faixa do trailer (vídeo ou som) inteira no disco. `false`: chegou outro pedido.
fn baixar_faixa(rt: &tokio::runtime::Runtime, client: &reqwest::Client, mpd_url: &str, tipo: &str, path: &Path, mut interrupted: impl FnMut() -> bool) -> Result<bool, String> {
    let mpd = String::from_utf8(rt.block_on(get(client, mpd_url, 1024 * 1024))?).map_err(|_| "manifesto ilegível")?;
    let urls = dash_plan(&mpd, mpd_url, tipo)?;
    let mut file = Vec::with_capacity(24 * 1024 * 1024);
    for (n, url) in urls.iter().enumerate() {
        if interrupted() {
            return Ok(false);
        }
        match rt.block_on(get(client, url, MAX_TRAILER)) {
            Ok(part) => file.extend_from_slice(&part),
            // Um pedaço a mais no fim (duração arredondada para cima) pode não existir.
            Err(_) if n + 1 == urls.len() && n > 1 => break,
            Err(e) => return Err(e),
        }
        if file.len() > MAX_TRAILER {
            return Err("trailer grande demais".into());
        }
    }
    gravar(path, &file)?;
    Ok(true)
}

/// Toca o arquivo uma vez. Devolve `true` se foi interrompido por outro pedido.
/// Com `sound`, o som desse arquivo (o próprio vídeo, ou a faixa à parte) sai junto.
/// Com `cobrir` (o fundo do PS5ish), o quadro enche a textura e a sobra é cortada, como o
/// `UniformToFill` do original; sem, entra inteiro, com barras.
fn decode_once(path: &Path, generation: u64, shared: &Shared, rx: &mpsc::Receiver<Cmd>, next: &mut Option<Cmd>, sound: Option<&Path>, cobrir: bool) -> Result<bool, String> {
    let mf = |e: windows::core::Error| format!("vídeo: {e}");
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 2).map_err(mf)?;
        let attrs = attrs.ok_or("vídeo: atributos")?;
        // Conversão de cor (YUV → RGB) e escala feitas pelo processador de vídeo do Windows.
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).map_err(mf)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs).map_err(mf)?;
        let first_video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(mf)?;
        reader.SetStreamSelection(first_video, true).map_err(mf)?;
        // O tamanho e o giro gravados: o quadro entra inteiro, sem esticar.
        let native = reader.GetNativeMediaType(first_video, 0).map_err(mf)?;
        let native_size = native.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(((W as u64) << 32) | H as u64);
        let (nw, nh) = ((native_size >> 32) as usize, (native_size & 0xffff_ffff) as usize);
        // O MF conta o giro no sentido anti-horário; para mostrar, gira-se no horário.
        let turn = (360 - native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0) % 360) % 360;
        let (dw, dh) = if turn % 180 == 90 { (nh, nw) } else { (nw, nh) };
        let cobrir = cobrir && turn == 0;
        let rect = if cobrir { cobre(dw, dh) } else { fit(dw, dh) };
        let wanted = MFCreateMediaType().map_err(mf)?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(mf)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(mf)?;
        // Sem giro, o processador do Windows já reduz com filtro bom; com giro, vem no
        // tamanho gravado e a cópia gira e reduz.
        let ask = if turn == 0 { (rect.2, rect.3) } else { (nw, nh) };
        wanted.SetUINT64(&MF_MT_FRAME_SIZE, ((ask.0 as u64) << 32) | ask.1 as u64).map_err(mf)?;
        reader.SetCurrentMediaType(first_video, None, &wanted).map_err(mf)?;
        let actual = reader.GetCurrentMediaType(first_video).map_err(mf)?;
        let size = actual.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(((ask.0 as u64) << 32) | ask.1 as u64);
        let (fw, fh) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
        let default_stride = actual.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|v| v as i32).unwrap_or(fw as i32 * 4);
        let place = Place { x0: rect.0, y0: rect.1, w: rect.2, h: rect.3, turn };
        let _audio = sound.map(|som| crate::midia_som::Som::abrir(som, shared.paused.clone(), shared.volume.clone()));
        let mut started = Instant::now();
        let mut first_ts: Option<i64> = None;
        loop {
            // Parado: o relógio do vídeo para junto (o som para sozinho).
            if shared.paused.load(Ordering::Acquire) {
                let parou = Instant::now();
                while shared.paused.load(Ordering::Acquire) {
                    match rx.recv_timeout(Duration::from_millis(40)) {
                        Ok(cmd) => {
                            *next = Some(cmd);
                            return Ok(true);
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(true),
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
                started += parou.elapsed();
            }
            let mut flags = 0u32;
            let mut ts = 0i64;
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(first_video, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample)).map_err(mf)?;
            // Com erro o leitor não traz quadro nem fim: seguir lendo seria um laço sem fim.
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("o leitor de mídia parou com erro".into());
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(false);
            }
            let Some(sample) = sample else { continue };
            let t0 = *first_ts.get_or_insert(ts);
            let due = started + Duration::from_nanos(((ts - t0).max(0) as u64) * 100);
            let now = Instant::now();
            // Atrasado demais (a máquina engasgou): este quadro não vale a cópia.
            if now > due + Duration::from_millis(120) {
                continue;
            }
            if due > now {
                match rx.recv_timeout(due - now) {
                    Ok(cmd) => {
                        *next = Some(cmd);
                        return Ok(true);
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(true),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            if !shared.current(generation) {
                return Ok(true);
            }
            let buffer = sample.ConvertToContiguousBuffer().map_err(mf)?;
            let mut out = vec![0u8; PITCH * H as usize];
            if let Ok(two_d) = buffer.cast::<IMF2DBuffer>() {
                let mut scan0 = std::ptr::null_mut();
                let mut pitch = 0i32;
                two_d.Lock2D(&mut scan0, &mut pitch).map_err(mf)?;
                copy_frame(scan0, pitch as isize, fw, fh, &mut out, place);
                let _ = two_d.Unlock2D();
            } else {
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(mf)?;
                let stride = default_stride as isize;
                let start = if stride < 0 { ptr.offset((-stride) * (fh as isize - 1)) } else { ptr };
                if len as usize >= fw * fh * 4 {
                    copy_frame(start, stride, fw, fh, &mut out, place);
                }
                let _ = buffer.Unlock();
            }
            shared.publish(generation, Quadro::de_video(out));
        }
    }
}

/// Onde o quadro entra na textura, e quanto ele gira (graus, horário).
#[derive(Clone, Copy)]
struct Place {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    turn: u32,
}

/// Copia um quadro BGRX para o retângulo da saída de W×H (o resto fica preto). No
/// tamanho certo e sem giro, linha a linha; senão, pelo vizinho mais próximo.
unsafe fn copy_frame(scan0: *const u8, pitch: isize, fw: usize, fh: usize, out: &mut [u8], at: Place) {
    if scan0.is_null() || fw == 0 || fh == 0 || at.w == 0 || at.h == 0 {
        return;
    }
    let opaque = |px: &mut [u8]| px[3] = 255;
    // Maior que a textura (`cobre`): só o meio dele entra.
    if at.turn == 0 && (at.w > W as usize || at.h > H as usize) {
        let (cx, cy) = ((at.w - W as usize) / 2, (at.h - H as usize) / 2);
        for y in 0..H as usize {
            let sy = ((y + cy) * fh / at.h).min(fh - 1);
            let src = scan0.offset(pitch * sy as isize);
            let row = &mut out[y * PITCH..y * PITCH + W as usize * 4];
            if fw == at.w {
                std::ptr::copy_nonoverlapping(src.add(cx * 4), row.as_mut_ptr(), W as usize * 4);
            } else {
                for (x, px) in row.chunks_exact_mut(4).enumerate() {
                    let sx = ((x + cx) * fw / at.w).min(fw - 1);
                    std::ptr::copy_nonoverlapping(src.add(sx * 4), px.as_mut_ptr(), 4);
                }
            }
            row.chunks_exact_mut(4).for_each(opaque);
        }
        return;
    }
    if at.turn == 0 && fw == at.w && fh == at.h {
        for y in 0..fh {
            let src = scan0.offset(pitch * y as isize);
            let row = &mut out[(at.y0 + y) * PITCH + at.x0 * 4..(at.y0 + y) * PITCH + (at.x0 + fw) * 4];
            std::ptr::copy_nonoverlapping(src, row.as_mut_ptr(), fw * 4);
            row.chunks_exact_mut(4).for_each(opaque);
        }
        return;
    }
    for y in 0..at.h {
        for x in 0..at.w {
            // (u, v) no quadro mostrado → (sx, sy) no quadro gravado.
            let (sx, sy) = match at.turn {
                90 => (y * fw / at.h, fh - 1 - (x * fh / at.w).min(fh - 1)),
                180 => (fw - 1 - (x * fw / at.w).min(fw - 1), fh - 1 - (y * fh / at.h).min(fh - 1)),
                270 => (fw - 1 - (y * fw / at.h).min(fw - 1), x * fh / at.w),
                _ => (x * fw / at.w, y * fh / at.h),
            };
            let (sx, sy) = (sx.min(fw - 1), sy.min(fh - 1));
            let dst = (at.y0 + y) * PITCH + (at.x0 + x) * 4;
            std::ptr::copy_nonoverlapping(scan0.offset(pitch * sy as isize).add(sx * 4), out.as_mut_ptr().add(dst), 4);
            out[dst + 3] = 255;
        }
    }
}

/* ------------------------------------------------------------------ */
/* A textura na placa                                                 */
/* ------------------------------------------------------------------ */

/// Uma textura BGRA e o buffer de envio dela, mapeado de vez. O laço
/// espera a placa no fim de todo quadro, então um buffer só nunca é sobrescrito
/// enquanto a placa ainda lê dele.
pub struct MediaTexture {
    texture: ID3D12Resource,
    /// `None` depois de `soltar_envio`: a textura fica, a memória de envio sai.
    upload: Option<ID3D12Resource>,
    mapped: *mut u8,
    w: u32,
    h: u32,
}

impl MediaTexture {
    /// Põe um quadro na vaga; se o tamanho mudou, a textura é refeita. A placa já terminou
    /// os quadros anteriores (o laço espera), então a de antes pode sair.
    pub unsafe fn subir(vaga: &mut Option<Self>, device: &ID3D12Device, srv: D3D12_CPU_DESCRIPTOR_HANDLE, cmd: &ID3D12GraphicsCommandList, bgra: &[u8], w: u32, h: u32) -> bool {
        if vaga.as_ref().is_none_or(|t| (t.w, t.h) != (w, h)) {
            match Self::new(device, srv, w, h) {
                Ok(nova) => *vaga = Some(nova),
                Err(e) => {
                    eprintln!("midia: textura de {w}x{h}: {e}");
                    return false;
                }
            }
        }
        if let Some(t) = vaga {
            t.upload(cmd, bgra);
        }
        true
    }

    /// O envio exige linhas alinhadas em 256 bytes: na largura que não é múltipla de 64,
    /// cada linha leva uma sobra.
    fn passo(w: u32) -> u32 {
        (w * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT)
    }

    pub unsafe fn new(device: &ID3D12Device, srv: D3D12_CPU_DESCRIPTOR_HANDLE, w: u32, h: u32) -> windows::core::Result<Self> {
        let mut texture: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: w as u64,
                Height: h,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                ..Default::default()
            },
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            None,
            &mut texture,
        )?;
        let texture = texture.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        device.CreateShaderResourceView(
            &texture,
            Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            }),
            srv,
        );
        let upload = crate::create_upload_buffer(device, Self::passo(w) as u64 * h as u64)?;
        let mut mapped = std::ptr::null_mut();
        upload.Map(0, None, Some(&mut mapped))?;
        Ok(Self { texture, upload: Some(upload), mapped: mapped as *mut u8, w, h })
    }

    /// Copia um quadro BGRA de W×H para a textura, na lista de comandos do quadro.
    pub unsafe fn upload(&mut self, cmd: &ID3D12GraphicsCommandList, bgra: &[u8]) {
        let bytes = (self.w * 4 * self.h) as usize;
        let Some(upload) = self.upload.as_ref() else { return };
        if bgra.len() < bytes || self.mapped.is_null() {
            return;
        }
        let (linha, passo) = ((self.w * 4) as usize, Self::passo(self.w) as usize);
        if linha == passo {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), self.mapped, bytes);
        } else {
            for y in 0..self.h as usize {
                std::ptr::copy_nonoverlapping(bgra.as_ptr().add(y * linha), self.mapped.add(y * passo), linha);
            }
        }
        cmd.ResourceBarrier(&[crate::barrier(&self.texture, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(upload.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_B8G8R8A8_UNORM, Width: self.w, Height: self.h, Depth: 1, RowPitch: Self::passo(self.w) },
                },
            },
        };
        let destination = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(self.texture.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        cmd.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
        // As duas referências do COM saem aqui; `ManuallyDrop` não as solta sozinho.
        let _ = std::mem::ManuallyDrop::into_inner(source.pResource);
        let _ = std::mem::ManuallyDrop::into_inner(destination.pResource);
        cmd.ResourceBarrier(&[crate::barrier(&self.texture, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
    }

    /// Para a textura que sobe uma vez só: devolve a memória de envio. Só depois que a placa
    /// terminou o quadro da cópia (o laço espera a placa a cada quadro).
    pub unsafe fn soltar_envio(&mut self) {
        if let Some(upload) = self.upload.take() {
            upload.Unmap(0, None);
        }
        self.mapped = std::ptr::null_mut();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifesto_do_xbox_com_linha_do_tempo() {
        let mpd = r#"<MPD mediaPresentationDuration="PT32.199S"><Period>
<AdaptationSet contentType="video" mimeType="video/mp4">
<Representation id="2" bandwidth="1" width="1280" height="720" codecs="avc1">
<SegmentTemplate media="Video/2/segment_$Number$.cmfv" initialization="Video/2/init.cmfi" timescale="1000">
<SegmentTimeline><S t="0" d="7000" r="3"/><S t="28000" d="4199"/></SegmentTimeline></SegmentTemplate></Representation>
</AdaptationSet></Period></MPD>"#;
        let urls = dash_plan(mpd, "https://cdn.trailers.xboxservices.com/x/manifest.mpd", "video").unwrap();
        assert_eq!(urls.len(), 6, "o início e 5 pedaços");
        assert_eq!(urls[0], "https://cdn.trailers.xboxservices.com/x/Video/2/init.cmfi");
        assert_eq!(urls[1], "https://cdn.trailers.xboxservices.com/x/Video/2/segment_1.cmfv");
        assert_eq!(urls[5], "https://cdn.trailers.xboxservices.com/x/Video/2/segment_5.cmfv");
    }

    #[test]
    fn dash_plan_picks_720p_and_numbers_the_chunks() {
        let mpd = r#"<MPD mediaPresentationDuration="PT49.6S"><Period>
<AdaptationSet id="0" contentType="video">
<Representation id="0" width="1920" height="1080"><SegmentTemplate timescale="1000000" duration="3000000" initialization="dash_h264/init-stream$RepresentationID$.m4s" media="dash_h264/chunk-stream$RepresentationID$-$Number%05d$.m4s" startNumber="1"></SegmentTemplate></Representation>
<Representation id="1" width="1280" height="720"><SegmentTemplate timescale="1000000" duration="3000000" initialization="dash_h264/init-stream$RepresentationID$.m4s" media="dash_h264/chunk-stream$RepresentationID$-$Number%05d$.m4s" startNumber="1"></SegmentTemplate></Representation>
</AdaptationSet><AdaptationSet id="1" contentType="audio"></AdaptationSet></Period></MPD>"#;
        let urls = dash_plan(mpd, "https://v.example/t/1/dash_h264.mpd?t=9", "video").unwrap();
        assert_eq!(urls[0], "https://v.example/t/1/dash_h264/init-stream1.m4s");
        assert_eq!(urls[1], "https://v.example/t/1/dash_h264/chunk-stream1-00001.m4s");
        assert_eq!(urls.len(), 1 + 17);
        assert_eq!(urls[17], "https://v.example/t/1/dash_h264/chunk-stream1-00017.m4s");
    }

    #[test]
    fn o_video_de_fundo_enche_a_tela_e_corta_a_sobra() {
        for (w, h) in [(1920, 1080), (600, 338), (2560, 1080), (640, 480), (720, 1280)] {
            let (_, _, tw, th) = cobre(w, h);
            assert!(tw >= W as usize && th >= H as usize && (tw == W as usize || th == H as usize), "{w}x{h}: {tw}x{th}");
        }
        assert_eq!(cobre(1920, 1080), (0, 0, W as usize, H as usize));
        // Cada coluna com a sua cor: nenhuma borda preta, e o meio continua no meio.
        let (_, _, tw, th) = cobre(2560, 1080);
        let quadro: Vec<u8> = (0..tw * th).flat_map(|i| [10 + ((i % tw) * 200 / tw) as u8, 50, 60, 0]).collect();
        let mut out = vec![0u8; PITCH * H as usize];
        unsafe { copy_frame(quadro.as_ptr(), tw as isize * 4, tw, th, &mut out, Place { x0: 0, y0: 0, w: tw, h: th, turn: 0 }) };
        let em = |x: usize, y: usize| out[y * PITCH + x * 4];
        assert!(em(0, 0) > 10 && em(W as usize - 1, H as usize - 1) > em(0, 0));
        assert!((em(W as usize / 2, 300) as i32 - 110).abs() <= 1);
    }

    #[test]
    fn o_som_e_o_micro_trailer_saem_do_mesmo_manifesto() {
        let mpd = r#"<MPD mediaPresentationDuration="PT5S"><AdaptationSet id="0" contentType="video"></AdaptationSet>
<AdaptationSet id="1" contentType="audio"><Representation id="4" bandwidth="128000"><SegmentTemplate timescale="1" duration="3" initialization="dash_h264/init-stream$RepresentationID$.m4s" media="dash_h264/chunk-stream$RepresentationID$-$Number%05d$.m4s" startNumber="1"></SegmentTemplate></Representation></AdaptationSet></MPD>"#;
        let url = "https://v.example/t/1/dash_h264.mpd?t=9";
        let urls = dash_plan(mpd, url, "audio").unwrap();
        assert_eq!(urls, ["https://v.example/t/1/dash_h264/init-stream4.m4s", "https://v.example/t/1/dash_h264/chunk-stream4-00001.m4s", "https://v.example/t/1/dash_h264/chunk-stream4-00002.m4s"]);
        assert_eq!(endereco_micro(url).as_deref(), Some("https://v.example/t/1/microtrailer.mp4"));
    }

    #[test]
    fn iso_durations() {
        assert_eq!(iso_seconds("PT49.6S"), Some(49.6));
        assert_eq!(iso_seconds("PT1M2S"), Some(62.0));
        assert_eq!(iso_seconds("PT1H0M0S"), Some(3600.0));
    }

    /// Manifesto torto (a duração colada numa letra acentuada) não derruba o programa.
    #[test]
    fn manifesto_torto_nao_derruba() {
        assert!(dash_plan("émediaPresentationDuration=\"PT5S\"", "https://v.example/a.mpd", "video").is_err());
        assert!(dash_plan("mediaPresentationDuration=\"PT5S\"", "https://v.example/a.mpd", "video").is_err());
    }

    /// A pasta da mídia cabe no teto, os usados há mais tempo saem primeiro, e o que não é
    /// desta mídia (as artes da ficha, os logos, as marcas) nunca é apagado.
    #[test]
    fn a_imagem_de_antes_espera_a_nova_na_mesma_ficha() {
        let t = Instant::now();
        let mut p = Palco::default();
        // A primeira da ficha não tem ninguém para esperar.
        assert!(!p.mudou(10, false, t));
        assert!(!p.chegou() && p.vaga == 0);
        // RB: a de antes fica, e a nova sobe na outra vaga, uma vez só.
        assert!(p.mudou(10, true, t));
        assert!(p.pode_receber(false));
        assert!(p.chegou() && p.vaga == 1);
        // Os quadros seguintes do trailer reescrevem a mesma vaga, mesmo com a passagem andando.
        assert!(p.pode_receber(true) && !p.chegou() && p.vaga == 1);
        // RB de novo no meio da passagem: a vaga que ainda some na tela não é reescrita.
        assert!(p.mudou(10, true, t));
        assert!(!p.pode_receber(true) && p.pode_receber(false));
        // A nova não veio: a de antes sai uma vez, e a próxima acende do zero.
        assert!(p.falhou() && !p.falhou());
        assert!(!p.mudou(10, false, t));
        assert!(!p.chegou());
        // Outro jogo, ou a saída da ficha: nunca a imagem do anterior.
        assert!(!p.mudou(20, true, t));
        assert!(!p.mudou(0, true, t) && !p.mudou(0, true, t));
    }

    #[test]
    fn so_a_troca_demorada_avisa_que_carrega() {
        let t = Instant::now();
        let mut p = Palco::default();
        p.mudou(10, false, t);
        assert!(p.prazo().is_none() && !p.demora(t + DEMORA * 2), "sem imagem na tela, o aviso é imediato e não é daqui");
        p.mudou(10, true, t);
        assert!(!p.demora(t) && p.demora(t + DEMORA) && p.prazo() == Some(t + DEMORA));
        p.chegou();
        assert!(!p.demora(t + DEMORA) && p.prazo().is_none());
    }

    #[test]
    fn a_captura_fica_na_proporcao_dela() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        // BMP de 24 bits, sem compressão: (largura, altura) → o que sobe à placa.
        let bmp = |w: u32, h: u32| {
            let linha = (w * 3).next_multiple_of(4);
            let mut b = Vec::new();
            b.extend(b"BM");
            for v in [54 + linha * h, 0, 54, 40, w, h] { b.extend(v.to_le_bytes()); }
            b.extend([1, 0, 24, 0]);
            for v in [0, linha * h, 2835, 2835, 0, 0] { b.extend(v.to_le_bytes()); }
            // Azul no BMP é o primeiro byte, como no BGRA que sai.
            b.extend((0..h).flat_map(|_| (0..linha).map(|x| if x < w * 3 { [200u8, 100, 50][x as usize % 3] } else { 0 })));
            b
        };
        for ((w, h), esperado) in [((640, 480), (640, 480)), ((256, 384), (256, 384)), ((1920, 1080), (1920, 1080)), ((3840, 2160), (1920, 1080)), ((1001, 333), (1001, 333))] {
            let q = abrir_captura(&bmp(w, h)).unwrap();
            assert_eq!((q.w, q.h), esperado, "{w}x{h}");
            assert_eq!(q.bgra.len(), (q.w * q.h * 4) as usize);
            assert_eq!(&q.bgra[..3], &[200, 100, 50]);
        }
        assert!(abrir_captura(b"nada").is_err());
        assert_eq!((MediaTexture::passo(1280), MediaTexture::passo(1001)), (5120, 4096));
    }

    #[test]
    fn o_cache_da_midia_tem_teto() {
        assert!(da_midia(&cache_name("https://x/a.mpd", "mp4")));
        assert!(da_midia(&cache_name("https://x/a.mpd", "som.mp4")));
        assert!(da_midia(&cache_name("https://x/a.jpg", "jpg")));
        assert!(da_midia("0123456789abcdef.som.part"));
        assert!(!da_midia("arte-570.jpg") && !da_midia("logo-7.png") && !da_midia("0123456789abcdef.semcapa"));

        let dir = std::env::temp_dir().join(format!("vitrine-teste-midia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let agora = std::time::SystemTime::now();
        let arquivo = |nome: &str, idade_s: u64| {
            let p = dir.join(nome);
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            std::fs::File::options().append(true).open(&p).unwrap().set_modified(agora - Duration::from_secs(idade_s)).unwrap();
            p
        };
        let velho = arquivo("000000000000000a.mp4", 300);
        let meio = arquivo("000000000000000b.jpg", 200);
        let novo = arquivo("000000000000000c.mp4", 100);
        let arte = arquivo("arte-570.jpg", 900);
        // Usado agora: o mais velho vira o mais novo.
        tocar(&velho);
        podar(&dir, 250);
        assert!(velho.exists() && novo.exists() && !meio.exists() && arte.exists());
        podar(&dir, 1000);
        assert!(velho.exists() && novo.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
pub(crate) fn plano_para_teste(mpd: &str, url: &str) -> Vec<String> {
    dash_plan(mpd, url, "video").unwrap_or_default()
}
