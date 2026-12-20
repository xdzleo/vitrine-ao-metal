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

/// O executável que o próprio jogo declara em `MicrosoftGame.Config`: o `Name` do primeiro
/// `<Executable>` de PC (sem `TargetDeviceFamily`, ou com "PC"); sem nenhum de PC, o primeiro.
fn executavel_declarado(raiz: &Path) -> Option<String> {
    executavel_no_config(&std::fs::read_to_string(raiz.join("MicrosoftGame.Config")).ok()?)
}

/// Cada editora escreve o XML de um jeito: o `Name` pode vir na linha de baixo
/// (`<Executable\n      Name="METAL SLUG.exe"`, o do METAL SLUG), depois de outros atributos,
/// ou depois de um `OverrideDisplayName="`, que também termina em `Name="`. Procurar
/// `<Executable ` com espaço e o primeiro `Name="` do arquivo errava os três casos, e o jogo
/// abria um `.exe` qualquer do pacote. Comentários não contam.
fn executavel_no_config(texto: &str) -> Option<String> {
    let mut limpo = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find("<!--") {
        limpo.push_str(&resto[..i]);
        resto = resto[i..].find("-->").map_or("", |f| &resto[i + f + 3..]);
    }
    limpo.push_str(resto);
    // O valor de um atributo pelo nome inteiro (com espaço antes), entre aspas simples ou duplas.
    let atributo = |elemento: &str, nome: &str| -> Option<String> {
        let mut de = 0;
        while let Some(i) = elemento[de..].find(nome).map(|i| de + i) {
            de = i + nome.len();
            if !elemento[..i].ends_with(|c: char| c.is_ascii_whitespace()) {
                continue;
            }
            let Some(valor) = elemento[de..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
            let aspa = valor.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let valor = &valor[1..];
            return valor.find(aspa).map(|f| valor[..f].to_string());
        }
        None
    };
    let mut primeiro = None;
    let mut resto = limpo.as_str();
    while let Some(i) = resto.find("<Executable") {
        resto = &resto[i + "<Executable".len()..];
        // `<ExecutableList>` não é um executável.
        if !resto.starts_with(|c: char| c.is_ascii_whitespace()) {
            continue;
        }
        let elemento = &resto[..resto.find('>').unwrap_or(resto.len())];
        let Some(nome) = atributo(elemento, "Name").filter(|n| !n.trim().is_empty()) else { continue };
        if atributo(elemento, "TargetDeviceFamily").is_none_or(|f| f.eq_ignore_ascii_case("PC")) {
            return Some(nome);
        }
        primeiro.get_or_insert(nome);
    }
    primeiro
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
    // Sem declaração, um `.exe` criptografado; o mais perto da raiz e, no empate, pelo nome
    // (a ordem do HashMap muda a cada execução, e o jogo abria ora um, ora outro).
    let exe_rel = executavel_declarado(&raiz)
        .map(|n| relativo(&n))
        .or_else(|| criptografados.iter().map(|f| relativo(f.0))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
            .min_by_key(|p| (p.components().count(), p.clone())))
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

#[cfg(test)]
mod testes_do_executavel {
    use super::executavel_no_config as exe;

    #[test]
    fn o_name_na_linha_de_baixo_como_no_metal_slug() {
        let t = "<Game>\n  <ExecutableList>\n    <Executable\n      Name=\"METAL SLUG.exe\"\n      OverrideDisplayName=\"ms-resource:ApplicationDisplayName\"\n      TargetDeviceFamily=\"PC\" />\n  </ExecutableList>\n</Game>";
        assert_eq!(exe(t).as_deref(), Some("METAL SLUG.exe"));
    }

    #[test]
    fn com_tabulacao_e_subpasta_como_no_gears_5() {
        let t = "\t<ExecutableList>\n        <Executable Name=\"GearGame\\Binaries\\WinStore\\Gears5_EAC.exe\"\n                    Id=\"GearGameShippingInternal\"\n\t\t\t\t\tIsDevOnly=\"false\"\n\t\t\t\t\tOverrideDisplayName=\"Gears 5\" />\n    </ExecutableList>";
        assert_eq!(exe(t).as_deref(), Some("GearGame\\Binaries\\WinStore\\Gears5_EAC.exe"));
    }

    #[test]
    fn o_nome_de_exibicao_antes_do_name_nao_engana() {
        let t = r#"<ExecutableList><Executable OverrideDisplayName="Jogo Bonito" Name="Jogo.exe" Id="Game" /></ExecutableList>"#;
        assert_eq!(exe(t).as_deref(), Some("Jogo.exe"));
    }

    #[test]
    fn o_de_pc_ganha_do_de_console_e_sem_pc_vale_o_primeiro() {
        let t = r#"<ExecutableList><Executable Name="x_scarlett.exe" TargetDeviceFamily="Scarlett" /><Executable Name="x_pc.exe" TargetDeviceFamily="PC" /></ExecutableList>"#;
        assert_eq!(exe(t).as_deref(), Some("x_pc.exe"));
        let t = r#"<ExecutableList><Executable Name="a.exe" TargetDeviceFamily="XboxOne" /><Executable Name="b.exe" TargetDeviceFamily="Scarlett" /></ExecutableList>"#;
        assert_eq!(exe(t).as_deref(), Some("a.exe"));
        // Sem TargetDeviceFamily é de PC.
        let t = r#"<Executable Name="c.exe" TargetDeviceFamily="Scarlett" /><Executable Name="d.exe" />"#;
        assert_eq!(exe(t).as_deref(), Some("d.exe"));
    }

    #[test]
    fn comentario_lista_vazia_e_aspas_simples() {
        let t = "<!-- <Executable Name=\"velho.exe\" /> --><ExecutableList><Executable Name='novo.exe' /></ExecutableList>";
        assert_eq!(exe(t).as_deref(), Some("novo.exe"));
        assert_eq!(exe("<Game><ExecutableList></ExecutableList></Game>"), None);
        assert_eq!(exe("<Game><Executable Id=\"semnome\" /></Game>"), None);
        assert_eq!(exe("<!-- nunca fecha <Executable Name=\"x.exe\" />"), None);
        assert_eq!(exe(""), None);
    }
}
