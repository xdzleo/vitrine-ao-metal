//! O MOUSE DO CONTROLE NO MODO LIVRE: a Tungsten soltou a tela (a pessoa escolheu um
//! aplicativo na troca de aplicativo, a área de trabalho, ou minimizou), e o controle
//! vira mouse e teclado, como o modo desktop da Steam.
//!
//! Lê o controle inteiro (`input::bruto`) a 250 Hz, no ritmo dele, e não pelos eventos
//! da navegação: o mouse precisa saber se o A ainda está apertado (arrastar), dos dois
//! analógicos e dos gatilhos.
//!
//! Analógico esquerdo: cursor. Direito: rolar (nos dois sentidos). A ou RT: clique
//! esquerdo (segurado arrasta). B ou LT: clique direito. X: apagar. Y: teclado. L3:
//! clique do meio. LB/RB: voltar e avançar (navegador, Explorer). Direcional: setas, com
//! repetição. Menu: Enter. View: Esc. View + Menu segurados: liga/desliga o mouse.
//! O botão Xbox/PS continua da Tungsten: ela volta, e o modo livre acaba.
//!
//! Também é o mouse das janelas que o assistente da Tungsten apresenta em modo mouse
//! (launchers de jogos, avisos): aí LB, RB e Menu continuam do assistente (fechar,
//! rolar, minimizar). O teclado é o `teclado_flutuante`, por cima do aplicativo.
use crate::input::{self, bit, Bruto};
use crate::teclado_flutuante;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A Tungsten soltou a tela: o mouse do controle pode agir.
pub static LIVRE: AtomicBool = AtomicBool::new(false);
/// O processo do jogo aberto pela Tungsten (0 sem jogo): nunca é mexido.
pub static JOGO_PID: AtomicU32 = AtomicU32::new(0);
/// A pessoa desligou o mouse (View + Menu). Vale até ligar de novo.
static DESLIGADO: AtomicBool = AtomicBool::new(false);
/// O assistente da Tungsten tem o controle (janela apresentada): ele tem o mouse dele.
pub static ASSISTENTE: AtomicBool = AtomicBool::new(false);
/// A janela que o assistente apresenta em modo mouse (0 sem): o mouse daqui é o dela.
pub static ASSISTENTE_MOUSE: AtomicUsize = AtomicUsize::new(0);
/// O mouse está agindo na janela do assistente: a Tungsten não repassa os botões ao
/// mouse antigo dele (só LB, RB e Menu, que são do assistente).
pub static NO_ASSISTENTE: AtomicBool = AtomicBool::new(false);
static TUNGSTEN: AtomicUsize = AtomicUsize::new(0);

#[link(name = "user32")]
extern "system" {
    fn MessageBeep(tipo: u32) -> i32;
}

/* ---------------- a conta do movimento (pura, testada) ---------------- */

/// Zona morta redonda: a direção vem do vetor inteiro, e não de cada eixo (a quadrada
/// prendia as diagonais). Devolve o vetor já na curva, de 0 a 1 de tamanho.
pub fn curva(x: f32, y: f32, morta: f32) -> (f32, f32) {
    if !x.is_finite() || !y.is_finite() {
        return (0., 0.);
    }
    let tamanho = (x * x + y * y).sqrt();
    if tamanho <= morta {
        return (0., 0.);
    }
    // A borda é 0,95: controle gasto não chega a 1, e a velocidade máxima tem de existir.
    let m = ((tamanho - morta) / (0.95 - morta)).clamp(0., 1.);
    /* PRECISÃO EMBAIXO, VELOCIDADE EM CIMA: um pedaço linear deixa o começo responder
     * na hora (sem a sensação de "grudado"), e a potência dá o controle fino. */
    let k = 0.12 * m + 0.88 * m.powf(2.4);
    (x / tamanho * k, y / tamanho * k)
}

/// Pixels por segundo, com o analógico no fim: a tela inteira de altura em menos de um
/// segundo, em qualquer resolução (a velocidade fixa de antes era lenta em 4K).
pub fn velocidade(altura_tela: f32) -> f32 {
    altura_tela.max(480.) * 1.15
}

/// O empurrão de segurar no fim: depois de 0,25 s com o analógico todo, a velocidade
/// sobe até o dobro em meio segundo, para atravessar telas grandes.
pub fn empurrao(no_fim: f32) -> f32 {
    1. + ((no_fim - 0.25) / 0.5).clamp(0., 1.)
}

