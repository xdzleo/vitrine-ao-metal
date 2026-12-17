//! Onde o instalador pôs o jogo, quando ele não obedece a pasta pedida.
//!
//! MEDIDO COM INSTALADORES DE VERDADE (17/12/2026): o do Luanti (NSIS) ignora o
//! `/D=` e vai para `%LOCALAPPDATA%\luanti`; o do Unciv (MSI do jpackage) ignora
//! o `INSTALLDIR` e vai para `Program Files\Unciv`; o do VCMI (Inno) ignora o
//! `/DIR` e vai para `Program Files\VCMI` — esse o log do Inno ainda conta, os
//! outros dois não deixam rastro nenhum. Sem saber onde o jogo ficou, ele não
//! entrava na biblioteca.
//!
//! O QUE TODO INSTALADOR DEIXA: uma entrada em "Programas instalados" e/ou um
//! atalho no Menu Iniciar ou na área de trabalho. Uma foto disso antes e outra
//! depois dizem o que este instalador acrescentou.
//!
//! E O JOGO QUE ABRE SOZINHO: o do Luanti abre o jogo ao terminar, mesmo em
//! silêncio — uma janela que ninguém pediu na frente do console. O que roda de
//! dentro da pasta instalada e nasceu durante a instalação é fechado.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

const DESINSTALAR: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const DESINSTALAR_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// O que existia antes do instalador rodar.
#[derive(Debug, Default)]
pub struct Foto {
    chaves: HashSet<String>,
    atalhos: HashSet<PathBuf>,
    pub quando: Option<std::time::SystemTime>,
}

impl Foto {
    pub fn tirar() -> Self {
        Foto {
            chaves: chaves_de_desinstalar().into_iter().map(|(k, _)| k).collect(),
            atalhos: atalhos().into_iter().collect(),
            quando: Some(std::time::SystemTime::now()),
        }
    }

    /// A pasta do jogo pelo que o instalador acrescentou. Só vale pasta com
    /// executável de jogo dentro.
    pub fn onde(&self) -> Option<PathBuf> {
        let mut candidatas: Vec<PathBuf> = Vec::new();
        let desde = self.quando.unwrap_or(std::time::UNIX_EPOCH);
        for (chave, raiz) in chaves_de_desinstalar() {
            /* REINSTALAR: a chave já existia, mas o instalador a regrava. A hora da
             * última escrita da chave diz que foi este. */
            if self.chaves.contains(&chave) && !escrita_desde(raiz.0, &raiz.1, desde) {
                continue;
            }
            let ler = |nome: &str| ler_texto(raiz.0, &raiz.1, nome);
            if let Some(p) = ler("InstallLocation").map(|s| PathBuf::from(sem_aspas(&s))) {
                candidatas.push(p);
            }
            if let Some(p) = ler("DisplayIcon").and_then(|s| exe_do_texto(&s)) {
                candidatas.extend(p.parent().map(Path::to_path_buf));
            }
            if let Some(p) = ler("UninstallString").and_then(|s| exe_do_texto(&s)) {
                candidatas.extend(p.parent().map(Path::to_path_buf));
            }
        }
        // O atalho aponta para o jogo; vale mais que o desinstalador.
        let mut dos_atalhos: Vec<PathBuf> = self.alvos_novos().into_iter().filter_map(|alvo| alvo.parent().map(Path::to_path_buf)).collect();
        dos_atalhos.append(&mut candidatas);
        escolher(dos_atalhos)
    }
}

impl Foto {
    /// Os executáveis de jogo para onde apontam os atalhos que este instalador
    /// criou ou regravou. É o que o instalador diz que se abre — o maior `.exe` da
    /// pasta nem sempre é (o DOSBox Staging traz `dosbox_with_debugger.exe`, maior
    /// que o `dosbox.exe`).
    pub fn alvos_novos(&self) -> Vec<PathBuf> {
        let desde = self.quando.unwrap_or(std::time::UNIX_EPOCH);
        let pares: Vec<(PathBuf, PathBuf)> = atalhos()
            .into_iter()
            .filter(|a| !self.atalhos.contains(a) || std::fs::metadata(a).and_then(|m| m.modified()).is_ok_and(|t| t >= desde))
            .filter_map(|a| alvo_do_atalho(&a).map(|alvo| (a, alvo)))
            .filter(|(_, alvo)| {
                let nome = alvo.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                nome.ends_with(".exe") && !crate::instalador::nao_e_o_jogo(&nome) && alvo.is_file()
            })
            .collect();
        ordenar_alvos(&pares)
    }
}

