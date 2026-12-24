//! O PONTEIRO DO CONTROLE: enquanto o analógico mexe no mouse (ver `mouse_controle`), o cursor
//! do Windows dá lugar a um feito para ver do sofá: quase o dobro do tamanho, contorno escuro
//! e a cor do tema. E o clique se vê: o ponteiro afunda e acende na hora, e uma onda sai do
//! ponto clicado (uma no esquerdo, duas no direito, com um miolo no do meio). Segurando para
//! arrastar, um anel acompanha o cursor.
//!
//! TROCAR OS CURSORES DO WINDOWS (`SetSystemCursor`), e não uma imagem por cima: uma janela
//! seguindo o cursor chega um quadro atrasada e parece solta dele, e o cursor de verdade
//! continuaria embaixo. A troca vale para o PC inteiro, então ela é devolvida assim que não
//! precisa mais: a pessoa pegou no mouse, o modo livre acabou, a Tungsten fechou ou caiu. Se
//! ela morrer sem conseguir (fechada à força), fica a marca `ponteiro.on` e a próxima abertura
//! devolve. Devolver é `SPI_SETCURSORS`: o Windows relê os cursores que a pessoa escolheu.
//!
//! O desenho é todo daqui, por distância (cada forma sabe a que distância o pixel está dela):
//! sai liso em qualquer tamanho, sem arquivo de imagem.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type V2 = (f32, f32);
type Rgb = [f32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Botao {
    Esquerdo,
    Direito,
    Meio,
}

/* ---------------- o desenho (puro, testado) ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Forma {
    Seta,
    Mao,
    Texto,
    Espera,
    SetaEspera,
    Lados,
    Altura,
    Diagonal,
    OutraDiagonal,
    Mover,
    Proibido,
}

/// Que cursor do Windows cada forma troca.
const FORMAS: [(Forma, SYSTEM_CURSOR_ID); 11] = [
    (Forma::Seta, OCR_NORMAL),
    (Forma::Mao, OCR_HAND),
    (Forma::Texto, OCR_IBEAM),
    (Forma::Espera, OCR_WAIT),
    (Forma::SetaEspera, OCR_APPSTARTING),
    (Forma::Lados, OCR_SIZEWE),
    (Forma::Altura, OCR_SIZENS),
    (Forma::Diagonal, OCR_SIZENWSE),
    (Forma::OutraDiagonal, OCR_SIZENESW),
    (Forma::Mover, OCR_SIZEALL),
    (Forma::Proibido, OCR_NO),
];

/// Uma imagem com transparência comum (não multiplicada): vermelho, verde, azul, alfa.
struct Imagem {
    lado: usize,
    pontos: Vec<[u8; 4]>,
    /// O pixel que clica.
    ponta: (i32, i32),
}

const CONTORNO: f32 = 0.055;
const ESCURO: Rgb = [0.075, 0.068, 0.062];
const CLARO: Rgb = [1.0, 0.99, 0.975];

fn mistura(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
}

fn suave(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A distância até a cápsula de `a` a `b` com raio `r`.
fn capsula(p: V2, a: V2, b: V2, r: f32) -> f32 {
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let t = ((px * bx + py * by) / (bx * bx + by * by).max(1e-9)).clamp(0., 1.);
    ((px - bx * t).powi(2) + (py - by * t).powi(2)).sqrt() - r
}

fn caixa(p: V2, centro: V2, meia: V2, r: f32) -> f32 {
    let (x, y) = ((p.0 - centro.0).abs() - meia.0 + r, (p.1 - centro.1).abs() - meia.1 + r);
    (x.max(0.).powi(2) + y.max(0.).powi(2)).sqrt() + x.max(y).min(0.) - r
}

/// A distância até um polígono qualquer, negativa dentro.
fn poligono(p: V2, v: &[V2]) -> f32 {
    let (mut d, mut dentro) = (f32::MAX, false);
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        d = d.min(capsula(p, v[j], v[i], 0.));
        if (v[i].1 > p.1) != (v[j].1 > p.1) && p.0 < (v[j].0 - v[i].0) * (p.1 - v[i].1) / (v[j].1 - v[i].1) + v[i].0 {
            dentro = !dentro;
        }
        j = i;
    }
    if dentro { -d } else { d }
}

/// A seta: ponta na origem, altura 1. Sem o rabo da do Windows, como nos consoles.
const SETA: [V2; 4] = [(0.03, 0.05), (0.14, 0.93), (0.385, 0.635), (0.77, 0.575)];
const SETA_RAIO: f32 = 0.045;

fn anel(p: V2, centro: V2, raio: f32, meia: f32) -> f32 {
    (((p.0 - centro.0).powi(2) + (p.1 - centro.1).powi(2)).sqrt() - raio).abs() - meia
}

/// As setas de mudar de tamanho, no eixo x.
fn dupla(p: V2) -> f32 {
    let p = (p.0.abs(), p.1);
    capsula(p, (0., 0.), (0.34, 0.), 0.04).min(poligono(p, &[(0.30, -0.15), (0.50, 0.), (0.30, 0.15)]) - 0.03)
}

fn girar(p: V2, graus: f32) -> V2 {
    let (s, c) = graus.to_radians().sin_cos();
    (p.0 * c + p.1 * s, p.1 * c - p.0 * s)
}

impl Forma {
    /// A distância até a forma. A origem é a ponta que clica.
    fn distancia(self, p: V2) -> f32 {
        match self {
            Forma::Seta => poligono(p, &SETA) - SETA_RAIO,
            Forma::SetaEspera => Forma::Seta.distancia(p).min(anel(p, ESPERA_JUNTO, 0.17, 0.05)),
            Forma::Mao => {
                let p = (p.0 + 0.30, p.1 - 0.02);
                [
                    capsula(p, (0.30, 0.08), (0.30, 0.66), 0.10),
                    capsula(p, (0.49, 0.47), (0.49, 0.70), 0.095),
                    capsula(p, (0.67, 0.51), (0.67, 0.72), 0.09),
                    capsula(p, (0.83, 0.58), (0.83, 0.76), 0.08),
                    capsula(p, (0.05, 0.62), (0.27, 0.86), 0.09),
                    caixa(p, (0.555, 0.86), (0.355, 0.24), 0.17),
                ]
                .into_iter()
                .fold(f32::MAX, f32::min)
            }
            Forma::Texto => capsula(p, (0., -0.40), (0., 0.40), 0.035).min(capsula((p.0, p.1.abs()), (-0.12, 0.46), (0.12, 0.46), 0.035)),
            Forma::Espera => anel(p, (0., 0.), 0.36, 0.085),
            Forma::Lados => dupla(p),
            Forma::Altura => dupla((p.1, p.0)),
            Forma::Diagonal => dupla(girar(p, 45.)),
            Forma::OutraDiagonal => dupla(girar(p, -45.)),
            Forma::Mover => dupla(p).min(dupla((p.1, p.0))),
            Forma::Proibido => anel(p, (0., 0.), 0.36, 0.06).min(capsula(p, (-0.25, -0.25), (0.25, 0.25), 0.055)),
        }
    }

    /// Quanto da cor do tema o ponto leva: a seta sai branca da ponta e chega em brasa na base.
    fn calor(self, p: V2) -> f32 {
        match self {
            Forma::Seta => suave(0.55, 1.25, p.0 + p.1),
            Forma::Mao => suave(0.62, 1.12, p.1),
            Forma::Espera => arco(p),
            Forma::SetaEspera if anel(p, ESPERA_JUNTO, 0.17, 0.05) < 0.02 => arco((p.0 - ESPERA_JUNTO.0, p.1 - ESPERA_JUNTO.1)),
            Forma::SetaEspera => Forma::Seta.calor(p),
            _ => 0.,
        }
    }

    /// O canto de cima à esquerda e o lado do desenho, com folga para o contorno e a sombra.
    fn quadro(self) -> (V2, f32) {
        match self {
            Forma::Seta => ((-0.16, -0.16), 1.34),
            Forma::SetaEspera => ((-0.16, -0.16), 1.46),
            Forma::Mao => ((-0.50, -0.20), 1.52),
            _ => ((-0.72, -0.72), 1.44),
        }
    }
}

const ESPERA_JUNTO: V2 = (0.86, 0.94);

/// O pedaço aceso do anel de espera: um terço da volta.
fn arco(p: V2) -> f32 {
    let a = p.1.atan2(p.0).to_degrees();
    if (-90. ..30.).contains(&a) { 1. } else { 0. }
}

/// `altura`: a da seta, em pixels. `apertado`: menor e acesa, o cursor de enquanto o botão desce.
fn desenhar(forma: Forma, altura: f32, tema: Rgb, apertado: bool) -> Imagem {
    let ((x0, y0), tamanho) = forma.quadro();
    let lado = ((tamanho * altura).ceil() as usize).clamp(16, 256);
    // A ponta cai no meio de um pixel: é ele que clica.
    let ponta = ((-x0 * altura).round() as i32, (-y0 * altura).round() as i32);
    let encolhe = if apertado { 0.86 } else { 1. };
    let aceso = mistura(tema, CLARO, 0.12);
    let distancia = |x: f32, y: f32| forma.distancia((x / encolhe, y / encolhe)) * encolhe;
    let mut pontos = Vec::with_capacity(lado * lado);
    for y in 0..lado {
        for x in 0..lado {
            let p = ((x as i32 - ponta.0) as f32 / altura, (y as i32 - ponta.1) as f32 / altura);
            let cobre = |d: f32| (0.5 - d * altura).clamp(0., 1.);
            let d = distancia(p.0, p.1);
            // Tudo já multiplicado pelo alfa enquanto empilha.
            let (mut cor, mut alfa) = ([0f32; 3], 0f32);
            let mut por = |c: Rgb, a: f32| {
                for i in 0..3 {
                    cor[i] = c[i] * a + cor[i] * (1. - a);
                }
                alfa = a + alfa * (1. - a);
            };
            por([0.; 3], 0.34 * (1. - suave(CONTORNO * 0.5, CONTORNO + 0.11, distancia(p.0 - 0.012, p.1 - 0.035))));
            por(ESCURO, cobre(d - CONTORNO));
            let calor = if apertado { 1. } else { forma.calor(p) };
            por(mistura(CLARO, aceso, calor), cobre(d));
            if forma == Forma::Mao {
                // Os vãos entre os dedos dobrados.
                let q = (p.0 / encolhe + 0.30, p.1 / encolhe - 0.02);
                let vao = [(0.397, 0.60), (0.583, 0.62), (0.755, 0.66)].into_iter().map(|(x, y)| capsula(q, (x, y), (x, 0.80), 0.012)).fold(f32::MAX, f32::min);
                por(ESCURO, cobre(vao * encolhe) * 0.8);
            }
            let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
            let cru = |c: f32| if alfa > 0. { byte(c / alfa) } else { 0 };
            pontos.push([cru(cor[0]), cru(cor[1]), cru(cor[2]), byte(alfa)]);
        }
    }
    Imagem { lado, pontos, ponta }
}

/* ---- a onda do clique ---- */

const ONDA: f32 = 0.36;
/// Segurado por mais que isto, é arrasto: o anel aparece.
const SEGURAR: f32 = 0.20;

#[derive(Clone, Copy)]
struct Onda {
    botao: Botao,
    /// De 0 (agora) a 1 (sumiu).
    idade: f32,
    centro: V2,
}

/// O que se desenha em volta do cursor, em pixels multiplicados pelo alfa (azul, verde,
/// vermelho, alfa), como a janela em camadas pede. `k`: o tamanho de um ponto da tela 1080.
fn desenhar_ondas(saida: &mut [u8], lado: usize, k: f32, ondas: &[Onda], anel_em: Option<f32>, tema: Rgb) {
    let meio = lado as f32 * 0.5;
    for (n, px) in saida.chunks_exact_mut(4).enumerate() {
        let p = ((n % lado) as f32 + 0.5 - meio, (n / lado) as f32 + 0.5 - meio);
        let (mut cor, mut alfa) = ([0f32; 3], 0f32);
        let mut por = |c: Rgb, a: f32| {
            for i in 0..3 {
                cor[i] = c[i] * a + cor[i] * (1. - a);
            }
            alfa = a + alfa * (1. - a);
        };
        // Um anel com a beirada escura: a cor se vê também em cima de uma página branca.
        let mut risco = |r: f32, raio: f32, grossura: f32, c: Rgb, a: f32| {
            let d = (r - raio).abs() - grossura * 0.5;
            por(ESCURO, (0.5 - (d - 1.3 * k)).clamp(0., 1.) * a * 0.30);
            por(c, (0.5 - d).clamp(0., 1.) * a);
        };
        for o in ondas {
            let r = ((p.0 - o.centro.0).powi(2) + (p.1 - o.centro.1).powi(2)).sqrt();
            let sai = 1. - (1. - o.idade.clamp(0., 1.)).powi(3);
            let some = (1. - o.idade).clamp(0., 1.).powf(1.3);
            risco(r, (7. + 27. * sai) * k, (5. - 3.2 * sai) * k, tema, some);
            match o.botao {
                Botao::Direito => risco(r, (3. + 17. * sai) * k, (3.4 - 1.6 * sai) * k, tema, some * 0.9),
                Botao::Meio => risco(r, 0., 26. * k * (1. - sai * 0.35), tema, some * 0.8),
                Botao::Esquerdo => {}
            }
        }
        if let Some(t) = anel_em {
            let r = (p.0 * p.0 + p.1 * p.1).sqrt();
            let entra = suave(0., 1., t);
            risco(r, (34. - 12. * entra) * k, 3. * k, tema, entra * 0.95);
        }
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        px.copy_from_slice(&[byte(cor[2]), byte(cor[1]), byte(cor[0]), byte(alfa)]);
    }
}

/* ---------------- a troca no Windows ---------------- */

/// Os cursores do Windows estão trocados pelos nossos. O cadeado: quem devolve (a saída, uma
/// queda) não pode cruzar com a thread no meio da troca.
static TROCADOS: Mutex<bool> = Mutex::new(false);
/// A Tungsten está saindo: nada mais é trocado.
static FECHADO: AtomicBool = AtomicBool::new(false);

fn marca() -> std::path::PathBuf {
    crate::emulators::directory().join("ponteiro.on")
}

unsafe fn devolver_os_do_windows() -> bool {
    SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok()
}

/// Devolve os cursores da pessoa, se estão trocados. De qualquer thread; numa queda também.
pub fn restaurar() {
    let Ok(mut t) = TROCADOS.try_lock().or_else(|_| {
        std::thread::sleep(Duration::from_millis(60));
        TROCADOS.try_lock()
    }) else {
        // A queda foi na própria troca: devolve assim mesmo.
        unsafe { devolver_os_do_windows() };
        return;
    };
    if *t && unsafe { devolver_os_do_windows() } {
        *t = false;
        let _ = std::fs::remove_file(marca());
    }
}

/// A Tungsten está saindo.
pub fn encerrar() {
    FECHADO.store(true, Ordering::Release);
    restaurar();
}

/// A vez passada acabou à força com os cursores trocados.
pub fn consertar() {
    if marca().is_file() && unsafe { devolver_os_do_windows() } {
        let _ = std::fs::remove_file(marca());
    }
}

/// Os cursores prontos num tamanho e numa cor.
struct Jogo {
    altura: u32,
    tema: Rgb,
    normais: Vec<(HCURSOR, SYSTEM_CURSOR_ID)>,
    apertados: Vec<(HCURSOR, SYSTEM_CURSOR_ID)>,
}

impl Jogo {
    unsafe fn novo(altura: u32, tema: Rgb) -> Option<Self> {
        let h = altura_da_seta(altura);
        let mut j = Jogo { altura, tema, normais: Vec::new(), apertados: Vec::new() };
        for (forma, id) in FORMAS {
            j.normais.push((cursor(&desenhar(forma, h, tema, false))?, id));
            // Só os que clicam: redimensionar já tem o anel.
            if matches!(forma, Forma::Seta | Forma::Mao) {
                j.apertados.push((cursor(&desenhar(forma, h, tema, true))?, id));
            }
        }
        Some(j)
    }

    /// O Windows fica com o cursor que recebe: vai sempre uma cópia.
    unsafe fn por(lista: &[(HCURSOR, SYSTEM_CURSOR_ID)]) -> bool {
        lista.iter().all(|(c, id)| CopyIcon(HICON(c.0)).is_ok_and(|copia| SetSystemCursor(HCURSOR(copia.0), *id).is_ok()))
    }
}

impl Drop for Jogo {
    fn drop(&mut self) {
        for (c, _) in self.normais.iter().chain(&self.apertados) {
            let _ = unsafe { DestroyCursor(*c) };
        }
    }
}

/// A seta do Windows tem uns 19 pixels em 1080p: do sofá ela some.
fn altura_da_seta(tela: u32) -> f32 {
    tela.clamp(720, 4320) as f32 * 0.034
}

unsafe fn cursor(i: &Imagem) -> Option<HCURSOR> {
    let lado = i.lado as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado, biHeight: -lado, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let cor = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    let destino = std::slice::from_raw_parts_mut(bits as *mut u8, i.pontos.len() * 4);
    for (d, p) in destino.chunks_exact_mut(4).zip(&i.pontos) {
        d.copy_from_slice(&[p[2], p[1], p[0], p[3]]);
    }
    let zeros = vec![0u8; (i.lado.div_ceil(16) * 2) * i.lado];
    let mascara = CreateBitmap(lado, lado, 1, 1, Some(zeros.as_ptr().cast()));
    let c = CreateIconIndirect(&ICONINFO { fIcon: FALSE, xHotspot: i.ponta.0 as u32, yHotspot: i.ponta.1 as u32, hbmMask: mascara, hbmColor: cor });
    let _ = DeleteObject(cor);
    let _ = DeleteObject(mascara);
    c.ok().map(|c| HCURSOR(c.0))
}

/* ---------------- a janela da onda ---------------- */

unsafe extern "system" fn procedimento(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

struct Tela {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    antigo: HGDIOBJ,
    bits: *mut u8,
    lado: usize,
    k: f32,
    visivel: bool,
}

impl Tela {
    unsafe fn nova(altura: u32) -> Option<Self> {
        let k = altura.clamp(720, 4320) as f32 / 1080.;
        let lado = (88. * k).ceil() as usize;
        let instancia = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok()?;
        let classe = w!("vitrine-clique");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedimento), hInstance: instancia.into(), lpszClassName: classe, ..Default::default() });
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
            classe, w!("Clique"), WS_POPUP, 0, 0, lado as i32, lado as i32, None, None, instancia, None,
        )
        .ok()?;
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado as i32, biHeight: -(lado as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            let _ = DestroyWindow(hwnd);
            return None;
        };
        Some(Tela { hwnd, dc, dib, antigo: SelectObject(dc, dib), bits: bits.cast(), lado, k, visivel: false })
    }

    unsafe fn mostrar(&mut self, centro: POINT, ondas: &[Onda], anel_em: Option<f32>, tema: Rgb) {
        desenhar_ondas(std::slice::from_raw_parts_mut(self.bits, self.lado * self.lado * 4), self.lado, self.k, ondas, anel_em, tema);
        let meio = self.lado as i32 / 2;
        let ponto = POINT { x: centro.x - meio, y: centro.y - meio };
        let tamanho = SIZE { cx: self.lado as i32, cy: self.lado as i32 };
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(self.hwnd, None, Some(&ponto), Some(&tamanho), self.dc, Some(&POINT::default()), COLORREF(0), Some(&mistura), ULW_ALPHA);
        if !self.visivel {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            self.visivel = true;
        }
    }

    unsafe fn esconder(&mut self) {
        if std::mem::take(&mut self.visivel) {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Tela {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            SelectObject(self.dc, self.antigo);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
        }
    }
}