/// A roda: unidades por segundo (120 é um dente) no fim do analógico direito.
pub const RODA_MAX: f32 = 2400.;

/* ---------------- o trabalho ---------------- */

pub fn iniciar(tungsten: HWND) {
    TUNGSTEN.store(tungsten.0 as usize, Ordering::Release);
    let _ = std::thread::Builder::new().name("vitrine-mouse".into()).spawn(move || unsafe { laco() });
}

struct Estado {
    antes: Bruto,
    ativo: bool,
    /// Agindo na janela do assistente (e não no modo livre).
    assistente: bool,
    pos: (f64, f64),
    ultimo: Option<(i32, i32)>,
    no_fim: f32,
    roda: (f32, f32),
    esquerdo: bool,
    direito: bool,
    meio: bool,
    seta: Option<(VIRTUAL_KEY, Instant)>,
    /// Desde quando View e Menu estão juntos, e se o combo já valeu.
    combo: Option<(Instant, bool)>,
    /// View e Menu foram apertados juntos desde que os dois estavam soltos: soltar um
    /// deles não é Enter nem Esc.
    combo_sujo: bool,
    teclado_em: Option<Instant>,
    conferido: Instant,
    /// O teclado: a direção segurada e quando ela anda de novo; os gatilhos (Maiúsculas,
    /// Símbolos) apertados.
    nav: Option<((i32, i32), Instant)>,
    lt: bool,
    rt: bool,
    /* OS BOTÕES QUE JÁ ESTAVAM APERTADOS quando o mouse ligou (ou o teclado fechou) só
     * valem depois de soltos. O A que escolhe o aplicativo na troca ainda está apertado
     * quando o modo livre começa: virava um clique onde o cursor estivesse — em cima da
     * Tungsten, atrás do aplicativo, e ela voltava para a frente. */
    travados: u32,
    gatilhos_travados: (bool, bool),
    /// O modo livre na última conferência: ao entrar nele com o mouse recusado, o registro
    /// anota o motivo (sem isto, "escolhi o app e o mouse não ligou" não deixava rastro).
    livre: bool,
}

/// Trava o que está apertado agora: só volta a valer depois de solto.
fn travar(e: &mut Estado, b: &Bruto) {
    e.travados = b.botoes;
    e.gatilhos_travados = (b.lt >= 0.35, b.rt >= 0.35);
    e.antes.botoes &= !e.travados;
    if e.gatilhos_travados.0 {
        e.antes.lt = 0.;
    }
    if e.gatilhos_travados.1 {
        e.antes.rt = 0.;
    }
}

/// O controle como o mouse o vê: sem os botões travados (e destrava os soltos).
fn sem_travados(e: &mut Estado, b: &Bruto) -> Bruto {
    e.travados &= b.botoes;
    if b.lt < 0.35 {
        e.gatilhos_travados.0 = false;
    }
    if b.rt < 0.35 {
        e.gatilhos_travados.1 = false;
    }
    let mut m = *b;
    m.botoes &= !e.travados;
    if e.gatilhos_travados.0 {
        m.lt = 0.;
    }
    if e.gatilhos_travados.1 {
        m.rt = 0.;
    }
    m
}

