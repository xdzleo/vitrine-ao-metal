//! A BARRA DE TAREFAS SOME DA TELA DO CONSOLE, E NÃO VOLTA SOZINHA.
//!
//! Esconder de fora não basta: o Explorer mostra a barra de novo quando o mouse encosta na
//! borda, quando um programa pede atenção ou quando se aperta a tecla Windows, e ela pisca
//! por cima da dashboard e do jogo. Por isso a guarda roda DENTRO do Explorer
//! (`native/barra/barra.cpp`): um gancho de mensagens na thread da barra carrega a DLL lá,
//! e ela tira o "mostrar" de toda mudança de posição antes de acontecer.
//!
//! QUANDO: só na tela do console, e só enquanto quem está na frente é o Tungsten ou o jogo
//! aberto por ele. Na área de trabalho (Alt+Tab para outro programa, o modo livre) a barra
//! volta. As das outras telas só são presas quando a barra do console aparece nelas também
//! (o modo livre, ver `barra_console`).
//!
//! A BARRA DA TV TAMBÉM: com um jogo cobrindo a TV, `guarda_tv` pede a tela dela, e o laço
//! a junta às desta guarda. Antes ela era escondida de fora, com `ShowWindow`, e só voltava
//! se a próxima abertura mostrasse toda barra escondida.
//!
//! SEM O TUNGSTEN, A BARRA VOLTA: a DLL sabe o PID de quem a prendeu e se solta sozinha
//! quando esse processo some, e devolve a barra como o Explorer a queria.
//!
//! SÓ AS BARRAS NUMA TELA DE VERDADE. O Explorer esconde a barra de um monitor que saiu e a
//! deixa ali, desmontada, fora de toda tela. Medida pela tela "mais próxima", ela contava
//! como uma barra da tela do console: era presa, solta e mostrada, e a abertura mostrava
//! todas as escondidas. Em três dias foram 16 fantasmas à vista, no mesmo Explorer em que o
//! relógio da barra principal estava parado havia três dias (essa parada não se repetiu em
//! teste). Agora a tela de cada barra é a que ela cobre (`tela_da_barra`), e a de nenhuma
//! tela fica como o Explorer deixou.
//!
//! A CÓPIA: a DLL fica carregada no Explorer enquanto segura uma barra. Carregada de
//! `media/`, ela travaria o arquivo e a próxima atualização do Tungsten falharia. O Explorer
//! carrega uma cópia com o começo do SHA-256 no nome, e uma versão nova nunca briga com a velha:
//! a nova manda a anterior soltar, e a solta sai da memória.
//!
//! SÓ O MATRIX INSTALADO ENTRA NO EXPLORER. Cada compilação e cada perfil de teste carregava a
//! sua cópia lá, na barra de quem está usando o PC: 108 num Explorer de quatro dias (ver `liberado`).
use std::path::PathBuf;
use std::sync::Mutex;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HMODULE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Estado {
    modulo: HMODULE,
    gancho: HOOKPROC,
    /// As barras presas agora.
    presas: Vec<isize>,
    /// O Explorer não respondeu: só tenta prender de novo depois disto. Sem essa folga,
    /// cada volta do laço esperaria meio segundo por ele, e a Tungsten travaria junto.
    folga: Option<std::time::Instant>,
}
unsafe impl Send for Estado {}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
/// Falhou uma vez (sem a DLL, ou o Windows recusou): não tenta a cada volta do laço.
static DESISTIU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn msg(nome: PCWSTR) -> u32 {
    unsafe { RegisterWindowMessageW(nome) }
}

/// A DLL que veio com o Tungsten, ao lado do executável.
fn dll_de_fabrica() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // Nos testes o executável fica em `deps/`, um nível abaixo de `media/`.
    exe.ancestors().skip(1).take(2).map(|d| d.join("media").join("tungsten_barra.dll")).find(|p| p.is_file())
}

