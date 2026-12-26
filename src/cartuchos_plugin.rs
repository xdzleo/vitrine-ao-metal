//! A Steam, o Millennium e o plugin Steam Cartridges: o que há neste PC, e instalar ou
//! atualizar o plugin quando a pessoa pede.
//!
//! O MILLENNIUM NÃO É INSTALADO DAQUI. A forma oficial no Windows é um instalador interativo,
//! que modifica o cliente da Steam e tem o próprio desinstalador: o Matrix abre a página
//! oficial, e a pessoa decide lá.
//!
//! O PLUGIN vem da versão publicada no GitHub do autor (`gunCannoli/steam-cartridges`, licença
//! MIT), só com o SHA-256 que o GitHub publica conferido. A pasta nova é montada inteira ao
//! lado e trocada de uma vez; a velha volta se algo der errado. Os dados da pessoa não ficam
//! nela (estão em `millennium/config/steam-cartridges`), então atualizar não perde nada.

use serde_json::Value;
use std::path::{Path, PathBuf};

const REPO: &str = "gunCannoli/steam-cartridges";
pub const NOME: &str = "steam-cartridges";
pub const PAGINA_DO_MILLENNIUM: &str = "https://docs.steambrew.app/users/getting-started/installation";
/// O pacote tem pouco mais de 1 MB e abre em 4: bem acima disso não é ele.
const MAX_ZIP: usize = 40 * 1024 * 1024;
const MAX_ABERTO: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deteccao {
    pub steam: Option<PathBuf>,
    pub millennium: bool,
    /// A versão do plugin instalada.
    pub plugin: Option<String>,
    /// Ligado nas configurações do Millennium.
    pub ligado: bool,
    /// A pessoa já passou pelas boas-vindas do plugin (sem isso ele não busca nada sozinho).
    pub boas_vindas: bool,
}

pub fn pasta_do_plugin(steam: &Path) -> PathBuf { steam.join("millennium").join("plugins").join(NOME) }
/// Onde o plugin guarda o que sabe de cada jogo.
pub fn pasta_dos_dados(steam: &Path) -> PathBuf { steam.join("millennium").join("config").join(NOME) }

fn json(p: &Path) -> Value { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// O que há nesta Steam. Só lê.
pub fn detectar(steam: Option<PathBuf>) -> Deteccao {
    let Some(s) = steam else { return Deteccao::default() };
    let millennium = s.join("millennium").join("lib").is_dir() || (s.join("millennium").is_dir() && s.join("wsock32.dll").is_file());
    let versao = json(&pasta_do_plugin(&s).join("plugin.json"))["version"].as_str().map(str::to_string);
    let ligado = json(&s.join("millennium").join("config").join("config.json"))["plugins"]["enabledPlugins"]
        .as_array().is_some_and(|l| l.iter().any(|p| p.as_str() == Some(NOME)));
    let boas_vindas = { let v = json(&pasta_dos_dados(&s).join("setup.json")); v["done"] == true && v["onboarded"] != false && v["why"] != "existing library" || v["onboarded"] == true };
    Deteccao { millennium, plugin: versao, ligado, boas_vindas, steam: Some(s) }
}

/// Uma versão publicada: a etiqueta sem o "v", o endereço do zip e o SHA-256 dele.
#[derive(Clone, Debug, PartialEq)]
pub struct Versao { pub nome: String, pub url: String, pub sha256: String }

/// A versão mais nova que serve: as de depuração ficam de fora, e sem SHA-256 publicado não há
/// instalação.
pub fn ultima() -> Result<Versao, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let c = cliente()?;
    rt.block_on(async {
        let etiquetas = crate::github::etiquetas(&c, REPO).await?;
        let tag = etiquetas.iter().find(|t| !t.to_ascii_lowercase().contains("debug")).ok_or("o Steam Cartridges ainda não tem uma versão publicada")?;
        escolher(tag, &crate::github::da_tag(&c, REPO, tag).await?)
    })
}

fn cliente() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent("Matrix").connect_timeout(std::time::Duration::from_secs(15)).timeout(std::time::Duration::from_secs(120)).build().map_err(|e| e.to_string())
}

fn escolher(tag: &str, versao: &Value) -> Result<Versao, String> {
    let a = versao["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.starts_with("steam-cartridges-") && n.ends_with(".zip") && !n.contains("debug")))
        .ok_or("a versão do Steam Cartridges veio sem o pacote")?;
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("o GitHub não publicou o SHA-256 do pacote, então ele não foi instalado")?.to_ascii_lowercase();
    let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(&format!("https://github.com/{REPO}/releases/download/"))).ok_or("endereço inesperado do pacote")?.to_string();
    Ok(Versao { nome: tag.trim_start_matches('v').to_string(), url, sha256 })
}

