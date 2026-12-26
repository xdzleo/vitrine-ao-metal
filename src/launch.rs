//! Abrir um jogo, e saber a hora em que ele fechou.
//!
//! O PROBLEMA: quem abre um programa pelo caminho comum do Windows não recebe
//! nada de volta. `ShellExecuteW` devolve um número que diz "deu certo" e nada
//! mais — nem processo, nem identificador, nada com que perguntar depois se
//! ainda está rodando. Sem isso, a única forma de a interface voltar é a pessoa
//! voltar sozinha, e o menu fica lá atrás sem saber que o jogo acabou.
//!
//! Um console não faz isso. No console o jogo fecha e o menu está lá.
//!
//! COMO SE RESOLVE, e são dois caminhos porque são dois tipos de jogo:
//!
//! 1. **Aplicativo de pacote** (é o que todo jogo do Xbox é no PC). O caminho
//!    documentado é o `IApplicationActivationManager`, que existe exatamente
//!    para isto: ativa pelo identificador do modelo de aplicativo e **devolve o
//!    identificador do processo**. É a razão de ele existir em vez de ser mais
//!    um jeito de chamar `ShellExecute`.
//!
//! 2. **Qualquer outra coisa** — um executável, um atalho. `ShellExecuteExW`
//!    com `SEE_MASK_NOCLOSEPROCESS` devolve o processo, o que o `ShellExecuteW`
//!    simples não faz.
//!
//! ONDE ISTO NÃO ALCANÇA, dito antes que alguém descubra sozinho: quando o que
//! abre é um lançador que sai logo em seguida — a Steam abrindo o jogo e
//! encerrando o processo intermediário é o caso clássico — o processo que
//! observamos morre em segundos e o jogo continua. Aí a interface volta cedo
//! demais. Não há como cobrir isso pelo lado de fora sem varrer a árvore de
//! processos, e varrer processo dos outros é caro e frágil. O caso do Xbox, que
//! é o que este programa integra de verdade, não tem esse problema: o
//! ativador devolve o processo do jogo em si.
//!
//! POR QUE UMA THREAD E NÃO UMA CONSULTA POR QUADRO: perguntar "já fechou?" em
//! todo quadro seria trabalho em repouso, que é justamente o que este programa
//! não faz. Uma thread parada em `WaitForSingleObject` custa zero — ela não é
//! agendada até o processo morrer — e o aviso chega como mensagem de janela,
//! que é o que o laço já espera.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{
    GetProcessId, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE, ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOCLOSEPROCESS};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP};

/// A mensagem que a thread de vigia manda quando o jogo termina.
///
/// `WM_APP` é a faixa que o Windows reserva para o programa usar como quiser, e
/// mandar mensagem é o único jeito de acordar o laço de fora dele sem inventar
/// um segundo mecanismo de espera.
pub const WM_GAME_ENDED: u32 = WM_APP + 1;

/// O prefixo que o menu Iniciar usa para abrir aplicativo de pacote.
const PACKAGE_PREFIX: &str = "shell:appsFolder\\";

/// O que aconteceu ao tentar abrir.
pub enum Started {
    /// Abriu e dá para saber quando fechar.
    Watched,
    /// Abriu, mas não há processo para observar — a volta depende da pessoa.
    Blind,
    /// Não abriu.
    Failed,
}

/// Abre um alvo e, quando dá, deixa uma vigia esperando ele fechar.
///
/// `hwnd` recebe `WM_GAME_ENDED` quando o processo termina.
pub fn play(uri: &str, hwnd: HWND) -> Started {
    let pid = start_process(uri);

    match pid {
        Some(pid) if pid != 0 => {
            watch(pid, hwnd);
            Started::Watched
        }
        Some(_) => Started::Blind,
        None => Started::Failed,
    }
}

pub(crate) fn start_process(uri: &str) -> Option<u32> {
    crate::foco_trava::liberar();
    if let Some(aumid) = uri.strip_prefix(PACKAGE_PREFIX) { activate_package(aumid) }
    else { run_and_get_process(uri) }
}

