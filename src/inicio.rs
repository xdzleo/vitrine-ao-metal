//! "Iniciar com o Windows": um valor no Run da conta, que abre o supervisor com
//! `--login`. O supervisor passa pela elevação de sempre e abre a Tungsten
//! escondida, esperando o botão Xbox/PS (ver `vitrine_shell`).
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Registry::*;

const CHAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NOME: PCWSTR = w!("Tungsten");

/// O comando gravado: o supervisor da instalação, entre aspas, com `--login`.
pub fn comando() -> String {
    format!("\"{}\" --login", crate::update_store::helper().display())
}

/// O valor existe e aponta para esta instalação.
pub fn ligado() -> bool {
    let mut tamanho = 0u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, CHAVE, NOME, RRF_RT_REG_SZ, None, None, Some(&mut tamanho)) };
    if r.is_err() || tamanho == 0 {
        return false;
    }
    let mut buffer = vec![0u16; tamanho as usize / 2 + 1];
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, CHAVE, NOME, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut tamanho))
    };
    if r.is_err() {
        return false;
    }
    let fim = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..fim]).eq_ignore_ascii_case(&comando())
}

pub fn ligar(sim: bool) -> Result<(), String> {
    let r = unsafe {
        if sim {
            let texto = HSTRING::from(comando());
            let bytes = (texto.len() + 1) * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, CHAVE, NOME, REG_SZ.0, Some(texto.as_ptr().cast()), bytes as u32)
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, CHAVE, NOME);
            // Já não existir é o que se queria.
            if r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND { return Ok(()); }
            r
        }
    };
    r.ok().map_err(|e| format!("o Windows recusou ({})", e.code()))
}

#[cfg(test)]
mod tests {
    /// Mexe no Run de verdade (e devolve como estava): só rodando de propósito.
    #[test]
    #[ignore]
    fn liga_e_desliga_no_registro() {
        let antes = super::ligado();
        super::ligar(true).unwrap();
        assert!(super::ligado(), "gravou mas não leu: {}", super::comando());
        super::ligar(false).unwrap();
        assert!(!super::ligado());
        if antes { super::ligar(true).unwrap(); }
    }

    #[test]
    fn o_comando_abre_o_supervisor_escondido() {
        let c = super::comando();
        assert!(c.starts_with('"') && c.ends_with("vitrine_shell.exe\" --login"), "{c}");
    }
}
