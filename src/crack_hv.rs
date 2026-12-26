//! Cracks de hypervisor (o carregador "Artifact" da InsaneRamZes e afins).
//!
//! O jogo vem com um `VBS.cmd` que prepara o Windows: desliga VBS, o hypervisor
//! do Windows, KVA Shadow e o que mais o hypervisor do crack precisa, e guarda o
//! que havia em `HKLM\SOFTWARE\ManageVBS`. O carregador recusa abrir o jogo
//! sem essa chave ("Run specifically the included VBS.cmd"), mesmo com as
//! proteções já desligadas por outro caminho.
//!
//! O Tungsten roda O PRÓPRIO SCRIPT DO JOGO, não uma imitação: uma cópia ao lado
//! dele (o script recusa rodar de pasta temporária) em que as perguntas do menu
//! já vêm respondidas — "Continue" para preparar, "Revert Changes" para desfazer,
//! "Restart Later" no fim (o Tungsten oferece o reinício). O resto é o script.
use std::path::{Path, PathBuf};

/// Começo da mensagem de "falta preparar": o laço principal a reconhece e leva
/// a pessoa a Configurações → Segurança.
pub const PREFIXO: &str = "Este jogo usa um crack de hypervisor";

/// A pasta do jogo tem o script e o carregador.
fn script_em(pasta: &Path) -> Option<PathBuf> {
    let script = pasta.join("VBS.cmd");
    script.is_file().then_some(script)
}

/// Sobe do executável até achar o `VBS.cmd` (o carregador fica uma ou duas
/// pastas abaixo dele, em `platform\steam`).
pub fn script_do_jogo(alvo: &Path) -> Option<PathBuf> {
    let mut dir = alvo.parent();
    for _ in 0..5 {
        let d = dir?;
        if let Some(s) = script_em(d) {
            // Só com o carregador por perto: um VBS.cmd solto não é motivo.
            let tem_carregador = walk_tem(d, "artifact.json", 3);
            return tem_carregador.then_some(s);
        }
        dir = d.parent();
    }
    None
}

fn walk_tem(dir: &Path, nome: &str, fundo: u32) -> bool {
    let Ok(entradas) = std::fs::read_dir(dir) else { return false };
    for e in entradas.flatten() {
        let p = e.path();
        if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(nome)) {
            return true;
        }
        if fundo > 0 && p.is_dir() && walk_tem(&p, nome, fundo - 1) {
            return true;
        }
    }
    false
}

fn guardado() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("crack-hv.txt")
}

/// O script do último jogo que pediu preparo, ou o primeiro achado nas pastas de jogos.
pub fn script_conhecido() -> Option<PathBuf> {
    if let Some(s) = std::fs::read_to_string(guardado()).ok().map(|t| PathBuf::from(t.trim())).filter(|p| p.is_file()) {
        return Some(s);
    }
    let mut raizes = crate::download::pastas_nos_discos();
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        raizes.push(PathBuf::from(l).join("Vitrine").join("Jogos"));
    }
    for raiz in raizes {
        let Ok(jogos) = std::fs::read_dir(&raiz) else { continue };
        for jogo in jogos.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let mut candidatos = vec![jogo.clone()];
            if let Ok(dentro) = std::fs::read_dir(&jogo) {
                candidatos.extend(dentro.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
            }
            for c in candidatos {
                if let Some(s) = script_em(&c).filter(|_| walk_tem(&c, "artifact.json", 3)) {
                    return Some(s);
                }
            }
        }
    }
    None
}

/// O nome do jogo do script (a pasta de cima, sem o `[id]` da Vitrine).
pub fn nome_do_jogo(script: &Path) -> String {
    let pasta = script.parent().and_then(Path::parent).and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    pasta.split(" [").next().unwrap_or(&pasta).trim().to_string()
}

/// O Windows já foi preparado pelo script (a chave dele existe com algum valor).
pub fn preparado() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::*;
    let mut chave = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\ManageVBS"), 0, KEY_READ, &mut chave).is_err() {
            return false;
        }
        let mut valores = 0u32;
        let r = RegQueryInfoKeyW(chave, windows::core::PWSTR::null(), None, None, None, None, None, Some(&mut valores), None, None, None, None);
        let _ = RegCloseKey(chave);
        r.is_ok() && valores > 0
    }
}

/// Ao abrir um jogo: com o crack e sem o preparo, a mensagem que vai para a tela
/// (e o script fica guardado para a linha de Segurança).
pub fn bloqueio(alvo: &str) -> Option<String> {
    let script = script_do_jogo(Path::new(alvo))?;
    if preparado() {
        return None;
    }
    let _ = std::fs::write(guardado(), script.to_string_lossy().as_bytes());
    Some(format!(
        "{PREFIXO}: o Windows precisa ser preparado antes. Em Configurações → Segurança, use \"Preparar para cracks de hypervisor\" e reinicie."
    ))
}

