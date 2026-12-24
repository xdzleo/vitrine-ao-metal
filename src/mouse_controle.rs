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
use crate::ponteiro::{self, Botao, Recado};
use crate::teclado_flutuante;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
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

/* A TUNGSTEN NA FRENTE COM O MODO LIVRE LIGADO. Fechado ou minimizado o aplicativo, o Windows
 * passa a frente para a Tungsten sem ela pedir: o mouse não age nela e ela, no modo livre,
 * ignorava os botões. O controle ficava morto até o botão Xbox. */
/// Desde quando (ms do Windows): o modo livre começou; a Tungsten está na frente (0 se não).
static LIVRE_DESDE: AtomicU64 = AtomicU64::new(0);
static FRENTE_DESDE: AtomicU64 = AtomicU64::new(0);
/// Outro programa já esteve na frente neste modo livre.
static SAIU: AtomicBool = AtomicBool::new(false);
static ABRINDO: AtomicBool = AtomicBool::new(false);

/// Um aplicativo foi pedido agora: até ele aparecer, a Tungsten na frente é só a espera.
pub fn abrindo() {
    ABRINDO.store(true, Ordering::Release);
}

/// `saiu`: o aplicativo já apareceu. Sem ele, só depois de 8 s (não abriu).
fn sobrou_na_frente(agora: u64, livre_desde: u64, frente_desde: u64, saiu: bool) -> bool {
    livre_desde != 0 && frente_desde != 0 && agora.saturating_sub(frente_desde) >= 250 && (saiu || agora.saturating_sub(livre_desde) >= 8000)
}

/// A Tungsten sobrou na frente no modo livre: o próximo botão é dela, e o modo livre acaba.
pub fn tungsten_esquecida() -> bool {
    LIVRE.load(Ordering::Acquire)
        && !ABRINDO.load(Ordering::Acquire)
        && sobrou_na_frente(relogio_ms(), LIVRE_DESDE.load(Ordering::Acquire), FRENTE_DESDE.load(Ordering::Acquire), SAIU.load(Ordering::Acquire))
}

fn relogio_ms() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// Anota quem está na frente, para `tungsten_esquecida`.
unsafe fn vigiar_a_frente(livre: bool, era_livre: bool) {
    if livre && (ABRINDO.load(Ordering::Acquire) || !era_livre) {
        LIVRE_DESDE.store(relogio_ms(), Ordering::Release);
        SAIU.store(false, Ordering::Release);
        ABRINDO.store(false, Ordering::Release);
    } else if !livre {
        // Limpo já aqui: no começo do próximo modo livre, o que sobrou deste o encerraria.
        LIVRE_DESDE.store(0, Ordering::Release);
        SAIU.store(false, Ordering::Release);
    }
    let frente = GetAncestor(GetForegroundWindow(), GA_ROOT);
    if !frente.0.is_null() && frente.0 as usize == TUNGSTEN.load(Ordering::Acquire) && IsWindowVisible(frente).as_bool() {
        let _ = FRENTE_DESDE.compare_exchange(0, relogio_ms(), Ordering::AcqRel, Ordering::Acquire);
        return;
    }
    FRENTE_DESDE.store(0, Ordering::Release);
    let mut pid = 0u32;
    GetWindowThreadProcessId(frente, Some(&mut pid));
    if pid != 0 && pid != std::process::id() {
        SAIU.store(true, Ordering::Release);
    }
}

#[link(name = "user32")]
extern "system" {
    fn MessageBeep(tipo: u32) -> i32;
}

/* ---------------- a conta do movimento (pura, testada) ---------------- */

/// A zona morta que a pessoa escolheu em Configurações > Controle, em % do curso. Zero de
/// fábrica: o ponteiro responde ao menor toque. Vale para o ponteiro e para a rolagem.
pub static ZONA_MORTA: AtomicU8 = AtomicU8::new(0);
/// Os passos do ajuste, em %.
pub const ZONAS: [u8; 9] = [0, 2, 4, 6, 8, 10, 15, 20, 30];
/// O passo seguinte; do último volta ao zero. Um valor escrito à mão vai para o próximo passo.
pub fn proxima_zona(atual: u8) -> u8 {
    ZONAS.iter().copied().find(|z| *z > atual).unwrap_or(0)
}
/// Um passo de um eixo de 8 bits: nesses controles o meio exato não existe, e o repouso chega
/// aqui como 0,004. Não é zona morta que se sinta: é o zero deles.
const CENTRO: f32 = 0.008;
fn morta() -> f32 {
    (ZONA_MORTA.load(Ordering::Relaxed).min(ZONAS[ZONAS.len() - 1]) as f32 / 100.).max(CENTRO)
}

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

/// Uma direção só na roda: o polegar nunca desce reto, e a sobra para o lado rolava a página
/// (ou voltava a anterior, nos navegadores) enquanto se lia. De propósito na diagonal, os dois.
fn eixos_da_roda(x: f32, y: f32) -> (f32, f32) {
    if x.abs() < y.abs() * 0.4 {
        (0., y)
    } else if y.abs() < x.abs() * 0.4 {
        (x, 0.)
    } else {
        (x, y)
    }
}

/// De onde o passo parte: a posição com fração, ou o cursor de verdade no eixo em que ele não
/// está onde foi deixado (o mouse mexeu, ou a borda segurou). POR EIXO: encostado na borda de
/// cima, recomeçar os dois apagava a fração do outro, e devagar o cursor não andava de lado.
fn partida(pos: (f64, f64), ultimo: Option<(i32, i32)>, atual: (i32, i32)) -> (f64, f64) {
    match ultimo {
        None => (atual.0 as f64, atual.1 as f64),
        Some(u) => (if u.0 == atual.0 { pos.0 } else { atual.0 as f64 }, if u.1 == atual.1 { pos.1 } else { atual.1 as f64 }),
    }
}

