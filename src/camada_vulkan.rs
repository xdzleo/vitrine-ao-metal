//! O ReShade nos jogos de Vulkan.
//!
//! No DirectX e no OpenGL ele entra por uma DLL na pasta do jogo. No Vulkan não há DLL que o jogo
//! carregue dali: quem entra são as CAMADAS, que o carregador do Vulkan põe em todo programa a partir
//! de uma lista do Windows. O ReShade é uma, e só acorda no jogo que tem um `ReShade.ini` ao lado do
//! executável; nos outros sai de cena na hora. Uma camada serve ao PC inteiro.
//!
//! - Se outro programa já registrou uma que serve, usa-se essa, e não se mexe nela.
//! - A nossa vai para a lista do PC quando o Matrix está como administrador (um jogo aberto assim
//!   ignora a do usuário), com os arquivos onde só um administrador escreve; senão, para a do usuário.
//! - O último jogo que a usava saiu: ela sai também.
use std::path::{Path, PathBuf};

use crate::renodx;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

/// O que `renodx::na_pasta` devolve no lugar do nome da DLL.
pub const NOME: &str = "Vulkan";
const LISTA: &str = r"SOFTWARE\Khronos\Vulkan\ImplicitLayers";
/// Antes da 6.8 os add-ons não enxergam a imagem inteira no Vulkan.
const MINIMO: [u32; 2] = [6, 8];
const PASTA_NOSSA: &str = "Matrix ReShade Vulkan";
/// O `ReShade.ini` de um jogo de que se tirou o ReShade: é ele que acorda a camada.
const GUARDADO: &str = "ReShade.matrix.ini";

fn bits(x64: bool) -> &'static str { if x64 { "64" } else { "32" } }
fn vista(x64: bool) -> REG_SAM_FLAGS { if x64 { KEY_WOW64_64KEY } else { KEY_WOW64_32KEY } }

/// Os manifestos ligados numa das listas do Windows.
fn registradas(raiz: HKEY, x64: bool) -> Vec<PathBuf> {
    let mut v = Vec::new();
    unsafe {
        let mut chave = HKEY::default();
        if RegOpenKeyExW(raiz, &HSTRING::from(LISTA), 0, KEY_READ | vista(x64), &mut chave) != ERROR_SUCCESS { return v; }
        let mut nome = vec![0u16; 16384];
        for i in 0.. {
            let (mut n, mut tipo, mut valor, mut bytes) = (nome.len() as u32, 0u32, 1u32, 4u32);
            let r = RegEnumValueW(chave, i, PWSTR(nome.as_mut_ptr()), &mut n, None, Some(&mut tipo), Some((&mut valor as *mut u32).cast()), Some(&mut bytes));
            if r == ERROR_NO_MORE_ITEMS || i > 4096 { break; }
            // Zero é ligada.
            if r == ERROR_SUCCESS && tipo == REG_DWORD.0 && valor == 0 { v.push(PathBuf::from(String::from_utf16_lossy(&nome[..n as usize]))); }
        }
        let _ = RegCloseKey(chave);
    }
    v
}

fn registrar(raiz: HKEY, x64: bool, manifesto: &Path, sim: bool) -> bool {
    unsafe {
        let mut chave = HKEY::default();
        if RegCreateKeyExW(raiz, &HSTRING::from(LISTA), 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE | vista(x64), None, &mut chave, None) != ERROR_SUCCESS { return false; }
        let nome = HSTRING::from(manifesto.as_os_str());
        let r = if sim { RegSetValueExW(chave, &nome, 0, REG_DWORD, Some(&0u32.to_le_bytes())) } else { RegDeleteValueW(chave, &nome) };
        let _ = RegCloseKey(chave);
        r == ERROR_SUCCESS
    }
}

/// A DLL de um manifesto, se é desta arquitetura.
fn dll_do_manifesto(manifesto: &Path, texto: &str, x64: bool) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok()?;
    let c = &v["layer"];
    if c["library_arch"].as_str().is_some_and(|a| a != bits(x64)) { return None; }
    Some(manifesto.parent()?.join(c["library_path"].as_str()?))
}

