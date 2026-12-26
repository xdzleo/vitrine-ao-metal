//! O jogo aberto, ao vivo, atrás do menu rápido: é o que faz o menu parecer posto por cima
//! dele, como nos consoles.
//!
//! A janela do Tungsten continua opaca e do tamanho da tela (transparente de verdade ela não
//! pode ser: ver `camada.rs`). Quem fica transparente é o DESENHO: o Windows entrega cada
//! quadro da janela do jogo numa textura (Windows.Graphics.Capture), a textura é dividida com
//! o D3D12 e vira o primeiro retângulo do quadro. O jogo segue rodando e aparecendo.
//!
//! DUAS TEXTURAS E UMA CERCA. A thread da captura escreve sempre na que o laço não está
//! lendo; o laço troca de textura só entre um quadro e outro, quando a placa já terminou o
//! anterior. A cerca segura a leitura até a cópia chegar.
//!
//! SEM QUADRO DA JANELA (a tela cheia exclusiva de alguns jogos não deixa), entra uma foto da
//! tela tirada antes de o menu subir. Sem nenhuma das duas, o menu abre como antes.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat};
use windows::Graphics::SizeInt32;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::{Common::*, *};
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Direct3D12::*, Dwm::*, Gdi::*};
use windows::Win32::System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop, RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::console_model::Page;
use crate::layout::{QuadList, Screen, UiState};

/// Quanto o menu espera pelo primeiro quadro do jogo antes de subir sem ele. Costuma levar menos
/// de 100 ms; o resto é folga para a placa ocupada, em que o jogo atrás vale mais que a pressa.
pub const ESPERA: Duration = Duration::from_millis(700);
/// Quanto a janela tem, depois de a captura começar, para entregar um quadro antes de a foto da
/// tela tomar o lugar.
const DA_JANELA: Duration = Duration::from_millis(110);

/// O que o desenho precisa saber: onde o jogo está na tela do console, em pixels, e por quanto
/// multiplicar a cor de uma captura em HDR (0: a captura já vem na cor da tela).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub onde: [f32; 4],
    pub hdr: f32,
}

/// As telas que o console abre POR CIMA do jogo. As outras são telas inteiras.
pub fn no_menu(ui: &UiState) -> bool {
    match ui.screen {
        Screen::Console => matches!(ui.console.page, Page::Quick | Page::Power | Page::Confirm(_) | Page::Achievements | Page::Performance | Page::Fans | Page::Dlss5 | Page::Guardados),
        // Os amigos e as conversas do guia: painéis dele no Xbox, páginas dele no 360.
        Screen::Social | Screen::Perfil => crate::xboxish::na_pilha(ui) || crate::x360_paginas::aberta(ui),
        _ => false,
    }
}

/// Saiu do menu para uma tela do próprio Tungsten: o menu aberto dali é por cima dela.
pub fn largou(ui: &UiState) -> bool {
    match ui.screen {
        Screen::Console => matches!(ui.console.page, Page::Home),
        Screen::Library | Screen::Detail | Screen::Downloads | Screen::Mods => true,
        _ => false,
    }
}

/// O jogo, na tela inteira. `false`: não há jogo para mostrar, e a tela desenha o fundo dela.
pub fn desenhar(list: &mut QuadList, ui: &UiState, w: f32, h: f32) -> bool {
    let Some(q) = ui.jogo_atras else { return false };
    list.cores_exatas(|list| {
        // Em volta de um jogo que não cobre a tela.
        if q.onde[0] > 0.5 || q.onde[1] > 0.5 || q.onde[0] + q.onde[2] < w - 0.5 || q.onde[1] + q.onde[3] < h - 0.5 {
            list.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.0, 1.0], 0.0);
        }
        list.jogo(q.onde, q.hdr);
    });
    true
}

/// Quanto o jogo espera, ainda na exclusiva, pela foto que vai para trás dele.
const DA_CORTINA: Duration = Duration::from_millis(350);

/// O JOGO POR BAIXO DO JOGO. Ao sair da tela cheia exclusiva, a janela dele fica uns 100 ms sem
/// imagem, e o que aparecia era a janela de trás: a tela velha do Tungsten, piscando. O que se
/// apresenta com um jogo exclusivo na tela não chega a ela, por isso quem segura a imagem é uma
/// janela comum do Windows, com a foto da tela, que só existe durante essa troca.
pub struct Cortina {
    janela: HWND,
    jogo: HWND,
    pronta: Arc<AtomicBool>,
    ate: Option<Instant>,
}
impl Cortina {
    /// A hora de olhar de novo, se a foto não avisar antes.
    pub fn prazo(&self) -> Option<Instant> { self.ate }
    pub fn esperando(&self) -> bool { self.ate.is_some() }
    /// `true`, uma vez só: a foto está atrás do jogo (ou não veio a tempo), e ele pode sair.
    pub unsafe fn no_lugar(&mut self) -> bool {
        let Some(ate) = self.ate else { return false };
        let pronta = self.pronta.load(Ordering::Acquire);
        if !pronta && Instant::now() < ate { return false; }
        self.ate = None;
        if pronta { let _ = SetWindowPos(self.janela, crate::launcher_overlay::logo_atras(self.jogo), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        true
    }
}
impl Drop for Cortina {
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.janela); } }
}

struct Alca(HANDLE);
unsafe impl Send for Alca {}
unsafe impl Sync for Alca {}
impl Drop for Alca {
    fn drop(&mut self) {
        if !self.0.is_invalid() { unsafe { let _ = CloseHandle(self.0); } }
    }
}

/// As duas texturas de agora, como o outro lado as abre.
struct Lote {
    texturas: [Alca; 2],
    cerca: Alca,
    formato: DXGI_FORMAT,
}

