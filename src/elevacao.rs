//! A Vitrine sempre como administrador, sem aviso do Windows.
//!
//! POR QUE: desempacotar repacks (os descompactadores da FitGirl e da DODI
//! criam memória compartilhada em `Global\`), o EasyFPS e o que mais exige
//! administrador não podem parar num aviso a cada vez — num console, ninguém
//! está de mouse na mão para clicar "Sim".
//!
//! COMO, SEM ATALHO NO SISTEMA: o instalador da Vitrine (que já roda como
//! administrador, como qualquer instalador em Program Files) registra UMA tarefa
//! agendada, "Vitrine\Abrir", com privilégios mais altos, para a conta de quem
//! instalou. Aberta sem elevação (atalho, modo console no login), a Vitrine pede
//! ao Agendador para rodar essa tarefa e sai; a cópia elevada assume. Nenhum
//! aviso depois da instalação.
//!
//! O PREÇO, ESCOLHIDO PELO DONO: qualquer programa rodando na conta dele também
//! consegue abrir a Vitrine elevada sem aviso. Por isso a tarefa só aponta para
//! o `vitrine_shell.exe` em Program Files (só o administrador altera), e os slots
//! de atualização, quando elevados, moram lá também (ver `update_store`).

use std::path::{Path, PathBuf};

/// A tarefa que abre a Vitrine elevada.
pub const TAREFA_PASTA: &str = "\\Vitrine";
pub const TAREFA_NOME: &str = "Abrir";
/// A tarefa do "Iniciar com o Windows": dispara no login, já elevada, sem a fila
/// do Run (que só chama os programas uns 40 s depois da área de trabalho).
pub const TAREFA_LOGIN: &str = "Login";
/// A tarefa do serviço do celular: no login e SEM administrador (ver `celular_servico`).
pub const TAREFA_CELULAR: &str = "Celular";
/// Argumento que a tarefa passa: a cópia aberta por ela não tenta de novo.
pub const ARG_ELEVADO: &str = "--elevado";

/// Este processo está elevado.
pub fn elevado() -> bool {
    use windows::Win32::{Foundation::*, Security::*, System::Threading::*};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut bytes = 0;
        let ok = GetTokenInformation(token, TokenElevation, Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut bytes).is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// O SID da conta dona deste processo (S-1-5-21-...).
fn sid_atual() -> Option<String> {
    use windows::Win32::{Foundation::*, Security::Authorization::ConvertSidToStringSidW, Security::*, System::Threading::*};
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut size = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
        let mut buffer = vec![0u8; size as usize];
        let ok = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), size, &mut size).is_ok();
        let _ = CloseHandle(token);
        if !ok { return None; }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut texto = windows::core::PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut texto).ok()?;
        let sid = texto.to_string().ok();
        let _ = LocalFree(HLOCAL(texto.0.cast()));
        sid
    }
}

/// A pasta de programas do Windows (a de 64 bits).
pub fn program_files() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).unwrap_or_else(|| "C:\\Program Files".into()))
}

/// `caminho` mora dentro de Program Files (só o administrador altera).
pub fn em_program_files(caminho: &Path) -> bool {
    let base = program_files().to_string_lossy().to_lowercase();
    let alvo = caminho.to_string_lossy().to_lowercase();
    let base = base.trim_end_matches('\\');
    alvo.len() > base.len() && alvo.starts_with(base) && alvo.as_bytes()[base.len()] == b'\\'
}

/// Um dado simples de um token (elevação, sessão).
unsafe fn do_token<T: Default>(token: windows::Win32::Foundation::HANDLE, classe: windows::Win32::Security::TOKEN_INFORMATION_CLASS) -> Option<T> {
    let (mut v, mut n) = (T::default(), 0);
    windows::Win32::Security::GetTokenInformation(token, classe, Some((&mut v as *mut T).cast()), std::mem::size_of::<T>() as u32, &mut n).ok()?;
    Some(v)
}

/// A mesma pessoa é dona dos dois tokens?
unsafe fn mesma_pessoa(a: windows::Win32::Foundation::HANDLE, b: windows::Win32::Foundation::HANDLE) -> bool {
    use windows::Win32::Security::*;
    // `TOKEN_USER` seguido do SID para o qual ele aponta: os buffers vivem até a comparação.
    let (mut ba, mut bb, mut n) = ([0u64; 32], [0u64; 32], 0);
    GetTokenInformation(a, TokenUser, Some(ba.as_mut_ptr().cast()), 256, &mut n).is_ok()
        && GetTokenInformation(b, TokenUser, Some(bb.as_mut_ptr().cast()), 256, &mut n).is_ok()
        && EqualSid((*ba.as_ptr().cast::<TOKEN_USER>()).User.Sid, (*bb.as_ptr().cast::<TOKEN_USER>()).User.Sid).is_ok()
}