/// Baixa o pacote e confere a soma. Nada na Steam muda aqui.
pub fn baixar(v: &Versao) -> Result<Vec<u8>, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let c = cliente()?;
    let bytes = rt.block_on(async {
        let r = c.get(&v.url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("não consegui baixar o Steam Cartridges: {e}"))?;
        if r.content_length().is_some_and(|n| n > MAX_ZIP as u64) { return Err("o pacote é grande demais para ser ele".to_string()); }
        r.bytes().await.map_err(|e| e.to_string())
    })?;
    conferir(&bytes, &v.sha256)?;
    Ok(bytes.to_vec())
}

fn conferir(bytes: &[u8], sha256: &str) -> Result<(), String> {
    use sha2::Digest;
    let soma: String = sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if soma == sha256 { Ok(()) } else { Err("o pacote baixado não é o que o autor publicou (SHA-256 diferente), então nada foi instalado".into()) }
}

/// Põe a versão no lugar. A STEAM TEM DE ESTAR FECHADA: quem chama garante.
pub fn instalar(steam: &Path, zip: &[u8]) -> Result<String, String> {
    if !steam.join("millennium").is_dir() { return Err("o Millennium não está instalado".into()); }
    let plugins = steam.join("millennium").join("plugins");
    let (novo, velho, lugar) = (plugins.join(format!(".{NOME}.novo")), plugins.join(format!(".{NOME}.velho")), pasta_do_plugin(steam));
    // Um atalho de pasta no lugar (o jeito de quem desenvolve o plugin) é da pessoa: não se mexe.
    if std::fs::symlink_metadata(&lugar).is_ok_and(|m| m.file_type().is_symlink()) { return Err("a pasta do plugin é um atalho para outro lugar; atualize-o por lá".into()); }
    let _ = std::fs::remove_dir_all(&novo);
    let r = abrir(zip, &novo).and_then(|()| {
        let versao = json(&novo.join("plugin.json"));
        if versao["name"].as_str() != Some(NOME) { return Err("o pacote não é o do Steam Cartridges".to_string()); }
        let versao = versao["version"].as_str().unwrap_or_default().to_string();
        // Sobrou da última vez: se o lugar está vazio, é o plugin bom; senão, lixo.
        if velho.exists() { if lugar.exists() { let _ = std::fs::remove_dir_all(&velho); } else { let _ = std::fs::rename(&velho, &lugar); } }
        let havia = lugar.exists();
        if havia { std::fs::rename(&lugar, &velho).map_err(|e| format!("a pasta do plugin está em uso ({e})"))?; }
        if let Err(e) = std::fs::rename(&novo, &lugar) {
            if havia { let _ = std::fs::rename(&velho, &lugar); }
            return Err(format!("não consegui pôr o plugin no lugar ({e})"));
        }
        let _ = std::fs::remove_dir_all(&velho);
        Ok(versao)
    });
    if r.is_err() { let _ = std::fs::remove_dir_all(&novo); }
    r
}