/// Atalhos que não são o jogo: o DOSBox cria "(debugger)", o VCMI "Map Editor".
const NAO_E_O_PRINCIPAL: [&str; 9] = ["debug", "editor", "server", "config", "settings", "setup", "tool", "readme", "manual"];

/// O alvo principal primeiro: o que mais atalhos apontam (o DOSBox põe dois no
/// `dosbox.exe` e um no debugger), o que está na área de trabalho, e nunca um
/// cujo atalho ou arquivo diz que é ferramenta.
pub fn ordenar_alvos(pares: &[(PathBuf, PathBuf)]) -> Vec<PathBuf> {
    let chave = |p: &Path| p.to_string_lossy().to_ascii_lowercase();
    let mut pontos: Vec<(PathBuf, i32)> = Vec::new();
    for (atalho, alvo) in pares {
        let nome_atalho = atalho.file_stem().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        let nome_alvo = alvo.file_stem().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        let na_area = atalho.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("desktop"));
        let ferramenta = NAO_E_O_PRINCIPAL.iter().any(|k| nome_atalho.contains(k) || nome_alvo.contains(k));
        let p = 10 + if na_area { 5 } else { 0 } - if ferramenta { 100 } else { 0 };
        match pontos.iter_mut().find(|(a, _)| chave(a) == chave(alvo)) {
            Some((_, total)) => *total += p,
            None => pontos.push((alvo.clone(), p)),
        }
    }
    pontos.sort_by(|a, b| b.1.cmp(&a.1));
    pontos.into_iter().map(|(a, _)| a).collect()
}


/// A primeira candidata que existe, não é pasta do sistema e tem jogo.
fn escolher(candidatas: Vec<PathBuf>) -> Option<PathBuf> {
    candidatas.into_iter().find(|p| {
        !p.as_os_str().is_empty() && p.is_dir() && !do_sistema(p) && crate::instalador::executavel(p).is_some()
    })
}

fn do_sistema(p: &Path) -> bool {
    let s = p.to_string_lossy().to_ascii_lowercase();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()).to_ascii_lowercase();
    s.starts_with(&windir)
}

fn sem_aspas(s: &str) -> String {
    s.trim().trim_matches('"').trim().to_string()
}

/// O `.exe` de um texto do registro: `"C:\x\y.exe",0`, `C:\x\y.exe /S`,
/// `MsiExec.exe /I{...}` (esse não serve: é o do Windows).
pub fn exe_do_texto(texto: &str) -> Option<PathBuf> {
    let t = texto.trim();
    let caminho = if let Some(resto) = t.strip_prefix('"') {
        resto.split('"').next()?.to_string()
    } else {
        let fim = t.to_ascii_lowercase().find(".exe")? + 4;
        t[..fim].to_string()
    };
    let p = PathBuf::from(caminho.trim());
    let nome = p.file_name()?.to_string_lossy().to_ascii_lowercase();
    if !nome.ends_with(".exe") || nome == "msiexec.exe" || p.parent().is_none_or(|d| d.as_os_str().is_empty()) {
        return None;
    }
    Some(p)
}

/* ------------------------------ registro ------------------------------ */

type Raiz = (windows::Win32::System::Registry::HKEY, String);