/// Uma linha de comando que o programa lê de volta como estes argumentos.
fn linha_de_comando(exe: &Path, args: &[std::ffi::OsString]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let (aspa, barra) = (b'"' as u16, b'\\' as u16);
    let mut out = Vec::new();
    for (n, arg) in std::iter::once(exe.as_os_str()).chain(args.iter().map(|a| a.as_os_str())).enumerate() {
        if n > 0 {
            out.push(b' ' as u16);
        }
        // Aspas só onde precisa: há programas que não reconhecem uma opção entre aspas.
        let cercar = n == 0 || arg.is_empty() || arg.encode_wide().any(|c| c == b' ' as u16 || c == b'\t' as u16);
        if cercar {
            out.push(aspa);
        }
        let mut barras = 0;
        for c in arg.encode_wide() {
            if c == aspa {
                // As barras antes de uma aspa contam em dobro, e a aspa pede a dela.
                out.extend(std::iter::repeat(barra).take(barras + 1));
            }
            barras = if c == barra { barras + 1 } else { 0 };
            out.push(c);
        }
        if cercar {
            out.extend(std::iter::repeat(barra).take(barras));
            out.push(aspa);
        }
    }
    out.push(0);
    out
}

/// Abre um programa com os direitos comuns da pessoa, e não os de administrador daqui: o
/// Ryujinx se recusa a rodar elevado, e um emulador que lê arquivos baixados não precisa
/// disso. `None`: não houve como (sem a área de trabalho da pessoa, por exemplo).
pub fn abrir_comum(exe: &Path, args: &[std::ffi::OsString], pasta: &Path) -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::core::{w, HSTRING, PWSTR};
    use windows::Win32::{Foundation::*, Security::*, System::Diagnostics::ToolHelp::*, System::Threading::*};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, GetShellWindow, GetWindowThreadProcessId};
    struct Fecha(HANDLE);
    impl Drop for Fecha {
        fn drop(&mut self) {
            unsafe { let _ = CloseHandle(self.0); }
        }
    }
    unsafe {
        let mut eu = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut eu).ok()?;
        let eu = Fecha(eu);
        let sessao: u32 = do_token(eu.0, TokenSessionId)?;
        // O Explorer da pessoa; no modo console ele pode não estar aberto, e o `sihost` está.
        let mut pids = Vec::new();
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        pids.push(pid);
        if let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Fecha) {
            let mut p = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut mais = Process32FirstW(foto.0, &mut p).is_ok();
            while mais {
                let fim = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
                let nome = String::from_utf16_lossy(&p.szExeFile[..fim]).to_lowercase();
                if matches!(nome.as_str(), "explorer.exe" | "sihost.exe") {
                    pids.push(p.th32ProcessID);
                }
                mais = Process32NextW(foto.0, &mut p).is_ok();
            }
        }
        let token = pids.into_iter().filter(|p| *p != 0).find_map(|pid| {
            let processo = Fecha(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
            let mut t = HANDLE::default();
            OpenProcessToken(processo.0, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY, &mut t).ok()?;
            let t = Fecha(t);
            let serve = do_token::<u32>(t.0, TokenSessionId)? == sessao
                && do_token::<TOKEN_ELEVATION>(t.0, TokenElevation)?.TokenIsElevated == 0
                && mesma_pessoa(t.0, eu.0);
            if !serve {
                return None;
            }
            let mut copia = HANDLE::default();
            DuplicateTokenEx(t.0, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenPrimary, &mut copia).ok()?;
            Some(Fecha(copia))
        })?;
        let mut linha = linha_de_comando(exe, args);
        let mut area: Vec<u16> = w!("winsta0\\default").as_wide().iter().copied().chain([0]).collect();
        let inicio = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(area.as_mut_ptr()), ..Default::default() };
        let mut feito = PROCESS_INFORMATION::default();
        CreateProcessWithTokenW(token.0, CREATE_PROCESS_LOGON_FLAGS(0), &HSTRING::from(exe), PWSTR(linha.as_mut_ptr()),
            CREATE_NO_WINDOW, None, &HSTRING::from(pasta), &inicio, &mut feito).ok()?;
        let _ = CloseHandle(feito.hThread);
        // Ele nasceu pelo serviço do Windows, e não daqui: sem isto a janela abriria atrás.
        let _ = AllowSetForegroundWindow(feito.dwProcessId);
        Some(feito.hProcess)
    }
}

