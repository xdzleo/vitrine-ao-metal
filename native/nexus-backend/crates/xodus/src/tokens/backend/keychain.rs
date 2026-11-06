use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::tokens::store::{TokenBackend, TokenStoreError};

// GNOME Keyring's passwordless textual format writes secrets with
// g_key_file_set_value but reads them with g_key_file_get_string. Backslash
// escapes in JSON (notably XML token attributes) can therefore be rejected or
// changed on reload. ASCII base64 avoids those escapes without changing the
// selected keyring or its security policy. This is encoding, not encryption.
const ENVELOPE: &[u8] = b"XODUS_KEYRING_BASE64_V1:";

fn encode_secret(value: &[u8]) -> Vec<u8> {
    let mut encoded = ENVELOPE.to_vec();
    encoded.extend_from_slice(STANDARD.encode(value).as_bytes());
    encoded
}

fn decode_secret(bytes: Vec<u8>) -> Result<Vec<u8>, TokenStoreError> {
    match bytes.strip_prefix(ENVELOPE) {
        Some(encoded) => STANDARD.decode(encoded).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid encoded Xodus credential",
            )
            .into()
        }),
        // Existing credentials are raw JSON. Do not rewrite or delete on reads.
        None => Ok(bytes),
    }
}

fn deletion_result(result: Result<(), keyring_core::Error>) -> Result<(), TokenStoreError> {
    match result {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub struct KeychainBackend;

/// O cofre no Windows: um arquivo por chave em `%LOCALAPPDATA%\Vitrine\xodus`,
/// criptografado pela DPAPI do Windows (só este usuário, nesta máquina, abre).
///
/// POR QUE NÃO O GERENCIADOR DE CREDENCIAIS: ele recusa segredos acima de 2.560 bytes, e o
/// registro da conta (usuário e tokens STS juntos) passa disso. Foi o que fez a primeira
/// importação falhar com "keyring-unavailable".
#[cfg(windows)]
mod arquivo {
    use std::io;
    use std::path::PathBuf;

    use sha2::{Digest, Sha256};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    pub fn pasta() -> io::Result<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("sem LOCALAPPDATA"))?;
        let pasta = PathBuf::from(base).join("Vitrine").join("xodus");
        std::fs::create_dir_all(&pasta)?;
        Ok(pasta)
    }

    /// O nome do arquivo não revela a chave.
    pub fn caminho(chave: &str) -> io::Result<PathBuf> {
        let hash = Sha256::digest(chave.as_bytes());
        let nome: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        Ok(pasta()?.join(format!("{nome}.bin")))
    }

    fn dpapi(entrada: &[u8], proteger: bool) -> io::Result<Vec<u8>> {
        let mut dado = CRYPT_INTEGER_BLOB { cbData: entrada.len() as u32, pbData: entrada.as_ptr() as *mut u8 };
        let mut saida = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe {
            if proteger {
                CryptProtectData(&mut dado, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut saida)
            } else {
                CryptUnprotectData(&mut dado, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut saida)
            }
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let bytes = unsafe { std::slice::from_raw_parts(saida.pbData, saida.cbData as usize).to_vec() };
        unsafe { LocalFree(saida.pbData as _) };
        Ok(bytes)
    }

    pub fn ler(chave: &str) -> io::Result<Option<Vec<u8>>> {
        match std::fs::read(caminho(chave)?) {
            Ok(blob) => dpapi(&blob, false).map(Some),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Grava num temporário e renomeia: nunca fica um arquivo pela metade.
    pub fn gravar(chave: &str, valor: &[u8]) -> io::Result<()> {
        let destino = caminho(chave)?;
        let temporario = destino.with_extension("parcial");
        std::fs::write(&temporario, dpapi(valor, true)?)?;
        std::fs::rename(&temporario, &destino)
    }

    pub fn apagar(chave: &str) -> io::Result<()> {
        match std::fs::remove_file(caminho(chave)?) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// A trava entre processos (a Vitrine e cada `xodus-cli`): um arquivo travado.
    pub fn trava() -> io::Result<std::fs::File> {
        let arquivo = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(pasta()?.join(".trava"))?;
        arquivo.lock()?;
        Ok(arquivo)
    }

    #[cfg(test)]
    #[test]
    fn a_dpapi_vai_e_volta() {
        let segredo = vec![7u8; 9000];
        let blob = dpapi(&segredo, true).unwrap();
        assert_ne!(blob, segredo, "o arquivo não guarda o segredo em claro");
        assert_eq!(dpapi(&blob, false).unwrap(), segredo);
    }
}

#[cfg(windows)]
impl TokenBackend for KeychainBackend {
    fn mutation_lock(&self) -> Result<Box<dyn crate::tokens::store::TokenMutationGuard + '_>, TokenStoreError> {
        Ok(Box::new(arquivo::trava()?))
    }
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, TokenStoreError> {
        Ok(arquivo::ler(key)?)
    }
    fn set(&self, key: &str, value: &[u8]) -> Result<(), TokenStoreError> {
        Ok(arquivo::gravar(key, value)?)
    }
    fn remove(&self, key: &str) -> Result<(), TokenStoreError> {
        Ok(arquivo::apagar(key)?)
    }
}

#[cfg(not(windows))]
impl TokenBackend for KeychainBackend {
    #[cfg(unix)]
    fn mutation_lock(&self) -> Result<Box<dyn crate::tokens::store::TokenMutationGuard + '_>, TokenStoreError> {
        let uid = unsafe { libc::geteuid() };
        // Stable across CLI/service environments; do not key this on TMPDIR.
        let root = std::path::PathBuf::from(format!("/tmp/xodus-nexus-credentials-{uid}"));
        Ok(Box::new(crate::tokens::transaction::lock_at(&root, std::time::Duration::from_secs(15))?))
    }
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, TokenStoreError> {
        let entry = crate::secrets::get_entry(key)?;
        match entry.get_secret() {
            Ok(bytes) => Ok(Some(decode_secret(bytes)?)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, key: &str, value: &[u8]) -> Result<(), TokenStoreError> {
        crate::secrets::get_entry(key)?.set_secret(&encode_secret(value))?;
        #[cfg(all(target_os = "linux", not(feature = "key-chain-file")))]
        crate::keyring_persistence::sync_after_write();
        Ok(())
    }

    fn remove(&self, key: &str) -> Result<(), TokenStoreError> {
        deletion_result(crate::secrets::get_entry(key)?.delete_credential())?;
        #[cfg(all(target_os = "linux", not(feature = "key-chain-file")))]
        crate::keyring_persistence::sync_after_write();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_encoding_preserves_xml_json_and_binary() {
        let xml_json = br#"{"token":"<EncryptedData Id=\"synthetic\">dummy</EncryptedData>","escapes":"a\\b\n\t\r"}"#;
        let binary: Vec<u8> = (0..=255).collect();
        for value in [
            xml_json.as_slice(),
            b"".as_slice(),
            binary.as_slice(),
            "synthetic-\u{00e9}".as_bytes(),
        ] {
            let encoded = encode_secret(value);
            assert!(encoded.starts_with(ENVELOPE));
            // No GKeyFile escapes or physical line breaks can be introduced.
            assert!(encoded.is_ascii());
            assert!(
                !encoded
                    .iter()
                    .any(|byte| matches!(byte, b'\\' | b'\n' | b'\r' | 0))
            );
            assert_eq!(decode_secret(encoded).unwrap(), value);
        }
    }

    #[test]
    fn credential_encoding_accepts_legacy_values_without_rewriting() {
        for value in [
            br#"{"username":"synthetic"}"#.as_slice(),
            b"".as_slice(),
            b"invalid legacy JSON".as_slice(),
        ] {
            // Validation of legacy JSON remains the TokenManager's job.
            assert_eq!(decode_secret(value.to_vec()).unwrap(), value);
        }
    }

    #[test]
    fn credential_encoding_rejects_malformed_envelopes_without_leaking_values() {
        for bad in [
            b"%%%synthetic-secret-never-print".as_slice(),
            b"YQ".as_slice(),
        ] {
            let mut encoded = ENVELOPE.to_vec();
            encoded.extend_from_slice(bad);
            let error = decode_secret(encoded).unwrap_err();
            assert!(matches!(error, TokenStoreError::Io(_)));
            assert!(!error.to_string().contains("synthetic-secret-never-print"));
        }
    }

    #[test]
    fn credential_deletion_is_idempotent_but_keeps_other_errors() {
        assert!(deletion_result(Ok(())).is_ok());
        assert!(deletion_result(Err(keyring_core::Error::NoEntry)).is_ok());
        assert!(matches!(
            deletion_result(Err(keyring_core::Error::Invalid(
                "synthetic".into(),
                "failure".into()
            ))),
            Err(TokenStoreError::Keychain(_))
        ));
    }
}