#[derive(Default)]
struct Estado {
    /// Sobe a cada `abrir`: o que chegar de uma captura anterior não vale mais.
    vez: u64,
    lote: Option<(u64, Arc<Lote>)>,
    /// A textura pronta e o valor da cerca de quando ela fica completa.
    pronta: Option<(usize, u64)>,
    lendo: Option<usize>,
    hdr: f32,
    /// A imagem é a da tela inteira, e não a da janela.
    foto: bool,
    falhou: bool,
}

enum Pedido {
    /// O jogo que está aberto: o que der para aprontar antes do botão, sem capturar nada.
    Preparar(isize),
    Abrir { vez: u64, janela: isize },
    Quadro(u64),
    Cortina { janela: isize, cortina: isize, pronta: Arc<AtomicBool> },
    Fechar,
    /// `volta` mantém o canal vivo: a thread só acaba quando mandam.
    Sair,
}

/// O lado do laço principal.
pub struct Fundo {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    srv: D3D12_CPU_DESCRIPTOR_HANDLE,
    linha: Option<mpsc::Sender<Pedido>>,
    estado: Arc<Mutex<Estado>>,
    aberto: Option<(u64, [ID3D12Resource; 2], ID3D12Fence, DXGI_FORMAT)>,
    /// De que lote e com que valor da cerca é o quadro que está na vaga.
    na_tela: Option<(u64, u64)>,
    janela: Option<isize>,
    preparada: Option<isize>,
    onde: Option<[f32; 4]>,
}

impl Fundo {
    pub unsafe fn new(device: &ID3D12Device, queue: &ID3D12CommandQueue, srv: D3D12_CPU_DESCRIPTOR_HANDLE) -> Self {
        let f = Self { device: device.clone(), queue: queue.clone(), srv, linha: None, estado: Default::default(), aberto: None, na_tela: None, janela: None, preparada: None, onde: None };
        f.vaga_vazia();
        f
    }

    /// O descritor tem que valer mesmo sem textura.
    unsafe fn vaga_vazia(&self) {
        self.device.CreateShaderResourceView(None, Some(&vista(DXGI_FORMAT_B8G8R8A8_UNORM)), self.srv);
    }

    /// Com um jogo aberto, a thread, o dispositivo dela e o item da janela ficam prontos: criar
    /// os três custa uns 150 ms, que apareceriam no primeiro toque do botão.
    pub fn preparar(&mut self, janela: HWND) {
        self.nascer();
        if self.preparada == Some(janela.0 as isize) { return; }
        self.preparada = Some(janela.0 as isize);
        if let Some(l) = &self.linha { let _ = l.send(Pedido::Preparar(janela.0 as isize)); }
    }

