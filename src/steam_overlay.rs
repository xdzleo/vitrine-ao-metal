//! Overlay da Steam desligado ("overlay_steam=0" nas preferências).
//!
//! O QUE É DESLIGADO: a opção global "Ativar o overlay da Steam durante o jogo",
//! a mesma do cliente. Ela vive em `userdata/<conta>/config/localconfig.vdf`,
//! bloco `system`, chave `EnableGameOverlay`. Com ela em "0" a Steam não abre o
//! `gameoverlayui64.exe` para o jogo: não há Shift+Tab, notificação, contador de
//! FPS nem aviso de conquista da Steam por cima do jogo. Medido com o Cuphead
//! (07/11/2026): antes, o `console_log.txt` registrava "GameOverlay: started
//! gameoverlayui64.exe" em toda abertura; com a chave em "0", nenhuma vez.
//!
//! O `gameoverlayrenderer64.dll` CONTINUA CARREGADO no jogo mesmo assim: o
//! cliente atual o injeta também para Steam Input e captura. Sem o
//! `gameoverlayui64.exe` ele não tem o que desenhar.
//!
//! POR QUE FECHAR A STEAM: o cliente lê esse arquivo ao abrir e o regrava inteiro
//! ao fechar. Editar com ele aberto não vale nada: a edição some no próximo
//! fechamento. Então, se precisa mudar e a Steam está aberta, ela é fechada
//! (`steam.exe -shutdown`, o fechamento normal), o arquivo é editado e ela volta.
//!
//! POR QUE CONFERIR A CADA JOGO: quem religar o overlay pelo cliente Steam, ou
//! entrar com outra conta, teria o overlay de volta sem saber. A conferência é
//! ler um arquivo de texto; só reinicia a Steam quando algo mudou mesmo.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CHAVE: &str = "EnableGameOverlay";

static DESLIGAR: AtomicBool = AtomicBool::new(false);
/// Uma aplicação por vez: a da opção e a de antes do jogo não brigam pela Steam.
static OCUPADO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A escolha da pessoa, lida pela sessão de jogo antes de abrir um jogo da Steam.
pub fn escolher(desligar: bool) {
    DESLIGAR.store(desligar, Ordering::Relaxed);
}

pub fn desligado() -> bool {
    DESLIGAR.load(Ordering::Relaxed)
}

/// Os `localconfig.vdf` de todas as contas que já entraram nesta Steam.
fn arquivos(raiz: &Path) -> Vec<PathBuf> {
    let Ok(contas) = std::fs::read_dir(raiz.join("userdata")) else { return Vec::new() };
    contas
        .flatten()
        .map(|c| c.path().join("config").join("localconfig.vdf"))
        .filter(|p| p.is_file())
        .collect()
}

/// O texto com `EnableGameOverlay` no valor pedido, ou `None` se já está assim.
///
/// LINHA A LINHA, não pelo leitor de pares: é preciso devolver o arquivo inteiro
/// igual, só com uma linha trocada ou acrescentada. As chaves `{` e `}` do VDF
/// ficam sozinhas na linha; valores com chaves dentro (há JSON no `WebStorage`)
/// nunca são uma linha só de `{`, então a contagem de profundidade não se perde.
pub fn com_valor(texto: &str, valor: &str) -> Option<String> {
    let quebra = if texto.contains("\r\n") { "\r\n" } else { "\n" };
    let mut linhas: Vec<String> = texto.lines().map(str::to_owned).collect();
    let mut fundo = 0usize;
    let mut raiz_abre: Option<usize> = None;
    let mut no_system = false;
    let mut system_abre: Option<usize> = None;
    let mut system_fecha: Option<usize> = None;
    let mut anterior_system = false;
    for (i, linha) in linhas.iter().enumerate() {
        let t = linha.trim();
        if t == "{" {
            if fundo == 0 && raiz_abre.is_none() { raiz_abre = Some(i); }
            if fundo == 1 && anterior_system { no_system = true; system_abre = Some(i); }
            fundo += 1;
            anterior_system = false;
            continue;
        }
        if t == "}" {
            fundo = fundo.saturating_sub(1);
            if no_system && fundo == 1 { system_fecha = Some(i); break; }
            continue;
        }
        anterior_system = fundo == 1 && t.eq_ignore_ascii_case("\"system\"");
        if no_system && fundo == 2 {
            let mut partes = t.split('"').filter(|p| !p.trim().is_empty());
            if partes.next().is_some_and(|k| k.eq_ignore_ascii_case(CHAVE)) {
                if partes.next() == Some(valor) { return None; }
                linhas[i] = format!("\t\t\"{CHAVE}\"\t\t\"{valor}\"");
                return Some(linhas.join(quebra) + quebra);
            }
        }
    }
    let nova = format!("\t\t\"{CHAVE}\"\t\t\"{valor}\"");
    match (system_abre, system_fecha, raiz_abre) {
        (Some(_), Some(fecha), _) => linhas.insert(fecha, nova),
        (None, _, Some(raiz)) => {
            linhas.splice(raiz + 1..raiz + 1, ["\t\"system\"".into(), "\t{".into(), nova, "\t}".into()]);
        }
        _ => return None,
    }
    Some(linhas.join(quebra) + quebra)
}

pub(crate) fn steam_aberta() -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut achou = false;
        let mut mais = Process32FirstW(foto, &mut e).is_ok();
        while mais {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("steam.exe") { achou = true; break; }
            mais = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
        achou
    }
}

fn steam(raiz: &Path, args: &[&str]) {
    let _ = std::process::Command::new(raiz.join("steam.exe")).args(args).spawn();
}

