//! A BARRA DO CONSOLE: no lugar da barra de tarefas do Windows, na tela do console.
//!
//! A barra do Windows é feita para mouse: ícones pequenos, menus de clique direito, a
//! bandeja. Esta é para o controle. Ela ocupa a mesma faixa que o Windows reserva para a
//! dele (presa e escondida por `barra_tarefas`), então janela maximizada já a respeita.
//!
//! O QUE TEM: os apps fixados na barra do Windows (os mesmos atalhos, na mesma pasta que o
//! Explorer usa) e os apps abertos, juntos por programa, como a barra do Windows faz. Um
//! traço debaixo do ícone diz que o programa está aberto; laranja, que está na frente. À
//! esquerda, o nome do que está na frente (ou em foco); à direita, o relógio.
//!
//! QUANDO APARECE: sempre no modo livre (o PC usado como PC, com o controle de mouse). Por
//! cima do jogo, só quando chamada: um toque no botão Xbox/PS.
//!
//! O CONTROLE NA BARRA: o toque no Xbox/PS a põe em foco (ela toma a frente do Windows, e o
//! jogo ou o app não recebem os botões). Esquerda e direita andam; A traz o app para a
//! frente (de novo, a próxima janela dele) ou abre o fixado; X fecha a janela; B devolve
//! a frente a quem estava. Outro toque no Xbox/PS faz o que o toque sempre fez: abre a
//! Tungsten. Com o cursor do analógico (ou um mouse), um clique no ícone vale o A.
//!
//! DOIS OU MAIS MONITORES: uma barra em cada tela. A do console lista tudo (um número no
//! canto do ícone diz em que tela está a janela que não é dali); as outras, só as janelas
//! delas, como a barra do Windows faz. LB e RB passam o foco de uma barra para a outra.
//! Onde o Windows não tem barra, a faixa é reservada como uma appbar comum, e janela
//! maximizada para em cima dela.
//!
//! ARRUMAR (o Y): a janela do ícone em foco passa a obedecer ao direcional (metades,
//! quartos, maximizar, a tela do lado) e LB/RB a levam de tela em tela. A confirma, B põe
//! tudo como estava. Quem mexe nas janelas é `encaixe`.
//!
//! No meio do arrumar, X divide a tela com outra janela (de novo, com a seguinte). Com mais
//! de uma tela, Menu junta todas as janelas nesta, e de novo devolve cada uma.
//!
//! O MOUSE: clique traz (no que já está na frente, minimiza), o botão direito manda a janela
//! para a próxima tela, o do meio fecha.
//!
//! O CURSOR EM CIMA (o do controle ou o mouse): o ícone acende, cresce um pouco e o nome dele
//! aparece à esquerda; apertado, afunda. O relógio da animação só existe enquanto ela anda:
//! com o cursor parado ou longe, a barra não gasta nada.
//!
//! QUEM CHAMA: com a barra do Windows escondida, o programa que pisca pedindo atenção e o
//! pedido de administrador esperando sumiam junto. Aqui o ícone deles fica aceso até a
//! pessoa ir lá.
//!
//! POR EVENTOS: o Windows avisa quando uma janela abre, fecha ou vem para a frente, e a
//! barra se refaz na hora. A conferência de 200 em 200 ms fica só de garantia.
//!
//! TOMAR A FRENTE: o botão do controle não conta como entrada para o Windows, e quem não
//! recebeu a última entrada não pode trazer janela nenhuma. A barra registra uma tecla de
//! atalho e a aperta: a mensagem chega à barra, e com ela o direito. É o caminho da
//! dashboard, com a mesma F24 (ver `try_focus_dashboard`). A F23 não: ela é a tecla do
//! Copilot no Windows 11 e pode abrir a Pesquisa, que fecha encoberta e fica com a frente.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// O que a barra pede ao laço da Tungsten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acao {
    /// Trazer esta janela para a frente.
    Trazer(usize),
    /// Abrir o atalho fixado. O executável dele, para as janelas virem para a tela da barra.
    Abrir { atalho: PathBuf, exe: String, tela: isize },
    Minimizar(usize),
    /// O pedido de fechar (o X da janela).
    Fechar(usize),
    /// O segundo X: mata o programa.
    Forcar(usize),
}

const ATALHO_FOCO: i32 = 0x5655;
/// `WM_MOUSELEAVE`: o cursor deixou a janela.
const SAIU_O_CURSOR: u32 = 0x02A3;
/// O relógio da animação do cursor em cima de um ícone.
const RELOGIO_DO_CURSOR: usize = 0x5656;
/// Quanto leva para o ícone acender ou apagar por inteiro, em segundos.
const ACENDER: f32 = 0.11;
/// Quanto tempo a barra espera a frente chegar pela tecla de atalho antes de desistir.
const FOLGA_FOCO: Duration = Duration::from_millis(1200);

/// Um programa na barra: fixado, aberto, ou os dois.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub nome: String,
    /// O executável, em minúsculas (vazio num fixado que não aponta para um).
    pub exe: String,
    pub atalho: Option<PathBuf>,
    /// As janelas dele, da mais recente para a mais antiga, com o título de cada uma.
    pub janelas: Vec<(usize, String)>,
    /// A tela (contada da esquerda, de 1) das janelas dele, quando nenhuma está na tela
    /// desta barra; 0 nos outros casos.
    pub tela: u8,
    /// Pedindo atenção.
    pub chama: bool,
}

impl Item {
    /// O caminho de onde sai o ícone: o atalho (o ícone que a pessoa vê na barra do
    /// Windows) ou o executável.
    fn chave_icone(&self) -> String {
        self.atalho.as_ref().map(|a| a.to_string_lossy().into_owned()).unwrap_or_else(|| self.exe.clone())
    }
}

/// Junta os fixados e as janelas abertas: cada janela vai para o fixado do mesmo
/// programa; as que sobram viram um item por programa, na ordem em que aparecem.
pub fn juntar(fixados: &[(PathBuf, String, String)], janelas: &[crate::alternar::Janela]) -> Vec<Item> {
    let mut itens: Vec<Item> = fixados
        .iter()
        .map(|(lnk, exe, nome)| Item { nome: nome.clone(), exe: exe.clone(), atalho: Some(lnk.clone()), janelas: Vec::new(), tela: 0, chama: false })
        .collect();
    for j in janelas {
        let exe = j.icone.strip_prefix("app-icone:").unwrap_or("").to_string();
        let dono = if exe.is_empty() { None } else { itens.iter_mut().find(|i| i.exe == exe) };
        match dono {
            Some(i) => i.janelas.push((j.hwnd, j.titulo.clone())),
            None => itens.push(Item { nome: j.titulo.clone(), exe, atalho: None, janelas: vec![(j.hwnd, j.titulo.clone())], tela: 0, chama: false }),
        }
    }
    itens
}

/// O que o A faz num item. `frente`: a janela que está na frente agora. Um programa com
/// várias janelas, já na frente, passa para a próxima dele.
pub fn acao_de(item: &Item, frente: usize, tela: isize) -> Option<Acao> {
    match item.janelas.iter().position(|(h, _)| *h == frente) {
        Some(i) if item.janelas.len() > 1 => Some(Acao::Trazer(item.janelas[(i + 1) % item.janelas.len()].0)),
        _ => match item.janelas.first() {
            Some((h, _)) => Some(Acao::Trazer(*h)),
            None => item.atalho.clone().map(|atalho| Acao::Abrir { atalho, exe: item.exe.clone(), tela }),
        },
    }
}

/// Marca com o número da tela os programas que só têm janela em outra. `onde`: a tela de
/// cada janela (de 1).
fn marcar_telas(itens: &mut [Item], daqui: u8, onde: &HashMap<usize, u8>) {
    for i in itens {
        let mut telas = i.janelas.iter().filter_map(|(h, _)| onde.get(h).copied()).peekable();
        let primeira = telas.peek().copied().unwrap_or(0);
        i.tela = if telas.any(|t| t == daqui) { 0 } else { primeira };
    }
}

struct Barra {
    hwnd: HWND,
    /// O monitor dela (HMONITOR). Monitor desligado, a barra dele vai embora.
    tela: isize,
    /// A da tela do console: lista as janelas de todas as telas e os fixados.
    principal: bool,
    /// A janela sendo arrumada pelo direcional.
    arrumando: Option<usize>,
    /// A faixa reservada por nós (tela sem barra do Windows) e quando foi pedida.
    reservada: Option<(RECT, Instant)>,
    varias_telas: bool,
    /// Várias janelas estão se mexendo a pedido daqui: a frente que uma delas tomar volta.
    mexendo: Option<Instant>,
    itens: Vec<Item>,
    foco: usize,
    focada: bool,
    /// Pedido de frente feito agora, ainda sem resposta.
    pedido_em: Option<Instant>,
    /// Quem estava na frente quando a barra tomou o foco.
    anterior: HWND,
    /// A janela na frente, para o destaque.
    frente: usize,
    passiva: bool,
    faixa: RECT,
    fonte: HFONT,
    fonte_peq: HFONT,
    altura_fonte: i32,
    icones: HashMap<String, Option<HBITMAP>>,
    minuto: u16,
    cursor: Cursor,
}

/// O cursor em cima dos ícones: em qual, se está apertado, e quanto cada um já acendeu (0 a 1).
#[derive(Default)]
struct Cursor {
    sobre: Option<usize>,
    apertado: bool,
    luz: Vec<f32>,
    andou: Option<Instant>,
}

