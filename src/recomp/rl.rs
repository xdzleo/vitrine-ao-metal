//! O catálogo do RecompLauncher (github.com/elripalda/RecompLauncher), dentro da aba Recomp.
//!
//! O QUE VEM DE LÁ: `recomplauncher.com/pc-catalog.json` lista os ports de PC (recomps,
//! decomps e reimplementações), cada um com a release mais nova, o pacote de Windows, a
//! capa e o "perfil de arranque" (`boot`): qual programa abre o jogo, se há um setup ou um
//! instalador do próprio projeto e como a cópia da pessoa chega ao jogo. Os projetos que
//! seguem o formato deles publicam também um `recomplauncher.json`, com o `prepare` (um
//! preparo sem janela, que diz o andamento em linhas `progress 0.4 texto`) e o `start`.
//!
//! O QUE A VITRINE FAZ COM ISSO: baixa o pacote da release do próprio projeto no GitHub
//! (conferindo o SHA-256 quando o catálogo o dá), abre na pasta do port, entrega a cópia do
//! jeito que o perfil manda (numa pasta, num argumento, numa variável) e guarda como o jogo
//! abre. Nada do jogo é baixado: como no resto da aba, o port usa a cópia da pessoa.
//!
//! O QUE FICA DE FORA, e a linha diz: pacotes .msi, projetos só no GitLab e imagens de
//! Xbox que precisariam ser extraídas (aí a pessoa aponta a pasta já extraída).
use super::{casa, nome_repo, texto, Ev};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub(super) const CATALOGO: &str = "https://recomplauncher.com/pc-catalog.json";

/// O `recomplauncher.json` de um port: só o que a instalação e o Jogar usam.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Lancador {
    pub game: Option<Copia>,
    pub start: Option<Inicio>,
    pub prepare: Option<Inicio>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Copia {
    pub kind: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Inicio {
    #[serde(deserialize_with = "um_ou_varios")]
    pub program: Vec<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub label: String,
}

/// `"program": "jogo.exe"` ou `["bin/jogo.exe", "jogo.exe"]`.
fn um_ou_varios<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => vec![s],
        Value::Array(a) => a.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    })
}

impl Lancador {
    fn usa_copia(&self) -> bool {
        let tem = |i: &Option<Inicio>| i.as_ref().is_some_and(|i| i.args.iter().chain(i.env.values()).any(|a| a.contains("{game}")));
        tem(&self.start) || tem(&self.prepare)
    }
}

/// Um port do catálogo, já só com o Windows.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Port {
    pub id: String,
    pub nome: String,
    /// O jogo original ("The Legend of Zelda: Ocarina of Time").
    pub jogo: String,
    pub plataforma: String,
    pub repo: String,
    pub tag: String,
    pub versao: String,
    pub lancado: String,
    pub tamanho: String,
    pub estrelas: u32,
    pub resumo: String,
    pub precisa: String,
    pub autor: String,
    pub capa: String,
    pub licenca: String,
    pub genero: String,
    /// "ended", "paused", "complete"; vazio: em andamento.
    pub situacao: String,
    pub arquivado: bool,
    /// O nome exato do pacote de Windows e o SHA-256 dele, quando o catálogo os tem.
    pub arquivo: String,
    pub sha256: String,
    /// O padrão do nome (`Jogo-*-Windows.zip`), para achar o pacote na release.
    pub glob: String,
    /// `boot`: "portable", "installer", "single-exe", "not-a-game", "source".
    pub tipo: String,
    pub start: String,
    pub setup: String,
    /// Onde o jogo fica depois do instalador do projeto.
    pub depois: String,
    pub args: String,
    /// O que o setup do projeto deixa na pasta quando termina.
    pub faz: Vec<String>,
    /// Como a cópia chega: "self" (o jogo pede), "folder", "flag", "env".
    pub como: String,
    pub pasta: String,
    pub flag: String,
    pub env: String,
    pub aceita: String,
    pub contem: Vec<String>,
    pub extrair: String,
    pub nota: String,
    pub passos: Vec<String>,
    /// O projeto publica o `recomplauncher.json` no próprio repositório.
    pub sdk_repo: bool,
    pub lancador: Option<Lancador>,
    pub gitlab: bool,
}

/// O que instalar este port quer dizer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modo {
    /// O pacote abre na pasta e o jogo já está lá.
    Pronto,
    /// O projeto tem instalador ou setup próprio, com janela.
    Instalador,
    /// O projeto prepara o jogo sem janela (`prepare`), a partir da cópia.
    Preparo,
    /// Não dá por aqui, e por quê.
    Fora(&'static str),
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn lista(v: &Value, k: &str) -> Vec<String> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()).unwrap_or_default()
}

/// Lê o catálogo: os ports com versão para Windows já publicada.
pub(super) fn ler(json: &str) -> Vec<Port> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let origens: BTreeMap<String, String> = v.get("origins").and_then(Value::as_array).into_iter().flatten()
        .map(|o| (s(o, "id"), s(o, "name"))).collect();
    let mut ports = Vec::new();
    for a in v.get("apps").and_then(Value::as_array).into_iter().flatten() {
        let windows = a.get("systems").and_then(Value::as_array).is_some_and(|l| l.iter().any(|x| x == "windows"));
        let id = s(a, "id");
        let id_ok = !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)) && !id.starts_with('.');
        if !windows || !id_ok || a.get("soon").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let vazio = Value::Null;
        let boot = a.get("boot").filter(|b| b.is_object()).unwrap_or(&vazio);
        let arq = boot.get("files").unwrap_or(&vazio);
        let win = a.get("files").and_then(|f| f.get("windows")).unwrap_or(&vazio);
        let origem = s(a, "origin");
        let precisa = { let w = s(arq, "what"); if w.is_empty() { s(a, "needs") } else { w } };
        ports.push(Port {
            nome: s(a, "name"),
            jogo: s(a, "game"),
            plataforma: origens.get(&origem).cloned().filter(|n| !n.is_empty()).unwrap_or(origem),
            repo: s(a, "repo"),
            tag: s(a, "tag"),
            versao: s(a, "version"),
            lancado: s(a, "released"),
            tamanho: s(a, "size"),
            estrelas: a.get("stars").and_then(Value::as_u64).unwrap_or(0) as u32,
            resumo: s(a, "blurb"),
            precisa,
            autor: s(a, "author"),
            capa: s(a, "cover"),
            licenca: s(a, "license"),
            genero: s(a, "genre"),
            situacao: s(a, "status"),
            arquivado: a.get("archived").and_then(Value::as_bool).unwrap_or(false),
            arquivo: s(win, "name"),
            sha256: s(win, "sha256").to_ascii_lowercase(),
            glob: a.get("assets").map(|x| s(x, "windows")).unwrap_or_default(),
            tipo: s(boot, "kind"),
            start: s(boot, "start"),
            setup: s(boot, "setup"),
            depois: boot.get("installer").map(|i| s(i, "then_start")).unwrap_or_default(),
            args: s(boot, "args"),
            faz: lista(boot, "makes"),
            como: s(arq, "how"),
            pasta: s(arq, "folder"),
            flag: s(arq, "flag"),
            env: s(arq, "env"),
            aceita: s(arq, "accepts").to_ascii_lowercase(),
            contem: lista(arq, "contains"),
            extrair: s(arq, "extract"),
            nota: s(boot, "player_note"),
            passos: lista(a, "setup_steps"),
            sdk_repo: a.get("support").map(|x| s(x, "sdk")) .as_deref() == Some("repo"),
            lancador: a.get("launcher").and_then(|l| serde_json::from_value(l.clone()).ok()),
            gitlab: s(a, "host") == "gitlab",
            id,
        });
    }
    ports
}

