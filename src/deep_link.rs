//! O botão "Install" da biblioteca do Hydra.
//!
//! `library.hydra.wiki` abre `hydralauncher://install-source?urls=<endereço>`.
//! O supervisor é quem recebe o link, porque é ele que os atalhos abrem e é ele
//! que sabe se a Vitrine já está aberta. Ele grava o endereço numa pasta e avisa
//! a janela; a Vitrine cadastra a fonte e vai para Ajustes → Fontes.
//!
//! SEM PASSO DE CONFIRMAÇÃO, por escolha do dono. O Hydra abre um modal; aqui o
//! clique basta. O custo é real: qualquer página pode cadastrar uma fonte, e
//! uma fonte é uma lista de endereços de download. Ela aparece em Fontes e sai
//! com dois X, e só vale se o serviço a aceitar como fonte de verdade.
//!
//! O LINK VEM DE QUALQUER PÁGINA DA INTERNET, e isso decide o resto:
//!
//! - só `http(s)`. Fonte em arquivo local existe para quem a digita, nunca para
//!   uma página da internet apontar um caminho do disco;
//! - o resto da linha de comando não é lido quando há `--link`, para um link
//!   forjado não conseguir passar opções ao supervisor;
//! - tamanho e quantidade limitados, e sem caracteres de controle.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const ESQUEMA: &str = "hydralauncher";
/// O supervisor avisa a janela da Vitrine: há link novo na pasta.
pub const WM_LINK: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 40;
/// A opção da linha de comando registrada para o protocolo.
pub const OPCAO: &str = "--link";

const MAX_ENDERECO: usize = 2048;
const MAX_ENDERECOS: usize = 16;
const PASTA: &str = "links";

/// Os endereços de fonte de um link, já decodificados e conferidos. Vazio
/// quando o link não é de instalar fonte ou nada nele serve.
pub fn fontes_do_link(link: &str) -> Vec<String> {
    let link = link.trim();
    let Some((esquema, resto)) = link.split_once("://") else {
        return Vec::new();
    };
    if !esquema.eq_ignore_ascii_case(ESQUEMA) {
        return Vec::new();
    }
    let (destino, consulta) = resto.split_once('?').unwrap_or((resto, ""));
    if !destino.trim_end_matches('/').eq_ignore_ascii_case("install-source") {
        return Vec::new();
    }
    let mut fontes = Vec::new();
    for par in consulta.split('&') {
        let Some(("urls", valor)) = par.split_once('=') else {
            continue;
        };
        if let Some(url) = decodificar(valor).filter(|u| endereco_aceitavel(u)) {
            if !fontes.contains(&url) && fontes.len() < MAX_ENDERECOS {
                fontes.push(url);
            }
        }
    }
    fontes
}

fn endereco_aceitavel(url: &str) -> bool {
    let minusculo = url.to_ascii_lowercase();
    let Some(resto) = minusculo.strip_prefix("https://").or_else(|| minusculo.strip_prefix("http://")) else {
        return false;
    };
    url.len() <= MAX_ENDERECO
        && !resto.is_empty()
        && !resto.starts_with('/')
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>'))
}

/// `%XX` e `+` de uma consulta. `None` se não formar texto válido.
fn decodificar(valor: &str) -> Option<String> {
    let bytes = valor.as_bytes();
    let mut saida = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let alto = (*bytes.get(i + 1)? as char).to_digit(16)?;
                let baixo = (*bytes.get(i + 2)? as char).to_digit(16)?;
                saida.push((alto * 16 + baixo) as u8);
                i += 3;
            }
            b'+' => {
                saida.push(b' ');
                i += 1;
            }
            b => {
                saida.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(saida).ok()
}

/* ------------------------------------------------------------------ */
/* A pasta entre o supervisor e a Vitrine                             */
/* ------------------------------------------------------------------ */

/// Deixa os endereços para a Vitrine. Um arquivo por clique, gravado com nome
/// temporário: a Vitrine nunca lê um arquivo pela metade.
pub fn deixar(raiz: &Path, fontes: &[String]) -> std::io::Result<()> {
    let pasta = raiz.join(PASTA);
    std::fs::create_dir_all(&pasta)?;
    let unico = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nome = format!("{unico}-{}", std::process::id());
    let temporario = pasta.join(format!("{nome}.tmp"));
    std::fs::write(&temporario, fontes.join("\n"))?;
    std::fs::rename(&temporario, pasta.join(format!("{nome}.link")))
}

/* O VIGIA DA PASTA. O supervisor que o navegador abre roda SEM administrador, e a
 * Tungsten roda COM: o Windows (UIPI) barra mensagem de janela de um para o outro,
 * e o caminho pela tarefa de admin não carrega o "veio de link". O sistema de
 * arquivos não tem essa barreira: a pasta avisa sozinha quando um link chega, com
 * a Tungsten na frente, atrás de outra janela ou minimizada. */
pub struct Vigia(windows::Win32::Foundation::HANDLE);