impl Cursor {
    /// Para onde a luz do ícone `i` vai: apertado, ele recua.
    fn alvo(&self, i: usize) -> f32 {
        match self.sobre {
            Some(s) if s == i => if self.apertado { 0.4 } else { 1. },
            _ => 0.,
        }
    }

    /// Um passo da animação. Devolve se ainda falta.
    fn passo(&mut self, dt: f32) -> bool {
        let anda = (dt / ACENDER).clamp(0., 1.);
        let mut falta = false;
        for i in 0..self.luz.len() {
            let alvo = self.alvo(i);
            let d = alvo - self.luz[i];
            // Chega exato: a conta arredondada nunca daria o alvo, e o relógio não pararia.
            self.luz[i] = if d.abs() <= anda { alvo } else { falta = true; self.luz[i] + anda.copysign(d) };
        }
        falta
    }

    /// A lista de ícones mudou, ou a barra se escondeu: a luz não pode ficar no vizinho, nem
    /// acesa para a próxima vez.
    fn refazer(&mut self, n: usize, sobre: Option<usize>) {
        self.apertado &= sobre.is_some();
        self.sobre = sobre.filter(|i| *i < n);
        self.luz = (0..n).map(|i| self.alvo(i)).collect();
    }
}

impl Barra {
    fn nova(hwnd: HWND, tela: isize) -> Self {
        Barra {
            hwnd,
            tela,
            principal: false,
            arrumando: None,
            reservada: None,
            varias_telas: false,
            mexendo: None,
            itens: Vec::new(),
            foco: 0,
            focada: false,
            pedido_em: None,
            anterior: HWND::default(),
            frente: 0,
            passiva: false,
            faixa: RECT::default(),
            fonte: HFONT::default(),
            fonte_peq: HFONT::default(),
            altura_fonte: 0,
            icones: HashMap::new(),
            minuto: u16::MAX,
            cursor: Cursor::default(),
        }
    }

    unsafe fn desfazer(self) {
        if self.focada {
            EM_FOCO.store(false, std::sync::atomic::Ordering::Release);
        }
        trocar_registro(self.hwnd.0 as usize, 0);
        if self.reservada.is_some() {
            crate::encaixe::devolver(self.hwnd);
        }
        for f in [self.fonte, self.fonte_peq] {
            if !f.is_invalid() {
                let _ = DeleteObject(f);
            }
        }
        for i in self.icones.into_values().flatten() {
            let _ = DeleteObject(i);
        }
        let _ = DestroyWindow(self.hwnd);
    }
}

unsafe extern "system" fn evento(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    // Só janelas de verdade, as de primeiro nível (um menu ou botão mostrado também avisa).
    if h.0.is_null() || objeto != OBJID_WINDOW.0 {
        return;
    }
    if GetAncestor(h, GA_ROOT) != h {
        return;
    }
    if e_barra(h.0 as usize) {
        return;
    }
    MUDOU.set(true);
}

/// Alguma janela abriu, fechou, mudou de tela ou veio para a frente desde a última vez?
/// Os avisos chegam pela fila de mensagens desta thread, que já acorda o laço.
pub fn mudou() -> bool {
    MUDOU.take()
}

/// Liga os avisos do Windows enquanto há barra à vista; sem barra, nada fica ligado.
unsafe fn avisos(ligar: bool) {
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent};
    GANCHOS.with(|g| {
        let mut g = g.borrow_mut();
        if ligar && g.is_empty() {
            let fora = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE)] {
                let h = SetWinEventHook(a, b, None, Some(evento), 0, 0, fora);
                if !h.is_invalid() {
                    g.push(h);
                }
            }
        } else if !ligar {
            for h in g.drain(..) {
                let _ = UnhookWinEvent(h);
            }
        }
    });
}

/// A janela da barra e se ela está em foco, para a thread do mouse do controle (que não vê
/// o estado daqui): com a barra na frente SEM foco, o mouse continua valendo.
static JANELAS: [std::sync::atomic::AtomicUsize; 8] = [const { std::sync::atomic::AtomicUsize::new(0) }; 8];
pub static EM_FOCO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A janela é uma das barras? De qualquer thread.
pub fn e_barra(h: usize) -> bool {
    h != 0 && JANELAS.iter().any(|j| j.load(std::sync::atomic::Ordering::Acquire) == h)
}

fn trocar_registro(de: usize, para: usize) {
    use std::sync::atomic::Ordering::*;
    let _ = JANELAS.iter().any(|j| j.compare_exchange(de, para, AcqRel, Acquire).is_ok());
}

fn marcar_foco(b: &mut Barra, foco: bool) {
    b.focada = foco;
    EM_FOCO.store(foco, std::sync::atomic::Ordering::Release);
}

thread_local! {
    static BARRAS: RefCell<Vec<Barra>> = const { RefCell::new(Vec::new()) };
    static FIXADOS: RefCell<(Option<Instant>, Vec<(PathBuf, String, String)>)> = const { RefCell::new((None, Vec::new())) };
    /// O último pedido veio do controle (o cursor acompanha a janela) ou do mouse?
    static PELO_CONTROLE: Cell<bool> = const { Cell::new(false) };
    /// A barra clicada, o ícone e o botão do mouse.
    static CLIQUE: Cell<Option<(usize, usize, u32)>> = const { Cell::new(None) };
    static GANCHOS: RefCell<Vec<windows::Win32::UI::Accessibility::HWINEVENTHOOK>> = const { RefCell::new(Vec::new()) };
    /// As janelas que piscaram pedindo atenção e ainda não foram vistas.
    static CHAMANDO: RefCell<std::collections::HashSet<usize>> = RefCell::new(Default::default());
    /// A janela que já recebeu o pedido de fechar, e quando.
    static FECHANDO: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
    /// As janelas já vistas no modo livre; a que não está aqui acabou de nascer.
    static CONHECIDAS: RefCell<Option<std::collections::HashSet<usize>>> = const { RefCell::new(None) };
    static MUDOU: Cell<bool> = const { Cell::new(false) };
    static CLASSE: Cell<bool> = const { Cell::new(false) };
}

/// A pasta dos atalhos fixados na barra do Windows.
fn pasta_fixados() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"))
}

/// Os fixados: (atalho, executável em minúsculas, nome), na ordem em que foram fixados.
fn ler_fixados() -> Vec<(PathBuf, String, String)> {
    let Some(pasta) = pasta_fixados() else { return Vec::new() };
    let Ok(lista) = std::fs::read_dir(pasta) else { return Vec::new() };
    let mut atalhos: Vec<(std::time::SystemTime, PathBuf)> = lista
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .map(|p| (p.metadata().and_then(|m| m.created()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    atalhos.sort();
    let mut atalhos: Vec<PathBuf> = atalhos.into_iter().map(|(_, p)| p).collect();
    ordenar_fixados(&mut atalhos, &bloco_dos_fixados());
    atalhos
        .into_iter()
        .map(|p| {
            let exe = unsafe { destino(&p) }.unwrap_or_default().to_lowercase();
            let nome = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let nome = nome_do_fixado(nome, &exe);
            (p, exe, nome)
        })
        .collect()
}

/// O atalho fixado antes da 3.0 ainda se chama Tungsten; o app é o Matrix.
fn nome_do_fixado(nome: String, exe: &str) -> String {
    let nosso = [r"\vitrine_shell.exe", r"\vitrine.exe"].iter().any(|e| exe.ends_with(e));
    if nosso && matches!(nome.as_str(), "Tungsten" | "Vitrine") { "Matrix".into() } else { nome }
}

/// O executável para onde o atalho aponta. Um atalho de app da Loja não aponta para
/// arquivo nenhum: vazio.
unsafe fn destino(lnk: &std::path::Path) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    crate::covers::init_com();
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let arquivo: IPersistFile = link.cast().ok()?;
    let largo: Vec<u16> = lnk.as_os_str().encode_wide_z();
    arquivo.Load(PCWSTR(largo.as_ptr()), STGM_READ).ok()?;
    let mut caminho = [0u16; 520];
    link.GetPath(&mut caminho, std::ptr::null_mut(), 0).ok()?;
    let n = caminho.iter().position(|&c| c == 0).unwrap_or(caminho.len());
    let s = String::from_utf16_lossy(&caminho[..n]);
    (!s.is_empty()).then_some(s)
}

trait Largo {
    fn encode_wide_z(&self) -> Vec<u16>;
}
impl Largo for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(Some(0)).collect()
    }
}

/// O ícone do arquivo (atalho ou executável), já com o alfa multiplicado, como o Shell dá.
unsafe fn icone(caminho: &str, lado: i32) -> Option<HBITMAP> {
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT};
    if caminho.is_empty() {
        return None;
    }
    crate::covers::init_com();
    let largo: Vec<u16> = caminho.encode_utf16().chain(Some(0)).collect();
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(largo.as_ptr()), None).ok()?;
    item.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT).ok()
}

/// A ORDEM DOS FIXADOS é a da barra do Windows. Ela está no registro, num bloco de formato
/// não documentado; o que se usa dele é só em que ponto aparece o nome de cada atalho. Sem
/// achar o nome, o atalho vai para o fim, na ordem em que foi criado.
fn ordenar_fixados(atalhos: &mut [PathBuf], bloco: &[u8]) {
    let bloco = bloco.to_ascii_lowercase();
    let acha = |agulha: &[u8]| if agulha.is_empty() { None } else { bloco.windows(agulha.len()).position(|j| j == agulha) };
    let onde = |p: &PathBuf| {
        // Com a barra antes: "Edge.lnk" não pode casar com o fim de "Microsoft Edge.lnk".
        let nome = format!("\\{}", p.file_name()?.to_string_lossy()).to_ascii_lowercase();
        let largo: Vec<u8> = nome.encode_utf16().flat_map(u16::to_le_bytes).collect();
        [acha(nome.as_bytes()), acha(&largo), acha(&largo[2..])].into_iter().flatten().min()
    };
    atalhos.sort_by_cached_key(|p| onde(p).unwrap_or(usize::MAX));
}