    fn nascer(&mut self) {
        if self.linha.is_some() { return; }
        let (tx, rx) = mpsc::channel();
        let (estado, volta, luid) = (self.estado.clone(), tx.clone(), unsafe { self.device.GetAdapterLuid() });
        let nasceu = std::thread::Builder::new().name("tungsten-jogo-atras".into()).spawn(move || unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            if let Err(e) = capturar(luid, rx, volta, &estado) {
                eprintln!("jogo atras do menu: {e}");
                trava(&estado).falhou = true;
                crate::wake::notify();
            }
        });
        if nasceu.is_ok() { self.linha = Some(tx); }
    }

    /// O jogo fechou: a thread e o dispositivo vão embora.
    pub unsafe fn encerrar(&mut self) {
        if self.linha.is_none() { return; }
        self.fechar();
        if let Some(l) = self.linha.take() { let _ = l.send(Pedido::Sair); }
        self.preparada = None;
    }

    pub fn aberto(&self) -> bool { self.janela.is_some() }

    /// Antes de o jogo sair da tela cheia exclusiva: ver `Cortina`.
    pub unsafe fn cortina(&mut self, janela: HWND) -> Option<Cortina> {
        self.nascer();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(janela, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return None; }
        let c = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, windows::core::w!("Static"), None, WS_POPUP,
            m.rcMonitor.left, m.rcMonitor.top, 1, 1, None, None, None, None).ok()?;
        let c = Cortina { janela: c, jogo: janela, pronta: Default::default(), ate: Some(Instant::now() + DA_CORTINA) };
        self.linha.as_ref()?.send(Pedido::Cortina { janela: janela.0 as isize, cortina: c.janela.0 as isize, pronta: c.pronta.clone() }).ok()?;
        Some(c)
    }

    pub unsafe fn abrir(&mut self, janela: HWND) {
        if self.janela == Some(janela.0 as isize) { return; }
        self.fechar();
        self.nascer();
        let vez = {
            let mut e = trava(&self.estado);
            *e = Estado { vez: e.vez + 1, ..Default::default() };
            e.vez
        };
        self.janela = Some(janela.0 as isize);
        if !self.linha.as_ref().is_some_and(|l| l.send(Pedido::Abrir { vez, janela: janela.0 as isize }).is_ok()) {
            // A thread caiu: a próxima abertura tenta com outra.
            (self.linha, self.preparada) = (None, None);
            trava(&self.estado).falhou = true;
        }
    }

    /// Só entre um quadro e outro: a placa não pode estar lendo a textura.
    pub unsafe fn fechar(&mut self) {
        if self.janela.take().is_none() { return; }
        if let Some(l) = &self.linha { let _ = l.send(Pedido::Fechar); }
        let mut e = trava(&self.estado);
        *e = Estado { vez: e.vez + 1, ..Default::default() };
        drop(e);
        (self.aberto, self.na_tela, self.onde) = (None, None, None);
        self.vaga_vazia();
    }

    /// Há um quadro do jogo que ainda não foi para a tela.
    pub fn novo(&self) -> bool {
        if self.janela.is_none() { return false; }
        let e = trava(&self.estado);
        let serie = e.lote.as_ref().map_or(0, |l| l.0);
        e.pronta.is_some_and(|(_, valor)| self.na_tela != Some((serie, valor)))
    }

    /// O menu pode subir: o próximo quadro já traz o jogo atrás dele, ou não vai trazer.
    pub fn resolvido(&self) -> bool {
        let e = trava(&self.estado);
        self.na_tela.is_some() || e.pronta.is_some() || e.falhou
    }

    /// Põe o quadro mais novo na vaga e diz onde ele vai. `tela`: a do Tungsten.
    pub unsafe fn trazer(&mut self, tela: HWND) -> Option<Quadro> {
        let janela = HWND(self.janela? as *mut _);
        let mut e = trava(&self.estado);
        if let Some((k, valor)) = e.pronta {
            let (serie, lote) = e.lote.clone()?;
            if self.aberto.as_ref().is_none_or(|a| a.0 != serie) {
                match self.receber(&lote) {
                    Ok((t, c)) => self.aberto = Some((serie, t, c, lote.formato)),
                    Err(erro) => {
                        eprintln!("jogo atras do menu: {erro}");
                        // Cada quadro novo tenta de novo; o mesmo, não.
                        (e.falhou, e.pronta) = (true, None);
                        return None;
                    }
                }
            }
            let (_, texturas, cerca, formato) = self.aberto.as_ref()?;
            if self.na_tela != Some((serie, valor)) {
                self.queue.Wait(cerca, valor).ok()?;
                self.device.CreateShaderResourceView(&texturas[k], Some(&vista(*formato)), self.srv);
                (e.lendo, self.na_tela) = (Some(k), Some((serie, valor)));
            }
        }
        self.na_tela?;
        let (hdr, foto) = (e.hdr, e.foto);
        drop(e);
        let mut minha = RECT::default();
        GetWindowRect(tela, &mut minha).ok()?;
        if foto {
            self.onde = Some([0.0, 0.0, (minha.right - minha.left) as f32, (minha.bottom - minha.top) as f32]);
        } else if !IsIconic(janela).as_bool() {
            // A borda à vista, que é o que a captura traz. O jogo que se minimizou ao perder a
            // frente fica onde estava, com o último quadro.
            let mut r = RECT::default();
            if DwmGetWindowAttribute(janela, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32).is_ok() && r.right > r.left && r.bottom > r.top {
                self.onde = Some([(r.left - minha.left) as f32, (r.top - minha.top) as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32]);
            }
        }
        Some(Quadro { onde: self.onde?, hdr })
    }

    unsafe fn receber(&self, lote: &Lote) -> Result<([ID3D12Resource; 2], ID3D12Fence)> {
        let abrir = |a: &Alca| -> Result<ID3D12Resource> {
            let mut t: Option<ID3D12Resource> = None;
            self.device.OpenSharedHandle(a.0, &mut t)?;
            t.ok_or_else(|| E_FAIL.into())
        };
        let mut cerca: Option<ID3D12Fence> = None;
        self.device.OpenSharedHandle(lote.cerca.0, &mut cerca)?;
        Ok(([abrir(&lote.texturas[0])?, abrir(&lote.texturas[1])?], cerca.ok_or(E_FAIL)?))
    }
}

fn trava(e: &Mutex<Estado>) -> std::sync::MutexGuard<'_, Estado> { e.lock().unwrap_or_else(|e| e.into_inner()) }

fn vista(formato: DXGI_FORMAT) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: formato,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
    }
}

/* ------------------------------------------------------------------ */
/* A thread da captura                                                */
/* ------------------------------------------------------------------ */

struct Placa {
    dev: ID3D11Device5,
    ctx: ID3D11DeviceContext4,
    /// O mesmo dispositivo, como o Windows.Graphics.Capture o quer.
    winrt: IDirect3DDevice,
}

/// As texturas de um tamanho e formato, deste lado.
struct Par {
    texturas: [ID3D11Texture2D; 2],
    cerca: ID3D11Fence,
    valor: u64,
    w: u32,
    h: u32,
    formato: DXGI_FORMAT,
}

struct Sessao {
    vez: u64,
    janela: HWND,
    sessao: Option<GraphicsCaptureSession>,
    pool: Option<Direct3D11CaptureFramePool>,
    tamanho: SizeInt32,
    pixel: DirectXPixelFormat,
    par: Option<Par>,
    chegou: bool,
    /// Até quando esperar a janela antes da foto da tela.
    prazo: Option<Instant>,
    /// Ver `branco_da_tela`; 0 fora do HDR.
    hdr: f32,
}

impl Drop for Sessao {
    fn drop(&mut self) {
        if let Some(s) = self.sessao.take() { let _ = s.Close(); }
        if let Some(p) = self.pool.take() { let _ = p.Close(); }
    }
}