/// A cópia que o Explorer carrega, com o conteúdo no nome.
fn copia() -> Option<PathBuf> {
    use sha2::Digest;
    let dados = std::fs::read(dll_de_fabrica()?).ok()?;
    let hash = sha2::Sha256::digest(&dados);
    let nome: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let dir = crate::emulators::directory().join("barra");
    let alvo = dir.join(format!("tungsten_barra-{nome}.dll"));
    if alvo.metadata().map(|m| m.len()).ok() != Some(dados.len() as u64) {
        std::fs::create_dir_all(&dir).ok()?;
        let parcial = alvo.with_extension("parcial");
        std::fs::write(&parcial, &dados).ok()?;
        std::fs::rename(&parcial, &alvo).ok()?;
    }
    limpar(&dir, &alvo);
    Some(alvo)
}

/// As cópias de outras versões. A que um Explorer ainda usa o Windows não deixa apagar, e fica.
fn limpar(dir: &std::path::Path, atual: &std::path::Path) {
    for a in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|a| a.path()) {
        let nossa = a.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("tungsten_barra-") && (n.ends_with(".dll") || n.ends_with(".parcial")));
        if nossa && a != atual {
            let _ = std::fs::remove_file(a);
        }
    }
}

/// Este programa pode entrar no Explorer? Não quando saiu da pasta do cargo, nem com os dados
/// noutro lugar que não o da pessoa (os perfis de teste trocam `LOCALAPPDATA`).
/// `VITRINE_BARRA_DE_VERDADE=1` libera, para quem vai testar de propósito na própria barra.
fn liberado(do_cargo: bool, dados: Option<&std::path::Path>, da_pessoa: Option<&std::path::Path>, de_proposito: bool) -> bool {
    let igual = |a: &std::path::Path, b: &std::path::Path| {
        let inteiro = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.into()).to_string_lossy().trim_end_matches('\\').to_lowercase();
        inteiro(a) == inteiro(b)
    };
    // Sem a pasta da pessoa não há com o que comparar.
    de_proposito || !do_cargo && da_pessoa.is_none_or(|p| dados.is_some_and(|d| igual(d, p)))
}

fn pode_entrar() -> bool {
    #[cfg(test)]
    if tests::AREA_ISOLADA.get() {
        return true;
    }
    static PODE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PODE.get_or_init(|| {
        use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
        let da_pessoa = unsafe {
            SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None).ok().and_then(|p| {
                let texto = p.to_string().ok();
                windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                texto.map(PathBuf::from)
            })
        };
        // O cargo deixa `.cargo-lock` na pasta de saída (os testes ficam um nível abaixo).
        let do_cargo = cfg!(test) || std::env::current_exe().is_ok_and(|e| e.ancestors().skip(1).take(2).any(|d| d.join(".cargo-lock").exists()));
        let pode = liberado(do_cargo, std::env::var_os("LOCALAPPDATA").map(PathBuf::from).as_deref(), da_pessoa.as_deref(),
            std::env::var_os("VITRINE_BARRA_DE_VERDADE").is_some_and(|v| v == "1"));
        if !pode {
            eprintln!("barra: compilação ou perfil de teste, a barra do Windows fica como está");
        }
        pode
    })
}

fn carregar() -> Option<Estado> {
    carregar_de(&copia()?)
}

