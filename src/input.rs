//! Entrada: uma thread só dela, o relógio do processador em cada leitura, e
//! uma fila que nunca trava.
//!
//! POR QUE UMA THREAD SEPARADA: no laço de desenho, ler a entrada compete com
//! gravar comandos e esperar a placa. Se o quadro atrasa, a leitura atrasa
//! junto, e o atraso aparece como o direcional "engasgando" justamente quando
//! a tela está mais cheia. Numa thread própria, a leitura acontece na cadência
//! do dispositivo, independente do que o desenho esteja fazendo.
//!
//! POR QUE A FILA NÃO USA TRAVA: uma trava entre a entrada e o desenho
//! transforma o pior caso do desenho no pior caso da entrada. Se o laço segura
//! a trava e é interrompido pelo escalonador, a leitura para até ele voltar.
//! Com um produtor e um consumidor únicos, dá para trocar mensagens só com
//! índices atômicos: cada lado escreve no seu, lê o do outro, e nenhum espera.
//!
//! POR QUE CADA EVENTO CARREGA UM INSTANTE: sem ele não existe medição de
//! latência, só opinião. O contador de alta resolução é lido no momento em que
//! o relatório chega do dispositivo; o laço compara com o instante da
//! apresentação e a diferença é a latência real, do botão até o pixel.
//!
//! DOIS CAMINHOS, E O MOTIVO: controle de Xbox no Windows não é um dispositivo
//! HID comum — ele fala com o driver `xusb`, e só o XInput o enxerga. Todo o
//! resto (DualSense, Switch Pro, e os controles de 2,4 GHz que anunciam mil
//! leituras por segundo) é HID de verdade. Os dois caminhos existem porque
//! nenhum dos dois sozinho cobre os controles que as pessoas têm.
//!
//! O caminho HID é o melhor dos dois: `ReadFile` sobreposto acorda a thread
//! exatamente quando o relatório chega, com zero processamento entre um e
//! outro. O XInput não tem chamada que bloqueia, então lá é preciso perguntar
//! em intervalos — e o intervalo é dado por um temporizador de alta resolução,
//! não por `Sleep`, cuja granularidade é de milissegundos inteiros.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Input::XboxController::*;

/// Potência de dois: o resto da divisão vira uma máscara de bits.
const CAPACITY: usize = 256;
const MASK: usize = CAPACITY - 1;

/// Fora desta faixa o analógico conta como direção. O valor é o do próprio
/// XInput para o analógico esquerdo, em fração do curso total.
const STICK_DEADZONE: f32 = 0.24;
/// Depois de um empurrão, o analógico precisa voltar para dentro desta faixa
/// antes de valer outro. Sem isso, segurar o analógico dispara uma enxurrada
/// de movimentos e a seleção atravessa a tela.
const STICK_RELEASE: f32 = 0.16;
/// Segurando a direção, a repetição começa depois disto e então acelera.
const REPEAT_FIRST_MS: u64 = 320;
const REPEAT_NEXT_MS: u64 = 90;

