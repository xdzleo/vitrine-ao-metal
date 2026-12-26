//! Explicit GitHub release checks, bounded downloads, verified dashboard packages.
//! This worker stays asleep until a controller action requests work.
use crate::update_store::{self as store, Result};
use serde::Deserialize;
use std::{
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Check,
    Download,
    Apply,
    Rollback,
    Token,
    Forget,
}
impl Work {
    pub fn restart(self) -> bool {
        matches!(self, Self::Apply | Self::Rollback)
    }
}
#[derive(Clone, Deserialize)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
    digest: Option<String>,
    /// O endereço público, quando a versão veio da página e não da API.
    #[serde(skip)]
    url: Option<String>,
}
#[derive(Clone, Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Default)]
pub struct Client {
    release: Option<Release>,
    staged: Option<String>,
}
// PELO NÚMERO, E NÃO PELO NOME: o repositório pode mudar de nome, e aqui nenhum redirecionamento
// é seguido. As versões até a 3.1 usam o nome antigo.
const REPO: &str = "https://api.github.com/repositories/1359456543";
const REPO_PUBLICO: &str = "xdzleo/matrix";
/// A mesma consulta pela página pública, para quando a cota da API acabou: ela é da internet
/// inteira da casa. O SHA-256 do pacote vem dela, e o download é conferido igual.
async fn da_pagina() -> Option<Release> {
    let c = reqwest::Client::builder().user_agent("Vitrine-Updater").connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(30)).build().ok()?;
    let v = crate::github::ultima_da_pagina(&c, REPO_PUBLICO).await?;
    let mut release = Release { tag_name: v["tag_name"].as_str()?.into(), draft: false, prerelease: false, assets: Vec::new() };
    for a in v["assets"].as_array()?.iter().filter(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-Dashboard.zip"))) {
        let (url, digest) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?);
        let cabeca = c.head(url).header("Accept-Encoding", "identity").send().await.ok()?.error_for_status().ok()?;
        release.assets.push(Asset {
            // Só dá nome ao arquivo guardado: o começo da soma serve.
            id: u64::from_str_radix(digest.strip_prefix("sha256:")?.get(..15)?, 16).ok()?,
            name: a["name"].as_str()?.into(),
            size: cabeca.headers().get(reqwest::header::CONTENT_LENGTH)?.to_str().ok()?.parse().ok()?,
            digest: Some(digest.into()),
            url: Some(url.into()),
        });
    }
    Some(release)
}
fn credential() -> PathBuf {
    // Segredo da conta: fica sempre na pasta do usuário, nunca em Program Files.
    store::user_root().join("github.dpapi")
}
fn supervisor_version() -> Result<String> {
    let path = store::installed_root().join("BUILD.json");
    let m: serde_json::Value =
        serde_json::from_slice(&store::read_bounded(&path, 262144)?).map_err(|e| e.to_string())?;
    let v = m["version"].as_str().ok_or("Instalação sem versão")?;
    store::version(v)?;
    Ok(v.into())
}
impl Client {
    pub fn snapshot(&self, message: Option<String>) -> crate::system_panel::Snapshot {
        use crate::system_panel::{Action, Page, Row, Snapshot};
        let state = store::load(&store::root());
        let active = state.as_ref().ok().is_some_and(|s| s.active.is_some());
        let token = credential().exists();
        let mut rows = Vec::new();
        for (key, label, detail, work, enabled) in [
            (
                "check",
                "Buscar atualização".into(),
                "Verificar a última versão publicada".into(),
                Work::Check,
                true,
            ),
            (
                "token",
                if token {
                    "Substituir chave do GitHub"
                } else {
                    "Adicionar chave do GitHub"
                }
                .into(),
                "Repositório privado · token com Contents: leitura · protegido nesta conta".into(),
                Work::Token,
                true,
            ),
            (
                "download",
                "Baixar nova versão".into(),
                self.release
                    .as_ref()
                    .map_or("Busque uma atualização primeiro".into(), |r| {
                        r.tag_name.clone()
                    }),
                Work::Download,
                self.release.is_some(),
            ),
            (
                "apply",
                "Reiniciar e aplicar".into(),
                self.staged
                    .as_ref()
                    .map_or("Baixe e verifique a versão primeiro".into(), |_| {
                        "A instalação original será preservada".into()
                    }),
                Work::Apply,
                self.staged.is_some(),
            ),
            (
                "rollback",
                "Voltar à versão anterior".into(),
                "Reinicia somente o painel; mantém biblioteca e contas".into(),
                Work::Rollback,
                active,
            ),
            (
                "forget",
                "Remover chave do GitHub".into(),
                "Apaga a credencial salva neste computador".into(),
                Work::Forget,
                token,
            ),
        ] {
            rows.push(Row {
                key: key.into(),
                label,
                detail,
                action: Action::Update(work),
                enabled,
            });
        }
        Snapshot {
            page: Page::Updates,
            rows,
            message: message.unwrap_or_else(|| match state {
                Ok(s) => format!(
                    "Matrix {} · {}",
                    env!("CARGO_PKG_VERSION"),
                    if s.note.is_empty() {
                        "Atualização manual pelo controle"
                    } else {
                        &s.note
                    }
                ),
                Err(_) => {
                    "Registro de atualização indisponível; instalação original preservada".into()
                }
            }),
            ..Default::default()
        }
    }
    pub fn token(&self, token: &str) -> Result<()> {
        crate::secrets::save(&credential(), token)
    }
    pub fn run(&mut self, work: Work, progress: impl Fn(String)) -> Result<bool> {
        match work {
            Work::Apply => {
                if !store::can_run_slots() {
                    return Err("Abra o Matrix sem Executar como administrador para aplicar uma atualização pelo menu.".into());
                }
                store::activate(
                    &store::root(),
                    self.staged.as_deref().ok_or("Nenhuma versão preparada")?,
                )?;
                Ok(true)
            }
            Work::Rollback => {
                store::rollback(&store::root())?;
                Ok(true)
            }
            Work::Forget => {
                if credential().exists() {
                    std::fs::remove_file(credential()).map_err(|e| e.to_string())?;
                }
                Ok(false)
            }
            Work::Token => Ok(false),
            Work::Check | Work::Download => {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?;
                rt.block_on(self.network(work, progress))?;
                Ok(false)
            }
        }
    }
    async fn network(&mut self, work: Work, progress: impl Fn(String)) -> Result<()> {
        // No redirect inherits credentials. Fetch signed storage URLs in a new request.
        let client = reqwest::Client::builder()
            .user_agent("Vitrine-Updater")
            .redirect(reqwest::redirect::Policy::none())
            .no_gzip()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "Não foi possível iniciar a rede")?;
        let token = crate::secrets::load(&credential())?;
        let request = |url: String, accept: &str| {
            let mut r = client
                .get(url)
                .header("Accept", accept)
                .header("X-GitHub-Api-Version", "2022-11-28");
            if !token.is_empty() {
                r = r.bearer_auth(token.as_str());
            }
            r
        };
        if work == Work::Check {
            self.release = None;
            self.staged = None;
            let mut response = request(
                format!("{REPO}/releases/latest"),
                "application/vnd.github+json",
            )
            .send()
            .await
            .map_err(|_| "Não foi possível consultar o GitHub")?;
            let sem_cota = matches!(response.status().as_u16(), 403 | 429);
            let release: Release = if let Some(r) = if sem_cota { da_pagina().await } else { None } {
                r
            } else {
                check_status(response.status())?;
                let mut bytes = Vec::new();
                while let Some(chunk) = response
                    .chunk()
                    .await
                    .map_err(|_| "Consulta interrompida")?
                {
                    if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                        return Err("Resposta do GitHub grande demais".into());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                serde_json::from_slice(&bytes).map_err(|_| "Resposta de versão inválida")?
            };
            let version = release
                .tag_name
                .strip_prefix('v')
                .ok_or("Tag de versão inválida")?;
            if release.draft || release.prerelease {
                return Err("Nenhuma versão estável disponível".into());
            }
            if store::version(version)? <= store::version(env!("CARGO_PKG_VERSION"))? {
                progress("Você já está na versão mais recente".into());
                return Ok(());
            }
            package(&release)?;
            progress(format!("{} disponível para download", release.tag_name));
            self.release = Some(release);
            return Ok(());
        }
        let release = self
            .release
            .as_ref()
            .ok_or("Busque uma atualização primeiro")?
            .clone();
        let asset = package(&release)?.clone();
        let digest = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .ok_or("O GitHub não forneceu a verificação do pacote")?;
        if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Verificação do pacote inválida".into());
        }
        let root = store::root();
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        // Immutable asset id prevents path injection from a remote filename.
        let file = root.join(format!("asset-{}.zip", asset.id));
        if !file.is_file() || store::sha256(&file)? != digest.to_ascii_lowercase() {
            // Pelo endereço público, a chave da conta não vai junto.
            let pedido = match &asset.url {
                Some(url) => client.get(url).header("Accept-Encoding", "identity"),
                None => request(
                    format!("{REPO}/releases/assets/{}", asset.id),
                    "application/octet-stream",
                ),
            };
            let mut response = pedido
            .send()
            .await
            .map_err(|_| "Não foi possível baixar o pacote")?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|h| h.to_str().ok())
                    .ok_or("Redirecionamento inválido")?;
                let url =
                    reqwest::Url::parse(location).map_err(|_| "Destino de download inválido")?;
                if !download_host(&url) {
                    return Err("O GitHub indicou um destino de download não permitido".into());
                }
                response = client
                    .get(url)
                    .header("Accept-Encoding", "identity")
                    .send()
                    .await
                    .map_err(|_| "Não foi possível abrir o pacote")?;
            }
            check_status(response.status())?;
            if response.content_length().is_some_and(|n| n != asset.size) {
                return Err("Tamanho de download inesperado".into());
            }
            let temp = file.with_extension("partial");
            let result: Result<()> = async {
                let mut f = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
                let mut total = 0u64;
                let mut at = Instant::now();
                let deadline = Instant::now() + Duration::from_secs(20 * 60);
                while let Some(chunk) = response
                    .chunk()
                    .await
                    .map_err(|_| "Download interrompido; tente novamente")?
                {
                    total = total
                        .checked_add(chunk.len() as u64)
                        .ok_or("Pacote grande demais")?;
                    if total > asset.size || Instant::now() > deadline {
                        return Err("Download excedeu o tamanho ou tempo permitido".into());
                    }
                    f.write_all(&chunk).map_err(|_| {
                        "Não foi possível salvar o pacote. Verifique o espaço livre"
                    })?;
                    if at.elapsed() >= Duration::from_millis(250) {
                        progress(format!(
                            "Baixando atualização · {}%",
                            total * 100 / asset.size
                        ));
                        at = Instant::now();
                    }
                }
                f.sync_all().map_err(|e| e.to_string())?;
                drop(f);
                if total != asset.size || store::sha256(&temp)? != digest.to_ascii_lowercase() {
                    return Err("Download incompleto ou verificação SHA-256 incorreta".into());
                }
                std::fs::rename(&temp, &file).map_err(|e| e.to_string())?;
                Ok(())
            }
            .await;
            if result.is_err() {
                let _ = std::fs::remove_file(&temp);
            }
            result?;
        }
        progress("Verificando arquivos e preparando a nova versão…".into());
        let slot = store::stage(&root, &file, digest, &supervisor_version()?)?;
        /* O PACOTE JÁ VIROU A PASTA DA VERSÃO (conferida arquivo por arquivo): o zip, de
         * centenas de MB, ficava para sempre, um a cada atualização. Os de antes também saem. */
        if let Ok(itens) = std::fs::read_dir(&root) {
            for item in itens.flatten() {
                let nome = item.file_name().to_string_lossy().into_owned();
                let do_pacote = nome.strip_prefix("asset-").and_then(|n| n.strip_suffix(".zip")).is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
                if do_pacote && item.file_type().is_ok_and(|t| t.is_file()) {
                    let _ = std::fs::remove_file(item.path());
                }
            }
        }
        let m = store::manifest(&root, &slot)?;
        if release.tag_name != format!("v{}", m.version) {
            return Err("A versão do pacote difere da versão publicada".into());
        }
        self.staged = Some(slot);
        progress("Atualização verificada. Selecione Reiniciar e aplicar.".into());
        Ok(())
    }
}
fn package(release: &Release) -> Result<&Asset> {
    let version = release.tag_name.strip_prefix('v').ok_or("Tag inválida")?;
    store::version(version)?;
    let name = format!("Vitrine-{version}-Dashboard.zip");
    let found: Vec<_> = release.assets.iter().filter(|a| a.name == name).collect();
    if found.len() != 1 {
        return Err(
            "Esta versão exige o Setup; pacote de atualização do painel ainda não publicado".into(),
        );
    }
    let a = found[0];
    if a.size == 0 || a.size > store::MAX_PACKAGE || a.id == 0 {
        return Err("Pacote de atualização inválido".into());
    }
    Ok(a)
}
fn download_host(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some(
                "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
                    | "github-releases.githubusercontent.com"
            )
        )
}
fn check_status(status: reqwest::StatusCode) -> Result<()> {
    if status.is_success() {
        Ok(())
    } else {
        Err(match status.as_u16(){
        401=>"Chave GitHub expirada ou inválida. Substitua em Atualizações.",
        403|429=>"O GitHub limitou o acesso ou recusou a permissão. Tente mais tarde.",
        404=>"Release indisponível. Para este repositório privado, adicione uma chave com Contents: leitura.",
        _=>"O GitHub não conseguiu concluir o pedido.",
    }.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Maintainer-only integration against an uploaded release asset. Credentials
    /// come from a short-lived test environment, never developer app preferences.
    #[test]
    #[ignore = "requires an uploaded private release and an isolated QA profile"]
    fn private_package_download() {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("isolated LOCALAPPDATA"));
        let sandbox = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("artifacts/VitrineUpdateQA")
            .canonicalize()
            .unwrap();
        assert!(local.canonicalize().unwrap().starts_with(&sandbox));
        let secret = zeroize::Zeroizing::new(
            std::env::var("VITRINE_UPDATE_QA_TOKEN").expect("temporary credential"),
        );
        let id = std::env::var("VITRINE_UPDATE_QA_RELEASE")
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let path = credential();
        assert!(!path.exists());
        struct Remove(std::path::PathBuf);
        impl Drop for Remove {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        crate::secrets::save(&path, &secret).unwrap();
        let _remove = Remove(path);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let release: Release = rt.block_on(async {
            let response = reqwest::Client::new()
                .get(format!("{REPO}/releases/{id}"))
                .header("User-Agent", "Vitrine-package-QA")
                .bearer_auth(secret.as_str())
                .send()
                .await
                .unwrap();
            assert!(response.status().is_success());
            serde_json::from_slice(&response.bytes().await.unwrap()).unwrap()
        });
        let mut client = Client {
            release: Some(release),
            staged: None,
        };
        client.run(Work::Download, |_| {}).unwrap();
        let slot = client.staged.unwrap();
        store::verify_slot(&store::root(), &slot).unwrap();
        let m = store::manifest(&store::root(), &slot).unwrap();
        assert_eq!(m.version, env!("CARGO_PKG_VERSION"));
        assert!(store::load(&store::root()).unwrap().active.is_none());
        std::fs::write(
            local.join("package-result.json"),
            serde_json::json!({
                "release_id":id,"version":m.version,"verified_files":m.files.len(),
                "private_download_verified":true,"activated":false
            })
            .to_string(),
        )
        .unwrap();
    }
    #[test]
    fn redirects_never_allow_unrelated_hosts_or_cleartext() {
        for url in [
            "http://release-assets.githubusercontent.com/x",
            "https://github.com.evil.invalid/x",
            "https://api.github.com/x",
            "https://user@objects.githubusercontent.com/x",
            "https://objects.githubusercontent.com:8443/x",
        ] {
            assert!(!download_host(&reqwest::Url::parse(url).unwrap()));
        }
        assert!(download_host(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/x?sig=123").unwrap()
        ));
    }
    #[test]
    fn missing_and_oversized_assets_are_rejected() {
        let mut r = Release {
            tag_name: "v1.8.0".into(),
            draft: false,
            prerelease: false,
            assets: vec![],
        };
        assert!(package(&r).is_err());
        r.assets.push(Asset {
            id: 1,
            name: "Vitrine-1.8.0-Dashboard.zip".into(),
            size: store::MAX_PACKAGE + 1,
            digest: None,
            url: None,
        });
        assert!(package(&r).is_err());
        r.assets[0].size = 10;
        assert!(package(&r).is_ok());
    }
    /// Com a rede: a versão publicada, pela página, com o pacote que a API também mostra.
    #[test]
    #[ignore = "consulta o GitHub"]
    fn a_pagina_serve_quando_a_cota_acaba() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let r = rt.block_on(da_pagina()).unwrap();
        let a = package(&r).unwrap();
        println!("{} {} {} {:?}", r.tag_name, a.name, a.size, a.digest);
        assert!(a.size > 50_000_000 && a.url.is_some());
    }
}
