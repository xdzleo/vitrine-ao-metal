//! O que o download precisa do sistema de arquivos e que muda entre Unix e Windows.
use std::fs::{Metadata, OpenOptions};

/// Abre sem seguir link simbólico.
pub(crate) fn sem_seguir_link(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: abre o próprio link, nunca o destino dele.
        options.custom_flags(0x0020_0000)
    }
}

/// Só o dono lê e escreve. No Windows quem diz isso é a ACL herdada da pasta.
pub(crate) fn so_do_dono(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600)
    }
    #[cfg(windows)]
    {
        options
    }
}

/// Algo que muda quando o arquivo é trocado por outro com o mesmo nome. No Unix,
/// dispositivo e inode; no Windows, a data de criação do NTFS.
pub(crate) fn identidade(meta: &Metadata) -> (u64, u64) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (meta.dev(), meta.ino())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        (meta.creation_time(), 0)
    }
}

/// Quantos links aponta para o arquivo. O Windows não expõe isso de forma estável, e
/// o download nunca cria link no NTFS: um.
pub(crate) fn links(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        1
    }
}

/// O espaço que o arquivo ocupa no disco.
pub(crate) fn espaco_no_disco(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks().saturating_mul(512)
    }
    #[cfg(windows)]
    {
        meta.len().div_ceil(4096).saturating_mul(4096)
    }
}

/// O sistema de arquivos não sabe travar (volume de rede antigo, FAT).
pub(crate) fn trava_sem_suporte(error: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        error.kind() == std::io::ErrorKind::Unsupported
            || matches!(error.raw_os_error(), Some(nix::libc::EOPNOTSUPP | nix::libc::ENOSYS))
    }
    #[cfg(windows)]
    {
        // ERROR_INVALID_FUNCTION e ERROR_NOT_SUPPORTED.
        error.kind() == std::io::ErrorKind::Unsupported || matches!(error.raw_os_error(), Some(1 | 50))
    }
}

/// O jogo herda a trava: no Unix é preciso tirar o CLOEXEC; no Windows ela fica no
/// processo da Vitrine, que vive enquanto o jogo roda.
pub(crate) fn herdavel(file: &std::fs::File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let flags = rustix::io::fcntl_getfd(file)?;
        rustix::io::fcntl_setfd(file, flags - rustix::io::FdFlags::CLOEXEC)?;
    }
    #[cfg(windows)]
    {
        let _ = file;
    }
    Ok(())
}

/// Garante no disco a entrada da pasta (arquivo criado, renomeado). No Unix é abrir a
/// pasta e `fsync`; no Windows abrir uma pasta como arquivo é "acesso negado", e o NTFS
/// já registra criação e renomeação no diário dele: nada a fazer.
pub(crate) fn sincronizar_pasta(pasta: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(pasta)?.sync_all()
    }
    #[cfg(windows)]
    {
        let _ = pasta;
        Ok(())
    }
}

/// Abre um arquivo já gravado só para mandá-lo ao disco (`sync_data`/`sync_all`). No Unix
/// basta leitura; no Windows `FlushFileBuffers` exige acesso de escrita, e um handle só de
/// leitura dá "acesso negado" (os error 5), o que derrubava o download no primeiro ponto
/// de retomada.
pub(crate) fn para_sincronizar(options: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions {
    options.read(true);
    #[cfg(windows)]
    options.write(true);
    options
}
