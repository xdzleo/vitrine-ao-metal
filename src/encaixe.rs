//! ARRUMAR AS JANELAS DOS OUTROS PROGRAMAS: encaixar em metade, quarto ou tela cheia, e
//! passar de um monitor para o outro, pelo direcional.
//!
//! SEM BRIGAR COM O WINDOWS: nada aqui vigia janela nem a empurra de volta. Cada gesto é um
//! pedido só, os mesmos que o próprio Windows faz (mover, maximizar, restaurar), dentro da
//! área que ele diz estar livre. Depois a janela é da pessoa: arrastar, Win+seta e o resto
//! continuam como sempre.
//!
//! NUMA THREAD PRÓPRIA: mover janela de outro programa espera esse programa responder. Um
//! app travado seguraria a Tungsten inteira. A barra reservada (`Reservar`) vai pela mesma
//! fila, porque quem responde é o Explorer.
//!
//! A BORDA INVISÍVEL: a janela do Windows 10/11 tem uns 7 px de cada lado que não se veem.
//! Encaixada pelo retângulo cru, sobra uma fresta entre duas metades. A conta é feita com a
//! moldura que se vê, e a borda é posta para fora. Ela muda com a escala do monitor, então é
//! medida de novo já na tela de destino.
use crate::input::Direction;
use std::sync::{mpsc, Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lugar {
    Livre,
    Cheia,
    Esquerda,
    Direita,
    CimaEsquerda,
    CimaDireita,
    BaixoEsquerda,
    BaixoDireita,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passo {
    /// Outro lugar na mesma tela.
    Aqui(Lugar),
    /// A tela vizinha nessa direção, neste lugar dela. Sem vizinha, a janela fica.
    Vizinha(Lugar),
}

/// O que o direcional faz com uma janela que está em `de`.
pub fn passo(de: Lugar, para: Direction) -> Passo {
    use Lugar::*;
    use Passo::*;
    match (para, de) {
        (Direction::Left, Livre | Cheia | Direita) => Aqui(Esquerda),
        (Direction::Left, CimaDireita) => Aqui(CimaEsquerda),
        (Direction::Left, BaixoDireita) => Aqui(BaixoEsquerda),
        (Direction::Left, Esquerda) => Vizinha(Direita),
        (Direction::Left, CimaEsquerda) => Vizinha(CimaDireita),
        (Direction::Left, BaixoEsquerda) => Vizinha(BaixoDireita),
        (Direction::Right, Livre | Cheia | Esquerda) => Aqui(Direita),
        (Direction::Right, CimaEsquerda) => Aqui(CimaDireita),
        (Direction::Right, BaixoEsquerda) => Aqui(BaixoDireita),
        (Direction::Right, Direita) => Vizinha(Esquerda),
        (Direction::Right, CimaDireita) => Vizinha(CimaEsquerda),
        (Direction::Right, BaixoDireita) => Vizinha(BaixoEsquerda),
        (Direction::Up, Livre | CimaEsquerda | CimaDireita) => Aqui(Cheia),
        (Direction::Up, Esquerda) => Aqui(CimaEsquerda),
        (Direction::Up, Direita) => Aqui(CimaDireita),
        (Direction::Up, BaixoEsquerda) => Aqui(Esquerda),
        (Direction::Up, BaixoDireita) => Aqui(Direita),
        (Direction::Up, Cheia) => Vizinha(Cheia),
        (Direction::Down, Cheia) => Aqui(Livre),
        (Direction::Down, Esquerda) => Aqui(BaixoEsquerda),
        (Direction::Down, Direita) => Aqui(BaixoDireita),
        (Direction::Down, CimaEsquerda) => Aqui(Esquerda),
        (Direction::Down, CimaDireita) => Aqui(Direita),
        (Direction::Down, BaixoEsquerda) => Vizinha(CimaEsquerda),
        (Direction::Down, BaixoDireita) => Vizinha(CimaDireita),
        (Direction::Down, Livre) => Vizinha(Livre),
    }
}

/// O pedaço da área livre `t` que o lugar ocupa. As metades somam a área inteira, sem
/// perder o pixel do meio numa largura ímpar.
pub fn retangulo(t: RECT, lugar: Lugar) -> RECT {
    let (mx, my) = (t.left + (t.right - t.left) / 2, t.top + (t.bottom - t.top) / 2);
    let (mut r, esq, dir, cima, baixo) = (
        t,
        matches!(lugar, Lugar::Esquerda | Lugar::CimaEsquerda | Lugar::BaixoEsquerda),
        matches!(lugar, Lugar::Direita | Lugar::CimaDireita | Lugar::BaixoDireita),
        matches!(lugar, Lugar::CimaEsquerda | Lugar::CimaDireita),
        matches!(lugar, Lugar::BaixoEsquerda | Lugar::BaixoDireita),
    );
    if esq { r.right = mx }
    if dir { r.left = mx }
    if cima { r.bottom = my }
    if baixo { r.top = my }
    r
}

/// Em que lugar está uma janela cuja moldura visível é `r` (com a folga de um encaixe feito
/// pelo próprio Windows, que arredonda diferente).
pub fn lugar_de(r: RECT, t: RECT) -> Lugar {
    use Lugar::*;
    let perto = |a: RECT| (a.left - r.left).abs() <= 3 && (a.top - r.top).abs() <= 3 && (a.right - r.right).abs() <= 3 && (a.bottom - r.bottom).abs() <= 3;
    [Cheia, Esquerda, Direita, CimaEsquerda, CimaDireita, BaixoEsquerda, BaixoDireita].into_iter().find(|l| perto(retangulo(t, *l))).unwrap_or(Livre)
}

/// A tela vizinha nessa direção: a mais perto das que estão desse lado, com preferência
/// pelas que ficam na mesma altura (ou na mesma coluna).
pub fn vizinha(telas: &[RECT], de: usize, para: Direction) -> Option<usize> {
    let a = *telas.get(de)?;
    telas
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != de)
        .filter_map(|(i, b)| {
            let (distancia, desvio) = match para {
                Direction::Left => (a.left - b.right, (a.top.max(b.top) - a.bottom.min(b.bottom)).max(0)),
                Direction::Right => (b.left - a.right, (a.top.max(b.top) - a.bottom.min(b.bottom)).max(0)),
                Direction::Up => (a.top - b.bottom, (a.left.max(b.left) - a.right.min(b.right)).max(0)),
                Direction::Down => (b.top - a.bottom, (a.left.max(b.left) - a.right.min(b.right)).max(0)),
            };
            (distancia >= 0).then_some((desvio, distancia, i))
        })
        .min()
        .map(|v| v.2)
}

/// Uma janela solta, levada da área livre `de` para a `para`: na mesma posição relativa, do
/// mesmo tamanho aos olhos (`escala`: a escala da nova sobre a da antiga), sempre inteira.
pub fn solta_em(r: RECT, de: RECT, para: RECT, escala: f32) -> RECT {
    let (lw, lh) = (r.right - r.left, r.bottom - r.top);
    let w = ((lw as f32 * escala).round() as i32).clamp(1, (para.right - para.left).max(1));
    let h = ((lh as f32 * escala).round() as i32).clamp(1, (para.bottom - para.top).max(1));
    let fracao = |pos: i32, sobra: i32| if sobra > 0 { (pos as f32 / sobra as f32).clamp(0., 1.) } else { 0.5 };
    let fx = fracao(r.left - de.left, (de.right - de.left) - lw);
    let fy = fracao(r.top - de.top, (de.bottom - de.top) - lh);
    let left = para.left + ((para.right - para.left - w) as f32 * fx).round() as i32;
    let top = para.top + ((para.bottom - para.top - h) as f32 * fy).round() as i32;
    RECT { left, top, right: left + w, bottom: top + h }
}

/// Uma tela ligada agora.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tela {
    pub alca: isize,
    pub tudo: RECT,
    /// A área sem as barras.
    pub livre: RECT,
}
impl Tela {
    pub fn monitor(&self) -> HMONITOR {
        HMONITOR(self.alca as *mut _)
    }
}

