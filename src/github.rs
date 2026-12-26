//! As versões publicadas de um projeto do GitHub, sem depender da cota da API.
//!
//! A API aceita 60 consultas por hora POR ENDEREÇO DE INTERNET, somando todos os PCs da casa (e,
//! num provedor com CGNAT, os vizinhos). Só o catálogo de recompilações tem quase cem projetos:
//! quem o abria ficava sem baixar emulador na hora seguinte. As páginas públicas não têm essa
//! cota e dizem o mesmo; a API fica de reserva, para quando elas não responderem.
//!
//! O que sai daqui tem o formato da API: `tag_name` e `assets` (`name`, `browser_download_url`,
//! `updated_at`, `digest`).
use serde_json::{json, Value};

const PAGINA: &str = "https://github.com";
const API: &str = "https://api.github.com/repos";

/// A última versão estável, com os arquivos dela.
pub async fn ultima(c: &reqwest::Client, repo: &str) -> Result<Value, String> {
    match ultima_da_pagina(c, repo).await {
        Some(v) => Ok(v),
        None => da_api(c, &format!("{repo}/releases/latest")).await,
    }
}

/// `ultima` para quem não está num executor assíncrono. Fala com a rede: nunca na thread que desenha.
pub fn ultima_ja(repo: &str) -> Result<Value, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let c = reqwest::Client::builder().user_agent("Matrix").connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(30)).build().map_err(|e| e.to_string())?;
    rt.block_on(ultima(&c, repo))
}

/// Uma versão pela etiqueta dela.
pub async fn da_tag(c: &reqwest::Client, repo: &str, tag: &str) -> Result<Value, String> {
    let tag = crate::conquistas_extra::percent(tag);
    if let Some(v) = arquivos(c, repo, &tag).await.filter(|v| v["assets"].as_array().is_some_and(|a| !a.is_empty())) {
        return Ok(v);
    }
    da_api(c, &format!("{repo}/releases/tags/{tag}")).await
}

/// As etiquetas das últimas versões, da mais nova para a mais velha (as de teste entram).
pub async fn etiquetas(c: &reqwest::Client, repo: &str) -> Result<Vec<String>, String> {
    if let Some(feed) = texto(c, &format!("{PAGINA}/{repo}/releases.atom")).await.filter(|t| t.contains("<feed")) {
        return Ok(etiquetas_do_feed(&feed));
    }
    let lista = da_api(c, &format!("{repo}/releases?per_page=5")).await?;
    Ok(lista.as_array().into_iter().flatten().filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(|r| r["tag_name"].as_str().map(str::to_string)).collect())
}

/// A reserva: gasta a cota.
async fn da_api(c: &reqwest::Client, caminho: &str) -> Result<Value, String> {
    let r = c.get(format!("{API}/{caminho}")).header("accept", "application/vnd.github+json").send().await.map_err(|e| format!("sem conexão com o GitHub: {e}"))?;
    match r.status().as_u16() {
        200..=299 => serde_json::from_slice(&r.bytes().await.map_err(|e| e.to_string())?).map_err(|_| "resposta inesperada do GitHub".into()),
        403 | 429 => Err("o GitHub limitou as consultas desta internet; tente de novo em alguns minutos".into()),
        n => Err(format!("o GitHub respondeu {n}")),
    }
}

async fn texto(c: &reqwest::Client, url: &str) -> Option<String> {
    c.get(url).send().await.ok()?.error_for_status().ok()?.text().await.ok()
}

/// Só pela página pública. `None`: não respondeu, ou o projeto não tem versão com arquivos.
pub async fn ultima_da_pagina(c: &reqwest::Client, repo: &str) -> Option<Value> {
    // `latest` leva à página da versão: o endereço final diz a etiqueta (e o nome atual do projeto).
    let r = c.head(format!("{PAGINA}/{repo}/releases/latest")).send().await.ok()?.error_for_status().ok()?;
    let (repo, tag) = versao_do_endereco(r.url().as_str())?;
    arquivos(c, &repo, &tag).await.filter(|v| v["assets"].as_array().is_some_and(|a| !a.is_empty()))
}

/// Os arquivos de uma versão. `tag` vem como está no endereço.
async fn arquivos(c: &reqwest::Client, repo: &str, tag: &str) -> Option<Value> {
    let html = texto(c, &format!("{PAGINA}/{repo}/releases/expanded_assets/{tag}")).await?;
    Some(json!({ "tag_name": crate::download::sem_porcento(tag), "assets": arquivos_da_pagina(&html) }))
}