/// Baixa o catálogo e, dos projetos que o publicam no repositório, o `recomplauncher.json`
/// (o da versão já lida fica: só os que mudaram de tag são pedidos de novo).
pub(super) async fn baixar(c: &reqwest::Client, antes: &[Port]) -> Option<Vec<Port>> {
    let mut ports = ler(&texto(c, CATALOGO).await?);
    if ports.is_empty() {
        return None;
    }
    for p in ports.iter_mut().filter(|p| p.sdk_repo && p.lancador.is_none() && !p.gitlab && !p.tag.is_empty()) {
        if let Some(v) = antes.iter().find(|a| a.id == p.id && a.tag == p.tag && a.lancador.is_some()) {
            p.lancador = v.lancador.clone();
            continue;
        }
        let url = format!("https://raw.githubusercontent.com/{}/{}/recomplauncher.json", p.repo, p.tag);
        p.lancador = texto(c, &url).await.and_then(|j| serde_json::from_str(&j).ok());
    }
    Some(ports)
}

fn extensao(nome: &str) -> String {
    let n = nome.to_ascii_lowercase();
    if n.ends_with(".tar.gz") { return "tgz".into() }
    n.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default()
}

/// Caminho do perfil, seguro dentro da pasta do port: relativo, sem `..`.
fn rel(p: &str) -> Option<PathBuf> {
    let p = p.trim().replace('\\', "/");
    (!p.is_empty() && !p.starts_with('/') && !p.contains(':') && !p.split('/').any(|c| c == "..")).then(|| PathBuf::from(p))
}

fn nome_de_instalador(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    ["setup", "install"].iter().any(|p| n.contains(p))
}

impl Port {
    fn pacote(&self) -> &str {
        if self.arquivo.is_empty() { &self.glob } else { &self.arquivo }
    }

    pub fn modo(&self) -> Modo {
        if self.gitlab {
            return Modo::Fora("O projeto publica no GitLab; instale pelo site dele");
        }
        if self.tag.is_empty() || self.pacote().is_empty() {
            return Modo::Fora("Ainda sem versão publicada para Windows");
        }
        if matches!(self.tipo.as_str(), "not-a-game" | "source") {
            return Modo::Fora("O pacote não traz o jogo pronto: é ferramenta ou código-fonte");
        }
        let ext = extensao(self.pacote());
        if !matches!(ext.as_str(), "zip" | "7z" | "rar" | "tgz" | "exe") {
            return Modo::Fora("O pacote é um instalador que o Tungsten não abre (.msi ou outro); instale pelo site do projeto");
        }
        if self.lancador.as_ref().is_some_and(|l| l.prepare.is_some()) {
            return Modo::Preparo;
        }
        if self.tipo == "installer" || !self.setup.is_empty() || (ext == "exe" && self.tipo.is_empty() && nome_de_instalador(self.pacote())) {
            return Modo::Instalador;
        }
        Modo::Pronto
    }

    /// A instalação precisa saber onde está a cópia antes de começar.
    pub fn precisa_copia(&self) -> bool {
        if let Some(l) = &self.lancador {
            if l.usa_copia() { return true }
        }
        self.modo() == Modo::Pronto && matches!(self.como.as_str(), "folder" | "flag" | "env")
    }

    /// A cópia é um arquivo (ROM, imagem de disco), uma pasta, ou qualquer um.
    pub fn quer_arquivo(&self) -> bool {
        match self.lancador.as_ref().and_then(|l| l.game.as_ref()) {
            Some(g) => g.kind != "folder",
            None => self.aceita.contains("file") || self.aceita.contains("iso") || self.aceita.is_empty(),
        }
    }
    pub fn quer_pasta(&self) -> bool {
        match self.lancador.as_ref().and_then(|l| l.game.as_ref()) {
            Some(g) => g.kind != "iso",
            None => self.aceita.contains("folder"),
        }
    }

    /// O que a pessoa precisa ter, em palavras.
    pub fn pede(&self) -> String {
        self.lancador.as_ref().and_then(|l| l.game.as_ref()).map(|g| g.label.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| self.precisa.clone())
    }

    /// A cópia escolhida serve? O erro diz o que falta.
    pub fn confere_copia(&self, copia: &Path) -> Result<(), String> {
        if !copia.exists() {
            return Err("Esse caminho não existe.".into());
        }
        if copia.is_file() && !self.quer_arquivo() {
            return Err("Este port lê uma pasta com os arquivos do jogo, não um arquivo só.".into());
        }
        if copia.is_dir() && !self.quer_pasta() {
            return Err("Este port lê um arquivo (a ROM ou a imagem do disco), não uma pasta.".into());
        }
        if copia.is_file() && self.extrair == "xdvdfs" && self.como == "folder" {
            return Err("Este port lê os arquivos do disco de Xbox já extraídos: aponte a pasta extraída (a que tem default.xex ou default.xbe).".into());
        }
        if copia.is_dir() {
            if let Some(falta) = self.contem.iter().find(|c| c.contains('.') && !c.contains('*') && rel(c).is_some_and(|r| !copia.join(r).exists())) {
                return Err(format!("Essa pasta não tem {falta}, que o port procura."));
            }
        }
        Ok(())
    }
}

/* ------------------------------------------------------------ o pacote */