/// As telas ligadas, da esquerda para a direita (e de cima para baixo): a ordem em que a
/// pessoa as conta olhando para a mesa.
pub fn telas() -> Vec<Tela> {
    unsafe extern "system" fn junta(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut info).as_bool() {
            (*(l.0 as *mut Vec<Tela>)).push(Tela { alca: m.0 as isize, tudo: info.rcMonitor, livre: info.rcWork });
        }
        true.into()
    }
    let mut v: Vec<Tela> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(junta), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|t| (t.tudo.left, t.tudo.top));
    v
}

enum Pedido {
    /// Começa a arrumar: guarda como a janela está e a mostra por cima, sem dar o foco.
    Comecar(isize),
    Andar(Direction),
    /// A próxima tela (+1) ou a anterior (-1), dando a volta.
    Tela(i32),
    Desfazer,
    /// A outra metade da tela para outra janela; de novo, a seguinte da lista.
    Dividir,
    /// Uma janela qualquer para esta tela, sem mexer no que está sendo arrumado.
    Levar { janela: isize, tela: isize, cursor: bool },
    /// A janela para a próxima tela.
    Adiante(isize),
    /// Todas as janelas para esta tela; de novo, cada uma volta para a dela.
    Juntar(isize),
    /// A janela nova, com o controle na mão: para esta tela, maximizada.
    Assumir { janela: isize, tela: isize, frente: bool },
    /// Uma olhada nas telas e nas janelas (ver `memoria_telas`).
    Lembrar,
    Reservar { barra: isize, faixa: RECT },
    Devolver(isize),
    Aviso(mpsc::Sender<()>),
}

static FILA: OnceLock<Mutex<mpsc::Sender<Pedido>>> = OnceLock::new();

fn pedir(p: Pedido) {
    let fila = FILA.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("tungsten-encaixe".into()).spawn(move || unsafe { trabalhar(rx) });
        Mutex::new(tx)
    });
    let _ = fila.lock().unwrap_or_else(|e| e.into_inner()).send(p);
}