/// O intervalo até a próxima repetição: começa dando tempo de ler a fileira e pega
/// velocidade aos poucos, como a lista de um console, em vez de disparar de uma vez.
pub fn repeat_after(repeats: u32) -> u64 {
    150u64.saturating_sub(repeats as u64 * 10).max(REPEAT_NEXT_MS)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// O que a entrada tem a dizer ao laço de desenho.
///
/// Deliberadamente pequeno e sem ponteiro: a mensagem é copiada, não
/// referenciada, então não existe pergunta sobre quem é dono do quê nem risco
/// de o consumidor ler algo que o produtor já reaproveitou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    ControllerChanged(crate::controller_glyphs::Family),
    /// Botao central, observado inclusive com o dashboard em segundo plano.
    Guide,
    /// O botão central SEGURADO (`GUIA_SEGURADO_MS`): a troca de aplicativo. Vem depois
    /// do `Guide` do mesmo aperto, que já abriu o menu rápido; a troca toma o lugar dele.
    GuideHold,
    /// Direcional, analógico ou chapéu, já resolvido em direção.
    Move(Direction),
    /// Confirmar. `A` no Xbox, cruz no PlayStation.
    Accept,
    /// Voltar. `B` no Xbox, círculo no PlayStation.
    Back,
    /// Menu / opções. `Menu` no Xbox, `Options` no PlayStation.
    Menu,
    /// Ação secundária sobre o item em foco. `X` no Xbox, quadrado no
    /// PlayStation — favoritar na grade.
    Alternate,
    /// Busca. `Y` no Xbox, triângulo no PlayStation.
    ///
    /// POR QUE UM BOTÃO SÓ PARA ISSO: numa biblioteca de cinquenta jogos a
    /// busca é o caminho mais curto até um título, e num sofá não existe atalho
    /// de teclado. Se ela precisar de dois passos, ninguém usa.
    Search,
    /// Aba anterior e próxima. `LB` e `RB`.
    ///
    /// Os ombros são onde todo console põe "trocar de seção", e é o que faz a
    /// pessoa achar sem ninguém explicar.
    TabPrev,
    TabNext,
    /// Filtro anterior e próximo — tudo, favoritos, recentes. `LT` e `RT`.
    FilterPrev,
    FilterNext,
    /// O analógico esquerdo apertado: o shift do teclado do tema Xbox.
    Analogico,
    /// O analógico direito apertado: troca a página do teclado do tema PS5ish. Fora dele, nada.
    R3,
    /// O gatilho SEGURADO: mais uma página para cima (`false`) ou para baixo (`true`).
    /// O primeiro aperto continua sendo `FilterPrev`/`FilterNext`; só o que vem depois
    /// dele é `Pagina`, para quem dá outro papel ao gatilho (a aba da ficha, a lista
    /// de consoles) não ficar trocando sem parar.
    Pagina(bool),
    /// Posição bruta do analógico, para rolagem contínua. De -1 a 1.
    Axis { x: f32, y: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputEvent {
    pub kind: Kind,
    /// Contador de alta resolução no instante em que o relatório chegou do
    /// dispositivo. É a origem da medição de latência ponta a ponta.
    pub at: u64,
}

impl InputEvent {
    pub fn new(kind: Kind, at: u64) -> Self {
        Self { kind, at }
    }
}

/// De onde a entrada está vindo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    GameInput,
    None,
    XInput,
    Hid,
}

impl Source {
    fn code(self) -> u32 {
        match self {
            Source::GameInput => 3,
            Source::None => 0,
            Source::XInput => 1,
            Source::Hid => 2,
        }
    }

    fn from_code(code: u32) -> Self {
        match code {
            3 => Source::GameInput,
            1 => Source::XInput,
            2 => Source::Hid,
            _ => Source::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Source::GameInput => "GameInput 3 (Microsoft)",
            Source::None => "nenhum controle",
            Source::XInput => "XInput (xusb)",
            Source::Hid => "HID direto",
        }
    }
}

/* ------------------------------------------------------------------ */
/* Relógio                                                            */
/* ------------------------------------------------------------------ */

/// Frequência do contador de alta resolução, lida uma vez.
///
/// No Windows moderno é fixa e vale para o processo inteiro, então guardar
/// evita uma chamada por leitura de controle — e são milhares por segundo.
pub fn qpc_frequency() -> u64 {
    use std::sync::OnceLock;
    static FREQUENCY: OnceLock<u64> = OnceLock::new();
    *FREQUENCY.get_or_init(|| {
        let mut value = 0i64;
        unsafe { QueryPerformanceFrequency(&mut value).ok() };
        value.max(1) as u64
    })
}

pub fn qpc() -> u64 {
    let mut value = 0i64;
    unsafe { QueryPerformanceCounter(&mut value).ok() };
    value as u64
}

/// De ciclos do contador para milissegundos.
pub fn ticks_to_ms(ticks: u64) -> f64 {
    ticks as f64 * 1000.0 / qpc_frequency() as f64
}

/* ------------------------------------------------------------------ */
/* Fila                                                               */
/* ------------------------------------------------------------------ */

/// Fila circular de um produtor e um consumidor, sem travas.
pub struct EventQueue {
    slots: Box<[std::cell::UnsafeCell<InputEvent>]>,
    /// Escrito só pelo produtor, lido pelos dois.
    head: AtomicUsize,
    /// Escrito só pelo consumidor, lido pelos dois.
    tail: AtomicUsize,
    /// Eventos descartados por fila cheia. Se isto sobe, o desenho está lento
    /// demais para acompanhar a entrada, e é melhor saber disso do que fingir.
    dropped: AtomicUsize,
    /// Acorda o laço de desenho quando um evento entra.
    ///
    /// POR QUE ISTO EXISTE: parado, o laço não desenha — ele dorme. Sem um
    /// sinal, um toque no controle só seria notado quando o laço acordasse
    /// sozinho, e o atraso seria o tempo de espera inteiro. Com o sinal, o
    /// toque acorda o laço na hora, e dormir não custa latência nenhuma.
    wake: HANDLE,
    /// Quem produz são duas threads: a leitura do controle e a vigia do botão Xbox. Sem a
    /// trava, as duas podiam escolher a mesma posição e um dos botões se perdia. Ela dura
    /// uma escrita de memória; a leitura do laço de desenho não passa por ela.
    produzindo: AtomicBool,
}

// SAFETY: o acesso às células é disciplinado pelos índices — o produtor só
// escreve onde o consumidor ainda não chegou, e o consumidor só lê o que o
// produtor já publicou com `Release`.
unsafe impl Sync for EventQueue {}
unsafe impl Send for EventQueue {}

impl EventQueue {
    pub fn new() -> Arc<Self> {
        let slots = (0..CAPACITY)
            .map(|_| {
                std::cell::UnsafeCell::new(InputEvent::new(Kind::Axis { x: 0.0, y: 0.0 }, 0))
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();

        // Reinício automático: quem espera consome o sinal e volta a dormir sem
        // precisar zerá-lo à mão.
        let wake = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();

        Arc::new(Self {
            slots,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            wake,
            produzindo: AtomicBool::new(false),
        })
    }

    /// O objeto que o laço de desenho espera quando não há nada para desenhar.
    pub fn wake_handle(&self) -> HANDLE {
        self.wake
    }

    /// Chamado pelas threads de entrada, uma de cada vez (ver `produzindo`).
    ///
    /// Descarta quando cheio em vez de esperar: numa fila de entrada, o evento
    /// velho não interessa mais do que manter a leitura em dia. Esperar aqui
    /// seria trocar a garantia de latência por completude que ninguém pediu.
    pub fn push(&self, event: InputEvent) -> bool {
        while self.produzindo.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            std::hint::spin_loop();
        }
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);

        if head.wrapping_sub(tail) >= CAPACITY {
            self.produzindo.store(false, Ordering::Release);
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        // SAFETY: esta posição está além do que o consumidor já leu, então
        // ninguém mais a toca até o `store` abaixo publicá-la.
        unsafe { *self.slots[head & MASK].get() = event }

        self.head.store(head.wrapping_add(1), Ordering::Release);
        self.produzindo.store(false, Ordering::Release);

        // Publicar ANTES de acordar. Ao contrário, o laço poderia acordar,
        // olhar a fila, não achar nada e voltar a dormir com o evento já
        // consumido — e aí o toque só apareceria no despertar seguinte.
        if !self.wake.is_invalid() {
            unsafe {
                let _ = SetEvent(self.wake);
            }
        }
        true
    }

    /// Só o laço de desenho chama isto.
    pub fn pop(&self) -> Option<InputEvent> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);

        if tail == head {
            return None;
        }

        // SAFETY: o `Acquire` acima emparelha com o `Release` do produtor, então
        // o dado desta posição já está publicado por inteiro.
        let event = unsafe { *self.slots[tail & MASK].get() };

        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(event)
    }

    pub fn dropped(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/* ------------------------------------------------------------------ */
/* Estatísticas do dispositivo                                        */
/* ------------------------------------------------------------------ */

/// O que a thread de entrada mede sobre o próprio dispositivo.
///
/// Existe para responder à pergunta que ninguém consegue responder de fora:
/// **este controle entrega quantas leituras por segundo, de verdade?** A
/// resposta não está na embalagem nem no driver; está no intervalo entre dois
/// relatórios consecutivos.
#[derive(Default)]
pub struct Stats {
    source: AtomicU32,
    reports: AtomicU64,
    intervals: AtomicU64,
    sum_ticks: AtomicU64,
    min_ticks: AtomicU64,
    max_ticks: AtomicU64,
}

impl Stats {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            min_ticks: AtomicU64::new(u64::MAX),
            ..Default::default()
        })
    }

    fn record(&self, gap: u64) {
        self.reports.fetch_add(1, Ordering::Relaxed);
        if gap == 0 {
            return;
        }
        self.intervals.fetch_add(1, Ordering::Relaxed);
        self.sum_ticks.fetch_add(gap, Ordering::Relaxed);
        self.min_ticks.fetch_min(gap, Ordering::Relaxed);
        self.max_ticks.fetch_max(gap, Ordering::Relaxed);
    }

    pub fn reports(&self) -> u64 {
        self.reports.load(Ordering::Relaxed)
    }

    fn set_source(&self, source: Source) {
        self.source.store(source.code(), Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        let intervals = self.intervals.load(Ordering::Relaxed);
        let sum = self.sum_ticks.load(Ordering::Relaxed);
        let min = self.min_ticks.load(Ordering::Relaxed);
        let max = self.max_ticks.load(Ordering::Relaxed);

        let mean_ms = if intervals > 0 {
            ticks_to_ms(sum / intervals)
        } else {
            0.0
        };

        StatsSnapshot {
            source: Source::from_code(self.source.load(Ordering::Relaxed)),
            reports: self.reports.load(Ordering::Relaxed),
            mean_hz: if mean_ms > 0.0 { 1000.0 / mean_ms } else { 0.0 },
            mean_ms,
            min_ms: if min == u64::MAX { 0.0 } else { ticks_to_ms(min) },
            max_ms: ticks_to_ms(max),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StatsSnapshot {
    pub source: Source,
    pub reports: u64,
    pub mean_hz: f64,
    pub mean_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
}

/* ------------------------------------------------------------------ */
/* Thread                                                             */
/* ------------------------------------------------------------------ */

/// Sinaliza à thread de entrada que é hora de encerrar.
pub struct InputShutdown(Arc<AtomicBool>);

impl InputShutdown {
    pub fn signal(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Sobe a thread de entrada.
///
/// A prioridade de tempo crítico e a fixação a um núcleo não são exagero: uma
/// thread que acorda mil vezes por segundo e faz quase nada é a candidata
/// perfeita a ser preterida pelo escalonador, e cada vez que isso acontece a
/// entrada engasga. Fixá-la também evita que ela migre entre núcleos e perca o
/// cache a cada migração.
///
/// O núcleo 1, e não o 0: o zero costuma receber as interrupções do sistema, e
/// dividir com elas anula o ganho de fixar.
#[repr(C)]
#[derive(Default,Clone,Copy)]
struct GameInputState {timestamp:u64,buttons:u32,left_trigger:f32,right_trigger:f32,x:f32,y:f32,sony:u32,rx:f32,ry:f32}

/* O CONTROLE INTEIRO, PARA O MOUSE DO CONTROLE. A navegação da Vitrine vive de eventos
 * (aperto, direção); o mouse precisa do estado: os dois analógicos, os gatilhos e se cada
 * botão está apertado AGORA (segurar o A arrasta). Quem lê é `mouse_controle`, no ritmo
 * dele. Os botões usam os bits do GameInput; o XInput é traduzido para eles. */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bruto {
    pub botoes: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
    pub ligado: bool,
}
pub mod bit {
    pub const MENU: u32 = 0x1;
    pub const VIEW: u32 = 0x2;
    pub const A: u32 = 0x4;
    pub const B: u32 = 0x8;
    pub const X: u32 = 0x10;
    pub const Y: u32 = 0x20;
    pub const CIMA: u32 = 0x40;
    pub const BAIXO: u32 = 0x80;
    pub const ESQUERDA: u32 = 0x100;
    pub const DIREITA: u32 = 0x200;
    pub const LB: u32 = 0x400;
    pub const RB: u32 = 0x800;
    pub const L3: u32 = 0x1000;
    pub const R3: u32 = 0x2000;
}
static BRUTO: std::sync::Mutex<Bruto> = std::sync::Mutex::new(Bruto { botoes: 0, lx: 0., ly: 0., rx: 0., ry: 0., lt: 0., rt: 0., ligado: false });
pub fn bruto() -> Bruto {
    *BRUTO.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn publicar(b: Bruto) {
    *BRUTO.lock().unwrap_or_else(|e| e.into_inner()) = b;
}
/// Os botões do XInput e os mesmos nos bits do GameInput.
const PARES: [(u16, u32); 14] = [(0x1, bit::CIMA), (0x2, bit::BAIXO), (0x4, bit::ESQUERDA), (0x8, bit::DIREITA), (0x10, bit::MENU), (0x20, bit::VIEW),
        (0x40, bit::L3), (0x80, bit::R3), (0x100, bit::LB), (0x200, bit::RB), (0x1000, bit::A), (0x2000, bit::B), (0x4000, bit::X), (0x8000, bit::Y)];
/// Os botões do XInput nos bits do GameInput.
fn de_xinput(w: u16) -> u32 {
    PARES.iter().filter(|(x, _)| w & x != 0).fold(0, |b, (_, g)| b | g)
}
/// O contrário, para quem fala XInput (o jogo remoto): os botões, os eixos `[lx, ly, rx, ry]`
/// com o para cima positivo, e os gatilhos.
pub fn para_xinput(b: &Bruto) -> (u16, [i16; 4], [u8; 2]) {
    let eixo = |v: f32| (v.clamp(-1., 1.) * 32767.) as i16;
    let gatilho = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    (PARES.iter().filter(|(_, g)| b.botoes & g != 0).fold(0, |w, (x, _)| w | x),
        [eixo(b.lx), eixo(-b.ly), eixo(b.rx), eixo(-b.ry)], [gatilho(b.lt), gatilho(b.rt)])
}
/// O que cada botão faz na navegação, nos bits do GameInput (não nos do XInput). Os dois
/// últimos são LT e RT, que chegam pela pressão (`com_gatilhos`).
const MAPA: [(u32, Kind); 11] = [(bit::A, Kind::Accept), (bit::B, Kind::Back), (bit::X, Kind::Alternate), (bit::Y, Kind::Search),
    (bit::LB, Kind::TabPrev), (bit::RB, Kind::TabNext), (bit::MENU, Kind::Menu), (0x10000, Kind::FilterPrev), (0x20000, Kind::FilterNext), (bit::L3, Kind::Analogico), (bit::R3, Kind::R3)];
fn com_gatilhos(botoes: u32, lt: f32, rt: f32) -> u32 {
    botoes | if lt >= GATILHO_LIMIAR { 0x10000 } else { 0 } | if rt >= GATILHO_LIMIAR { 0x20000 } else { 0 }
}
fn direcional(botoes: u32) -> Option<Direction> {
    if botoes & bit::CIMA != 0 { Some(Direction::Up) }
    else if botoes & bit::BAIXO != 0 { Some(Direction::Down) }
    else if botoes & bit::ESQUERDA != 0 { Some(Direction::Left) }
    else if botoes & bit::DIREITA != 0 { Some(Direction::Right) }
    else { None }
}
/// O chapéu de oito posições (0 em cima, no sentido do relógio) nos bits do direcional.
fn do_chapeu(posicao: i32) -> u32 {
    match posicao {
        0 => bit::CIMA,
        1 => bit::CIMA | bit::DIREITA,
        2 => bit::DIREITA,
        3 => bit::BAIXO | bit::DIREITA,
        4 => bit::BAIXO,
        5 => bit::BAIXO | bit::ESQUERDA,
        6 => bit::ESQUERDA,
        7 => bit::CIMA | bit::ESQUERDA,
        _ => 0,
    }
}
extern "C" {
    fn vgi_open()->*mut std::ffi::c_void;
    fn vgi_close(p:*mut std::ffi::c_void);
    fn vgi_read(p:*mut std::ffi::c_void,state:*mut GameInputState)->i32;
    fn vgi_wait(p:*mut std::ffi::c_void,ms:u32);
    fn vgi_guide(p:*mut std::ffi::c_void)->u32;
    fn vgi_guide_down(p:*mut std::ffi::c_void)->u32;
    fn vgi_now(p:*mut std::ffi::c_void)->u64;
    fn vgi_devices(out:*mut VgiDevice,max:u32)->u32;
    fn vgi_block(ids:*const u8,count:u32);
}

#[repr(C)]
#[derive(Clone,Copy)]
struct VgiDevice {id:[u8;32],vendor:u16,product:u16,name:[u8;128]}

/// Um controle ligado: o `deviceId` do GameInput em hexadecimal e o nome dele.
pub struct Controle { pub id: String, pub nome: String }

/// Os controles ligados agora (GameInput).
pub fn controles() -> Vec<Controle> {
    let mut buf = [VgiDevice{id:[0;32],vendor:0,product:0,name:[0;128]}; 16];
    let n = unsafe { vgi_devices(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    buf[..n.min(16)].iter().map(|d| {
        let fim = d.name.iter().position(|c| *c == 0).unwrap_or(d.name.len());
        Controle { id: d.id.iter().map(|b| format!("{b:02x}")).collect(), nome: String::from_utf8_lossy(&d.name[..fim]).trim().to_owned() }
    }).collect()
}

/// Há controle bloqueado: a leitura fica no GameInput mesmo sem controle livre, em vez de
/// cair no XInput (que não sabe qual aparelho é qual e obedeceria a todos).
static ALGUM_BLOQUEADO: AtomicBool = AtomicBool::new(false);

/// Os controles (ids de `controles`) que não comandam a Vitrine: estão em outra tela.
pub fn bloquear_controles(ids: &[String]) {
    let bytes: Vec<u8> = ids.iter().filter_map(|h| {
        let h = h.trim_start_matches("gi:");
        (h.len() == 64).then(|| (0..32).map(|i| u8::from_str_radix(&h[i*2..i*2+2], 16).unwrap_or(0)).collect::<Vec<u8>>())
    }).flatten().collect();
    ALGUM_BLOQUEADO.store(!bytes.is_empty(), Ordering::Release);
    unsafe { vgi_block(bytes.as_ptr(), (bytes.len() / 32) as u32) };
}
/* O BOTÃO DO GUIA TEM DUAS ESCUTAS, e a segunda existe por causa da tela cheia exclusiva.
 *
 * O GameInput entrega o guia em segundo plano (`GameInputEnableBackgroundGuideButton`),
 * mas com um jogo em tela cheia exclusiva na frente ele deixa de entregar: medido com o
 * Lies of P, 21 apertos vistos pelo XInput e nenhum pelo GameInput. Era o "menu rápido
 * que só abre às vezes". O XInput (função 100, a que traz o guia) lê o botão em segundo
 * plano em qualquer modo de tela, então uma vigia só do guia roda ao lado.
 *
 * UM APERTO, UM EVENTO: as duas escutas veem o mesmo aperto quando as duas funcionam, e
 * dois eventos abririam e fechariam o menu. O aperto que chega até `GUIA_JANELA_MS`
 * depois do de OUTRA escuta é o mesmo, e não entra. */
const FONTE_GAMEINPUT: u8 = 1;
const FONTE_LEITOR: u8 = 2;
const FONTE_VIGIA: u8 = 3;
const GUIA_JANELA_MS: f64 = 400.0;
/// O último guia aceito: o instante (QPC) nos bits altos e a escuta nos dois de baixo.
static ULTIMO_GUIA: AtomicU64 = AtomicU64::new(0);

/// O mesmo aperto visto por outra escuta? Puro, para testar.
fn guia_repetido(ultimo: u64, at: u64, fonte: u8, janela_ticks: u64) -> bool {
    let (quando, quem) = (ultimo >> 2, (ultimo & 3) as u8);
    ultimo != 0 && quem != fonte && at.abs_diff(quando) < janela_ticks
}

/// Quanto o botão central precisa ficar apertado para virar a troca de aplicativo.
/// COMO NO XBOX: o toque (o menu rápido) vale ao SOLTAR antes disso; segurado, vai direto
/// para a troca, sem passar pelo menu rápido. Antes o toque valia no aperto, e segurar
/// abria o menu rápido primeiro.
pub const GUIA_SEGURADO_MS: f64 = 600.0;
static ULTIMO_SEGURADO: AtomicU64 = AtomicU64::new(0);

/// O botão segurado, visto por uma escuta. Cada escuta tem o seu; o mesmo aperto visto
/// por duas vira um evento só, pela mesma janela do guia.
#[derive(Default)]
struct Segurado {
    desde: Option<u64>,
    disparou: bool,
}
impl Segurado {
    /// Visto apertado agora (o toque ainda pode vir ao soltar).
    fn apertado(&self) -> bool {
        self.desde.is_some()
    }
    fn update(&mut self, down: bool, at: u64, queue: &EventQueue, fonte: u8) {
        if !down {
            // Soltou antes do segurado: foi um toque.
            if self.desde.is_some() && !self.disparou {
                guia(queue, at, fonte);
            }
            *self = Self::default();
            return;
        }
        let desde = *self.desde.get_or_insert(at);
        if !self.disparou && ticks_to_ms(at.saturating_sub(desde)) >= GUIA_SEGURADO_MS {
            self.disparou = true;
            let janela = (GUIA_JANELA_MS / 1000.0 * qpc_frequency() as f64) as u64;
            if !guia_repetido(ULTIMO_SEGURADO.load(Ordering::Acquire), at, fonte, janela) {
                ULTIMO_SEGURADO.store(at << 2 | u64::from(fonte), Ordering::Release);
                queue.push(InputEvent::new(Kind::GuideHold, at));
            }
        }
    }
}

fn guia(queue: &EventQueue, at: u64, fonte: u8) {
    let janela = (GUIA_JANELA_MS / 1000.0 * qpc_frequency() as f64) as u64;
    let ultimo = ULTIMO_GUIA.load(Ordering::Acquire);
    if guia_repetido(ultimo, at, fonte, janela) {
        return;
    }
    ULTIMO_GUIA.store(at << 2 | u64::from(fonte), Ordering::Release);
    queue.push(InputEvent::new(Kind::Guide, at));
}

/// A vigia do guia pelo XInput. Só o botão do guia: o resto do controle continua com a
/// leitura principal. Parada quando há controle bloqueado (de outra tela): o XInput não
/// sabe qual aparelho é qual e obedeceria ao guia de todos.
unsafe fn vigiar_guia(queue: &EventQueue, stop: &AtomicBool) {
    let Some(ler) = xinput_extended() else { return };
    /* ESTA THREAD NUNCA É ECONOMIZADA. Com um jogo aberto o processo inteiro entra no modo de
     * economia do Windows (ver `prioridade.rs`), e nele uma espera de 8 ms pode virar
     * centenas: com o Lies of P, de 45 apertos do guia (100 ms cada um) a vigia viu 6. O
     * menu "não abria" e, de tanto apertar, abria e fechava. Tempo crítico e fora da
     * economia, como a leitura principal do controle. */
    {
        use windows::Win32::System::Threading::*;
        let thread = GetCurrentThread();
        let _ = SetThreadPriority(thread, THREAD_PRIORITY_TIME_CRITICAL);
        let estado = THREAD_POWER_THROTTLING_STATE { Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
        let _ = SetThreadInformation(thread, ThreadPowerThrottling, &estado as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<THREAD_POWER_THROTTLING_STATE>() as u32);
    }
    let mut segurado: [Segurado; 4] = Default::default();
    let mut ligado = [false; 4];
    let mut volta = 0u32;
    while !stop.load(Ordering::Acquire) {
        // Controle desligado é conferido uma vez por segundo; ligado, a cada 8 ms.
        let procurar = volta % 125 == 0;
        volta = volta.wrapping_add(1);
        let bloqueado = ALGUM_BLOQUEADO.load(Ordering::Acquire);
        for slot in 0..4usize {
            if !ligado[slot] && !procurar {
                continue;
            }
            let mut state = XINPUT_STATE::default();
            ligado[slot] = ler(slot as u32, &mut state) == 0;
            let down = ligado[slot] && state.Gamepad.wButtons.0 & 0x0400 != 0;
            // O toque sai do `Segurado`, ao soltar.
            segurado[slot].update(down && !bloqueado, qpc(), queue, FONTE_VIGIA);
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

/// O controle que o GameInput está lendo agora é da Sony (ver `vigiar_guia_sony`).
static SONY_NO_GAMEINPUT: AtomicBool = AtomicBool::new(false);

/// A vigia do botão PS, lido direto do aparelho enquanto o GameInput lê o resto.
///
/// O CONTROLE DO PS5 NÃO TINHA A SEGUNDA ESCUTA: a do guia (`vigiar_guia`) é pelo XInput, que
/// não enxerga controle da Sony. Quando o GameInput não entregava o botão PS, não havia mais
/// ninguém: da área de trabalho não se voltava, e do jogo não se abria o menu. O mesmo aperto
/// visto pelas duas vale um (`guia_repetido`).
unsafe fn vigiar_guia_sony(queue: &EventQueue, stop: &AtomicBool) {
    use std::time::Duration;
    let vale = || !stop.load(Ordering::Acquire) && SONY_NO_GAMEINPUT.load(Ordering::Acquire) && !ALGUM_BLOQUEADO.load(Ordering::Acquire);
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1000));
        if !vale() { continue; }
        let Some(controle) = HidGamepad::find_que(|c| c.family == crate::controller_glyphs::Family::PlayStation) else { continue };
        let Ok(event) = CreateEventW(None, true, false, None) else { return };
        let mut report = vec![0u8; controle.report_len];
        let mut segurado = Segurado::default();
        while vale() {
            // Só o estado de agora interessa: o que se juntou nos 8 ms sai da fila do Windows.
            let _ = HidD_FlushQueue(controle.handle);
            match controle.ler(event, &mut report) {
                Leitura::Dados(n) => {
                    let baixo = sony_estado(controle.product, controle.report_len, &report[..n]).is_some_and(|(_, guia)| guia);
                    segurado.update(baixo, qpc(), queue, FONTE_VIGIA);
                }
                Leitura::Nada => {}
                Leitura::Fim => break,
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        let _ = CloseHandle(event);
    }
}

unsafe fn run_gameinput(queue:&EventQueue,stats:&Stats,stop:&AtomicBool,nav:&mut Navigator)->bool {
    let p=vgi_open();if p.is_null(){return false;}
    let mut state=GameInputState::default();
    if vgi_read(p,&mut state)!=1 {
        // The device enumeration callback may not have delivered its initial report yet.
        vgi_wait(p,250);
        // Só controles de outra tela ligados: fica aqui, parado, sem cair no XInput.
        if vgi_read(p,&mut state)!=1 && !ALGUM_BLOQUEADO.load(Ordering::Acquire) {vgi_close(p);return false;}
    }
    stats.set_source(Source::GameInput);
    let mut sony=u32::MAX;let mut at_previous=0;let mut fresh=true;let mut segurado=Segurado::default();
    *nav=Navigator::default();
    while !stop.load(Ordering::Acquire) {
        let api_now=vgi_now(p);let now=qpc();
        // Historical readings carry the acquisition time, not how fast this
        // consumer drained a backlog. GameInput timestamps are microseconds.
        let at=if fresh {now.saturating_sub(api_now.saturating_sub(state.timestamp).saturating_mul(qpc_frequency())/1_000_000)}else{now};
        if fresh {
            publicar(Bruto{botoes:state.buttons,lx:state.x,ly:state.y,rx:state.rx,ry:state.ry,lt:state.left_trigger,rt:state.right_trigger,ligado:true});
            stats.record(if at_previous==0{0}else{state.timestamp.saturating_sub(at_previous).saturating_mul(qpc_frequency())/1_000_000});at_previous=state.timestamp;
            if sony!=state.sony {sony=state.sony;SONY_NO_GAMEINPUT.store(sony!=0,Ordering::Release);queue.push(InputEvent::new(Kind::ControllerChanged(if sony!=0 {crate::controller_glyphs::Family::PlayStation}else{crate::controller_glyphs::Family::Xbox}),at));}
            nav.button_edges(com_gatilhos(state.buttons,state.left_trigger,state.right_trigger),at,queue,&MAPA);
            nav.publish_axis(state.x,state.y,at,queue);
        }
        nav.gatilhos(state.left_trigger,state.right_trigger,qpc(),queue);
        let apertos=vgi_guide(p);
        let guia_baixo=vgi_guide_down(p)!=0;
        let visto=segurado.apertado();
        // O toque sai ao soltar (no `Segurado`). Um toque tão rápido que a leitura nunca o
        // viu apertado só existe na contagem: vale na hora.
        segurado.update(guia_baixo,qpc(),queue,FONTE_GAMEINPUT);
        if apertos>0 && !guia_baixo && !visto {guia(queue,at,FONTE_GAMEINPUT);}
        if let Some(d)=direcional(state.buttons) {nav.step(d,at,queue)}else{nav.axis(state.x,state.y,at,queue)}
        // Drain history before waiting: a quick press/release cannot disappear in a latest-state sample.
        let next=vgi_read(p,&mut state);
        if next<0{break;}
        fresh=next==1;
        // Com o guia apertado, acorda a cada 8 ms: é assim que o segurado é medido.
        if !fresh {vgi_wait(p,if nav.latched.is_some()||guia_baixo||nav.gatilho_segurado(){8}else{250});}
    }
    SONY_NO_GAMEINPUT.store(false,Ordering::Release);
    publicar(Bruto::default());
    nav.publish_axis(0.,0.,qpc(),queue);*nav=Navigator::default();vgi_close(p);true
}

pub fn spawn(queue: Arc<EventQueue>, stats: Arc<Stats>) -> InputShutdown {
    let stop = Arc::new(AtomicBool::new(false));
    let shutdown = InputShutdown(stop.clone());
    {
        let (queue, stop) = (queue.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("vitrine-guia".into()).spawn(move || unsafe { vigiar_guia(&queue, &stop) });
    }
    {
        let (queue, stop) = (queue.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("vitrine-guia-ps".into()).spawn(move || unsafe { vigiar_guia_sony(&queue, &stop) });
    }

    std::thread::Builder::new()
        .name("vitrine-input".into())
        .spawn(move || unsafe {
            let thread = GetCurrentThread();
            let _ = SetThreadPriority(thread, THREAD_PRIORITY_TIME_CRITICAL);
            pin_to_performance_core(thread);

            let mut state = Navigator::default();

            // Um dispositivo HID que abre mas não entrega nada não pode ser
            // tentado de novo em laço: ele prenderia a entrada num caminho
            // morto. Uma vez que falha, o XInput assume.
            let mut hid_usable = true;

            while !stop.load(Ordering::Acquire) {
                if run_gameinput(&queue,&stats,&stop,&mut state) {continue;}
                let hid = if hid_usable { HidGamepad::find() } else { None };

                if let Some(device) = hid {
                    stats.set_source(Source::Hid);
                    queue.push(InputEvent::new(Kind::ControllerChanged(device.family),qpc()));
                    let before = stats.reports();
                    device.run(&queue, &stats, &stop, &mut state);
                    queue.push(InputEvent::new(Kind::Axis{x:0.,y:0.},qpc()));
                    state=Navigator::default();
                    if stats.reports() == before {
                        hid_usable = false;
                    }
                } else if let Some(slot) = xinput_present() {
                    stats.set_source(Source::XInput);
                    queue.push(InputEvent::new(Kind::ControllerChanged(crate::controller_glyphs::Family::Xbox),qpc()));
                    run_xinput(&queue, &stats, &stop, &mut state, slot);
                    queue.push(InputEvent::new(Kind::Axis{x:0.,y:0.},qpc()));
                    state=Navigator::default();
                } else {
                    stats.set_source(Source::None);
                    hid_usable = true; // nada conectado: vale procurar de novo
                    // Procurar controle não é urgente; meio segundo entre
                    // tentativas mantém a thread praticamente ociosa.
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
        })
        .expect("não consegui criar a thread de entrada");

    shutdown
}

/// Prende a thread a um núcleo de desempenho, pela via que o escalonador
/// entende.
///
/// POR QUE NÃO `SetThreadAffinityMask` COM UM NÚMERO FIXO: a máscara é uma
/// ordem, não um pedido. Ela sobrepõe o escalonador e, num processador híbrido,
/// o núcleo escolhido às cegas pode ser de eficiência — que é o contrário do
/// que se quer para uma thread que precisa acordar mil vezes por segundo. Pior:
/// como a máscara ignora a topologia, o mesmo número de núcleo significa coisas
/// diferentes em máquinas diferentes.
///
/// Os conjuntos de CPU são a via moderna. O sistema descreve cada processador
/// lógico com uma classe de eficiência, e escolher a classe mais alta acerta
/// tanto no híbrido quanto no homogêneo. E `SetThreadSelectedCpuSets` é uma
/// preferência que o escalonador respeita, não uma amarra que ele obedece
/// mesmo quando é ruim.
///
/// O núcleo zero é evitado de propósito: é onde o Windows concentra o trabalho
/// de sistema por padrão, e dividir com ele anula o ganho de prender.
unsafe fn pin_to_performance_core(thread: HANDLE) {
    use windows::Win32::System::SystemInformation::{
        GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
    };

    let process = GetCurrentProcess();

    // Primeira chamada só para descobrir o tamanho; ela falha de propósito.
    let mut needed = 0u32;
    let _ = GetSystemCpuSetInformation(None, 0, &mut needed, process, 0);
    if needed == 0 {
        return;
    }

    let mut buffer = vec![0u8; needed as usize];
    let filled = GetSystemCpuSetInformation(
        Some(buffer.as_mut_ptr() as *mut SYSTEM_CPU_SET_INFORMATION),
        needed,
        &mut needed,
        process,
        0,
    );
    if !filled.as_bool() {
        return;
    }

    // As entradas têm tamanho variável: cada uma diz o próprio, e o percurso
    // avança por esse valor em vez de por um passo fixo.
    let mut best: Option<(u8, u32)> = None;
    let mut offset = 0usize;

    while offset + std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>() <= buffer.len() {
        let entry = &*(buffer.as_ptr().add(offset) as *const SYSTEM_CPU_SET_INFORMATION);
        let size = entry.Size as usize;
        if size == 0 {
            break;
        }

        let set = &entry.Anonymous.CpuSet;
        let class = set.EfficiencyClass;
        let logical = set.LogicalProcessorIndex;

        if logical != 0 {
            let better = match best {
                // Classe mais alta ganha; empatando, o menor índice, para a
                // escolha ser estável entre execuções.
                Some((best_class, _)) => class > best_class,
                None => true,
            };
            if better {
                best = Some((class, set.Id));
            }
        }

        offset += size;
    }

    if let Some((_, id)) = best {
        let _ = SetThreadSelectedCpuSets(thread, &[id]);
    }
}

/* ------------------------------------------------------------------ */
/* Direção a partir de eixos e botões                                 */
/* ------------------------------------------------------------------ */

/// Transforma posição contínua em movimento discreto de foco.
///
/// É a peça que decide se navegar "parece bom". Empurrar o analógico uma vez
/// tem que andar uma casa; segurar tem que repetir, mas nem rápido demais (a
/// seleção foge) nem devagar demais (parece travado). Os três números no topo
/// do arquivo são o ajuste.
#[derive(Default)]
struct Navigator {
    latched: Option<Direction>,
    /// Instante do último movimento emitido, em ciclos do contador.
    last: u64,
    /// Já passou da primeira repetição? Depois dela o intervalo encurta.
    repeating: bool,
    /// Quantas repetições este aperto já deu.
    repeats: u32,
    buttons: u32,
    /// Última posição de analógico publicada, para não republicar tremor.
    published_axis: (f32, f32),
    /// LT e RT segurados: desde quando, e a última página que cada um deu.
    gatilhos: [Option<(u64, u64)>; 2],
}

/* O GATILHO SEGURADO ROLA BRUTALMENTE RÁPIDO. Apertar dá uma página (o evento de
 * sempre); segurar, depois de uma pausa curta, repete as páginas, e quanto mais fundo
 * o gatilho, mais rápido: de ~7 páginas por segundo no começo do curso a ~30 no fundo,
 * e ainda mais depois de um segundo segurando. Só repete com a Tungsten na frente: o
 * RT segurado num jogo de corrida é o acelerador, não uma lista. */
const GATILHO_LIMIAR: f32 = 0.12;
const GATILHO_ESPERA_MS: u64 = 260;
fn intervalo_do_gatilho_ms(pressao: f32, segurando_ms: u64) -> u64 {
    let p = ((pressao - GATILHO_LIMIAR) / (1.0 - GATILHO_LIMIAR)).clamp(0.0, 1.0);
    let base = 140.0 - 108.0 * p; // 140 ms leve, 32 ms no fundo
    let base = if segurando_ms > GATILHO_ESPERA_MS + 1000 { base * 0.6 } else { base };
    (base as u64).max(16)
}
fn tungsten_na_frente() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let janela = GetForegroundWindow();
        if janela.0.is_null() { return false; }
        let mut dono = 0u32;
        GetWindowThreadProcessId(janela, Some(&mut dono));
        dono == std::process::id()
    }
}

/// Quanto o analógico precisa andar para valer uma publicação nova.
///
/// POR QUE ISTO EXISTE, E O NÚMERO VEIO DE MEDIÇÃO: um controle parado não fica
/// parado. O analógico oscila alguns milésimos e o driver publica um estado
/// novo a cada oscilação. Com o laço de desenho dormindo até algo acontecer,
/// esse tremor virava "algo aconteceu": cento e um quadros desenhados em dez
/// segundos com ninguém tocando em nada.
///
/// Filtrar aqui, na origem, é melhor que filtrar no desenho. O evento que não é
/// publicado não atravessa a fila, não acorda o laço e não custa nada. Um
/// filtro do outro lado já teria pago o despertar.
const AXIS_EPSILON: f32 = 0.02;

impl Navigator {
    /// LT e RT de 0 a 1. Chamado a cada leitura, mudou o relatório ou não.
    fn gatilhos(&mut self, lt: f32, rt: f32, at: u64, queue: &EventQueue) {
        let ms = |d: u64| d.saturating_mul(1000) / qpc_frequency();
        let mut frente: Option<bool> = None;
        for (lado, pressao) in [(0usize, lt), (1usize, rt)] {
            if pressao < GATILHO_LIMIAR { self.gatilhos[lado] = None; continue; }
            let Some((desde, ultimo)) = self.gatilhos[lado] else { self.gatilhos[lado] = Some((at, at)); continue; };
            let segurando = ms(at.saturating_sub(desde));
            if segurando < GATILHO_ESPERA_MS { continue; }
            if ms(at.saturating_sub(ultimo)) < intervalo_do_gatilho_ms(pressao, segurando) && ultimo != desde { continue; }
            if !*frente.get_or_insert_with(tungsten_na_frente) { self.gatilhos[lado] = Some((desde, at)); continue; }
            queue.push(InputEvent::new(Kind::Pagina(lado == 1), at));
            self.gatilhos[lado] = Some((desde, at));
        }
    }
    fn gatilho_segurado(&self) -> bool { self.gatilhos.iter().any(Option::is_some) }
    fn axis(&mut self, x: f32, y: f32, at: u64, queue: &EventQueue) {
        let magnitude = (x * x + y * y).sqrt();

        if magnitude < STICK_RELEASE {
            self.latched = None;
            self.repeating = false;
            return;
        }
        if magnitude < STICK_DEADZONE {
            return;
        }

        // O eixo dominante vence: diagonal em grade de cartões é ambígua, e
        // escolher um dos dois é sempre melhor que andar em L.
        let direction = if x.abs() > y.abs() {
            if x > 0.0 {
                Direction::Right
            } else {
                Direction::Left
            }
        } else if y > 0.0 {
            Direction::Down
        } else {
            Direction::Up
        };

        self.step(direction, at, queue);
    }

    fn step(&mut self, direction: Direction, at: u64, queue: &EventQueue) {
        let frequency = qpc_frequency();
        let elapsed_ms = if self.last == 0 {
            u64::MAX
        } else {
            (at.saturating_sub(self.last)) * 1000 / frequency
        };

        let fresh = self.latched != Some(direction);
        let due = if self.repeating {
            elapsed_ms >= repeat_after(self.repeats)
        } else {
            elapsed_ms >= REPEAT_FIRST_MS
        };

        if fresh {
            self.latched = Some(direction);
            self.repeating = false;
            self.repeats = 0;
            self.last = at;
            queue.push(InputEvent::new(Kind::Move(direction), at));
        } else if due {
            self.repeating = true;
            self.repeats += 1;
            self.last = at;
            queue.push(InputEvent::new(Kind::Move(direction), at));
        }
    }

    fn release(&mut self) {
        self.latched = None;
        self.repeating = false;
    }

    /// Publica a posição do analógico só quando ela mudou de verdade.
    ///
    /// Dentro da zona morta, publica uma única vez o zero exato e depois cala.
    /// É o que transforma "controle conectado e parado" em silêncio completo.
    fn publish_axis(&mut self, x: f32, y: f32, at: u64, queue: &EventQueue) {
        let inside = (x * x + y * y).sqrt() < STICK_RELEASE;
        let (x, y) = if inside { (0.0, 0.0) } else { (x, y) };

        let moved = (x - self.published_axis.0).abs() > AXIS_EPSILON
            || (y - self.published_axis.1).abs() > AXIS_EPSILON;
        if !moved {
            return;
        }

        self.published_axis = (x, y);
        queue.push(InputEvent::new(Kind::Axis { x, y }, at));
    }

    /// Emite só as bordas de subida: apertar dispara uma vez, segurar não
    /// repete. Confirmar duas vezes por engano é pior que não confirmar.
    fn button_edges(&mut self, pressed: u32, at: u64, queue: &EventQueue, map: &[(u32, Kind)]) {
        let rising = pressed & !self.buttons;
        self.buttons = pressed;
        for (bit, kind) in map {
            if rising & bit != 0 {
                queue.push(InputEvent::new(*kind, at));
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* XInput                                                             */
/* ------------------------------------------------------------------ */

unsafe fn xinput_present() -> Option<u32> {
    let mut state = XINPUT_STATE::default();
    (0..4).find(|&slot| XInputGetState(slot, &mut state) == 0)
}

/// Lê o primeiro slot conectado, na cadência do temporizador.
///
/// POR QUE UM TEMPORIZADOR DE ALTA RESOLUÇÃO E NÃO `Sleep(1)`: a granularidade
/// padrão do escalonador é de aproximadamente 15 ms, e mesmo com o período de
/// temporização reduzido para 1 ms o `Sleep` continua arredondando para cima.
/// O temporizador de alta resolução acorda no instante pedido, e faz isso sem
/// queimar processador — que é o que uma espera ocupada faria.
///
/// POR QUE MEDIR PELO NÚMERO DE PACOTE: o XInput não avisa quando há novidade;
/// ele devolve o último estado conhecido. O `dwPacketNumber` só muda quando o
/// estado realmente mudou, então contar as mudanças dele é o que revela a taxa
/// verdadeira do dispositivo — e não a taxa com que nós perguntamos.
unsafe fn run_xinput(
    queue: &EventQueue,
    stats: &Stats,
    stop: &AtomicBool,
    navigator: &mut Navigator,
    slot: u32,
) {
    let timer = match CreateWaitableTimerExW(
        None,
        None,
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        TIMER_ALL_ACCESS.0,
    ) {
        Ok(timer) => timer,
        Err(_) => return,
    };

    // Negativo é tempo relativo, em unidades de 100 ns. -10_000 = 1 ms.
    let period = -10_000i64;
    if SetWaitableTimer(timer, &period, 1, None, None, false).is_err() {
        let _ = CloseHandle(timer);
        return;
    }

    /* O ESQUEMA INTEIRO, e não só os três de antes.
     *
     * A ORDEM NÃO É GOSTO: é onde todo console põe cada coisa, e é o que faz a
     * pessoa achar sem ninguém explicar. A e B confirmam e voltam; X é a ação
     * secundária sobre o que está em foco; Y abre a busca; os ombros trocam de
     * seção; o Menu abre as opções.
     *
     * NÃO EXISTE TECLA AQUI, e é esse o ponto: este programa vai ser usado no
     * sofá, com um controle e mais nada. Tudo o que só tinha atalho de teclado
     * era, na prática, inalcançável. */
    const MAP: [(u32, Kind); 9] = [
        (XINPUT_GAMEPAD_A.0 as u32, Kind::Accept),
        (XINPUT_GAMEPAD_B.0 as u32, Kind::Back),
        (XINPUT_GAMEPAD_X.0 as u32, Kind::Alternate),
        (XINPUT_GAMEPAD_Y.0 as u32, Kind::Search),
        (XINPUT_GAMEPAD_LEFT_SHOULDER.0 as u32, Kind::TabPrev),
        (XINPUT_GAMEPAD_RIGHT_SHOULDER.0 as u32, Kind::TabNext),
        (XINPUT_GAMEPAD_START.0 as u32, Kind::Menu),
        (XINPUT_GAMEPAD_LEFT_THUMB.0 as u32, Kind::Analogico),
        (XINPUT_GAMEPAD_RIGHT_THUMB.0 as u32, Kind::R3),
    ];

    /* OS GATILHOS SÃO ANALÓGICOS e não entram na máscara de botões. Vale a pena
     * usá-los mesmo assim: eles são o par que sobrou, e trocar de filtro é
     * exatamente o tipo de coisa que se faz sem olhar.
     *
     * O LIMIAR É O DA MICROSOFT — trinta — e o disparo é na SUBIDA: um gatilho
     * segurado meio apertado ficaria trocando de filtro sem parar, e um gatilho
     * é fácil de deixar meio apertado. */
    const TRIGGER_ON: u8 = 30;
    let mut trigger_left = false;
    let mut trigger_right = false;

    let read_extended = xinput_extended();
    let mut guide = GuideEdge::default();
    let mut previous_packet = 0u32;
    let mut previous_at = 0u64;

    while !stop.load(Ordering::Acquire) {
        if WaitForSingleObject(timer, 100) != WAIT_OBJECT_0 {
            continue;
        }

        let mut state = XINPUT_STATE::default();
        let status = match read_extended { Some(read) => read(slot, &mut state), None => XInputGetState(slot, &mut state) };
        if status != 0 {
            publicar(Bruto::default());
            navigator.release();
            break; // desconectou: volta a procurar
        }

        guide.update(state.Gamepad.wButtons.0 & 0x0400 != 0, qpc(), queue);
        navigator.gatilhos(state.Gamepad.bLeftTrigger as f32 / 255., state.Gamepad.bRightTrigger as f32 / 255., qpc(), queue);
        if state.dwPacketNumber == previous_packet {
            if let Some(direction)=navigator.latched {navigator.step(direction,qpc(),queue);}
            continue;
        }
        previous_packet = state.dwPacketNumber;

        // O primeiro relatório não tem intervalo: só a partir do segundo é que
        // existe distância entre dois, e é ela que revela a taxa real.
        let at = qpc();
        stats.record(if previous_at == 0 {
            0
        } else {
            at.saturating_sub(previous_at)
        });
        previous_at = at;

        let pad = &state.Gamepad;
        let buttons = pad.wButtons.0 as u32;
        {
            let eixo = |v: i16| (v as f32 / 32767.).clamp(-1., 1.);
            publicar(Bruto { botoes: de_xinput(pad.wButtons.0), lx: eixo(pad.sThumbLX), ly: -eixo(pad.sThumbLY), rx: eixo(pad.sThumbRX), ry: -eixo(pad.sThumbRY),
                lt: pad.bLeftTrigger as f32 / 255., rt: pad.bRightTrigger as f32 / 255., ligado: true });
        }

        // O direcional de setas tem prioridade sobre o analógico: quem aperta
        // a seta quer uma casa exata, não uma direção interpretada.
        let dpad = if buttons & XINPUT_GAMEPAD_DPAD_UP.0 as u32 != 0 {
            Some(Direction::Up)
        } else if buttons & XINPUT_GAMEPAD_DPAD_DOWN.0 as u32 != 0 {
            Some(Direction::Down)
        } else if buttons & XINPUT_GAMEPAD_DPAD_LEFT.0 as u32 != 0 {
            Some(Direction::Left)
        } else if buttons & XINPUT_GAMEPAD_DPAD_RIGHT.0 as u32 != 0 {
            Some(Direction::Right)
        } else {
            None
        };

        let x = pad.sThumbLX as f32 / 32767.0;
        // O eixo Y do XInput cresce para cima; a tela cresce para baixo.
        let y = -(pad.sThumbLY as f32) / 32767.0;

        match dpad {
            Some(direction) => navigator.step(direction, at, queue),
            None => navigator.axis(x, y, at, queue),
        }

        navigator.publish_axis(x, y, at, queue);
        navigator.button_edges(buttons, at, queue, &MAP);

        // Os gatilhos, na subida. Ver a nota junto do limiar.
        let left_now = pad.bLeftTrigger >= TRIGGER_ON;
        if left_now && !trigger_left {
            queue.push(InputEvent {
                kind: Kind::FilterPrev,
                at,
            });
        }
        trigger_left = left_now;

        let right_now = pad.bRightTrigger >= TRIGGER_ON;
        if right_now && !trigger_right {
            queue.push(InputEvent {
                kind: Kind::FilterNext,
                at,
            });
        }
        trigger_right = right_now;
    }

    let _ = CloseHandle(timer);
}

/* ------------------------------------------------------------------ */
/* HID                                                                */
/* ------------------------------------------------------------------ */

/// Os botões numerados do HID (o bit 0 é o botão 1) nos bits do GameInput.
fn de_hid(family: crate::controller_glyphs::Family, mask: u32) -> u32 {
    use crate::controller_glyphs::Family;
    // Sony HID usages 1/2/3/4 = square/cross/circle/triangle.
    let face = if family == Family::PlayStation { [bit::X, bit::A, bit::B, bit::Y] } else { [bit::A, bit::B, bit::X, bit::Y] };
    // 6 e 7 são os gatilhos digitais: entram como pressão, e não como botão.
    let resto = [(4, bit::LB), (5, bit::RB), (8, bit::VIEW), (9, bit::MENU), (10, bit::L3), (11, bit::R3)];
    (0..4).map(|i| (i, face[i])).chain(resto).filter(|(i, _)| mask & (1 << i) != 0).fold(0, |b, (_, g)| b | g)
}

/// O relatório de um controle da Sony, lido pela posição dos bytes: o estado inteiro e o botão
/// PS. `None`: aparelho ou relatório desconhecido (aí vale o que o HID descreve).
///
/// PELOS BYTES porque o relatório completo do Bluetooth (0x31 no DualSense, 0x11 no DualShock 4)
/// não é descrito ao Windows: depois que a Steam ou um jogo o ligava, o controle ficava mudo
/// aqui. `tamanho` é o do relatório declarado: 64 no cabo, maior no Bluetooth, onde o DualSense
/// começa num relatório 0x01 mais curto, com os botões em outro lugar.
fn sony_estado(product: u16, tamanho: usize, r: &[u8]) -> Option<(Bruto, bool)> {
    // Onde começam os analógicos, os botões e os gatilhos.
    let (eixos, botoes, gatilhos) = match (product, *r.first()?) {
        (0x0ce6 | 0x0df2, 0x01) if tamanho <= 64 => (1, 8, 5), // DualSense / Edge USB
        (0x0ce6 | 0x0df2, 0x01) => (1, 5, 8),                 // Bluetooth, simple report
        (0x0ce6 | 0x0df2, 0x31) => (2, 9, 6),                 // Bluetooth, enhanced report
        (0x05c4 | 0x09cc | 0x0ba0, 0x01) => (1, 5, 8),        // DS4 USB / adapter / Bluetooth simple
        (0x05c4 | 0x09cc, 0x11) => (3, 7, 10),                // DS4 Bluetooth, enhanced report
        _ => return None,
    };
    let (e, b, g) = (r.get(eixos..eixos + 4)?, r.get(botoes..botoes + 3)?, r.get(gatilhos..gatilhos + 2)?);
    let eixo = |v: u8| ((v as f32 - 128.) / 127.).clamp(-1., 1.);
    const FACE: [(u8, u32); 4] = [(0x10, bit::X), (0x20, bit::A), (0x40, bit::B), (0x80, bit::Y)];
    const LADO: [(u8, u32); 6] = [(0x01, bit::LB), (0x02, bit::RB), (0x10, bit::VIEW), (0x20, bit::MENU), (0x40, bit::L3), (0x80, bit::R3)];
    let ligados = |byte: u8, pares: &[(u8, u32)]| pares.iter().filter(|(m, _)| byte & m != 0).fold(0, |b, (_, g)| b | g);
    let estado = Bruto {
        botoes: do_chapeu((b[0] & 0x0f) as i32) | ligados(b[0], &FACE) | ligados(b[1], &LADO),
        lx: eixo(e[0]), ly: eixo(e[1]), rx: eixo(e[2]), ry: eixo(e[3]),
        lt: g[0] as f32 / 255., rt: g[1] as f32 / 255.,
        ligado: true,
    };
    Some((estado, b[2] & 1 != 0))
}

/// Uma ida ao aparelho: quantos bytes vieram, nada por enquanto, ou ele saiu.
enum Leitura {
    Dados(usize),
    Nada,
    Fim,
}

/// Um controle HID aberto, com o que é preciso para interpretar os relatórios.
struct HidGamepad {
    product: u16,
    family: crate::controller_glyphs::Family,
    handle: HANDLE,
    preparsed: PHIDP_PREPARSED_DATA,
    report_len: usize,
    /// Faixa lógica dos eixos X e Y, para normalizar de -1 a 1.
    x_range: (i32, i32),
    y_range: (i32, i32),
    /// O analógico direito (Z e Rz), quando o controle tem os dois.
    direito: Option<[(i32, i32); 2]>,
    has_hat: bool,
    hat_range: (i32, i32),
}

impl HidGamepad {
    /// Procura o primeiro dispositivo HID que se declara joystick ou gamepad.
    unsafe fn find() -> Option<Self> {
        Self::find_que(|_| true)
    }

    unsafe fn find_que(serve: impl Fn(&Self) -> bool) -> Option<Self> {
        let guid: GUID = HidD_GetHidGuid();

        let set = SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut index = 0u32;
        let mut found = None;

        loop {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut interface).is_err() {
                break;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                set,
                &interface,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required == 0 {
                continue;
            }

            let mut buffer = vec![0u8; required as usize];
            let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            // O campo de tamanho descreve o cabeçalho, não o buffer inteiro:
            // 8 bytes em 64 bits, 6 em 32. É a exigência da API, e errar aqui
            // faz a chamada falhar com "parâmetro inválido".
            (*detail).cbSize = if cfg!(target_pointer_width = "64") { 8 } else { 6 };

            if SetupDiGetDeviceInterfaceDetailW(
                set,
                &interface,
                Some(detail),
                required,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path = PCWSTR::from_raw((*detail).DevicePath.as_ptr());
            if let Some(device) = Self::open(path).filter(|d| serve(d)) {
                found = Some(device);
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(set);
        found
    }

    unsafe fn open(path: PCWSTR) -> Option<Self> {
        /* ARMADILHA: um controle de Xbox aparece DUAS vezes. Uma como
         * `XboxComposite`, que só o XInput enxerga, e outra como "XINPUT
         * compatible HID device" — que se declara gamepad, abre sem erro e
         * nunca entrega um relatório sequer. Quem abrir esse segundo fica
         * esperando para sempre, e o sintoma é um controle que o sistema
         * mostra conectado e o programa jura que está mudo.
         *
         * O sinal que separa os dois é o `IG_` no caminho do dispositivo. É a
         * mesma marca que a documentação da Microsoft usa para distinguir
         * dispositivo de XInput de dispositivo de DirectInput. */
        if let Ok(text) = path.to_string() {
            if text.to_ascii_lowercase().contains("ig_") {
                return None;
            }
        }

        // Compartilhar leitura e escrita é obrigatório: o Windows já mantém o
        // dispositivo aberto, e pedir acesso exclusivo falharia sempre.
        let handle = CreateFileW(
            path,
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
        .ok()?;

        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
            let _ = CloseHandle(handle);
            return None;
        }

        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(preparsed, &mut caps).is_err() {
            HidD_FreePreparsedData(preparsed);
            let _ = CloseHandle(handle);
            return None;
        }

        // Página 0x01 é "controles genéricos de mesa"; uso 4 é joystick e 5 é
        // gamepad. Teclado e mouse também são HID, e sem este filtro a busca
        // acharia o mouse primeiro.
        let is_gamepad = caps.UsagePage == 0x01 && (caps.Usage == 0x04 || caps.Usage == 0x05);
        if !is_gamepad || caps.InputReportByteLength == 0 {
            HidD_FreePreparsedData(preparsed);
            let _ = CloseHandle(handle);
            return None;
        }

        // Faixa lógica de cada eixo: sem ela não dá para normalizar, porque
        // cada controle usa uma escala diferente (8 bits, 12 bits, 16 bits).
        let mut count = caps.NumberInputValueCaps;
        let mut value_caps = vec![HIDP_VALUE_CAPS::default(); count as usize];
        let _ = HidP_GetValueCaps(HidP_Input, value_caps.as_mut_ptr(), &mut count, preparsed);

        let mut x_range = (0, 255);
        let mut y_range = (0, 255);
        let (mut z, mut rz) = (None, None);
        let mut hat_range = (0, 7);
        let mut has_hat = false;

        for cap in value_caps.iter().take(count as usize) {
            if cap.UsagePage != 0x01 || cap.IsRange.as_bool() {
                continue;
            }
            let usage = cap.Anonymous.NotRange.Usage;
            let range = (cap.LogicalMin, cap.LogicalMax);
            match usage {
                0x30 => x_range = range,
                0x31 => y_range = range,
                0x32 => z = Some(range),
                0x35 => rz = Some(range),
                0x39 => {
                    has_hat = true;
                    hat_range = range;
                }
                _ => {}
            }
        }

        let mut attributes = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let _ = HidD_GetAttributes(handle, &mut attributes);
        Some(Self {
            product: attributes.ProductID,
            family: crate::controller_glyphs::Family::from_usb(attributes.VendorID),
            handle,
            preparsed,
            report_len: caps.InputReportByteLength as usize,
            x_range,
            y_range,
            direito: z.zip(rz).map(|(z, rz)| [z, rz]),
            has_hat,
            hat_range,
        })
    }

    /// Espera um relatório, no máximo cem milissegundos (o caso comum acorda muito antes: o
    /// limite é só para quem chama poder conferir o pedido de encerrar).
    unsafe fn ler(&self, event: HANDLE, report: &mut [u8]) -> Leitura {
        let mut overlapped = OVERLAPPED { hEvent: event, ..Default::default() };
        let _ = ResetEvent(event);
        if ReadFile(self.handle, Some(&mut *report), None, Some(&mut overlapped)).is_err()
            && windows::Win32::Foundation::GetLastError() != windows::Win32::Foundation::ERROR_IO_PENDING
        {
            return Leitura::Fim; // desconectou
        }
        let mut transferred = 0u32;
        if WaitForSingleObject(event, 100) != WAIT_OBJECT_0 {
            let _ = CancelIo(self.handle);
            /* O PEDIDO CANCELADO AINDA NÃO ACABOU: o Windows escreve o fim dele no
             * OVERLAPPED e no buffer depois. Pedir outro sem esperar fazia o fim do
             * velho cair no novo (o "cancelado" parecia o controle desligando) e,
             * saindo daqui, escrever em memória já devolvida. Se o relatório chegou
             * nesse meio-tempo, ele vale. */
            if GetOverlappedResult(self.handle, &overlapped, &mut transferred, true).is_err() {
                return Leitura::Nada;
            }
        } else if GetOverlappedResult(self.handle, &overlapped, &mut transferred, false).is_err() {
            return Leitura::Fim;
        }
        if transferred == 0 { Leitura::Nada } else { Leitura::Dados(transferred as usize) }
    }

    /// O controle inteiro pelo que o HID descreve (o genérico, e o da Sony que
    /// `sony_estado` não conhece).
    ///
    /// A NUMERAÇÃO É A DO RELATÓRIO, e num controle genérico ela segue a
    /// ordem física dos botões: os quatro da direita primeiro, depois os
    /// ombros, depois os gatilhos digitais, depois select e start.
    ///
    /// ISTO É CONVENÇÃO E NÃO GARANTIA. Controle HID não publica o que cada
    /// botão significa, só que existe — um fabricante pode numerar como
    /// quiser. O caminho do XInput acima é o exato, e é por onde todo
    /// controle de Xbox entra; este aqui é o de reserva, para o que o
    /// Windows não expõe como XInput. Errar um botão aqui custa um atalho
    /// trocado, não um defeito.
    unsafe fn estado_descrito(&self, report: &mut [u8]) -> Bruto {
        let mask = self.buttons(report);
        let chapeu = if self.has_hat { self.value(report, 0x39).map_or(0, |v| do_chapeu(v - self.hat_range.0)) } else { 0 };
        let [rx, ry] = match self.direito {
            Some([z, rz]) => [normalize(self.value(report, 0x32), z), normalize(self.value(report, 0x35), rz)],
            None => [0., 0.],
        };
        // Os gatilhos digitais não têm pressão: fica a do meio (a velocidade da rolagem).
        let gatilho = |b: u32| if mask & (1 << b) != 0 { 0.6 } else { 0. };
        Bruto {
            botoes: chapeu | de_hid(self.family, mask),
            lx: normalize(self.value(report, 0x30), self.x_range),
            ly: normalize(self.value(report, 0x31), self.y_range),
            rx, ry, lt: gatilho(6), rt: gatilho(7),
            ligado: true,
        }
    }

    /// Laço de leitura: bloqueia até o relatório chegar e marca a hora nele.
    ///
    /// Este é o caminho de menor latência que o Windows oferece para um
    /// dispositivo HID. A thread fica dormindo no evento e é acordada pela
    /// própria interrupção do USB; não há intervalo de consulta nosso somando
    /// atraso, e não há fila de mensagens de janela no meio.
    unsafe fn run(
        &self,
        queue: &EventQueue,
        stats: &Stats,
        stop: &AtomicBool,
        navigator: &mut Navigator,
    ) {
        let event = match CreateEventW(None, true, false, None) {
            Ok(event) => event,
            Err(_) => return,
        };

        let mut report = vec![0u8; self.report_len];
        let mut previous_at = 0u64;
        let mut guide = GuideEdge::default();
        /* O DIREITO SÓ VALE SE COMEÇA NO CENTRO: em alguns controles Z e Rz são os gatilhos,
         * que parados ficam numa ponta, e a tela rolaria sozinha sem parar. */
        let mut direito_vale = None;

        while !stop.load(Ordering::Acquire) {
            let transferred = match self.ler(event, &mut report) {
                Leitura::Dados(n) => n,
                Leitura::Nada => continue,
                Leitura::Fim => break,
            };

            let at = qpc();
            stats.record(if previous_at == 0 {
                0
            } else {
                at.saturating_sub(previous_at)
            });
            previous_at = at;

            let slice = &mut report[..transferred];
            let estado = match sony_estado(self.product, self.report_len, slice) {
                Some((estado, baixo)) => {
                    guide.update(baixo, at, queue);
                    estado
                }
                None => {
                    let mut e = self.estado_descrito(slice);
                    if !*direito_vale.get_or_insert(e.rx.abs() < 0.5 && e.ry.abs() < 0.5) { (e.rx, e.ry) = (0., 0.); }
                    e
                }
            };
            /* O MOUSE DO CONTROLE LÊ DAQUI. Este caminho só mandava os eventos da navegação: o
             * controle do PS5 andava nos menus e, na área de trabalho e nos aplicativos, não
             * mexia nada (nem o cursor, nem o clique, nem o teclado). */
            publicar(estado);

            match direcional(estado.botoes) {
                Some(direction) => navigator.step(direction, at, queue),
                None => navigator.axis(estado.lx, estado.ly, at, queue),
            }
            navigator.publish_axis(estado.lx, estado.ly, at, queue);
            navigator.button_edges(com_gatilhos(estado.botoes, estado.lt, estado.rt), at, queue, &MAPA);
            navigator.gatilhos(estado.lt, estado.rt, at, queue);
        }

        // Saiu com algo apertado: o mouse não pode ficar arrastando sozinho.
        publicar(Bruto::default());
        let _ = CloseHandle(event);
    }

    unsafe fn value(&self, report: &mut [u8], usage: u16) -> Option<i32> {
        let mut raw = 0u32;
        let status =
            HidP_GetUsageValue(HidP_Input, 0x01, 0, usage, &mut raw, self.preparsed, report);
        status.is_ok().then_some(raw as i32)
    }

    unsafe fn buttons(&self, report: &mut [u8]) -> u32 {
        let mut usages = [0u16; 32];
        let mut length = usages.len() as u32;
        if HidP_GetUsages(
            HidP_Input,
            0x09,
            0,
            usages.as_mut_ptr(),
            &mut length,
            self.preparsed,
            report,
        )
        .is_err()
        {
            return 0;
        }

        let mut mask = 0u32;
        for usage in usages.iter().take(length as usize) {
            // Botões são numerados a partir de 1; o bit 0 é o primeiro.
            if *usage >= 1 && *usage <= 32 {
                mask |= 1 << (usage - 1);
            }
        }
        mask
    }
}

impl Drop for HidGamepad {
    fn drop(&mut self) {
        unsafe {
            HidD_FreePreparsedData(self.preparsed);
            let _ = CloseHandle(self.handle);
        }
    }
}

/// De faixa lógica do dispositivo para -1 a 1, com o centro em zero.
fn normalize(value: Option<i32>, range: (i32, i32)) -> f32 {
    let Some(value) = value else { return 0.0 };
    let (low, high) = range;
    if high <= low {
        return 0.0;
    }
    let span = (high - low) as f32;
    ((value - low) as f32 / span) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: Kind) -> InputEvent {
        InputEvent::new(kind, 0)
    }

    #[test]
    fn gatilho_mais_fundo_rola_mais_rapido() {
        let leve = intervalo_do_gatilho_ms(0.2, 300);
        let fundo = intervalo_do_gatilho_ms(1.0, 300);
        assert!(leve > fundo && fundo <= 35 && leve >= 120, "leve {leve} ms, fundo {fundo} ms");
        assert!(intervalo_do_gatilho_ms(1.0, 3000) < fundo, "segurar mais de um segundo acelera");
        assert!(intervalo_do_gatilho_ms(1.0, 9999) >= 16, "nunca mais de uma página por quadro de 60 Hz");
    }

    #[test]
    fn entrega_na_ordem_em_que_entrou() {
        let queue = EventQueue::new();

        queue.push(event(Kind::Move(Direction::Down)));
        queue.push(event(Kind::Accept));

        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Move(Direction::Down)));
        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Accept));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn descarta_quando_cheia_em_vez_de_esperar() {
        let queue = EventQueue::new();

        for _ in 0..CAPACITY {
            assert!(queue.push(event(Kind::Back)));
        }

        assert!(!queue.push(event(Kind::Back)), "aceitou além da capacidade");
        assert_eq!(queue.dropped(), 1);
    }

    #[test]
    fn da_a_volta_sem_perder_nada() {
        let queue = EventQueue::new();

        // Três voltas completas: se os índices e a máscara estivessem errados,
        // o dado sairia trocado ou a fila travaria aqui.
        for round in 0..3u64 {
            for _ in 0..CAPACITY {
                queue.push(InputEvent::new(Kind::Accept, round));
            }
            for _ in 0..CAPACITY {
                assert_eq!(queue.pop().map(|e| e.at), Some(round));
            }
        }

        assert!(queue.is_empty());
        assert_eq!(queue.dropped(), 0);
    }

    #[test]
    fn produtor_e_consumidor_em_threads_separadas() {
        let queue = EventQueue::new();
        let producer = queue.clone();

        let total = 100_000usize;
        let sender = std::thread::spawn(move || {
            let mut sent = 0usize;
            while sent < total {
                if producer.push(InputEvent::new(Kind::Accept, sent as u64)) {
                    sent += 1;
                }
            }
        });

        let mut received = 0usize;
        while received < total {
            if queue.pop().is_some() {
                received += 1;
            }
        }

        sender.join().unwrap();
        assert_eq!(received, total);
    }

    #[test]
    fn analogico_anda_uma_casa_por_empurrao() {
        let queue = EventQueue::new();
        let mut navigator = Navigator::default();
        let frequency = qpc_frequency();

        // Empurrado e segurado: o primeiro instante move, o seguinte não,
        // porque a primeira repetição ainda não venceu.
        navigator.axis(0.0, 1.0, frequency, &queue);
        navigator.axis(0.0, 1.0, frequency + frequency / 100, &queue);

        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Move(Direction::Down)));
        assert_eq!(queue.pop(), None, "segurar repetiu cedo demais");
    }

    #[test]
    fn analogico_solto_rearma_o_movimento() {
        let queue = EventQueue::new();
        let mut navigator = Navigator::default();
        let frequency = qpc_frequency();

        navigator.axis(0.0, 1.0, frequency, &queue);
        navigator.axis(0.0, 0.0, frequency * 2, &queue); // soltou
        navigator.axis(0.0, 1.0, frequency * 3, &queue);

        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Move(Direction::Down)));
        assert_eq!(
            queue.pop().map(|e| e.kind),
            Some(Kind::Move(Direction::Down)),
            "soltar e empurrar de novo tem que mover outra vez"
        );
    }

    #[test]
    fn zona_morta_ignora_tremor() {
        let queue = EventQueue::new();
        let mut navigator = Navigator::default();

        navigator.axis(0.05, 0.05, qpc_frequency(), &queue);
        assert_eq!(queue.pop(), None, "tremor do analogico virou movimento");
    }

    #[test]
    fn botao_dispara_na_borda_de_subida() {
        let queue = EventQueue::new();
        let mut navigator = Navigator::default();
        let map = [(1u32, Kind::Accept)];

        navigator.button_edges(1, 10, &queue, &map);
        navigator.button_edges(1, 20, &queue, &map); // ainda apertado
        navigator.button_edges(0, 30, &queue, &map); // soltou
        navigator.button_edges(1, 40, &queue, &map); // apertou de novo

        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Accept));
        assert_eq!(queue.pop().map(|e| e.kind), Some(Kind::Accept));
        assert_eq!(queue.pop(), None, "segurar o botao repetiu");
    }

    #[test]
    fn normaliza_a_faixa_logica_do_dispositivo() {
        assert!((normalize(Some(0), (0, 255)) + 1.0).abs() < 0.01);
        assert!(normalize(Some(128), (0, 255)).abs() < 0.01);
        assert!((normalize(Some(255), (0, 255)) - 1.0).abs() < 0.01);
        // Faixa de 12 bits, como a de vários controles modernos.
        assert!(normalize(Some(2048), (0, 4095)).abs() < 0.01);
        assert_eq!(normalize(None, (0, 255)), 0.0);
    }

    #[test]
    fn botoes_sony_concordam_com_os_icones_da_interface() {
        let queue=EventQueue::new();
        let mut navigator=Navigator::default();
        let sony=|mask|de_hid(crate::controller_glyphs::Family::PlayStation,mask);
        for (mask,expected) in [(2,Kind::Accept),(4,Kind::Back),(1,Kind::Alternate),(8,Kind::Search),
            (16,Kind::TabPrev),(32,Kind::TabNext),(512,Kind::Menu)] {
            navigator.button_edges(0,qpc(),&queue,&MAPA);
            navigator.button_edges(sony(mask),qpc(),&queue,&MAPA);
            assert_eq!(queue.pop().map(|e|e.kind),Some(expected));
            assert_eq!(queue.pop(),None);
        }
    }
}

// Ordinal 100 is a compatibility path also used by the Hydra reference.
// Resolve only from System32; the public API remains the fallback.
type XInputExtended = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
unsafe fn xinput_extended() -> Option<XInputExtended> {
    use windows::Win32::System::LibraryLoader::{LoadLibraryExW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32};
    static API: std::sync::OnceLock<Option<XInputExtended>> = std::sync::OnceLock::new();
    *API.get_or_init(|| {
        for name in [windows::core::w!("xinput1_4.dll"), windows::core::w!("xinput1_3.dll")] {
            if let Ok(module) = LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) {
                if let Some(proc) = GetProcAddress(module, windows::core::PCSTR(100usize as *const u8)) {
                    return Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, XInputExtended>(proc));
                }
            }
        }
        None
    })
}
#[test]
fn um_aperto_do_guia_visto_por_duas_escutas_vale_um() {
    let janela = 400;
    let aceito = |at: u64, fonte: u8| at << 2 | u64::from(fonte);
    // Nenhum antes: entra.
    assert!(!guia_repetido(0, 1000, FONTE_VIGIA, janela));
    // O GameInput viu, e a vigia vê o mesmo aperto 3 ticks depois (ou antes): não entra.
    assert!(guia_repetido(aceito(1000, FONTE_GAMEINPUT), 1003, FONTE_VIGIA, janela));
    assert!(guia_repetido(aceito(1003, FONTE_VIGIA), 1000, FONTE_GAMEINPUT, janela));
    // A mesma escuta de novo é outro aperto, mesmo rápido; outra escuta fora da janela também.
    assert!(!guia_repetido(aceito(1000, FONTE_VIGIA), 1100, FONTE_VIGIA, janela));
    assert!(!guia_repetido(aceito(1000, FONTE_GAMEINPUT), 1500, FONTE_VIGIA, janela));
}

#[derive(Default)]
struct GuideEdge(bool, Segurado);
impl GuideEdge {
    fn update(&mut self, down: bool, at: u64, queue: &EventQueue) {
        // O toque sai do `Segurado`, ao soltar.
        self.0 = down;
        self.1.update(down, at, queue, FONTE_LEITOR);
    }
}
#[cfg(test)]
mod guide_tests {
    use super::*;
    #[test]
    fn controle_da_sony_no_cabo_e_no_bluetooth() {
        // (aparelho, tamanho declarado, relatório, onde: analógicos, botões, gatilhos)
        for (pid, tamanho, id, eixos, botoes, gatilhos) in [
            (0x0ce6u16, 64usize, 0x01u8, 1usize, 8usize, 5usize),
            (0x0df2, 64, 0x01, 1, 8, 5),
            (0x0ce6, 78, 0x01, 1, 5, 8), // Bluetooth antes de alguém ligar o completo
            (0x0ce6, 78, 0x31, 2, 9, 6),
            (0x05c4, 64, 0x01, 1, 5, 8),
            (0x09cc, 547, 0x11, 3, 7, 10),
        ] {
            let caso = format!("{pid:04x} {tamanho} {id:02x}");
            let mut r = vec![0u8; tamanho];
            r[0] = id;
            r[eixos..eixos + 4].copy_from_slice(&[128; 4]);
            r[botoes] = 8; // chapéu solto
            let ler = |r: &[u8]| sony_estado(pid, tamanho, r).unwrap();
            assert_eq!(ler(&r), (Bruto { ligado: true, ..Default::default() }, false), "{caso}: parado");
            r[eixos..eixos + 4].copy_from_slice(&[255, 128, 128, 0]);
            r[botoes] = 0x20 | 1; // X e a seta para cima e à direita
            r[botoes + 1] = 0x01 | 0x20; // L1 e Options
            r[botoes + 2] = 1; // PS
            r[gatilhos + 1] = 255;
            let (e, guia) = ler(&r);
            assert_eq!((e.lx, e.ly, e.rx, e.ry, e.lt, e.rt), (1., 0., 0., -1., 0., 1.), "{caso}");
            assert_eq!(e.botoes, bit::A | bit::CIMA | bit::DIREITA | bit::LB | bit::MENU, "{caso}");
            assert!(guia, "{caso}");
            r[botoes + 2] = 2; // só o touchpad
            assert!(!ler(&r).1, "{caso}");
            assert_eq!(sony_estado(pid, tamanho, &r[..botoes + 2]), None, "{caso}: cortado");
        }
        assert_eq!(sony_estado(0xffff, 64, &[1; 64]), None, "outro aparelho");
        assert_eq!(sony_estado(0x0ce6, 64, &[]), None);
    }
    /// Todos os botões que o mouse da área de trabalho usa saem dos números do HID.
    #[test]
    fn botoes_do_hid_nos_bits_do_mouse() {
        use crate::controller_glyphs::Family;
        let todos = |f| (0..12).map(|i| de_hid(f, 1 << i)).collect::<Vec<_>>();
        assert_eq!(todos(Family::PlayStation), [bit::X, bit::A, bit::B, bit::Y, bit::LB, bit::RB, 0, 0, bit::VIEW, bit::MENU, bit::L3, bit::R3]);
        assert_eq!(todos(Family::Xbox)[..4], [bit::A, bit::B, bit::X, bit::Y]);
        assert_eq!((-1..=8).map(|p| do_chapeu(p).count_ones()).collect::<Vec<_>>(), [0, 1, 2, 1, 2, 1, 2, 1, 2, 0]);
        assert_eq!(com_gatilhos(bit::A, 0.6, 0.), bit::A | 0x10000);
    }
    #[test]
    fn one_event_per_press_even_when_xinput_packet_does_not_change() {
        let q = EventQueue::new(); let mut edge = GuideEdge::default();
        for down in [false,true,true,true,false,true] { edge.update(down,1,&q); }
        // O toque vale ao soltar: o segundo aperto ainda não soltou.
        assert_eq!(q.pop().unwrap().kind,Kind::Guide); assert!(q.pop().is_none());
        edge.update(false,2,&q);
        assert_eq!(q.pop().unwrap().kind,Kind::Guide); assert!(q.pop().is_none());
    }
    #[test]
    fn segurar_vai_direto_para_a_troca_sem_o_menu_rapido() {
        let q = EventQueue::new(); let mut edge = GuideEdge::default();
        let ms = |m: f64| (m / 1000.0 * qpc_frequency() as f64) as u64;
        let base = ms(1_000_000.0);
        for t in [0.0, 100.0, 300.0, 599.0] { edge.update(true, base + ms(t), &q); }
        // Ainda apertado e antes dos 600 ms: nada (nem o menu rápido).
        assert!(q.pop().is_none());
        edge.update(true, base + ms(610.0), &q);
        assert_eq!(q.pop().unwrap().kind, Kind::GuideHold);
        // Soltar depois do segurado não abre o menu rápido.
        edge.update(false, base + ms(900.0), &q);
        assert!(q.pop().is_none());
    }
}