fn carregar_de(caminho: &std::path::Path) -> Option<Estado> {
    let largo: Vec<u16> = caminho.as_os_str().encode_wide_z();
    unsafe {
        let modulo = LoadLibraryW(PCWSTR(largo.as_ptr())).ok()?;
        let proc = GetProcAddress(modulo, s!("TungstenBarraGancho"))?;
        Some(Estado { modulo, gancho: Some(std::mem::transmute(proc)), presas: Vec::new(), folga: None })
    }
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

/// A tela de uma barra de tarefas pelo retângulo dela: a que ela mais cobre, ou, para a que
/// se oculta sozinha (quase inteira fora da tela), aquela em cuja borda ela encosta com o
/// comprimento todo. Nenhuma: é a barra de um monitor que saiu, que o Explorer esconde e
/// desmonta, e que nunca é presa nem mostrada. A DLL usa a mesma regra (`numa_tela`).
fn tela_da_barra(r: RECT, telas: &[RECT]) -> Option<usize> {
    if r.right <= r.left || r.bottom <= r.top {
        return None;
    }
    let cobre = |t: &RECT| {
        let largura = (r.right.min(t.right) - r.left.max(t.left)).max(0) as i64;
        let altura = (r.bottom.min(t.bottom) - r.top.max(t.top)).max(0) as i64;
        largura * altura
    };
    let maior = telas.iter().enumerate().map(|(i, t)| (i, cobre(t))).filter(|(_, a)| *a > 0).max_by_key(|(_, a)| *a);
    if let Some((i, _)) = maior {
        return Some(i);
    }
    const FOLGA: i32 = 8;
    let deitada = r.right - r.left >= r.bottom - r.top;
    telas.iter().position(|m| {
        if deitada {
            r.left == m.left && r.right == m.right && r.bottom >= m.top - FOLGA && r.top <= m.bottom + FOLGA
        } else {
            r.top == m.top && r.bottom == m.bottom && r.right >= m.left - FOLGA && r.left <= m.right + FOLGA
        }
    })
}

/// As barras de tarefas que existem agora numa tela de verdade, à vista ou não, com a tela
/// de cada uma.
pub fn barras() -> Vec<(HWND, windows::Win32::Graphics::Gdi::HMONITOR)> {
    unsafe extern "system" fn visita(hwnd: HWND, data: LPARAM) -> BOOL {
        let lista = &mut *(data.0 as *mut Vec<HWND>);
        let mut classe = [0u16; 32];
        let n = GetClassNameW(hwnd, &mut classe).max(0) as usize;
        let c = String::from_utf16_lossy(&classe[..n]);
        if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" {
            lista.push(hwnd);
        }
        BOOL(1)
    }
    let mut lista: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(visita), LPARAM(&mut lista as *mut _ as isize));
        let telas = crate::encaixe::telas();
        let retangulos: Vec<RECT> = telas.iter().map(|t| t.tudo).collect();
        lista
            .into_iter()
            .filter_map(|h| {
                let mut r = RECT::default();
                GetWindowRect(h, &mut r).ok()?;
                tela_da_barra(r, &retangulos).map(|i| (h, telas[i].monitor()))
            })
            .collect()
    }
}

/// A barra de tarefas do Windows nesta tela (a principal ou uma secundária), se houver.
pub fn barra_da_tela(tela: windows::Win32::Graphics::Gdi::HMONITOR) -> Option<HWND> {
    barras().into_iter().find(|(_, m)| *m == tela).map(|(h, _)| h)
}

/// Manda uma das duas mensagens da guarda, sem nunca esperar por um Explorer travado.
unsafe fn mandar(barra: HWND, nome: PCWSTR, w: usize) -> bool {
    let mut r = 0usize;
    0 != SendMessageTimeoutW(barra, msg(nome), WPARAM(w), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 500, Some(&mut r)).0
}

/// O Windows tem uma barra dele nesta tela (à vista ou presa)?
pub fn tem_barra(tela: windows::Win32::Graphics::Gdi::HMONITOR) -> bool {
    barras().iter().any(|(_, m)| *m == tela)
}

/* O GANCHO SÓ LEVA A GUARDA PARA DENTRO, E SAI. Enquanto existe, toda mensagem que a thread da
 * barra recebe passa por ele, e o Explorer inteiro paga. A guarda fica presa à barra (a DLL se
 * segura lá dentro até soltar) e ouve sozinha o pedido de soltar. */
unsafe fn prender(e: &Estado, barra: HWND, thread: u32, dono: usize) -> windows::core::Result<bool> {
    let gancho = SetWindowsHookExW(WH_CALLWNDPROC, e.gancho, e.modulo, thread)?;
    let respondeu = mandar(barra, w!("Tungsten.Barra.Prender"), dono);
    let _ = UnhookWindowsHookEx(gancho);
    Ok(respondeu)
}