/// O endereço do pacote de Windows desta release: (nome, endereço, sha256).
async fn pacote(c: &reqwest::Client, p: &Port) -> Result<(String, String, String), String> {
    if !p.arquivo.is_empty() {
        let mut url = reqwest::Url::parse(&format!("https://github.com/{}/releases/download/", p.repo)).map_err(|e| e.to_string())?;
        url.path_segments_mut().map_err(|_| "endereço inválido")?.pop_if_empty().push(&p.tag).push(&p.arquivo);
        return Ok((p.arquivo.clone(), url.to_string(), p.sha256.clone()));
    }
    // Só o padrão do nome: a release diz qual arquivo é.
    let json = texto(c, &format!("https://api.github.com/repos/{}/releases/tags/{}", p.repo, p.tag)).await
        .ok_or("O GitHub não respondeu agora (limite de consultas por hora); tente de novo em alguns minutos.")?;
    let r: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let ruim = |n: &str| { let n = n.to_ascii_lowercase(); ["debug", "symbols", ".pdb", "source", ".sha256", ".sig", ".asc"].iter().any(|x| n.contains(x)) };
    let achado = r["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| casa(&p.glob, n) && !ruim(n)))
        .ok_or_else(|| format!("A release {} não tem o pacote {}.", p.tag, p.glob))?;
    let sha = achado["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_ascii_lowercase();
    Ok((s(achado, "name"), s(achado, "browser_download_url"), sha))
}

/// Baixa para o disco, dizendo o andamento, e confere o SHA-256.
async fn baixar_pacote(url: &str, destino: &Path, sha: &str, chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    use sha2::Digest;
    use std::io::Write;
    let c = reqwest::Client::builder().user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).connect_timeout(std::time::Duration::from_secs(30)).build().unwrap_or_default();
    let mut r = c.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("não baixou o pacote: {e}"))?;
    let total = r.content_length().unwrap_or(0);
    if let Some(d) = destino.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("não deu para criar {}: {e}", d.display()))?;
    }
    let mut arq = std::fs::File::create(destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    let mut soma = sha2::Sha256::new();
    let (mut feito, mut dito) = (0u64, u64::MAX);
    while let Some(pedaco) = r.chunk().await.map_err(|e| format!("o download parou: {e}"))? {
        arq.write_all(&pedaco).map_err(|e| format!("não deu para gravar o pacote: {e}"))?;
        soma.update(&pedaco);
        feito += pedaco.len() as u64;
        let pct = if total > 0 { feito * 100 / total } else { feito >> 22 };
        if pct != dito {
            dito = pct;
            let texto = if total >= 1 << 20 { format!("Baixando o pacote: {} de {} MB", feito >> 20, total >> 20) } else if total > 0 { format!("Baixando o pacote ({} KB)", total >> 10) } else { format!("Baixando o pacote: {} MB", feito >> 20) };
            let _ = ev.send(Ev::Fracao(chave.into(), if total > 0 { feito as f32 / total as f32 * 0.6 } else { 0.0 }, texto));
        }
    }
    let obtido: String = soma.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if sha.len() == 64 && obtido != sha {
        let _ = std::fs::remove_file(destino);
        return Err("O pacote baixado não confere com o SHA-256 da release: nada foi instalado. Tente de novo.".into());
    }
    Ok(())
}

fn tar() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join("tar.exe")
}