fn manifesto_nosso(dll: &Path, x64: bool) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "file_format_version": "1.2.1",
        "layer": {
            "name": format!("VK_LAYER_matrix_reshade_{}", bits(x64)), "type": "GLOBAL", "library_path": dll, "library_arch": bits(x64),
            "api_version": "1.3.0", "implementation_version": "1", "description": "ReShade, posto pelo Matrix",
            "functions": { "vkNegotiateLoaderLayerInterfaceVersion": "vkNegotiateLoaderLayerInterfaceVersion" },
            // Um nome só nosso: há jogo que desliga o ReShade pelo nome de fábrica.
            "disable_environment": { "DISABLE_VK_LAYER_matrix_reshade": "1" }
        }
    })).unwrap_or_default()
}

/// Onde a nossa fica: a lista do Windows e a pasta.
fn nossa(elevado: bool) -> (HKEY, PathBuf) {
    if elevado { (HKEY_LOCAL_MACHINE, std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from).join(PASTA_NOSSA)) }
    else { (HKEY_CURRENT_USER, renodx::pasta_dados().join("vulkan")) }
}
fn arquivos(pasta: &Path, x64: bool) -> (PathBuf, PathBuf) { (pasta.join(format!("ReShade{}.dll", bits(x64))), pasta.join(format!("ReShade{}.json", bits(x64)))) }

/// Deixa o PC com uma camada do ReShade que sirva.
fn garantir(x64: bool) -> Result<(), String> {
    let elevado = crate::elevacao::elevado();
    let mut velha = None;
    for (raiz, vale) in [(HKEY_LOCAL_MACHINE, true), (HKEY_CURRENT_USER, !elevado)] {
        for m in registradas(raiz, x64).into_iter().filter(|_| vale) {
            let Some(dll) = std::fs::read_to_string(&m).ok().and_then(|t| dll_do_manifesto(&m, &t, x64)).filter(|d| renodx::eh_reshade(d)) else { continue };
            if crate::runtimes::versao_do_arquivo(&dll).is_some_and(|v| v[..2] >= MINIMO[..]) { return Ok(()); }
            velha = Some(m);
        }
    }
    // Duas na lista: a primeira a chegar toma o lugar, e podia ser a antiga.
    if let Some(m) = velha { return Err(format!("o ReShade do Vulkan deste PC é antigo; atualize-o ({})", m.display())); }

    let (raiz, pasta) = nossa(elevado);
    let (dll, manifesto) = arquivos(&pasta, x64);
    let nova = std::fs::read(renodx::reshade_pronto(&MINIMO)?.join(dll.file_name().unwrap())).map_err(|e| e.to_string())?;
    let grava = |e: std::io::Error| format!("pôr o ReShade do Vulkan: {e}");
    std::fs::create_dir_all(&pasta).map_err(grava)?;
    // Igual já lá, talvez em uso por outro jogo: fica.
    if std::fs::read(&dll).ok().as_deref() != Some(&nova[..]) { std::fs::write(&dll, &nova).map_err(grava)?; }
    std::fs::write(&manifesto, manifesto_nosso(&dll, x64)).map_err(grava)?;
    if registrar(raiz, x64, &manifesto, true) { Ok(()) } else { Err("o Windows não aceitou o ReShade do Vulkan".into()) }
}

fn tirar_a_nossa() {
    for elevado in [false, true] {
        let (raiz, pasta) = nossa(elevado);
        if !pasta.is_dir() { continue; }
        for x64 in [true, false] {
            let (dll, manifesto) = arquivos(&pasta, x64);
            if manifesto.is_file() && registrar(raiz, x64, &manifesto, false) { let _ = std::fs::remove_file(&manifesto); }
            if !manifesto.is_file() { let _ = std::fs::remove_file(&dll); }
        }
        let _ = std::fs::remove_dir(&pasta);
    }
}

/// A marca do jogo no `ReShade.ini`: "1", o arquivo nasceu aqui; "2", já havia um.
fn marca(pasta: &Path) -> Option<String> {
    let texto = std::fs::read(pasta.join("ReShade.ini")).ok()?;
    crate::dlss5::ini_ler(&String::from_utf8_lossy(&texto), "MATRIX", NOME).map(str::to_string)
}
pub fn tem(pasta: &Path) -> bool { marca(pasta).is_some() }