/// Põe o overlay no estado escolhido em todas as contas.
///
/// `reabrir`: abrir a Steam de novo (em segundo plano) se ela foi fechada aqui.
/// Antes de um jogo é `false`: o próprio `steam://rungameid` abre a Steam.
/// Devolve `Ok(true)` quando algum arquivo mudou.
pub fn aplicar(desligar: bool, reabrir: bool) -> Result<bool, String> {
    let _vez = OCUPADO.lock().unwrap_or_else(|e| e.into_inner());
    let Some(raiz) = crate::installed::steam_root() else { return Ok(false) };
    let valor = if desligar { "0" } else { "1" };
    let pendentes: Vec<PathBuf> = arquivos(&raiz)
        .into_iter()
        .filter(|p| std::fs::read_to_string(p).ok().is_some_and(|t| com_valor(&t, valor).is_some()))
        .collect();
    if pendentes.is_empty() { return Ok(false); }

    let estava_aberta = steam_aberta();
    if estava_aberta {
        steam(&raiz, &["-shutdown"]);
        let limite = Instant::now() + Duration::from_secs(40);
        while steam_aberta() {
            if Instant::now() > limite { return Err("A Steam não fechou para desligar o overlay".into()); }
            std::thread::sleep(Duration::from_millis(250));
        }
        // O cliente termina de gravar o localconfig.vdf logo antes de sair.
        std::thread::sleep(Duration::from_millis(500));
    }
    let mut erro = None;
    for p in &pendentes {
        let Ok(texto) = std::fs::read_to_string(p) else { continue };
        if let Some(novo) = com_valor(&texto, valor) {
            let temp = p.with_extension("vdf.vitrine");
            if let Err(e) = std::fs::write(&temp, novo).and_then(|_| std::fs::rename(&temp, p)) {
                erro = Some(format!("Não consegui gravar {}: {e}", p.display()));
            }
        }
    }
    if estava_aberta && reabrir { steam(&raiz, &["-silent"]); }
    erro.map_or(Ok(true), Err)
}

/// Faz `f` com a Steam fechada, porque ela regrava os arquivos dela ao fechar (ver o topo).
/// Se ela estiver aberta: com `pode_fechar`, fecha do jeito normal, faz e reabre em segundo
/// plano; sem, não faz nada (`None`). Também `None` se ela não fechar a tempo.
pub fn com_steam_fechada<T>(pode_fechar: bool, f: impl FnOnce() -> T) -> Option<T> {
    let _vez = OCUPADO.lock().unwrap_or_else(|e| e.into_inner());
    let raiz = crate::installed::steam_root()?;
    let estava_aberta = steam_aberta();
    if estava_aberta {
        if !pode_fechar { return None; }
        steam(&raiz, &["-shutdown"]);
        let limite = Instant::now() + Duration::from_secs(40);
        while steam_aberta() {
            if Instant::now() > limite { return None; }
            std::thread::sleep(Duration::from_millis(250));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let saida = f();
    if estava_aberta { steam(&raiz, &["-silent"]); }
    Some(saida)
}

/// Antes de abrir um jogo pela Steam, com a opção ligada.
pub fn antes_do_jogo(alvo: &str) -> Result<(), String> {
    if !desligado() || !alvo.to_ascii_lowercase().starts_with("steam://") { return Ok(()); }
    let mudou = aplicar(true, false)?;
    if mudou {
        // A Steam foi fechada: o `steam://` a abre de novo, já sem overlay.
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::com_valor;

    const BASE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Broadcast\"\n\t{\n\t\t\"Permissions\"\t\t\"1\"\n\t}\n\t\"system\"\n\t{\n\t\t\"OverlayLogCleanupDone\"\t\t\"1\"\n\t\t\"PushToTalkKey\"\t\t\"0\"\n\t}\n\t\"WebStorage\"\n\t{\n\t\t\"x\"\t\t\"{\\\"a\\\":1}\"\n\t}\n}\n";

    #[test]
    fn acrescenta_no_bloco_system() {
        let novo = com_valor(BASE, "0").unwrap();
        assert!(novo.contains("\t\t\"PushToTalkKey\"\t\t\"0\"\n\t\t\"EnableGameOverlay\"\t\t\"0\"\n\t}\n\t\"WebStorage\""));
        assert_eq!(novo.len(), BASE.len() + "\t\t\"EnableGameOverlay\"\t\t\"0\"\n".len());
        assert_eq!(com_valor(&novo, "0"), None);
        let religado = com_valor(&novo, "1").unwrap();
        assert!(religado.contains("\"EnableGameOverlay\"\t\t\"1\""));
        assert!(!religado.contains("\"EnableGameOverlay\"\t\t\"0\""));
    }

    #[test]
    fn cria_o_bloco_quando_falta() {
        let sem = "\"UserLocalConfigStore\"\r\n{\r\n\t\"friends\"\r\n\t{\r\n\t\t\"system\"\t\t\"1\"\r\n\t}\r\n}\r\n";
        let novo = com_valor(sem, "0").unwrap();
        assert!(novo.starts_with("\"UserLocalConfigStore\"\r\n{\r\n\t\"system\"\r\n\t{\r\n\t\t\"EnableGameOverlay\"\t\t\"0\"\r\n\t}\r\n\t\"friends\""));
        assert_eq!(com_valor(&novo, "0"), None);
    }

    #[test]
    fn nao_confunde_system_de_dentro() {
        let dentro = "\"R\"\n{\n\t\"apps\"\n\t{\n\t\t\"system\"\n\t\t{\n\t\t\t\"EnableGameOverlay\"\t\t\"0\"\n\t\t}\n\t}\n}\n";
        let novo = com_valor(dentro, "0").unwrap();
        assert!(novo.starts_with("\"R\"\n{\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"0\"\n\t}\n\t\"apps\""));
    }
}