/// Chamada a cada volta do laço, barata: `telas` são as que devem ficar sem a barra do
/// Windows agora; vazia, todas voltam.
pub fn manter(telas: &[windows::Win32::Graphics::Gdi::HMONITOR]) {
    let mut guarda = ESTADO.lock().unwrap_or_else(|e| e.into_inner());
    if telas.is_empty() {
        if let Some(e) = guarda.as_mut() {
            for b in std::mem::take(&mut e.presas) {
                unsafe { mandar(HWND(b as *mut _), w!("Tungsten.Barra.Soltar"), 0); }
            }
        }
        return;
    }
    if guarda.is_none() {
        if !pode_entrar() {
            return;
        }
        if DESISTIU.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        match carregar() {
            Some(e) => *guarda = Some(e),
            None => {
                DESISTIU.store(true, std::sync::atomic::Ordering::Relaxed);
                eprintln!("barra: a guarda não carregou");
                return;
            }
        }
    }
    let e = guarda.as_mut().unwrap();
    let todas = barras();
    let pid = std::process::id() as usize;
    // A que mudou de tela (ou sumiu, com o Explorer reiniciado) é solta.
    let mut ficam = Vec::new();
    for b in std::mem::take(&mut e.presas) {
        match todas.iter().find(|(h, _)| h.0 as isize == b) {
            // À vista: outra cópia a soltou (dois abertos ao mesmo tempo). Prende de novo abaixo.
            Some((h, m)) if telas.contains(m) => if !unsafe { IsWindowVisible(*h).as_bool() } { ficam.push(h.0 as isize) },
            Some((h, _)) => unsafe { mandar(*h, w!("Tungsten.Barra.Soltar"), 0); },
            None => {}
        }
    }
    e.presas = ficam;
    if e.folga.is_some_and(|t| std::time::Instant::now() < t) {
        return;
    }
    e.folga = None;
    for (h, m) in todas {
        if !telas.contains(&m) || e.presas.contains(&(h.0 as isize)) {
            continue;
        }
        unsafe {
            let tid = GetWindowThreadProcessId(h, None);
            if tid == 0 {
                continue;
            }
            let respondeu = match prender(e, h, tid, pid) {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("barra: gancho recusado ({err})");
                    false
                }
            };
            if !respondeu {
                e.folga = Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
                return;
            }
            // Presa só se ficou escondida: senão a próxima volta tenta de novo.
            if !IsWindowVisible(h).as_bool() {
                e.presas.push(h.0 as isize);
            } else {
                e.folga = Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
            }
        }
    }
}