/// O botão a mandar. OS BOTÕES TROCADOS (mouse de canhoto): o `SendInput` é o botão de verdade,
/// e o Windows troca depois. Sem desfazer a troca, o A era o clique direito.
fn botao(flag: MOUSE_EVENT_FLAGS, trocado: bool) -> MOUSE_EVENT_FLAGS {
    match flag {
        MOUSEEVENTF_LEFTDOWN if trocado => MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_LEFTUP if trocado => MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_RIGHTDOWN if trocado => MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_RIGHTUP if trocado => MOUSEEVENTF_LEFTUP,
        f => f,
    }
}
pub fn botao_do_windows(flag: MOUSE_EVENT_FLAGS) -> MOUSE_EVENT_FLAGS {
    botao(flag, unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0)
}

/// O View + Menu segurado vale agora? SÓ ONDE HÁ MOUSE PARA DESLIGAR: com um jogo aberto, ele é
/// do jogo (nos emuladores é o atalho de sair), e desligava o mouse sem ninguém perceber. Na
/// volta à área de trabalho o controle não mexia nada, até a Tungsten reabrir.
fn combo_vale(ativo: bool, desligado: bool, lugar_de_mouse: bool) -> bool {
    ativo || (desligado && lugar_de_mouse)
}

/// O teclado abre sozinho depois deste clique? `novo`: o campo ganhou o foco agora. Só ter um
/// campo em foco não basta: clicar num botão que não toma o foco abria o teclado a cada clique.
fn abre_sozinho(campo: RECT, clique: POINT, novo: bool) -> bool {
    const FOLGA: i32 = 8;
    novo || campo.right <= campo.left
        || campo.bottom <= campo.top
        || (clique.x >= campo.left - FOLGA && clique.x < campo.right + FOLGA && clique.y >= campo.top - FOLGA && clique.y < campo.bottom + FOLGA)
}

/* ---------------- o trabalho ---------------- */

/// A thread do mouse está rodando; ela deve parar.
static RODANDO: AtomicBool = AtomicBool::new(false);
static PARAR: AtomicBool = AtomicBool::new(false);

pub fn iniciar(tungsten: HWND) {
    TUNGSTEN.store(tungsten.0 as usize, Ordering::Release);
    if !cfg!(test) {
        ponteiro::consertar();
    }
    RODANDO.store(true, Ordering::Release);
    if std::thread::Builder::new().name("vitrine-mouse".into()).spawn(move || unsafe { laco() }).is_err() {
        RODANDO.store(false, Ordering::Release);
    }
}