/// O `tar.exe` do Windows (libarchive) abre zip, 7z, rar, tar.gz e imagens ISO 9660.
fn abrir_com_tar(arquivo: &Path, destino: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    let saida = std::process::Command::new(tar()).arg("-xf").arg(arquivo).arg("-C").arg(destino).creation_flags(0x0800_0000).output()
        .map_err(|e| format!("não deu para abrir o pacote: {e}"))?;
    if saida.status.success() {
        return Ok(());
    }
    let motivo = String::from_utf8_lossy(&saida.stderr).lines().last().unwrap_or("").trim().to_string();
    Err(format!("não deu para abrir {}: {motivo}", arquivo.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
}

fn abrir_zip(arquivo: &Path, destino: &Path) -> Result<(), String> {
    let f = std::fs::File::open(arquivo).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| format!("pacote inválido: {e}"))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(nome) = f.enclosed_name() else { continue };
        let alvo = destino.join(nome);
        if f.is_dir() {
            std::fs::create_dir_all(&alvo).map_err(|e| e.to_string())?;
        } else {
            if let Some(d) = alvo.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let mut saida = std::fs::File::create(&alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
            std::io::copy(&mut f, &mut saida).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Move o conteúdo de `de` para dentro de `para`, por cima do que houver: uma atualização
/// troca os arquivos do pacote e deixa os saves e ajustes que o jogo criou.
fn mesclar(de: &Path, para: &Path) -> Result<(), String> {
    std::fs::create_dir_all(para).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(de).map_err(|e| e.to_string())?.flatten() {
        let (origem, alvo) = (e.path(), para.join(e.file_name()));
        if origem.is_dir() {
            if alvo.is_dir() {
                mesclar(&origem, &alvo)?;
                continue;
            }
        } else if alvo.is_file() {
            std::fs::remove_file(&alvo).map_err(|e| format!("{} está em uso: feche o jogo e tente de novo ({e})", alvo.display()))?;
        }
        std::fs::rename(&origem, &alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
    }
    Ok(())
}

/// Abre o pacote na pasta do port. Uma pasta única por cima (`Jogo-1.2/`) sai.
fn abrir_pacote(arquivo: &Path, dir: &Path) -> Result<(), String> {
    let tmp = dir.join(".abrindo");
    let _ = std::fs::remove_dir_all(&tmp);
    let feito = (|| {
        if extensao(&arquivo.to_string_lossy()) == "zip" {
            // Método de compressão que a nossa leitura não tem (LZMA, Deflate64): o tar tenta.
            if abrir_zip(arquivo, &tmp).is_err() {
                let _ = std::fs::remove_dir_all(&tmp);
                abrir_com_tar(arquivo, &tmp)?;
            }
        } else {
            abrir_com_tar(arquivo, &tmp)?;
        }
        let dentro: Vec<PathBuf> = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        let raiz = match dentro.as_slice() {
            [unica] if unica.is_dir() => unica.clone(),
            _ => tmp.clone(),
        };
        mesclar(&raiz, dir)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    feito
}

/* --------------------------------------------------------- a cópia */

/// Copia um arquivo; no mesmo disco, um vínculo (não ocupa espaço de novo).
fn copiar_arquivo(de: &Path, para: &Path) -> Result<(), String> {
    if let Some(d) = para.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if para.exists() {
        let iguais = std::fs::metadata(de).ok().zip(std::fs::metadata(para).ok()).is_some_and(|(a, b)| a.len() == b.len() && a.modified().ok() == b.modified().ok());
        if iguais { return Ok(()) }
        let _ = std::fs::remove_file(para);
    }
    if std::fs::hard_link(de, para).is_ok() {
        return Ok(());
    }
    std::fs::copy(de, para).map(|_| ()).map_err(|e| format!("não deu para copiar {}: {e}", de.display()))
}

fn copiar_pasta(de: &Path, para: &Path, contador: &mut (u64, std::time::Instant), chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    std::fs::create_dir_all(para).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(de).map_err(|e| format!("{}: {e}", de.display()))?.flatten() {
        let (origem, alvo) = (e.path(), para.join(e.file_name()));
        if origem.is_dir() {
            copiar_pasta(&origem, &alvo, contador, chave, ev)?;
        } else {
            copiar_arquivo(&origem, &alvo)?;
            contador.0 += 1;
            if contador.1.elapsed().as_millis() > 400 {
                contador.1 = std::time::Instant::now();
                let _ = ev.send(Ev::Fracao(chave.into(), 0.8, format!("Copiando a sua cópia: {} arquivos", contador.0)));
            }
        }
    }
    Ok(())
}

/// Põe a cópia na pasta que o perfil manda (`files.how: "folder"`).
fn entregar_na_pasta(p: &Port, copia: &Path, dir: &Path, chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    let destino = match rel(&p.pasta) {
        Some(r) => dir.join(r),
        None if p.pasta.trim() == "." || p.pasta.is_empty() => dir.to_path_buf(),
        None => return Err("O perfil deste port aponta para fora da pasta dele.".into()),
    };
    if copia.is_dir() {
        return copiar_pasta(copia, &destino, &mut (0, std::time::Instant::now()), chave, ev);
    }
    // Uma imagem ISO 9660 que o jogo lê como pasta: o tar do Windows a abre.
    if p.extrair == "iso9660" && p.quer_pasta() {
        return abrir_com_tar(copia, &destino);
    }
    // A ROM que o jogo só lê com um nome (`baserom.u.z64`).
    let nome = match p.contem.as_slice() {
        [unico] if unico.contains('.') && !unico.contains(['/', '\\', '*']) && !p.quer_pasta() => std::ffi::OsString::from(unico),
        _ => copia.file_name().ok_or("cópia sem nome")?.to_owned(),
    };
    copiar_arquivo(copia, &destino.join(nome))
}

/* ------------------------------------------------------- como o jogo abre */

/// Como um port instalado abre: o programa, os argumentos e as variáveis.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Receita {
    pub exe: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub cwd: String,
    /// O caminho da cópia que o próprio jogo pede na primeira abertura: vai para a área
    /// de transferência uma vez, ao abrir, para a pessoa colar na janela dele.
    pub colar: String,
}

pub(super) fn arquivo_receita(alvo: &str) -> PathBuf {
    use sha2::Digest;
    let h: String = sha2::Sha256::digest(alvo.replace('/', "\\").to_lowercase().as_bytes()).iter().take(10).map(|b| format!("{b:02x}")).collect();
    super::pasta().join("abrir").join(format!("{h}.json"))
}

fn gravar_receita(r: &Receita) {
    let p = arquivo_receita(&r.exe);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(j) = serde_json::to_vec_pretty(r) {
        let _ = std::fs::write(p, j);
    }
}

/// A receita deste alvo, se ele é um port instalado por aqui.
pub(super) fn receita(alvo: &str) -> Option<Receita> {
    let b = alvo.as_bytes();
    if b.len() < 4 || b[1] != b':' || !alvo.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    serde_json::from_slice(&std::fs::read(arquivo_receita(alvo)).ok()?).ok()
}

/// Abre o port com a receita e devolve o processo do jogo à sessão.
pub(super) fn abrir(r: &Receita) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::io::IntoRawHandle;
    let exe = Path::new(&r.exe);
    let mut cmd = std::process::Command::new(exe);
    cmd.args(&r.args).envs(&r.env)
        // O que os ports que seguem o formato do RecompLauncher leem para abrir direto
        // no jogo, em tela cheia e com os menus de controle.
        .env("RECOMPLAUNCHER", "1").env("RECOMPLAUNCHER_MODE", "bigpicture").env("RECOMPLAUNCHER_PAD", "xbox");
    let cwd = if r.cwd.is_empty() { exe.parent().map(Path::to_path_buf) } else { Some(PathBuf::from(&r.cwd)) };
    if let Some(d) = cwd.filter(|d| d.is_dir()) {
        cmd.current_dir(d);
    }
    let filho = cmd.spawn().map_err(|e| format!("Não deu para abrir {}: {e}", r.exe))?;
    if !r.colar.is_empty() {
        // Só na primeira abertura: depois o jogo já tem a cópia.
        if Path::new(&r.colar).exists() {
            crate::sources::set_clipboard_text(&r.colar);
        }
        gravar_receita(&Receita { colar: String::new(), ..r.clone() });
    }
    Ok(windows::Win32::Foundation::HANDLE(filho.into_raw_handle()))
}

fn pasta_do_usuario() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

/// Troca `{install}`, `{game}`, `{home}`... num argumento, num caminho ou num valor.
fn preencher(texto: &str, dir: &Path, copia: &str) -> String {
    let home = pasta_do_usuario();
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let cheio = texto
        .replace("{install}", &dir.to_string_lossy())
        .replace("{game}", copia)
        .replace("{documents}", &home.join("Documents").to_string_lossy())
        .replace("{local}", &var("LOCALAPPDATA"))
        .replace("{config}", &var("APPDATA"))
        .replace("{home}", &home.to_string_lossy())
        .replace("{pad}", "xbox");
    // Um caminho montado a partir de uma pasta daqui usa as barras do Windows.
    if texto.starts_with('{') && cheio.as_bytes().get(1) == Some(&b':') { cheio.replace('/', "\\") } else { cheio }
}

fn palavras_do_nome(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|p| p.len() >= 3).collect()
}

/// O executável do jogo quando o perfil não o diz: o de nome mais parecido com o do port,
/// fora desinstaladores, redistribuíveis e ferramentas.
fn melhor_exe(dir: &Path, nome: &str) -> Option<PathBuf> {
    const FORA: [&str; 12] = ["unins", "setup", "install", "crash", "redist", "vc_", "dxsetup", "update", "config", "tool", "editor", "server"];
    let quer = palavras_do_nome(nome);
    let mut melhor: Option<(usize, usize, PathBuf)> = None;
    for d in super::subpastas(dir, 2, 80) {
        let fundo = d.strip_prefix(dir).map(|r| r.components().count()).unwrap_or(0);
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !n.ends_with(".exe") || FORA.iter().any(|f| n.contains(f)) {
                continue;
            }
            let junto: String = n.chars().filter(|c| c.is_alphanumeric()).collect();
            let acertos = quer.iter().filter(|p| junto.contains(p.as_str())).count();
            // Mais palavras do nome, depois mais perto do topo.
            let nota = (acertos * 10).saturating_sub(fundo);
            if melhor.as_ref().is_none_or(|(m, l, _)| nota > *m || (nota == *m && n.len() < *l)) {
                melhor = Some((nota, n.len(), e.path()));
            }
        }
    }
    melhor.map(|m| m.2)
}

/// Um arquivo pelo nome, nesta pasta ou até `fundo` níveis abaixo.
fn achar_por_nome(raiz: &Path, nome: &str, fundo: u8, teto: usize) -> Option<PathBuf> {
    super::subpastas(raiz, fundo, teto).into_iter().map(|d| d.join(nome)).find(|p| p.is_file())
}

/// O programa de jogar dentro da pasta do port.
fn programa(p: &Port, dir: &Path) -> Option<PathBuf> {
    if let Some(r) = rel(&p.start) {
        if dir.join(&r).is_file() {
            return Some(dir.join(r));
        }
        if let Some(achado) = r.file_name().and_then(|n| achar_por_nome(dir, &n.to_string_lossy(), 2, 80)) {
            return Some(achado);
        }
    }
    melhor_exe(dir, &p.nome)
}

/// Onde o instalador do projeto pode ter posto o jogo.
fn achar_instalado(p: &Port, dir: &Path, dito: &str) -> Option<PathBuf> {
    let depois = rel(&p.depois)?;
    let nome = depois.file_name()?.to_string_lossy().into_owned();
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    if !dito.is_empty() {
        let d = Path::new(dito);
        let d = if d.is_file() { d.parent().unwrap_or(d) } else { d };
        if d.join(&depois).is_file() { return Some(d.join(&depois)) }
        if let Some(a) = achar_por_nome(d, &nome, 3, 200) { return Some(a) }
    }
    if dir.join(&depois).is_file() { return Some(dir.join(&depois)) }
    let home = pasta_do_usuario();
    let lugares = [Some(dir.to_path_buf()), Some(home.join("Games")), var("LOCALAPPDATA").map(|l| l.join("Programs")), var("ProgramFiles"), var("ProgramFiles(x86)"),
        Some(PathBuf::from(r"C:\Games")), Some(home.join("Documents")), Some(home.join("Desktop")), Some(PathBuf::from(r"C:\"))];
    lugares.into_iter().flatten().filter(|l| l.is_dir()).find_map(|l| {
        // A pasta que o instalador sugere costuma levar o nome do projeto.
        achar_por_nome(&l, &nome, 3, 400).or_else(|| super::subpastas(&l, 1, 200).into_iter().map(|d| d.join(&depois)).find(|c| c.is_file()))
    })
}

/* ----------------------------------------------------------- rodar */

fn comando(programa: &Path) -> tokio::process::Command {
    let ext = extensao(&programa.to_string_lossy());
    if matches!(ext.as_str(), "cmd" | "bat") {
        let mut c = tokio::process::Command::new("cmd");
        c.arg("/c").arg(programa);
        c
    } else {
        tokio::process::Command::new(programa)
    }
}

/// O instalador ou o setup do próprio projeto, com a janela dele, até fechar.
async fn rodar_com_janela(programa: &Path, chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    let mut cmd = comando(programa);
    cmd.current_dir(programa.parent().unwrap_or(Path::new("."))).kill_on_drop(true);
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para abrir {}: {e}", programa.display()))?;
    if let Some(pid) = filho.id() {
        let _ = ev.send(Ev::Processo(chave.into(), pid));
    }
    filho.wait().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// `progress 0.4 Unpacking menu art` → (0.4, texto).
pub(super) fn linha_de_progresso(l: &str) -> Option<(f32, String)> {
    let resto = l.trim().strip_prefix("progress ")?;
    let (n, texto) = resto.split_once(' ').unwrap_or((resto, ""));
    Some((n.parse::<f32>().ok()?.clamp(0.0, 1.0), texto.trim().to_string()))
}

/// O `prepare` do projeto: sem janela, com as linhas de andamento na saída.
async fn rodar_preparo(prep: &Inicio, dir: &Path, copia: &str, chave: &str, log: &Path, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let programa = prep.program.iter().filter_map(|x| rel(x)).map(|r| dir.join(r)).find(|x| x.is_file())
        .ok_or_else(|| format!("O pacote não tem o programa de preparo ({}).", prep.program.join(", ")))?;
    let mut cmd = comando(&programa);
    cmd.args(prep.args.iter().map(|a| preencher(a, dir, copia)))
        .envs(prep.env.iter().map(|(k, v)| (k.clone(), preencher(v, dir, copia))))
        .env("RECOMPLAUNCHER", "1")
        .current_dir(dir)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    cmd.creation_flags(0x0800_0000);
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para rodar o preparo: {e}"))?;
    if let Some(pid) = filho.id() {
        let _ = ev.send(Ev::Processo(chave.into(), pid));
    }
    let (Some(out), Some(err)) = (filho.stdout.take(), filho.stderr.take()) else { return Err("sem saída do preparo".into()) };
    let rotulo = if prep.label.is_empty() { "Preparando o jogo a partir da sua cópia".to_string() } else { prep.label.clone() };
    let _ = ev.send(Ev::Fracao(chave.into(), 0.0, format!("{rotulo}. O projeto baixa as próprias ferramentas primeiro: pode levar alguns minutos sem avançar.")));
    let motivo = std::sync::Arc::new(std::sync::Mutex::new((String::new(), String::new())));
    let ler = |fluxo: Box<dyn tokio::io::AsyncRead + Unpin + Send>, chave: String, ev: mpsc::UnboundedSender<Ev>, log: PathBuf, motivo: std::sync::Arc<std::sync::Mutex<(String, String)>>| async move {
        use std::io::Write;
        let mut linhas = BufReader::new(fluxo).lines();
        let mut arq = std::fs::OpenOptions::new().create(true).append(true).open(&log).ok();
        while let Ok(Some(l)) = linhas.next_line().await {
            if let Some(a) = arq.as_mut() {
                let _ = writeln!(a, "{l}");
            }
            let t = l.trim();
            if let Some((f, texto)) = linha_de_progresso(t) {
                let _ = ev.send(Ev::Fracao(chave.clone(), f, texto));
            } else if let Some(e) = t.strip_prefix("error ").or_else(|| t.strip_prefix("@@error ")) {
                motivo.lock().unwrap_or_else(|e| e.into_inner()).0 = e.trim().to_string();
            } else if !t.is_empty() {
                motivo.lock().unwrap_or_else(|e| e.into_inner()).1 = t.chars().take(200).collect();
            }
        }
    };
    let a = tokio::spawn(ler(Box::new(out), chave.into(), ev.clone(), log.to_path_buf(), motivo.clone()));
    let b = tokio::spawn(ler(Box::new(err), chave.into(), ev.clone(), log.to_path_buf(), motivo.clone()));
    let status = filho.wait().await.map_err(|e| e.to_string())?;
    let _ = (a.await, b.await);
    if status.success() {
        return Ok(());
    }
    let m = motivo.lock().unwrap_or_else(|e| e.into_inner());
    let dito = if m.0.is_empty() { m.1.clone() } else { m.0.clone() };
    Err(if dito.is_empty() {
        format!("O preparo do port parou (código {}). O registro está em {}.", status.code().unwrap_or(-1), log.display())
    } else {
        format!("{dito} (registro em {})", log.display())
    })
}

/// O `start` de um `recomplauncher.json`, virado receita.
fn receita_do_lancador(ini: &Inicio, dir: &Path, copia: &str) -> Option<Receita> {
    let exe = ini.program.iter().filter_map(|x| rel(x)).map(|r| dir.join(r)).find(|x| x.is_file())?;
    let args: Vec<String> = ini.args.iter().map(|a| preencher(a, dir, copia)).collect();
    let env: BTreeMap<String, String> = ini.env.iter().map(|(k, v)| (k.clone(), preencher(v, dir, copia))).collect();
    // O Hookshot abre pelo instalador (`HookshotBuilder.exe --play <pasta>`), que só inicia
    // `bin\hookshot.exe` sem a pergunta de atualização e espera. Abrindo o jogo direto, do
    // mesmo jeito, a sessão acompanha o processo do jogo, não o do instalador.
    if let [play, pasta] = args.as_slice() {
        let jogo = Path::new(pasta).join("bin").join("hookshot.exe");
        if play == "--play" && exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("HookshotBuilder.exe")) && jogo.is_file() {
            return Some(Receita { exe: jogo.to_string_lossy().into_owned(), cwd: pasta.clone(), env: BTreeMap::from([("HOOKSHOT_NO_UPDATE_CHECK".to_string(), "1".to_string())]), ..Default::default() });
        }
    }
    Some(Receita { exe: exe.to_string_lossy().into_owned(), args, env, cwd: dir.to_string_lossy().into_owned(), ..Default::default() })
}

/// O que ficou pronto: a tag instalada e o que abre o jogo.
pub(super) struct Feito {
    pub tag: String,
    pub jogar: Vec<String>,
}

/// Aponta um jogo que o instalador do projeto pôs em outro lugar.
pub(super) fn adotar(p: &Port, dir: &Path, dito: &str) -> Option<Feito> {
    let exe = achar_instalado(p, dir, dito)?;
    let r = Receita { exe: exe.to_string_lossy().into_owned(), ..Default::default() };
    gravar_receita(&r);
    Some(Feito { tag: p.tag.clone(), jogar: vec![r.exe] })
}

/// Instala (ou atualiza) um port do catálogo.
pub(super) async fn instalar(p: &Port, copia: &str, dir: &Path, chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Result<Feito, String> {
    let modo = p.modo();
    if let Modo::Fora(motivo) = modo {
        return Err(format!("{motivo}."));
    }
    if p.precisa_copia() {
        if copia.is_empty() {
            return Err(format!("Falta a cópia: {}.", p.pede()));
        }
        p.confere_copia(Path::new(copia))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    let c = super::http();
    let _ = ev.send(Ev::Fracao(chave.into(), 0.0, "Procurando o pacote para Windows".into()));
    let (nome, url, sha) = pacote(&c, p).await?;
    let ext = extensao(&nome);
    let baixado = dir.join(".baixando").join(nome_repo(&nome.replace('\\', "/")));
    baixar_pacote(&url, &baixado, &sha, chave, ev).await?;

    // O pacote na pasta do port: aberto, ou o próprio programa.
    let _ = ev.send(Ev::Fracao(chave.into(), 0.65, "Abrindo o pacote".into()));
    let mut instalador: Option<PathBuf> = None;
    if ext == "exe" {
        let alvo = dir.join(baixado.file_name().ok_or("pacote sem nome")?);
        let _ = std::fs::remove_file(&alvo);
        std::fs::rename(&baixado, &alvo).map_err(|e| format!("{} está em uso: feche o jogo e tente de novo ({e})", alvo.display()))?;
        if modo == Modo::Instalador { instalador = Some(alvo) }
    } else {
        let (b, d) = (baixado.clone(), dir.to_path_buf());
        tokio::task::spawn_blocking(move || abrir_pacote(&b, &d)).await.map_err(|e| e.to_string())??;
    }
    let _ = std::fs::remove_dir_all(dir.join(".baixando"));

    // O `recomplauncher.json` do pacote vale mais que o do catálogo.
    let lancador: Option<Lancador> = std::fs::read(dir.join("recomplauncher.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).or_else(|| p.lancador.clone());
    if lancador.as_ref().is_some_and(|l| l.usa_copia()) && copia.is_empty() {
        return Err(format!("Falta a cópia: {}. Aperte Y para dizer onde ela está e instale de novo.", p.pede()));
    }

    if let Some(prep) = lancador.as_ref().and_then(|l| l.prepare.as_ref()) {
        let logs = dir.join("logs");
        let _ = std::fs::create_dir_all(&logs);
        rodar_preparo(prep, dir, copia, chave, &logs.join(format!("preparo-{}.log", super::agora())), ev).await?;
    } else if modo == Modo::Instalador {
        let programa = instalador.or_else(|| rel(&p.setup).and_then(|r| {
            let direto = dir.join(&r);
            if direto.is_file() { Some(direto) } else { r.file_name().and_then(|n| achar_por_nome(dir, &n.to_string_lossy(), 2, 80)) }
        })).or_else(|| super::subpastas(dir, 1, 40).into_iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
            .map(|e| e.path()).find(|x| extensao(&x.to_string_lossy()) == "exe" && nome_de_instalador(&x.to_string_lossy())))
            .ok_or("O pacote abriu, mas não achei o instalador do projeto dentro dele.")?;
        // O instalador pede a cópia na janela dele: o caminho achado já fica pronto para colar.
        let colado = !copia.is_empty() && Path::new(copia).exists() && crate::sources::set_clipboard_text(copia);
        let _ = ev.send(Ev::Fracao(chave.into(), 0.75, if colado {
            "O instalador do projeto está aberto. O caminho da sua cópia está copiado: cole (Ctrl+V) quando ele pedir".into()
        } else {
            "O instalador do projeto está aberto: siga as etapas na janela dele".into()
        }));
        rodar_com_janela(&programa, chave, ev).await?;
        if let Some(falta) = p.faz.iter().find(|m| rel(m).is_some_and(|r| !dir.join(r).exists())) {
            return Err(format!("O setup do projeto fechou sem terminar (falta {falta}). Instale de novo para abrir o setup outra vez."));
        }
    } else if p.como == "folder" {
        let _ = ev.send(Ev::Fracao(chave.into(), 0.8, "Preparando a sua cópia".into()));
        let (p2, c2, d2, k2, e2) = (p.clone(), PathBuf::from(copia), dir.to_path_buf(), chave.to_string(), ev.clone());
        tokio::task::spawn_blocking(move || entregar_na_pasta(&p2, &c2, &d2, &k2, &e2)).await.map_err(|e| e.to_string())??;
    }

    // Como o jogo abre.
    let receita = if let Some(ini) = lancador.as_ref().and_then(|l| l.start.as_ref()) {
        receita_do_lancador(ini, dir, copia).ok_or_else(|| format!("O pacote não tem o programa de jogar ({}).", ini.program.join(", ")))?
    } else if modo == Modo::Instalador && !p.depois.is_empty() {
        let exe = achar_instalado(p, dir, "").ok_or_else(|| format!(
            "O instalador fechou, mas não achei {} nas pastas de sempre. Aperte Y e diga em que pasta ele instalou o jogo.", p.depois))?;
        Receita { exe: exe.to_string_lossy().into_owned(), ..Default::default() }
    } else {
        let exe = programa(p, dir).ok_or_else(|| if p.start.is_empty() { "O pacote abriu, mas não achei o executável do jogo dentro dele.".to_string() } else { format!("O pacote abriu, mas não tem {}.", p.start) })?;
        let mut r = Receita { exe: exe.to_string_lossy().into_owned(), ..Default::default() };
        match p.como.as_str() {
            "flag" => {
                if !p.flag.is_empty() { r.args.push(p.flag.clone()) }
                r.args.push(copia.to_string());
            }
            "env" if !p.env.is_empty() => { r.env.insert(p.env.clone(), copia.to_string()); }
            _ => {}
        }
        r.args.extend(p.args.split_whitespace().map(str::to_string));
        // O jogo pede a cópia no menu dele: o caminho achado vai junto na primeira abertura.
        if !matches!(p.como.as_str(), "folder" | "flag" | "env") && !copia.is_empty() {
            r.colar = copia.to_string();
        }
        r
    };
    if extensao(&receita.exe) == "exe" {
        gravar_receita(&receita);
    }
    let _ = ev.send(Ev::Fracao(chave.into(), 1.0, "Pronto".into()));
    Ok(Feito { tag: p.tag.clone(), jogar: vec![receita.exe] })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMOSTRA: &str = r#"{"origins":[{"id":"n64","name":"Nintendo 64"},{"id":"switch2","name":"Nintendo Switch 2"}],"apps":[
      {"id":"hookshot","name":"Hookshot","game":"The Legend of Zelda: Ocarina of Time","origin":"switch2","repo":"NotRexed/Hookshot","version":"2.1.0","tag":"v2.1.0",
       "stars":7311,"size":"182 KB","cover":"https://x/c.jpg","systems":["windows","linux"],"assets":{"windows":"HookshotBuilder.exe"},
       "files":{"windows":{"name":"HookshotBuilder.exe","sha256":"552A"}},"support":{"sdk":"repo"}},
      {"id":"projeto-midas","name":"Midas","game":"GoldenEye 007","origin":"n64","repo":"a/midas","tag":"v1","systems":["windows"],"assets":{"windows":"Midas-*-win.zip"},
       "boot":{"kind":"portable","start":"midas.exe","files":{"how":"folder","folder":"Data","accepts":"file","contains":["baserom.u.z64"],"what":"ROM americana"}}},
      {"id":"conker","name":"Conker","game":"Conker's Bad Fur Day","origin":"n64","repo":"a/conker","tag":"v2","systems":["windows"],"assets":{"windows":"Conker.zip"},
       "boot":{"kind":"portable","start":"Conker.exe","args":"--tela cheia","files":{"how":"flag","flag":"--rom","accepts":"file"}}},
      {"id":"totk","name":"TotK","game":"Tears of the Kingdom","origin":"switch","repo":"a/totk","tag":"v0.4.0","systems":["windows"],"assets":{"windows":"TotK-Setup.zip"},
       "boot":{"kind":"installer","setup":"TotK-Setup.exe","installer":{"then_start":"totk.exe"},"files":{"how":"self"}}},
      {"id":"so-linux","name":"L","repo":"a/l","tag":"v1","systems":["linux"],"assets":{}},
      {"id":"em-breve","name":"B","repo":"a/b","tag":"v1","systems":["windows"],"soon":true,"assets":{"windows":"b.zip"}},
      {"id":"msi","name":"M","repo":"a/m","tag":"v1","systems":["windows"],"assets":{"windows":"m.msi"}},
      {"id":"../fora","name":"F","repo":"a/f","tag":"v1","systems":["windows"],"assets":{"windows":"f.zip"}}]}"#;

    #[test]
    fn le_o_catalogo_e_classifica() {
        let ports = ler(AMOSTRA);
        assert_eq!(ports.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["hookshot", "projeto-midas", "conker", "totk", "msi"]);
        let h = &ports[0];
        assert_eq!((h.plataforma.as_str(), h.tag.as_str(), h.arquivo.as_str(), h.sha256.as_str()), ("Nintendo Switch 2", "v2.1.0", "HookshotBuilder.exe", "552a"));
        assert!(h.sdk_repo && h.modo() == Modo::Pronto && !h.precisa_copia(), "sem o manifesto, é só o programa");
        let midas = &ports[1];
        assert!(midas.modo() == Modo::Pronto && midas.precisa_copia() && midas.quer_arquivo() && !midas.quer_pasta());
        assert_eq!(midas.precisa, "ROM americana");
        assert_eq!(ports[3].modo(), Modo::Instalador);
        assert!(!ports[3].precisa_copia(), "o instalador do projeto pede a cópia na janela dele");
        assert!(matches!(ports[4].modo(), Modo::Fora(_)));
    }

    #[test]
    fn o_manifesto_do_hookshot_pede_a_copia_e_prepara() {
        let j = r#"{"format":1,"game":{"kind":"iso_or_folder","label":"Sua cópia de Switch 2"},
          "start":{"program":["Hookshot.AppImage","HookshotBuilder.exe"],"args":["--play","{home}/Games/Hookshot"]},
          "prepare":{"program":["Hookshot.AppImage","HookshotBuilder.exe"],"args":["--cli","--prepare","--game","{game}"],"label":"Building","timeout":7200}}"#;
        let mut h = ler(AMOSTRA).remove(0);
        h.lancador = serde_json::from_str(j).ok();
        assert!(h.lancador.is_some());
        assert!(h.modo() == Modo::Preparo && h.precisa_copia() && h.quer_arquivo() && h.quer_pasta());
        assert_eq!(h.pede(), "Sua cópia de Switch 2");

        // O `--play` vira o próprio jogo, na pasta que o projeto usa.
        let dir = std::env::temp_dir().join(format!("vitrine-rl-hookshot-{}", std::process::id()));
        let jogo = dir.join("Games/Hookshot");
        std::fs::create_dir_all(jogo.join("bin")).unwrap();
        std::fs::write(dir.join("HookshotBuilder.exe"), b"MZ").unwrap();
        let ini = Inicio { program: vec!["Hookshot.AppImage".into(), "HookshotBuilder.exe".into()], args: vec!["--play".into(), jogo.to_string_lossy().into_owned()], ..Default::default() };
        let antes = receita_do_lancador(&ini, &dir, "").unwrap();
        assert!(antes.exe.ends_with("HookshotBuilder.exe") && antes.args[0] == "--play", "sem o jogo construído, o instalador");
        std::fs::write(jogo.join("bin/hookshot.exe"), b"MZ").unwrap();
        let r = receita_do_lancador(&ini, &dir, "").unwrap();
        assert!(r.exe.ends_with(r"bin\hookshot.exe") && r.args.is_empty());
        assert_eq!(r.env.get("HOOKSHOT_NO_UPDATE_CHECK").map(String::as_str), Some("1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progresso_caminhos_e_programa_string() {
        assert_eq!(linha_de_progresso("progress 0.4 Unpacking menu art"), Some((0.4, "Unpacking menu art".into())));
        assert_eq!(linha_de_progresso("progress 1"), Some((1.0, String::new())));
        assert_eq!(linha_de_progresso("progresso 0.4"), None);
        let i: Inicio = serde_json::from_str(r#"{"program":"jogo.exe"}"#).unwrap();
        assert_eq!(i.program, ["jogo.exe"]);
        assert!(rel("../fora.exe").is_none() && rel(r"C:\x.exe").is_none() && rel("bin/jogo.exe").is_some());
        let dir = Path::new(r"D:\Recomp\x");
        assert_eq!(preencher("{install}/user/save", dir, ""), r"D:\Recomp\x\user\save");
        assert_eq!(preencher("--iso={game}", dir, r"E:\a b.iso"), r"--iso=E:\a b.iso");
        assert_eq!((extensao("A.TAR.GZ"), extensao("x.Zip"), extensao("sem")), ("tgz".into(), "zip".into(), String::new()));
    }

    #[test]
    fn pacote_com_pasta_por_cima_e_a_copia_no_lugar() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("vitrine-rl-pacote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let zip_em = base.join("p.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_em).unwrap());
            for (n, d) in [("Midas-1.0/midas.exe", &b"MZ"[..]), ("Midas-1.0/Data/leia.txt", b"x"), ("Midas-1.0/tools/setup-helper.exe", b"MZ")] {
                z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        let dir = base.join("midas");
        std::fs::create_dir_all(dir.join("Data")).unwrap();
        std::fs::write(dir.join("Data/save.bin"), b"save").unwrap();
        abrir_pacote(&zip_em, &dir).unwrap();
        assert!(dir.join("midas.exe").is_file() && dir.join("Data/leia.txt").is_file(), "a pasta única de cima sai");
        assert_eq!(std::fs::read(dir.join("Data/save.bin")).unwrap(), b"save", "o que o jogo criou fica");
        assert!(!dir.join(".abrindo").exists());

        let ports = ler(AMOSTRA);
        let midas = &ports[1];
        assert_eq!(programa(midas, &dir), Some(dir.join("midas.exe")));
        let rom = base.join("GoldenEye 007 (USA).z64");
        std::fs::write(&rom, b"rom").unwrap();
        assert!(midas.confere_copia(&rom).is_ok() && midas.confere_copia(&base).is_err());
        let (tx, _rx) = mpsc::unbounded_channel();
        entregar_na_pasta(midas, &rom, &dir, "projeto-midas", &tx).unwrap();
        assert_eq!(std::fs::read(dir.join("Data/baserom.u.z64")).unwrap(), b"rom", "a ROM entra com o nome que o jogo lê");
        // Sem perfil, o executável é o de nome parecido, não a ferramenta.
        let sem = Port { nome: "Midas".into(), ..Default::default() };
        assert_eq!(programa(&sem, &dir), Some(dir.join("midas.exe")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn receita_guardada_abre_o_port() {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::WaitForSingleObject;
        let win = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
        let dir = std::env::temp_dir().join(format!("vitrine-rl-receita-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("jogo.exe");
        std::fs::copy(win.join("System32/where.exe"), &exe).unwrap();
        let r = Receita { exe: exe.to_string_lossy().into_owned(), args: vec!["where".into()], ..Default::default() };
        gravar_receita(&r);
        let lida = receita(&r.exe.to_uppercase()).expect("a receita deste alvo, em qualquer caixa");
        assert_eq!(lida, r);
        assert!(receita(r"C:\outro\jogo.exe").is_none() && receita("steam://run/1").is_none());
        let h = abrir(&lida).unwrap();
        unsafe {
            assert_eq!(WaitForSingleObject(h, 5000).0, 0);
            CloseHandle(h).unwrap();
        }
        let _ = std::fs::remove_file(arquivo_receita(&r.exe));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