pub fn comecar(janela: usize) {
    pedir(Pedido::Comecar(janela as isize));
}
pub fn andar(d: Direction) {
    pedir(Pedido::Andar(d));
}
pub fn outra_tela(passo: i32) {
    pedir(Pedido::Tela(passo));
}
/// CONTROLE TOTAL DAS JANELAS (Configurações > Tela): do sofá, janela pequena num canto não
/// serve. Com o controle em uso, a janela nova nasce maximizada; a frente é tomada mesmo que
/// o Windows recuse; e o segundo X na barra mata o programa. Com mouse e teclado, nada disso.
pub static AGRESSIVO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// A tela onde o app que o controle abriu deve nascer, e até quando isso vale.
static DESTINO: Mutex<Option<(isize, std::time::Instant)>> = Mutex::new(None);

/// Uma janela nova apareceu com o controle em uso (uma vez por janela).
pub fn assumir(janela: usize) {
    let destino = DESTINO.lock().unwrap_or_else(|e| e.into_inner()).filter(|(_, ate)| std::time::Instant::now() < *ate).map(|d| d.0);
    let tela = destino.unwrap_or_else(|| unsafe {
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST).0 as isize
    });
    pedir(Pedido::Assumir { janela: janela as isize, tela, frente: destino.is_some() });
}

static LEMBRANDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Chamada de vez em quando pelo laço: devolve à tela que voltou as janelas que eram dela.
/// Com um pedido ainda na fila (um app que não responde), não empilha outro.
pub fn lembrar() {
    if !LEMBRANDO.swap(true, std::sync::atomic::Ordering::AcqRel) {
        pedir(Pedido::Lembrar);
    }
}
pub fn dividir() {
    pedir(Pedido::Dividir);
}
pub fn adiante(janela: usize) {
    pedir(Pedido::Adiante(janela as isize));
}
pub fn juntar(tela: isize) {
    pedir(Pedido::Juntar(tela));
}

/// Há janelas juntadas numa tela, que o próximo pedido devolve?
pub static JUNTOU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// O cursor vai para o meio da janela, se está em outra tela: com o analógico, atravessar
/// duas telas até o app que acabou de vir para a frente é longo.
pub unsafe fn cursor_junto(janela: usize) {
    let h = HWND(janela as *mut _);
    let mut c = POINT::default();
    let Some((_, v)) = molduras(h) else { return };
    let m = crate::monitors::of_window(h);
    if GetCursorPos(&mut c).is_err() || MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST) == m {
        return;
    }
    let Some(t) = crate::monitors::rect_of(m) else { return };
    let x = ((v.left + v.right) / 2).clamp(t.left, t.right - 1);
    let y = ((v.top + v.bottom) / 2).clamp(t.top, t.bottom - 1);
    crate::mouse_controle::mover_para(x, y);
}

/// O APP ABERTO PELA BARRA NASCE NA TELA DELA. O Windows abre cada programa onde ele estava
/// da última vez, e quem abriu pelo controle, olhando a TV, via nada acontecer. As janelas
/// novas do programa vêm para a tela uma vez cada (a de abertura e a de verdade); depois
/// disso, nenhuma é tocada. `exe` vazio (app da Loja): só a primeira janela que aparecer.
pub fn nascer_em(exe: String, tela: isize, cursor: bool) {
    use std::time::{Duration, Instant};
    *DESTINO.lock().unwrap_or_else(|e| e.into_inner()) = cursor.then(|| (tela, Instant::now() + Duration::from_secs(20)));
    if telas().len() < 2 {
        return;
    }
    let havia: std::collections::HashSet<usize> = unsafe { crate::alternar::listar(HWND::default()) }.iter().map(|j| j.hwnd).collect();
    let _ = std::thread::Builder::new().name("tungsten-nascer".into()).spawn(move || {
        let mut vistas = havia;
        let mut fim = Instant::now() + Duration::from_secs(20);
        let mut achou = false;
        while Instant::now() < fim {
            std::thread::sleep(Duration::from_millis(80));
            for j in unsafe { crate::alternar::listar(HWND::default()) } {
                if vistas.contains(&j.hwnd) || !do_programa(&j.icone, &exe) {
                    continue;
                }
                vistas.insert(j.hwnd);
                pedir(Pedido::Levar { janela: j.hwnd as isize, tela, cursor });
                if exe.is_empty() {
                    return;
                }
                if !achou {
                    achou = true;
                    fim = Instant::now() + Duration::from_secs(6);
                }
            }
        }
    });
}

/// A janela (pela chave do ícone, que traz o executável) é do programa aberto?
fn do_programa(icone: &str, exe: &str) -> bool {
    exe.is_empty() || icone.strip_prefix("app-icone:").is_some_and(|e| e == exe)
}

/// A outra metade. Janela em quarto conta pelo lado; solta ou maximizada vai para a esquerda.
pub fn metades(de: Lugar) -> (Lugar, Lugar) {
    match de {
        Lugar::Direita | Lugar::CimaDireita | Lugar::BaixoDireita => (Lugar::Direita, Lugar::Esquerda),
        _ => (Lugar::Esquerda, Lugar::Direita),
    }
}