/// A Tungsten está saindo: solta o que está apertado. Reaberta no meio de um arrasto (a tela
/// mudou de tamanho), o botão do mouse ficava apertado no Windows sem ninguém para soltar.
pub fn encerrar() {
    PARAR.store(true, Ordering::Release);
    for _ in 0..60 {
        if !RODANDO.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    ponteiro::encerrar();
}

/* O CAMPO DE TEXTO É PROCURADO EM OUTRA THREAD. A pergunta espera o aplicativo responder (os
 * navegadores demoram na primeira vez, um travado leva segundos), e feita na thread do mouse
 * parava o cursor logo depois de cada clique. */
struct Procura {
    pedidos: std::sync::mpsc::Sender<u64>,
    respostas: std::sync::mpsc::Receiver<Resposta>,
}
struct Resposta {
    numero: u64,
    campo: Option<RECT>,
    novo: bool,
}
/// O pedido feito e ainda sem resposta.
#[derive(Clone, Copy)]
struct Espera {
    numero: u64,
    ate: Instant,
    /// O Y (abre de qualquer jeito) ou um clique (só se caiu num campo).
    manual: bool,
    clique: POINT,
    frente: usize,
}

fn procurar_campos() -> Option<Procura> {
    let (pedidos, chegam) = std::sync::mpsc::channel::<u64>();
    let (saem, respostas) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("vitrine-campo".into())
        .spawn(move || unsafe {
            let mut antes = None;
            while let Ok(mut numero) = chegam.recv() {
                // Só o último clique interessa.
                while let Ok(n) = chegam.try_recv() {
                    numero = n;
                }
                let (campo, novo) = campo_de_texto(&mut antes);
                if saem.send(Resposta { numero, campo, novo }).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(Procura { pedidos, respostas })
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
    /// O teclado estava aberto na volta passada.
    teclado_antes: bool,
    procura: Option<Procura>,
    espera: Option<Espera>,
    numero: u64,
    /// O cursor feito para o controle (ver `ponteiro`), e a altura da tela para a qual ele está
    /// ligado (`None`: o cursor é o do Windows).
    ponteiro: Option<std::sync::mpsc::Sender<Recado>>,
    ponteiro_em: Option<u32>,
    /// Onde o cursor ficou quando o analógico parou: saiu daí, é a mão no mouse de verdade.
    repouso: Option<(i32, i32)>,
    /// As Teclas para Mouse como a pessoa as tinha (ver `mostrar_cursor`).
    teclas_do_mouse: Option<windows::Win32::UI::Accessibility::MOUSEKEYS>,
}

impl Estado {
    fn novo() -> Self {
        Self {
            antes: Bruto::default(),
            ativo: false,
            assistente: false,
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
            conferido: Instant::now(),
            nav: None,
            lt: false,
            rt: false,
            travados: 0,
            gatilhos_travados: (false, false),
            livre: false,
            teclado_antes: false,
            procura: None,
            espera: None,
            numero: 0,
            ponteiro: None,
            ponteiro_em: None,
            repouso: None,
            teclas_do_mouse: None,
        }
    }
    fn segurando(&self) -> bool {
        self.esquerdo || self.direito || self.meio
    }
    fn ao_ponteiro(&self, r: Recado) {
        if let Some(p) = &self.ponteiro {
            let _ = p.send(r);
        }
    }
    /// O controle está com o mouse: o cursor é o dele, do tamanho desta tela.
    fn ligar_ponteiro(&mut self, altura: u32) {
        self.repouso = None;
        if self.ponteiro_em != Some(altura) {
            self.ponteiro_em = Some(altura);
            self.ao_ponteiro(Recado::Ligar { altura });
        }
    }
    fn desligar_ponteiro(&mut self) {
        self.repouso = None;
        if self.ponteiro_em.take().is_some() {
            self.ao_ponteiro(Recado::Desligar);
        }
    }
    /// A pessoa pegou no mouse de verdade? Com o analógico parado, o cursor saiu de onde estava.
    fn mouse_de_verdade(&mut self, cursor: (i32, i32), b: &Bruto) -> bool {
        if curva(b.lx, b.ly, morta()) != (0., 0.) {
            self.repouso = None;
            return false;
        }
        let antes = *self.repouso.get_or_insert(cursor);
        (cursor.0 - antes.0).abs() > 2 || (cursor.1 - antes.1).abs() > 2
    }
}

/// O teclado fechou (por um botão dele, ou porque a janela saiu da frente): o que está apertado
/// não vira clique.
fn conferir_fechado(e: &mut Estado, cru: &Bruto) {
    if e.teclado_antes && !teclado_flutuante::aberto() {
        e.teclado_antes = false;
        travar(e, cru);
    }
}

/// SEM MOUSE LIGADO, O WINDOWS ESCONDE O CURSOR: num PC de TV, só com o controle, ele andava e
/// clicava sem aparecer. Com as Teclas para Mouse ligadas ele aparece (o Sunshine faz igual).
/// Só enquanto o mouse do controle age, sem gravar nada, e volta como estava.
unsafe fn mostrar_cursor(e: &mut Estado, mostrar: bool) {
    use windows::Win32::UI::Accessibility::MOUSEKEYS;
    let tamanho = std::mem::size_of::<MOUSEKEYS>() as u32;
    let sem_gravar = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    if mostrar && e.teclas_do_mouse.is_none() {
        let mut antes = MOUSEKEYS { cbSize: tamanho, ..Default::default() };
        if SystemParametersInfoW(SPI_GETMOUSEKEYS, tamanho, Some(&mut antes as *mut _ as *mut _), sem_gravar).is_err() || antes.dwFlags & MKF_MOUSEKEYSON != 0 {
            return;
        }
        let mut novas = MOUSEKEYS { cbSize: tamanho, dwFlags: MKF_AVAILABLE | MKF_MOUSEKEYSON, iMaxSpeed: 10, iTimeToMaxSpeed: 1000, ..Default::default() };
        if SystemParametersInfoW(SPI_SETMOUSEKEYS, tamanho, Some(&mut novas as *mut _ as *mut _), sem_gravar).is_ok() {
            e.teclas_do_mouse = Some(antes);
        }
    } else if !mostrar {
        if let Some(mut antes) = e.teclas_do_mouse.take() {
            let _ = SystemParametersInfoW(SPI_SETMOUSEKEYS, tamanho, Some(&mut antes as *mut _ as *mut _), sem_gravar);
        }
    }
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
    // Com um jogo aberto atrás do aplicativo, o processo inteiro é economizado (ver
    // `prioridade`). O cursor não.
    crate::prioridade::thread_sem_economia();
    // Espera de alta resolução: o `sleep` comum do Windows dorme 15 ms, o que dá um cursor aos trancos.
    let relogio = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok();
    let mut e = Estado::novo();
    e.conferido = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now);
    e.procura = procurar_campos();
    // Os testes não mexem no cursor de quem está no PC.
    e.ponteiro = if cfg!(test) { None } else { ponteiro::iniciar() };
    let mut quando = Instant::now();
    loop {
        /* FORA DE USO, QUASE PARADO. As 250 voltas por segundo são do cursor; com o jogo ou a
         * Tungsten na frente, só o combinado de ligar o mouse (meio segundo segurado) e a
         * permissão (a cada 100 ms) são olhados. */
        let descanso = !e.ativo && !e.segurando() && e.combo.is_none() && e.ponteiro_em.is_none() && !teclado_flutuante::aberto();
        let passo_ms = if descanso { 25 } else { 4 };
        match relogio {
            Some(r) => {
                let vence = -10_000i64 * passo_ms as i64; // em unidades de 100 ns (negativo: relativo)
                if SetWaitableTimer(r, &vence, 0, None, None, false).is_ok() {
                    let _ = WaitForSingleObject(r, 50);
                } else {
                    std::thread::sleep(Duration::from_millis(passo_ms));
                }
            }
            None => std::thread::sleep(Duration::from_millis(passo_ms)),
        }
        if PARAR.load(Ordering::Acquire) {
            soltar_tudo(&mut e);
            mostrar_cursor(&mut e, false);
            RODANDO.store(false, Ordering::Release);
            return;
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
            vigiar_a_frente(livre, e.livre);
            e.livre = livre;
            mostrar_cursor(&mut e, pode && cru.ligado && GetSystemMetrics(SM_MOUSEPRESENT) == 0);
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
                e.no_fim = 0.;
                NO_ASSISTENTE.store(pode && e.assistente, Ordering::Release);
            }
            // O cursor do controle é só de quem está com o controle na mão.
            if e.ponteiro_em.is_some() {
                let mut c = POINT::default();
                let pegou = GetCursorPos(&mut c).is_ok() && !e.segurando() && e.mouse_de_verdade((c.x, c.y), &cru);
                if !pode || !cru.ligado || pegou {
                    e.desligar_ponteiro();
                }
            }
            // O teclado fecha quando a janela dele sai da frente (o botão Xbox, outro app).
            if teclado_flutuante::aberto() && (!pode || GetAncestor(GetForegroundWindow(), GA_ROOT) != teclado_flutuante::alvo()) {
                teclado_flutuante::fechar();
            }
        }
        conferir_fechado(&mut e, &cru);
        combo(&mut e, &cru, agora);
        /* SEM CONTROLE (desligou, acabou a bateria) OU SEM VEZ, NADA FICA APERTADO: desligado no
         * meio de um arrasto, o botão do mouse ficava apertado até ele voltar. Também é a nova
         * tentativa do que o Windows recusou soltar (o aviso de administrador na tela). */
        if (!e.ativo || !cru.ligado) && e.segurando() {
            soltar_tudo(&mut e);
        }
        let b = sem_travados(&mut e, &cru);
        if e.ativo && b.ligado {
            if teclado_flutuante::aberto() {
                passo_teclado(&mut e, &b, agora);
                roda(&mut e, &b, dt);
            } else {
                passo(&mut e, &b, dt, agora);
            }
        }
        // Só depois do passo: o último dos dois a soltar ainda não pode virar Enter/Esc.
        if b.botoes & (bit::VIEW | bit::MENU) == 0 {
            e.combo_sujo = false;
        }
        e.antes = b;
        // Depois do `antes`: fechado com um botão (B, View, Menu), nenhum apertado vale mais.
        conferir_fechado(&mut e, &cru);
        e.teclado_antes = teclado_flutuante::aberto();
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
            e.combo = Some((desde, true));
            if !combo_vale(e.ativo, !desligar, LIVRE.load(Ordering::Acquire) || ASSISTENTE_MOUSE.load(Ordering::Acquire) != 0) {
                return;
            }
            DESLIGADO.store(desligar, Ordering::Release);
            let _ = MessageBeep(if desligar { MB_ICONHAND.0 } else { MB_OK.0 });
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
        return (None, "janela do Matrix na frente");
    }
    // O "jogo" aberto pela Tungsten às vezes é o launcher dele: uma interface de
    // aplicativo (web, WPF, Qt) é para mouse, mesmo sendo o processo do jogo.
    let jogo = JOGO_PID.load(Ordering::Acquire);
    if jogo != 0 && pid == jogo && !interface_de_app(frente) {
        return (None, "jogo aberto pelo Matrix na frente");
    }
    if parece_jogo(frente) { (None, "janela da frente parece jogo") } else { (Some(false), "") }
}

/// O REGISTRO DO MOUSE: no modo livre, cada vez que o mouse do controle se desliga ou volta,
/// uma linha em `mouse.log` com o motivo e a janela da frente. "Às vezes para do nada" só
/// se resolve com isso na mão. Pequeno: passou de 256 KB, recomeça.
fn anotar(ligado: bool, motivo: &str) {
    escrever(if ligado { "LIGOU" } else { "DESLIGOU" }, motivo);
}

/// O que mais explica o controle parado, no mesmo arquivo (ver `alternar::garantir`).
pub fn registrar(texto: &str) {
    escrever("FRENTE", texto);
}

fn escrever(o_que: &str, motivo: &str) {
    if cfg!(test) {
        return;
    }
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
        o_que, motivo,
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
        // O Firefox (com um vídeo em tela cheia, passava por jogo e o mouse se desligava).
        || classe == "MozillaWindowClass"
        || classe == "WinUIDesktopWin32WindowClass"
        || (classe.starts_with("Qt") && classe.contains("QWindow"))
}

pub unsafe fn interface_de_app(janela: HWND) -> bool {
    let mut nome = [0u16; 128];
    let n = GetClassNameW(janela, &mut nome);
    n > 0 && classe_de_app(&String::from_utf16_lossy(&nome[..n as usize]))
}

/// Programa que cobre a tela sem moldura e não é jogo: os de vídeo, a apresentação do
/// PowerPoint e os do próprio Windows (o Iniciar e a Pesquisa cobrem a tela inteira). A moldura
/// dos apps da Loja fica de fora: nela moram jogos também.
fn cobre_e_nao_e_jogo(classe: &str, exe: &str, windows: &str) -> bool {
    if matches!(classe, "mpv" | "MediaPlayerClassicW" | "PotPlayer64" | "PotPlayer" | "screenClass") {
        return true;
    }
    let (exe, pasta) = (exe.to_ascii_lowercase(), format!("{}\\", windows.trim_end_matches('\\').to_ascii_lowercase()));
    exe.starts_with(&pasta) && !exe.ends_with("\\applicationframehost.exe")
}

/// Um jogo que a Tungsten não abriu: tela cheia sem moldura (o jeito de todo jogo), ou
/// um programa da pasta de jogos da Steam. A área de trabalho nunca é jogo, nem uma
/// interface de aplicativo (o navegador em tela cheia, um launcher).
unsafe fn parece_jogo(janela: HWND) -> bool {
    if crate::monitors::is_shell(janela) || interface_de_app(janela) {
        return false;
    }
    let exe = crate::bridge_win::target(janela).map(|t| t.exe.to_ascii_lowercase()).unwrap_or_default();
    let mut nome = [0u16; 128];
    let n = GetClassNameW(janela, &mut nome).max(0) as usize;
    if cobre_e_nao_e_jogo(&String::from_utf16_lossy(&nome[..n]), &exe, &std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())) {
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
    exe.contains("\\steamapps\\common\\") || exe.contains("\\xboxgames\\")
}

unsafe fn passo(e: &mut Estado, b: &Bruto, dt: f32, agora: Instant) {
    /* ---- o cursor ---- */
    let (vx, vy) = curva(b.lx, b.ly, morta());
    let todo = (b.lx * b.lx + b.ly * b.ly).sqrt() >= 0.93;
    e.no_fim = if todo { e.no_fim + dt } else { 0. };
    if vx != 0. || vy != 0. {
        let mut atual = POINT::default();
        // Sem a posição (o aviso de administrador na tela), o passo partiria do canto da tela.
        if GetCursorPos(&mut atual).is_err() {
            return;
        }
        e.pos = partida(e.pos, e.ultimo, (atual.x, atual.y));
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
        e.ligar_ponteiro(altura as u32);
        e.ultimo = Some((nx, ny));
    }

    roda(e, b, dt);
    botoes(e, b, agora);
}

/// A roda, suave: frações de dente, que os programas de hoje entendem.
unsafe fn roda(e: &mut Estado, b: &Bruto, dt: f32) {
    let (rx, ry) = curva(b.rx, b.ry, morta());
    let (rx, ry) = eixos_da_roda(rx, ry);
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
    // Soltar que o Windows recusou fica por fazer: a próxima volta tenta de novo.
    if esquerdo != e.esquerdo && (clicar(if esquerdo { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }) || esquerdo) {
        e.esquerdo = esquerdo;
        mostrar_clique(e, Botao::Esquerdo, esquerdo);
        // Um clique novo: a resposta do anterior já não interessa.
        e.espera = None;
        // Soltou o clique: se caiu num campo de texto, o teclado abre sozinho.
        e.teclado_em = (!esquerdo).then(|| agora + Duration::from_millis(180));
    }
    if direito != e.direito && (clicar(if direito { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_RIGHTUP }) || direito) {
        e.direito = direito;
        mostrar_clique(e, Botao::Direito, direito);
    }
    if meio != e.meio && (clicar(if meio { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_MIDDLEUP }) || meio) {
        e.meio = meio;
        mostrar_clique(e, Botao::Meio, meio);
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
        procurar(e, true, agora);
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
        procurar(e, false, agora);
    }
    if let Some(campo) = resposta(e, agora) {
        abrir_teclado(e, b, campo);
    }
}

/// O clique aparece na tela, no ponto clicado.
unsafe fn mostrar_clique(e: &mut Estado, botao: Botao, desceu: bool) {
    if !desceu {
        return e.ao_ponteiro(Recado::Soltou(botao));
    }
    let mut c = POINT::default();
    let altura = GetCursorPos(&mut c)
        .ok()
        .and_then(|_| crate::monitors::rect_of(windows::Win32::Graphics::Gdi::MonitorFromPoint(c, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST)))
        .map_or(1080, |t| t.bottom - t.top);
    e.ligar_ponteiro(altura as u32);
    e.ao_ponteiro(Recado::Apertou(botao));
}

/// Pede o campo de texto em foco. A resposta chega em `resposta`, umas voltas depois.
unsafe fn procurar(e: &mut Estado, manual: bool, agora: Instant) {
    let mut clique = POINT::default();
    let _ = GetCursorPos(&mut clique);
    e.numero += 1;
    let foi = e.procura.as_ref().is_some_and(|p| p.pedidos.send(e.numero).is_ok());
    // O Y não espera quem demora: abre sem saber onde está o campo.
    let prazo = if !manual { 2500 } else if foi { 300 } else { 0 };
    e.espera = Some(Espera { numero: e.numero, ate: agora + Duration::from_millis(prazo), manual, clique, frente: GetAncestor(GetForegroundWindow(), GA_ROOT).0 as usize });
}

/// `Some`: é para abrir o teclado agora, com o lugar do campo, se se sabe.
unsafe fn resposta(e: &mut Estado, agora: Instant) -> Option<Option<RECT>> {
    let mut chegou = None;
    if let Some(p) = &e.procura {
        while let Ok(r) = p.respostas.try_recv() {
            chegou = Some(r);
        }
    }
    let espera = e.espera?;
    match chegou.filter(|r| r.numero == espera.numero) {
        Some(r) => {
            e.espera = None;
            if espera.manual {
                return Some(r.campo);
            }
            let mesma = GetAncestor(GetForegroundWindow(), GA_ROOT).0 as usize == espera.frente;
            r.campo.filter(|c| mesma && abre_sozinho(*c, espera.clique, r.novo)).map(Some)
        }
        None if agora >= espera.ate => {
            e.espera = None;
            espera.manual.then_some(None)
        }
        None => None,
    }
}

/// Abre o teclado flutuante para a janela da frente. `campo`: onde está o campo de
/// texto, se se sabe (o teclado não o cobre).
unsafe fn abrir_teclado(e: &mut Estado, b: &Bruto, campo: Option<RECT>) {
    let frente = GetAncestor(GetForegroundWindow(), GA_ROOT);
    if frente.0.is_null() {
        return;
    }
    soltar_tudo(e);
    e.nav = None;
    // O gatilho que já estava apertado (o RT é o clique) não troca a página do teclado.
    e.lt = b.lt >= 0.35;
    e.rt = b.rt >= 0.35;
    teclado_flutuante::abrir(frente, campo);
}

/// O controle com o teclado aberto: o analógico e o direcional andam nas teclas, A
/// digita, B fecha, X apaga, Y é espaço, LT maiúsculas, RT símbolos, LB/RB andam com o
/// cursor do texto, Menu é Enter (e fecha), View fecha. Como no modo Xbox.
unsafe fn passo_teclado(e: &mut Estado, b: &Bruto, agora: Instant) {
    use teclado_flutuante::{soar, Saida, Toque};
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
                soar(Toque::Andou);
                e.nav = Some((d, agora + Duration::from_millis(85)));
            }
        }
        (Some(d), _) => {
            teclado_flutuante::mexer(|t| t.mover(d.0, d.1));
            soar(Toque::Andou);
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
        if saida.is_none() {
            soar(Toque::Trocou);
        }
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
        soar(Toque::Trocou);
    }
    e.lt = lt;
    let rt = b.rt >= if e.rt { 0.35 } else { 0.55 };
    if rt && !e.rt {
        teclado_flutuante::mexer(|t| t.trocar_pagina());
        soar(Toque::Trocou);
    }
    e.rt = rt;
    if subiu(bit::LB) && b.botoes & bit::RB == 0 {
        tecla(VK_LEFT, None);
        soar(Toque::Andou);
    }
    if subiu(bit::RB) && b.botoes & bit::LB == 0 {
        tecla(VK_RIGHT, None);
        soar(Toque::Andou);
    }
    if saida.is_some() {
        soar(teclado_flutuante::toque_de(&saida));
    }
    if let Some(s) = saida {
        teclado_flutuante::enviar(&s);
    }
    if subiu(bit::B) {
        teclado_flutuante::fechar();
        soar(Toque::Fechou);
    }
    if !e.combo_sujo {
        if desceu(bit::MENU) {
            teclado_flutuante::enviar(&Saida::Enter);
            teclado_flutuante::fechar();
            soar(Toque::Digitou);
        }
        if desceu(bit::VIEW) {
            teclado_flutuante::fechar();
            soar(Toque::Fechou);
        }
    }
}

