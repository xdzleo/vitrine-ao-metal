//! Vitrine: prepara um jogo baixado para abrir no Windows, sem Gaming Services.
//!
//! O pacote da Microsoft entrega o executável criptografado; quem o abre normalmente é o
//! Gaming Services, com a chave da licença. O `run` do Nexus faz isso para o Wine, em
//! memória (`memfd`). Aqui o mesmo trabalho vira uma pasta: `<jogo>\.vitrine-jogar`,
//! com links físicos para todos os arquivos do jogo (não ocupa espaço) e as imagens
//! descriptografadas no lugar das criptografadas, mais o `xgameruntime.dll` aberto do
//! Nexus ao lado do executável, que o Windows carrega antes do de sistema.
//!
//! Imprime `{"exe": caminho, "dir": pasta}`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use msixvc::xvd::{SegmentFile, XvdFile};
use tokio::fs::{File, OpenOptions};
use xodus::tokens::TokenManager;

use crate::license::get_license;

pub const PASTA: &str = ".vitrine-jogar";

fn relativo(nome: &str) -> PathBuf {
    nome.trim_start_matches(['\\', '/']).split(['\\', '/']).filter(|p| !p.is_empty() && *p != "." && *p != "..").collect()
}

/// Espelha `origem` em `destino` com links físicos (cópia se o volume não deixar).
fn espelhar(origem: &Path, destino: &Path, raiz: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(destino)?;
    for entrada in std::fs::read_dir(origem)? {
        let entrada = entrada?;
        let nome = entrada.file_name();
        if raiz && nome.to_string_lossy().starts_with('.') {
            continue;
        }
        let tipo = entrada.file_type()?;
        let alvo = destino.join(&nome);
        if tipo.is_dir() {
            espelhar(&entrada.path(), &alvo, false)?;
        } else if tipo.is_file() && std::fs::hard_link(entrada.path(), &alvo).is_err() {
            std::fs::copy(entrada.path(), &alvo)?;
        }
    }
    Ok(())
}

/// O executável que o próprio jogo declara em `MicrosoftGame.Config`.
fn executavel_declarado(raiz: &Path) -> Option<String> {
    let texto = std::fs::read_to_string(raiz.join("MicrosoftGame.Config")).ok()?;
    let depois = &texto[texto.find("<Executable ")?..];
    let nome = &depois[depois.find("Name=\"")? + 6..];
    Some(nome[..nome.find('"')?].to_string())
}

pub async fn run(client: &reqwest::Client, tokens: &TokenManager, source: String, market: Option<String>, runtime: Option<String>) -> ExitCode {
    match preparar(client, tokens, Path::new(&source), market, runtime.as_deref().map(Path::new)).await {
        Ok((exe, dir)) => {
            println!("{}", serde_json::json!({ "exe": exe, "dir": dir }));
            ExitCode::SUCCESS
        }
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::FAILURE
        }
    }
}

async fn preparar(client: &reqwest::Client, tokens: &TokenManager, raiz: &Path, market: Option<String>, runtime: Option<&Path>) -> Result<(PathBuf, PathBuf), String> {
    let raiz = std::fs::canonicalize(raiz).map_err(|e| format!("pasta do jogo: {e}"))?;
    let mut pacote = OpenOptions::new().read(true).open(raiz.join(".xodus-streaming.msixvc")).await
        .map_err(|e| format!("o jogo não terminou de baixar: {e}"))?;
    let xvd = XvdFile::parse(&mut pacote).await.map_err(|e| format!("pacote: {e}"))?;
    let mut arquivos: HashMap<String, SegmentFile> = HashMap::new();
    let pacotes = xvd.parse_user_package_files(&mut pacote).await.map_err(|e| format!("pacote: {e}"))?;
    if let Some(v) = pacotes.get("SegmentMetadata.bin") {
        arquivos = xvd.parse_segment_metadata(&mut pacote, v).await.map_err(|e| format!("pacote: {e}"))?;
    }
    if arquivos.is_empty() {
        arquivos = xvd.parse_ntfs_segment_metadata(&mut pacote, false).await.map_err(|e| format!("pacote: {e}"))?;
    }
    let criptografados: Vec<(&String, &SegmentFile)> = arquivos.iter().filter(|f| f.1.keep_encrypted).collect();

    let pasta = raiz.join(PASTA);
    let _ = std::fs::remove_dir_all(&pasta);
    espelhar(&raiz, &pasta, true).map_err(|e| format!("pasta de execução: {e}"))?;

    if !criptografados.is_empty() {
        let (chave, licenca) = get_license(client, tokens, xvd.content_id().to_string(), market.unwrap_or("neutral".into()), None, false).await?;
        if licenca.content_keys.len() != 1 {
            return Err(format!("a licença trouxe {} chaves", licenca.content_keys.len()));
        }
        let Some((_, chave_do_conteudo)) = licenca.content_keys.into_iter().next() else { return Err("licença sem chave".into()) };
        let chave = chave_do_conteudo.unpack(&chave).map_err(|_| "não consegui abrir a chave da licença".to_string())?;
        for (nome, segmento) in &criptografados {
            let rel = relativo(nome);
            let mut entrada = File::open(raiz.join(&rel)).await.map_err(|e| format!("{nome}: {e}"))?;
            let destino = pasta.join(&rel);
            let _ = std::fs::remove_file(&destino);
            let mut saida = File::create(&destino).await.map_err(|e| format!("{nome}: {e}"))?;
            xvd.mount_mem_fd(&mut entrada, &mut saida, segmento, *chave, |_, _| {}).await
                .map_err(|e| format!("{nome}: não descriptografou: {e}"))?;
            use tokio::io::AsyncWriteExt;
            saida.flush().await.map_err(|e| format!("{nome}: {e}"))?;
        }
    }

    // O runtime aberto ao lado do executável (a ordem de busca de DLL do Windows começa
    // pela pasta do programa).
    let exe_rel = executavel_declarado(&raiz)
        .map(|n| relativo(&n))
        .or_else(|| criptografados.iter().map(|f| relativo(f.0)).find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))))
        .ok_or("o jogo não declara um executável")?;
    let exe = pasta.join(&exe_rel);
    if let Some(runtime) = runtime {
        let ao_lado = exe.parent().unwrap_or(&pasta).to_path_buf();
        for entrada in std::fs::read_dir(runtime).map_err(|e| format!("runtime: {e}"))?.flatten() {
            if entrada.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
                let alvo = ao_lado.join(entrada.file_name());
                let _ = std::fs::remove_file(&alvo);
                std::fs::copy(entrada.path(), &alvo).map_err(|e| format!("runtime: {e}"))?;
            }
        }
    }
    if !exe.is_file() {
        return Err(format!("o executável {} não está no pacote", exe_rel.display()));
    }
    Ok((exe, pasta))
}