/// Os jogos que passaram a usar a camada por aqui e ainda usam.
fn jogos(muda: impl FnOnce(&mut Vec<PathBuf>)) -> bool {
    let lista = renodx::pasta_dados().join("vulkan.txt");
    let mut v: Vec<PathBuf> = std::fs::read_to_string(&lista).unwrap_or_default().lines().map(PathBuf::from).collect();
    muda(&mut v);
    // Um disco que não está ligado agora não é um jogo que saiu.
    v.retain(|d| tem(d) || d.ancestors().last().is_some_and(|r| !r.exists()));
    let _ = std::fs::create_dir_all(renodx::pasta_dados());
    let _ = std::fs::write(&lista, v.iter().map(|d| format!("{}\r\n", d.display())).collect::<String>());
    v.is_empty()
}

/// O ReShade no jogo desta pasta, pela camada. `ini_nosso`: o `ReShade.ini` que está lá é daqui.
pub fn por(pasta: &Path, x64: bool, ini_nosso: bool) -> Result<(), String> {
    garantir(x64)?;
    let ini = pasta.join("ReShade.ini");
    let havia = ini.is_file();
    devolver_ini(pasta);
    if marca(pasta).is_none() {
        renodx::ini_definir(&ini, "MATRIX", NOME, if havia && !ini_nosso { "2" } else { "1" });
        if marca(pasta).is_none() { return Err("não deu para gravar o ReShade.ini do jogo".into()); }
    }
    let pasta = pasta.to_path_buf();
    jogos(|v| if !v.contains(&pasta) { v.push(pasta); });
    Ok(())
}

/// O `ReShade.ini` guardado volta, se não há outro no lugar.
pub fn devolver_ini(pasta: &Path) {
    let ini = pasta.join("ReShade.ini");
    if !ini.is_file() { let _ = std::fs::rename(pasta.join(GUARDADO), ini); }
}

pub fn tirar(pasta: &Path) -> Result<(), String> {
    let ini = pasta.join("ReShade.ini");
    let nosso = marca(pasta).as_deref() == Some("1");
    renodx::ini_mexer(&ini, |t| Some(crate::dlss5::ini_sem(t, "MATRIX", NOME)));
    if nosso {
        let guardado = pasta.join(GUARDADO);
        let _ = std::fs::remove_file(&guardado);
        std::fs::rename(&ini, &guardado).map_err(|e| format!("guardar o ReShade.ini: {e}"))?;
    }
    if jogos(|_| {}) { tirar_a_nossa(); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_manifesto_leva_a_dll_da_arquitetura_certa() {
        let t = manifesto_nosso(Path::new(r"C:\p\ReShade32.dll"), false);
        assert_eq!(dll_do_manifesto(Path::new(r"D:\x\a.json"), &t, false), Some(r"C:\p\ReShade32.dll".into()));
        assert_eq!(dll_do_manifesto(Path::new(r"D:\x\a.json"), &t, true), None);
        // O de fábrica do ReShade: caminho a partir da pasta dele e sem a arquitetura.
        let f = r#"{"file_format_version":"1.0.0","layer":{"name":"VK_LAYER_reshade","library_path":".\\ReShade64.dll"}}"#;
        assert_eq!(dll_do_manifesto(Path::new(r"D:\x\a.json"), f, true), Some(Path::new(r"D:\x").join(r".\ReShade64.dll")));
        assert_eq!(dll_do_manifesto(Path::new("a.json"), "{", true), None);
    }

    /// A lista do Windows vai e volta, numa chave de verdade do usuário.
    #[test]
    #[ignore = "mexe na lista de camadas do Vulkan do usuário"]
    fn a_lista_do_windows_vai_e_volta() {
        let m = std::env::temp_dir().join("matrix-camada-de-teste.json");
        assert!(registrar(HKEY_CURRENT_USER, true, &m, true));
        assert!(registradas(HKEY_CURRENT_USER, true).contains(&m));
        assert!(registrar(HKEY_CURRENT_USER, true, &m, false));
        assert!(!registradas(HKEY_CURRENT_USER, true).contains(&m));
    }

    /// Só o jogo que é daqui perde o `ReShade.ini`; o de quem já usava fica, sem a marca.
    #[test]
    fn a_marca_diz_de_quem_e_o_ini() {
        let d = std::env::temp_dir().join(format!("matrix-camada-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!tem(&d));
        std::fs::write(d.join("ReShade.ini"), "[GENERAL]\r\nX=1\r\n\r\n[MATRIX]\r\nVulkan=2\r\n").unwrap();
        assert!(tem(&d) && renodx::na_pasta(&d).reshade.as_deref() == Some(NOME));
        let _ = std::fs::remove_dir_all(&d);
    }
}