/* ---------------- a thread ---------------- */

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Recado {
    /// O controle está com o mouse, numa tela desta altura.
    Ligar { altura: u32 },
    /// Devolve os cursores do Windows.
    Desligar,
    Apertou(Botao),
    Soltou(Botao),
}

/// Desenhar e trocar cursores demora mais que os 4 ms do laço do mouse: vai em outra thread.
pub fn iniciar() -> Option<Sender<Recado>> {
    let (tx, rx) = channel();
    std::thread::Builder::new().name("vitrine-ponteiro".into()).spawn(move || unsafe { laco(rx) }).ok()?;
    Some(tx)
}

/// O tema em uso. `temas::atual` é de cada thread; a janela conta aqui quando ele muda.
static TEMA: Mutex<crate::temas::Tema> = Mutex::new(crate::temas::Tema::Tungsten);
pub fn usar_tema(tema: crate::temas::Tema) {
    *TEMA.lock().unwrap_or_else(|e| e.into_inner()) = tema;
}

/// A cor do tema em uso, a mesma do que está aceso nas telas.
fn cor_do_tema() -> Rgb {
    let tema = *TEMA.lock().unwrap_or_else(|e| e.into_inner());
    let c = if tema == crate::temas::Tema::Tungsten { crate::matrix::LUZ } else { crate::temas::cor_de(tema, crate::glass::BRASA, true) };
    [c[0], c[1], c[2]]
}