/// O campo de texto em foco, se há um: onde está na tela, e se ganhou o foco desde a última
/// pergunta. Pergunta pela Automação de Interface (é o que acha os campos dentro de navegadores
/// e apps novos).
#[allow(non_upper_case_globals)]
unsafe fn campo_de_texto(antes: &mut Option<windows::Win32::UI::Accessibility::IUIAutomationElement>) -> (Option<RECT>, bool) {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Accessibility::*;
    thread_local! {
        static UIA: Option<IUIAutomation> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
    }
    let Some(uia) = UIA.with(|u| u.clone()) else { return (None, false) };
    let Ok(foco) = uia.GetFocusedElement() else {
        *antes = None;
        return (None, false);
    };
    let novo = !antes.as_ref().is_some_and(|a| uia.CompareElements(a, &foco).is_ok_and(|i| i.as_bool()));
    *antes = Some(foco.clone());
    let Ok(tipo) = foco.CurrentControlType() else { return (None, novo) };
    let so_leitura = foco.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|v| v.CurrentIsReadOnly()).map(|r| r.as_bool()).ok();
    let editavel = match tipo {
        UIA_EditControlTypeId => so_leitura != Some(true),
        // Uma página da web também é "documento": só o que diz que aceita texto (o Bloco de Notas).
        UIA_ComboBoxControlTypeId | UIA_DocumentControlTypeId => so_leitura == Some(false),
        _ => false,
    };
    (editavel.then(|| foco.CurrentBoundingRectangle().unwrap_or_default()), novo)
}