fn bloco_dos_fixados() -> Vec<u8> {
    use windows::Win32::System::Registry::*;
    let (chave, valor) = (w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband"), w!("FavoritesResolve"));
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, chave, valor, RRF_RT_REG_BINARY, None, None, Some(&mut n)).is_err() || n > 4 << 20 {
            return Vec::new();
        }
        let mut dados = vec![0u8; n as usize];
        if RegGetValueW(HKEY_CURRENT_USER, chave, valor, RRF_RT_REG_BINARY, None, Some(dados.as_mut_ptr() as *mut _), Some(&mut n)).is_err() {
            return Vec::new();
        }
        dados.truncate(n as usize);
        dados
    }
}

/// O programa pediu atenção: o Windows avisa as janelas que se registram como shell.
fn aviso_de_shell() -> u32 {
    static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}

/// A faixa da barra: a que o Windows reserva para a dele, ou (sem barra do Windows ali, ou
/// com ela em ocultar automaticamente) uma do mesmo tamanho no pé da tela. `nossa`: a que
/// já reservamos, que não pode ser medida de novo como se fosse do Windows.
fn faixa(t: &crate::encaixe::Tela, nossa: Option<RECT>) -> RECT {
    let (m, l) = (t.tudo, t.livre);
    let do_windows = m.bottom - l.bottom;
    let altura = match nossa {
        Some(n) if n.left == m.left && n.right == m.right && n.bottom == m.bottom => n.bottom - n.top,
        None if do_windows >= 24 => do_windows,
        _ => ((m.bottom - m.top) / 30).max(40),
    };
    RECT { left: m.left, top: m.bottom - altura, right: m.right, bottom: m.bottom }
}

unsafe fn criar_fonte(altura: i32, peso: i32) -> HFONT {
    crate::text::registrar_fontes();
    CreateFontW(-altura.max(8), 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, CLEARTYPE_QUALITY.0 as u32, 0, w!("Tungsten Sans Medium"))
}

unsafe fn criar() -> Option<HWND> {
    let instancia = GetModuleHandleW(None).ok()?;
    let nome = w!("tungsten-barra-console");
    if !CLASSE.get() {
        let classe = WNDCLASSW { lpfnWndProc: Some(procedimento), hInstance: instancia.into(), lpszClassName: nome, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&classe);
        CLASSE.set(true);
    }
    // Sem WS_EX_NOACTIVATE: com o controle a barra precisa tomar a frente. O clique do
    // mouse não ativa (WM_MOUSEACTIVATE), para não tirar o foco do app.
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, nome, w!("Barra do Matrix"), WS_POPUP, 0, 0, 100, 40, None, None, instancia, None).ok()?;
    let escuro = BOOL(1);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, std::mem::size_of_val(&escuro) as u32);
    let canto = DWMWCP_DONOTROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as *const _, std::mem::size_of_val(&canto) as u32);
    // A Tungsten roda como administrador: o aviso só passa com a licença explícita.
    let _ = ChangeWindowMessageFilterEx(hwnd, aviso_de_shell(), MSGFLT_ALLOW, None);
    let _ = RegisterShellHookWindow(hwnd);
    Some(hwnd)
}

fn agora_minuto() -> u16 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    t.wHour * 60 + t.wMinute
}

/// Chamada pelo laço da Tungsten algumas vezes por segundo e a cada aviso do Windows.
/// `passiva`: a barra deve estar à vista sem foco (o modo livre). Com foco, ela fica à vista
/// de qualquer jeito. `outras`: também nas telas que não são a do console.
pub fn atualizar(console: HMONITOR, passiva: bool, outras: bool) {
    let focada = focada();
    let vazia = BARRAS.with(|b| b.borrow().is_empty());
    if !passiva && !focada && vazia {
        return;
    }
    unsafe {
        let frente = GetAncestor(GetForegroundWindow(), GA_ROOT);
        let telas = crate::encaixe::telas();
        avisos(passiva || focada);
        if !passiva {
            CONHECIDAS.with(|c| *c.borrow_mut() = None);
        }
        if !passiva && !focada {
            // Nada à vista: esconde e devolve as faixas, sem ler janela nenhuma.
            BARRAS.with(|b| {
                for b in b.borrow_mut().iter_mut() {
                    b.passiva = false;
                    esconder(b);
                }
            });
            return;
        }
        let quero: Vec<(usize, crate::encaixe::Tela)> = telas.iter().copied().enumerate().filter(|(_, t)| t.alca == console.0 as isize || outras).take(JANELAS.len()).collect();
        // Monitor desligado (ou a opção das outras telas desligada): a barra dele sai.
        let sairam: Vec<Barra> = BARRAS.with(|b| {
            let mut b = b.borrow_mut();
            let (ficam, saem) = std::mem::take(&mut *b).into_iter().partition(|b: &Barra| quero.iter().any(|(_, t)| t.alca == b.tela));
            *b = ficam;
            saem
        });
        for b in sairam {
            let (focada, arrumando, anterior) = (b.focada, b.arrumando, b.anterior);
            b.desfazer();
            if focada && arrumando.is_none() && IsWindow(anterior).as_bool() {
                let _ = SetForegroundWindow(anterior);
            }
        }
        for (_, t) in &quero {
            if BARRAS.with(|b| b.borrow().iter().any(|b| b.tela == t.alca)) {
                continue;
            }
            let Some(hwnd) = criar() else { continue };
            trocar_registro(0, hwnd.0 as usize);
            BARRAS.with(|b| b.borrow_mut().push(Barra::nova(hwnd, t.alca)));
        }
        let mut janelas = crate::alternar::listar(HWND::default());
        janelas.retain(|j| !crate::alternar::fora_da_barra(HWND(j.hwnd as *mut _)));
        if passiva {
            for h in novas(janelas.iter().map(|j| j.hwnd)) {
                if crate::encaixe::AGRESSIVO.load(std::sync::atomic::Ordering::Relaxed) && crate::mouse_controle::controle_em_uso() && !crate::alternar::pedido_de_admin(HWND(h as *mut _)) {
                    crate::encaixe::assumir(h);
                }
            }
        }
        let chamando = CHAMANDO.with(|c| {
            let mut c = c.borrow_mut();
            c.retain(|h| *h != frente.0 as usize && IsWindow(HWND(*h as *mut _)).as_bool());
            let mut c = c.clone();
            c.extend(janelas.iter().map(|j| j.hwnd).filter(|h| crate::alternar::pedido_de_admin(HWND(*h as *mut _))));
            c
        });
        let onde: HashMap<usize, u8> = janelas
            .iter()
            .filter_map(|j| {
                let m = crate::monitors::of_window(HWND(j.hwnd as *mut _)).0 as isize;
                telas.iter().position(|t| t.alca == m).map(|i| (j.hwnd, i as u8 + 1))
            })
            .collect();
        let fixados = fixados();
        let minuto = agora_minuto();
        BARRAS.with(|todas| {
            let mut todas = todas.borrow_mut();
            for b in todas.iter_mut() {
                let Some((numero, t)) = quero.iter().find(|(_, t)| t.alca == b.tela).map(|(i, t)| (*i as u8 + 1, t)) else { continue };
                let era_principal = std::mem::replace(&mut b.principal, t.alca == console.0 as isize);
                let eram_varias = std::mem::replace(&mut b.varias_telas, telas.len() > 1);
                if b.focada && frente == b.hwnd {
                    b.pedido_em = None;
                } else if b.focada && b.pedido_em.is_none_or(|t| t.elapsed() > FOLGA_FOCO) {
                    if b.arrumando.is_some_and(|a| a == frente.0 as usize) || b.mexendo.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                        // A janela arrumada tomou a frente ao se mexer: o controle volta para cá.
                        b.pedido_em = Some(Instant::now());
                        tomar_frente(b.hwnd);
                    } else {
                        // A frente foi para outro lugar (Alt+Tab, um clique fora).
                        marcar_foco(b, false);
                        b.arrumando = None;
                        b.pedido_em = None;
                    }
                }
                // Um app de verdade em tela cheia (vídeo, apresentação) fica sem a barra por
                // cima, como a do Windows faz. Vale a janela de cima DESTA tela, que pode não
                // ser a da frente: o vídeo num monitor e a pessoa no outro.
                let de_cima = if crate::monitors::of_window(frente).0 as isize == b.tela && !e_barra(frente.0 as usize) && !crate::monitors::is_shell(frente) {
                    frente
                } else {
                    janelas.iter().filter(|j| onde.get(&j.hwnd) == Some(&numero)).map(|j| HWND(j.hwnd as *mut _)).find(|h| !IsIconic(*h).as_bool()).unwrap_or_default()
                };
                let coberta = !focada && cobre_a_tela(de_cima, t.tudo);
                b.passiva = passiva && !coberta;
                reservar(b, t, passiva);
                if !(b.passiva || focada) {
                    if IsWindowVisible(b.hwnd).as_bool() {
                        b.cursor.refazer(b.itens.len(), None);
                        let _ = ShowWindow(b.hwnd, SW_HIDE);
                    }
                    continue;
                }
                if !focada && !e_barra(frente.0 as usize) {
                    b.frente = frente.0 as usize;
                }
                let mut itens = if b.principal {
                    juntar(&fixados, &janelas)
                } else {
                    let dela: Vec<_> = janelas.iter().filter(|j| onde.get(&j.hwnd) == Some(&numero)).cloned().collect();
                    juntar(&[], &dela)
                };
                marcar_telas(&mut itens, numero, &onde);
                for i in &mut itens {
                    i.chama = i.janelas.iter().any(|(h, _)| chamando.contains(h));
                }
                let mut mudou = era_principal != b.principal || eram_varias != b.varias_telas;
                if itens != b.itens {
                    // O foco segue o programa, não a posição: uma janela que abre ou fecha no
                    // meio não pode trocar o alvo do próximo botão.
                    if let Some(i) = b.itens.get(b.foco).and_then(|velho| mesmo_item(velho, &itens)) {
                        b.foco = i;
                    }
                    b.foco = b.foco.min(itens.len().saturating_sub(1));
                    b.itens = itens;
                    let sobre = b.cursor.sobre.and_then(|_| icone_no_cursor(b));
                    b.cursor.refazer(b.itens.len(), sobre);
                    mudou = true;
                }
                let r = faixa(t, b.reservada.map(|r| r.0));
                if r != b.faixa || b.fonte.is_invalid() {
                    b.faixa = r;
                    mudou = true;
                    let h = r.bottom - r.top;
                    if b.altura_fonte != h {
                        for f in [b.fonte, b.fonte_peq] {
                            if !f.is_invalid() {
                                let _ = DeleteObject(f);
                            }
                        }
                        b.fonte = criar_fonte((h as f32 * 0.32) as i32, 500);
                        b.fonte_peq = criar_fonte((h as f32 * 0.26) as i32, 500);
                        b.altura_fonte = h;
                    }
                }
                let _ = SetWindowPos(b.hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                if mudou || minuto != b.minuto {
                    b.minuto = minuto;
                    let _ = InvalidateRect(b.hwnd, None, false);
                }
            }
        });
    }
}