unsafe fn capturar(luid: LUID, rx: mpsc::Receiver<Pedido>, volta: mpsc::Sender<Pedido>, estado: &Mutex<Estado>) -> Result<()> {
    let placa = Placa::nova(luid)?;
    let _ = placa.aquecer();
    let mut s: Option<Sessao> = None;
    let mut item: Option<(isize, GraphicsCaptureItem)> = None;
    loop {
        let pedido = match s.as_ref().and_then(|s| s.prazo) {
            Some(ate) => match rx.recv_timeout(ate.saturating_duration_since(Instant::now())) {
                Ok(p) => Some(p),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return Ok(()),
            },
            None => match rx.recv() { Ok(p) => Some(p), Err(_) => return Ok(()) },
        };
        match pedido {
            Some(Pedido::Preparar(janela)) => {
                if s.is_none() { item = item_da_janela(HWND(janela as *mut _)).ok().map(|i| (janela, i)); }
            }
            Some(Pedido::Fechar) => {
                s = None;
                // A memória de vídeo volta já, e não na próxima abertura.
                placa.ctx.ClearState();
                placa.ctx.Flush();
            }
            Some(Pedido::Sair) => return Ok(()),
            Some(Pedido::Abrir { vez, janela }) => {
                drop(s.take());
                if item.as_ref().is_none_or(|i| i.0 != janela) { item = None; }
                let (nova, usado) = placa.abrir(vez, HWND(janela as *mut _), item.take().map(|i| i.1), &volta);
                (s, item) = (Some(nova), usado.map(|i| (janela, i)));
            }
            Some(Pedido::Cortina { janela, cortina, pronta }) => {
                if let Err(e) = placa.pintar_cortina(HWND(janela as *mut _), HWND(cortina as *mut _)) { eprintln!("jogo atras do menu: cortina: {e}"); }
                pronta.store(true, Ordering::Release);
                crate::wake::notify();
            }
            Some(Pedido::Quadro(vez)) => {
                let Some(s) = s.as_mut().filter(|s| s.vez == vez) else { continue };
                if let Err(e) = placa.quadro(s, estado) { eprintln!("jogo atras do menu: quadro: {e}"); }
            }
            None => {
                let Some(s) = s.as_mut() else { continue };
                s.prazo = None;
                if s.chegou { continue; }
                match placa.foto_da_tela(s.janela).and_then(|t| placa.entregar(s, &t, 0.0, true, estado)) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("jogo atras do menu: sem imagem do jogo: {e}");
                        // Com a captura ligada, o quadro da janela ainda pode vir: quem desiste é a ESPERA.
                        if s.sessao.is_some() { continue; }
                        let mut e = trava(estado);
                        if e.vez == s.vez { e.falhou = true; }
                        drop(e);
                        crate::wake::notify();
                    }
                }
            }
        }
    }
}

unsafe fn item_da_janela(janela: HWND) -> Result<GraphicsCaptureItem> {
    windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(janela)
}

impl Placa {
    unsafe fn nova(luid: LUID) -> Result<Self> {
        let fabrica: IDXGIFactory4 = CreateDXGIFactory1()?;
        // A mesma placa do Tungsten: a textura dividida só vale nela.
        let adaptador: IDXGIAdapter = fabrica.EnumAdapterByLuid(luid)?;
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(&adaptador, D3D_DRIVER_TYPE_UNKNOWN, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
        let dev: ID3D11Device5 = dev.ok_or(E_FAIL)?.cast()?;
        let ctx: ID3D11DeviceContext4 = ctx.ok_or(E_FAIL)?.cast()?;
        // O Windows usa o dispositivo de outra thread dele.
        ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let winrt = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        Ok(Self { dev, ctx, winrt })
    }

    /// Uma sessão que nunca começa: a primeira da vida do processo carrega as bibliotecas da
    /// captura, e isso apareceria no primeiro toque do botão.
    unsafe fn aquecer(&self) -> Result<()> {
        let item: GraphicsCaptureItem = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?
            .CreateForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, SizeInt32 { Width: 16, Height: 16 })?;
        let sessao = pool.CreateCaptureSession(&item)?;
        let _ = sessao.SetIsBorderRequired(false);
        let _ = sessao.Close();
        pool.Close()
    }

    unsafe fn abrir(&self, vez: u64, janela: HWND, item: Option<GraphicsCaptureItem>, volta: &mpsc::Sender<Pedido>) -> (Sessao, Option<GraphicsCaptureItem>) {
        // Só numa tela em HDR a captura pede ponto flutuante: em 8 bits o brilho do jogo estouraria.
        let hdr = if tela_em_hdr(janela) { branco_da_tela(janela) } else { 0.0 };
        let pixel = if hdr > 0.0 { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized };
        let mut s = Sessao { vez, janela, sessao: None, pool: None, tamanho: SizeInt32::default(), pixel, par: None, chegou: false, prazo: None, hdr };
        // O item guardado pode ter morrido com a janela: aí vale um novo.
        let ligou = match item.map(|i| self.ligar(&mut s, i, volta)) {
            Some(Ok(i)) => Ok(i),
            _ => item_da_janela(janela).and_then(|i| self.ligar(&mut s, i, volta)),
        };
        s.prazo = Some(Instant::now() + if ligou.is_ok() { DA_JANELA } else { Duration::ZERO });
        match ligou {
            Ok(i) => (s, Some(i)),
            Err(e) => {
                eprintln!("jogo atras do menu: a janela nao pode ser capturada: {e}");
                s.sessao = None;
                (s, None)
            }
        }
    }