impl Vigia {
    pub fn abrir(raiz: &Path) -> Option<Self> {
        use windows::Win32::Storage::FileSystem::{FindFirstChangeNotificationW, FILE_NOTIFY_CHANGE_FILE_NAME};
        let pasta = raiz.join(PASTA);
        std::fs::create_dir_all(&pasta).ok()?;
        let largo: Vec<u16> = pasta.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe { FindFirstChangeNotificationW(windows::core::PCWSTR(largo.as_ptr()), false, FILE_NOTIFY_CHANGE_FILE_NAME) }
            .ok()
            .filter(|h| !h.is_invalid())
            .map(Self)
    }

    /// Para a espera do laço: sinaliza quando um arquivo entra ou sai da pasta.
    pub fn handle(&self) -> windows::Win32::Foundation::HANDLE {
        self.0
    }

    /// Mexeram na pasta desde a última vez? Rearma antes de responder, para um link
    /// que chegue durante a leitura sinalizar de novo.
    pub fn chegou(&self) -> bool {
        use windows::Win32::Storage::FileSystem::FindNextChangeNotification;
        use windows::Win32::System::Threading::WaitForSingleObject;
        unsafe {
            if WaitForSingleObject(self.0, 0) != windows::Win32::Foundation::WAIT_OBJECT_0 {
                return false;
            }
            let _ = FindNextChangeNotification(self.0);
        }
        true
    }
}

impl Drop for Vigia {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Storage::FileSystem::FindCloseChangeNotification(self.0);
        }
    }
}

/// Recolhe o que há na pasta, em ordem de chegada, e apaga. Confere de novo:
/// quem escreve nessa pasta não precisa ser o supervisor.
pub fn recolher(raiz: &Path) -> Vec<String> {
    let Ok(entradas) = std::fs::read_dir(raiz.join(PASTA)) else {
        return Vec::new();
    };
    let mut arquivos: Vec<PathBuf> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "link"))
        .collect();
    arquivos.sort();
    let mut fontes = Vec::new();
    for arquivo in arquivos {
        if let Ok(texto) = std::fs::read_to_string(&arquivo) {
            for linha in texto.lines().map(str::trim).filter(|l| endereco_aceitavel(l)) {
                if !fontes.iter().any(|f| f == linha) && fontes.len() < MAX_ENDERECOS {
                    fontes.push(linha.to_string());
                }
            }
        }
        let _ = std::fs::remove_file(&arquivo);
    }
    fontes
}

/* ------------------------------------------------------------------ */
/* Registrar o protocolo                                              */
/* ------------------------------------------------------------------ */

/// O executável de um comando do registro: `"C:\a b\x.exe" --y` ou `C:\x.exe --y`.
fn executavel_do_comando(comando: &str) -> Option<PathBuf> {
    let comando = comando.trim();
    let caminho = match comando.strip_prefix('"') {
        Some(resto) => resto.split('"').next()?,
        None => comando.split_whitespace().next()?,
    };
    (!caminho.is_empty()).then(|| PathBuf::from(caminho))
}

/// Quem pode ficar com o protocolo. O Hydra instalado segue dono dele: tomar o
/// link de outro programa sem perguntar quebraria quem usa os dois.
fn pode_registrar(atual: Option<&str>, existe: impl Fn(&Path) -> bool) -> bool {
    let Some(exe) = atual.and_then(executavel_do_comando) else {
        return true;
    };
    let nossa = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vitrine_shell.exe"));
    nossa || !existe(&exe)
}

/// Registra o protocolo para este usuário, se for o caso. Devolve se a Vitrine
/// ficou com ele. Só escreve quando algo mudou: abrir o programa não deve mexer
/// no registro à toa.
pub fn registrar(supervisor: &Path) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::*;
    let chave_comando = format!(r"{ESQUEMA}\shell\open\command");
    let comando = format!("\"{}\" {OPCAO} \"%1\"", supervisor.display());
    unsafe {
        // HKCR soma o que é da máquina e o que é do usuário: é o que o Windows usa.
        let mut buffer = vec![0u16; 2048];
        let mut bytes = (buffer.len() * 2) as u32;
        let lido = RegGetValueW(
            HKEY_CLASSES_ROOT,
            &HSTRING::from(chave_comando.as_str()),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr() as *mut _),
            Some(&mut bytes),
        );
        let atual = lido.is_ok().then(|| {
            let fim = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
            String::from_utf16_lossy(&buffer[..fim])
        });
        if atual.as_deref() == Some(comando.as_str()) {
            return true;
        }
        if !pode_registrar(atual.as_deref(), |p| p.is_file()) {
            return false;
        }
        let grava = |sub: &str, nome: &str, valor: &str| -> bool {
            let mut chave = HKEY::default();
            let sub = HSTRING::from(format!(r"Software\Classes\{sub}"));
            if RegCreateKeyExW(HKEY_CURRENT_USER, &sub, 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut chave, None).is_err() {
                return false;
            }
            let largo: Vec<u16> = valor.encode_utf16().chain(std::iter::once(0)).collect();
            let dados = std::slice::from_raw_parts(largo.as_ptr() as *const u8, largo.len() * 2);
            let certo = RegSetValueExW(chave, &HSTRING::from(nome), 0, REG_SZ, Some(dados)).is_ok();
            let _ = RegCloseKey(chave);
            certo
        };
        grava(ESQUEMA, "", "URL:Fontes do Hydra (Tungsten)")
            && grava(ESQUEMA, "URL Protocol", "")
            && grava(&chave_comando, "", &comando)
    }
}