/// As janelas que nasceram desde a última volta. Na primeira, nenhuma: as que já estavam
/// abertas são da pessoa, do jeito que ela deixou.
fn novas(agora: impl Iterator<Item = usize>) -> Vec<usize> {
    CONHECIDAS.with(|c| {
        let mut c = c.borrow_mut();
        match c.as_mut() {
            None => {
                *c = Some(agora.collect());
                Vec::new()
            }
            Some(c) => agora.filter(|h| c.insert(*h)).collect(),
        }
    })
}

/// O que o X faz agora nesta janela: o primeiro pede, o segundo mata.
fn fechar_ou_forcar(h: usize, agora: Instant) -> Acao {
    let insiste = crate::encaixe::AGRESSIVO.load(std::sync::atomic::Ordering::Relaxed) && fechando(h, agora) == Some(true);
    FECHANDO.set(if insiste { None } else { Some((h, agora)) });
    if insiste { Acao::Forcar(h) } else { Acao::Fechar(h) }
}

/// Esta janela já recebeu o pedido? `true` depois do instante que separa o segundo aperto
/// de um toque duplo sem querer.
fn fechando(h: usize, agora: Instant) -> Option<bool> {
    let (qual, quando) = FECHANDO.get()?;
    let passou = agora.duration_since(quando);
    (qual == h && passou < Duration::from_secs(15)).then_some(passou >= Duration::from_millis(800))
}

/// O mesmo programa na lista nova: pela janela, ou pelo atalho de um fixado.
fn mesmo_item(velho: &Item, novos: &[Item]) -> Option<usize> {
    novos
        .iter()
        .position(|n| velho.atalho.is_some() && n.atalho == velho.atalho)
        .or_else(|| novos.iter().position(|n| n.janelas.iter().any(|(h, _)| velho.janelas.iter().any(|(v, _)| v == h))))
}

unsafe fn esconder(b: &mut Barra) {
    if b.reservada.take().is_some() {
        crate::encaixe::devolver(b.hwnd);
    }
    if IsWindowVisible(b.hwnd).as_bool() {
        b.cursor.refazer(b.itens.len(), None);
        let _ = ShowWindow(b.hwnd, SW_HIDE);
    }
}

/// A faixa reservada numa tela sem barra do Windows. Só no modo livre: por cima do jogo a
/// barra é passageira, e as janelas não devem encolher e voltar por causa dela.
unsafe fn reservar(b: &mut Barra, t: &crate::encaixe::Tela, quer: bool) {
    let quer = quer && !crate::barra_tarefas::tem_barra(t.monitor());
    if !quer {
        if b.reservada.take().is_some() {
            crate::encaixe::devolver(b.hwnd);
        }
        return;
    }
    let r = faixa(t, b.reservada.map(|r| r.0));
    let pedir = match b.reservada {
        // Outra appbar já ocupa o pé desta tela: não se empilha.
        None => t.livre.bottom == t.tudo.bottom,
        // A tela mudou de tamanho, ou o Explorer reiniciou e esqueceu a reserva.
        Some((antes, quando)) => antes != r || (t.livre.bottom > r.top && quando.elapsed() > Duration::from_secs(5)),
    };
    if pedir {
        b.reservada = Some((r, Instant::now()));
        crate::encaixe::reservar(b.hwnd, r);
    }
}

unsafe fn cobre_a_tela(janela: HWND, tela: RECT) -> bool {
    if janela.0.is_null() || crate::monitors::is_shell(janela) {
        return false;
    }
    // Maximizada com barra de título não é tela cheia, mesmo numa tela sem faixa reservada.
    if IsZoomed(janela).as_bool() && GetWindowLongW(janela, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
        return false;
    }
    let mut r = RECT::default();
    GetWindowRect(janela, &mut r).is_ok() && crate::monitors::covers(r, None, tela)
}

/// Os fixados, relidos de vez em quando.
fn fixados() -> Vec<(PathBuf, String, String)> {
    FIXADOS.with(|f| {
        let mut f = f.borrow_mut();
        if f.0.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            *f = (Some(Instant::now()), ler_fixados());
        }
        f.1.clone()
    })
}

/// A barra em foco, se há uma.
fn com_foco<T>(f: impl FnOnce(&mut Barra) -> T) -> Option<T> {
    BARRAS.with(|b| b.borrow_mut().iter_mut().find(|b| b.focada).map(f))
}

pub fn focada() -> bool {
    BARRAS.with(|b| b.borrow().iter().any(|b| b.focada))
}

/// O toque no Xbox/PS: a barra do console aparece em foco e toma a frente.
pub fn focar(console: HMONITOR, outras: bool) {
    unsafe {
        let anterior = GetAncestor(GetForegroundWindow(), GA_ROOT);
        let tem = || BARRAS.with(|b| b.borrow().iter().any(|b| b.tela == console.0 as isize));
        if !tem() {
            let Some(hwnd) = criar() else { return };
            trocar_registro(0, hwnd.0 as usize);
            BARRAS.with(|b| b.borrow_mut().push(Barra::nova(hwnd, console.0 as isize)));
        }
        let passiva = BARRAS.with(|b| {
            let mut todas = b.borrow_mut();
            let passiva = todas.iter().any(|b| b.passiva);
            if let Some(b) = todas.iter_mut().find(|b| b.tela == console.0 as isize) {
                marcar_foco(b, true);
                b.arrumando = None;
                b.pedido_em = Some(Instant::now());
            }
            for b in todas.iter_mut() {
                b.anterior = anterior;
                b.frente = anterior.0 as usize;
            }
            passiva
        });
        atualizar(console, passiva, outras);
        com_foco(|b| {
            // O foco começa no programa da frente, ou no primeiro.
            b.foco = b.itens.iter().position(|i| i.janelas.iter().any(|(h, _)| *h == b.frente)).unwrap_or(0);
            let _ = InvalidateRect(b.hwnd, None, false);
            tomar_frente(b.hwnd);
        });
    }
}

/// LB/RB: o foco passa para a barra da próxima tela (da esquerda para a direita).
unsafe fn outra_barra(passo: i32) {
    let ordem = crate::encaixe::telas();
    BARRAS.with(|b| {
        let mut todas = b.borrow_mut();
        todas.sort_by_key(|b| ordem.iter().position(|t| t.alca == b.tela));
        let n = todas.len();
        let Some(de) = todas.iter().position(|b| b.focada).filter(|_| n > 1) else { return };
        let para = (de as i32 + passo).rem_euclid(n as i32) as usize;
        let (anterior, frente) = (todas[de].anterior, todas[de].frente);
        todas[de].focada = false;
        todas[de].pedido_em = None;
        let _ = InvalidateRect(todas[de].hwnd, None, false);
        let b = &mut todas[para];
        marcar_foco(b, true);
        b.pedido_em = Some(Instant::now());
        b.anterior = anterior;
        b.frente = frente;
        b.foco = b.itens.iter().position(|i| i.janelas.iter().any(|(h, _)| *h == frente)).unwrap_or(0);
        let _ = InvalidateRect(b.hwnd, None, false);
        // A frente já é nossa (a outra barra): o pedido direto basta; senão, o atalho.
        if !SetForegroundWindow(b.hwnd).as_bool() {
            tomar_frente(b.hwnd);
        }
    });
}