/// Preserve the actual launch handle so termination cannot target a reused PID.
pub(crate) fn start_tracked(uri: &str) -> Option<HANDLE> {
    crate::foco_trava::liberar();
    if crate::recomp::e_ocarina(uri) { return crate::recomp::abrir_ocarina(uri).map_err(|e| eprintln!("ocarina: {e}")).ok(); }
    if let Some(aberto) = crate::recomp::abrir_port(uri) { return aberto.map_err(|e| eprintln!("recomp: {e}")).ok(); }
    if uri.starts_with(crate::emulators::PREFIX){return crate::emulators::start(uri).map_err(|e|eprintln!("emulador: {e}")).ok();}
    if let Some(exe) = uri.strip_prefix(crate::xbox_loja::JOGAR) { return crate::xbox_loja::abrir(exe); }
    // O cliente de uma loja, com o pedido de abrir este jogo. Um alvo desses sem o cliente não abre.
    if let Some((exe, parametros)) = crate::lojas_pc::comando(uri) { return abrir_programa(&exe, &parametros); }
    // O jogo da Steam que sabe pular o launcher dele.
    if let Some(parametros) = crate::sem_launcher::pela_steam(uri) {
        if let Some(steam) = crate::installed::steam_root().map(|r| r.join("steam.exe")).filter(|p| p.is_file()) { return abrir_programa(&steam, &parametros); }
    }
    if let Some(aumid) = uri.strip_prefix(PACKAGE_PREFIX) {
        let pid = activate_package(aumid)?;
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE | windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok() }
    } else { run_and_get_handle(uri) }
}

/// Entrega um endereço a quem o sistema tiver registrado para ele.
///
/// POR QUE NÃO BAIXAR AQUI DENTRO: um endereço magnético precisa de um cliente
/// de torrent, que é um programa inteiro — rastreadores, tabela distribuída,
/// escolha de pedaço, verificação de hash. Escrever um pior que os que já
/// existem, e obrigar a pessoa a usá-lo, seria trocar uma coisa que funciona
/// por uma que eu controlo.
///
/// Entregar ao sistema respeita a escolha que a pessoa já fez. Um baixador
/// próprio entra quando houver motivo, e o motivo seria integração de progresso
/// na tela, não capacidade.
pub fn hand_to_system(uri: &str) {
    crate::foco_trava::liberar();
    use windows::Win32::UI::Shell::ShellExecuteW;
    if e_endereco(uri) && crate::update_store::elevated() && abrir_pela_area_de_trabalho(uri, "") {
        return;
    }

    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(uri),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// Abre um arquivo ou atalho como a pessoa abriria pela área de trabalho: sem herdar o
/// administrador da Vitrine (ver `abrir_pela_area_de_trabalho`). Os fixados da barra do console.
pub fn abrir_sem_admin(caminho: &str) {
    crate::foco_trava::liberar();
    if crate::update_store::elevated() && abrir_pela_area_de_trabalho(caminho, "") {
        return;
    }
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(caminho), None, None, SW_SHOWNORMAL);
    }
}

/// `steam://`, `https://`, `magnet:`... e não um caminho (`C:\\jogo.exe`).
pub fn e_endereco(uri: &str) -> bool {
    match uri.split_once(':') {
        Some((esquema, _)) => esquema.len() > 1
            && esquema.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && esquema.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')),
        None => false,
    }
}

/* SEM HERDAR O ADMINISTRADOR. A Vitrine abre sempre elevada (ver `elevacao.rs`),
 * e tudo o que ela abre herda isso — inclusive a Steam, se estiver fechada, que
 * reclama e se comporta mal elevada; o navegador e o cliente de torrent também
 * não têm por que ser administradores. O caminho documentado é pedir ao Explorer
 * da área de trabalho (que não é elevado) que abra o endereço: a janela da área
 * de trabalho → o navegador de topo → a vista → o `IShellDispatch2` dela. É a
 * técnica que a própria Microsoft descreve (Raymond Chen, "How can I launch an
 * unelevated process from my elevated process"). */
fn abrir_pela_area_de_trabalho(uri: &str, parametros: &str) -> bool {
    use windows::core::{Interface, BSTR, VARIANT};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let feito = (|| -> windows::core::Result<()> {
            let janelas: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            let area = VARIANT::from(0i32); // CSIDL_DESKTOP
            let vazio = VARIANT::default();
            let mut janela = 0i32;
            let despacho = janelas.FindWindowSW(&area, &vazio, SWC_DESKTOP, &mut janela, SWFO_NEEDDISPATCH)?;
            let provedor: IServiceProvider = despacho.cast()?;
            let navegador: IShellBrowser = provedor.QueryService(&SID_STopLevelBrowser)?;
            let vista = navegador.QueryActiveShellView()?;
            let fundo: IDispatch = vista.GetItemObject(SVGIO_BACKGROUND)?;
            let pasta: IShellFolderViewDual = fundo.cast()?;
            let shell: IShellDispatch2 = pasta.Application()?.cast()?;
            shell.ShellExecute(&BSTR::from(uri), &VARIANT::from(BSTR::from(parametros)), &vazio, &VARIANT::from(BSTR::from("open")), &VARIANT::from(1i32))?;
            Ok(())
        })();
        if let Err(e) = &feito { eprintln!("abrir sem elevação falhou ({e}); abrindo direto"); }
        feito.is_ok()
    }
}