#[cfg(test)]
mod testes_link {
    use super::*;

    #[test]
    fn le_o_link_do_site_do_hydra() {
        assert_eq!(
            fontes_do_link("hydralauncher://install-source?urls=https%3A%2F%2Fhydralinks.cloud%2Fsources%2Ffitgirl.json"),
            ["https://hydralinks.cloud/sources/fitgirl.json"]
        );
        assert_eq!(
            fontes_do_link("HydraLauncher://install-source/?name=X&urls=https%3A%2F%2Fa.com%2F1.json&urls=https%3A%2F%2Fb.com%2F2.json&urls=https%3A%2F%2Fa.com%2F1.json"),
            ["https://a.com/1.json", "https://b.com/2.json"],
            "varios enderecos, sem repetir"
        );
    }

    /// O link vem de qualquer página: o que não é uma fonte na internet não passa.
    #[test]
    fn recusa_o_que_uma_pagina_nao_pode_pedir() {
        for link in [
            "hydralauncher://install-source?urls=file%3A%2F%2F%2FC%3A%2FWindows%2Fx.json",
            "hydralauncher://install-source?urls=C%3A%5Cfontes%5Cx.json",
            "hydralauncher://install-source?urls=javascript%3Aalert(1)",
            "hydralauncher://install-source?urls=https%3A%2F%2F",
            "hydralauncher://install-source?urls=https%3A%2F%2Fa.com%2Fx%22%20--recovery",
            "hydralauncher://install-source?urls=https%3A%2F%2Fa.com%0Aoutra",
            "hydralauncher://install-source?urls=%ZZ",
            "hydralauncher://install-source",
            "hydralauncher://run?shop=steam&objectId=1",
            "outroapp://install-source?urls=https%3A%2F%2Fa.com%2F1.json",
            "https://install-source?urls=https%3A%2F%2Fa.com%2F1.json",
            "--recovery",
            "",
        ] {
            assert!(fontes_do_link(link).is_empty(), "{link}");
        }
        let enorme = format!("hydralauncher://install-source?urls=https%3A%2F%2Fa.com%2F{}", "x".repeat(MAX_ENDERECO));
        assert!(fontes_do_link(&enorme).is_empty());
    }

    #[test]
    fn o_vigia_avisa_quando_o_link_chega() {
        let raiz = std::env::temp_dir().join(format!("vitrine-vigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let vigia = Vigia::abrir(&raiz).expect("vigia");
        assert!(!vigia.chegou(), "pasta parada não avisa");
        deixar(&raiz, &["https://exemplo.com/fonte.json".to_string()]).unwrap();
        let mut avisou = false;
        for _ in 0..50 {
            if vigia.chegou() { avisou = true; break; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(avisou, "o link novo acorda a Tungsten");
        assert_eq!(recolher(&raiz), ["https://exemplo.com/fonte.json"]);
        drop(vigia);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn o_endereco_atravessa_a_pasta() {
        let raiz = std::env::temp_dir().join(format!("vitrine-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        assert!(recolher(&raiz).is_empty(), "sem pasta, nada");
        deixar(&raiz, &["https://a.com/1.json".into()]).unwrap();
        deixar(&raiz, &["https://b.com/2.json".into(), "https://a.com/1.json".into()]).unwrap();
        // Alguém escrevendo direto na pasta passa pela mesma conferência.
        std::fs::write(raiz.join(PASTA).join("9.link"), "file:///C:/x.json\nC:\\x.json\n").unwrap();
        assert_eq!(recolher(&raiz), ["https://a.com/1.json", "https://b.com/2.json"]);
        assert!(recolher(&raiz).is_empty(), "cada clique vale uma vez");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn nao_toma_o_protocolo_de_outro_programa() {
        let tudo_existe = |_: &Path| true;
        let nada_existe = |_: &Path| false;
        assert!(pode_registrar(None, tudo_existe), "ninguem registrado");
        assert!(pode_registrar(Some(r#""D:\Velha\vitrine_shell.exe" --link "%1""#), tudo_existe), "a nossa, em outra pasta");
        assert!(!pode_registrar(Some(r#""C:\Hydra\Hydra.exe" "%1""#), tudo_existe), "o Hydra instalado fica");
        assert!(pode_registrar(Some(r#""C:\Hydra\Hydra.exe" "%1""#), nada_existe), "programa desinstalado nao conta");
        assert_eq!(executavel_do_comando(r"C:\x\y.exe --a"), Some(PathBuf::from(r"C:\x\y.exe")));
    }
}