unsafe fn soltar_tudo(e: &mut Estado) {
    // O que o Windows recusar soltar (o aviso de administrador na tela) fica para a próxima volta.
    if e.esquerdo && clicar(MOUSEEVENTF_LEFTUP) {
        e.esquerdo = false;
        e.ao_ponteiro(Recado::Soltou(Botao::Esquerdo));
    }
    if e.direito && clicar(MOUSEEVENTF_RIGHTUP) {
        e.direito = false;
        e.ao_ponteiro(Recado::Soltou(Botao::Direito));
    }
    if e.meio && clicar(MOUSEEVENTF_MIDDLEUP) {
        e.meio = false;
        e.ao_ponteiro(Recado::Soltou(Botao::Meio));
    }
    e.seta = None;
    e.roda = (0., 0.);
    e.teclado_em = None;
    e.espera = None;
}

/// O pixel `v` de uma área de `tamanho` pixels, na escala de 0 a 65535 do `SendInput`.
///
/// PARA CIMA, porque o Windows volta ao pixel cortando a fração. Arredondado, o cursor caía um
/// pixel antes em metade dos pontos perto do começo da área (medido: 22 dos 60 primeiros numa
/// tela de 3840; a faixa cresce com a largura somada das telas), e devagar ele não saía do lugar.
fn absoluta(v: i32, tamanho: i32) -> i32 {
    let (v, tamanho) = (v as i64, tamanho.max(1) as i64);
    ((v * 65536 + tamanho - 1).div_euclid(tamanho)).clamp(0, 65535) as i32
}

