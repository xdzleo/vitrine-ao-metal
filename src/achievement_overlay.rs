//! A notificação de conquista: uma gota de vidro líquido no canto da tela.
//!
//! A COREOGRAFIA (em segundos desde que aparece):
//!   0,00–0,62  a gota cai: cresce com mola, estica e achata como líquido, duas ondas
//!              se espalham dela.
//!   0,72–1,57  a gota escorre para a esquerda e vira uma cápsula. Enquanto corre, o
//!              corpo afina (a velocidade estica o líquido) e se recompõe ao parar.
//!   0,95–1,55  o troféu dá lugar ao ícone da conquista, que entra com mola.
//!   1,12–1,70  "CONQUISTA DESBLOQUEADA", o nome e a descrição sobem em cascata.
//!   1,35–2,00  o selo de gamerscore pinga do topo da cápsula e conta até o valor.
//!   1,55–2,40  um reflexo atravessa o vidro.
//!   2,20–4,45  luz líquida se move por dentro; um fio embaixo marca o tempo restante.
//!   4,45–5,30  o texto some, a cápsula se recolhe para a gota, a gota sobe e se
//!              dissolve numa última onda.
//!
//! A IDEIA VEM DO HYDRA (quadrado que nasce, espera, abre para o lado; texto em
//! cascata; brilho que atravessa), refeita em vidro e mola.
//!
//! A JANELA é uma `Camada` (ver `camada.rs`): sem swap chain de composição, que
//! derrubava o dispositivo neste Windows.
use std::{collections::VecDeque, time::{Duration, Instant}};
use windows::core::Result;
use windows::Win32::Graphics::{Direct3D12::*, Direct3D::*};
use crate::toast_estilos::{Estilo, Lugar};
use crate::{achievement_watch::Earned, glass, layout::{Quad, QuadList, Fonts}, motion::mix_color, text::Atlas, theme::{rgb, alpha, Color}};

/// O tamanho da janela, em pixels de 1080p (multiplicado pela escala).
pub const LARGURA: f32 = 660.0;
pub const ALTURA: f32 = 200.0;
/// A prancha das figuras, em pixels: 8 colunas e 2 linhas de casas de 128.
pub const PRANCHA: (u32, u32) = (1024, 256);
/// Quando a saída começa e quando tudo termina.
const SAIDA: f32 = 4.45;
const FIM: f32 = 5.30;
const QUADS: usize = 2048;
/// Quanto a notificação espera a arte da conquista antes de aparecer com o troféu.
const ESPERA_DA_ARTE: Duration = Duration::from_secs(5);

struct Active { shown: bool, earned: Earned, started: Instant, changed: bool, icon: i32, next_icon: Instant, estilo: Estilo }

pub struct Overlay {
    /// O estilo da próxima notificação (Configurações → Notificações).
    pub estilo: Estilo,
    _art: crate::cover_array::CoverArray,
    camada: crate::camada::Camada,
    scale: f32,
    current: Option<Active>, pending: VecDeque<Earned>, seen: std::collections::HashSet<String>,
    last_frame: Instant,
}

/// O começo da chave de um aviso de jogo (download, extração, instalação): a mesma janela,
/// com o cartão dele.
const AVISO: &str = "aviso-de-jogo:";
fn e_aviso(earned: &Earned) -> bool { earned.key.starts_with(AVISO) }