fn escapar_xml(texto: &str) -> String {
    texto.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// O XML da tarefa: a conta de quem instalou, só com ela logada, privilégio mais
/// alto, sem limite de tempo, várias instâncias (o supervisor resolve a duplicata).
pub fn xml_da_tarefa(sid: &str, shell: &Path) -> String {
    xml(sid, shell, ARG_ELEVADO, "Abre a Vitrine como administrador, sem aviso. Registrada pelo instalador da Vitrine; nunca roda sozinha.", "")
}

/// A tarefa do login: a mesma conta e o mesmo supervisor, com `--login` e um
/// gatilho de logon só desta conta, sem atraso.
pub fn xml_do_login(sid: &str, shell: &Path) -> String {
    xml(sid, shell, &format!("{ARG_ELEVADO} --login"), "Abre o Matrix escondido no login (Iniciar com o Windows).",
        &format!("<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>"))
}

/// A tarefa do serviço do celular: a mesma conta, no logon dela, com os direitos comuns, um só
/// por vez, e de volta sozinho se cair.
pub fn xml_do_celular(sid: &str, exe: &Path, shell: &Path) -> String {
    let argumentos = escapar_xml(&format!("--shell \"{}\"", shell.display()));
    xml(sid, exe, &argumentos, "Deixa a página do Matrix no celular no ar, mesmo com ele fechado (Configurações > Celular).",
        &format!("<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>"))
        .replace("<RunLevel>HighestAvailable</RunLevel>", "<RunLevel>LeastPrivilege</RunLevel>")
        .replace("<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>", "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n    <RestartOnFailure><Interval>PT1M</Interval><Count>10</Count></RestartOnFailure>")
        .replace("<Priority>4</Priority>", "<Priority>6</Priority>")
}

fn xml(sid: &str, shell: &Path, argumentos: &str, descricao: &str, gatilhos: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>{descricao}</Description></RegistrationInfo>
  {gatilhos}
  <Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{}"</Command><Arguments>{argumentos}</Arguments><WorkingDirectory>{}</WorkingDirectory></Exec></Actions>
</Task>
"#, escapar_xml(&shell.display().to_string()), escapar_xml(&shell.parent().unwrap_or(Path::new(".")).display().to_string()))
}

fn system32(nome: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(nome)
}

fn schtasks(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let saida = std::process::Command::new(system32("schtasks.exe")).args(args).creation_flags(0x0800_0000)
        .output().map_err(|e| format!("schtasks: {e}"))?;
    if saida.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&saida.stderr).trim().to_string()) }
}

/// Registra a tarefa (pelo instalador, que já está elevado). Só para um
/// `vitrine_shell.exe` dentro de Program Files.
pub fn registrar(shell: &Path) -> Result<(), String> {
    criar(shell, TAREFA_NOME, xml_da_tarefa)
}

/// Liga o "Iniciar com o Windows" (a Tungsten já roda elevada; senão, recusa).
pub fn registrar_login(shell: &Path) -> Result<(), String> {
    criar(shell, TAREFA_LOGIN, xml_do_login)
}

pub fn remover_login() -> Result<(), String> {
    let nome = format!("{}\\{}", TAREFA_PASTA.trim_start_matches('\\'), TAREFA_LOGIN);
    if !tem_login() { return Ok(()); }
    schtasks(&["/Delete".as_ref(), "/TN".as_ref(), nome.as_ref(), "/F".as_ref()])
}

/// A tarefa do login existe.
pub fn tem_login() -> bool {
    let nome = format!("{}\\{}", TAREFA_PASTA.trim_start_matches('\\'), TAREFA_LOGIN);
    schtasks(&["/Query".as_ref(), "/TN".as_ref(), nome.as_ref()]).is_ok()
}

/// Registra (ou refaz) a tarefa do serviço do celular.
pub fn registrar_celular(exe: &Path, shell: &Path) -> Result<(), String> {
    criar(exe, TAREFA_CELULAR, |sid, exe| xml_do_celular(sid, exe, shell))
}
fn nome_do_celular() -> String { format!("{}\\{}", TAREFA_PASTA.trim_start_matches('\\'), TAREFA_CELULAR) }
/// Abre o serviço agora, pela tarefa: nasce sem administrador, mesmo pedido daqui.
pub fn rodar_celular() -> Result<(), String> {
    schtasks(&["/Run".as_ref(), "/TN".as_ref(), nome_do_celular().as_ref()])
}
pub fn tem_celular() -> bool {
    schtasks(&["/Query".as_ref(), "/TN".as_ref(), nome_do_celular().as_ref()]).is_ok()
}
pub fn remover_celular() {
    let _ = schtasks(&["/Delete".as_ref(), "/TN".as_ref(), nome_do_celular().as_ref(), "/F".as_ref()]);
}

