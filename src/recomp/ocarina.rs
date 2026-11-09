//! Usa o modo automático do instalador oficial, sem reproduzir as etapas de build.
//! O ZIP fica separado do destino: o instalador copia `projeto` e `ferramentas`
//! para `jogo`, preservando a compilação e o perfil nas atualizações.
use super::{Ev, arquivo_da_copia};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub(super) const REPO: &str = "sostenesfreitas/ocarina-recomp";
const EXE: &str = "jogo/build/oot111/ocarina.exe";
const SCRIPT_JOGAR: &str = "jogo/jogar/jogar-ocarina.ps1";

pub(super) fn preparado(dir: &Path) -> bool {
    dir.join("jogo/build/exefs/main").is_file() && dir.join("jogo/build/romfs/index.json").is_file()
}

pub(super) fn copia(caminho: &Path) -> Result<PathBuf, String> {
    if caminho.is_file() && caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("nup")) {
        return Ok(caminho.to_path_buf());
    }
    for base in [caminho.to_path_buf(), caminho.join("base")] {
        if base.join("exefs/main").is_file() && base.join("romfs").is_dir() {
            return Ok(base);
        }
    }
    if caminho.is_dir() {
        if let Some(nup) = arquivo_da_copia(caminho, &["*.nup".into()], "Ocarina of Time") {
            return Ok(nup);
        }
    }
    Err("Escolha o .nup do Ocarina de Switch 2, versão 1.1.1, ou uma pasta com exefs/main e romfs.".into())
}

fn caminho_permitido(dir: &Path) -> bool {
    let caminho = dir.to_string_lossy();
    // O instalador usa a letra do volume e não aceita espaços, acentos ou estes sinais.
    caminho.as_bytes().get(1) == Some(&b':')
        && caminho.bytes().all(|c| (b'!'..=b'~').contains(&c) && !b"[]%&".contains(&c))
}

pub(super) fn preparar(dir: &Path, caminho: &str) -> Result<Option<PathBuf>, String> {
    if !caminho_permitido(dir) {
        return Err("O instalador do Ocarina precisa de uma pasta local sem espaços, acentos ou os sinais [ ] % &. Altere a pasta de downloads nas configurações do Tungsten e tente de novo.".into());
    }
    let pronta = preparado(dir);
    if !pronta && crate::download::livre_no_volume(dir).is_some_and(|n| n < 40 * 1_073_741_824) {
        return Err("O Ocarina precisa de pelo menos 40 GB livres no disco de instalação.".into());
    }
    match copia(Path::new(caminho)) {
        Ok(c) => Ok(Some(c)),
        Err(_) if pronta => Ok(None), // Uma atualização reutiliza os arquivos já convertidos.
        Err(e) => Err(e),
    }
}

/// O instalador também publica um .exe: só o jogo compilado pode entrar na biblioteca.
pub(super) fn jogaveis(dir: &Path, titulo: &str) -> Vec<(String, String)> {
    if [EXE, SCRIPT_JOGAR].iter().all(|p| dir.join(p).is_file()) {
        vec![(titulo.into(), dir.join(EXE).to_string_lossy().into_owned())]
    } else {
        Vec::new()
    }
}

pub(super) fn e_alvo(alvo: &str) -> bool {
    alvo.replace('\\', "/").to_ascii_lowercase().ends_with("/ocarina-recomp/jogo/build/oot111/ocarina.exe")
}

/// Devolve o processo do jogo à sessão da Vitrine. O script oficial usa Start-Process
/// sem esperar; vigiar esse PowerShell faria a sessão acabar antes do jogo.
pub(super) fn abrir(alvo: &str) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::io::IntoRawHandle;
    use std::os::windows::process::CommandExt;
    let exe = Path::new(alvo);
    let jogo = exe.ancestors().nth(3).ok_or("Caminho do Ocarina inválido.")?;
    let saida = std::fs::File::create(jogo.join("ultima-partida.log")).map_err(|e| e.to_string())?;
    let erros = std::fs::File::create(jogo.join("ultima-partida-erros.log")).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(exe);
    cmd.current_dir(exe.parent().ok_or("Caminho do Ocarina inválido.")?)
        .env("TOTK_PROFILE_DIR", jogo.join("perfil"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(saida))
        .stderr(std::process::Stdio::from(erros))
        .creation_flags(0x0800_0000);
    let filho = cmd.spawn().map_err(|e| format!("Não deu para abrir o Ocarina: {e}"))?;
    Ok(windows::Win32::Foundation::HANDLE(filho.into_raw_handle()))
}