impl Overlay {
    /// Um aviso de jogo, na fila com as conquistas.
    pub fn aviso(&mut self, titulo: &str, texto: &str) {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        self.pending.push_back(Earned {
            key: format!("{AVISO}{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)),
            title: titulo.into(), description: texto.into(), icon_url: String::new(),
            xbox_title: None, xbox_account: String::new(), xbox_confirmed: false, gamerscore: 0,
        });
    }
    /// O que está na tela é um aviso de jogo, e não uma conquista (o som é outro).
    pub fn mostra_aviso(&self) -> bool { self.current.as_ref().is_some_and(|a| e_aviso(&a.earned)) }

    pub unsafe fn new(device: &ID3D12Device, queue: &ID3D12CommandQueue, pipeline: &ID3D12PipelineState,
        root: &ID3D12RootSignature, heap: &ID3D12DescriptorHeap, scale: f32) -> Result<Self> {
        let art_cache = crate::covers::Cache::sized(crate::covers::Cache::icons().root().join("notification-theme-v2"),(PRANCHA.0*PRANCHA.1) as usize);
        if art_cache.get("notification-theme-v2").is_none() {
            art_cache.put("notification-theme-v2",include_bytes!("../assets/notifications/notification-art.bc7"))
                .map_err(|_|windows::core::Error::from_win32())?;
        }
        let descriptor = D3D12_CPU_DESCRIPTOR_HANDLE { ptr:heap.GetCPUDescriptorHandleForHeapStart().ptr
            + 7*device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize };
        let mut art = crate::cover_array::CoverArray::fixed(device,descriptor,1,PRANCHA.0,PRANCHA.1)?;
        art.preload_all(device,queue,&art_cache)?;
        let width = (LARGURA*scale).round() as u32; let height = (ALTURA*scale).round() as u32;
        let camada = crate::camada::Camada::new(device,queue,pipeline,root,heap,
            windows::core::w!("Vitrine.AchievementOverlay"),windows::core::w!("Conquista desbloqueada"),width,height,QUADS)?;
        Ok(Self { estilo:Estilo::default(), _art:art, camada, scale, current:None, pending:VecDeque::new(), seen:Default::default(), last_frame:Instant::now() })
    }
    pub fn push(&mut self, earned: Earned) {
        if let Some(active) = self.current.as_mut().filter(|a|a.earned.key == earned.key) {
            if earned.xbox_confirmed && !active.earned.xbox_confirmed { active.earned = earned; active.changed = true; }
            return;
        }
        if let Some(pending) = self.pending.iter_mut().find(|a|a.key == earned.key) { *pending = earned; return; }
        if self.seen.contains(&earned.key) && !earned.xbox_confirmed { return; }
        self.seen.insert(earned.key.clone());
        self.pending.push_back(earned);
    }
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        next_frame(self.current.as_ref(), !self.pending.is_empty(), self.last_frame, now)
    }

