//! "Iniciar com o Windows": uma tarefa agendada `\Vitrine\Login` com gatilho de
//! logon, que abre o supervisor já elevado com `--login`. O supervisor abre a
//! Tungsten escondida, esperando o botão Xbox/PS (ver `vitrine_shell`).
//!
//! POR QUE TAREFA E NÃO O "Run": o Windows só chama os programas do Run uns 40 s
//! depois da área de trabalho aparecer (medido: área de trabalho 15:24:26,
//! Tungsten 15:25:06), e de lá ainda havia o salto pela tarefa de elevação. O
//! gatilho de logon dispara no login, já elevado.
use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::*;

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NOME: PCWSTR = w!("Tungsten");

fn supervisor() -> std::path::PathBuf {
    crate::update_store::helper()
}

/// A tarefa existe (pelo cache do Agendador no registro: sem abrir processo na
/// abertura da Tungsten).
pub fn ligado() -> bool {
    let mut chave = HKEY::default();
    let caminho = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Schedule\\TaskCache\\Tree\\Vitrine\\Login");
    unsafe {
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, caminho, 0, KEY_READ, &mut chave).is_ok();
        if ok {
            let _ = RegCloseKey(chave);
        }
        ok
    }
}

fn tem_run() -> bool {
    let mut tamanho = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NOME, RRF_RT_REG_SZ, None, None, Some(&mut tamanho)).is_ok() }
}

fn tirar_run() {
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NOME);
    }
}

pub fn ligar(sim: bool) -> Result<(), String> {
    // O Run da versão anterior sai sempre: com a tarefa, ele abriria uma segunda vez.
    tirar_run();
    if sim {
        crate::elevacao::registrar_login(&supervisor())
    } else {
        crate::elevacao::remover_login()
    }
}

/// A 1.19.8 gravava no Run: na abertura, vira a tarefa (só se a Tungsten estiver
/// elevada, como sempre está; senão fica como está).
pub fn migrar() {
    if tem_run() && crate::elevacao::elevado() && crate::elevacao::registrar_login(&supervisor()).is_ok() {
        tirar_run();
    }
}

#[cfg(test)]
mod tests {
    /// Mexe no Agendador de verdade (e devolve como estava): só rodando de propósito.
    #[test]
    #[ignore]
    fn liga_e_desliga_a_tarefa() {
        let antes = super::ligado();
        super::ligar(true).unwrap();
        assert!(super::ligado());
        super::ligar(false).unwrap();
        assert!(!super::ligado());
        if antes {
            super::ligar(true).unwrap();
        }
    }
}