    unsafe fn ligar(&self, s: &mut Sessao, item: GraphicsCaptureItem, volta: &mpsc::Sender<Pedido>) -> Result<GraphicsCaptureItem> {
        s.tamanho = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.winrt, s.pixel, 2, s.tamanho)?;
        let (vez, volta) = (s.vez, Mutex::new(volta.clone()));
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = volta.lock().unwrap_or_else(|e| e.into_inner()).send(Pedido::Quadro(vez));
            Ok(())
        }))?;
        let sessao = pool.CreateCaptureSession(&item)?;
        // Nem o cursor nem a moldura amarela. Num Windows que não deixa tirar a moldura, ela fica.
        let _ = sessao.SetIsCursorCaptureEnabled(false);
        let _ = sessao.SetIsBorderRequired(false);
        s.pool = Some(pool);
        sessao.StartCapture()?;
        s.sessao = Some(sessao);
        Ok(item)
    }

    unsafe fn quadro(&self, s: &mut Sessao, estado: &Mutex<Estado>) -> Result<()> {
        let Some(pool) = s.pool.clone() else { return Ok(()) };
        // Só o mais novo interessa; os da fila são devolvidos.
        let mut ultimo = None;
        while let Ok(q) = pool.TryGetNextFrame() {
            if let Some(velho) = ultimo.replace(q) { let velho: Direct3D11CaptureFrame = velho; let _ = velho.Close(); }
        }
        let Some(q) = ultimo else { return Ok(()) };
        let tamanho = q.ContentSize()?;
        let t: ID3D11Texture2D = q.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let mudou = tamanho != s.tamanho && tamanho.Width > 0 && tamanho.Height > 0;
        // Do tamanho antigo, este quadro viria cortado: o do tamanho novo já vem.
        let r = if mudou { Ok(()) } else { self.entregar(s, &t, s.hdr, false, estado) };
        drop(t);
        let _ = q.Close();
        if mudou {
            s.tamanho = tamanho;
            pool.Recreate(&self.winrt, s.pixel, 2, tamanho)?;
        }
        r
    }

    /// Copia para a textura que o laço não está lendo e a anuncia.
    unsafe fn entregar(&self, s: &mut Sessao, t: &ID3D11Texture2D, hdr: f32, foto: bool, estado: &Mutex<Estado>) -> Result<()> {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        t.GetDesc(&mut d);
        if s.par.as_ref().is_none_or(|p| (p.w, p.h, p.formato) != (d.Width, d.Height, d.Format)) {
            let (par, lote) = self.par(d.Width, d.Height, d.Format)?;
            let mut e = trava(estado);
            if e.vez != s.vez { return Ok(()); }
            let serie = e.lote.as_ref().map_or(s.vez << 16, |l| l.0 + 1);
            // O laço continua com a textura de antes na tela até a primeira destas.
            (e.lote, e.pronta, e.lendo) = (Some((serie, Arc::new(lote))), None, None);
            s.par = Some(par);
        }
        let Some(par) = s.par.as_mut() else { return Ok(()) };
        let k = {
            let mut e = trava(estado);
            if e.vez != s.vez { return Ok(()); }
            let k = if e.lendo == Some(0) { 1 } else { 0 };
            // A que ia para a tela e ninguém pegou: é a que vai ser reescrita.
            if e.pronta.is_some_and(|p| p.0 == k) { e.pronta = None; }
            k
        };
        self.ctx.CopyResource(&par.texturas[k], t);
        par.valor += 1;
        self.ctx.Signal(&par.cerca, par.valor)?;
        self.ctx.Flush();
        let mut e = trava(estado);
        if e.vez != s.vez { return Ok(()); }
        (e.pronta, e.hdr, e.foto) = (Some((k, par.valor)), hdr, foto);
        drop(e);
        (s.chegou, s.prazo) = (true, None);
        crate::wake::notify();
        Ok(())
    }

    /// Só na sonda: o ponto no meio da textura, lido de volta.
    #[cfg(test)]
    unsafe fn pixel_do_meio(&self, t: &ID3D11Texture2D) -> u32 {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        t.GetDesc(&mut d);
        let (x, y) = (d.Width / 2, d.Height / 2);
        (d.Width, d.Height, d.Usage, d.BindFlags, d.MiscFlags, d.CPUAccessFlags) = (1, 1, D3D11_USAGE_STAGING, 0, 0, D3D11_CPU_ACCESS_READ.0 as u32);
        let mut c = None;
        if self.dev.CreateTexture2D(&d, None, Some(&mut c)).is_err() { return 0; }
        let Some(c) = c else { return 0 };
        self.ctx.CopySubresourceRegion(&c, 0, 0, 0, 0, t, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + 1, bottom: y + 1, back: 1 }));
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        if self.ctx.Map(&c, 0, D3D11_MAP_READ, 0, Some(&mut m)).is_err() { return 0; }
        let v = *(m.pData as *const u32);
        self.ctx.Unmap(&c, 0);
        v
    }

    unsafe fn par(&self, w: u32, h: u32, formato: DXGI_FORMAT) -> Result<(Par, Lote)> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: formato,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
        };
        let uma = || -> Result<(ID3D11Texture2D, Alca)> {
            let mut t = None;
            self.dev.CreateTexture2D(&desc, None, Some(&mut t))?;
            let t: ID3D11Texture2D = t.ok_or(E_FAIL)?;
            let a = t.cast::<IDXGIResource1>()?.CreateSharedHandle(None, GENERIC_ALL.0, None)?;
            Ok((t, Alca(a)))
        };
        let ((a, aa), (b, ab)) = (uma()?, uma()?);
        let mut cerca: Option<ID3D11Fence> = None;
        self.dev.CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut cerca)?;
        let cerca = cerca.ok_or(E_FAIL)?;
        let ac = Alca(cerca.CreateSharedHandle(None, GENERIC_ALL.0, None)?);
        Ok((Par { texturas: [a, b], cerca, valor: 0, w, h, formato }, Lote { texturas: [aa, ab], cerca: ac, formato }))
    }

    /// A foto da tela na janela `cortina`, do tamanho que a tela tem FORA do jogo (o modo de vídeo
    /// dele pode ser menor). Sem a foto, preto: é o que uma troca de modo mostra.
    unsafe fn pintar_cortina(&self, jogo: HWND, cortina: HWND) -> Result<()> {
        let foto = self.foto_da_tela(jogo).and_then(|t| self.ler(&t, || branco_da_tela(jogo)));
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(jogo, MONITOR_DEFAULTTONEAREST), &mut m);
        let r = m.rcMonitor;
        let mut modo = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let (w, h) = match nome_da_tela(jogo) {
            Some(nome) if EnumDisplaySettingsW(windows::core::PCWSTR(nome.as_ptr()), ENUM_REGISTRY_SETTINGS, &mut modo).as_bool() && modo.dmPelsWidth > 0 && modo.dmPelsHeight > 0 => (modo.dmPelsWidth as i32, modo.dmPelsHeight as i32),
            _ => (r.right - r.left, r.bottom - r.top),
        };
        let cabeca = |w: i32, h: i32| BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        // A seção nasce zerada: preta.
        let bmp = match CreateDIBSection(dc, &cabeca(w, h), DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(e) => { let _ = DeleteDC(dc); return Err(e); }
        };
        let velho = SelectObject(dc, bmp);
        if let Ok((px, fw, fh)) = &foto {
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchDIBits(dc, 0, 0, w, h, 0, 0, *fw, *fh, Some(px.as_ptr() as *const _), &cabeca(*fw, *fh), DIB_RGB_COLORS, SRCCOPY);
            let _ = GdiFlush();
        }
        let feito = UpdateLayeredWindow(cortina, None, Some(&POINT { x: r.left, y: r.top }), Some(&SIZE { cx: w, cy: h }), dc, Some(&POINT::default()), COLORREF(0), None, ULW_OPAQUE);
        SelectObject(dc, velho);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(dc);
        feito?;
        foto.map(|_| ())
    }

    /// Os pontos da textura, lidos de volta em BGRA de 8 bits. `branco`: ver `branco_da_tela`.
    unsafe fn ler(&self, t: &ID3D11Texture2D, branco: impl Fn() -> f32) -> Result<(Vec<u32>, i32, i32)> {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        t.GetDesc(&mut d);
        // Com um jogo exclusivo na tela, a duplicação traz o formato DELE, e não o da área de trabalho.
        let para_bgra: fn(u32) -> u32 = match d.Format {
            DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8X8_UNORM => |v| v,
            DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => |v| (v & 0xff) << 16 | v & 0xff00 | v >> 16 & 0xff,
            DXGI_FORMAT_R10G10B10A2_UNORM => |v| (v >> 2 & 0xff) << 16 | (v >> 12 & 0xff) << 8 | v >> 22 & 0xff,
            DXGI_FORMAT_R16G16B16A16_FLOAT => |v| v,
            outro => return Err(windows::core::Error::new(DXGI_ERROR_UNSUPPORTED, format!("formato {}", outro.0))),
        };
        let formato = d.Format;
        (d.Usage, d.BindFlags, d.MiscFlags, d.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, 0, D3D11_CPU_ACCESS_READ.0 as u32);
        let mut c = None;
        self.dev.CreateTexture2D(&d, None, Some(&mut c))?;
        let c = c.ok_or(E_FAIL)?;
        self.ctx.CopyResource(&c, t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx.Map(&c, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let (w, h) = (d.Width as usize, d.Height as usize);
        // Tela em HDR: ponto flutuante, linear. Metade dos pontos basta para uma imagem de 100 ms.
        if formato == DXGI_FORMAT_R16G16B16A16_FLOAT {
            let (tabela, passo) = (de_hdr(branco()), if w > 2560 { 2 } else { 1 });
            let (lw, lh) = (w / passo, h / passo);
            let mut px = Vec::with_capacity(lw * lh);
            for y in 0..lh {
                let linha = std::slice::from_raw_parts((m.pData as *const u8).add(y * passo * m.RowPitch as usize) as *const [u16; 4], w);
                px.extend(linha.iter().step_by(passo).take(lw).map(|c| (tabela[c[0] as usize] as u32) << 16 | (tabela[c[1] as usize] as u32) << 8 | tabela[c[2] as usize] as u32));
            }
            self.ctx.Unmap(&c, 0);
            return Ok((px, lw as i32, lh as i32));
        }
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h { px.extend(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize) as *const u32, w).iter().map(|&v| para_bgra(v))); }
        self.ctx.Unmap(&c, 0);
        Ok((px, w as i32, h as i32))
    }

    /// A tela onde o jogo está, uma vez só, pela duplicação do Windows.
    unsafe fn foto_da_tela(&self, janela: HWND) -> Result<ID3D11Texture2D> {
        let tela = MonitorFromWindow(janela, MONITOR_DEFAULTTONEAREST);
        let adaptador = self.dev.cast::<IDXGIDevice>()?.GetAdapter()?;
        let mut n = 0;
        while let Ok(saida) = adaptador.EnumOutputs(n) {
            n += 1;
            if saida.GetDesc()?.Monitor != tela { continue; }
            let dup = saida.cast::<IDXGIOutput1>()?.DuplicateOutput(&self.dev)?;
            let (mut info, mut recurso) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            dup.AcquireNextFrame(120, &mut info, &mut recurso)?;
            let r = (|| -> Result<ID3D11Texture2D> {
                let t: ID3D11Texture2D = recurso.ok_or(E_FAIL)?.cast()?;
                let mut d = D3D11_TEXTURE2D_DESC::default();
                t.GetDesc(&mut d);
                (d.MiscFlags, d.BindFlags) = (0, D3D11_BIND_SHADER_RESOURCE.0 as u32);
                let mut copia = None;
                self.dev.CreateTexture2D(&d, None, Some(&mut copia))?;
                let copia: ID3D11Texture2D = copia.ok_or(E_FAIL)?;
                self.ctx.CopyResource(&copia, &t);
                Ok(copia)
            })();
            let _ = dup.ReleaseFrame();
            return r;
        }
        Err(DXGI_ERROR_NOT_FOUND.into())
    }
}

