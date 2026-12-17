//! O gerenciador de janelas em DUAS TELAS DE VERDADE. Ativa por um minuto uma tela que está
//! no cabo mas desligada no Windows, passa janelas transparentes de outro processo entre as
//! duas, desliga e religa a tela, e devolve o arranjo exatamente como estava (também quando
//! falha no meio). Com duas já ligadas, usa as duas e não mexe no arranjo.
//!
//! `cargo test --bin vitrine duas_telas_de_verdade -- --ignored --nocapture`
use crate::encaixe::{self, Lugar};
use crate::input::{Direction, Kind};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Arranjo(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>, bool);
impl Arranjo {
    unsafe fn de_agora() -> Self {
        let (mut p, mut m) = (0, 0);
        assert_eq!(GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m), ERROR_SUCCESS);
        let (mut ps, mut ms) = (vec![Default::default(); p as usize], vec![Default::default(); m as usize]);
        assert_eq!(QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, ps.as_mut_ptr(), &mut m, ms.as_mut_ptr(), None), ERROR_SUCCESS);
        ps.truncate(p as usize);
        ms.truncate(m as usize);
        Arranjo(ps, ms, false)
    }
    unsafe fn voltar(&self) -> i32 {
        SetDisplayConfig(Some(&self.0), Some(&self.1), SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES | SDC_SAVE_TO_DATABASE)
    }
}
impl Drop for Arranjo {
    fn drop(&mut self) {
        if self.2 {
            eprintln!("arranjo devolvido: código {}", unsafe { self.voltar() });
        }
    }
}