/// `(identidade, (colmeia, caminho))` de cada programa instalado.
fn chaves_de_desinstalar() -> Vec<(String, Raiz)> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut todas = Vec::new();
    for (colmeia, nome, caminho) in [
        (HKEY_LOCAL_MACHINE, "HKLM", DESINSTALAR),
        (HKEY_LOCAL_MACHINE, "HKLM32", DESINSTALAR_32),
        (HKEY_CURRENT_USER, "HKCU", DESINSTALAR),
    ] {
        for filha in filhas(colmeia, caminho) {
            todas.push((format!("{nome}\\{filha}"), (colmeia, format!("{caminho}\\{filha}"))));
        }
    }
    todas
}

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn filhas(colmeia: windows::Win32::System::Registry::HKEY, caminho: &str) -> Vec<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::*;
    let mut saida = Vec::new();
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(colmeia, windows::core::PCWSTR(largo(caminho).as_ptr()), 0, KEY_READ, &mut h) != ERROR_SUCCESS {
            return saida;
        }
        for i in 0..8192 {
            let mut buf = [0u16; 256];
            let mut n = buf.len() as u32;
            if RegEnumKeyExW(h, i, windows::core::PWSTR(buf.as_mut_ptr()), &mut n, None, windows::core::PWSTR::null(), None, None)
                != ERROR_SUCCESS
            {
                break;
            }
            saida.push(String::from_utf16_lossy(&buf[..n as usize]));
        }
        let _ = RegCloseKey(h);
    }
    saida
}

/// A chave foi escrita depois de `desde`?
fn escrita_desde(colmeia: windows::Win32::System::Registry::HKEY, caminho: &str, desde: std::time::SystemTime) -> bool {
    use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(colmeia, windows::core::PCWSTR(largo(caminho).as_ptr()), 0, KEY_READ, &mut h) != ERROR_SUCCESS {
            return false;
        }
        let mut ft = FILETIME::default();
        let ok = RegQueryInfoKeyW(h, windows::core::PWSTR::null(), None, None, None, None, None, None, None, None, None, Some(&mut ft))
            == ERROR_SUCCESS;
        let _ = RegCloseKey(h);
        ok && de_filetime(ft) >= desde
    }
}

/// FILETIME conta de 1601 em 100 ns.
fn de_filetime(ft: windows::Win32::Foundation::FILETIME) -> std::time::SystemTime {
    let t = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    std::time::UNIX_EPOCH + std::time::Duration::from_nanos(t.saturating_sub(116_444_736_000_000_000).saturating_mul(100))
}

fn ler_texto(colmeia: windows::Win32::System::Registry::HKEY, caminho: &str, nome: &str) -> Option<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::*;
    let (c, v) = (largo(caminho), largo(nome));
    unsafe {
        let mut n = 0u32;
        let pc = windows::core::PCWSTR(c.as_ptr());
        let pv = windows::core::PCWSTR(v.as_ptr());
        if RegGetValueW(colmeia, pc, pv, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, None, Some(&mut n)) != ERROR_SUCCESS
            || n == 0 || n > 65536
        {
            return None;
        }
        let mut buf = vec![0u16; n as usize / 2 + 1];
        if RegGetValueW(colmeia, pc, pv, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut n))
            != ERROR_SUCCESS
        {
            return None;
        }
        let fim = buf.iter().position(|&x| x == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..fim]);
        (!s.trim().is_empty()).then_some(s)
    }
}

/* ------------------------------ atalhos ------------------------------ */