/// A próxima da lista depois de `atual`, dando a volta.
fn seguinte(lista: &[usize], atual: Option<usize>) -> Option<usize> {
    let i = atual.and_then(|a| lista.iter().position(|h| *h == a)).map_or(0, |i| (i + 1) % lista.len());
    lista.get(i).copied()
}
pub fn desfazer() {
    pedir(Pedido::Desfazer);
}
/// Reserva a faixa da barra como a do Windows faz (appbar): janela maximizada para em cima
/// dela. Só para tela onde o Windows não tem barra.
pub fn reservar(barra: HWND, faixa: RECT) {
    pedir(Pedido::Reservar { barra: barra.0 as isize, faixa });
}
pub fn devolver(barra: HWND) {
    pedir(Pedido::Devolver(barra.0 as isize));
}
/// Espera a fila esvaziar, com limite: a Tungsten está fechando, e a faixa reservada tem de
/// ser devolvida antes, mas um Explorer travado não segura a saída.
pub fn esperar(limite: std::time::Duration) {
    if FILA.get().is_none() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    pedir(Pedido::Aviso(tx));
    let _ = rx.recv_timeout(limite);
}

/// A janela sendo arrumada.
struct Arrumando {
    h: HWND,
    antes: WINDOWPLACEMENT,
    /// O último lugar pedido. A janela com tamanho mínimo (ou fixo) não cabe no lugar, e
    /// medida ela pareceria solta: o próximo passo sairia errado.
    lugar: Option<Lugar>,
    /// A janela posta na outra metade, e como ela estava.
    par: Option<(HWND, WINDOWPLACEMENT)>,
}

unsafe fn como_esta(h: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    GetWindowPlacement(h, &mut p).ok().map(|_| p)
}

unsafe fn voltar_para(h: HWND, mut p: WINDOWPLACEMENT) {
    if !responde(h) {
        return;
    }
    p.showCmd = match SHOW_WINDOW_CMD(p.showCmd as i32) {
        SW_SHOWMINIMIZED => SW_SHOWMINNOACTIVE.0 as u32,
        SW_SHOWMAXIMIZED => SW_SHOWMAXIMIZED.0 as u32,
        _ => SW_SHOWNOACTIVATE.0 as u32,
    };
    // Duas vezes: a primeira pode trocar a escala da janela no caminho.
    let _ = SetWindowPlacement(h, &p);
    let _ = SetWindowPlacement(h, &p);
}

/// Leva uma janela para a tela, no mesmo lugar que ocupa na dela. Diz se ela andou.
unsafe fn levar(h: HWND, para: isize) -> bool {
    let telas = telas();
    let de = onde(&telas, h);
    let Some(destino) = telas.iter().find(|t| t.alca == para) else { return false };
    if !responde(h) || telas[de].alca == para {
        return false;
    }
    let Some(antes) = como_esta(h) else { return false };
    let mut a = Arrumando { h, antes, lugar: None, par: None };
    let lugar = medir(h, &telas[de]);
    mudar_de_tela(&mut a, &telas[de], destino, lugar);
    true
}