fn ler_fim(log: &Path) -> String {
    let Ok(mut arquivo) = std::fs::File::open(log) else { return String::new() };
    let tamanho = arquivo.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = arquivo.seek(SeekFrom::Start(tamanho.saturating_sub(65_536)));
    let mut dados = Vec::new();
    let _ = arquivo.read_to_end(&mut dados);
    String::from_utf8_lossy(&dados).into_owned()
}

fn andamento(registro: &str) -> Option<(u32, String)> {
    const ETAPAS: [(&str, &str); 7] = [
        ("Copiar as ferramentas", "Copy the tools"),
        ("Conferir o seu jogo", "Check your game"),
        ("Converter o código do jogo", "Convert the game code"),
        ("Preparar os arquivos do jogo", "Prepare the game files"),
        ("Compilar o jogo", "Build the game"),
        ("Preparar os shaders", "Prepare the shaders"),
        ("Criar o atalho", "Create the shortcut"),
    ];
    registro.lines().rev().find_map(|l| {
        let (_, titulo) = l.split_once("] === ")?;
        let (i, _) = ETAPAS.iter().enumerate().find(|(_, (pt, en))| titulo.starts_with(pt) || titulo.starts_with(en))?;
        Some((i as u32 + 3, titulo.trim().to_string()))
    })
}

fn finalizar(dir: &Path, sucesso: bool, registro: &str, log: &Path) -> Result<(), String> {
    if !sucesso || !registro.contains("] INSTALACAO CONCLUIDA") {
        let motivo = registro.lines().rev().find_map(|l| l.split_once("] ERRO:").or_else(|| l.split_once("] ERRO GERAL:")).map(|(_, e)| e.trim()))
            .unwrap_or("O instalador não confirmou o fim da compilação.");
        let motivo = if motivo == "VERSAO" { "A cópia não é a versão 1.1.1 exigida pelo Ocarina. Confira os arquivos escolhidos." } else { motivo };
        return Err(format!("{motivo} Registro em {}.", log.display()));
    }
    if !dir.join(EXE).is_file() || !dir.join(SCRIPT_JOGAR).is_file() {
        return Err(format!("O instalador terminou, mas falta o jogo compilado. Registro em {}.", log.display()));
    }
    Ok(())
}