/// A frente pela tecla de atalho registrada (ver o começo do arquivo).
unsafe fn tomar_frente(hwnd: HWND) {
    if GetForegroundWindow() == hwnd {
        return;
    }
    if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_F24].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) {
        let _ = SetForegroundWindow(hwnd);
        return;
    }
    // Um registro que ficou de uma tecla perdida sai antes (ver `try_focus_dashboard`).
    let _ = UnregisterHotKey(hwnd, ATALHO_FOCO);
    if RegisterHotKey(hwnd, ATALHO_FOCO, MOD_NOREPEAT, VK_F24.0 as u32).is_ok() {
        let teclas = [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].map(|flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F24, dwFlags: flags, ..Default::default() } } });
        if SendInput(&teclas, std::mem::size_of::<INPUT>() as i32) != 2 {
            let _ = UnregisterHotKey(hwnd, ATALHO_FOCO);
            let _ = SetForegroundWindow(hwnd);
        }
    } else {
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Tira o foco da barra. `devolver`: a frente volta para quem estava (o B); sem isso, quem
/// chamou vai levar a frente para outro lugar (o app escolhido, a Tungsten).
pub fn soltar(devolver: bool) {
    unsafe {
        BARRAS.with(|todas| {
            let mut todas = todas.borrow_mut();
            let Some(b) = todas.iter_mut().find(|b| b.focada) else { return };
            marcar_foco(b, false);
            b.arrumando = None;
            b.pedido_em = None;
            // Nunca para uma janela encoberta (a Pesquisa fechada): ela seguraria o foco invisível.
            if devolver && GetForegroundWindow() == b.hwnd {
                if IsWindow(b.anterior).as_bool() && !crate::monitors::encoberta(b.anterior) {
                    if IsIconic(b.anterior).as_bool() {
                        let _ = ShowWindow(b.anterior, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(b.anterior);
                } else {
                    // Sem para onde voltar: a área de trabalho. A frente não pode ficar na
                    // barra, que é do Tungsten (o mouse do controle se desliga nela).
                    let _ = SetForegroundWindow(GetShellWindow());
                }
            }
            for b in todas.iter_mut() {
                if !b.passiva {
                    b.cursor.refazer(b.itens.len(), None);
                    let _ = ShowWindow(b.hwnd, SW_HIDE);
                } else {
                    let _ = InvalidateRect(b.hwnd, None, false);
                }
            }
        });
    }
}

/// Um botão do controle com a barra em foco. Devolve o que o laço deve fazer.
pub fn entrada(kind: crate::input::Kind) -> Option<Acao> {
    use crate::input::{Direction, Kind};
    PELO_CONTROLE.set(true);
    crate::mouse_controle::anotar_uso();
    if com_foco(|b| b.arrumando.is_some()).unwrap_or(false) {
        return arrumar(kind);
    }
    match kind {
        Kind::Back => {
            soltar(true);
            return None;
        }
        Kind::TabPrev => unsafe {
            outra_barra(-1);
            return None;
        },
        Kind::TabNext => unsafe {
            outra_barra(1);
            return None;
        },
        _ => {}
    }
    com_foco(|b| {
        let n = b.itens.len();
        let acao = match kind {
            Kind::Move(Direction::Left) if n > 0 => {
                b.foco = (b.foco + n - 1) % n;
                None
            }
            Kind::Move(Direction::Right) if n > 0 => {
                b.foco = (b.foco + 1) % n;
                None
            }
            Kind::Accept => b.itens.get(b.foco).and_then(|i| acao_de(i, b.anterior.0 as usize, b.tela)),
            Kind::Alternate => b.itens.get(b.foco).and_then(|i| i.janelas.first()).map(|(h, _)| fechar_ou_forcar(*h, Instant::now())),
            Kind::Search => {
                if let Some(h) = b.itens.get(b.foco).and_then(|i| janela_a_arrumar(i, b.anterior.0 as usize)) {
                    b.arrumando = Some(h);
                    crate::encaixe::comecar(h);
                }
                None
            }
            Kind::Menu if b.varias_telas => {
                crate::encaixe::juntar(b.tela);
                b.mexendo = Some(Instant::now());
                b.pedido_em = b.mexendo;
                None
            }
            _ => None,
        };
        unsafe {
            let _ = InvalidateRect(b.hwnd, None, false);
        }
        acao
    })
    .flatten()
}

/// A janela que o Y arruma: a do programa que estava na frente, ou a mais recente dele.
fn janela_a_arrumar(item: &Item, frente: usize) -> Option<usize> {
    item.janelas.iter().find(|(h, _)| *h == frente).or(item.janelas.first()).map(|(h, _)| *h)
}

/// Os botões enquanto uma janela é arrumada.
fn arrumar(kind: crate::input::Kind) -> Option<Acao> {
    use crate::input::Kind;
    com_foco(|b| {
        let mut acao = None;
        match kind {
            Kind::Move(d) => crate::encaixe::andar(d),
            Kind::TabPrev => crate::encaixe::outra_tela(-1),
            Kind::TabNext => crate::encaixe::outra_tela(1),
            Kind::Alternate => {
                crate::encaixe::dividir();
                b.mexendo = Some(Instant::now());
            }
            Kind::Accept | Kind::Search => acao = b.arrumando.take().map(Acao::Trazer),
            Kind::Back => {
                crate::encaixe::desfazer();
                b.arrumando = None;
            }
            _ => return None,
        }
        // A janela pode tomar a frente ao se mexer: a barra espera por ela de novo.
        b.pedido_em = Some(Instant::now());
        unsafe {
            let _ = InvalidateRect(b.hwnd, None, false);
        }
        acao
    })
    .flatten()
}

/// O clique (mouse ou cursor do controle) num ícone, desde a última volta.
pub fn clique() -> Option<Acao> {
    let (h, i, botao) = CLIQUE.take()?;
    PELO_CONTROLE.set(false);
    BARRAS.with(|b| {
        let b = b.borrow();
        let b = b.iter().find(|b| b.hwnd.0 as usize == h)?;
        acao_do_mouse(b.itens.get(i)?, b.frente, b.tela, botao)
    })
}

/// O que cada botão do mouse faz num ícone. O direito age na hora e não devolve nada.
fn acao_do_mouse(item: &Item, frente: usize, tela: isize, botao: u32) -> Option<Acao> {
    let janela = janela_a_arrumar(item, frente);
    match botao {
        WM_RBUTTONUP => {
            if let Some(h) = janela {
                crate::encaixe::adiante(h);
            }
            None
        }
        WM_MBUTTONUP => janela.map(Acao::Fechar),
        _ if item.janelas.len() == 1 && item.janelas[0].0 == frente => Some(Acao::Minimizar(frente)),
        _ => acao_de(item, frente, tela),
    }
}

/// O cursor deve acompanhar a janela do último pedido?
pub fn pelo_controle() -> bool {
    PELO_CONTROLE.get()
}

/// Fecha as barras (a Tungsten está saindo).
pub fn destruir() {
    unsafe {
        avisos(false);
        for b in BARRAS.with(|b| std::mem::take(&mut *b.borrow_mut())) {
            b.desfazer();
        }
    }
    // A faixa reservada é devolvida antes de o processo acabar.
    crate::encaixe::esperar(Duration::from_millis(800));
}

/// Onde fica cada ícone: (x, lado do quadrado), centralizados como na barra do Windows 11.
fn posicoes(n: usize, largura: i32, altura: i32) -> Vec<(i32, i32)> {
    let lado = altura;
    let total = lado * n as i32;
    let x0 = (largura - total) / 2;
    (0..n).map(|i| (x0 + lado * i as i32, lado)).collect()
}

/// Em que ícone cai este `x` da barra.
fn icone_em(b: &Barra, x: i32) -> Option<usize> {
    let r = b.faixa;
    posicoes(b.itens.len(), r.right - r.left, r.bottom - r.top).iter().position(|(px, lado)| x >= *px && x < px + lado)
}

unsafe fn icone_no_cursor(b: &Barra) -> Option<usize> {
    let mut p = POINT::default();
    GetCursorPos(&mut p).ok()?;
    let r = b.faixa;
    (p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom).then(|| icone_em(b, p.x - r.left)).flatten()
}

/// O cursor andou, saiu, apertou ou soltou: a animação começa se algo mudou.
unsafe fn cursor(h: HWND, f: impl FnOnce(&Barra) -> (Option<usize>, bool)) {
    BARRAS.with(|todas| {
        let Ok(mut todas) = todas.try_borrow_mut() else { return };
        let Some(b) = todas.iter_mut().find(|b| b.hwnd == h) else { return };
        let (sobre, apertado) = f(b);
        if (sobre, apertado) == (b.cursor.sobre, b.cursor.apertado) {
            return;
        }
        // Só na entrada: o Windows avisa uma vez quando o cursor deixa a janela.
        if b.cursor.sobre.is_none() && sobre.is_some() {
            let mut aviso = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut aviso);
        }
        (b.cursor.sobre, b.cursor.apertado) = (sobre, apertado);
        b.cursor.luz.resize(b.itens.len(), 0.);
        if crate::motion::system_prefers_reduced() || !IsWindowVisible(h).as_bool() {
            b.cursor.passo(1.);
        } else if b.cursor.andou.is_none() {
            b.cursor.andou = Some(Instant::now());
            SetTimer(h, RELOGIO_DO_CURSOR, 10, None);
        }
        let _ = InvalidateRect(h, None, false);
    });
}

unsafe extern "system" fn procedimento(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_HOTKEY if wp.0 == ATALHO_FOCO as usize => {
            let _ = UnregisterHotKey(h, ATALHO_FOCO);
            let _ = SetForegroundWindow(h);
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let x = (lp.0 & 0xffff) as i16 as i32;
            cursor(h, |b| (icone_em(b, x), false));
            let i = BARRAS.with(|b| {
                let b = b.try_borrow().ok()?;
                icone_em(b.iter().find(|b| b.hwnd == h)?, x)
            });
            if let Some(i) = i {
                CLIQUE.set(Some((h.0 as usize, i, m)));
                crate::wake::notify();
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xffff) as i16 as i32;
            // O botão que desceu fora da barra (um arrasto que passa por ela) não aperta nada.
            cursor(h, |b| {
                let i = icone_em(b, x);
                (i, i.is_some() && (m == WM_LBUTTONDOWN || (b.cursor.apertado && wp.0 & 1 != 0 && b.cursor.sobre == i)))
            });
            LRESULT(0)
        }
        SAIU_O_CURSOR => {
            cursor(h, |_| (None, false));
            LRESULT(0)
        }
        WM_TIMER if wp.0 == RELOGIO_DO_CURSOR => {
            BARRAS.with(|b| {
                let Ok(mut b) = b.try_borrow_mut() else { return };
                let Some(b) = b.iter_mut().find(|b| b.hwnd == h) else { return };
                let agora = Instant::now();
                let dt = b.cursor.andou.map_or(1., |t| (agora - t).as_secs_f32());
                b.cursor.andou = b.cursor.passo(dt).then_some(agora);
                if b.cursor.andou.is_none() {
                    let _ = KillTimer(h, RELOGIO_DO_CURSOR);
                }
                let _ = InvalidateRect(h, None, false);
            });
            LRESULT(0)
        }
        _ if m == aviso_de_shell() => {
            if wp.0 as u32 & 0xffff == HSHELL_REDRAW | HSHELL_HIGHBIT {
                CHAMANDO.with(|c| {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        c.insert(lp.0 as usize);
                    }
                });
                MUDOU.set(true);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            BARRAS.with(|b| {
                if let Ok(mut b) = b.try_borrow_mut() {
                    if let Some(b) = b.iter_mut().find(|b| b.hwnd == h) {
                        pintar(dc, b);
                    }
                }
            });
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn cor(r: u8, g: u8, b: u8) -> COLORREF {
    let [r, g, b] = crate::matrix::da_janela([r, g, b]);
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// Entre uma cor e outra: 0 é a primeira.
fn entre(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let canal = |d: u32| {
        let (a, b) = ((a.0 >> d & 0xff) as f32, (b.0 >> d & 0xff) as f32);
        ((a + (b - a) * t).round() as u32) << d
    };
    COLORREF(canal(0) | canal(8) | canal(16))
}

/// O lado do ícone com esta luz: cresce até um oitavo, sempre em pares, para continuar no meio.
fn lado_com_luz(lado: i32, luz: f32) -> i32 {
    lado + (lado as f32 * 0.125 * luz * (2. - luz) / 2.).round() as i32 * 2
}

unsafe fn caixa(dc: HDC, r: RECT, raio: i32, c: COLORREF) {
    let pincel = CreateSolidBrush(c);
    let antes = SelectObject(dc, pincel);
    let _ = RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, raio, raio);
    SelectObject(dc, antes);
    let _ = DeleteObject(pincel);
}

unsafe fn texto(dc: HDC, s: &str, mut r: RECT, c: COLORREF, formato: DRAW_TEXT_FORMAT) {
    if s.is_empty() || r.right <= r.left {
        return;
    }
    SetTextColor(dc, c);
    let mut largo: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(dc, &mut largo, &mut r, formato | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
}

unsafe fn medir(dc: HDC, s: &str) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let mut t = SIZE::default();
    let largo: Vec<u16> = s.encode_utf16().collect();
    let _ = GetTextExtentPoint32W(dc, &largo, &mut t);
    t.cx
}

unsafe fn pintar(dc: HDC, b: &mut Barra) {
    let (w, h) = (b.faixa.right - b.faixa.left, b.faixa.bottom - b.faixa.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, h);
    let antes = SelectObject(mem, bmp);
    // No tema Xbox: os cinzas neutros, o verde e os anéis finos do console.
    let xbox = crate::temas::no_xbox();
    let tom = |casa: COLORREF, console: COLORREF| if xbox { console } else { casa };
    let cor_do_fundo = tom(cor(18, 17, 16), cor(24, 24, 24));
    let fundo = CreateSolidBrush(cor_do_fundo);
    FillRect(mem, &RECT { left: 0, top: 0, right: w, bottom: h }, fundo);
    let _ = DeleteObject(fundo);
    let linha = CreateSolidBrush(tom(cor(52, 49, 46), cor(58, 58, 58)));
    FillRect(mem, &RECT { left: 0, top: 0, right: w, bottom: 1.max(h / 48) }, linha);
    let _ = DeleteObject(linha);
    SetBkMode(mem, TRANSPARENT);
    let caneta = SelectObject(mem, GetStockObject(NULL_PEN));
    let claro = tom(cor(246, 243, 238), cor(255, 255, 255));
    let laranja = tom(cor(255, 160, 46), cor(90, 209, 104));
    let raio = |lado: i32| if xbox { lado / 14 } else { lado / 4 };
    let lado_parado = ((h as f32) * 0.62) as i32;

    /* ---- os ícones ---- */
    let pos = posicoes(b.itens.len(), w, h);
    for (i, item) in b.itens.iter().enumerate() {
        let (x, lado) = pos[i];
        let em_foco = b.focada && i == b.foco;
        let na_frente = item.janelas.iter().any(|(j, _)| *j == b.frente);
        let margem = (lado as f32 * 0.08) as i32;
        let quadro = RECT { left: x + margem, top: margem, right: x + lado - margem, bottom: h - margem };
        // O cursor em cima clareia o que houver: o fundo, o cinza do da frente ou o aviso.
        let luz = b.cursor.luz.get(i).copied().unwrap_or(0.);
        let aceso = |c: COLORREF| entre(c, tom(cor(84, 79, 73), cor(92, 92, 92)), luz * 0.75);
        let lado_icone = lado_com_luz(lado_parado, luz);
        if em_foco && xbox {
            crate::teclado_flutuante::foco_do_xbox(mem, quadro, raio(lado), (h / 28).max(2));
        } else if em_foco {
            caixa(mem, quadro, lado / 4, laranja);
        } else if item.chama {
            caixa(mem, quadro, raio(lado), aceso(tom(cor(92, 56, 12), cor(16, 74, 16))));
        } else if na_frente {
            caixa(mem, quadro, raio(lado), aceso(tom(cor(46, 43, 40), cor(52, 52, 52))));
        } else if luz > 0. {
            caixa(mem, quadro, raio(lado), aceso(cor_do_fundo));
        }
        let chave = item.chave_icone();
        let ico = *b.icones.entry(format!("{chave}@{lado_icone}")).or_insert_with(|| icone(&chave, lado_icone));
        let (ix, iy) = (x + (lado - lado_icone) / 2, (h - lado_icone) / 2 - h / 20);
        match ico {
            Some(bitmap) => {
                let fonte_dc = CreateCompatibleDC(mem);
                let velho = SelectObject(fonte_dc, bitmap);
                let mut info = BITMAP::default();
                GetObjectW(bitmap, std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _));
                let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let _ = GdiAlphaBlend(mem, ix, iy, lado_icone, lado_icone, fonte_dc, 0, 0, info.bmWidth, info.bmHeight.abs(), mistura);
                SelectObject(fonte_dc, velho);
                let _ = DeleteDC(fonte_dc);
            }
            None => {
                // Sem ícone: a inicial do nome num quadrado.
                let r = RECT { left: ix, top: iy, right: ix + lado_icone, bottom: iy + lado_icone };
                caixa(mem, r, raio(lado_icone), tom(cor(70, 66, 62), cor(76, 76, 76)));
                SelectObject(mem, b.fonte);
                let inicial: String = item.nome.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                texto(mem, &inicial, r, claro, DT_CENTER);
            }
        }
        // O traço de aberto: laranja (ou escuro, no foco) para o da frente.
        if !item.janelas.is_empty() {
            let largura = if na_frente || item.chama { lado / 3 } else { lado / 7 };
            let alto = (h / 16).max(2);
            let y = h - margem - alto - h / 24;
            let c = if em_foco && !xbox { cor(40, 20, 4) } else if na_frente || item.chama { laranja } else { tom(cor(160, 154, 146), cor(150, 150, 150)) };
            caixa(mem, RECT { left: x + (lado - largura) / 2, top: y, right: x + (lado + largura) / 2, bottom: y + alto }, alto, c);
        }
    }
    /* ---- o número da tela, no canto de quem está em outra ---- */
    SelectObject(mem, b.fonte_peq);
    for (i, item) in b.itens.iter().enumerate().filter(|(_, i)| b.varias_telas && i.tela > 0) {
        let (x, lado) = pos[i];
        let d = (h as f32 * 0.36) as i32;
        let r = RECT { left: x + lado - d - h / 16, top: h / 16, right: x + lado - h / 16, bottom: h / 16 + d };
        caixa(mem, r, d, tom(cor(70, 66, 62), cor(76, 76, 76)));
        texto(mem, &item.tela.to_string(), r, claro, DT_CENTER);
    }
    let inicio_icones = pos.first().map_or(w / 2, |p| p.0);
    let fim_icones = pos.last().map_or(w / 2, |p| p.0 + p.1);

    /* ---- à esquerda: o nome ---- */
    let nome = if let Some(a) = b.arrumando {
        let titulo = b.itens.iter().flat_map(|i| &i.janelas).find(|(j, _)| *j == a).map_or("", |(_, t)| t.as_str());
        format!("Arrumando: {titulo}")
    } else if let Some(i) = if b.focada { Some(b.foco) } else { b.cursor.sobre } {
        b.itens.get(i).map(|i| i.janelas.first().map_or(i.nome.clone(), |(_, t)| t.clone())).unwrap_or_default()
    } else {
        b.itens.iter().find_map(|i| i.janelas.iter().find(|(j, _)| *j == b.frente).map(|(_, t)| t.clone())).unwrap_or_default()
    };
    SelectObject(mem, b.fonte);
    let esquerda = h / 2;
    texto(mem, &nome, RECT { left: esquerda, top: 0, right: (inicio_icones - h / 3).max(esquerda), bottom: h }, claro, DT_LEFT);

    /* ---- à direita: os botões (em foco) e o relógio ---- */
    let t = windows::Win32::System::SystemInformation::GetLocalTime();
    let hora = format!("{:02}:{:02}", t.wHour, t.wMinute);
    let mut x = w - h / 2 - medir(mem, &hora);
    texto(mem, &hora, RECT { left: x, top: 0, right: w, bottom: h }, claro, DT_LEFT);
    if b.focada {
        SelectObject(mem, b.fonte_peq);
        let bola = (h as f32 * 0.42) as i32;
        let (vermelho, azul, verde, amarelo, cinza) = (tom(cor(210, 64, 64), cor(223, 122, 114)), tom(cor(44, 124, 222), cor(118, 169, 220)), tom(cor(60, 170, 60), cor(134, 192, 108)), tom(cor(206, 160, 30), cor(217, 183, 102)), tom(cor(96, 91, 86), cor(200, 200, 200)));
        // Da direita para a esquerda; numa tela estreita, as últimas não cabem e saem.
        let forcar = crate::encaixe::AGRESSIVO.load(std::sync::atomic::Ordering::Relaxed)
            && b.itens.get(b.foco).and_then(|i| i.janelas.first()).is_some_and(|(h, _)| fechando(*h, Instant::now()).is_some());
        let mut dicas: Vec<(&str, COLORREF, &str)> = if b.arrumando.is_some() {
            vec![("B", vermelho, "Desfazer"), ("A", verde, "Pronto"), ("X", azul, "Dividir"), ("+", cinza, "Encaixar")]
        } else {
            vec![("B", vermelho, "Voltar"), ("X", azul, if forcar { "Forçar" } else { "Fechar" }), ("A", verde, "Abrir"), ("Y", amarelo, "Arrumar")]
        };
        if b.varias_telas {
            dicas.push(("LR", cinza, "Tela"));
            if b.arrumando.is_none() {
                let juntou = crate::encaixe::JUNTOU.load(std::sync::atomic::Ordering::Acquire);
                dicas.push(("=", cinza, if juntou { "Devolver" } else { "Juntar" }));
            }
        }
        x -= h / 2;
        for (botao, c, rotulo) in dicas {
            let lw = medir(mem, rotulo);
            if x - lw - bola - h / 3 < fim_icones + h / 3 {
                break;
            }
            x -= lw;
            texto(mem, rotulo, RECT { left: x, top: 0, right: x + lw + 2, bottom: h }, tom(cor(193, 187, 179), claro), DT_LEFT);
            x -= bola + h / 8;
            let r = RECT { left: x, top: (h - bola) / 2, right: x + bola, bottom: (h + bola) / 2 };
            if xbox {
                crate::teclado_flutuante::anel(mem, r, c, (h / 40).max(1));
            } else {
                let pincel = CreateSolidBrush(c);
                let velho = SelectObject(mem, pincel);
                let _ = Ellipse(mem, r.left, r.top, r.right, r.bottom);
                SelectObject(mem, velho);
                let _ = DeleteObject(pincel);
            }
            texto(mem, botao, r, tom(claro, c), DT_CENTER);
            x -= h / 3;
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
    use crate::alternar::Janela;

    fn janela(h: usize, exe: &str, titulo: &str) -> Janela {
        Janela { hwnd: h, titulo: titulo.into(), icone: if exe.is_empty() { String::new() } else { format!("app-icone:{exe}") }, slot: -1 }
    }

    #[test]
    fn janelas_vao_para_o_fixado_do_mesmo_programa() {
        let fixados = vec![(PathBuf::from("firefox.lnk"), r"c:\ff\firefox.exe".to_string(), "Firefox".to_string()), (PathBuf::from("ex.lnk"), r"c:\windows\explorer.exe".to_string(), "Explorador".to_string())];
        let janelas = [janela(1, r"c:\ff\firefox.exe", "Gmail"), janela(2, r"c:\d\discord.exe", "Discord"), janela(3, r"c:\ff\firefox.exe", "YouTube"), janela(4, "", "Sem exe")];
        let itens = juntar(&fixados, &janelas);
        assert_eq!(itens.len(), 4);
        assert_eq!(itens[0].janelas, vec![(1, "Gmail".into()), (3, "YouTube".into())]);
        assert!(itens[1].janelas.is_empty(), "fixado fechado continua na barra");
        assert_eq!(itens[2].nome, "Discord");
        assert_eq!(itens[3].janelas[0].0, 4, "janela sem executável conhecido não se junta a nada");
    }

    #[test]
    fn o_a_traz_abre_ou_passa_para_a_proxima_janela() {
        let fechado = Item { nome: "Firefox".into(), exe: "ff.exe".into(), atalho: Some("ff.lnk".into()), janelas: vec![], tela: 0, chama: false };
        assert_eq!(acao_de(&fechado, 0, 7), Some(Acao::Abrir { atalho: "ff.lnk".into(), exe: "ff.exe".into(), tela: 7 }));
        let duas = Item { janelas: vec![(10, "a".into()), (11, "b".into())], ..fechado.clone() };
        assert_eq!(acao_de(&duas, 99, 7), Some(Acao::Trazer(10)), "de fora, a mais recente");
        assert_eq!(acao_de(&duas, 10, 7), Some(Acao::Trazer(11)), "já na frente, a próxima");
        assert_eq!(acao_de(&duas, 11, 7), Some(Acao::Trazer(10)), "e dá a volta");
        let uma = Item { janelas: vec![(10, "a".into())], ..fechado };
        assert_eq!(acao_de(&uma, 10, 7), Some(Acao::Trazer(10)));
        assert_eq!(acao_de(&Item::default(), 0, 7), None);
    }

    #[test]
    fn o_mouse_minimiza_o_da_frente_e_o_do_meio_fecha() {
        let uma = Item { exe: "a.exe".into(), janelas: vec![(10, "a".into())], ..Item::default() };
        assert_eq!(acao_do_mouse(&uma, 10, 7, WM_LBUTTONUP), Some(Acao::Minimizar(10)));
        assert_eq!(acao_do_mouse(&uma, 99, 7, WM_LBUTTONUP), Some(Acao::Trazer(10)));
        assert_eq!(acao_do_mouse(&uma, 99, 7, WM_MBUTTONUP), Some(Acao::Fechar(10)));
        assert_eq!(acao_do_mouse(&Item::default(), 99, 7, WM_MBUTTONUP), None);
    }

    #[test]
    fn o_segundo_x_mata_mas_o_toque_duplo_nao() {
        let t = Instant::now();
        assert_eq!(fechar_ou_forcar(5, t), Acao::Fechar(5));
        assert_eq!(fechar_ou_forcar(5, t + Duration::from_millis(200)), Acao::Fechar(5), "sem querer");
        assert_eq!(fechar_ou_forcar(6, t + Duration::from_secs(2)), Acao::Fechar(6), "outra janela");
        assert_eq!(fechar_ou_forcar(6, t + Duration::from_secs(4)), Acao::Forcar(6));
        assert_eq!(fechar_ou_forcar(6, t + Duration::from_secs(6)), Acao::Fechar(6), "recomeça");
        assert_eq!(fechar_ou_forcar(6, t + Duration::from_secs(60)), Acao::Fechar(6), "passou tempo demais");
    }

    #[test]
    fn so_a_janela_que_nasce_e_assumida() {
        assert!(novas([1, 2].into_iter()).is_empty(), "as de antes são da pessoa");
        assert_eq!(novas([1, 2, 3].into_iter()), [3]);
        assert!(novas([2].into_iter()).is_empty());
        assert!(novas([1, 2, 3].into_iter()).is_empty(), "a que sumiu e voltou não é nova");
    }

    #[test]
    fn fixados_na_ordem_do_registro() {
        let mut v: Vec<PathBuf> = ["Edge.lnk", "Câmera.lnk", "Microsoft Edge.lnk", "Novo.lnk"].map(PathBuf::from).into();
        let mut bloco = br"lixo\taskbar\MICROSOFT EDGE.lnk".to_vec();
        bloco.extend(r"\taskbar\Câmera.lnk".encode_utf16().flat_map(u16::to_le_bytes));
        bloco.extend(br"x\Edge.lnk");
        ordenar_fixados(&mut v, &bloco);
        assert_eq!(v, ["Microsoft Edge.lnk", "Câmera.lnk", "Edge.lnk", "Novo.lnk"].map(PathBuf::from));
        ordenar_fixados(&mut v, &[]);
        assert_eq!(v[3], PathBuf::from("Novo.lnk"), "sem o registro, a ordem fica");
    }

    /// A ordem desta máquina. `-- --ignored fixados_daqui --nocapture`.
    #[test]
    #[ignore]
    fn fixados_daqui() {
        eprintln!("{:?}", ler_fixados().iter().map(|f| f.2.clone()).collect::<Vec<_>>());
    }

    #[test]
    fn o_numero_da_tela_so_em_quem_esta_toda_em_outra() {
        let janelas = [janela(1, "a.exe", "A"), janela(2, "a.exe", "A2"), janela(3, "b.exe", "B")];
        let mut itens = juntar(&[(PathBuf::from("c.lnk"), "c.exe".into(), "C".into())], &janelas);
        marcar_telas(&mut itens, 1, &HashMap::from([(1, 2), (2, 1), (3, 2)]));
        assert_eq!(itens.iter().map(|i| i.tela).collect::<Vec<_>>(), [0, 0, 2], "fixado fechado, uma aqui e outra lá, só lá");
    }

    #[test]
    fn o_foco_segue_o_programa_quando_a_lista_muda() {
        let antes = juntar(&[], &[janela(1, "a.exe", "A"), janela(2, "b.exe", "B")]);
        let depois = juntar(&[], &[janela(9, "n.exe", "Novo"), janela(1, "a.exe", "A"), janela(2, "b.exe", "B outro título")]);
        assert_eq!(mesmo_item(&antes[1], &depois), Some(2));
        assert_eq!(mesmo_item(&antes[1], &depois[..2]), None);
    }

    #[test]
    fn a_faixa_e_a_do_windows_ou_uma_nossa_estavel() {
        let tudo = RECT { left: 2560, top: 0, right: 4480, bottom: 1080 };
        let t = |pe: i32| crate::encaixe::Tela { alca: 1, tudo, livre: RECT { bottom: pe, ..tudo } };
        assert_eq!(faixa(&t(1032), None).top, 1032, "a do Windows");
        let nossa = faixa(&t(1080), None);
        assert_eq!(nossa.top, 1040);
        assert_eq!(faixa(&t(1040), Some(nossa)), nossa, "depois de reservada não muda");
    }

    #[test]
    fn o_icone_acende_com_o_cursor_e_apaga_sem_ele() {
        let mut c = Cursor::default();
        c.refazer(3, None);
        assert!(!c.passo(1.), "sem cursor, nada anda");
        c.sobre = Some(1);
        assert!(c.passo(ACENDER / 2.));
        assert!((c.luz[1] - 0.5).abs() < 1e-3 && c.luz[0] == 0.);
        c.sobre = Some(2);
        assert!(!c.passo(ACENDER), "um apaga enquanto o outro acende");
        assert_eq!(c.luz, [0., 0., 1.]);
        c.apertado = true;
        assert!(!c.passo(1.));
        assert_eq!(c.luz[2], 0.4, "apertado, afunda");
        c.refazer(2, Some(2));
        assert_eq!((c.sobre, c.luz.as_slice()), (None, &[0., 0.][..]), "o ícone saiu da lista");
        // Cresce no meio, e cabe no quadrado dele.
        for lado in [24, 29, 30, 59, 60] {
            assert_eq!(lado_com_luz(lado, 0.), lado);
            for l in [0.1, 0.5, 1.] {
                let maior = lado_com_luz(lado, l);
                assert!((maior - lado) % 2 == 0 && maior >= lado && maior as f32 <= lado as f32 / 0.62 * 0.80);
            }
        }
    }

    /// As mensagens do cursor na janela de verdade (escondida: nada aparece na tela).
    #[test]
    fn a_janela_ouve_o_cursor() {
        unsafe {
            let h = criar().expect("janela");
            let itens = juntar(&[], &[janela(1, "a.exe", "A"), janela(2, "b.exe", "B")]);
            BARRAS.with(|b| b.borrow_mut().push(Barra { itens, faixa: RECT { left: 0, top: 0, right: 400, bottom: 40 }, ..Barra::nova(h, 0) }));
            let luz = || BARRAS.with(|b| b.borrow()[0].cursor.luz.clone());
            let mandar = |m: u32, w: usize, x: isize| SendMessageW(h, m, WPARAM(w), LPARAM(x));
            mandar(WM_MOUSEMOVE, 0, 170);
            assert_eq!(luz(), [1., 0.]);
            mandar(WM_MOUSEMOVE, 0, 210);
            assert_eq!(luz(), [0., 1.]);
            mandar(WM_LBUTTONDOWN, 1, 210);
            assert_eq!(luz(), [0., 0.4]);
            mandar(WM_LBUTTONUP, 0, 210);
            assert_eq!(luz(), [0., 1.]);
            assert_eq!(CLIQUE.take(), Some((h.0 as usize, 1, WM_LBUTTONUP)), "o clique continua valendo");
            mandar(WM_MOUSEMOVE, 0, 20);
            assert_eq!(luz(), [0., 0.], "fora dos ícones");
            mandar(WM_MOUSEMOVE, 0, 170);
            mandar(SAIU_O_CURSOR, 0, 0);
            assert_eq!(luz(), [0., 0.]);
            for b in BARRAS.with(|b| std::mem::take(&mut *b.borrow_mut())) { b.desfazer(); }
        }
    }

    #[test]
    fn o_fixado_antigo_ja_diz_matrix() {
        let nome = |n: &str, exe: &str| nome_do_fixado(n.into(), exe);
        assert_eq!(nome("Tungsten", r"c:\program files\vitrine\vitrine_shell.exe"), "Matrix");
        assert_eq!(nome("Meu console", r"c:\program files\vitrine\vitrine_shell.exe"), "Meu console");
        assert_eq!(nome("Tungsten", r"c:\outro\tungsten.exe"), "Tungsten");
    }

    #[test]
    fn icones_no_meio_e_sem_sobrepor() {
        let p = posicoes(3, 1000, 48);
        assert_eq!(p, vec![(428, 48), (476, 48), (524, 48)]);
        assert!(posicoes(0, 1000, 48).is_empty());
    }

    /// A barra de verdade na tela principal, sem foco, por dois segundos. `-- --ignored barra_console_na_tela --nocapture`.
    #[test]
    #[ignore]
    fn barra_console_na_tela() {
        unsafe {
            let tela = windows::Win32::Graphics::Gdi::MonitorFromWindow(GetDesktopWindow(), windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY);
            atualizar(tela, true, true);
            let fim = Instant::now() + Duration::from_secs(4);
            while Instant::now() < fim {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            let itens = BARRAS.with(|b| b.borrow().first().map(|b| (b.itens.len(), b.faixa, IsWindowVisible(b.hwnd).as_bool())));
            eprintln!("barra: {itens:?}");
            assert!(itens.is_some_and(|(_, _, v)| v));
            destruir();
        }
    }

    /// A barra desenhada num arquivo, com os apps de verdade desta máquina, em foco no
    /// segundo item. `-- --ignored foto_da_barra --nocapture` (E:\vtmp\barra-console.bmp).
    #[test]
    #[ignore]
    fn foto_da_barra() {
        if std::env::var_os("VITRINE_FOTO_XBOX").is_some() { crate::temas::usar(crate::temas::Tema::Xbox); }
        unsafe {
            let (w, h) = if std::env::var_os("VITRINE_FOTO_CURSOR").is_some() { (2400, 96) } else { (1600, 48) };
            let fixados = ler_fixados();
            let janelas = crate::alternar::listar(HWND::default());
            let itens = juntar(&fixados, &janelas);
            let frente = itens.iter().find_map(|i| i.janelas.first()).map_or(0, |j| j.0);
            let sobre = std::env::var("VITRINE_FOTO_CURSOR").ok().and_then(|v| v.parse().ok());
            let n = itens.len();
            let mut cursor = Cursor::default();
            cursor.refazer(n, sobre);
            let mut b = Barra {
                cursor, itens, foco: 1, focada: sobre.is_none(), frente, passiva: true, varias_telas: true,
                faixa: RECT { left: 0, top: 0, right: w, bottom: h }, fonte: criar_fonte((h as f32 * 0.32) as i32, 500),
                fonte_peq: criar_fonte((h as f32 * 0.26) as i32, 500), altura_fonte: h, ..Barra::nova(HWND::default(), 0)
            };
            let tela = GetDC(None);
            let mem = CreateCompatibleDC(tela);
            let bmp = CreateCompatibleBitmap(tela, w, h);
            let velho = SelectObject(mem, bmp);
            pintar(mem, &mut b);
            let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut px = vec![0u8; (w * h * 4) as usize];
            GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            SelectObject(mem, velho);
            let mut arq = Vec::new();
            arq.extend_from_slice(b"BM");
            arq.extend_from_slice(&(54 + px.len() as u32).to_le_bytes());
            arq.extend_from_slice(&[0; 4]);
            arq.extend_from_slice(&54u32.to_le_bytes());
            arq.extend_from_slice(&40u32.to_le_bytes());
            arq.extend_from_slice(&w.to_le_bytes());
            arq.extend_from_slice(&h.to_le_bytes());
            arq.extend_from_slice(&1u16.to_le_bytes());
            arq.extend_from_slice(&32u16.to_le_bytes());
            arq.extend_from_slice(&[0; 24]);
            arq.extend_from_slice(&px);
            std::fs::write(r"E:\vtmp\barra-console.bmp", arq).unwrap();
            eprintln!("itens: {:?}", b.itens.iter().map(|i| (&i.nome, i.janelas.len())).collect::<Vec<_>>());
        }
    }
}