unsafe fn laco() {
    use windows::Win32::System::Threading::*;
    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    // Espera de alta resolução: o `sleep` comum do Windows dorme 15 ms, o que dá um cursor aos trancos.
    let relogio = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok();
    let mut e = Estado {
        antes: Bruto::default(),
        ativo: false,
        pos: (0., 0.),
        ultimo: None,
        no_fim: 0.,
        roda: (0., 0.),
        esquerdo: false,
        direito: false,
        meio: false,
        seta: None,
        combo: None,
        combo_sujo: false,
        teclado_em: None,
        conferido: Instant::now() - Duration::from_secs(1),
        assistente: false,
        nav: None,
        lt: false,
        rt: false,
        travados: 0,
        gatilhos_travados: (false, false),
        livre: false,
    };
    let mut quando = Instant::now();
    loop {
        match relogio {
            Some(r) => {
                let vence = -40_000i64; // 4 ms, em unidades de 100 ns (negativo: relativo)
                if SetWaitableTimer(r, &vence, 0, None, None, false).is_ok() {
                    let _ = WaitForSingleObject(r, 50);
                } else {
                    std::thread::sleep(Duration::from_millis(4));
                }
            }
            None => std::thread::sleep(Duration::from_millis(4)),
        }
        let agora = Instant::now();
        let dt = (agora - quando).as_secs_f32().min(0.05);
        quando = agora;
        teclado_flutuante::bombear();
        let cru = input::bruto();
        // A permissão é conferida a cada 100 ms: ler a janela da frente a 250 Hz é desperdício.
        if agora - e.conferido >= Duration::from_millis(100) || (e.ativo && !e.assistente && !LIVRE.load(Ordering::Acquire)) {
            e.conferido = agora;
            let (modo, motivo) = pode_agir_porque();
            let pode = modo.is_some();
            // Só o que interessa: no modo livre (ou acabando de sair dele).
            let livre = LIVRE.load(Ordering::Acquire);
            if pode != e.ativo && (livre || e.ativo) {
                anotar(pode, motivo);
            } else if livre && !e.livre && !pode {
                anotar(false, motivo);
            }
            e.livre = livre;
            if pode != e.ativo || modo.is_some_and(|a| a != e.assistente) {
                if !pode {
                    soltar_tudo(&mut e);
                }
                if pode {
                    travar(&mut e, &cru);
                }
                e.ativo = pode;
                e.assistente = modo.unwrap_or(false);
                e.ultimo = None;
                NO_ASSISTENTE.store(pode && e.assistente, Ordering::Release);
            }
            // O teclado fecha quando a janela dele sai da frente (o botão Xbox, outro app).
            if teclado_flutuante::aberto() && (!pode || GetAncestor(GetForegroundWindow(), GA_ROOT) != teclado_flutuante::alvo()) {
                teclado_flutuante::fechar();
            }
        }
        combo(&mut e, &cru, agora);
        let b = sem_travados(&mut e, &cru);
        if e.ativo && b.ligado {
            if teclado_flutuante::aberto() {
                passo_teclado(&mut e, &b, agora);
                roda(&mut e, &b, dt);
                // Fechou com um botão (B, View, Menu): ele não vira clique ao soltar.
                if !teclado_flutuante::aberto() {
                    travar(&mut e, &cru);
                }
            } else {
                passo(&mut e, &b, dt, agora);
            }
        }
        // Só depois do passo: o último dos dois a soltar ainda não pode virar Enter/Esc.
        if b.botoes & (bit::VIEW | bit::MENU) == 0 {
            e.combo_sujo = false;
        }
        e.antes = b;
    }
}

/// View + Menu segurados meio segundo: liga ou desliga o mouse (um jogo que a Tungsten
/// não reconheceu, por exemplo). Um som diz qual.
unsafe fn combo(e: &mut Estado, b: &Bruto, agora: Instant) {
    let os_dois = b.botoes & (bit::VIEW | bit::MENU) == (bit::VIEW | bit::MENU);
    if os_dois {
        e.combo_sujo = true;
    }
    match (os_dois, e.combo) {
        (true, None) => e.combo = Some((agora, false)),
        (true, Some((desde, false))) if agora - desde >= Duration::from_millis(500) => {
            let desligar = !DESLIGADO.load(Ordering::Acquire);
            DESLIGADO.store(desligar, Ordering::Release);
            let _ = MessageBeep(if desligar { MB_ICONHAND.0 } else { MB_OK.0 });
            e.combo = Some((desde, true));
            if desligar {
                soltar_tudo(e);
            }
        }
        (false, _) => e.combo = None,
        _ => {}
    }
}

/// O mouse pode agir? `Some(true)`: na janela que o assistente apresenta em modo mouse;
/// `Some(false)`: no modo livre, com a janela da frente que não é jogo nem a Tungsten.
unsafe fn pode_agir() -> Option<bool> {
    pode_agir_porque().0
}