/* ------------------------------------------------------------------ */
/* A tela em HDR                                                      */
/* ------------------------------------------------------------------ */

unsafe fn nome_da_tela(janela: HWND) -> Option<[u16; 32]> {
    let mut m = MONITORINFOEXW::default();
    m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    GetMonitorInfoW(MonitorFromWindow(janela, MONITOR_DEFAULTTONEAREST), &mut m as *mut _ as *mut MONITORINFO).as_bool().then_some(m.szDevice)
}

/// De cada meio-flutuante (linear, 1 = 80 nits) para os 8 bits de uma janela comum do Windows.
fn de_hdr(branco: f32) -> Vec<u8> {
    (0..=u16::MAX).map(|b| {
        let (e, f) = ((b >> 10 & 31) as i32, (b & 1023) as f32);
        let v = if b >> 15 != 0 { 0.0 } else if e == 0 { f / 1024.0 * 2f32.powi(-14) } else if e == 31 { 1.0 / branco.max(0.001) } else { (1.0 + f / 1024.0) * 2f32.powi(e - 15) };
        let v = (v * branco).clamp(0.0, 1.0);
        ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8
    }).collect()
}

unsafe fn tela_em_hdr(janela: HWND) -> bool {
    let tela = MonitorFromWindow(janela, MONITOR_DEFAULTTONEAREST);
    // Uma fábrica nova a cada vez: a antiga não vê o HDR ligado depois dela.
    let Ok(fabrica) = CreateDXGIFactory1::<IDXGIFactory1>() else { return false };
    let mut a = 0;
    while let Ok(adaptador) = fabrica.EnumAdapters1(a) {
        a += 1;
        let mut s = 0;
        while let Ok(saida) = adaptador.EnumOutputs(s) {
            s += 1;
            let Ok(d) = saida.cast::<IDXGIOutput6>().and_then(|o| o.GetDesc1()) else { continue };
            if d.Monitor == tela { return d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020; }
        }
    }
    false
}