fn criar(shell: &Path, tarefa: &str, montar: impl Fn(&str, &Path) -> String) -> Result<(), String> {
    if !elevado() { return Err("precisa rodar como administrador".into()); }
    if !em_program_files(shell) { return Err(format!("{} não está em Program Files", shell.display())); }
    let sid = sid_atual().ok_or("sem a conta do Windows")?;
    let xml = montar(&sid, shell);
    let arquivo = std::env::temp_dir().join(format!("vitrine-tarefa-{}.xml", std::process::id()));
    let mut bytes = vec![0xff, 0xfe];
    for unidade in xml.encode_utf16() { bytes.extend(unidade.to_le_bytes()); }
    std::fs::write(&arquivo, bytes).map_err(|e| format!("gravar a tarefa: {e}"))?;
    let nome = format!("{}\\{}", TAREFA_PASTA.trim_start_matches('\\'), tarefa);
    let resultado = schtasks(&["/Create".as_ref(), "/TN".as_ref(), nome.as_ref(), "/XML".as_ref(), arquivo.as_os_str(), "/F".as_ref()]);
    let _ = std::fs::remove_file(&arquivo);
    resultado
}

/// Remove a tarefa (pelo desinstalador).
pub fn remover() {
    for tarefa in [TAREFA_NOME, TAREFA_LOGIN, TAREFA_CELULAR] {
        let nome = format!("{}\\{}", TAREFA_PASTA.trim_start_matches('\\'), tarefa);
        let _ = schtasks(&["/Delete".as_ref(), "/TN".as_ref(), nome.as_ref(), "/F".as_ref()]);
    }
    fechar_celular();
}

/// O serviço do celular aberto prende o próprio arquivo, e a pasta sobraria na desinstalação.
/// A janela dele é a `celular_base::CLASSE_DO_SERVICO`; espera até 5 s ela sumir.
fn fechar_celular() {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
    let janela = || unsafe { FindWindowW(w!("Matrix.Celular"), PCWSTR::null()).ok().filter(|h| !h.0.is_null()) };
    let Some(h) = janela() else { return };
    unsafe { let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0)); }
    for _ in 0..50 { if janela().is_none() { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
}

/// Pede ao Agendador para abrir a Vitrine elevada. `true`: a cópia elevada está
/// a caminho e esta pode sair. Pelo COM do Agendador, não pelo `schtasks.exe`:
/// é a abertura da Vitrine, e um processo a mais custaria tempo.
pub fn abrir_elevado() -> bool {
    use windows::core::{Interface, BSTR, VARIANT};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    unsafe {
        // A cópia elevada nasce pelo Agendador, sem direito de vir para a frente;
        // este processo (aberto pela pessoa) tem esse direito e o passa adiante.
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
        // A frente pode estar trancada pela dashboard (`foco_trava`).
        let _ = windows::Win32::UI::WindowsAndMessaging::LockSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::LSFW_UNLOCK);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let resultado = (|| -> windows::core::Result<()> {
            let servico: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            servico.Connect(&VARIANT::default(), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())?;
            let pasta = servico.GetFolder(&BSTR::from(TAREFA_PASTA))?;
            let tarefa = pasta.GetTask(&BSTR::from(TAREFA_NOME))?;
            // A tarefa precisa apontar para este mesmo shell: uma tarefa velha de
            // outra instalação não pode abrir outra coisa.
            let definicao = tarefa.Definition()?;
            let acoes = definicao.Actions()?;
            let acao: IExecAction = acoes.get_Item(1)?.cast()?;
            let mut alvo = BSTR::new();
            acao.Path(&mut alvo)?;
            let alvo = PathBuf::from(alvo.to_string().trim_matches('"'));
            let eu = std::env::current_exe().map_err(|_| windows::core::Error::from_win32())?;
            if !mesmo_arquivo(&alvo, &eu) { return Err(windows::core::Error::from_win32()); }
            tarefa.Run(&VARIANT::default())?;
            Ok(())
        })();
        resultado.is_ok()
    }
}

fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    let normal = |p: &Path| std::fs::canonicalize(p).map(|c| c.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (a, b) = (normal(a), normal(b));
    !a.is_empty() && a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_dentro_de_program_files() {
        let pf = program_files();
        assert!(em_program_files(&pf.join("Vitrine").join("vitrine_shell.exe")));
        assert!(!em_program_files(&pf));
        assert!(!em_program_files(Path::new(r"C:\Users\x\AppData\Local\Vitrine\vitrine_shell.exe")));
        // "Program Files Evil" não é Program Files.
        assert!(!em_program_files(&PathBuf::from(format!("{} Evil\\x.exe", pf.display()))));
    }

    #[test]
    fn a_linha_de_comando_volta_igual() {
        let args: Vec<std::ffi::OsString> = ["-batch", "", r"D:\Jogos do João\", r#"a "b\" c"#, r"\\servidor\x y", r"C:\sem\espaco\", r#"as"pa"#].map(Into::into).to_vec();
        let mut linha = linha_de_comando(Path::new(r"C:\Emu lador\e.exe"), &args);
        assert_eq!(linha.pop(), Some(0));
        linha.push(0);
        let lidos = unsafe {
            let mut n = 0;
            let p = windows::Win32::UI::Shell::CommandLineToArgvW(windows::core::PCWSTR(linha.as_ptr()), &mut n);
            std::slice::from_raw_parts(p, n as usize).iter().map(|s| s.to_string().unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(lidos[0], r"C:\Emu lador\e.exe");
        assert_eq!(lidos[1..].iter().map(|s| s.as_str()).collect::<Vec<_>>(), args.iter().map(|a| a.to_str().unwrap()).collect::<Vec<_>>());
    }

    /// De um terminal elevado: o filho nasce sem os direitos de administrador.
    #[test]
    #[ignore = "precisa de administrador e da área de trabalho"]
    fn o_filho_nasce_comum() {
        use windows::Win32::{Foundation::*, Security::*, System::Threading::*};
        assert!(elevado(), "rode elevado");
        let cmd = system32("cmd.exe");
        let saida = std::env::temp_dir().join(format!("vitrine comum {}.txt", std::process::id()));
        let args = ["/d".into(), "/c".into(), format!("ping -n 3 127.0.0.1 >{}", saida.file_name().unwrap().to_str().unwrap().replace(' ', "_")).into()];
        let h = abrir_comum(&cmd, &args, &std::env::temp_dir()).expect("abrir");
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(h, TOKEN_QUERY, &mut t).unwrap();
            assert_eq!(do_token::<TOKEN_ELEVATION>(t, TokenElevation).unwrap().TokenIsElevated, 0);
            assert_eq!(WaitForSingleObject(h, 15_000), WAIT_OBJECT_0);
            let _ = CloseHandle(t);
            let _ = CloseHandle(h);
        }
        std::fs::remove_file(saida.with_file_name(saida.file_name().unwrap().to_str().unwrap().replace(' ', "_"))).expect("rodou na pasta pedida");
    }

    #[test]
    fn a_tarefa_e_da_conta_e_elevada() {
        let xml = xml_da_tarefa("S-1-5-21-1-2-3-1001", Path::new(r"C:\Program Files\Vitrine\vitrine_shell.exe"));
        assert!(xml.contains("<UserId>S-1-5-21-1-2-3-1001</UserId>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains(r#"<Command>"C:\Program Files\Vitrine\vitrine_shell.exe"</Command>"#));
        assert!(xml.contains("<Arguments>--elevado</Arguments>"));
        assert!(!xml.contains("LogonTrigger"), "a de abrir nunca roda sozinha");
    }

    #[test]
    fn a_do_celular_nao_e_administradora() {
        let xml = xml_do_celular("S-1-5-21-1-2-3-1001", Path::new(r"C:\Program Files\Vitrine\media\celular\matrix_celular.exe"), Path::new(r"C:\Program Files\Vitrine\vitrine_shell.exe"));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>") && !xml.contains("HighestAvailable"));
        assert!(xml.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>") && xml.contains("<RestartOnFailure>"));
        assert!(xml.contains(r"<Arguments>--shell &quot;C:\Program Files\Vitrine\vitrine_shell.exe&quot;</Arguments>"));
        assert!(xml.contains("<LogonTrigger><Enabled>true</Enabled><UserId>S-1-5-21-1-2-3-1001</UserId></LogonTrigger>"));
        assert!(xml.contains("<Priority>6</Priority>"));
    }

    #[test]
    fn a_do_login_dispara_no_logon_desta_conta() {
        let xml = xml_do_login("S-1-5-21-1-2-3-1001", Path::new(r"C:\Program Files\Vitrine\vitrine_shell.exe"));
        assert!(xml.contains("<LogonTrigger><Enabled>true</Enabled><UserId>S-1-5-21-1-2-3-1001</UserId></LogonTrigger>"));
        assert!(xml.contains("<Arguments>--elevado --login</Arguments>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(!xml.contains("<Delay>"));
    }
}