unsafe fn dividir_a_tela(a: &mut Arrumando) {
    let telas = telas();
    let i = onde(&telas, a.h);
    let Some(t) = telas.get(i) else { return };
    if tela_cheia(a.h, t) {
        return;
    }
    // Primeiro as desta tela, depois as das outras, por fim as minimizadas; jogo em tela
    // cheia não entra.
    let mut lista: Vec<(bool, bool, usize)> = crate::alternar::listar(HWND::default())
        .iter()
        .map(|j| j.hwnd)
        .filter(|j| *j != a.h.0 as usize)
        .filter_map(|j| {
            let h = HWND(j as *mut _);
            let dela = onde(&telas, h);
            (responde(h) && !tela_cheia(h, &telas[dela])).then(|| (IsIconic(h).as_bool(), dela != i, j))
        })
        .collect();
    let atual = a.par.take();
    if let Some((h, antes)) = atual {
        // A anterior volta para onde estava; a ordem da lista não pode depender de ela ter
        // vindo para cima, senão só duas janelas se alternariam.
        voltar_para(h, antes);
        lista.sort_by_key(|l| l.2);
    } else {
        lista.sort_by_key(|l| (l.0, l.1));
    }
    let lista: Vec<usize> = lista.into_iter().map(|l| l.2).collect();
    let Some(outra) = seguinte(&lista, atual.map(|(h, _)| h.0 as usize)) else { return };
    let (minha, dela) = metades(a.lugar.unwrap_or_else(|| medir(a.h, t)));
    if a.lugar != Some(minha) {
        colocar(a, t, minha);
    }
    let outra = HWND(outra as *mut _);
    let Some(antes) = como_esta(outra) else { return };
    let _ = SetWindowPos(outra, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    let mut par = Arrumando { h: outra, antes, lugar: None, par: None };
    soltar_do_maximo(outra);
    let de = onde(&telas, outra);
    if de != i {
        mudar_de_tela(&mut par, &telas[de], t, dela);
    } else {
        colocar(&mut par, t, dela);
    }
    a.par = Some((outra, antes));
}

unsafe fn trabalhar(rx: mpsc::Receiver<Pedido>) {
    let mut agora: Option<Arrumando> = None;
    let mut reservadas: Vec<isize> = Vec::new();
    let mut juntadas: Vec<(HWND, isize, WINDOWPLACEMENT)> = Vec::new();
    let mut memoria = crate::memoria_telas::Memoria::default();
    let mut nomes: Nomes = (Vec::new(), Default::default());
    while let Ok(p) = rx.recv() {
        match p {
            Pedido::Lembrar => {
                LEMBRANDO.store(false, std::sync::atomic::Ordering::Release);
                lembrar_agora(&mut memoria, &mut nomes);
                continue; // nada mudou para a tela: não acorda o laço
            }
            Pedido::Comecar(h) => {
                let h = HWND(h as *mut _);
                agora = None;
                if !responde(h) {
                    continue;
                }
                let Some(antes) = como_esta(h) else { continue };
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                agora = Some(Arrumando { h, antes, lugar: None, par: None });
            }
            Pedido::Andar(d) => {
                if let Some(a) = agora.as_mut().filter(|a| responde(a.h)) {
                    andar_um(a, d);
                }
            }
            Pedido::Tela(n) => {
                if let Some(a) = agora.as_mut().filter(|a| responde(a.h)) {
                    let telas = telas();
                    let de = onde(&telas, a.h);
                    if telas.len() > 1 {
                        let para = (de as i32 + n).rem_euclid(telas.len() as i32) as usize;
                        let lugar = a.lugar.unwrap_or_else(|| medir(a.h, &telas[de]));
                        mudar_de_tela(a, &telas[de], &telas[para], lugar);
                    }
                }
            }
            Pedido::Desfazer => {
                if let Some(a) = agora.take() {
                    if let Some((h, antes)) = a.par {
                        voltar_para(h, antes);
                    }
                    voltar_para(a.h, a.antes);
                }
            }
            Pedido::Dividir => {
                if let Some(a) = agora.as_mut().filter(|a| responde(a.h)) {
                    dividir_a_tela(a);
                }
            }
            Pedido::Levar { janela, tela, cursor } => {
                let h = HWND(janela as *mut _);
                levar(h, tela);
                if cursor {
                    cursor_junto(janela as usize);
                }
            }
            Pedido::Assumir { janela, tela, frente } => {
                let h = HWND(janela as *mut _);
                if responde(h) {
                    levar(h, tela);
                    let telas = telas();
                    let estilo = GetWindowLongW(h, GWL_STYLE) as u32;
                    // Aviso, instalador e janela de abertura têm tamanho fixo: só mudam de tela.
                    if estilo & WS_MAXIMIZEBOX.0 != 0 && estilo & WS_THICKFRAME.0 != 0 && !IsIconic(h).as_bool() && !telas.get(onde(&telas, h)).is_some_and(|t| tela_cheia(h, t)) && !IsZoomed(h).as_bool() {
                        let mut r = 0usize;
                        let _ = SendMessageTimeoutW(h, WM_SYSCOMMAND, WPARAM(SC_MAXIMIZE as usize), LPARAM(0), SMTO_ABORTIFHUNG, 800, Some(&mut r));
                    }
                    if frente {
                        SwitchToThisWindow(h, true);
                    }
                }
            }
            Pedido::Adiante(janela) => {
                let h = HWND(janela as *mut _);
                let telas = telas();
                if telas.len() > 1 && IsWindow(h).as_bool() {
                    levar(h, telas[(onde(&telas, h) + 1) % telas.len()].alca);
                }
            }
            Pedido::Juntar(tela) => {
                if juntadas.is_empty() {
                    let telas = telas();
                    // De baixo para cima não importa: ninguém muda de ordem, só de tela.
                    for j in crate::alternar::listar(HWND::default()) {
                        let h = HWND(j.hwnd as *mut _);
                        // Sem tela lida (no meio de uma troca de monitores), nada se move: o
                        // índice cru derrubaria a Tungsten inteira (panic = abort).
                        if !responde(h) || IsIconic(h).as_bool() || telas.get(onde(&telas, h)).map_or(true, |t| tela_cheia(h, t)) {
                            continue;
                        }
                        if let Some(antes) = como_esta(h) {
                            if levar(h, tela) {
                                juntadas.push((h, tela, antes));
                            }
                        }
                    }
                } else {
                    for (h, tela, antes) in juntadas.drain(..) {
                        // A que a pessoa já levou para outro lugar fica onde ela pôs.
                        if IsWindow(h).as_bool() && crate::monitors::of_window(h).0 as isize == tela {
                            voltar_para(h, antes);
                        }
                    }
                }
                JUNTOU.store(!juntadas.is_empty(), std::sync::atomic::Ordering::Release);
            }
            Pedido::Reservar { barra, faixa } => {
                let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: HWND(barra as *mut _), uEdge: ABE_BOTTOM, rc: faixa, ..Default::default() };
                // De novo do zero: o Explorer pode ter reiniciado e esquecido dela.
                SHAppBarMessage(ABM_REMOVE, &mut d);
                if IsWindow(d.hWnd).as_bool() && SHAppBarMessage(ABM_NEW, &mut d) != 0 {
                    d.uEdge = ABE_BOTTOM;
                    d.rc = faixa;
                    SHAppBarMessage(ABM_SETPOS, &mut d);
                    if !reservadas.contains(&barra) {
                        reservadas.push(barra);
                    }
                }
            }
            Pedido::Devolver(barra) => {
                if let Some(i) = reservadas.iter().position(|b| *b == barra) {
                    reservadas.swap_remove(i);
                    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: HWND(barra as *mut _), ..Default::default() };
                    SHAppBarMessage(ABM_REMOVE, &mut d);
                }
            }
            Pedido::Aviso(tx) => {
                let _ = tx.send(());
            }
        }
        crate::wake::notify();
    }
}