/// O outro processo: uma janela comum, invisível aos olhos. Sai sozinho.
#[test]
#[ignore = "só roda chamado pelo teste das duas telas"]
fn ajudante() {
    let Ok(nome) = std::env::var("TUNGSTEN_AJUDANTE") else { return };
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("tungsten-ajudante"), ..Default::default() });
        let titulo: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
        let h = CreateWindowExW(WS_EX_LAYERED, w!("tungsten-ajudante"), windows::core::PCWSTR(titulo.as_ptr()), WS_OVERLAPPEDWINDOW, 300, 200, 900, 600, None, None, None, None).unwrap();
        SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).unwrap();
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let fim = Instant::now() + Duration::from_secs(150);
        while Instant::now() < fim && IsWindow(h).as_bool() {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Filho(std::process::Child, HWND);
impl Filho {
    fn nascer(nome: &str) -> Self {
        let c = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "teste_duas_telas::ajudante"])
            .env("TUNGSTEN_AJUDANTE", nome)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .spawn().unwrap();
        let t: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
        let fim = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(h) = unsafe { FindWindowW(w!("tungsten-ajudante"), windows::core::PCWSTR(t.as_ptr())) } {
                passar(300);
                return Filho(c, h);
            }
            assert!(Instant::now() < fim, "o ajudante não abriu");
            passar(50);
        }
    }
    fn visto(&self) -> RECT {
        let mut r = RECT::default();
        unsafe { DwmGetWindowAttribute(self.1, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).unwrap() };
        r
    }
    fn tela(&self) -> isize {
        unsafe { crate::monitors::of_window(self.1).0 as isize }
    }
}
impl Drop for Filho {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn passar(ms: u64) {
    let fim = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < fim {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[derive(Default)]
struct Notas(Vec<String>);
impl Notas {
    fn ver(&mut self, o_que: &str, certo: bool, detalhe: impl std::fmt::Debug) {
        eprintln!("{} {o_que}  {detalhe:?}", if certo { "OK   " } else { "FALHA" });
        if !certo {
            self.0.push(o_que.into());
        }
    }
}

#[test]
#[ignore = "ativa uma segunda tela de verdade"]
fn duas_telas_de_verdade() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut arranjo = Arranjo::de_agora();
        let ligadas = crate::monitors::list();
        let outra = crate::monitor_activation::available(&ligadas).into_iter().find(|m| m.rect == RECT::default());
        let mexe = ligadas.len() < 2;
        let id = outra.map(|m| m.id).unwrap_or_default();
        if mexe {
            assert!(!id.is_empty(), "não há segunda tela no cabo");
            arranjo.2 = true;
            eprintln!("ativar: {:?}", crate::monitor_activation::enable(&id, false));
            passar(4000);
        }
        let mut n = Notas::default();
        let console = crate::monitors::list().into_iter().find(|m| m.primary).unwrap();
        let telas = || encaixe::telas();
        let t = telas();
        assert!(t.len() >= 2, "a segunda tela não entrou: {t:?}");
        let dpi = |t: &encaixe::Tela| { let (mut x, mut y) = (0, 0); let _ = GetDpiForMonitor(t.monitor(), MDT_EFFECTIVE_DPI, &mut x, &mut y); x };
        for t in &t { eprintln!("tela {:?} livre {:?} dpi {}", t.tudo, t.livre, dpi(t)); }
        let i = t.iter().position(|t| t.tudo == console.rect).unwrap();
        let (a, b) = (t[i], *t.iter().find(|x| x.alca != t[i].alca).unwrap());
        let direita = b.tudo.left >= a.tudo.right;
        let (ir, vir) = if direita { (Direction::Right, Direction::Left) } else { (Direction::Left, Direction::Right) };
        let (longe, perto) = if direita { (Lugar::Direita, Lugar::Esquerda) } else { (Lugar::Esquerda, Lugar::Direita) };

        /* ---- atravessar pelo direcional ---- */
        let um = Filho::nascer("ajudante um");
        let antes = um.visto();
        encaixe::comecar(um.1 .0 as usize);
        encaixe::andar(ir);
        passar(500);
        n.ver("metade na primeira tela", um.visto() == encaixe::retangulo(a.livre, longe), um.visto());
        encaixe::andar(ir);
        passar(900);
        n.ver("atravessa e encaixa na segunda", um.tela() == b.alca && um.visto() == encaixe::retangulo(b.livre, perto), (um.visto(), encaixe::retangulo(b.livre, perto)));
        encaixe::andar(Direction::Up);
        passar(500);
        n.ver("quarto na segunda", encaixe::lugar_de(um.visto(), b.livre) != Lugar::Livre && um.visto().bottom < b.livre.bottom - 50, um.visto());
        encaixe::andar(Direction::Down);
        encaixe::andar(vir);
        passar(900);
        n.ver("volta para a metade de onde saiu", um.tela() == a.alca && um.visto() == encaixe::retangulo(a.livre, longe), um.visto());
        encaixe::andar(Direction::Up);
        encaixe::andar(Direction::Up);
        passar(500);
        encaixe::outra_tela(1);
        passar(1000);
        n.ver("maximizada troca de tela e continua maximizada", um.tela() == b.alca && IsZoomed(um.1).as_bool(), um.visto());
        encaixe::desfazer();
        passar(900);
        n.ver("desfazer volta à tela e ao tamanho de antes", um.visto() == antes, (antes, um.visto()));

        /* ---- solta, com a escala da outra tela ---- */
        encaixe::adiante(um.1 .0 as usize);
        passar(900);
        let v = um.visto();
        let k = dpi(&b) as f32 / dpi(&a) as f32;
        let quero = ((antes.right - antes.left) as f32 * k).min((b.livre.right - b.livre.left) as f32);
        n.ver("solta muda de tela do mesmo tamanho aos olhos", um.tela() == b.alca && ((v.right - v.left) as f32 - quero).abs() <= 4., (v, quero));

        /* ---- dividir ---- */
        let dois = Filho::nascer("ajudante dois");
        encaixe::adiante(dois.1 .0 as usize);
        passar(900);
        encaixe::comecar(um.1 .0 as usize);
        encaixe::dividir();
        passar(1200);
        n.ver("dividir enche a tela com as duas", um.visto() == encaixe::retangulo(b.livre, Lugar::Esquerda) && dois.visto() == encaixe::retangulo(b.livre, Lugar::Direita), (um.visto(), dois.visto()));
        encaixe::desfazer();
        passar(900);
        n.ver("desfazer devolve as duas", um.visto() == v && dois.tela() == b.alca, (um.visto(), v));

        /* ---- juntar e devolver ---- */
        encaixe::juntar(a.alca);
        passar(1500);
        n.ver("juntar traz as da segunda", um.tela() == a.alca && dois.tela() == a.alca, ());
        encaixe::juntar(a.alca);
        passar(1500);
        n.ver("de novo devolve cada uma", um.tela() == b.alca && dois.tela() == b.alca && um.visto() == v, (um.visto(), v));

        /* ---- o app nasce na tela da barra ---- */
        let exe = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        encaixe::nascer_em(exe, b.alca, false);
        let tres = Filho::nascer("ajudante três");
        passar(1200);
        n.ver("app aberto nasce na tela da barra", tres.tela() == b.alca, tres.visto());
        drop(tres);

        /* ---- as barras ---- */
        let hm = a.monitor();
        let tinha = crate::barra_tarefas::tem_barra(b.monitor());
        for _ in 0..8 {
            crate::barra_console::atualizar(hm, true, true);
            crate::barra_tarefas::manter(&telas().iter().map(|t| t.monitor()).collect::<Vec<_>>());
            passar(200);
        }
        let nossas = || {
            let mut v = Vec::new();
            let mut h = HWND::default();
            while let Ok(p) = FindWindowExW(None, h, w!("tungsten-barra-console"), None) {
                if p.0.is_null() { break; }
                h = p;
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                v.push((h, r, IsWindowVisible(h).as_bool()));
            }
            v
        };
        let v2 = nossas();
        n.ver("uma barra em cada tela", v2.len() == t.len() && v2.iter().all(|b| b.2) && t.iter().all(|t| v2.iter().any(|b| b.1.left == t.tudo.left && b.1.right == t.tudo.right && b.1.bottom == t.tudo.bottom)), &v2);
        let agora = telas();
        let pe = |alca: isize| v2.iter().zip(agora.iter().cycle()).find_map(|(_, _)| agora.iter().find(|t| t.alca == alca)).map(|t| t.livre.bottom);
        let topo = v2.iter().find(|x| x.1.left == b.tudo.left).map(|x| x.1.top);
        n.ver("a área livre da segunda para na barra", pe(b.alca) == topo, (tinha, pe(b.alca), topo));
        let frente = GetForegroundWindow();
        crate::barra_console::focar(hm, true);
        for _ in 0..4 { passar(200); crate::barra_console::atualizar(hm, true, true); }
        n.ver("o foco entra na barra do console", crate::barra_console::focada() && v2.iter().any(|x| x.0 == GetForegroundWindow() && x.1.left == a.tudo.left), GetForegroundWindow());
        crate::barra_console::entrada(Kind::TabNext);
        for _ in 0..3 { passar(200); crate::barra_console::atualizar(hm, true, true); }
        n.ver("RB leva o foco para a outra barra", crate::barra_console::focada() && v2.iter().any(|x| x.0 == GetForegroundWindow() && x.1.left == b.tudo.left), GetForegroundWindow());
        crate::barra_console::entrada(Kind::Back);
        passar(300);
        n.ver("B devolve a frente a quem estava", GetForegroundWindow() == frente, (frente, GetForegroundWindow()));
        crate::barra_console::atualizar(hm, false, true);
        crate::barra_console::destruir();
        crate::barra_tarefas::manter(&[]);
        passar(800);
        n.ver("as barras do Windows e a área livre voltam", telas().iter().map(|t| t.livre).eq(t.iter().map(|t| t.livre)), telas());

        /* ---- a tela some e volta ---- */
        if mexe {
            let mut na_tela = um.visto();
            let lembrar = |s: u64| for _ in 0..s { encaixe::lembrar(); passar(1000); };
            let mut inicio = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(um.1, &mut inicio);
            for vez in 1..=3 {
                lembrar(6);
                na_tela = um.visto();
                eprintln!("desligar a segunda: código {}", arranjo.voltar());
                lembrar(6);
                n.ver("sem a segunda, a janela cai na primeira", telas().len() == 1 && um.tela() == telas()[0].alca, um.visto());
                let mut caiu = RECT::default();
                let _ = GetWindowRect(um.1, &mut caiu);
                if vez == 2 {
                    // A pessoa mexeu enquanto a tela estava apagada.
                    let _ = SetWindowPos(um.1, HWND::default(), 40, 40, 700, 500, SWP_NOZORDER | SWP_NOACTIVATE);
                    passar(300);
                }
                eprintln!("religar: {:?}", crate::monitor_activation::enable(&id, false));
                passar(1500);
                let sozinho = um.tela() != telas()[0].alca;
                if vez == 3 {
                    // O Windows que não devolveu: a janela continua onde caiu.
                    let _ = SetWindowPos(um.1, HWND::default(), caiu.left, caiu.top, caiu.right - caiu.left, caiu.bottom - caiu.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = SetWindowPos(um.1, HWND::default(), caiu.left, caiu.top, caiu.right - caiu.left, caiu.bottom - caiu.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    passar(200);
                    eprintln!("de volta onde caiu: {:?}, tela da primeira: {}", um.visto(), um.tela() != b.alca);
                }
                let pelo_windows = um.visto();
                lembrar(6);
                let b2 = telas().into_iter().find(|t| t.tudo != console.rect).map(|t| t.alca);
                if vez != 2 {
                    n.ver("a segunda volta, e a janela também", Some(um.tela()) == b2 && um.visto() == na_tela, (um.visto(), na_tela, "o Windows sozinho?", sozinho));
                } else {
                    n.ver("movida por outro com a tela apagada: o Tungsten não mexe", um.visto() == pelo_windows, (um.visto(), "o Windows sozinho?", sozinho));
                    let _ = SetWindowPlacement(um.1, &inicio);
                    let _ = SetWindowPlacement(um.1, &inicio);
                    passar(500);
                }
            }
            let _ = na_tela;
        }
        encaixe::esperar(Duration::from_secs(1));
        drop((um, dois));
        drop(arranjo);
        assert!(n.0.is_empty(), "falhou: {:?}", n.0);
    }
}

/// O modo agressivo e a faixa reservada, numa tela só. `-- --ignored agressivo_de_verdade --nocapture`
#[test]
#[ignore = "toma a frente por um instante e encolhe a área livre"]
fn agressivo_de_verdade() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut n = Notas::default();
        let frente = GetForegroundWindow();
        let t = encaixe::telas()[0];
        let f = Filho::nascer("ajudante agressivo");
        encaixe::nascer_em("x".into(), t.alca, true);
        encaixe::assumir(f.1 .0 as usize);
        passar(900);
        n.ver("a janela nova nasce maximizada", IsZoomed(f.1).as_bool(), f.visto());
        n.ver("e na frente", GetForegroundWindow() == f.1, GetForegroundWindow());
        crate::alternar::forcar(f.1 .0 as usize);
        passar(900);
        n.ver("forçar mata o programa", !IsWindow(f.1).as_bool(), ());
        let _ = SetForegroundWindow(frente);

        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
        let r = RECT { top: t.livre.bottom - 60, bottom: t.livre.bottom, ..t.livre };
        encaixe::reservar(h, r);
        passar(900);
        let com = encaixe::telas()[0].livre;
        n.ver("a faixa reservada tira espaço das maximizadas", com.bottom == t.livre.bottom - 60, com);
        encaixe::devolver(h);
        encaixe::esperar(Duration::from_secs(2));
        passar(900);
        n.ver("devolvida, a área livre volta", encaixe::telas()[0].livre == t.livre, encaixe::telas()[0].livre);
        let _ = DestroyWindow(h);
        assert!(n.0.is_empty(), "falhou: {:?}", n.0);
    }
}

/// A tela (ou um pedaço dela) num BMP, para conferir aos olhos.
unsafe fn foto(r: RECT, nome: &str) {
    use windows::Win32::Graphics::Gdi::*;
    let Some(pasta) = std::env::var_os("TUNGSTEN_FOTOS") else { return };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let tela = GetDC(None);
    let mem = CreateCompatibleDC(tela);
    let bmp = CreateCompatibleBitmap(tela, w, h);
    let velho = SelectObject(mem, bmp);
    let _ = BitBlt(mem, 0, 0, w, h, tela, r.left, r.top, SRCCOPY | CAPTUREBLT);
    SelectObject(mem, velho);
    let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (w * h * 4) as usize];
    GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    let _ = DeleteObject(bmp);
    let _ = DeleteDC(mem);
    ReleaseDC(None, tela);
    let mut out = b"BM".to_vec();
    for v in [54 + px.len() as u32, 0, 54, 40, w as u32, (-h) as u32, 1 | 32 << 16, 0, px.len() as u32, 0, 0, 0, 0] { out.extend(v.to_le_bytes()); }
    out.extend(px);
    let _ = std::fs::write(std::path::Path::new(&pasta).join(nome), out);
}