fn versao_do_endereco(url: &str) -> Option<(String, String)> {
    let (repo, tag) = url.strip_prefix(PAGINA)?.strip_prefix('/')?.split_once("/releases/tag/")?;
    let tag = tag.split(['?', '#']).next()?;
    (!tag.is_empty() && repo.split('/').count() == 2).then(|| (repo.to_string(), tag.to_string()))
}

fn sem_entidades(s: &str) -> String {
    s.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn etiquetas_do_feed(feed: &str) -> Vec<String> {
    feed.split("<entry>").skip(1).filter_map(|e| {
        let tag = e.split("/releases/tag/").nth(1)?.split('"').next()?;
        Some(crate::download::sem_porcento(&sem_entidades(tag))).filter(|t| !t.is_empty())
    }).collect()
}

fn arquivos_da_pagina(html: &str) -> Vec<Value> {
    html.split("<li ").skip(1).filter_map(|item| {
        let caminho = item.split("href=\"").skip(1).filter_map(|h| h.split('"').next()).find(|h| h.starts_with('/') && h.contains("/releases/download/"))?;
        let caminho = sem_entidades(caminho);
        let nome = crate::download::sem_porcento(caminho.rsplit('/').next()?);
        let soma = item.split("sha256:").skip(1).filter_map(|s| s.get(..64)).find(|s| s.bytes().all(|b| b.is_ascii_hexdigit()));
        let data = item.split("datetime=\"").nth(1).and_then(|d| d.split('"').next()).unwrap_or_default();
        Some(json!({
            "name": nome,
            "browser_download_url": format!("{PAGINA}{caminho}"),
            "updated_at": data,
            "digest": soma.map(|s| format!("sha256:{s}")),
        }))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pagina_vira_o_formato_da_api() {
        let soma = "7dfc829ca199".repeat(6)[..64].to_string();
        let html = format!(r##"<ul><li class="x"><a href="/o/r/releases/download/v1%2B2/Jogo%20A&amp;B.zip"><span>Jogo</span></a>
            <span>sha256:{soma}</span><relative-time datetime="2026-12-26T03:04:07Z"></relative-time></li>
            <li class="x"><a href="/o/r/releases/download/v1%2B2/velho.7z">velho</a></li>
            <li class="x"><a href="/o/r/archive/refs/tags/v1.zip">Source code</a></li></ul>"##);
        let a = arquivos_da_pagina(&html);
        assert_eq!(a.len(), 2, "o código-fonte não é um pacote");
        assert_eq!(a[0]["name"], "Jogo A&B.zip");
        assert_eq!(a[0]["browser_download_url"], "https://github.com/o/r/releases/download/v1%2B2/Jogo%20A&B.zip");
        assert_eq!(a[0]["digest"], format!("sha256:{soma}"));
        assert_eq!(a[0]["updated_at"], "2026-12-26T03:04:07Z");
        assert!(a[1]["digest"].is_null());
    }

    #[test]
    fn a_etiqueta_sai_do_endereco_e_do_feed() {
        assert_eq!(versao_do_endereco("https://github.com/PCSX2/pcsx2/releases/tag/v2.8.2"), Some(("PCSX2/pcsx2".into(), "v2.8.2".into())));
        assert_eq!(versao_do_endereco("https://github.com/a/b/releases"), None, "projeto sem versão nenhuma");
        assert_eq!(versao_do_endereco("https://outro.com/a/b/releases/tag/v1"), None);
        let feed = r#"<feed><link href="https://github.com/a/b/releases"/><entry><link href="https://github.com/a/b/releases/tag/v2%2B1"/></entry><entry><link href="https://github.com/a/b/releases/tag/v1"/></entry></feed>"#;
        assert_eq!(etiquetas_do_feed(feed), ["v2+1", "v1"]);
    }

    /// Com a rede: as páginas de verdade, sem nenhuma consulta à API.
    #[test]
    #[ignore = "consulta o GitHub"]
    fn paginas_de_verdade() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let c = reqwest::Client::builder().user_agent("Matrix").build().unwrap();
        rt.block_on(async {
            for repo in ["stenzek/duckstation", "PCSX2/pcsx2", "RPCS3/rpcs3-binaries-win", "xenia-canary/xenia-canary-releases", "zortos293/Lichii", "ghostinthecamera/GITC-Uplift"] {
                let v = ultima_da_pagina(&c, repo).await.unwrap();
                println!("{repo} {} {} arquivos", v["tag_name"], v["assets"].as_array().unwrap().len());
                assert!(v["assets"].as_array().unwrap().iter().all(|a| a["digest"].is_string() && a["updated_at"] != ""));
            }
            let t = etiquetas(&c, "HarbourMasters/Shipwright").await.unwrap();
            println!("{t:?} {}", arquivos(&c, "HarbourMasters/Shipwright", &t[0]).await.unwrap());
        });
    }
}