/// As telas da última leitura e o aparelho de cada uma. O nome custa uma consulta ao driver:
/// só é lido de novo quando o arranjo muda.
type Nomes = (Vec<(isize, RECT)>, std::collections::HashMap<isize, String>);

unsafe fn lembrar_agora(memoria: &mut crate::memoria_telas::Memoria, nomes: &mut Nomes) {
    let telas = telas();
    let arranjo: Vec<_> = telas.iter().map(|t| (t.alca, t.tudo)).collect();
    if arranjo != nomes.0 {
        let lista = crate::monitors::list();
        let achadas: std::collections::HashMap<isize, String> =
            telas.iter().filter_map(|t| lista.iter().find(|m| m.rect == t.tudo && !m.id.is_empty()).map(|m| (t.alca, m.id.clone()))).collect();
        // No meio da troca as duas leituras não batem: fica para a próxima olhada.
        if achadas.len() != telas.len() {
            return;
        }
        *nomes = (arranjo, achadas);
    }
    let janelas: Vec<crate::memoria_telas::Janela> = crate::alternar::listar(HWND::default())
        .iter()
        .filter_map(|j| {
            let h = HWND(j.hwnd as *mut _);
            let t = &telas.get(onde(&telas, h))?;
            if tela_cheia(h, t) {
                return None;
            }
            let p = como_esta(h)?;
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let r = p.rcNormalPosition;
            Some(crate::memoria_telas::Janela { h: j.hwnd, pid, tela: nomes.1.get(&t.alca)?.clone(), posicao: [r.left, r.top, r.right, r.bottom, p.showCmd as i32] })
        })
        .collect();
    let ids: Vec<String> = nomes.1.values().cloned().collect();
    for v in memoria.olhar(std::time::Instant::now(), &ids, &janelas) {
        let h = HWND(v.h as *mut _);
        let (Some(mut p), Some(alca)) = (como_esta(h), nomes.1.iter().find(|(_, id)| **id == v.tela).map(|(a, _)| *a)) else { continue };
        let [left, top, right, bottom, estado] = v.posicao;
        p.rcNormalPosition = RECT { left, top, right, bottom };
        p.showCmd = estado as u32;
        voltar_para(h, p);
        // A tela voltou em outro ponto do arranjo: a posição antiga cai fora dela.
        // Minimizada não: levá-la a abriria sozinha.
        if !IsIconic(h).as_bool() {
            levar(h, alca);
        }
    }
}

unsafe fn responde(h: HWND) -> bool {
    IsWindow(h).as_bool() && !IsHungAppWindow(h).as_bool()
}

unsafe fn onde(telas: &[Tela], h: HWND) -> usize {
    let m = crate::monitors::of_window(h).0 as isize;
    telas.iter().position(|t| t.alca == m).unwrap_or(0)
}

/// O retângulo da janela e o da moldura que se vê.
unsafe fn molduras(h: HWND) -> Option<(RECT, RECT)> {
    let (mut cru, mut visto) = (RECT::default(), RECT::default());
    GetWindowRect(h, &mut cru).ok()?;
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut visto as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
        visto = cru;
    }
    Some((cru, visto))
}

unsafe fn medir(h: HWND, t: &Tela) -> Lugar {
    if IsZoomed(h).as_bool() {
        return Lugar::Cheia;
    }
    molduras(h).map_or(Lugar::Livre, |(_, v)| lugar_de(v, t.livre))
}