    pub unsafe fn tick(&mut self, atlas: &Atlas, fonts: &Fonts, icons: &mut crate::cover_array::CoverArray,
        cache: &crate::covers::Cache) -> Result<bool> {
        let mut started = false;
        if self.current.as_ref().is_some_and(|a|a.shown && a.started.elapsed() >= Duration::from_secs_f32(a.estilo.duracao())) {
            self.current = None; self.camada.esconder();
        }
        if self.current.is_none() {
            let Some(earned) = self.pending.pop_front() else { return Ok(false) };
            // O aviso de jogo tem o desenho dele: o estilo escolhido é o das conquistas.
            let estilo = if e_aviso(&earned) { Estilo::Gota } else { self.estilo };
            self.current = Some(Active { shown:false, earned, started:Instant::now(), changed:true, icon:-1, next_icon:Instant::now(), estilo });
        }
        let active = self.current.as_mut().unwrap();
        /* OS ESTILOS DO RUNE rodam no ajudante `vitrine_toast.exe`, que desenha, anima e sai
         * sozinho. Aqui só se espera a duração dele, para a próxima não sobrepor. Sem o
         * ajudante, a gota líquida assume. */
        if active.estilo.rune() {
            if active.shown { return Ok(false); }
            if mostrar_rune(active.estilo, &active.earned) {
                active.shown = true; active.started = Instant::now();
                self.last_frame = Instant::now();
                return Ok(true);
            }
            active.estilo = Estilo::Gota;
        }
        /* Esperando a arte da conquista, no máximo ESPERA_DA_ARTE. Sem endereço de arte, ou sem
         * a arte depois disso, O TROFÉU BASTA: a arte que não chegava (sem internet, endereço
         * quebrado) fazia a notificação ser JOGADA FORA depois de 15 s, e a conquista passava
         * sem aviso nenhum. A arte que chegar depois ainda entra no lugar do troféu. */
        let sem_arte = !active.shown && active.icon < 0 && active.started.elapsed() >= ESPERA_DA_ARTE;
        if sem_arte && !active.earned.icon_url.is_empty() {
            eprintln!("conquista sem imagem disponivel, vai com o troféu: {}", active.earned.key);
        }
        let mut upload = false;
        if active.icon < 0 && !active.earned.icon_url.is_empty() && Instant::now() >= active.next_icon {
            upload = icons.prioritize(cache, &active.earned.icon_url);
            active.icon = icons.slice_of(&active.earned.icon_url);
            active.next_icon = Instant::now()+Duration::from_millis(500);
            active.changed |= active.icon >= 0 || upload;
        }
        if !active.shown && active.icon < 0 && !upload && !active.earned.icon_url.is_empty() && !sem_arte { return Ok(false); }
        // Do começo ao fim tudo se mexe (a luz por dentro também): um quadro a cada 16 ms.
        if !active.changed && self.last_frame.elapsed() < Duration::from_millis(16) { return Ok(false); }
        active.changed = false;
        if upload {
            // O ícone sobe antes do desenho, na mesma fila.
            self.camada.preparar(|list| { icons.flush(list); })?;
            active.icon = icons.slice_of(&active.earned.icon_url);
        }
        if !active.shown { active.shown = true; active.started = Instant::now(); started = true; }
        let t = active.started.elapsed().as_secs_f32();
        let mut quads = vec![Quad::default(); QUADS];
        let mut list = QuadList::new(&mut quads);
        desenhar(active.estilo,&mut list,atlas,fonts,&active.earned,active.icon,t,self.scale);
        let n = list.len();
        // As dos consoles aparecem onde o console mostra: no meio embaixo, ou no alto à direita.
        let ((dir, baixo), (esq, topo)) = (self.camada.canto(true, 0), self.camada.canto(false, 0));
        let (x, y) = match active.estilo.lugar() {
            Lugar::BaixoDireita => (dir, baixo),
            Lugar::BaixoCentro => ((esq + dir) / 2, baixo),
            Lugar::CimaDireita => (dir, topo),
        };
        self.camada.mostrar(&quads[..n], x, y)?;
        self.last_frame = Instant::now();
        Ok(started)
    }
}

/// The same Noto Sans WOFF2 faces bundled by Hydra, converted losslessly to
/// sfnt at build time. Private registration changes no system font setting.
pub fn register_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        use windows::Win32::Graphics::Gdi::AddFontMemResourceEx;
        for bytes in [include_bytes!("../assets/notifications/NotoSans-400.ttf").as_slice(),
                      include_bytes!("../assets/notifications/NotoSans-700.ttf").as_slice()] {
            let mut count = 0;
            let _ = AddFontMemResourceEx(bytes.as_ptr().cast(),bytes.len() as u32,None,&mut count);
        }
    });
}

/* ------------------------------------------------------------------------ */
/* As curvas                                                                 */
/* ------------------------------------------------------------------------ */