/// Por quanto multiplicar a cor de ponto flutuante para o branco do Windows dar 1: nela, 1 são
/// 80 nits, e o branco do Windows é o que a pessoa escolheu em "Brilho do conteúdo SDR".
unsafe fn branco_da_tela(janela: HWND) -> f32 {
    let Some(nome) = nome_da_tela(janela) else { return 1.0 };
    let (mut np, mut nm) = (0, 0);
    if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() { return 1.0; }
    let mut caminhos = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
    let mut modos = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
    if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, caminhos.as_mut_ptr(), &mut nm, modos.as_mut_ptr(), None).is_err() { return 1.0; }
    for c in &caminhos[..np as usize] {
        let mut fonte = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        fonte.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&fonte) as u32, adapterId: c.sourceInfo.adapterId, id: c.sourceInfo.id };
        if DisplayConfigGetDeviceInfo(&mut fonte.header) != 0 || fonte.viewGdiDeviceName != nome { continue; }
        let mut b = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
        b.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, size: size_of_val(&b) as u32, adapterId: c.targetInfo.adapterId, id: c.targetInfo.id };
        if DisplayConfigGetDeviceInfo(&mut b.header) == 0 && b.SDRWhiteLevel > 0 { return 1000.0 / b.SDRWhiteLevel as f32; }
    }
    1.0
}

/* ------------------------------------------------------------------ */
/* O jogo de mentira das capturas (`--jogo-atras-exemplo`)            */
/* ------------------------------------------------------------------ */