/// Leva o cursor ao ponto (em pixels da área de trabalho inteira).
///
/// POSIÇÃO ABSOLUTA, e não "ande tanto": o movimento relativo passa pela aceleração do
/// mouse do Windows, e a mesma inclinação do analógico dava velocidades diferentes.
pub unsafe fn mover_para(x: i32, y: i32) {
    let (vl, vt) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
    let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2), GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2));
    enviar(&[mouse(absoluta(x - vl, vw), absoluta(y - vt, vh), MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0)]);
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

/// Devolve se o Windows aceitou.
unsafe fn enviar(entradas: &[INPUT]) -> bool {
    anotar_uso();
    #[cfg(test)]
    if let Some(gravados) = tests::GRAVANDO.lock().unwrap().as_mut() {
        gravados.extend(entradas.iter().filter(|i| i.r#type == INPUT_MOUSE).map(|i| (i.Anonymous.mi.dwFlags, i.Anonymous.mi.dx)));
        return true;
    }
    SendInput(entradas, std::mem::size_of::<INPUT>() as i32) as usize == entradas.len()
}

unsafe fn clicar(flag: MOUSE_EVENT_FLAGS) -> bool {
    enviar(&[mouse(0, 0, botao_do_windows(flag), 0)])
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
    /// Com um teste do laço rodando, os cliques ficam aqui e não chegam ao Windows.
    pub static GRAVANDO: std::sync::Mutex<Option<Vec<(MOUSE_EVENT_FLAGS, i32)>>> = std::sync::Mutex::new(None);
    #[test]
    fn o_cursor_cai_no_pixel_pedido_em_qualquer_largura() {
        // A volta como o Windows faz (conferida com `SendInput` de verdade).
        for tamanho in [1080, 1920, 2160, 2560, 3840, 5760, 6400, 11520] {
            for v in 0..tamanho {
                assert_eq!(absoluta(v, tamanho) as i64 * tamanho as i64 / 65536, v as i64, "{v} de {tamanho}");
            }
        }
    }
    #[test]
    fn zona_morta_redonda_e_diagonal_livre() {
        assert_eq!(curva(0.1, 0.05, 0.12), (0., 0.));
        assert_eq!(curva(f32::NAN, 0., 0.12), (0., 0.));
        // A diagonal fraca anda (na quadrada, cada eixo ficava abaixo da zona e travava).
        let (x, y) = curva(0.11, 0.11, 0.12);
        assert!(x > 0. && y > 0. && (x - y).abs() < 1e-6);
        // Zero de fábrica: o menor toque já anda, e o repouso de um eixo de 8 bits não.
        assert!(curva(0.015, 0., CENTRO).0 > 0.);
        assert_eq!(curva(1. / 255., 1. / 255., CENTRO), (0., 0.));
        // No fim, tamanho 1 em qualquer direção.
        let (x, y) = curva(0.7071, 0.7071, 0.12);
        assert!(((x * x + y * y).sqrt() - 1.).abs() < 1e-3);
        let (x, _) = curva(-1., 0., 0.12);
        assert!((x + 1.).abs() < 1e-6);
    }
    #[test]
    fn a_zona_morta_passa_por_todos_os_passos_e_volta_ao_zero() {
        let mut vistos = vec![0];
        while proxima_zona(*vistos.last().unwrap()) != 0 {
            vistos.push(proxima_zona(*vistos.last().unwrap()));
        }
        assert_eq!(vistos, ZONAS);
        assert_eq!((proxima_zona(7), proxima_zona(200)), (8, 0));
    }
    #[test]
    fn a_curva_sobe_sem_degraus_e_comeca_responsiva() {
        let mut antes = 0.;
        for i in 1..=95 {
            let (x, _) = curva(i as f32 / 100., 0., CENTRO);
            assert!(x >= antes, "a curva desceu em {i}");
            antes = x;
        }
        // Logo depois da zona morta já anda (o pedaço linear), mas devagar.
        let (x, _) = curva(0.2, 0., CENTRO);
        assert!(x > 0.005 && x < 0.05, "{x}");
    }
    #[test]
    fn o_a_da_troca_nao_vira_clique() {
        let mut e = Estado::novo();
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
        for c in ["Tauri Window", "Chrome_WidgetWin_1", "CefBrowserWindow", "HwndWrapper[App;;abc]", "WindowsForms10.Window.8.app.0.1", "Qt5152QWindowIcon", "MozillaWindowClass", "WinUIDesktopWin32WindowClass"] {
            assert!(classe_de_app(c), "{c}");
        }
        // Os jogos desenham na janela deles.
        for c in ["UnityWndClass", "UnrealWindow", "SDL_app", "GLFW30", "grcWindow", "Qt"] {
            assert!(!classe_de_app(c), "{c}");
        }
    }
    #[test]
    fn o_que_cobre_a_tela_e_nao_e_jogo() {
        let w = r"C:\Windows";
        // O Iniciar e a Pesquisa: do Windows, tela inteira e sem moldura.
        assert!(cobre_e_nao_e_jogo("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\X\StartMenuExperienceHost.exe", w));
        assert!(cobre_e_nao_e_jogo("mpv", r"D:\mpv\mpv.exe", w));
        // A moldura da Loja (há jogos nela), o jogo comum e a pasta de nome parecido.
        assert!(!cobre_e_nao_e_jogo("ApplicationFrameWindow", r"C:\Windows\System32\ApplicationFrameHost.exe", w));
        assert!(!cobre_e_nao_e_jogo("UnityWndClass", r"D:\Jogos\Jogo.exe", w));
        assert!(!cobre_e_nao_e_jogo("UnityWndClass", r"C:\WindowsJogos\Jogo.exe", w));
        assert!(!cobre_e_nao_e_jogo("UnityWndClass", "", w));
    }
    #[test]
    fn a_tungsten_que_sobrou_na_frente_volta_a_ouvir() {
        // O aplicativo apareceu e fechou: o próximo botão já é da Tungsten.
        assert!(sobrou_na_frente(10_000, 9_000, 9_700, true));
        // Acabou de vir para a frente (pode ser só a troca entre duas janelas).
        assert!(!sobrou_na_frente(10_000, 9_000, 9_900, true));
        // O aplicativo ainda está abrindo; passados 8 s, não abriu.
        assert!(!sobrou_na_frente(10_000, 5_000, 5_000, false));
        assert!(sobrou_na_frente(13_000, 5_000, 5_000, false));
        // O modo livre acabou de começar e ainda não foi visto.
        assert!(!sobrou_na_frente(90_000, 0, 5_000, true));
        // Outro programa na frente.
        assert!(!sobrou_na_frente(90_000, 5_000, 0, true));
    }
    #[test]
    fn o_view_menu_do_jogo_nao_desliga_o_mouse() {
        assert!(!combo_vale(false, false, true));
        assert!(!combo_vale(false, false, false));
        assert!(combo_vale(true, false, true));
        // Desligado, liga de novo de onde o mouse vale, e não de dentro do jogo da Tungsten.
        assert!(combo_vale(false, true, true));
        assert!(!combo_vale(false, true, false));
    }
    #[test]
    fn so_o_eixo_que_a_borda_segurou_recomeca() {
        assert_eq!(partida((10.4, 5.9), None, (7, 8)), (7., 8.));
        assert_eq!(partida((10.4, 5.9), Some((10, 6)), (10, 6)), (10.4, 5.9));
        // Encostado em cima (pediu -1, ficou em 0): a fração do lado continua.
        assert_eq!(partida((10.4, -1.), Some((10, -1)), (10, 0)), (10.4, 0.));
    }
    /// O cursor do controle liga ao mexer, uma vez por tela, e sai quando a mão vai ao mouse.
    #[test]
    fn o_cursor_do_controle_sai_quando_pegam_no_mouse() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut e = Estado { ponteiro: Some(tx), ..Estado::novo() };
        for altura in [1080, 1080, 2160, 2160] {
            e.ligar_ponteiro(altura);
        }
        let (parado, andando) = (Bruto::default(), Bruto { lx: 0.8, ..Default::default() });
        assert!(!e.mouse_de_verdade((100, 100), &andando));
        assert!(!e.mouse_de_verdade((300, 100), &andando), "quem andou foi o analógico");
        assert!(!e.mouse_de_verdade((400, 100), &parado), "aqui ele parou");
        assert!(!e.mouse_de_verdade((401, 101), &parado), "tremida não é mão");
        assert!(e.mouse_de_verdade((420, 100), &parado));
        e.desligar_ponteiro();
        e.desligar_ponteiro();
        e.ligar_ponteiro(2160);
        let v: Vec<Recado> = rx.try_iter().collect();
        assert_eq!(v, [Recado::Ligar { altura: 1080 }, Recado::Ligar { altura: 2160 }, Recado::Desligar, Recado::Ligar { altura: 2160 }]);
    }
    #[test]
    fn a_roda_nao_escapa_para_o_lado() {
        assert_eq!(eixos_da_roda(0.2, 0.9), (0., 0.9));
        assert_eq!(eixos_da_roda(-0.9, 0.2), (-0.9, 0.));
        assert_eq!(eixos_da_roda(0.6, 0.7), (0.6, 0.7));
        assert_eq!(eixos_da_roda(0., 0.), (0., 0.));
    }
    #[test]
    fn mouse_de_canhoto_continua_com_o_a_no_clique() {
        assert_eq!(botao(MOUSEEVENTF_LEFTDOWN, true), MOUSEEVENTF_RIGHTDOWN);
        assert_eq!(botao(MOUSEEVENTF_RIGHTUP, true), MOUSEEVENTF_LEFTUP);
        assert_eq!(botao(MOUSEEVENTF_MIDDLEUP, true), MOUSEEVENTF_MIDDLEUP);
        assert_eq!(botao(MOUSEEVENTF_LEFTDOWN, false), MOUSEEVENTF_LEFTDOWN);
    }
    #[test]
    fn o_teclado_so_abre_no_clique_do_campo() {
        let campo = RECT { left: 100, top: 100, right: 300, bottom: 130 };
        assert!(abre_sozinho(campo, POINT { x: 200, y: 110 }, false));
        // O campo já tinha o foco e o clique foi num botão longe dele.
        assert!(!abre_sozinho(campo, POINT { x: 800, y: 600 }, false));
        // A lupa que abre a busca em outro lugar: o campo ganhou o foco agora.
        assert!(abre_sozinho(campo, POINT { x: 800, y: 600 }, true));
        assert!(abre_sozinho(RECT::default(), POINT { x: 800, y: 600 }, false));
    }
    /// O laço de verdade com um controle inventado, sem mandar nada ao Windows:
    /// `cargo test o_laco_solta -- --ignored`. Precisa de um aplicativo comum na frente.
    #[test]
    #[ignore = "depende da janela da frente"]
    fn o_laco_solta_o_que_segura() {
        let esperar = |ms| std::thread::sleep(Duration::from_millis(ms));
        let colher = || std::mem::take(GRAVANDO.lock().unwrap().as_mut().unwrap());
        let teve = |v: &[(MOUSE_EVENT_FLAGS, i32)], f| v.iter().filter(|(g, _)| *g == botao_do_windows(f)).count();
        *GRAVANDO.lock().unwrap() = Some(Vec::new());
        let ligado = Bruto { ligado: true, ..Default::default() };
        input::publicar(ligado);
        LIVRE.store(true, Ordering::Release);
        iniciar(HWND::default());
        esperar(300);
        colher();
        // Arrasta: o A apertado e o analógico para a direita.
        input::publicar(Bruto { botoes: bit::A, lx: 0.5, ..ligado });
        esperar(200);
        let v = colher();
        assert_eq!((teve(&v, MOUSEEVENTF_LEFTDOWN), teve(&v, MOUSEEVENTF_LEFTUP)), (1, 0), "apertou uma vez e segura");
        assert!(v.iter().filter(|(g, _)| g.contains(MOUSEEVENTF_MOVE)).count() > 20, "o cursor anda enquanto arrasta");
        // O controle desliga no meio: solta sozinho, uma vez só.
        input::publicar(Bruto::default());
        esperar(100);
        let v = colher();
        assert_eq!((teve(&v, MOUSEEVENTF_LEFTDOWN), teve(&v, MOUSEEVENTF_LEFTUP)), (0, 1), "o controle desligou e o botão ficou apertado");
        // View + Menu com o jogo na frente (fora do modo livre): o mouse continua ligado.
        LIVRE.store(false, Ordering::Release);
        esperar(150);
        input::publicar(Bruto { botoes: bit::VIEW | bit::MENU, ..ligado });
        esperar(700);
        assert!(!DESLIGADO.load(Ordering::Acquire), "o View + Menu do jogo desligou o mouse");
        // A Tungsten sai com o A apertado.
        input::publicar(ligado);
        esperar(50);
        LIVRE.store(true, Ordering::Release);
        esperar(150);
        colher();
        input::publicar(Bruto { botoes: bit::A, ..ligado });
        esperar(60);
        assert_eq!(teve(&colher(), MOUSEEVENTF_LEFTDOWN), 1);
        encerrar();
        assert_eq!(teve(&colher(), MOUSEEVENTF_LEFTUP), 1, "saiu com o botão apertado");
        assert!(!RODANDO.load(Ordering::Acquire));
        LIVRE.store(false, Ordering::Release);
        *GRAVANDO.lock().unwrap() = None;
    }
    #[test]
    fn velocidade_acompanha_a_tela() {
        assert!(velocidade(2160.) > velocidade(1080.) * 1.9);
        assert_eq!(empurrao(0.1), 1.);
        assert_eq!(empurrao(2.), 2.);
    }
}