/// `pode_agir` com o motivo, para o registro (`anotar`).
unsafe fn pode_agir_porque() -> (Option<bool>, &'static str) {
    if DESLIGADO.load(Ordering::Acquire) {
        return (None, "desligado pelo View+Menu");
    }
    // O aviso do Firewall é respondido com A e B (ver `aviso_firewall`): aqui eles seriam
    // um clique onde o cursor estivesse, por baixo do aviso.
    if crate::aviso_firewall::PENDENTE.load(Ordering::Acquire) {
        return (None, "aviso do Firewall na tela");
    }
    let frente = GetAncestor(GetForegroundWindow(), GA_ROOT);
    let apresentada = ASSISTENTE_MOUSE.load(Ordering::Acquire);
    if apresentada != 0 && frente.0 as usize == apresentada {
        return (Some(true), "");
    }
    if !LIVRE.load(Ordering::Acquire) {
        return (None, "fora do modo livre");
    }
    if ASSISTENTE.load(Ordering::Acquire) {
        return (None, "janela apresentada pelo assistente");
    }
    if frente.0.is_null() {
        return (Some(false), "");
    }
    // A barra do console na frente sem foco (um clique nela, ou o B sem para onde voltar):
    // é a barra de tarefas, o mouse continua. Em foco, o controle é dela.
    if crate::barra_console::e_barra(frente.0 as usize) {
        return if crate::barra_console::EM_FOCO.load(Ordering::Acquire) { (None, "barra do console em foco") } else { (Some(false), "") };
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(frente, Some(&mut pid));
    if pid == std::process::id() || frente.0 as usize == TUNGSTEN.load(Ordering::Acquire) {
        return (None, "janela do Tungsten na frente");
    }
    // O "jogo" aberto pela Tungsten às vezes é o launcher dele: uma interface de
    // aplicativo (web, WPF, Qt) é para mouse, mesmo sendo o processo do jogo.
    let jogo = JOGO_PID.load(Ordering::Acquire);
    if jogo != 0 && pid == jogo && !interface_de_app(frente) {
        return (None, "jogo aberto pela Tungsten na frente");
    }
    if parece_jogo(frente) { (None, "janela da frente parece jogo") } else { (Some(false), "") }
}

/// O REGISTRO DO MOUSE: no modo livre, cada vez que o mouse do controle se desliga ou volta,
/// uma linha em `mouse.log` com o motivo e a janela da frente. "Às vezes para do nada" só
/// se resolve com isso na mão. Pequeno: passou de 256 KB, recomeça.
fn anotar(ligado: bool, motivo: &str) {
    use std::io::Write;
    let caminho = crate::emulators::directory().join("mouse.log");
    let frente = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
    let mut classe = [0u16; 128];
    let n = unsafe { GetClassNameW(frente, &mut classe) }.max(0) as usize;
    let exe = unsafe { crate::bridge_win::target(frente) }.map(|t| t.exe).unwrap_or_default();
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(frente, &mut r) };
    let agora = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let linha = format!(
        "{:02}:{:02}:{:02} {} {} | frente {} [{},{},{},{}] {}\n",
        agora.wHour, agora.wMinute, agora.wSecond,
        if ligado { "LIGOU" } else { "DESLIGOU" }, motivo,
        String::from_utf16_lossy(&classe[..n]), r.left, r.top, r.right, r.bottom, exe
    );
    if caminho.metadata().is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&caminho);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&caminho) {
        let _ = f.write_all(linha.as_bytes());
    }
}

/// A classe da janela é de um kit de interface de aplicativo (launchers: Tauri, Electron
/// e CEF, WPF, WinForms, Qt). Jogos desenham na janela deles (Unity, Unreal, SDL).
pub fn classe_de_app(classe: &str) -> bool {
    classe == "Tauri Window"
        || classe.starts_with("Chrome_WidgetWin_")
        || classe == "CefBrowserWindow"
        || classe.starts_with("HwndWrapper[")
        || classe.starts_with("WindowsForms10.")
        || (classe.starts_with("Qt") && classe.contains("QWindow"))
}

pub unsafe fn interface_de_app(janela: HWND) -> bool {
    let mut nome = [0u16; 128];
    let n = GetClassNameW(janela, &mut nome);
    n > 0 && classe_de_app(&String::from_utf16_lossy(&nome[..n as usize]))
}

/// Um jogo que a Tungsten não abriu: tela cheia sem moldura (o jeito de todo jogo), ou
/// um programa da pasta de jogos da Steam. A área de trabalho nunca é jogo, nem uma
/// interface de aplicativo (o navegador em tela cheia, um launcher).
unsafe fn parece_jogo(janela: HWND) -> bool {
    if crate::monitors::is_shell(janela) || interface_de_app(janela) {
        return false;
    }
    let estilo = GetWindowLongW(janela, GWL_STYLE) as u32;
    let mut r = RECT::default();
    if GetWindowRect(janela, &mut r).is_ok() {
        if let Some(tela) = crate::monitors::rect_of(crate::monitors::of_window(janela)) {
            let cobre = r.left <= tela.left && r.top <= tela.top && r.right >= tela.right && r.bottom >= tela.bottom;
            if cobre && estilo & WS_CAPTION.0 != WS_CAPTION.0 {
                return true;
            }
        }
    }
    let exe = crate::bridge_win::target(janela).map(|t| t.exe.to_ascii_lowercase()).unwrap_or_default();
    exe.contains("\\steamapps\\common\\") || exe.contains("\\xboxgames\\")
}