/// Mola amortecida: 0 em 0, passa ~12% do alvo e assenta em 1. É o que dá peso de líquido.
pub(crate) fn mola(x: f32) -> f32 {
    if x <= 0.0 { 0.0 } else if x >= 1.8 { 1.0 } else { 1.0 - (-6.5 * x).exp() * (9.5 * x).cos() }
}
/// Velocidade da mola, normalizada para ~1 no pico.
fn mola_vel(x: f32) -> f32 {
    if !(0.0..1.8).contains(&x) { return 0.0; }
    let e = (-6.5 * x).exp();
    (e * (6.5 * (9.5 * x).cos() + 9.5 * (9.5 * x).sin()) / 9.0).clamp(-1.0, 1.0)
}
pub(crate) fn liso(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
pub(crate) fn entre(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }

pub(crate) fn art(list:&mut QuadList, slot:u32, rect:[f32;4], opacity:f32) {
    art_de(list, slot, [0.0,0.0,1.0,1.0], rect, opacity);
}
/// Só um pedaço da casa (`parte`, de 0 a 1: esquerda, topo, direita, baixo); com as pontas
/// trocadas, ele sai espelhado.
pub(crate) fn art_de(list:&mut QuadList, slot:u32, parte:[f32;4], rect:[f32;4], opacity:f32) {
    let (w, h) = (PRANCHA.0 as f32, PRANCHA.1 as f32);
    let (cx, cy) = ((slot%8) as f32*128.0+0.5, (slot/8) as f32*128.0+0.5);
    list.push(Quad { rect, fill:[1.0,1.0,1.0,opacity],params:[0.0,0.0,10.0,0.0],
        uv:[(cx+parte[0]*127.0)/w,(cy+parte[1]*127.0)/h,(cx+parte[2]*127.0)/w,(cy+parte[3]*127.0)/h],..Default::default() });
}
pub(crate) fn clipped_text(list:&mut QuadList,font:&crate::text::Font,x:f32,y:f32,text:&str,color:[f32;4],clip:[f32;4], scale:f32) {
    let mut pen=x;
    for ch in text.chars() {
        let g=font.glyph(ch); let rect=[pen+g.left*scale,y+g.top*scale,g.w*scale,g.h*scale]; pen+=g.advance*scale;
        let l=rect[0].max(clip[0]); let r=(rect[0]+rect[2]).min(clip[2]);
        let t=rect[1].max(clip[1]); let b=(rect[1]+rect[3]).min(clip[3]);
        if ch==' ' || r<=l || b<=t { continue; }
        let u=|x:f32|g.u0+(g.u1-g.u0)*(x-rect[0])/rect[2];
        let v=|y:f32|g.v0+(g.v1-g.v0)*(y-rect[1])/rect[3];
        list.push(Quad { rect:[l,t,r-l,b-t],fill:color,params:[0.0,0.0,1.0,0.0],uv:[u(l),v(t),u(r),v(b)],..Default::default() });
    }
}

/* ------------------------------------------------------------------------ */
/* O desenho                                                                 */
/* ------------------------------------------------------------------------ */

/// O quadro de qualquer estilo nativo. Os do Rune não desenham aqui (rodam no ajudante);
/// numa prévia dentro da Vitrine, aparecem como a gota.
#[allow(clippy::too_many_arguments)]
pub fn desenhar(estilo: Estilo, list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    if e_aviso(earned) { return cartao_de_aviso(list, atlas, fonts, earned, t, scale); }
    match estilo {
        Estilo::Hydra => crate::toast_estilos::hydra(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Aurora => crate::toast_estilos::aurora(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Anel => crate::toast_estilos::anel(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Prisma => crate::toast_estilos::prisma(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Xbox360 => crate::toast_consoles::xbox_360(list, atlas, fonts, earned, icon, t, scale),
        Estilo::XboxSeries => crate::toast_consoles::xbox_series(list, atlas, fonts, earned, icon, t, scale),
        Estilo::XboxDiamante => crate::toast_consoles::xbox_diamante(list, atlas, fonts, earned, icon, t, scale),
        Estilo::XboxOne => crate::toast_consoles::xbox_one(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Playstation => crate::toast_consoles::playstation(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Steam => crate::toast_consoles::steam(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Constelacao => crate::toast_consoles::constelacao(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Holograma => crate::toast_consoles::holograma(list, atlas, fonts, earned, icon, t, scale),
        Estilo::Festa => crate::toast_consoles::festa(list, atlas, fonts, earned, icon, t, scale),
        Estilo::OitoBits => crate::toast_consoles::oito_bits(list, atlas, fonts, earned, icon, t, scale),
        _ => draw(list, atlas, fonts, earned, icon, t, scale),
    }
}

/// O cartão de um aviso de jogo: o que aconteceu, e com qual jogo. Entra pela direita e sai
/// por onde entrou.
fn cartao_de_aviso(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, aviso: &Earned, t: f32, scale: f32) {
    let s = |v: f32| v * scale;
    let op = liso(entre(t, 0.0, 0.35)) * (1.0 - liso(entre(t, FIM - 0.40, FIM)));
    let (w, h) = (s(440.0), s(88.0));
    let x = s(LARGURA - 28.0) - w + s(40.0) * (1.0 - op);
    let y = s(ALTURA - 30.0) - h;
    let accent: Color = crate::layout::HOME_ACCENT;
    list.rect(x, y, w, h, alpha(glass::INK, 0.90 * op), s(18.0));
    list.glass(x, y, w, h, alpha(mix_color(glass::INK, accent, 0.10), 0.90 * op), alpha(glass::WHITE, 0.30 * op), s(1.2), s(18.0));
    list.rect(x + s(16.0), y + s(20.0), s(4.0), h - s(40.0), alpha(accent, op), s(2.0));
    let (forte, corpo) = (atlas.font(fonts.notification_bold), atlas.font(fonts.notification));
    let (px_forte, px_corpo) = (17.0 * scale / forte.px as f32, 14.5 * scale / corpo.px as f32);
    let (tx, largura) = (x + s(34.0), w - s(54.0));
    let clip = [x, y, x + w, y + h];
    clipped_text(list, forte, tx, y + s(18.0), &forte.elide(&aviso.title, largura / px_forte), alpha(rgb(0xf4f6fb), op), clip, px_forte);
    clipped_text(list, corpo, tx, y + s(46.0), &corpo.elide(&aviso.description, largura / px_corpo), alpha(rgb(0xc9d1dc), op), clip, px_corpo);
}

/// Chama o ajudante do Rune ao lado do executável. Devolve se ele abriu.
fn mostrar_rune(estilo: Estilo, earned: &Earned) -> bool {
    use std::os::windows::process::CommandExt;
    let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("vitrine_toast.exe"))) else { return false };
    if !exe.is_file() { return false; }
    // O ajudante conhece o estilo pelo nome sem o prefixo ("rune-lava" → "lava").
    let nome = estilo.chave().trim_start_matches("rune-");
    std::process::Command::new(exe)
        .args(["--estilo", nome, "--titulo", &earned.title, "--descricao", &earned.description,
            "--pontos", &earned.gamerscore.to_string(), "--xbox", if earned.xbox_confirmed { "1" } else { "0" }])
        .args(if earned.icon_url.starts_with("http") { vec!["--icone", earned.icon_url.as_str()] } else { vec![] })
        .creation_flags(0x0800_0000)
        .spawn()
        .is_ok()
}

/// A gota líquida no instante `t` (segundos desde que apareceu), em coordenadas da janela.
pub fn draw(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, earned: &Earned, icon: i32, t: f32, scale: f32) {
    let s = |v: f32| v * scale;
    let accent: Color = crate::layout::HOME_ACCENT;
    let xbox = rgb(0x107c10);
    let ink = glass::INK;
    let white = glass::WHITE;

    /* ---------------- o tempo ---------------- */
    let saindo = t >= SAIDA;
    // A gota: cresce com mola; no fim, sobe e se dissolve.
    let entrada = mola(t / 0.62);
    let dissolve = liso(entre(t, SAIDA + 0.55, FIM));
    let op = 1.0 - dissolve;
    // A cápsula: abre com mola; na saída, recolhe (suave, sem passar do ponto).
    let xa = (t - 0.72) / 0.85;
    let (abre, vel) = if saindo {
        let r = entre(t, SAIDA + 0.12, SAIDA + 0.58);
        (1.0 - liso(r), 6.0 * r * (1.0 - r) * 0.9)
    } else {
        (mola(xa), mola_vel(xa))
    };
    let texto_sai = 1.0 - liso(entre(t, SAIDA, SAIDA + 0.24));

    /* ---------------- a geometria ---------------- */
    let d = s(84.0);
    let largura_cheia = s(372.0);
    let direita = s(LARGURA - 28.0);
    let topo = s(ALTURA - 30.0) - d;
    let w = d + (largura_cheia - d) * abre.max(0.0);
    let x0 = direita - w;
    let sobe = s(16.0) * dissolve;
    // O corpo afina com a velocidade: o líquido estica quando corre.
    let hb = d * (1.0 - 0.17 * vel.abs());
    let yb = topo + (d - hb) * 0.5 - sobe;
    let cx = x0 + d * 0.5;
    let cy = topo + d * 0.5 - sobe;
    // A gota achata e estica enquanto assenta.
    let balanco = (t * 15.0).sin() * (-4.5 * t).exp();
    let k = entrada * (1.0 + 0.08 * dissolve);
    let (dw, dh) = (d * k * (1.0 + 0.11 * balanco), d * k * (1.0 - 0.11 * balanco));
    let pulso = 0.75 + 0.25 * (t * 2.6).sin();

    /* ---------------- sombra e aura ---------------- */
    list.glow(x0 + w * 0.5, topo + d + s(6.0) - sobe, w * 0.5 + s(18.0), s(24.0), alpha(ink, 0.60 * op * entrada.min(1.0)));
    list.glow(cx, cy, d * 1.25 * k.max(0.0), d * 1.05 * k.max(0.0), alpha(accent, 0.30 * op * pulso));

    /* ---------------- o corpo líquido ---------------- */
    if w > d + s(1.0) {
        let corpo_op = op * liso((w - d) / s(40.0));
        // Base escura: o texto lê sobre qualquer jogo, claro ou escuro.
        list.rect(x0, yb, w, hb, alpha(ink, 0.72 * corpo_op), hb * 0.5);
        list.glass(x0, yb, w, hb, alpha(mix_color(ink, accent, 0.10), 0.84 * corpo_op), alpha(white, 0.30 * corpo_op), s(1.2), hb * 0.5);
        // A cor se acumula perto da gota, como tinta na água.
        list.ramp(x0, yb, w, hb, alpha(accent, 0.30 * corpo_op), alpha(accent, 0.0), hb * 0.5);
        // O brilho de cima do vidro.
        list.rect(x0 + hb * 0.38, yb + s(4.0), (w - hb * 0.76).max(0.0), hb * 0.32, alpha(white, 0.07 * corpo_op), hb * 0.16);
        list.rect(x0 + hb * 0.5, yb + s(1.5), (w - hb).max(0.0), s(1.2), alpha(white, 0.22 * corpo_op), s(0.6));
        // Luz líquida passeando por dentro.
        let miolo = (w - d - s(40.0)).max(0.0);
        for i in 0..3 {
            let f = i as f32;
            let gx = x0 + d + s(10.0) + miolo * (0.5 + 0.45 * (t * (0.7 + 0.23 * f) + f * 2.1).sin());
            let gy = yb + hb * (0.5 + 0.22 * (t * (1.1 + 0.3 * f) + f).cos());
            let cor = if i == 1 { white } else { mix_color(accent, white, 0.2 * f) };
            list.glow(gx, gy, s(52.0 - 8.0 * f), hb * 0.42, alpha(cor, (0.11 - 0.03 * f) * corpo_op * abre.clamp(0.0, 1.0)));
        }
        // O reflexo que atravessa.
        let p = entre(t, 1.55, 2.40);
        if p > 0.0 && p < 1.0 {
            let forca = (p * std::f32::consts::PI).sin();
            let sx = x0 + w * (p * 1.2 - 0.1);
            list.glow(sx, yb + hb * 0.5, s(15.0), hb * 0.64, alpha(white, 0.22 * forca * corpo_op));
            list.glow(sx - s(26.0), yb + hb * 0.5, s(6.0), hb * 0.52, alpha(white, 0.12 * forca * corpo_op));
        }
        // O tempo que falta.
        if t > 2.2 && !saindo {
            let q = entre(t, 2.2, SAIDA);
            let fio = (w - hb) * (1.0 - q);
            let a = liso(entre(t, 2.2, 2.5));
            list.rect(x0 + hb * 0.5, yb + hb - s(6.0), fio, s(2.0), alpha(accent, 0.55 * a * corpo_op), s(1.0));
            list.glow(x0 + hb * 0.5 + fio, yb + hb - s(5.0), s(6.0), s(4.0), alpha(accent, 0.8 * a * corpo_op));
        }
    }

    /* ---------------- as ondas ---------------- */
    for (inicio, forca) in [(0.10, 0.65), (0.28, 0.45), (SAIDA + 0.55, 0.50)] {
        let r = entre(t, inicio, inicio + 0.85);
        if r > 0.0 && r < 1.0 {
            let raio = d * 0.5 * (1.0 + 1.25 * liso(r));
            list.bordered(cx - raio, cy - raio, raio * 2.0, raio * 2.0, glass::INK_CLEAR,
                alpha(accent, forca * (1.0 - r) * (1.0 - r)), s(2.2) * (1.0 - 0.6 * r), raio);
        }
    }

    /* ---------------- a gota ---------------- */
    if k > 0.001 {
        list.glow(cx, cy, dw * 0.78, dh * 0.78, alpha(accent, 0.42 * op));
        list.rect(cx - dw * 0.5, cy - dh * 0.5, dw, dh, alpha(ink, 0.80 * op), dh * 0.5);
        list.glass(cx - dw * 0.5, cy - dh * 0.5, dw, dh, alpha(mix_color(ink, accent, 0.22), 0.94 * op), alpha(white, 0.55 * op), s(1.4), dh * 0.5);
        // O troféu, que dá lugar ao ícone.
        let troca = if icon >= 0 { liso(entre(t, 0.95, 1.35)) } else { 0.0 };
        if troca < 1.0 {
            let anel = liso(entre(t, 0.0, 0.95));
            let ra = dw * (0.92 + 0.40 * anel);
            art(list, 1, [cx - ra * 0.5, cy - ra * 0.5, ra, ra], (1.0 - anel) * 0.9 * op);
            let ti = dw * 0.44 * (1.0 - 0.35 * troca);
            art(list, 0, [cx - ti * 0.5, cy - ti * 0.5, ti, ti], (1.0 - troca) * op);
        }
        if icon >= 0 && troca > 0.0 {
            let ki = mola((t - 0.95) / 0.62).max(0.0);
            let di = (dw - s(14.0)) * ki;
            list.push(Quad { rect: [cx - di * 0.5, cy - di * 0.5, di, di], fill: [1.0, 1.0, 1.0, troca * op],
                params: [di * 0.5, 0.0, crate::layout::mode::ICON, icon as f32], uv: [0.0, 0.0, 1.0, 1.0], ..Default::default() });
            // O vidro por cima do ícone: um aro claro e o reflexo.
            list.glass(cx - di * 0.5, cy - di * 0.5, di, di, glass::INK_CLEAR, alpha(white, 0.35 * troca * op), s(1.0), di * 0.5);
        }
        list.glow(cx - dw * 0.17, cy - dh * 0.25, dw * 0.22, dh * 0.11, alpha(white, 0.32 * op));
    }

    /* ---------------- o texto ---------------- */
    let titulo = atlas.font(fonts.notification_bold);
    let corpo = atlas.font(fonts.notification);
    let px_titulo = 16.0 * scale / titulo.px as f32;
    let px_rotulo = 10.5 * scale / titulo.px as f32;
    let px_corpo = 13.5 * scale / corpo.px as f32;
    let tx = x0 + d + s(14.0);
    let max = (largura_cheia - d - s(36.0)) / px_corpo;
    let clip = [x0 + d * 0.62, yb, x0 + w - s(14.0), yb + hb];
    let bloco = s(14.0 + 21.0 + 18.0);
    let y_texto = yb + (hb - bloco) * 0.5;
    let p1 = liso(entre(t, 1.12, 1.52)) * texto_sai * op;
    let p2 = liso(entre(t, 1.20, 1.60)) * texto_sai * op;
    let p3 = liso(entre(t, 1.28, 1.70)) * texto_sai * op;
    clipped_text(list, titulo, tx, y_texto + s(10.0) * (1.0 - p1), "CONQUISTA DESBLOQUEADA",
        alpha(mix_color(accent, white, 0.25), 0.95 * p1), clip, px_rotulo);
    let nome = titulo.elide(&earned.title, max * px_corpo / px_titulo);
    clipped_text(list, titulo, tx, y_texto + s(14.0) + s(12.0) * (1.0 - p2), &nome, alpha(rgb(0xf4f6fb), p2), clip, px_titulo);
    let descricao = corpo.elide(&earned.description, max);
    clipped_text(list, corpo, tx, y_texto + s(36.0) + s(14.0) * (1.0 - p3), &descricao, alpha(rgb(0xc9d1dc), p3), clip, px_corpo);

    /* ---------------- o selo do gamerscore ---------------- */
    if earned.xbox_confirmed {
        let cp = mola((t - 1.35) / 0.55).max(0.0);
        if cp > 0.0 {
            let conta = (earned.gamerscore as f32 * liso(entre(t, 1.45, 2.05))).round() as u32;
            let rotulo = format!("{conta}G");
            let lw = titulo.measure(&format!("{}G", earned.gamerscore)) * px_titulo * 0.88;
            let cw = s(34.0) + lw;
            let ch = s(26.0);
            let chx = direita - cw - s(18.0);
            let chy = topo - ch * 0.5 - sobe;
            let a = texto_sai * op;
            let marca = list.mark();
            list.glow(chx + cw * 0.5, chy + ch * 0.5, cw * 0.75, ch, alpha(xbox, 0.55 * a));
            list.glass(chx, chy, cw, ch, alpha(xbox, 0.96 * a), alpha(white, 0.55 * a), s(1.0), ch * 0.5);
            art(list, 2, [chx + s(7.0), chy + s(5.0), s(16.0), s(16.0)], a);
            list.text_scaled(titulo, chx + s(27.0), chy + s(3.0), &rotulo, alpha(white, a), px_titulo * 0.88);
            list.scale_from(marca, chx + cw * 0.5, chy + ch, cp);
        }
    }
}

/// Sem notificação, sem relógio. Esperando a arte da conquista, o prazo é o da
/// próxima tentativa; na tela, um quadro a cada 16 ms até o fim.
fn next_frame(active: Option<&Active>, pending: bool, last_frame: Instant, now: Instant) -> Option<Instant> {
    let Some(active)=active else { return pending.then_some(now); };
    if !active.shown {
        let expiry=active.started+ESPERA_DA_ARTE;
        return Some(if active.earned.icon_url.is_empty(){now}else{active.next_icon.min(expiry)});
    }
    let end=active.started+Duration::from_secs_f32(active.estilo.duracao());
    if active.estilo.rune() { return Some(end); }
    Some((last_frame+Duration::from_millis(16)).min(end))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn active(started: Instant) -> Active { Active { shown:true, earned:Earned {
        key:"test".into(),title:String::new(),description:String::new(),icon_url:"cached-art".into(),
        xbox_title:None,xbox_account:String::new(),xbox_confirmed:false,gamerscore:0,
    },started,changed:false,icon:0,next_icon:started,estilo:Estilo::Gota } }
    #[test]
    fn sem_notificacao_nao_ha_relogio() {
        let start=Instant::now();let now=start+Duration::from_secs(2);
        assert_eq!(next_frame(None,false,start,now),None);
        assert_eq!(next_frame(None,true,start,now),Some(now));
    }
    #[test]
    fn na_tela_anima_ate_o_fim_e_para() {
        let start=Instant::now();let mut a=active(start);
        assert_eq!(next_frame(Some(&a),false,start,start),Some(start+Duration::from_millis(16)));
        let end=start+Duration::from_secs_f32(FIM);let now=end-Duration::from_millis(2);
        assert_eq!(next_frame(Some(&a),false,now,now),Some(end));
        a.shown=false;a.icon=-1;a.next_icon=start+Duration::from_millis(500);
        assert_eq!(next_frame(Some(&a),false,start,start),Some(a.next_icon));
        // A arte que não chega: o prazo acorda o laço, e a notificação sai com o troféu.
        a.next_icon=start+Duration::from_secs(60);
        assert_eq!(next_frame(Some(&a),false,start,start),Some(start+ESPERA_DA_ARTE));
        // Sem arte para esperar, aparece já com o troféu.
        a.earned.icon_url.clear();
        assert_eq!(next_frame(Some(&a),false,start,start),Some(start));
    }
    #[test]
    fn a_mola_comeca_em_zero_passa_do_alvo_e_assenta() {
        assert_eq!(mola(0.0), 0.0);
        let pico = (1..100).map(|i| mola(i as f32 / 100.0)).fold(0.0f32, f32::max);
        assert!(pico > 1.05 && pico < 1.2, "pico {pico}");
        assert!((mola(1.5) - 1.0).abs() < 0.002);
        assert_eq!(mola(2.0), 1.0);
    }
}