/// Solta todas: o Tungsten está fechando.
pub fn soltar_tudo() {
    manter(&[]);
    // A DLL do nosso processo fica: o Explorer larga a dele sozinho.
    *ESTADO.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    thread_local! {
        /// Esta thread está na área de trabalho separada do teste, onde não há Explorer.
        pub static AREA_ISOLADA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    #[test]
    fn so_o_instalado_entra_no_explorer() {
        use super::liberado;
        let p = |s: &'static str| Some(std::path::Path::new(s));
        let casa = p(r"C:\Users\a\AppData\Local");
        assert!(liberado(false, casa, casa, false), "o instalado");
        assert!(liberado(false, p(r"c:\users\A\appdata\local\\"), casa, false), "a mesma pasta, escrita de outro jeito");
        assert!(!liberado(true, casa, casa, false), "uma compilação");
        assert!(!liberado(false, p(r"E:\vtmp\g1\perfil"), casa, false), "um perfil de teste");
        assert!(!liberado(false, None, casa, false));
        assert!(liberado(true, p(r"E:\vtmp"), casa, true), "de propósito");
        assert!(!super::pode_entrar() || std::env::var_os("VITRINE_BARRA_DE_VERDADE").is_some(), "os testes não entram");
    }

    const AREA: &str = "matrix-teste-barra";

    /// O programa do teste abaixo: uma janela da classe da barra. Só na área separada, porque
    /// na de verdade outro programa a tomaria pela barra do Windows.
    #[test]
    #[ignore = "é aberto pelo teste a_guarda_numa_area_isolada"]
    fn hospedeiro() {
        use windows::core::w;
        use windows::Win32::Foundation::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        if std::env::var_os("MATRIX_TESTE_BARRA_HOSPEDEIRO").is_none() { return; }
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // Quantas mensagens de mouse e teclado chegaram: a guarda não pode ficar com nenhuma.
            static ENTRADAS: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
            use std::sync::atomic::Ordering::Relaxed;
            match m {
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_KEYDOWN => { ENTRADAS.fetch_add(1, Relaxed); LRESULT(0) }
                WM_APP => LRESULT(ENTRADAS.load(Relaxed)),
                WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
                _ => DefWindowProcW(h, m, w, l),
            }
        }
        unsafe {
            let c = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
            RegisterClassW(&c);
            let t = crate::encaixe::telas()[0].tudo;
            CreateWindowExW(WS_EX_TOOLWINDOW, c.lpszClassName, w!(""), WS_POPUP | WS_VISIBLE, t.left, t.bottom - 48, t.right - t.left, 48, None, None, None, None).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
        }
    }

    /// A guarda inteira, sem o Explorer: noutra área de trabalho, que ninguém vê, num processo
    /// com uma janela da classe da barra. Prende, deixa o mouse e o teclado passarem, troca de
    /// cópia sem empilhar, solta, e no fim nenhuma DLL sobra na memória dele.
    #[test]
    fn a_guarda_numa_area_isolada() {
        use windows::core::{HSTRING, PWSTR};
        use windows::Win32::Foundation::*;
        use windows::Win32::System::Diagnostics::ToolHelp::*;
        use windows::Win32::System::StationsAndDesktops::*;
        use windows::Win32::System::Threading::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let espera = |o_que: &str, f: &dyn Fn() -> bool| {
            let ate = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !f() {
                assert!(std::time::Instant::now() < ate, "não aconteceu: {o_que}");
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        };
        let pasta = std::env::temp_dir().join(format!("matrix-barra-isolada-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let copias = ["tungsten_barra-a.dll", "tungsten_barra-b.dll"].map(|n| pasta.join(n));
        for c in &copias { std::fs::copy(super::dll_de_fabrica().expect("a DLL da barra"), c).unwrap(); }
        unsafe {
            let area = CreateDesktopW(&HSTRING::from(AREA), windows::core::PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).expect("área separada");
            SetThreadDesktop(area).expect("entrar na área separada");
            AREA_ISOLADA.set(true);
            let largo = |s: String| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
            let mut onde = largo(format!("WinSta0\\{AREA}"));
            let mut linha = largo(format!("\"{}\" --ignored --exact barra_tarefas::tests::hospedeiro", std::env::current_exe().unwrap().display()));
            let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(onde.as_mut_ptr()), ..Default::default() };
            let mut pi = PROCESS_INFORMATION::default();
            std::env::set_var("MATRIX_TESTE_BARRA_HOSPEDEIRO", "1");
            let abriu = CreateProcessW(None, PWSTR(linha.as_mut_ptr()), None, None, false, CREATE_NO_WINDOW, None, None, &si, &mut pi);
            std::env::remove_var("MATRIX_TESTE_BARRA_HOSPEDEIRO");
            abriu.expect("hospedeiro");
            struct Fim(HANDLE);
            impl Drop for Fim { fn drop(&mut self) { unsafe { let _ = TerminateProcess(self.0, 0); } } }
            let _fim = Fim(pi.hProcess);
            espera("a janela do hospedeiro", &|| !super::barras().is_empty());
            let (barra, tela) = super::barras()[0];
            let mut pid = 0;
            GetWindowThreadProcessId(barra, Some(&mut pid));
            assert_eq!(pid, pi.dwProcessId, "nunca a barra de verdade");
            let visivel = || IsWindowVisible(barra).as_bool();
            let na_memoria = || {
                let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) else { return 99 };
                let mut m = MODULEENTRY32W { dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
                let (mut n, mut tem) = (0, Module32FirstW(s, &mut m).is_ok());
                while tem {
                    n += String::from_utf16_lossy(&m.szModule).starts_with("tungsten_barra-") as i32;
                    tem = Module32NextW(s, &mut m).is_ok();
                }
                let _ = CloseHandle(s);
                n
            };
            let ouve = || {
                let antes = SendMessageW(barra, WM_APP, WPARAM(0), LPARAM(0)).0;
                for (m, w) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_KEYDOWN, 0x0D)] { PostMessageW(barra, m, WPARAM(w), LPARAM(0)).unwrap(); }
                espera("o mouse e o teclado chegarem", &|| SendMessageW(barra, WM_APP, WPARAM(0), LPARAM(0)).0 >= antes + 3);
            };
            *super::ESTADO.lock().unwrap() = super::carregar_de(&copias[0]);
            super::manter(&[tela]);
            assert!(!visivel(), "presa e escondida");
            ouve();
            // Outra cópia entra com esta ainda viva: fica uma só.
            let outra = super::carregar_de(&copias[1]).unwrap();
            assert!(super::prender(&outra, barra, GetWindowThreadProcessId(barra, None), std::process::id() as usize).unwrap());
            espera("a anterior sair da memória", &|| na_memoria() == 1);
            assert!(!visivel());
            // Ela solta (o outro fechou), e o que ainda quer a barra presa a prende de novo.
            super::mandar(barra, windows::core::w!("Tungsten.Barra.Soltar"), 0);
            assert!(visivel(), "nada ficou por baixo segurando");
            super::manter(&[tela]);
            assert!(!visivel(), "presa de novo");
            super::soltar_tudo();
            assert!(visivel());
            ouve();
            espera("nenhuma cópia na memória", &|| na_memoria() == 0);
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// A guarda de verdade, no Explorer desta máquina: prende, confere que a barra não
    /// volta nem com `ShowWindow`, e solta. `VITRINE_BARRA_DE_VERDADE=1`, `-- --ignored barra_de_verdade --nocapture`.
    #[test]
    #[ignore = "mexe na barra de tarefas da máquina"]
    fn barra_de_verdade() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let (barra, tela) = super::barras().into_iter().find(|(h, _)| unsafe {
            let mut c = [0u16; 32];
            let n = GetClassNameW(*h, &mut c) as usize;
            String::from_utf16_lossy(&c[..n]) == "Shell_TrayWnd"
        }).expect("barra principal");
        super::manter(&[tela]);
        unsafe {
            assert!(!IsWindowVisible(barra).as_bool(), "presa e escondida");
            let _ = ShowWindow(barra, SW_SHOWNA);
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!IsWindowVisible(barra).as_bool(), "o ShowWindow não a traz de volta");
        }
        super::soltar_tudo();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(unsafe { IsWindowVisible(barra).as_bool() }, "solta, volta");
    }

    /// O dono cai com a barra presa: ela volta sozinha em até um segundo, sem ninguém
    /// mexer nela. `VITRINE_BARRA_DE_VERDADE=1`, `-- --ignored dono_que_cai --nocapture`.
    #[test]
    #[ignore]
    fn dono_que_cai() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let (barra, tela) = super::barras().into_iter().find(|(h, _)| unsafe {
            let mut c = [0u16; 32];
            let n = GetClassNameW(*h, &mut c) as usize;
            String::from_utf16_lossy(&c[..n]) == "Shell_TrayWnd"
        }).expect("barra principal");
        // O gancho entra pelo caminho normal; a barra passa a ser de outro processo.
        super::manter(&[tela]);
        super::manter(&[]);
        let mut filho = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null()).spawn().expect("processo dono");
        unsafe {
            let estado = super::ESTADO.lock().unwrap();
            let _ = super::prender(estado.as_ref().unwrap(), barra, GetWindowThreadProcessId(barra, None), filho.id() as usize);
        }
        assert!(!unsafe { IsWindowVisible(barra).as_bool() }, "presa pelo outro");
        let _ = filho.kill();
        let _ = filho.wait();
        std::thread::sleep(std::time::Duration::from_millis(1600));
        let voltou = unsafe { IsWindowVisible(barra).as_bool() };
        super::soltar_tudo();
        assert!(voltou, "o dono caiu, a barra volta sozinha");
    }

    /// A faixa da barra do Windows continua reservada com ela presa? `VITRINE_BARRA_DE_VERDADE=1`, `-- --ignored faixa_reservada --nocapture`.
    #[test]
    #[ignore]
    fn faixa_reservada() {
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let (barra, tela) = super::barras().into_iter().find(|(h, _)| unsafe {
            let mut c = [0u16; 32];
            let n = GetClassNameW(*h, &mut c) as usize;
            String::from_utf16_lossy(&c[..n]) == "Shell_TrayWnd"
        }).expect("barra principal");
        let area = || unsafe {
            let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(tela, &mut i);
            (i.rcMonitor, i.rcWork)
        };
        let antes = area();
        super::manter(&[tela]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let presa = area();
        let visivel = unsafe { IsWindowVisible(barra).as_bool() };
        super::soltar_tudo();
        eprintln!("antes {:?}\npresa {:?} visivel={visivel}", antes, presa);
    }

    #[test]
    fn so_as_copias_velhas_da_guarda_saem() {
        let dir = std::env::temp_dir().join(format!("tungsten-barra-teste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["tungsten_barra-aa.dll", "tungsten_barra-bb.dll", "tungsten_barra-cc.parcial", "outra.dll"] { std::fs::write(dir.join(n), b"x").unwrap(); }
        super::limpar(&dir, &dir.join("tungsten_barra-bb.dll"));
        let mut ficam: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|a| a.file_name().into_string().unwrap()).collect();
        ficam.sort();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ficam, ["outra.dll", "tungsten_barra-bb.dll"]);
    }

    #[test]
    fn a_tela_de_cada_barra() {
        use super::tela_da_barra;
        use windows::Win32::Foundation::RECT;
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        // A TV 4K à esquerda e um monitor 1440p à direita.
        let telas = [r(0, 0, 3840, 2160), r(3840, 0, 6400, 1440)];
        // Barra normal, embaixo de cada tela.
        assert_eq!(tela_da_barra(r(0, 2112, 3840, 2160), &telas), Some(0));
        assert_eq!(tela_da_barra(r(3840, 1392, 6400, 1440), &telas), Some(1));
        // Ocultando-se sozinha: quase toda abaixo da tela, ainda na borda e do comprimento dela.
        assert_eq!(tela_da_barra(r(3840, 1438, 6400, 1486), &telas), Some(1));
        // Na vertical, à esquerda da TV, oculta.
        assert_eq!(tela_da_barra(r(-62, 0, 2, 2160), &telas), Some(0));
        // A de um monitor que saiu: desmontada, onde ele ficava, fora de toda tela. Pela tela
        // "mais próxima" ela contava como a do monitor ao lado.
        assert_eq!(tela_da_barra(r(6400, 1392, 8960, 1440), &telas), None);
        assert_eq!(tela_da_barra(r(-2560, 0, 0, 48), &telas), None);
        // Sem tamanho.
        assert_eq!(tela_da_barra(r(0, 2160, 3840, 2160), &telas), None);
        // Fora da tela mas não do comprimento dela: não é a barra que se oculta.
        assert_eq!(tela_da_barra(r(100, 2161, 2000, 2200), &telas), None);
    }
}