unsafe fn passo(e: &mut Estado, b: &Bruto, dt: f32, agora: Instant) {
    /* ---- o cursor ---- */
    let (vx, vy) = curva(b.lx, b.ly, 0.12);
    let todo = (b.lx * b.lx + b.ly * b.ly).sqrt() >= 0.93;
    e.no_fim = if todo { e.no_fim + dt } else { 0. };
    if vx != 0. || vy != 0. {
        let mut atual = POINT::default();
        let _ = GetCursorPos(&mut atual);
        // O mouse de verdade mexeu (ou é o primeiro passo): parte de onde o cursor está.
        if e.ultimo != Some((atual.x, atual.y)) {
            e.pos = (atual.x as f64, atual.y as f64);
        }
        let tela = crate::monitors::rect_of(windows::Win32::Graphics::Gdi::MonitorFromPoint(atual, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST));
        let altura = tela.map_or(1080, |t| t.bottom - t.top) as f32;
        let v = velocidade(altura) * empurrao(e.no_fim) * dt;
        e.pos.0 += (vx * v) as f64;
        e.pos.1 += (vy * v) as f64;
        // Dentro da área de trabalho inteira (todas as telas).
        let (vl, vt) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1), GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1));
        e.pos.0 = e.pos.0.clamp(vl as f64, (vl + vw - 1) as f64);
        e.pos.1 = e.pos.1.clamp(vt as f64, (vt + vh - 1) as f64);
        let (nx, ny) = (e.pos.0.round() as i32, e.pos.1.round() as i32);
        if (nx, ny) != (atual.x, atual.y) {
            mover_para(nx, ny);
        }
        e.ultimo = Some((nx, ny));
    }

    roda(e, b, dt);
    botoes(e, b, agora);
}

/// A roda, suave: frações de dente, que os programas de hoje entendem.
unsafe fn roda(e: &mut Estado, b: &Bruto, dt: f32) {
    let (rx, ry) = curva(b.rx, b.ry, 0.15);
    e.roda.0 += rx * RODA_MAX * dt;
    e.roda.1 += -ry * RODA_MAX * dt;
    if rx == 0. {
        e.roda.0 = 0.;
    }
    if ry == 0. {
        e.roda.1 = 0.;
    }
    let (h, v) = (e.roda.0.trunc() as i32, e.roda.1.trunc() as i32);
    if v != 0 {
        e.roda.1 -= v as f32;
        enviar(&[mouse(0, 0, MOUSEEVENTF_WHEEL, v as u32)]);
    }
    if h != 0 {
        e.roda.0 -= h as f32;
        enviar(&[mouse(0, 0, MOUSEEVENTF_HWHEEL, h as u32)]);
    }
}