unsafe fn janelas_da_classe(classe: windows::core::PCWSTR) -> Vec<(HWND, RECT, bool)> {
    let (mut v, mut h) = (Vec::new(), HWND::default());
    while let Ok(p) = FindWindowExW(None, h, classe, None) {
        if p.0.is_null() { break; }
        h = p;
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        v.push((h, r, IsWindowVisible(h).as_bool()));
    }
    v
}

/// O APP INTEIRO, o executável de `TUNGSTEN_EXE`, com as preferências de quem usa a máquina e
/// duas telas ligadas: os botões entram pela porta de teste (`tortura.on` na pasta de dados).
#[test]
#[ignore = "abre o Tungsten de verdade e toma as telas por um minuto"]
fn app_de_verdade() {
    struct App(std::process::Child, HWND);
    impl Drop for App {
        fn drop(&mut self) {
            unsafe { let _ = PostMessageW(self.1, WM_CLOSE, WPARAM(0), LPARAM(0)); }
            let fim = Instant::now() + Duration::from_secs(10);
            while Instant::now() < fim { if let Ok(Some(_)) = self.0.try_wait() { return; } passar(100); }
            eprintln!("FALHA o app não fechou sozinho");
            let _ = self.0.kill();
        }
    }
    let exe = std::env::var("TUNGSTEN_EXE").expect("TUNGSTEN_EXE");
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        assert!(FindWindowW(w!("vitrine"), None).is_err(), "feche o Tungsten antes");
        let mut n = Notas::default();
        let livre_antes = encaixe::telas();
        let mut arranjo = Arranjo::de_agora();
        let ligadas = crate::monitors::list();
        if ligadas.len() < 2 {
            let id = crate::monitor_activation::available(&ligadas).into_iter().find(|m| m.rect == RECT::default()).map(|m| m.id).expect("não há segunda tela no cabo");
            arranjo.2 = true;
            eprintln!("ativar: {:?}", crate::monitor_activation::enable(&id, false));
            passar(4000);
        }
        let t = encaixe::telas();
        assert!(t.len() >= 2);
        // Em quantas telas há uma barra do Windows à vista. Não é a conta das janelas: o
        // Explorer guarda as de telas que já foram desligadas, empilhadas no mesmo lugar.
        let do_windows = || {
            let vistas: Vec<RECT> = [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")].into_iter().flat_map(|c| janelas_da_classe(c)).filter(|b| b.2).map(|b| b.1).collect();
            encaixe::telas().iter().filter(|t| vistas.iter().any(|r| r.left >= t.tudo.left && r.right <= t.tudo.right && r.bottom <= t.tudo.bottom && r.top >= t.tudo.top)).count()
        };
        let (windows_antes, livres) = (do_windows(), t.iter().map(|t| t.livre).collect::<Vec<_>>());
        let saida = std::fs::File::create(std::env::temp_dir().join("tungsten-app-de-verdade.log")).unwrap();
        let filho = std::process::Command::new(&exe).args(std::env::var("TUNGSTEN_ARGS").unwrap_or_default().split_whitespace())
            .env("VITRINE_DIAG", "1").stdout(std::process::Stdio::null()).stderr(saida).spawn().unwrap();
        let mut app = App(filho, HWND::default());
        let fim = Instant::now() + Duration::from_secs(30);
        while Instant::now() < fim && app.1 .0.is_null() { passar(100); app.1 = FindWindowW(w!("vitrine"), None).unwrap_or_default(); }
        passar(16000);
        let h = app.1;
        let do_app = crate::monitors::of_window(h).0 as isize;
        let console = *t.iter().find(|x| x.alca == do_app).unwrap();
        let outra = *t.iter().find(|x| x.alca != do_app).unwrap();
        eprintln!("console {:?}; outra {:?}; barras do Windows {windows_antes}", console.tudo, outra.tudo);
        n.ver("o app abre na frente", GetForegroundWindow() == h, GetForegroundWindow());
        foto(console.tudo, "1-inicio.bmp");
        let botao = |k: usize| { let _ = PostMessageW(h, WM_APP + 12, WPARAM(k), LPARAM(0)); passar(450); };
        let guia = || { let _ = PostMessageW(h, WM_APP + 10, WPARAM(0), LPARAM(0)); passar(1500); };
        let barras = || janelas_da_classe(w!("tungsten-barra-console")).into_iter().filter(|b| b.2).collect::<Vec<_>>();
        let na = |t: &encaixe::Tela| barras().into_iter().find(|b| b.1.left == t.tudo.left && b.1.right == t.tudo.right);

        /* ---- para a área de trabalho: a troca de aplicativo, o segundo botão ---- */
        let um = Filho::nascer("ajudante um");
        let _ = SetForegroundWindow(h);
        let desktop = || { botao(14); passar(900); botao(7); botao(9); botao(0); passar(2500); };
        desktop();
        n.ver("a dashboard sai", !IsWindowVisible(h).as_bool(), ());
        n.ver("uma barra do Tungsten em cada tela", na(&console).is_some() && na(&outra).is_some(), barras());
        n.ver("nenhuma barra do Windows", do_windows() == 0, do_windows());
        for (i, t) in t.iter().enumerate() { foto(t.tudo, &format!("2-trabalho-{i}.bmp")); }

        /* ---- o controle nas barras ---- */
        guia();
        n.ver("o Xbox leva o foco à barra do console", na(&console).is_some_and(|b| b.0 == GetForegroundWindow()), GetForegroundWindow());
        botao(5);
        n.ver("RB passa para a barra da outra tela", na(&outra).is_some_and(|b| b.0 == GetForegroundWindow()), GetForegroundWindow());
        botao(4);
        n.ver("LB volta", na(&console).is_some_and(|b| b.0 == GetForegroundWindow()), GetForegroundWindow());
        foto(console.tudo, "3-foco.bmp");
        botao(10);
        passar(1200);
        n.ver("Menu junta as janelas nesta tela", um.tela() == console.alca, um.visto());
        botao(10);
        passar(1200);
        botao(1);
        passar(600);
        n.ver("B larga a barra, que continua à vista", barras().len() == t.len() && barras().iter().all(|b| b.0 != GetForegroundWindow()), GetForegroundWindow());

        /* ---- uma tela some e volta com o app rodando ---- */
        if arranjo.2 {
            let id = crate::monitors::list().into_iter().find(|m| !m.primary).map(|m| m.id).unwrap();
            eprintln!("desligar a segunda: código {}", arranjo.voltar());
            passar(6000);
            n.ver("sem a segunda tela: uma barra só", barras().len() == 1, barras());
            eprintln!("religar: {:?}", crate::monitor_activation::enable(&id, false));
            passar(8000);
            n.ver("de volta: as duas barras", barras().len() == 2 && do_windows() == 0, (barras(), do_windows()));
        }

        /* ---- de volta para a dashboard ---- */
        botao(14);
        passar(2500);
        n.ver("segurar o Xbox traz a dashboard", IsWindowVisible(h).as_bool() && GetForegroundWindow() == h, GetForegroundWindow());
        n.ver("as barras do Tungsten saem", barras().is_empty(), barras());
        foto(RECT { ..encaixe::telas().iter().find(|x| x.alca == crate::monitors::of_window(h).0 as isize).unwrap().tudo }, "4-volta.bmp");
        botao(1);
        for _ in 0..6 { desktop(); botao(14); passar(700); botao(1); }
        n.ver("seis idas e voltas seguidas, sem travar", SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None).0 != 0 && IsWindowVisible(h).as_bool(), ());
        desktop();
        n.ver("e as barras ainda entram", barras().len() == 2 && do_windows() == 0, (barras(), do_windows()));
        drop(app);
        passar(2500);
        n.ver("fechado, as barras do Windows e a área livre voltam", do_windows() == windows_antes && encaixe::telas().iter().map(|t| t.livre).eq(livres.iter().copied()), (do_windows(), encaixe::telas()));
        drop(um);
        drop(arranjo);
        passar(2500);
        n.ver("e o arranjo é o de antes", encaixe::telas().iter().map(|t| t.livre).eq(livre_antes.iter().map(|t| t.livre)), encaixe::telas());
        assert!(n.0.is_empty(), "falhou: {:?}", n.0);
    }
}