/// A cópia do script com as perguntas respondidas.
pub fn respondido(texto: &str, desfazer: bool) -> String {
    let mut saida = String::with_capacity(texto.len());
    for linha in texto.split_inclusive('\n') {
        let l = linha.trim_start();
        let resposta = if !l.to_ascii_lowercase().starts_with("choice ") {
            None
        } else if l.contains("[1] Continue [2] Exit [3] Revert Changes") {
            Some(if desfazer { 3 } else { 1 })
        } else if l.contains("[1] Continue [2] Exit:") {
            // A trava de VBS na placa-mãe: seguir é o que a pessoa pediu.
            Some(1)
        } else if l.contains("[1] Restart Now [2] Restart Later") {
            Some(2)
        } else {
            None
        };
        match resposta {
            Some(n) => {
                let fim = if linha.ends_with("\r\n") { "\r\n" } else if linha.ends_with('\n') { "\n" } else { "" };
                saida.push_str(&format!("cmd /c exit {n}{fim}"));
            }
            None => saida.push_str(linha),
        }
    }
    saida
}

/// Roda o script do jogo como administrador, sem janela, e espera (até 10 min).
pub fn rodar(script: &Path, desfazer: bool) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let texto = std::fs::read_to_string(script).map_err(|e| format!("não consegui ler o VBS.cmd: {e}"))?;
    let copia = script.with_file_name("VBS.tungsten.cmd");
    std::fs::write(&copia, respondido(&texto, desfazer)).map_err(|e| format!("não consegui gravar a cópia do script: {e}"))?;
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let file = HSTRING::from(raiz.join("System32").join("cmd.exe").as_os_str());
    // -el: já elevado; -qedit: sem reabrir para mexer no QuickEdit; <nul: nenhum "pause" espera tecla.
    let params = HSTRING::from(format!("/d /c \"\"{}\" -el -qedit <nul\"", copia.display()));
    let verb = HSTRING::from("runas");
    let dir = HSTRING::from(script.parent().unwrap_or(Path::new(".")).as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let resultado = unsafe {
        crate::foco_trava::liberar();
        if ShellExecuteExW(&mut info).is_err() {
            Err("o aviso do Windows foi recusado".to_string())
        } else if info.hProcess.is_invalid() {
            Err("o script não abriu".to_string())
        } else {
            let _ = WaitForSingleObject(info.hProcess, 600_000);
            let mut c = 0u32;
            let _ = GetExitCodeProcess(info.hProcess, &mut c);
            let _ = CloseHandle(info.hProcess);
            Ok(())
        }
    };
    let _ = std::fs::remove_file(&copia);
    resultado?;
    match (desfazer, preparado()) {
        (false, false) => Err("o script terminou sem preparar o Windows (rode o VBS.cmd do jogo à mão para ver o motivo)".into()),
        (true, true) => Err("o script terminou sem desfazer tudo (rode o VBS.cmd do jogo e escolha Revert Changes)".into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU: &str = "echo.\r\nchoice /C:1234 /N /M \"[1] Continue [2] Exit [3] Revert Changes [4] Troubleshoot:\r\nif !errorlevel!==2 exit /b\r\n    choice /C:12 /N /M \"[1] Continue [2] Exit:\r\nchoice /C:12 /N /M \"[1] Restart Now [2] Restart Later:\r\nchoice /C:1234 /N /M \"[1] Fix WMI [2] DISM RestoreHealth [3] SFC Scannow [4] Back:\r\n";

    #[test]
    fn as_perguntas_vem_respondidas() {
        let r = respondido(MENU, false);
        assert!(r.contains("cmd /c exit 1\r\nif !errorlevel!==2"), "{r}");
        assert_eq!(r.matches("cmd /c exit 1").count(), 2);
        assert!(r.contains("cmd /c exit 2\r\n"), "reiniciar depois");
        assert!(r.contains("[1] Fix WMI"), "o resto do script fica igual");
        assert!(respondido(MENU, true).starts_with("echo.\r\ncmd /c exit 3\r\n"));
    }

    /// Com o VBS.cmd de um jogo de verdade: grava a cópia respondida em TUNGSTEN_VBS_SAIDA.
    #[test]
    #[ignore]
    fn copia_do_script_real() {
        let script = script_conhecido().expect("nenhum jogo com crack");
        let texto = std::fs::read_to_string(&script).unwrap();
        let saida = std::env::var("TUNGSTEN_VBS_SAIDA").unwrap();
        std::fs::write(saida, respondido(&texto, false)).unwrap();
    }

    /// Roda de verdade (pede o UAC e muda o Windows): só de propósito.
    #[test]
    #[ignore]
    fn preparar_de_verdade() {
        let script = script_conhecido().expect("nenhum jogo com crack");
        rodar(&script, false).unwrap();
        assert!(preparado());
    }

    #[test]
    fn so_com_o_carregador_e_crack() {
        let raiz = std::env::temp_dir().join(format!("tungsten-crack-{}", std::process::id()));
        let jogo = raiz.join("Jogo").join("platform").join("steam");
        std::fs::create_dir_all(&jogo).unwrap();
        std::fs::write(raiz.join("Jogo").join("VBS.cmd"), "x").unwrap();
        let exe = jogo.join("PBZ.exe");
        assert_eq!(script_do_jogo(&exe), None, "sem artifact.json não é crack de hypervisor");
        std::fs::write(jogo.join("artifact.json"), "{}").unwrap();
        assert_eq!(script_do_jogo(&exe), Some(raiz.join("Jogo").join("VBS.cmd")));
        assert_eq!(nome_do_jogo(&raiz.join("Jogo [abc123]").join("x").join("VBS.cmd")), "Jogo");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
