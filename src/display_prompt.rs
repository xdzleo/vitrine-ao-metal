//! Independent display confirmation, so the DX12 dashboard can be rebuilding.
//! Fifteen seconds without a deliberate confirmation restores the old mode.
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
/* O APERTO QUE PEDIU A TROCA NÃO É A RESPOSTA. Esta janela abre com o A (ou o Enter) que
 * escolheu o modo ainda apertado: a leitura do controle começa do zero e entrega o botão
 * já apertado como um aperto novo. Com "Restaurar anterior" em foco, a tela trocava e
 * voltava na hora, como se a troca não funcionasse. Nada é aceito antes deste prazo. */
const ARMAR: Duration = Duration::from_millis(900);
thread_local! {static ARMADA:Cell<bool>=const{Cell::new(false)};}
thread_local! {static CHOICE:Cell<bool>=const{Cell::new(false)};static DECISION:Cell<i32>=const{Cell::new(-1)};static SECONDS:Cell<u32>=const{Cell::new(15)};}
const CLASS: PCWSTR = w!("Vitrine.DisplayConfirm");
/// A letra da casa, só o peso desta tela. Quem roda isto é o supervisor, que não leva o
/// código do painel (`text.rs`).
unsafe fn registrar_letra() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| {
        let fonte: &[u8] = include_bytes!("../assets/console/fontes/tungsten-sans-medium.ttf");
        let mut quantas = 0u32;
        let _ = AddFontMemResourceEx(fonte.as_ptr().cast(), fonte.len() as u32, None, &mut quantas);
    });
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            DECISION.with(|v| v.set(0));
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            fit(h);
            LRESULT(0)
        }
        WM_KEYDOWN if !ARMADA.with(Cell::get) => LRESULT(0),
        WM_KEYDOWN => {
            match VIRTUAL_KEY(w.0 as u16) {
                VK_LEFT | VK_RIGHT => CHOICE.with(|v| v.set(!v.get())),
                VK_RETURN => DECISION.with(|v| v.set(if CHOICE.with(Cell::get) { 1 } else { 0 })),
                VK_ESCAPE => DECISION.with(|v| v.set(0)),
                _ => {}
            }
            let _ = InvalidateRect(h, None, false);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let brush = CreateSolidBrush(COLORREF(0x000c0c0d));
            FillRect(dc, &r, brush);
            let _ = DeleteObject(brush);
            registrar_letra();
            let font = CreateFontW(
                (r.bottom / 35).max(20),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                0,
                w!("Tungsten Sans Medium"),
            );
            let old = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00eef3f6));
            let text=format!("Manter esta configuração de tela?\n\nA tela anterior será restaurada em {} segundos.\n\n{}\n\nDirecional: escolher   A / Enter: confirmar   B / Esc: voltar",SECONDS.with(Cell::get),if CHOICE.with(Cell::get){"Restaurar anterior          [ MANTER ]"}else{"[ RESTAURAR ANTERIOR ]          Manter"});
            let mut text: Vec<u16> = text.encode_utf16().collect();
            r.left = r.right / 8;
            r.right -= r.left;
            r.top = r.bottom / 3;
            DrawTextW(dc, &mut text, &mut r, DT_CENTER | DT_WORDBREAK);
            SelectObject(dc, old);
            let _ = DeleteObject(font);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
/// A janela cobre a tela que está trocando de modo (a do console), não a principal do
/// Windows: com a TV como tela do console, a pergunta aparecia no monitor e o prazo vencia.
unsafe fn fit(h: HWND) {
    let r = crate::display_mode::rect().unwrap_or(RECT {
        left: 0,
        top: 0,
        right: GetSystemMetrics(SM_CXSCREEN),
        bottom: GetSystemMetrics(SM_CYSCREEN),
    });
    let _ = SetWindowPos(
        h,
        HWND_TOPMOST,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_SHOWWINDOW,
    );
}
pub fn run(value: crate::display_mode::Mode) -> Result<bool, String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let h = CreateWindowExW(
            WS_EX_TOPMOST,
            CLASS,
            w!("Tungsten — confirmar tela"),
            WS_POPUP,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            None,
            None,
            instance,
            None,
        )
        .map_err(|e| e.to_string())?;
        struct Window(HWND);
        impl Drop for Window {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        let _window = Window(h);
        let mut preview = crate::display_mode::Preview::start(value)?;
        fit(h);
        let _ = SetForegroundWindow(h);
        let queue = crate::input::EventQueue::new();
        let stop = crate::input::spawn(queue.clone(), crate::input::Stats::new());
        let start = Instant::now();
        let mut message = MSG::default();
        while start.elapsed() < Duration::from_secs(15) && DECISION.with(Cell::get) < 0 {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let armada = start.elapsed() >= ARMAR;
            ARMADA.with(|v| v.set(armada));
            while let Some(event) = queue.pop() {
                use crate::input::{Direction, Kind};
                if !armada { continue; }
                match event.kind {
                    Kind::Move(Direction::Left | Direction::Right) => {
                        CHOICE.with(|v| v.set(!v.get()));
                        let _ = InvalidateRect(h, None, false);
                    }
                    Kind::Accept => {
                        DECISION.with(|v| v.set(if CHOICE.with(Cell::get) { 1 } else { 0 }))
                    }
                    Kind::Back => DECISION.with(|v| v.set(0)),
                    _ => {}
                }
            }
            let remaining = 15 - start.elapsed().as_secs().min(15) as u32;
            if SECONDS.with(|v| v.replace(remaining)) != remaining {
                let _ = InvalidateRect(h, None, false);
            }
            MsgWaitForMultipleObjectsEx(
                Some(&[queue.wake_handle()]),
                100,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
        stop.signal();
        if DECISION.with(Cell::get) == 1 {
            preview.keep(value)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