unsafe fn botoes(e: &mut Estado, b: &Bruto, agora: Instant) {
    /* ---- os botões: apertado desce, solto sobe ---- */
    let combo = b.botoes & (bit::VIEW | bit::MENU) == (bit::VIEW | bit::MENU);
    let esquerdo = b.botoes & bit::A != 0 || b.rt >= if e.esquerdo { 0.35 } else { 0.55 };
    let direito = b.botoes & bit::B != 0 || b.lt >= if e.direito { 0.35 } else { 0.55 };
    let meio = b.botoes & bit::L3 != 0;
    if esquerdo != e.esquerdo {
        e.esquerdo = esquerdo;
        enviar(&[mouse(0, 0, if esquerdo { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }, 0)]);
        // Soltou o clique: se caiu num campo de texto, o teclado abre sozinho.
        if !esquerdo {
            e.teclado_em = Some(agora + Duration::from_millis(180));
        }
    }
    if direito != e.direito {
        e.direito = direito;
        enviar(&[mouse(0, 0, if direito { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_RIGHTUP }, 0)]);
    }
    if meio != e.meio {
        e.meio = meio;
        enviar(&[mouse(0, 0, if meio { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_MIDDLEUP }, 0)]);
    }
    let subiu = |m: u32| b.botoes & m != 0 && e.antes.botoes & m == 0;
    if !combo {
        if subiu(bit::X) {
            tecla(VK_BACK, None);
        }
        // No assistente, LB e RB são dele (juntos fecham a janela).
        if !e.assistente {
            if subiu(bit::LB) && b.botoes & bit::RB == 0 {
                tecla(VK_LEFT, Some(VK_MENU));
            }
            if subiu(bit::RB) && b.botoes & bit::LB == 0 {
                tecla(VK_RIGHT, Some(VK_MENU));
            }
        }
    }
    // Menu e View valem ao soltar: assim o combo dos dois não vira Enter nem Esc.
    let desceu = |m: u32| b.botoes & m == 0 && e.antes.botoes & m != 0;
    if !e.combo_sujo {
        if desceu(bit::MENU) && !e.assistente {
            tecla(VK_RETURN, None);
        }
        if desceu(bit::VIEW) {
            tecla(VK_ESCAPE, None);
        }
    }
    if subiu(bit::Y) {
        e.teclado_em = None;
        abrir_teclado(e, campo_de_texto().map(|c| c.1));
    }

    /* ---- o direcional: setas, com repetição como a do teclado ---- */
    let seta = [(bit::CIMA, VK_UP), (bit::BAIXO, VK_DOWN), (bit::ESQUERDA, VK_LEFT), (bit::DIREITA, VK_RIGHT)]
        .iter()
        .find(|(m, _)| b.botoes & m != 0)
        .map(|(_, k)| *k);
    match (seta, e.seta) {
        (Some(k), Some((antes, proxima))) if k == antes => {
            if agora >= proxima {
                tecla(k, None);
                e.seta = Some((k, agora + Duration::from_millis(45)));
            }
        }
        (Some(k), _) => {
            tecla(k, None);
            e.seta = Some((k, agora + Duration::from_millis(380)));
        }
        (None, _) => e.seta = None,
    }

    /* ---- o teclado que abre sozinho ---- */
    if e.teclado_em.is_some_and(|t| agora >= t) {
        e.teclado_em = None;
        if let Some((_, campo)) = campo_de_texto() {
            abrir_teclado(e, Some(campo));
        }
    }
}

/// Abre o teclado flutuante para a janela da frente. `campo`: onde está o campo de
/// texto, se se sabe (o teclado não o cobre).
unsafe fn abrir_teclado(e: &mut Estado, campo: Option<RECT>) {
    let frente = GetAncestor(GetForegroundWindow(), GA_ROOT);
    if frente.0.is_null() {
        return;
    }
    soltar_tudo(e);
    e.nav = None;
    e.lt = false;
    e.rt = false;
    teclado_flutuante::abrir(frente, campo);
}

/// O controle com o teclado aberto: o analógico e o direcional andam nas teclas, A
/// digita, B fecha, X apaga, Y é espaço, LT maiúsculas, RT símbolos, LB/RB andam com o
/// cursor do texto, Menu é Enter (e fecha), View fecha. Como no modo Xbox.
unsafe fn passo_teclado(e: &mut Estado, b: &Bruto, agora: Instant) {
    use teclado_flutuante::Saida;
    let subiu = |m: u32| b.botoes & m != 0 && e.antes.botoes & m == 0;
    let desceu = |m: u32| b.botoes & m == 0 && e.antes.botoes & m != 0;
    let (x, y) = (b.lx, b.ly);
    let dir = if b.botoes & bit::CIMA != 0 {
        Some((0, -1))
    } else if b.botoes & bit::BAIXO != 0 {
        Some((0, 1))
    } else if b.botoes & bit::ESQUERDA != 0 {
        Some((-1, 0))
    } else if b.botoes & bit::DIREITA != 0 {
        Some((1, 0))
    } else if x.abs().max(y.abs()) >= 0.5 {
        Some(if x.abs() > y.abs() { (x.signum() as i32, 0) } else { (0, y.signum() as i32) })
    } else {
        None
    };
    match (dir, e.nav) {
        (Some(d), Some((antes, proxima))) if d == antes => {
            if agora >= proxima {
                teclado_flutuante::mexer(|t| t.mover(d.0, d.1));
                e.nav = Some((d, agora + Duration::from_millis(85)));
            }
        }
        (Some(d), _) => {
            teclado_flutuante::mexer(|t| t.mover(d.0, d.1));
            e.nav = Some((d, agora + Duration::from_millis(320)));
        }
        (None, _) => e.nav = None,
    }
    let mut saida = None;
    if subiu(bit::A) {
        saida = teclado_flutuante::mexer(|t| {
            let tecla = t.tecla();
            t.apertar(tecla)
        })
        .flatten();
    }
    if subiu(bit::X) {
        saida = Some(Saida::Apagar);
    }
    if subiu(bit::Y) {
        saida = Some(Saida::Texto(" ".into()));
    }
    let lt = b.lt >= if e.lt { 0.35 } else { 0.55 };
    if lt && !e.lt {
        teclado_flutuante::mexer(|t| t.trocar_maiuscula());
    }
    e.lt = lt;
    let rt = b.rt >= if e.rt { 0.35 } else { 0.55 };
    if rt && !e.rt {
        teclado_flutuante::mexer(|t| t.trocar_pagina());
    }
    e.rt = rt;
    if subiu(bit::LB) && b.botoes & bit::RB == 0 {
        tecla(VK_LEFT, None);
    }
    if subiu(bit::RB) && b.botoes & bit::LB == 0 {
        tecla(VK_RIGHT, None);
    }
    if let Some(s) = saida {
        teclado_flutuante::enviar(&s);
    }
    if subiu(bit::B) {
        teclado_flutuante::fechar();
    }
    if !e.combo_sujo {
        if desceu(bit::MENU) {
            teclado_flutuante::enviar(&Saida::Enter);
            teclado_flutuante::fechar();
        }
        if desceu(bit::VIEW) {
            teclado_flutuante::fechar();
        }
    }
}