pub(super) async fn instalar(dir: &Path, jogo: Option<&Path>, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    let pacote = dir.join(".instalador");
    let script = pacote.join("instalador/Instalar-Ocarina.ps1");
    if !script.is_file() || !pacote.join("ferramentas/python/python.exe").is_file() {
        return Err("O pacote do Ocarina está incompleto: faltam o instalador ou suas ferramentas.".into());
    }
    let logs = dir.join("logs").join(format!("instalacao-{}", super::agora()));
    std::fs::create_dir_all(&logs).map_err(|e| format!("Não deu para criar o registro do Ocarina: {e}"))?;
    let log = logs.join("ocarina-instalador.log");
    let stderr = std::fs::File::create(logs.join("powershell.log")).map_err(|e| e.to_string())?;
    let stdout = stderr.try_clone().map_err(|e| e.to_string())?;
    let powershell = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut cmd = tokio::process::Command::new(powershell);
    cmd.args(["-NoProfile", "-Sta", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .current_dir(&pacote)
        .env("OCARINA_SETUP", &pacote)
        .env("OCARINA_PASTA", dir.join("jogo"))
        .env("OCARINA_AUTO", "1")
        .env_remove("OCARINA_JOGO")
        .env("TEMP", &logs)
        .env("TMP", &logs)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(stdout))
        .stderr(std::process::Stdio::from(stderr))
        .kill_on_drop(true);
    if let Some(jogo) = jogo {
        cmd.env("OCARINA_JOGO", jogo);
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut filho = cmd.spawn().map_err(|e| format!("Não deu para abrir o instalador do Ocarina: {e}"))?;
    if let Some(pid) = filho.id() {
        let _ = ev.send(Ev::Processo(REPO.into(), pid));
    }
    let _ = ev.send(Ev::Passo(REPO.into(), 3, 9, "Abrindo o instalador oficial do Ocarina".into()));
    let mut relogio = tokio::time::interval(std::time::Duration::from_millis(500));
    let mut ultima = None;
    let status = loop {
        tokio::select! {
            status = filho.wait() => break status.map_err(|e| e.to_string())?,
            _ = relogio.tick() => {
                if let Some(atual) = andamento(&ler_fim(&log)).filter(|a| Some(a) != ultima.as_ref()) {
                    let _ = ev.send(Ev::Passo(REPO.into(), atual.0, 9, atual.1.clone()));
                    ultima = Some(atual);
                }
            }
        }
    };
    let registro = ler_fim(&log);
    let registro_path = if log.is_file() { log } else { logs.join("powershell.log") };
    finalizar(dir, status.success(), &registro, &registro_path)?;
    let _ = ev.send(Ev::Passo(REPO.into(), 9, 9, "Ocarina pronto para jogar".into()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_nup_e_dump_mas_nao_rom_n64() {
        let dir = std::env::temp_dir().join(format!("vitrine-ocarina-copia-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("base/exefs")).unwrap();
        std::fs::write(dir.join("Ocarina of Time.z64"), b"rom").unwrap();
        assert!(copia(&dir.join("Ocarina of Time.z64")).is_err());
        assert!(copia(&dir).is_err());
        std::fs::write(dir.join("Ocarina of Time.NUP"), b"nup").unwrap();
        assert_eq!(copia(&dir).unwrap(), dir.join("Ocarina of Time.NUP"));
        std::fs::write(dir.join("base/exefs/main"), b"main").unwrap();
        assert!(copia(&dir.join("base")).is_err(), "falta romfs");
        std::fs::create_dir_all(dir.join("base/romfs")).unwrap();
        assert_eq!(copia(&dir).unwrap(), dir.join("base"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn falha_na_atualizacao_nao_confunde_exe_antigo_com_sucesso() {
        let dir = std::env::temp_dir().join(format!("vitrine-ocarina-fim-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("jogo/build/oot111")).unwrap();
        std::fs::create_dir_all(dir.join("jogo/jogar")).unwrap();
        std::fs::write(dir.join(EXE), b"MZ").unwrap();
        std::fs::write(dir.join(SCRIPT_JOGAR), b"# launcher").unwrap();
        let log = dir.join("teste.log");
        let erro = finalizar(&dir, true, "[01:02:03] ERRO: VERSAO", &log).unwrap_err();
        assert!(erro.contains("1.1.1"));
        finalizar(&dir, true, "[01:02:03] INSTALACAO CONCLUIDA", &log).unwrap();
        assert_eq!(jogaveis(&dir, "Ocarina").len(), 1);
        assert!(finalizar(&dir, false, "[01:02:03] INSTALACAO CONCLUIDA", &log).is_err());
        std::fs::remove_file(dir.join(EXE)).unwrap();
        assert!(jogaveis(&dir, "Ocarina").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn progresso_bilingue_e_restricoes_do_instalador() {
        assert_eq!(andamento("[01:02:03] === Compilar o jogo (a parte mais demorada)\n[1/660] clang..."), Some((7, "Compilar o jogo (a parte mais demorada)".into())));
        assert_eq!(andamento("[01:02:03] === Prepare the game files (can take over 1 hour on a hard drive)"), Some((6, "Prepare the game files (can take over 1 hour on a hard drive)".into())));
        assert_eq!(andamento("[01:02:03] > robocopy.exe ..."), None);
        assert!(caminho_permitido(Path::new(r"D:\Jogos\Recomp\ocarina-recomp")));
        assert!(e_alvo(r"D:\Jogos\Recomp\ocarina-recomp\jogo\build\oot111\ocarina.exe"));
        assert!(!e_alvo(r"D:\Jogos\Recomp\ocarina-recomp\.instalador\Instalar-Ocarina.exe"));
        for p in [r"C:\Meus Jogos\Ocarina", "C:\\Jogos\\Ação", r"C:\Jogos\[Ocarina]", r"\\servidor\Jogos"] {
            assert!(!caminho_permitido(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn abertura_devolve_o_processo_real_sem_launcher_intermediario() {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{GetProcessId, WaitForSingleObject};
        let dir = std::env::temp_dir().join(format!("vitrine-ocarina-processo-{}", std::process::id()));
        let exe = dir.join(EXE);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        // Utilitário inofensivo, sem argumentos: valida a abertura sem precisar do jogo.
        let win = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
        std::fs::copy(win.join("System32/where.exe"), &exe).unwrap();
        let handle = abrir(&exe.to_string_lossy()).unwrap();
        unsafe {
            assert_ne!(GetProcessId(handle), 0);
            assert_eq!(WaitForSingleObject(handle, 5000).0, 0);
            CloseHandle(handle).unwrap();
        }
        assert!(dir.join("jogo/ultima-partida.log").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