/// Abre o zip em `destino`, tirando a pasta de cima. Nenhum caminho sai dali.
fn abrir(zip: &[u8], destino: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut arq = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| format!("o pacote veio estragado ({e})"))?;
    let mut total = 0u64;
    for i in 0..arq.len() {
        let mut f = arq.by_index(i).map_err(|e| e.to_string())?;
        let Some(caminho) = f.enclosed_name() else { return Err("o pacote tem um caminho fora da pasta; nada foi instalado".into()) };
        let Ok(rel) = caminho.strip_prefix(NOME) else { return Err("o pacote não tem o formato esperado; nada foi instalado".into()) };
        let para = destino.join(rel);
        if f.is_dir() { std::fs::create_dir_all(&para).map_err(|e| e.to_string())?; continue; }
        if let Some(p) = para.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mut dados = Vec::new();
        (&mut f).take(MAX_ABERTO).read_to_end(&mut dados).map_err(|e| format!("o pacote veio estragado ({e})"))?;
        total += dados.len() as u64;
        if total >= MAX_ABERTO { return Err("o pacote é grande demais para ser ele".into()); }
        std::fs::write(&para, dados).map_err(|e| format!("{}: {e}", para.display()))?;
    }
    if total == 0 { return Err("o pacote veio vazio".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn steam(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("matrix-plugin-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("millennium").join("lib")).unwrap();
        p
    }

    fn pacote(arquivos: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (nome, texto) in arquivos {
            z.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(texto.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn bom(versao: &str) -> Vec<u8> {
        pacote(&[("steam-cartridges/plugin.json", &json!({ "name": NOME, "version": versao }).to_string()), ("steam-cartridges/backend/main.lua", "-- oi")])
    }

    #[test]
    fn detecta_cada_peca() {
        assert_eq!(detectar(None), Deteccao::default());
        let s = steam("detecta");
        let d = detectar(Some(s.clone()));
        assert!(d.millennium && d.plugin.is_none() && !d.ligado && !d.boas_vindas);
        instalar(&s, &bom("1.0")).unwrap();
        std::fs::create_dir_all(pasta_dos_dados(&s)).unwrap();
        std::fs::write(s.join("millennium/config/config.json"), json!({ "plugins": { "enabledPlugins": ["core", NOME] } }).to_string()).unwrap();
        std::fs::write(pasta_dos_dados(&s).join("setup.json"), json!({ "done": true, "why": "existing library", "onboarded": false }).to_string()).unwrap();
        let d = detectar(Some(s.clone()));
        assert!(d.plugin.as_deref() == Some("1.0") && d.ligado && !d.boas_vindas, "biblioteca antiga ainda não passou pelas boas-vindas");
        std::fs::write(pasta_dos_dados(&s).join("setup.json"), json!({ "done": true, "why": "setup", "onboarded": true }).to_string()).unwrap();
        assert!(detectar(Some(s.clone())).boas_vindas);
        let _ = std::fs::remove_dir_all(&s);
    }

    #[test]
    fn atualiza_sem_deixar_resto_e_sem_tocar_nos_dados() {
        let s = steam("atualiza");
        instalar(&s, &pacote(&[("steam-cartridges/plugin.json", &json!({ "name": NOME, "version": "1" }).to_string()), ("steam-cartridges/velho.lua", "x")])).unwrap();
        std::fs::create_dir_all(pasta_dos_dados(&s)).unwrap();
        std::fs::write(pasta_dos_dados(&s).join("library_metadata.json"), "{}").unwrap();
        assert_eq!(instalar(&s, &bom("2")).unwrap(), "2");
        assert!(!pasta_do_plugin(&s).join("velho.lua").exists(), "arquivo que saiu da versão nova sai da pasta");
        assert!(pasta_dos_dados(&s).join("library_metadata.json").exists());
        assert_eq!(std::fs::read_dir(s.join("millennium/plugins")).unwrap().count(), 1, "nada de .novo ou .velho para trás");
        let _ = std::fs::remove_dir_all(&s);
    }

    #[test]
    fn pacote_ruim_nao_troca_o_bom() {
        let s = steam("ruim");
        instalar(&s, &bom("1")).unwrap();
        for ruim in [
            b"nao e zip".to_vec(),
            pacote(&[]),
            pacote(&[("steam-cartridges/../../fora.lua", "x")]),
            pacote(&[("outra-pasta/plugin.json", "{}")]),
            pacote(&[("steam-cartridges/plugin.json", r#"{"name":"outro"}"#)]),
        ] {
            assert!(instalar(&s, &ruim).is_err());
            assert_eq!(detectar(Some(s.clone())).plugin.as_deref(), Some("1"));
        }
        assert!(!s.join("millennium").join("fora.lua").exists() && !s.join("fora.lua").exists());
        let _ = std::fs::remove_dir_all(&s);
    }

    #[test]
    fn so_com_o_sha256_publicado() {
        let soma = "e30a726a7fc6ddbfb09bd8726e9de06f3576580c8a562d6a562a8d7a92134d25";
        let v = |digest: Value, url: &str| json!({ "assets": [{ "name": "steam-cartridges-1-debug.zip", "browser_download_url": "x" }, { "name": "steam-cartridges-1.zip", "browser_download_url": url, "digest": digest }] });
        let bom = "https://github.com/gunCannoli/steam-cartridges/releases/download/v1/steam-cartridges-1.zip";
        let e = escolher("v1", &v(format!("sha256:{soma}").into(), bom)).unwrap();
        assert_eq!((e.nome.as_str(), e.sha256.as_str(), e.url.as_str()), ("1", soma, bom));
        assert!(escolher("v1", &v(Value::Null, bom)).is_err());
        assert!(escolher("v1", &v(format!("sha256:{soma}").into(), "https://outro.com/x.zip")).is_err());
        assert!(conferir(b"abc", soma).is_err());
        assert!(conferir(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
    }

    /// O pacote de verdade do autor, já baixado: `MATRIX_CARTRIDGES_ZIP=<zip>`.
    #[test]
    #[ignore = "precisa do zip publicado"]
    fn o_pacote_de_verdade_abre() {
        let zip = std::fs::read(std::env::var_os("MATRIX_CARTRIDGES_ZIP").expect("MATRIX_CARTRIDGES_ZIP")).unwrap();
        let s = steam("verdade");
        println!("versão {}", instalar(&s, &zip).unwrap());
        assert!(pasta_do_plugin(&s).join("backend").join("main.lua").is_file());
        let _ = std::fs::remove_dir_all(&s);
    }

    #[test]
    #[ignore = "consulta o GitHub"]
    fn a_ultima_de_verdade() { println!("{:?}", ultima()); }
}