/// Jogo ou vídeo em tela cheia: não se encaixa (sairia da tela cheia com a janela torta).
unsafe fn tela_cheia(h: HWND, t: &Tela) -> bool {
    let mut r = RECT::default();
    !IsZoomed(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && crate::monitors::covers(r, crate::monitors::client_on_screen(h), t.tudo)
}

unsafe fn andar_um(a: &mut Arrumando, d: Direction) {
    let telas = telas();
    let i = onde(&telas, a.h);
    let Some(t) = telas.get(i) else { return };
    if tela_cheia(a.h, t) {
        return;
    }
    match passo(a.lugar.unwrap_or_else(|| medir(a.h, t)), d) {
        Passo::Aqui(l) => colocar(a, t, l),
        Passo::Vizinha(l) => {
            let rs: Vec<RECT> = telas.iter().map(|t| t.tudo).collect();
            if let Some(v) = vizinha(&rs, i, d) {
                mudar_de_tela(a, t, &telas[v], l);
            }
        }
    }
}

unsafe fn escala(t: &Tela) -> f32 {
    let (mut x, mut y) = (96u32, 96u32);
    let _ = GetDpiForMonitor(t.monitor(), MDT_EFFECTIVE_DPI, &mut x, &mut y);
    x.max(48) as f32 / 96.
}

unsafe fn mudar_de_tela(a: &mut Arrumando, de: &Tela, para: &Tela, lugar: Lugar) {
    if tela_cheia(a.h, de) {
        // A regra dos jogos: sem bordas anda e cobre a tela nova; exclusiva fica.
        let _ = crate::monitors::levar_jogo(a.h, para.monitor());
        return;
    }
    soltar_do_maximo(a.h);
    if let Some((_, visto)) = molduras(a.h) {
        por(a.h, solta_em(visto, de.livre, para.livre, escala(para) / escala(de)));
    }
    if lugar == Lugar::Livre {
        a.lugar = Some(Lugar::Livre);
    } else {
        colocar(a, para, lugar);
    }
}

unsafe fn soltar_do_maximo(h: HWND) {
    if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
}

unsafe fn colocar(a: &mut Arrumando, t: &Tela, lugar: Lugar) {
    match lugar {
        Lugar::Livre => soltar_do_maximo(a.h),
        Lugar::Cheia => {
            // Pelo comando do menu da janela: quem maximiza é o próprio programa, e o foco
            // não sai da barra. Janela sem o botão de maximizar fica como está.
            if GetWindowLongW(a.h, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 {
                return;
            }
            let mut r = 0usize;
            let _ = SendMessageTimeoutW(a.h, WM_SYSCOMMAND, WPARAM(SC_MAXIMIZE as usize), LPARAM(0), SMTO_ABORTIFHUNG, 800, Some(&mut r));
        }
        _ => {
            soltar_do_maximo(a.h);
            let mut alvo = retangulo(t.livre, lugar);
            if GetWindowLongW(a.h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 {
                // Tamanho fixo: no meio do lugar, sem esticar.
                if let Some((_, v)) = molduras(a.h) {
                    let (w, h) = (v.right - v.left, v.bottom - v.top);
                    let left = alvo.left + ((alvo.right - alvo.left - w) / 2).max(0);
                    let top = alvo.top + ((alvo.bottom - alvo.top - h) / 2).max(0);
                    alvo = RECT { left, top, right: left + w, bottom: top + h };
                }
            }
            por(a.h, alvo);
        }
    }
    a.lugar = Some(lugar);
}

/// Põe a moldura VISÍVEL da janela em `alvo`. Em até duas vezes: ao entrar numa tela de
/// outra escala a borda invisível muda de tamanho, e o programa pode se redimensionar.
unsafe fn por(h: HWND, alvo: RECT) {
    for _ in 0..2 {
        let Some((cru, visto)) = molduras(h) else { return };
        if visto == alvo {
            return;
        }
        let r = com_borda(alvo, cru, visto);
        let _ = SetWindowPos(h, HWND::default(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}

/// O retângulo a pedir para que a parte visível fique em `alvo`.
pub fn com_borda(alvo: RECT, cru: RECT, visto: RECT) -> RECT {
    RECT {
        left: alvo.left - (visto.left - cru.left),
        top: alvo.top - (visto.top - cru.top),
        right: alvo.right + (cru.right - visto.right),
        bottom: alvo.bottom + (cru.bottom - visto.bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn metades_e_quartos_cobrem_a_area_sem_fresta() {
        let t = r(-1921, 0, 0, 1041);
        let (e, d) = (retangulo(t, Lugar::Esquerda), retangulo(t, Lugar::Direita));
        assert_eq!((e.left, e.right, d.right), (t.left, d.left, t.right));
        let (c, b) = (retangulo(t, Lugar::CimaEsquerda), retangulo(t, Lugar::BaixoEsquerda));
        assert_eq!((c.top, c.bottom, b.bottom), (t.top, b.top, t.bottom));
        for l in [Lugar::Cheia, Lugar::Esquerda, Lugar::Direita, Lugar::CimaEsquerda, Lugar::CimaDireita, Lugar::BaixoEsquerda, Lugar::BaixoDireita] {
            assert_eq!(lugar_de(retangulo(t, l), t), l);
        }
        assert_eq!(lugar_de(r(-1500, 100, -700, 800), t), Lugar::Livre);
    }

    #[test]
    fn a_direita_repetida_atravessa_para_a_outra_tela() {
        assert_eq!(passo(Lugar::Livre, Direction::Right), Passo::Aqui(Lugar::Direita));
        assert_eq!(passo(Lugar::Direita, Direction::Right), Passo::Vizinha(Lugar::Esquerda));
        assert_eq!(passo(Lugar::Esquerda, Direction::Right), Passo::Aqui(Lugar::Direita));
        // Ida e volta no mesmo lugar.
        assert_eq!(passo(Lugar::Esquerda, Direction::Left), Passo::Vizinha(Lugar::Direita));
        assert_eq!(passo(Lugar::Cheia, Direction::Down), Passo::Aqui(Lugar::Livre));
    }

    #[test]
    fn a_vizinha_certa_com_telas_de_tamanhos_e_alturas_diferentes() {
        // Uma TV à esquerda, o monitor no meio, outro à direita e um em cima.
        let t = [r(-3840, -500, 0, 1660), r(0, 0, 2560, 1440), r(2560, 200, 4480, 1280), r(300, -1080, 2220, 0)];
        assert_eq!(vizinha(&t, 1, Direction::Left), Some(0));
        assert_eq!(vizinha(&t, 1, Direction::Right), Some(2));
        assert_eq!(vizinha(&t, 1, Direction::Up), Some(3));
        assert_eq!(vizinha(&t, 1, Direction::Down), None);
        assert_eq!(vizinha(&t, 0, Direction::Right), Some(1), "a mais perto, não a última");
        assert_eq!(vizinha(&t, 0, Direction::Left), None);
        assert_eq!(vizinha(&t[..1], 0, Direction::Right), None);
    }

    #[test]
    fn solta_vai_proporcional_e_cabe_inteira() {
        let (de, para) = (r(0, 0, 2560, 1392), r(2560, 0, 6400, 2064));
        let v = solta_em(r(0, 0, 1280, 696), de, para, 1.5);
        assert_eq!(v, r(2560, 0, 4480, 1044), "no canto continua no canto, do mesmo tamanho aos olhos");
        let v = solta_em(r(640, 348, 1920, 1044), de, para, 1.5);
        assert_eq!((v.left - para.left, para.right - v.right), (960, 960), "no meio continua no meio");
        let v = solta_em(r(0, 0, 2400, 1300), de, r(-1280, 0, 0, 680), 1.);
        assert_eq!(v, r(-1280, 0, 0, 680), "maior que a tela nova é cortada a ela");
    }

    #[test]
    fn dividir_usa_a_metade_que_sobra_e_passa_por_todas() {
        assert_eq!(metades(Lugar::Cheia), (Lugar::Esquerda, Lugar::Direita));
        assert_eq!(metades(Lugar::BaixoDireita), (Lugar::Direita, Lugar::Esquerda));
        assert_eq!(seguinte(&[3, 5, 8], None), Some(3));
        assert_eq!(seguinte(&[3, 5, 8], Some(5)), Some(8));
        assert_eq!(seguinte(&[3, 5, 8], Some(8)), Some(3));
        assert_eq!(seguinte(&[3, 5], Some(99)), Some(3), "a anterior fechou");
        assert_eq!(seguinte(&[], Some(1)), None);
    }

    #[test]
    fn so_as_janelas_do_programa_aberto_mudam_de_tela() {
        assert!(do_programa("app-icone:c:\\ff\\firefox.exe", "c:\\ff\\firefox.exe"));
        assert!(!do_programa("app-icone:c:\\d\\discord.exe", "c:\\ff\\firefox.exe"));
        assert!(!do_programa("", "c:\\ff\\firefox.exe"));
        assert!(do_programa("", ""));
    }

    #[test]
    fn a_borda_invisivel_vai_para_fora() {
        let v = com_borda(r(0, 0, 1280, 1392), r(100, 100, 914, 707), r(107, 100, 907, 700));
        assert_eq!(v, r(-7, 0, 1287, 1399));
    }

    /// O caminho inteiro numa janela de verdade, transparente e sem foco (ninguém a vê):
    /// metade, quarto, metade, maximizada, solta, e o desfazer. `-- --ignored encaixe_de_verdade --nocapture`.
    #[test]
    #[ignore = "cria uma janela transparente"]
    fn encaixe_de_verdade() {
        use windows::core::w;
        use windows::Win32::UI::HiDpi::*;
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            DefWindowProcW(h, m, w, l)
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("tungsten-teste-encaixe"), ..Default::default() });
            let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("tungsten-teste-encaixe"), w!("teste"), WS_OVERLAPPEDWINDOW, 300, 200, 900, 600, None, None, None, None).unwrap();
            SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).unwrap();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let bombear = || {
                let fim = std::time::Instant::now() + std::time::Duration::from_millis(400);
                while std::time::Instant::now() < fim {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            bombear();
            let frente = GetForegroundWindow();
            let antes = molduras(h).unwrap();
            let t = telas()[onde(&telas(), h)];
            comecar(h.0 as usize);
            let mut saiu = Vec::new();
            for (d, quero) in [(Direction::Left, Lugar::Esquerda), (Direction::Up, Lugar::CimaEsquerda), (Direction::Right, Lugar::CimaDireita), (Direction::Down, Lugar::Direita)] {
                andar(d);
                bombear();
                saiu.push((quero, molduras(h).unwrap().1, retangulo(t.livre, quero)));
            }
            andar(Direction::Up);
            andar(Direction::Up);
            bombear();
            let maxima = IsZoomed(h).as_bool();
            andar(Direction::Down);
            bombear();
            let solta = !IsZoomed(h).as_bool();
            desfazer();
            bombear();
            let depois = molduras(h).unwrap();
            let mesma_frente = GetForegroundWindow() == frente;
            let _ = DestroyWindow(h);
            eprintln!("{saiu:#?}\nmaxima={maxima} solta={solta} antes={antes:?} depois={depois:?} frente igual={mesma_frente}");
            assert!(saiu.iter().all(|(_, a, b)| a == b));
            assert!(maxima && solta);
            assert_eq!(antes, depois);
        }
    }
}
