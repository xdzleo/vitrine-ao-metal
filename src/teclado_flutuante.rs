//! O TECLADO FLUTUANTE do modo livre, como o do modo Xbox: uma janela própria no pé da
//! tela, por cima do aplicativo, que NUNCA pega o foco. O aplicativo continua em tela
//! cheia, com o campo de texto ativo, e cada tecla é digitada nele na hora.
//!
//! Quem mexe é o mouse do controle (`mouse_controle`), na thread dele: a janela é criada
//! lá, e as mensagens dela são tratadas no laço de 4 ms. Se o campo está na metade de
//! baixo da tela, o teclado vai para cima, para não cobrir o que se digita.
use std::cell::RefCell;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/* ---------------- o modelo (puro, testado) ---------------- */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pagina {
    Letras,
    Simbolos,
    Acentos,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Maiuscula {
    Nao,
    /// Só a próxima letra (como no celular).
    Uma,
    Trava,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tecla {
    Letra(char),
    Shift,
    Pagina,
    Espaco,
    Apagar,
    Enter,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Saida {
    Texto(String),
    Apagar,
    Enter,
}

pub const LINHAS: usize = 5;
const DIGITOS: &str = "1234567890";
/// A linha de baixo: (tecla, largura em teclas). Soma 10, como as outras.
const ACOES: [(Tecla, f32); 5] = [(Tecla::Shift, 1.5), (Tecla::Pagina, 1.5), (Tecla::Espaco, 4.), (Tecla::Apagar, 1.5), (Tecla::Enter, 1.5)];

fn letras_da(p: Pagina) -> [&'static str; 3] {
    match p {
        Pagina::Letras => ["qwertyuiop", "asdfghjklç", "zxcvbnm,.@"],
        Pagina::Simbolos => ["!?#$%&*()-", "_+=/\\:;'\"~", "<>[]{}|^`€"],
        Pagina::Acentos => ["áàâãéêíóôõ", "úüñ¿¡£°ºª§", "«»¢µ¬¨´·²³"],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Teclado {
    pub pagina: Pagina,
    pub maiuscula: Maiuscula,
    pub linha: usize,
    pub coluna: usize,
}

impl Default for Teclado {
    fn default() -> Self {
        // Começa no "q": é onde o olho procura.
        Self { pagina: Pagina::Letras, maiuscula: Maiuscula::Nao, linha: 1, coluna: 0 }
    }
}

impl Teclado {
    /// As teclas de uma linha, com a largura de cada uma (em teclas).
    pub fn linha(&self, l: usize) -> Vec<(Tecla, f32)> {
        match l {
            0 => DIGITOS.chars().map(|c| (Tecla::Letra(c), 1.)).collect(),
            1..=3 => letras_da(self.pagina)[l - 1].chars().map(|c| (Tecla::Letra(c), 1.)).collect(),
            _ => ACOES.to_vec(),
        }
    }

    /// Onde a tecla começa e termina na linha, em teclas.
    fn faixa(&self, l: usize, c: usize) -> (f32, f32) {
        let teclas = self.linha(l);
        let comeco: f32 = teclas[..c].iter().map(|t| t.1).sum();
        (comeco, comeco + teclas[c].1)
    }

    /// Anda no teclado. Dos lados dá a volta na linha; em cima e embaixo também, e a
    /// tecla escolhida é a que está debaixo do meio da de agora (o Espaço largo não
    /// joga a seleção para o canto).
    pub fn mover(&mut self, dx: i32, dy: i32) {
        if dx != 0 {
            let n = self.linha(self.linha).len() as i32;
            self.coluna = (self.coluna as i32 + dx).rem_euclid(n) as usize;
        }
        if dy != 0 {
            let (a, b) = self.faixa(self.linha, self.coluna);
            let meio = (a + b) / 2.;
            let nova = (self.linha as i32 + dy).rem_euclid(LINHAS as i32) as usize;
            let n = self.linha(nova).len();
            self.coluna = (0..n).find(|&c| self.faixa(nova, c).1 > meio).unwrap_or(n - 1);
            self.linha = nova;
        }
    }

    pub fn tecla(&self) -> Tecla {
        self.linha(self.linha)[self.coluna].0
    }

    fn maiusculas(&self) -> bool {
        self.maiuscula != Maiuscula::Nao
    }

    pub fn rotulo(&self, t: Tecla) -> String {
        match t {
            Tecla::Letra(c) if self.maiusculas() => c.to_uppercase().collect(),
            Tecla::Letra(c) => c.to_string(),
            Tecla::Shift if self.maiuscula == Maiuscula::Trava => "MAIÚSC.".into(),
            Tecla::Shift => "Maiúsc.".into(),
            Tecla::Pagina => match self.pagina {
                Pagina::Letras => "&123",
                Pagina::Simbolos => "áé",
                Pagina::Acentos => "abc",
            }
            .into(),
            Tecla::Espaco => "Espaço".into(),
            Tecla::Apagar => "Apagar".into(),
            Tecla::Enter => "Enter".into(),
        }
    }

    pub fn trocar_maiuscula(&mut self) {
        self.maiuscula = match self.maiuscula {
            Maiuscula::Nao => Maiuscula::Uma,
            Maiuscula::Uma => Maiuscula::Trava,
            Maiuscula::Trava => Maiuscula::Nao,
        };
    }

    pub fn trocar_pagina(&mut self) {
        self.pagina = match self.pagina {
            Pagina::Letras => Pagina::Simbolos,
            Pagina::Simbolos => Pagina::Acentos,
            Pagina::Acentos => Pagina::Letras,
        };
    }

    /// Aperta a tecla: o que vai para o aplicativo, se vai algo.
    pub fn apertar(&mut self, t: Tecla) -> Option<Saida> {
        match t {
            Tecla::Letra(c) => {
                let texto = self.rotulo(t);
                if self.maiuscula == Maiuscula::Uma && c.is_alphabetic() {
                    self.maiuscula = Maiuscula::Nao;
                }
                Some(Saida::Texto(texto))
            }
            Tecla::Shift => {
                self.trocar_maiuscula();
                None
            }
            Tecla::Pagina => {
                self.trocar_pagina();
                None
            }
            Tecla::Espaco => Some(Saida::Texto(" ".into())),
            Tecla::Apagar => Some(Saida::Apagar),
            Tecla::Enter => Some(Saida::Enter),
        }
    }
}

/// O desenho, em pixels, para uma largura: a altura total, a do cabeçalho, e o
/// retângulo `[x, y, w, h]` de cada tecla, linha por linha.
pub struct Medidas {
    pub altura: f32,
    pub cabecalho: f32,
    pub margem: f32,
    pub teclas: Vec<Vec<[f32; 4]>>,
}

pub fn medidas(t: &Teclado, largura: f32) -> Medidas {
    let margem = largura * 0.022;
    let vao_rel = 0.12;
    let u = (largura - margem * 2.) / (10. + 9. * vao_rel);
    let vao = u * vao_rel;
    let alt = u * 0.74;
    let cabecalho = u * 0.75;
    let mut teclas = Vec::with_capacity(LINHAS);
    for l in 0..LINHAS {
        let y = margem + cabecalho + l as f32 * (alt + vao);
        let mut antes = 0.;
        let linha = t
            .linha(l)
            .iter()
            .map(|&(_, largas)| {
                let x = margem + antes * (u + vao);
                antes += largas;
                [x, y, largas * (u + vao) - vao, alt]
            })
            .collect();
        teclas.push(linha);
    }
    Medidas { altura: margem * 2. + cabecalho + LINHAS as f32 * alt + (LINHAS - 1) as f32 * vao, cabecalho, margem, teclas }
}

/* ---------------- os sons ---------------- */

/// O que se ouve do teclado. Quem toca é o laço da Tungsten, com os sons do tema (`som_do_teclado`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Toque {
    Abriu,
    Fechou,
    Andou,
    Digitou,
    Apagou,
    /// Maiúsculas ou a página de símbolos.
    Trocou,
}

static TOQUES: std::sync::Mutex<Vec<(Toque, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

/// Pede o som e acorda o laço.
pub fn soar(t: Toque) {
    if let Ok(mut v) = TOQUES.lock() {
        v.push((t, std::time::Instant::now()));
    }
    crate::wake::notify();
}

/// Os sons pedidos desde a última volta. O som acompanha o dedo: com o laço ocupado, os
/// atrasados ficam mudos em vez de saírem todos juntos.
pub fn toques() -> Vec<Toque> {
    let mut v = match TOQUES.lock() {
        Ok(v) if v.is_empty() => return Vec::new(),
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    v.drain(..).filter(|(_, quando)| quando.elapsed().as_millis() < 250).map(|(t, _)| t).collect()
}

/// O som de uma tecla apertada: `saida` é o que ela mandou ao aplicativo.
pub fn toque_de(saida: &Option<Saida>) -> Toque {
    match saida {
        Some(Saida::Apagar) => Toque::Apagou,
        Some(_) => Toque::Digitou,
        None => Toque::Trocou,
    }
}

/* ---------------- a janela ---------------- */

/// Quanto o teclado cobre o que está atrás, em % (Configurações > Controle e aparelhos): 100 é
/// sólido. De fábrica deixa ver um pouco, e as letras ainda se leem por cima de uma página branca.
pub static OPACIDADE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(OPACIDADE_DE_FABRICA);
pub use crate::settings::OPACIDADE_DE_FABRICA;
/// Os passos do ajuste. Abaixo do último, as letras já se perdem.
pub use crate::settings::OPACIDADES;

/// O passo seguinte, cada vez mais transparente; do último volta ao sólido.
pub fn proxima_opacidade(atual: u8) -> u8 {
    OPACIDADES.iter().copied().find(|o| *o < atual).unwrap_or(OPACIDADES[0])
}

fn alfa(porcento: u8) -> u8 {
    (porcento.min(100) as u32 * 255 / 100) as u8
}

unsafe fn aplicar_opacidade(hwnd: HWND) {
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alfa(OPACIDADE.load(std::sync::atomic::Ordering::Relaxed)), LWA_ALPHA);
}

struct Janela {
    hwnd: HWND,
    alvo: HWND,
    teclado: Teclado,
    largura: i32,
    altura: i32,
    fonte: HFONT,
    fonte_peq: HFONT,
}

thread_local! {
    static JANELA: RefCell<Option<Janela>> = const { RefCell::new(None) };
    static CLASSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn aberto() -> bool {
    JANELA.with(|j| j.try_borrow().is_ok_and(|j| j.as_ref().is_some_and(|j| !j.alvo.0.is_null())))
}

/// A janela para onde o teclado digita (nula com ele fechado).
pub fn alvo() -> HWND {
    JANELA.with(|j| j.try_borrow().ok().and_then(|j| j.as_ref().map(|j| j.alvo)).unwrap_or_default())
}

/// Mexe no teclado (aberto) e redesenha.
pub fn mexer<R>(f: impl FnOnce(&mut Teclado) -> R) -> Option<R> {
    let (r, hwnd) = JANELA.with(|j| {
        let mut j = j.try_borrow_mut().ok()?;
        let j = j.as_mut().filter(|j| !j.alvo.0.is_null())?;
        Some((f(&mut j.teclado), j.hwnd))
    })?;
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
    Some(r)
}

/// Abre o teclado para digitar em `alvo`. `campo`: onde o campo de texto está na tela,
/// se se sabe (o teclado não o cobre).
pub unsafe fn abrir(alvo: HWND, campo: Option<RECT>) {
    let Some(hwnd) = criar() else { return };
    let monitor = MonitorFromWindow(alvo, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return;
    }
    let tela = info.rcMonitor;
    let area = info.rcWork;
    let s = (tela.bottom - tela.top) as f32 / 1080.;
    let distancia = 28. * s;
    let largura = ((area.right - area.left) as f32 - distancia * 2.).min(1180. * s).max(320.);
    let teclado = Teclado::default();
    let m = medidas(&teclado, largura);
    let (lw, lh) = (largura.round() as i32, m.altura.round() as i32);
    let x = area.left + ((area.right - area.left) - lw) / 2;
    // O campo na metade de baixo: o teclado vai para cima (como no modo Xbox).
    let em_cima = campo.is_some_and(|c| (c.top + c.bottom) / 2 > (tela.top + tela.bottom) / 2);
    let y = if em_cima { area.top + distancia as i32 } else { area.bottom - lh - distancia as i32 };
    let altura_letra = (m.teclas[0][0][3] * 0.42).round() as i32;
    let fonte = criar_fonte(altura_letra, 400);
    let fonte_peq = criar_fonte((m.cabecalho * 0.25).round() as i32, 400);
    JANELA.with(|j| {
        if let Ok(mut j) = j.try_borrow_mut() {
            if let Some(velha) = j.take() {
                let _ = DeleteObject(velha.fonte);
                let _ = DeleteObject(velha.fonte_peq);
            }
            *j = Some(Janela { hwnd, alvo, teclado, largura: lw, altura: lh, fonte, fonte_peq });
        }
    });
    // A janela é a mesma da outra vez: o ajuste pode ter mudado.
    aplicar_opacidade(hwnd);
    let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, lw, lh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let _ = InvalidateRect(hwnd, None, false);
    soar(Toque::Abriu);
}

pub unsafe fn fechar() {
    let hwnd = JANELA.with(|j| {
        let mut j = j.try_borrow_mut().ok()?;
        let j = j.as_mut()?;
        j.alvo = HWND::default();
        Some(j.hwnd)
    });
    if let Some(h) = hwnd {
        let _ = ShowWindow(h, SW_HIDE);
    }
}

/// Trata as mensagens da janela (chamado a cada volta do laço do mouse).
pub unsafe fn bombear() {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

/// Manda para o aplicativo da frente: texto (Unicode, qualquer letra), apagar ou Enter.
pub unsafe fn enviar(s: &Saida) {
    crate::mouse_controle::anotar_uso();
    let tecla = |v: VIRTUAL_KEY, solta: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if solta { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    };
    let lista: Vec<INPUT> = match s {
        Saida::Apagar => vec![tecla(VK_BACK, false), tecla(VK_BACK, true)],
        Saida::Enter => vec![tecla(VK_RETURN, false), tecla(VK_RETURN, true)],
        Saida::Texto(t) => t
            .encode_utf16()
            .flat_map(|c| {
                [false, true].map(|solta| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: KEYEVENTF_UNICODE | if solta { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
                })
            })
            .collect(),
    };
    SendInput(&lista, std::mem::size_of::<INPUT>() as i32);
}

unsafe fn criar_fonte(altura: i32, peso: i32) -> HFONT {
    crate::text::registrar_fontes();
    CreateFontW(-altura.max(8), 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, CLEARTYPE_QUALITY.0 as u32, 0, w!("Tungsten Sans Medium"))
}

unsafe fn criar() -> Option<HWND> {
    if let Some(h) = JANELA.with(|j| j.try_borrow().ok().and_then(|j| j.as_ref().map(|j| j.hwnd))) {
        return Some(h);
    }
    let instancia = GetModuleHandleW(None).ok()?;
    let nome = w!("vitrine-teclado");
    if !CLASSE.get() {
        let classe = WNDCLASSW { lpfnWndProc: Some(procedimento), hInstance: instancia.into(), lpszClassName: nome, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&classe);
        CLASSE.set(true);
    }
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        nome,
        w!("Teclado"),
        WS_POPUP,
        0,
        0,
        100,
        100,
        None,
        None,
        instancia,
        None,
    )
    .ok()?;
    aplicar_opacidade(hwnd);
    let canto = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as *const _, std::mem::size_of_val(&canto) as u32);
    let escuro = BOOL(1);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, std::mem::size_of_val(&escuro) as u32);
    JANELA.with(|j| {
        if let Ok(mut j) = j.try_borrow_mut() {
            *j = Some(Janela { hwnd, alvo: HWND::default(), teclado: Teclado::default(), largura: 100, altura: 100, fonte: HFONT::default(), fonte_peq: HFONT::default() });
        }
    });
    Some(hwnd)
}

unsafe extern "system" fn procedimento(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        // Clicar no teclado com o mouse de verdade não tira o foco do aplicativo.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            JANELA.with(|j| {
                if let Ok(j) = j.try_borrow() {
                    if let Some(j) = j.as_ref() {
                        pintar(dc, j);
                    }
                }
            });
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
            let saida = JANELA.with(|j| {
                let mut j = j.try_borrow_mut().ok()?;
                let j = j.as_mut()?;
                let m = medidas(&j.teclado, j.largura as f32);
                let (l, c) = m.teclas.iter().enumerate().find_map(|(l, linha)| {
                    linha.iter().position(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]).map(|c| (l, c))
                })?;
                j.teclado.linha = l;
                j.teclado.coluna = c;
                let t = j.teclado.tecla();
                let saida = j.teclado.apertar(t);
                soar(toque_de(&saida));
                saida
            });
            let _ = InvalidateRect(h, None, false);
            if let Some(s) = saida {
                enviar(&s);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn cor(r: u8, g: u8, b: u8) -> COLORREF {
    let [r, g, b] = crate::matrix::da_janela([r, g, b]);
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Os botões do controle no tema Xbox: o anel de traço fino do console, com a letra na cor dele.
pub(crate) unsafe fn anel(dc: HDC, r: RECT, c: COLORREF, traco: i32) {
    let caneta = CreatePen(PS_SOLID, traco, c);
    let (antes, vazio) = (SelectObject(dc, caneta), SelectObject(dc, GetStockObject(NULL_BRUSH)));
    let _ = Ellipse(dc, r.left, r.top, r.right, r.bottom);
    SelectObject(dc, vazio);
    SelectObject(dc, antes);
    let _ = DeleteObject(caneta);
}

/// O foco do tema Xbox: a caixa mais clara com o anel verde em volta.
pub(crate) unsafe fn foco_do_xbox(dc: HDC, r: RECT, raio: i32, traco: i32) {
    let (pincel, caneta) = (CreateSolidBrush(cor(74, 74, 74)), CreatePen(PS_SOLID, traco, cor(66, 147, 66)));
    let (antes, risco) = (SelectObject(dc, pincel), SelectObject(dc, caneta));
    let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, raio, raio);
    SelectObject(dc, risco);
    SelectObject(dc, antes);
    let _ = DeleteObject(caneta);
    let _ = DeleteObject(pincel);
}

unsafe fn caixa(dc: HDC, r: [f32; 4], raio: f32, c: COLORREF) {
    let pincel = CreateSolidBrush(c);
    let antes = SelectObject(dc, pincel);
    let _ = RoundRect(dc, r[0] as i32, r[1] as i32, (r[0] + r[2]) as i32 + 1, (r[1] + r[3]) as i32 + 1, raio as i32, raio as i32);
    SelectObject(dc, antes);
    let _ = DeleteObject(pincel);
}

unsafe fn texto(dc: HDC, s: &str, r: [f32; 4], c: COLORREF, centro: bool) {
    SetTextColor(dc, c);
    let mut caixa = RECT { left: r[0] as i32, top: r[1] as i32, right: (r[0] + r[2]) as i32, bottom: (r[1] + r[3]) as i32 };
    let lado = if centro { DT_CENTER } else { DT_LEFT };
    DrawTextW(dc, &mut largo(s), &mut caixa, lado | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}

unsafe fn medir(dc: HDC, s: &str) -> f32 {
    let mut t = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &largo(s), &mut t);
    t.cx as f32
}

unsafe fn pintar(dc: HDC, j: &Janela) {
    let (w, h) = (j.largura, j.altura);
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, h);
    let antes = SelectObject(mem, bmp);
    let xbox = crate::temas::no_xbox();
    let fundo = CreateSolidBrush(if xbox { cor(26, 26, 26) } else { cor(27, 26, 24) });
    FillRect(mem, &RECT { left: 0, top: 0, right: w, bottom: h }, fundo);
    let _ = DeleteObject(fundo);
    SetBkMode(mem, TRANSPARENT);
    let caneta = SelectObject(mem, GetStockObject(NULL_PEN));
    let t = &j.teclado;
    let m = medidas(t, w as f32);
    let claro = if xbox { cor(255, 255, 255) } else { cor(246, 243, 238) };

    /* ---- o cabeçalho: os botões do controle ---- */
    SelectObject(mem, j.fonte_peq);
    let alt = m.cabecalho * 0.46;
    let y = m.margem + (m.cabecalho - alt) * 0.5 - m.margem * 0.25;
    let mut dicas: [(&str, Option<COLORREF>, &str); 7] = [
        ("A", Some(cor(60, 170, 60)), "Digitar"),
        ("B", Some(cor(210, 64, 64)), "Fechar"),
        ("X", Some(cor(44, 124, 222)), "Apagar"),
        ("Y", Some(cor(228, 178, 32)), "Espaço"),
        ("LT", None, "Maiúsculas"),
        ("RT", None, "Símbolos"),
        ("☰", None, "Enter"),
    ];
    if xbox { for (d, (r, g, b)) in dicas.iter_mut().zip([(134, 192, 108), (223, 122, 114), (118, 169, 220), (217, 183, 102)]) { d.1 = Some(cor(r, g, b)); } }
    // Centralizadas: mede a fila inteira antes de desenhar.
    let largura_botao = |botao: &str, cor_botao: Option<COLORREF>| match cor_botao {
        Some(_) => alt,
        None => medir(mem, botao) + alt * 0.7,
    };
    let total: f32 = dicas.iter().map(|&(b, c, n)| largura_botao(b, c) + alt * 0.3 + medir(mem, n) + alt * 0.9).sum::<f32>() - alt * 0.9;
    let mut x = (m.margem).max((w as f32 - total) * 0.5);
    for (botao, cor_botao, nome) in dicas {
        let bw = match cor_botao {
            Some(_) => alt,
            None => medir(mem, botao) + alt * 0.7,
        };
        let r = [x, y, bw, alt];
        match cor_botao {
            Some(c) if xbox => anel(mem, RECT { left: r[0] as i32, top: r[1] as i32, right: (r[0] + r[2]) as i32, bottom: (r[1] + r[3]) as i32 }, c, ((alt * 0.07).round() as i32).max(1)),
            Some(c) => {
                let pincel = CreateSolidBrush(c);
                let velho = SelectObject(mem, pincel);
                let _ = Ellipse(mem, r[0] as i32, r[1] as i32, (r[0] + r[2]) as i32, (r[1] + r[3]) as i32);
                SelectObject(mem, velho);
                let _ = DeleteObject(pincel);
            }
            None => caixa(mem, r, alt, if xbox { cor(62, 62, 62) } else { cor(62, 59, 56) }),
        }
        texto(mem, botao, r, cor_botao.filter(|_| xbox).unwrap_or(claro), true);
        x += bw + alt * 0.3;
        texto(mem, nome, [x, y, w as f32, alt], if xbox { claro } else { cor(193, 187, 179) }, false);
        x += medir(mem, nome) + alt * 0.9;
    }

    /* ---- as teclas ---- */
    SelectObject(mem, j.fonte);
    let raio = m.teclas[0][0][3] * if xbox { 0.10 } else { 0.22 };
    for (l, linha) in m.teclas.iter().enumerate() {
        let teclas = t.linha(l);
        for (c, r) in linha.iter().enumerate() {
            let tecla = teclas[c].0;
            let foco = (l, c) == (t.linha, t.coluna);
            let ligada = tecla == Tecla::Shift && t.maiuscula != Maiuscula::Nao;
            // As cores do material da casa (ver `glass`): aceso no foco, morno no que está ligado.
            let fundo = if xbox {
                if ligada { cor(16, 124, 16) } else if matches!(tecla, Tecla::Letra(_)) { cor(51, 51, 51) } else { cor(41, 41, 41) }
            } else if foco {
                cor(255, 160, 46)
            } else if ligada {
                cor(71, 42, 18)
            } else if matches!(tecla, Tecla::Letra(_)) {
                cor(48, 46, 44)
            } else {
                cor(38, 36, 34)
            };
            if foco && xbox {
                foco_do_xbox(mem, RECT { left: r[0] as i32, top: r[1] as i32, right: (r[0] + r[2]) as i32, bottom: (r[1] + r[3]) as i32 }, raio as i32, ((r[3] * 0.06) as i32).max(3));
            } else {
                caixa(mem, *r, raio, fundo);
            }
            texto(mem, &t.rotulo(tecla), *r, if foco && !xbox { cor(28, 14, 2) } else { claro }, true);
        }
    }

    SelectObject(mem, caneta);
    let _ = BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, antes);
    let _ = DeleteObject(bmp);
    let _ = DeleteDC(mem);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Grava o teclado pintado em `VITRINE_FOTO_TECLADO` (BGRA cru, 1280 de largura).
    #[test]
    #[ignore = "gera uma imagem para conferir a olho"]
    fn fotografa_o_teclado() {
        let Ok(destino) = std::env::var("VITRINE_FOTO_TECLADO") else { return };
        if std::env::var_os("VITRINE_FOTO_XBOX").is_some() { crate::temas::usar(crate::temas::Tema::Xbox); }
        unsafe {
            let w = 1280;
            let teclado = Teclado::default();
            let m = medidas(&teclado, w as f32);
            let ultima = m.teclas.last().and_then(|l| l.last()).copied().unwrap();
            let h = (ultima[1] + ultima[3] + m.margem) as i32;
            let dc = CreateCompatibleDC(None);
            let mut cab = BITMAPINFO::default();
            cab.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &cab, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bmp);
            let tecla_h = ultima[3];
            let j = Janela { hwnd: HWND::default(), alvo: HWND::default(), teclado, largura: w, altura: h, fonte: criar_fonte((tecla_h * 0.42) as i32, 400), fonte_peq: criar_fonte((m.cabecalho * 0.32) as i32, 400) };
            pintar(dc, &j);
            let _ = GdiFlush();
            std::fs::write(destino, std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize)).unwrap();
        }
    }
    #[test]
    fn anda_da_volta_e_cai_debaixo_do_meio() {
        let mut t = Teclado::default();
        assert_eq!(t.tecla(), Tecla::Letra('q'));
        t.mover(-1, 0);
        assert_eq!(t.tecla(), Tecla::Letra('p'));
        // Do "p" para baixo até a linha de ações: o Enter (na ponta direita).
        t.mover(0, 3);
        assert_eq!(t.tecla(), Tecla::Enter);
        // Do "t" (meio-esquerda) para a linha de ações: o Espaço, e não o canto.
        let mut t = Teclado { linha: 3, coluna: 4, ..Default::default() };
        t.mover(0, 1);
        assert_eq!(t.tecla(), Tecla::Espaco);
        // Do Espaço para cima: uma tecla debaixo do meio dele.
        t.mover(0, -1);
        assert_eq!(t.tecla(), Tecla::Letra('n'));
        // De cima, dá a volta para a linha de ações.
        let mut t = Teclado { linha: 0, coluna: 0, ..Default::default() };
        t.mover(0, -1);
        assert_eq!(t.tecla(), Tecla::Shift);
        for _ in 0..40 {
            t.mover(1, 1);
            assert!(t.coluna < t.linha(t.linha).len());
        }
    }
    #[test]
    fn a_opacidade_passa_por_todos_os_passos_e_volta_ao_solido() {
        let mut vistos = vec![100];
        while proxima_opacidade(*vistos.last().unwrap()) != 100 {
            vistos.push(proxima_opacidade(*vistos.last().unwrap()));
        }
        assert_eq!(vistos, OPACIDADES);
        assert!(OPACIDADES.contains(&OPACIDADE_DE_FABRICA));
        assert_eq!((alfa(100), alfa(85), alfa(50)), (255, 216, 127));
        assert_eq!(["85", " 60 ", "3", "200", "x", ""].map(crate::settings::opacidade_de), [85, 60, 50, 100, 85, 85]);
    }
    #[test]
    fn cada_tecla_tem_o_seu_som_e_os_atrasados_calam() {
        let mut t = Teclado::default();
        assert_eq!(toque_de(&t.apertar(Tecla::Letra('a'))), Toque::Digitou);
        assert_eq!(toque_de(&t.apertar(Tecla::Espaco)), Toque::Digitou);
        assert_eq!(toque_de(&t.apertar(Tecla::Apagar)), Toque::Apagou);
        assert_eq!(toque_de(&t.apertar(Tecla::Shift)), Toque::Trocou);
        if let Some(velho) = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1)) {
            TOQUES.lock().unwrap().push((Toque::Fechou, velho));
        }
        soar(Toque::Andou);
        assert_eq!(toques(), [Toque::Andou]);
        assert!(toques().is_empty());
    }
    #[test]
    fn maiuscula_uma_vez_trava_e_paginas() {
        let mut t = Teclado::default();
        t.trocar_maiuscula();
        assert_eq!(t.apertar(Tecla::Letra('ç')), Some(Saida::Texto("Ç".into())));
        assert_eq!(t.apertar(Tecla::Letra('a')), Some(Saida::Texto("a".into())));
        t.trocar_maiuscula();
        t.trocar_maiuscula();
        assert_eq!(t.apertar(Tecla::Letra('a')), Some(Saida::Texto("A".into())));
        assert_eq!(t.apertar(Tecla::Letra('b')), Some(Saida::Texto("B".into())));
        assert_eq!(t.apertar(Tecla::Pagina), None);
        assert_eq!(t.pagina, Pagina::Simbolos);
        t.trocar_pagina();
        t.trocar_pagina();
        assert_eq!(t.pagina, Pagina::Letras);
        assert_eq!(t.apertar(Tecla::Espaco), Some(Saida::Texto(" ".into())));
        // Toda página tem 10 teclas por linha (o desenho e a navegação contam com isso).
        for p in [Pagina::Letras, Pagina::Simbolos, Pagina::Acentos] {
            for l in letras_da(p) {
                assert_eq!(l.chars().count(), 10, "{l}");
            }
        }
    }
    /// Abre o teclado de verdade por cima da janela da frente por 4 s (para olhar e
    /// fotografar): `cargo test teclado_na_tela -- --ignored`.
    #[test]
    #[ignore]
    fn teclado_na_tela() {
        unsafe {
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let frente = GetForegroundWindow();
            abrir(frente, None);
            mexer(|t| {
                t.mover(1, 0);
                t.trocar_maiuscula();
            });
            let fim = std::time::Instant::now() + std::time::Duration::from_secs(4);
            while std::time::Instant::now() < fim {
                bombear();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // O foco continuou com a janela da frente.
            assert_eq!(GetForegroundWindow(), frente);
            fechar();
        }
    }
    #[test]
    fn medidas_cabem_na_largura() {
        let t = Teclado::default();
        let m = medidas(&t, 1180.);
        for linha in &m.teclas {
            let fim = linha.last().map(|r| r[0] + r[2]).unwrap_or(0.);
            assert!((fim - (1180. - m.margem)).abs() < 0.5, "{fim}");
        }
        let ultima = m.teclas[LINHAS - 1][0];
        assert!((ultima[1] + ultima[3] + m.margem - m.altura).abs() < 0.5);
    }
}
