//! Current-user DPAPI, non-interactive. No machine-wide key or plaintext file.
use crate::update_store::{atomic, read_bounded, Result};
use std::path::Path;
use windows::{
    core::w,
    Win32::{Foundation::*, Security::Cryptography::*},
};
use zeroize::{Zeroize, Zeroizing};
fn transform(data: &[u8], protect: bool) -> Result<Zeroizing<Vec<u8>>> {
    transform_ate(data, protect, 16384)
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
    let data = transform(&read_bounded(path, 16384)?, false)?;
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
    transform_ate(&read_bounded(path, GRANDE as u64 + 4096)?, false, GRANDE + 4096)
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
}