/// O campo de texto em foco, se há um: se é de senha, e onde está na tela. Pergunta
/// pela Automação de Interface (é o que acha os campos dentro de navegadores e apps novos).
#[allow(non_upper_case_globals)]
unsafe fn campo_de_texto() -> Option<(bool, RECT)> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Accessibility::*;
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    thread_local! {
        static UIA: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
    }
    let foco = UIA.with(|u| u.as_ref().and_then(|u| u.GetFocusedElement().ok()))?;
    let tipo = foco.CurrentControlType().ok()?;
    let editavel = match tipo {
        UIA_EditControlTypeId => true,
        UIA_ComboBoxControlTypeId => foco.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).is_ok(),
        _ => false,
    };
    if !editavel {
        return None;
    }
    if let Ok(valor) = foco.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
        if valor.CurrentIsReadOnly().is_ok_and(|r| r.as_bool()) {
            return None;
        }
    }
    let senha = foco.CurrentIsPassword().is_ok_and(|s| s.as_bool());
    Some((senha, foco.CurrentBoundingRectangle().unwrap_or_default()))
}

unsafe fn soltar_tudo(e: &mut Estado) {
    if e.esquerdo {
        enviar(&[mouse(0, 0, MOUSEEVENTF_LEFTUP, 0)]);
    }
    if e.direito {
        enviar(&[mouse(0, 0, MOUSEEVENTF_RIGHTUP, 0)]);
    }
    if e.meio {
        enviar(&[mouse(0, 0, MOUSEEVENTF_MIDDLEUP, 0)]);
    }
    e.esquerdo = false;
    e.direito = false;
    e.meio = false;
    e.seta = None;
    e.roda = (0., 0.);
    e.teclado_em = None;
}

/// Leva o cursor ao ponto (em pixels da área de trabalho inteira).
///
/// POSIÇÃO ABSOLUTA, e não "ande tanto": o movimento relativo passa pela aceleração do
/// mouse do Windows, e a mesma inclinação do analógico dava velocidades diferentes.
pub unsafe fn mover_para(x: i32, y: i32) {
    let (vl, vt) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
    let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2), GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2));
    let ax = ((x - vl) as f64 * 65535. / (vw - 1) as f64).round() as i32;
    let ay = ((y - vt) as f64 * 65535. / (vh - 1) as f64).round() as i32;
    enviar(&[mouse(ax, ay, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0)]);
}

/// Quando o controle mexeu no PC pela última vez (cursor, clique, seta, barra do console).
static ULTIMO_USO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn anotar_uso() {
    ULTIMO_USO.store(unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }, Ordering::Relaxed);
}
/// Quem está usando o PC agora está com o controle na mão, e não no mouse e teclado?
pub fn controle_em_uso() -> bool {
    let u = ULTIMO_USO.load(Ordering::Relaxed);
    u != 0 && unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }.saturating_sub(u) < 15_000
}

unsafe fn enviar(entradas: &[INPUT]) {
    anotar_uso();
    SendInput(entradas, std::mem::size_of::<INPUT>() as i32);
}

fn mouse(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS, data: u32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, dwFlags: flags, mouseData: data, ..Default::default() } } }
}