fn pastas_de_atalhos() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    let mut pastas = Vec::new();
    if let Some(p) = var("APPDATA") {
        pastas.push(p.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(p) = var("PROGRAMDATA") {
        pastas.push(p.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(p) = var("USERPROFILE") {
        pastas.push(p.join("Desktop"));
        pastas.push(p.join(r"OneDrive\Desktop"));
    }
    if let Some(p) = var("PUBLIC") {
        pastas.push(p.join("Desktop"));
    }
    pastas
}

fn atalhos() -> Vec<PathBuf> {
    let mut achados = Vec::new();
    for raiz in pastas_de_atalhos() {
        let mut pilha = vec![(raiz, 0usize)];
        while let Some((dir, nivel)) = pilha.pop() {
            let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
            for e in entradas.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if nivel < 3 {
                        pilha.push((p, nivel + 1));
                    }
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && achados.len() < 20_000 {
                    achados.push(p);
                }
            }
        }
    }
    achados
}

fn alvo_do_atalho(lnk: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let arquivo: IPersistFile = link.cast().ok()?;
        let w: Vec<u16> = lnk.as_os_str().encode_wide().chain(Some(0)).collect();
        arquivo.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
        let mut caminho = [0u16; 1024];
        link.GetPath(&mut caminho, std::ptr::null_mut(), 0).ok()?;
        let n = caminho.iter().position(|&c| c == 0).unwrap_or(caminho.len());
        let s = String::from_utf16_lossy(&caminho[..n]);
        (!s.is_empty()).then(|| PathBuf::from(s))
    }
}

/* ------------------------------ o jogo que abriu sozinho ------------------------------ */

/// Fecha o que roda de dentro de `pasta` e nasceu depois de `desde`. Devolve os nomes.
pub fn fechar_o_que_abriu(pasta: &Path, desde: std::time::SystemTime) -> Vec<String> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;
    let mut fechados = Vec::new();
    let eu = std::process::id();
    let mut pids = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return fechados };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(foto, &mut e).is_ok() {
            loop {
                pids.push(e.th32ProcessID);
                if Process32NextW(foto, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(foto);
        for pid in pids.into_iter().filter(|&p| p != eu && p > 4) {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, false, pid) else { continue };
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let caminho = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n)
                .ok()
                .map(|_| PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])));
            let (mut criado, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let nasceu = GetProcessTimes(h, &mut criado, &mut a, &mut b, &mut c).ok().map(|_| de_filetime(criado));
            if let (Some(caminho), Some(nasceu)) = (caminho, nasceu) {
                if nasceu >= desde && crate::instalador::dentro(pasta, &caminho) && TerminateProcess(h, 0).is_ok() {
                    fechados.push(caminho.file_name().unwrap_or_default().to_string_lossy().into_owned());
                }
            }
            let _ = CloseHandle(h);
        }
    }
    fechados
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_exe_sai_do_texto_do_registro() {
        assert_eq!(exe_do_texto(r#""C:\Program Files\VCMI\unins000.exe""#), Some(PathBuf::from(r"C:\Program Files\VCMI\unins000.exe")));
        assert_eq!(exe_do_texto(r"C:\Jogos\X\x.exe,0"), Some(PathBuf::from(r"C:\Jogos\X\x.exe")));
        assert_eq!(exe_do_texto(r"C:\Jogos\X\uninst.exe /S"), Some(PathBuf::from(r"C:\Jogos\X\uninst.exe")));
        assert_eq!(exe_do_texto("MsiExec.exe /I{BD3ABA1C-478C-4FC3-AAAD-D6F7D73AAD96}"), None);
        assert_eq!(exe_do_texto(r"C:\x\icone.ico"), None);
    }

    #[test]
    fn o_alvo_principal_ganha_do_debugger_e_do_editor() {
        let p = |a: &str, b: &str| (PathBuf::from(a), PathBuf::from(b));
        let dosbox = [
            p(r"C:\M\DOSBox Staging\DOSBox Staging (debugger).lnk", r"C:\J\dosbox_with_debugger.exe"),
            p(r"C:\M\DOSBox Staging\DOSBox Staging (no console window).lnk", r"C:\J\dosbox.exe"),
            p(r"C:\M\DOSBox Staging\DOSBox Staging.lnk", r"C:\J\dosbox.exe"),
        ];
        assert_eq!(ordenar_alvos(&dosbox)[0], PathBuf::from(r"C:\J\dosbox.exe"));
        let vcmi = [
            p(r"C:\M\VCMI\VCMI Map Editor.lnk", r"C:\V\VCMI_mapeditor.exe"),
            p(r"C:\U\Desktop\VCMI Launcher.lnk", r"C:\V\VCMI_launcher.exe"),
        ];
        assert_eq!(ordenar_alvos(&vcmi)[0], PathBuf::from(r"C:\V\VCMI_launcher.exe"));
    }

    #[test]
    fn so_vale_pasta_com_jogo() {
        let raiz = std::env::temp_dir().join(format!("vitrine-onde-{}", std::process::id()));
        let vazia = raiz.join("vazia");
        let jogo = raiz.join("jogo");
        std::fs::create_dir_all(&vazia).unwrap();
        std::fs::create_dir_all(&jogo).unwrap();
        std::fs::write(jogo.join("jogo.exe"), b"MZ").unwrap();
        assert_eq!(escolher(vec![raiz.join("nao-existe"), vazia.clone(), jogo.clone()]), Some(jogo));
        assert_eq!(escolher(vec![vazia]), None);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