unsafe fn trocar(jogo: &Jogo, apertado: bool) -> bool {
    let Ok(mut t) = TROCADOS.lock() else { return false };
    if FECHADO.load(Ordering::Acquire) {
        return false;
    }
    if !*t {
        // A marca vem antes: se a Tungsten for fechada à força agora, a próxima abertura sabe.
        let _ = std::fs::write(marca(), b"");
        *t = true;
        if !Jogo::por(&jogo.normais) {
            return false;
        }
    }
    Jogo::por(if apertado { &jogo.apertados } else { &jogo.normais[..2] })
}

unsafe fn laco(rx: Receiver<Recado>) {
    crate::prioridade::thread_sem_economia();
    let mut jogo: Option<Jogo> = None;
    let mut tela: Option<Tela> = None;
    let mut ligado = false;
    let mut ondas: Vec<(Botao, Instant, POINT)> = Vec::new();
    let mut segurando: Option<(Botao, Instant)> = None;
    loop {
        // Parado, dorme até o próximo recado; com algo na tela, um quadro a cada 8 ms.
        let animando = !ondas.is_empty() || segurando.is_some();
        let recado = if animando { rx.recv_timeout(Duration::from_millis(8)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        let mut proximo = match recado {
            Ok(r) => Some(r),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(r) = proximo {
            match r {
                Recado::Ligar { altura } => {
                    let tema = cor_do_tema();
                    if !jogo.as_ref().is_some_and(|j| j.altura == altura && j.tema == tema) {
                        // Outra tela ou outro tema: os cursores são trocados inteiros.
                        jogo = Jogo::novo(altura, tema);
                        if let Ok(mut t) = TROCADOS.lock() {
                            if *t && !FECHADO.load(Ordering::Acquire) {
                                if let Some(j) = &jogo { let _ = Jogo::por(&j.normais); }
                            } else if FECHADO.load(Ordering::Acquire) {
                                *t = false;
                            }
                        }
                        tela = Tela::nova(altura);
                    }
                    // Se o Windows recusar, fica o cursor dele: nada de meio trocado.
                    ligado = jogo.as_ref().is_some_and(|j| trocar(j, segurando.is_some()));
                    if !ligado {
                        restaurar();
                    }
                }
                Recado::Desligar => {
                    ligado = false;
                    segurando = None;
                    restaurar();
                }
                Recado::Apertou(b) => {
                    let mut p = POINT::default();
                    if GetCursorPos(&mut p).is_ok() {
                        ondas.retain(|o| o.1.elapsed().as_secs_f32() < ONDA);
                        if ondas.len() >= 3 {
                            ondas.remove(0);
                        }
                        ondas.push((b, Instant::now(), p));
                    }
                    segurando = Some((b, Instant::now()));
                    if ligado {
                        if let Some(j) = &jogo { trocar(j, true); }
                    }
                }
                Recado::Soltou(b) => {
                    if segurando.is_some_and(|(s, _)| s == b) {
                        // Largou o que arrastava: a onda sai de onde caiu.
                        let arrastou = segurando.is_some_and(|(_, q)| q.elapsed().as_secs_f32() > SEGURAR + 0.15);
                        segurando = None;
                        let mut p = POINT::default();
                        if arrastou && GetCursorPos(&mut p).is_ok() {
                            ondas.push((b, Instant::now(), p));
                        }
                        if ligado {
                            if let Some(j) = &jogo { trocar(j, false); }
                        }
                    }
                }
            }
            proximo = rx.try_recv().ok();
        }
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
        ondas.retain(|o| o.1.elapsed().as_secs_f32() < ONDA);
        let Some(t) = tela.as_mut() else { continue };
        let anel_em = segurando.map(|(_, q)| (q.elapsed().as_secs_f32() - SEGURAR) / 0.14).filter(|v| *v > 0.);
        if anel_em.is_none() && ondas.is_empty() {
            t.esconder();
            continue;
        }
        // O anel acompanha o cursor; a onda fica onde foi o clique.
        let mut centro = ondas.last().map(|o| o.2).unwrap_or_default();
        if anel_em.is_some() {
            let _ = GetCursorPos(&mut centro);
        }
        let prontas: Vec<Onda> = ondas
            .iter()
            .map(|(b, q, p)| Onda { botao: *b, idade: q.elapsed().as_secs_f32() / ONDA, centro: ((p.x - centro.x) as f32, (p.y - centro.y) as f32) })
            .collect();
        t.mostrar(centro, &prontas, anel_em, jogo.as_ref().map_or([1., 0.63, 0.18], |j| j.tema));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BRASA: Rgb = [1.0, 0.627, 0.180];

    fn alfa(i: &Imagem, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= i.lado as i32 || y >= i.lado as i32 { 0 } else { i.pontos[y as usize * i.lado + x as usize][3] }
    }

    /// O pixel que clica está na ponta do desenho, e apertar não o tira do lugar.
    #[test]
    fn a_ponta_da_seta_e_o_pixel_que_clica() {
        for tela in [720, 1080, 1440, 2160, 4320] {
            for apertado in [false, true] {
                let i = desenhar(Forma::Seta, altura_da_seta(tela), BRASA, apertado);
                let (x, y) = i.ponta;
                assert!(alfa(&i, x, y) > 200, "{tela}: a ponta é transparente");
                let longe = (altura_da_seta(tela) * 0.12).ceil() as i32 + 1;
                // Só a sombra, bem fraca, passa da ponta para cima e para a esquerda.
                assert!(alfa(&i, x - longe, y) < 60 && alfa(&i, x, y - longe) < 60, "{tela}: há desenho antes da ponta");
            }
        }
    }

    /// Nenhuma forma encosta na beirada da imagem (sairia cortada), e todas cabem no Windows.
    #[test]
    fn nada_sai_cortado() {
        for tela in [720, 1080, 2160, 4320] {
            for (f, _) in FORMAS {
                let i = desenhar(f, altura_da_seta(tela), BRASA, false);
                assert!(i.lado <= 256, "{f:?} em {tela}: {}", i.lado);
                let n = i.lado as i32;
                for k in 0..n {
                    for (x, y) in [(k, 0), (k, n - 1), (0, k), (n - 1, k)] {
                        assert!(alfa(&i, x, y) < 90, "{f:?} em {tela} encosta em {x},{y}");
                    }
                }
                assert!(i.pontos.iter().filter(|p| p[3] > 250).count() > 40, "{f:?} vazia");
                assert!((0..n).contains(&i.ponta.0) && (0..n).contains(&i.ponta.1));
            }
        }
    }

    /// Em cima de branco e de preto, a seta aparece: há claro e escuro no desenho.
    #[test]
    fn aparece_em_qualquer_fundo() {
        let i = desenhar(Forma::Seta, 37., BRASA, false);
        let luz = |p: &[u8; 4]| p[..3].iter().map(|c| *c as u32).sum::<u32>() / 3;
        let cheios: Vec<_> = i.pontos.iter().filter(|p| p[3] == 255).collect();
        assert!(cheios.iter().filter(|p| luz(p) > 220).count() > 60);
        assert!(cheios.iter().filter(|p| luz(p) < 40).count() > 40);
    }

    #[test]
    fn a_onda_cresce_some_e_cabe() {
        let lado = 88;
        let mut b = vec![0u8; lado * lado * 4];
        let mut antes = 0.;
        for passo in 0..=20 {
            let idade = passo as f32 / 20.;
            for botao in [Botao::Esquerdo, Botao::Direito, Botao::Meio] {
                desenhar_ondas(&mut b, lado, 1., &[Onda { botao, idade, centro: (0., 0.) }], None, BRASA);
                // Multiplicado pelo alfa: nenhuma cor passa dele.
                assert!(b.chunks_exact(4).all(|p| p[0].max(p[1]).max(p[2]) <= p[3]));
                let borda = (0..lado).any(|k| b[k * 4 + 3] > 0 || b[(k * lado) * 4 + 3] > 0);
                assert!(!borda, "{botao:?} cortada em {idade}");
            }
            let fora = b.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 8).map(|(n, _)| ((n % lado) as f32 - 43.5).hypot((n / lado) as f32 - 43.5)).fold(0., f32::max);
            assert!(passo > 16 || fora >= antes - 1.5, "encolheu em {idade}");
            antes = fora;
        }
        assert!(b.iter().all(|v| *v == 0), "no fim não sobra nada");
        desenhar_ondas(&mut b, lado, 1., &[], Some(5.), BRASA);
        assert!(b.chunks_exact(4).any(|p| p[3] > 200), "o anel de segurar");
    }

    unsafe fn seta_do_windows() -> (i32, (u32, u32)) {
        let c = LoadCursorW(None, IDC_ARROW).unwrap();
        let mut i = ICONINFO::default();
        GetIconInfo(HICON(c.0), &mut i).unwrap();
        let mut b = BITMAP::default();
        GetObjectW(i.hbmMask, std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _));
        let _ = DeleteObject(i.hbmMask);
        let _ = DeleteObject(i.hbmColor);
        (b.bmWidth, (i.xHotspot, i.yHotspot))
    }

    /// `cargo test ponteiro_no_windows -- --ignored`: troca os cursores deste PC por uns três
    /// segundos e devolve. Não clica em nada: só mostra a onda. `FOTO=caminho` guarda o pedaço
    /// da tela em volta do cursor.
    #[test]
    #[ignore = "mexe no cursor de quem está no PC"]
    fn ponteiro_no_windows() {
        unsafe {
            // Como a Tungsten: em pixels de verdade, sem a escala do Windows.
            use windows::Win32::UI::HiDpi::*;
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let antes = seta_do_windows();
            let altura = GetSystemMetrics(SM_CYSCREEN) as u32;
            let nossa = desenhar(Forma::Seta, altura_da_seta(altura), BRASA, false);
            let tx = iniciar().unwrap();
            let esperar = |ms| std::thread::sleep(Duration::from_millis(ms));
            let t = Instant::now();
            tx.send(Recado::Ligar { altura }).unwrap();
            while seta_do_windows().0 != nossa.lado as i32 && t.elapsed() < Duration::from_secs(5) {
                esperar(5);
            }
            println!("ligar: {:?} (antes {antes:?}, agora {:?})", t.elapsed(), seta_do_windows());
            assert_eq!(seta_do_windows(), (nossa.lado as i32, (nossa.ponta.0 as u32, nossa.ponta.1 as u32)));
            assert!(marca().is_file());
            let mut fotos = Vec::new();
            for (botao, ms) in [(Botao::Esquerdo, 110), (Botao::Direito, 110), (Botao::Esquerdo, 600)] {
                tx.send(Recado::Apertou(botao)).unwrap();
                esperar(ms);
                // A janela da onda está mesmo à vista, em volta do cursor e sem tomar o foco.
                let onda = FindWindowW(w!("vitrine-clique"), None).unwrap_or_default();
                let (mut r, mut p) = (RECT::default(), POINT::default());
                let _ = GetWindowRect(onda, &mut r);
                let _ = GetCursorPos(&mut p);
                assert!(IsWindowVisible(onda).as_bool() && GetForegroundWindow() != onda);
                assert!((r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y), "{r:?} {p:?}");
                fotos.push(foto(altura));
                tx.send(Recado::Soltou(botao)).unwrap();
                esperar(500);
            }
            fotos.push(foto(altura));
            let t = Instant::now();
            for _ in 0..50 {
                tx.send(Recado::Apertou(Botao::Esquerdo)).unwrap();
                tx.send(Recado::Soltou(Botao::Esquerdo)).unwrap();
            }
            tx.send(Recado::Desligar).unwrap();
            while seta_do_windows() != antes && t.elapsed() < Duration::from_secs(5) {
                esperar(5);
            }
            println!("50 cliques e desligar: {:?}", t.elapsed());
            encerrar();
            assert_eq!(seta_do_windows(), antes, "o cursor da pessoa voltou");
            assert!(!marca().is_file());
            // Saindo, um pedido atrasado não troca mais nada.
            tx.send(Recado::Ligar { altura }).unwrap();
            esperar(400);
            assert_eq!(seta_do_windows(), antes);
            FECHADO.store(false, Ordering::Release);
            if let Ok(caminho) = std::env::var("FOTO") {
                let l = fotos[0].1;
                let mut ppm = format!("P6\n{} {}\n255\n", l * fotos.len(), l).into_bytes();
                for y in 0..l {
                    for (b, _) in &fotos {
                        ppm.extend(b[y * l * 4..][..l * 4].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
                    }
                }
                std::fs::write(caminho, ppm).unwrap();
            }
        }
    }

    /// O pedaço da tela em volta do cursor, com ele.
    unsafe fn foto(altura: u32) -> (Vec<u8>, usize) {
        let lado = (altura / 10) as usize;
        let mut c = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        let _ = GetCursorInfo(&mut c);
        let tela = GetDC(None);
        let dc = CreateCompatibleDC(tela);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado as i32, biHeight: -(lado as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let antes = SelectObject(dc, dib);
        let (x, y) = (c.ptScreenPos.x - lado as i32 / 2, c.ptScreenPos.y - lado as i32 / 2);
        let _ = BitBlt(dc, 0, 0, lado as i32, lado as i32, tela, x, y, SRCCOPY | CAPTUREBLT);
        let mut i = ICONINFO::default();
        if GetIconInfo(HICON(c.hCursor.0), &mut i).is_ok() {
            let _ = DrawIconEx(dc, lado as i32 / 2 - i.xHotspot as i32, lado as i32 / 2 - i.yHotspot as i32, HICON(c.hCursor.0), 0, 0, 0, None, DI_NORMAL);
            let _ = DeleteObject(i.hbmMask);
            let _ = DeleteObject(i.hbmColor);
        }
        let v = std::slice::from_raw_parts(bits as *const u8, lado * lado * 4).to_vec();
        SelectObject(dc, antes);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(dc);
        ReleaseDC(None, tela);
        (v, lado)
    }

    /// `cargo test ponteiro_folha -- --ignored`: as formas e a onda numa imagem, para olhar.
    /// `FOLHA=caminho` diz onde.
    #[test]
    #[ignore = "gera uma imagem"]
    fn ponteiro_folha() {
        let (w, h) = (1500usize, 760usize);
        let mut tela = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let c = if y < h / 2 { [24, 23, 22] } else { [244, 244, 246] };
                tela[(y * w + x) * 3..][..3].copy_from_slice(&c);
            }
        }
        let mut por = |x: i32, y: i32, c: [f32; 3], a: f32| {
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                let p = &mut tela[(y as usize * w + x as usize) * 3..][..3];
                for i in 0..3 {
                    p[i] = (c[i] * a + p[i] as f32 * (1. - a)).round() as u8;
                }
            }
        };
        for (meio, tema) in [(0, BRASA), (380, [0.0, 0.44, 0.82])] {
            for (n, (f, _)) in FORMAS.iter().enumerate() {
                let i = desenhar(*f, altura_da_seta(2160), tema, false);
                for (k, p) in i.pontos.iter().enumerate() {
                    por(20 + n as i32 * 132 + (k % i.lado) as i32, meio + 10 + (k / i.lado) as i32, [p[0] as f32, p[1] as f32, p[2] as f32], p[3] as f32 / 255.);
                }
            }
            let lado = 176;
            let mut b = vec![0u8; lado * lado * 4];
            for (n, (botao, idade, anel_em, apertado)) in [(Botao::Esquerdo, 0.02, None, true), (Botao::Esquerdo, 0.2, None, true), (Botao::Esquerdo, 0.5, None, false), (Botao::Direito, 0.25, None, true), (Botao::Direito, 0.5, None, false), (Botao::Meio, 0.25, None, true), (Botao::Esquerdo, 1., Some(1.), true)].into_iter().enumerate() {
                desenhar_ondas(&mut b, lado, 2., &[Onda { botao, idade, centro: (0., 0.) }], anel_em, tema);
                let (ox, oy) = (20 + n as i32 * 205, meio + 170);
                // Na tela, o cursor do Windows fica por cima da janela da onda.
                for (k, p) in b.chunks_exact(4).enumerate() {
                    let a = p[3] as f32 / 255.;
                    if a > 0. {
                        por(ox + (k % lado) as i32, oy + (k / lado) as i32, [p[2] as f32 / a, p[1] as f32 / a, p[0] as f32 / a], a);
                    }
                }
                let i = desenhar(Forma::Seta, altura_da_seta(2160), tema, apertado);
                for (k, p) in i.pontos.iter().enumerate() {
                    por(ox + 88 - i.ponta.0 + (k % i.lado) as i32, oy + 88 - i.ponta.1 + (k / i.lado) as i32, [p[0] as f32, p[1] as f32, p[2] as f32], p[3] as f32 / 255.);
                }
            }
        }
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        ppm.extend(tela);
        std::fs::write(std::env::var("FOLHA").unwrap_or_else(|_| "ponteiro.ppm".into()), ppm).unwrap();
    }
}
