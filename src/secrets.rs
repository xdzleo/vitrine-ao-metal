//! Current-user DPAPI, non-interactive. No machine-wide key or plaintext file.
use crate::update_store::{atomic, read_bounded, Result};
use std::path::Path;
use windows::{
    core::w,
    Win32::{Foundation::*, Security::Cryptography::*},
};
use zeroize::{Zeroize, Zeroizing};
/// O maior texto que uma credencial comum guarda.
const COMUM: usize = 16384;
/// O que o DPAPI acrescenta ao cifrar (cabeçalho, sal, HMAC: ~300 bytes) com folga. Abrir
/// com o mesmo limite de gravar recusava a credencial de 16 KB menos uns 300 bytes: gravava
/// sem erro e depois não abria, e a conta parecia desconectada.
const FOLGA_CIFRADA: usize = 4096;
fn transform(data: &[u8], protect: bool) -> Result<Zeroizing<Vec<u8>>> {
    transform_ate(data, protect, if protect { COMUM } else { COMUM + FOLGA_CIFRADA })
}
fn transform_ate(data: &[u8], protect: bool, limite: usize) -> Result<Zeroizing<Vec<u8>>> {
    if data.is_empty() || data.len() > limite {
        return Err("Credencial inválida".into());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let result = if protect {
            CryptProtectData(
                &input,
                w!("Vitrine credentials"),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        result
            .map_err(|_| "O Windows não conseguiu proteger ou abrir esta credencial".to_owned())?;
        let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        let _ = LocalFree(HLOCAL(output.pbData.cast()));
        Ok(copy)
    }
}
pub fn save(path: &Path, token: &str) -> Result<()> {
    let token = token.trim();
    if token.len() < 10
        || token.len() > 256
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("Chave GitHub inválida".into());
    }
    let data = transform(token.as_bytes(), true)?;
    std::fs::create_dir_all(path.parent().ok_or("Destino inválido")?).map_err(|e| e.to_string())?;
    atomic(path, &data)
}
pub fn load(path: &Path) -> Result<Zeroizing<String>> {
    if !path.exists() {
        return Ok(Zeroizing::new(String::new()));
    }
    let data = transform(&read_bounded(path, (COMUM + FOLGA_CIFRADA) as u64)?, false)?;
    Ok(Zeroizing::new(
        String::from_utf8(data.to_vec()).map_err(|_| "Credencial inválida")?,
    ))
}
/// Account bundles use the same per-user protection, without GitHub token syntax.
pub fn save_account(path:&Path,json:&str)->Result<()> {
    let data=transform(json.as_bytes(),true)?;
    std::fs::create_dir_all(path.parent().ok_or("Destino inválido")?).map_err(|e|e.to_string())?;
    atomic(path,&data)
}
/// Um arquivo grande (o histórico de conversas do WhatsApp), com a mesma proteção
/// por usuário. Até 64 MB: a credencial comum para em 16 KB de propósito.
const GRANDE: usize = 64 << 20;
pub fn save_large(path: &Path, bytes: &[u8]) -> Result<()> {
    let data = transform_ate(bytes, true, GRANDE)?;
    std::fs::create_dir_all(path.parent().ok_or("Destino inválido")?).map_err(|e| e.to_string())?;
    atomic(path, &data)
}
pub fn load_large(path: &Path) -> Result<Zeroizing<Vec<u8>>> {
    if !path.exists() {
        return Ok(Zeroizing::new(Vec::new()));
    }
    transform_ate(&read_bounded(path, (GRANDE + FOLGA_CIFRADA) as u64)?, false, GRANDE + FOLGA_CIFRADA)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_user_roundtrip_and_corruption() {
        let secret = b"test-only-credential";
        let encrypted = transform(secret, true).unwrap();
        assert!(!encrypted.windows(secret.len()).any(|w| w == secret));
        assert_eq!(transform(&encrypted, false).unwrap().as_slice(), secret);
        let mut broken = encrypted.to_vec();
        let last = broken.len() - 1;
        broken[last] ^= 1;
        assert!(transform(&broken, false).is_err());
    }
    /// A maior credencial que grava também abre.
    #[test]
    fn a_maior_credencial_que_grava_tambem_abre() {
        let dir = std::env::temp_dir().join(format!("vitrine-secrets-{}", std::process::id()));
        let arquivo = dir.join("conta.dpapi");
        let json = "x".repeat(COMUM);
        save_account(&arquivo, &json).unwrap();
        assert!(std::fs::metadata(&arquivo).unwrap().len() as usize > COMUM);
        assert_eq!(load(&arquivo).unwrap().as_str(), json);
        assert!(save_account(&arquivo, &"x".repeat(COMUM + 1)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