/// Uma janela de verdade, fora de todas as telas, com uma paisagem clara pintada: a captura
/// passa pelo mesmo caminho do jogo, e nada aparece para quem está usando o PC.
pub unsafe fn janela_de_exemplo(w: i32, h: i32) -> Option<HWND> {
    unsafe extern "system" fn pinta(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_TIMER { let _ = InvalidateRect(hwnd, None, false); return LRESULT(0); }
        if msg != WM_PAINT { return DefWindowProcW(hwnd, msg, wp, lp); }
        let (mut ps, mut r) = (PAINTSTRUCT::default(), RECT::default());
        let dc = BeginPaint(hwnd, &mut ps);
        let _ = GetClientRect(hwnd, &mut r);
        let (w, h) = (640usize, 360usize);
        let mut px = vec![0u32; w * h];
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
                let serra = |alto: f32, k: f32, f: f32| alto + 0.07 * (u * k + f).sin() + 0.03 * (u * k * 2.7 + f * 2.0).sin();
                let sol = (1.0 - ((u - 0.68).powi(2) * 3.2 + (v - 0.34).powi(2)).sqrt() * 5.0).clamp(0.0, 1.0);
                let ceu = [0.36 + 0.55 * v + 0.6 * sol, 0.58 + 0.25 * v + 0.5 * sol, 0.92 - 0.25 * v + 0.2 * sol];
                let c = if v > serra(0.80, 5.0, 2.0) { [0.16, 0.42, 0.14] } else if v > serra(0.64, 7.0, 0.5) { [0.30, 0.55, 0.30] } else if v > serra(0.50, 9.0, 1.3) { [0.52, 0.62, 0.78] } else { ceu };
                let [r, g, b] = c.map(|c: f32| (c.clamp(0.0, 1.0) * 255.0) as u32);
                px[y * w + x] = r << 16 | g << 8 | b;
            }
        }
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(dc, 0, 0, r.right, r.bottom, 0, 0, w as i32, h as i32, Some(px.as_ptr() as *const _), &info, DIB_RGB_COLORS, SRCCOPY);
        let _ = EndPaint(hwnd, &ps);
        LRESULT(0)
    }
    // Como um jogo de verdade: o laço dela é dela, e ela desenha sem parar.
    let (diz, ouve) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = diz.send(criar(w, h).map(|j| j.0 as isize));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    });
    unsafe fn criar(w: i32, h: i32) -> Option<HWND> {
        let classe = windows::core::w!("tungsten-jogo-exemplo");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pinta), lpszClassName: classe, ..Default::default() });
        let j = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT, classe, windows::core::w!("Jogo de exemplo"), WS_POPUP, -30000, -30000, w, h, None, None, None, None).ok()?;
        let _ = SetLayeredWindowAttributes(j, COLORREF(0), 255, LWA_ALPHA);
        let _ = ShowWindow(j, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(j);
        SetTimer(j, 1, 30, None);
        Some(j)
    }
    let j = ouve.recv().ok().flatten()?;
    // Até o Windows a pôr na tela pela primeira vez, a captura dela é preta.
    std::thread::sleep(Duration::from_millis(250));
    Some(HWND(j as *mut _))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console_model::PowerAction;

    #[test]
    fn a_foto_da_tela_em_hdr_vira_cor_comum() {
        // 0x3C00 é 1,0; 0x4000 é 2,0; 0xBC00 é -1,0. Branco do Windows a 160 nits: 2,0 é o branco.
        let t = de_hdr(0.5);
        assert_eq!((t[0], t[0x4000], t[0x3C00], t[0xBC00], t[0x7BFF]), (0, 255, 188, 0, 255));
        assert!((1..0x7C00).all(|k| t[k] >= t[k - 1]), "mais luz nunca fica mais escura");
    }

    /// Sonda manual: `cargo test sonda_da_captura -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn sonda_da_captura() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            let f: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
            let warp: IDXGIAdapter1 = f.EnumWarpAdapter().unwrap();
            let gpu = f.EnumAdapters1(0).unwrap();
            let j = janela_de_exemplo(1280, 720).unwrap();
            let bem = SetWindowLongPtrW(j, GWL_EXSTYLE, GetWindowLongPtrW(j, GWL_EXSTYLE) | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize);
            println!("estilo antes {bem:x}");
            for modo in ["comum, atras de tudo", "fora da tela", "um ponto na tela", "quase transparente", "encoberta"] {
                // Sem ser "layered", como a janela de um jogo, e no fundo da pilha: coberta.
                let estilo = GetWindowLongPtrW(j, GWL_EXSTYLE);
                let camada = WS_EX_LAYERED.0 as isize;
                SetWindowLongPtrW(j, GWL_EXSTYLE, if modo.starts_with("comum") { estilo & !camada } else { estilo | camada });
                let _ = SetLayeredWindowAttributes(j, COLORREF(0), if modo == "quase transparente" { 1 } else { 255 }, LWA_ALPHA);
                let (x, y) = match modo { "fora da tela" => (-30000, -30000), "um ponto na tela" => (-1279, -719), _ => (0, 0) };
                if modo == "encoberta" { let sim = BOOL(1); let _ = DwmSetWindowAttribute(j, DWMWA_CLOAK, &sim as *const _ as *const _, 4); }
                let _ = SetWindowPos(j, HWND_BOTTOM, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                std::thread::sleep(Duration::from_millis(100));
                let mut na_frente = Vec::new();
                let mut k = GetWindow(j, GW_HWNDPREV).unwrap_or_default();
                while !k.0.is_null() {
                    let mut r = RECT::default();
                    let mut capa = 0u32;
                    let _ = DwmGetWindowAttribute(k, DWMWA_CLOAKED, &mut capa as *mut _ as *mut _, 4);
                    if IsWindowVisible(k).as_bool() && capa == 0 && GetWindowRect(k, &mut r).is_ok() && r.left <= 0 && r.top <= 0 && r.right >= 1280 && r.bottom >= 720 { na_frente.push(GetWindowLongPtrW(k, GWL_EXSTYLE) & camada == 0); }
                    k = GetWindow(k, GW_HWNDPREV).unwrap_or_default();
                }
                println!("{modo}: janelas inteiras por cima (true = opaca): {na_frente:?}");
                for (nome, a) in [("warp", &warp), ("placa", &gpu)] {
                    let p = Placa::nova(a.GetDesc1().unwrap().AdapterLuid).unwrap();
                    let (tx, rx) = mpsc::channel();
                    let mut s = p.abrir(1, j, None, &tx).0;
                    let e = Mutex::new(Estado { vez: 1, ..Default::default() });
                    let (fim, mut n) = (Instant::now() + Duration::from_millis(600), 0);
                    while let Ok(_) = rx.recv_timeout(fim.saturating_duration_since(Instant::now())) { let _ = p.quadro(&mut s, &e); n += 1; }
                    let meio = s.par.as_ref().map(|t| [0, 1].map(|k| p.pixel_do_meio(&t.texturas[k])));
                    println!("{modo} / {nome}: {n} quadros, meio {meio:08x?}");
                }
            }
        }
    }

    #[test]
    fn so_o_menu_e_as_paginas_dele_ficam_por_cima_do_jogo() {
        let mut u = UiState { screen: Screen::Console, ..Default::default() };
        for p in [Page::Quick, Page::Power, Page::Confirm(PowerAction::CloseGame), Page::Achievements, Page::Performance, Page::Fans, Page::Dlss5, Page::Guardados] {
            u.console.page = p;
            assert!(no_menu(&u) && !largou(&u));
        }
        // O Início é uma tela do Tungsten: o menu aberto dali é por cima dele.
        u.console.page = Page::Home;
        assert!(!no_menu(&u) && largou(&u));
        u.screen = Screen::Library;
        assert!(!no_menu(&u) && largou(&u));
        // Os ajustes abertos pelo menu cobrem o jogo, mas o B volta para o menu por cima dele.
        u.screen = Screen::Settings;
        assert!(!no_menu(&u) && !largou(&u));
    }
}