fn tecla_entrada(v: VIRTUAL_KEY, solta: bool) -> INPUT {
    // As setas são teclas "estendidas": sem a marca, viram as do teclado numérico.
    let estendida = matches!(v, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT);
    let mut flags = if solta { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if estendida {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: flags, ..Default::default() } } }
}

unsafe fn tecla(v: VIRTUAL_KEY, junto: Option<VIRTUAL_KEY>) {
    let mut lista = Vec::with_capacity(4);
    if let Some(j) = junto {
        lista.push(tecla_entrada(j, false));
    }
    lista.push(tecla_entrada(v, false));
    lista.push(tecla_entrada(v, true));
    if let Some(j) = junto {
        lista.push(tecla_entrada(j, true));
    }
    enviar(&lista);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zona_morta_redonda_e_diagonal_livre() {
        assert_eq!(curva(0.1, 0.05, 0.12), (0., 0.));
        assert_eq!(curva(f32::NAN, 0., 0.12), (0., 0.));
        // A diagonal fraca anda (na quadrada, cada eixo ficava abaixo da zona e travava).
        let (x, y) = curva(0.11, 0.11, 0.12);
        assert!(x > 0. && y > 0. && (x - y).abs() < 1e-6);
        // No fim, tamanho 1 em qualquer direção.
        let (x, y) = curva(0.7071, 0.7071, 0.12);
        assert!(((x * x + y * y).sqrt() - 1.).abs() < 1e-3);
        let (x, _) = curva(-1., 0., 0.12);
        assert!((x + 1.).abs() < 1e-6);
    }
    #[test]
    fn a_curva_sobe_sem_degraus_e_comeca_responsiva() {
        let mut antes = 0.;
        for i in 13..=95 {
            let (x, _) = curva(i as f32 / 100., 0., 0.12);
            assert!(x >= antes, "a curva desceu em {i}");
            antes = x;
        }
        // Logo depois da zona morta já anda (o pedaço linear), mas devagar.
        let (x, _) = curva(0.2, 0., 0.12);
        assert!(x > 0.005 && x < 0.05, "{x}");
    }
    #[test]
    fn o_a_da_troca_nao_vira_clique() {
        let mut e = Estado {
            antes: Bruto::default(), ativo: false, assistente: false, pos: (0., 0.), ultimo: None, no_fim: 0., roda: (0., 0.),
            esquerdo: false, direito: false, meio: false, seta: None, combo: None, combo_sujo: false, teclado_em: None,
            conferido: Instant::now(), nav: None, lt: false, rt: false, travados: 0, gatilhos_travados: (false, false), livre: false,
        };
        // O A (e o RT) ainda apertados quando o mouse liga: não contam.
        let apertado = Bruto { botoes: bit::A | bit::MENU, rt: 1., ligado: true, ..Default::default() };
        e.antes = apertado;
        travar(&mut e, &apertado);
        let visto = sem_travados(&mut e, &apertado);
        assert_eq!((visto.botoes, visto.rt), (0, 0.));
        // O Menu já não está no "antes": soltá-lo não é Enter.
        assert_eq!(e.antes.botoes & bit::MENU, 0);
        // Soltou: o próximo aperto vale.
        let solto = Bruto { ligado: true, ..Default::default() };
        let _ = sem_travados(&mut e, &solto);
        let de_novo = sem_travados(&mut e, &apertado);
        assert_eq!((de_novo.botoes & bit::A, de_novo.rt), (bit::A, 1.));
    }
    #[test]
    fn launchers_nao_sao_jogos() {
        // O Vodka (Tauri), Electron/CEF, WPF, WinForms e Qt: interface de aplicativo.
        for c in ["Tauri Window", "Chrome_WidgetWin_1", "CefBrowserWindow", "HwndWrapper[App;;abc]", "WindowsForms10.Window.8.app.0.1", "Qt5152QWindowIcon"] {
            assert!(classe_de_app(c), "{c}");
        }
        // Os jogos desenham na janela deles.
        for c in ["UnityWndClass", "UnrealWindow", "SDL_app", "GLFW30", "grcWindow", "Qt"] {
            assert!(!classe_de_app(c), "{c}");
        }
    }
    #[test]
    fn velocidade_acompanha_a_tela() {
        assert!(velocidade(2160.) > velocidade(1080.) * 1.9);
        assert_eq!(empurrao(0.1), 1.);
        assert_eq!(empurrao(2.), 2.);
    }
}