/// Ativa um aplicativo de pacote e devolve o processo dele.
///
/// O identificador do modelo é o que vem depois de `shell:appsFolder\`, que é
/// exatamente o formato `{nomeDoPacote}!{aplicativo}` que o ativador espera —
/// o prefixo existe só para o Explorer.
fn activate_package(aumid: &str) -> Option<u32> {
    unsafe {
        /* O ativador é COM de servidor local, e COM precisa estar iniciado
         * nesta thread. Na prática ele JÁ ESTÁ: a thread principal entra em
         * modelo livre lá no início, por causa do decodificador de imagem, e
         * esta chamada devolve um aviso de "modelo diferente" sem mudar nada.
         *
         * Fica mesmo assim, e não é superstição: o dia em que alguém chamar
         * isto de uma thread que não passou por lá, a diferença entre funcionar
         * e falhar é esta linha. Ativação fora do processo funciona dos dois
         * modelos, então não há o que escolher errado aqui. */
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).ok()?;

        let wide = HSTRING::from(aumid);
        let empty = HSTRING::new();
        match manager.ActivateApplication(
            PCWSTR(wide.as_ptr()),
            PCWSTR(empty.as_ptr()),
            AO_NONE,
        ) {
            Ok(pid) => Some(pid),
            Err(error) => {
                eprintln!("abrir: o ativador de pacote recusou com {error}");
                None
            }
        }
    }
}

/// Abre qualquer outra coisa, pedindo o processo de volta.
fn run_and_get_process(uri: &str) -> Option<u32> {
    let handle = run_and_get_handle(uri)?;
    unsafe { let pid = if handle.is_invalid() { 0 } else { GetProcessId(handle) }; let _ = CloseHandle(handle); Some(pid) }
}
fn run_and_get_handle(uri: &str) -> Option<HANDLE> {
    executar(uri, crate::sem_launcher::parametros(uri).unwrap_or_default())
}
/// O jogo da Steam pelo endereço dela, sem ninguém para acompanhar: a sessão o acha pela pasta.
pub(crate) fn pelo_endereco(uri: &str) {
    if let Some(h) = run_and_get_handle(uri).filter(|h| !h.is_invalid()) { unsafe { let _ = CloseHandle(h); } }
}
/// A Steam em segundo plano, sem a janela dela.
pub(crate) fn abrir_steam(raiz: &std::path::Path) {
    if let Some(h) = abrir_programa(&raiz.join("steam.exe"), "-silent").filter(|h| !h.is_invalid()) { unsafe { let _ = CloseHandle(h); } }
}
/// O cliente de uma loja: sem herdar o administrador, como quando a pessoa o abre.
fn abrir_programa(exe: &std::path::Path, parametros: &str) -> Option<HANDLE> {
    let exe = exe.to_string_lossy();
    if crate::update_store::elevated() && abrir_pela_area_de_trabalho(&exe, parametros) { return Some(HANDLE::default()); }
    executar(&exe, parametros)
}
fn executar(uri: &str, parametros: &str) -> Option<HANDLE> {
    // A Vitrine elevada não passa o administrador à Steam, ao navegador ou ao
    // cliente de torrent: endereço vai pelo Explorer da área de trabalho.
    if e_endereco(uri) && crate::update_store::elevated() && abrir_pela_area_de_trabalho(uri, "") {
        return Some(HANDLE::default());
    }
    unsafe {
        let verb = HSTRING::from("open");
        let file = HSTRING::from(uri);
        /* O JOGO COMEÇA NA PASTA DELE. Sem isto ele herdava a pasta da Vitrine, e jogo
         * que lê os próprios arquivos por caminho relativo não achava nada e fechava. */
        let pasta = std::path::Path::new(uri)
            .parent()
            .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
            .map(|p| HSTRING::from(p.as_os_str()));
        let parametros = HSTRING::from(parametros);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            // Sem esta bandeira o campo do processo volta vazio, e é a única
            // diferença que importa entre isto e o `ShellExecuteW` simples.
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: if parametros.is_empty() { PCWSTR::null() } else { PCWSTR(parametros.as_ptr()) },
            lpDirectory: pasta.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };

        if ShellExecuteExW(&mut info).is_err() {
            return None;
        }
        if info.hProcess.is_invalid() {
            // Abriu, mas quem atendeu já estava rodando — um navegador aberto,
            // por exemplo. Não há processo novo para observar.
            return Some(HANDLE::default());
        }

        Some(info.hProcess)
    }
}

/// Deixa uma thread parada até o processo morrer, e avisa a janela.
fn watch(pid: u32, hwnd: HWND) {
    // `HWND` não atravessa thread por si; o número dentro dele atravessa, e é
    // só isso que o `PostMessageW` precisa.
    let target = hwnd.0 as isize;

    std::thread::spawn(move || unsafe {
        /* SÓ O DIREITO DE ESPERAR. Pedir mais acesso do que isso faria a
         * abertura falhar em processo de integridade mais alta, e esperar é
         * tudo o que queremos fazer com ele. */
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            return;
        };
        if handle.is_invalid() {
            return;
        }

        WaitForSingleObject(handle, INFINITE);
        let _ = CloseHandle(HANDLE(handle.0));

        let _ = PostMessageW(
            HWND(target as *mut std::ffi::c_void),
            WM_GAME_ENDED,
            WPARAM(0),
            LPARAM(0),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
        RegisterClassW, HWND_MESSAGE, MSG, PM_REMOVE, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
    };

    /// Guarda se a mensagem chegou. O teste roda numa thread só, então basta.
    static ARRIVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        if msg == WM_GAME_ENDED {
            ARRIVED.store(true, std::sync::atomic::Ordering::Release);
            return windows::Win32::Foundation::LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, w, l)
    }

    /// O CAMINHO INTEIRO, e não as partes: abre um processo de verdade, espera
    /// ele morrer sozinho, e confere que a mensagem chegou na janela.
    ///
    /// POR QUE ISTO PRECISA DE TESTE: a vigia é uma thread que fala com a
    /// janela por mensagem. Se o identificador atravessasse errado, se a
    /// abertura não devolvesse processo, ou se a espera saísse cedo, nada disso
    /// daria erro — daria uma interface que não volta, e ninguém liga defeito de
    /// interface a uma thread que ninguém vê.
    ///
    /// O PROCESSO É UM ARQUIVO DE LOTE QUE SÓ SAI. Não precisa de argumento —
    /// que é o que este caminho de abertura não sabe passar — e termina sozinho
    /// em milissegundos, sem deixar nada na tela de ninguém.
    #[test]
    fn a_vigia_avisa_quando_o_processo_termina() {
        unsafe {
            let class = windows::core::w!("vitrine-teste-vigia");
            let mut wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                lpszClassName: class,
                ..Default::default()
            };
            wc.hInstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
                .unwrap()
                .into();
            RegisterClassW(&wc);

            /* Janela só de mensagem: não aparece, não entra na barra de
             * tarefas, e existe unicamente para receber. É o que o Windows
             * oferece para exatamente este caso. */
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                windows::core::w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )
            .expect("janela de mensagem");

            let script = std::env::temp_dir().join("vitrine-vigia-teste.bat");
            std::fs::write(&script, "@exit\r\n").expect("escrever o lote");

            let started = play(&script.to_string_lossy(), hwnd);
            assert!(
                matches!(started, Started::Watched),
                "abrir tinha que devolver um processo para observar"
            );

            /* Bombeia mensagens até chegar ou até desistir. Dois segundos é
             * folga enorme para um processo que só sai; o limite existe para o
             * teste falhar em vez de travar se a vigia nunca avisar. */
            let limite = std::time::Instant::now() + std::time::Duration::from_secs(2);
            let mut msg = MSG::default();
            while !ARRIVED.load(std::sync::atomic::Ordering::Acquire)
                && std::time::Instant::now() < limite
            {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                std::thread::yield_now();
            }

            let chegou = ARRIVED.load(std::sync::atomic::Ordering::Acquire);
            let _ = DestroyWindow(hwnd);
            let _ = std::fs::remove_file(&script);

            assert!(chegou, "a vigia nao avisou que o processo tinha terminado");
        }
    }
}

#[cfg(test)]
mod endereco_tests {
    use super::e_endereco;

    #[test]
    fn endereco_vai_pela_area_de_trabalho_e_caminho_nao() {
        for uri in ["steam://rungameid/35140", "https://fitgirl-repacks.site", "magnet:?xt=urn:btih:B4AA", "com.epicgames.launcher://apps/x"] {
            assert!(e_endereco(uri), "{uri}");
        }
        for uri in [r"C:\Jogos\Batman\Binaries\BmLauncher.exe", r"D:\x.lnk", "jogo.exe", ""] {
            assert!(!e_endereco(uri), "{uri}");
        }
    }
}
