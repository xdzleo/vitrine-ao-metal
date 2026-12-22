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
//! O QUE FICA DE FORA, e a linha diz: projetos só no GitLab e pacotes que não são de Windows.
//!
//! O PERFIL DE HOJE (`launcher`: os arquivos pedidos, o preparo, os ajustes) é lido em
//! `entradas.rs`. O antigo (`boot`) saiu do catálogo em dezembro de 2026; os campos dele
//! continuam lidos aqui para o caso de voltar, e ficam vazios até lá.
use super::entradas::{self, Copias, Entrada, Inicio, Lancador, Lugares};
use super::{achar, ajustes, casa, disco, nome_repo, texto, Obra};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) const CATALOGO: &str = "https://recomplauncher.com/pc-catalog.json";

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
    /// `config` + `settings` do perfil: os ajustes que a pessoa muda pela aba (ver `ajustes`).
    pub ajustes: Option<Value>,
    /// O port saiu do catálogo e continua instalado aqui: a linha fica, para jogar.
    pub fora: bool,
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
            nota: { let n = s(boot, "player_note"); if n.is_empty() { s(a, "player_note") } else { n } },
            passos: lista(a, "setup_steps"),
            sdk_repo: a.get("support").map(|x| s(x, "sdk")) .as_deref() == Some("repo"),
            lancador: a.get("launcher").and_then(Lancador::ler),
            gitlab: s(a, "host") == "gitlab",
            // No perfil de arranque; os projetos que seguem o formato deles trazem no `launcher`.
            ajustes: boot.get("settings").filter(|x| x.get("settings").is_some()).cloned()
                .or_else(|| a.get("launcher").filter(|l| l.get("settings").is_some())
                    .map(|l| serde_json::json!({"config": l["config"], "settings": l["settings"], "made_on_first_start": l["made_on_first_start"]})))
                // Só o que a folha sabe mostrar conta como ajuste.
                .filter(|v| ajustes::ler(v).is_some()),
            fora: false,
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
        // Sem resposta agora (limite do GitHub): o da versão anterior serve, e o do pacote
        // confere na instalação. Sem perfil nenhum, o port passaria a ser "só o programa".
        p.lancador = texto(c, &url).await.and_then(|j| Lancador::do_texto(j.as_bytes()))
            .or_else(|| antes.iter().find(|a| a.id == p.id).and_then(|a| a.lancador.clone()));
    }
    Some(ports)
}

fn extensao(nome: &str) -> String {
    let n = nome.to_ascii_lowercase();
    if n.ends_with(".tar.gz") { return "tgz".into() }
    n.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default()
}

/// Caminho do perfil, seguro dentro da pasta do port: relativo, sem `..`.
pub(super) fn rel(p: &str) -> Option<PathBuf> {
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
        if self.fora {
            return Modo::Fora("O projeto saiu do catálogo: não há mais de onde instalar ou atualizar");
        }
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
        if !matches!(ext.as_str(), "zip" | "7z" | "rar" | "tgz" | "exe" | "msi") {
            return Modo::Fora("O pacote não é para Windows (ou é de um tipo que o Tungsten não abre); instale pelo site do projeto");
        }
        if ext == "msi" {
            return Modo::Instalador;
        }
        if let Some(l) = &self.lancador {
            if l.prepare.as_ref().is_some_and(Inicio::tem_de_windows) { return Modo::Preparo }
            if l.start.as_ref().is_some_and(Inicio::tem_de_windows) { return Modo::Pronto }
        }
        if self.tipo == "installer" || !self.setup.is_empty() || (ext == "exe" && self.tipo.is_empty() && nome_de_instalador(self.pacote())) {
            return Modo::Instalador;
        }
        Modo::Pronto
    }

    /// O port pede a cópia na janela dele (ou num builder próprio), e não ao Tungsten: o
    /// pacote instalado ainda não é o jogo. Sem perfil no catálogo, todo port de console
    /// é assim; os de PC sem perfil costumam ser jogos livres, que não pedem nada.
    pub fn pede_sozinho(&self) -> bool {
        // Com perfil: quem recebe a cópia do Tungsten, ou tem preparo, não pede sozinho.
        if self.fora || self.lancador.as_ref().is_some_and(|l| l.usa_copia() || l.prepare.is_some()) {
            return false;
        }
        match self.como.as_str() {
            "self" | "unknown" | "setup" => true,
            "" => !matches!(self.plataforma.as_str(), "" | "PC" | "Other"),
            _ => false,
        }
    }

    /// O perfil que pede arquivos à pessoa.
    fn com_entradas(&self) -> Option<&Lancador> {
        self.lancador.as_ref().filter(|l| l.usa_copia())
    }

    /// A cópia principal pedida pelo perfil.
    fn principal(&self) -> Option<&Entrada> {
        self.com_entradas().and_then(Lancador::principal)
    }

    /// O nome da cópia principal entre os arquivos da pessoa.
    pub fn id_da_copia(&self) -> &str {
        self.principal().map(|e| e.id.as_str()).unwrap_or("game")
    }

    /// A instalação precisa saber onde está a cópia antes de começar.
    pub fn precisa_copia(&self) -> bool {
        if let Some(l) = self.com_entradas() {
            return !l.faltam(&Copias::new(), None).is_empty();
        }
        self.modo() == Modo::Pronto && matches!(self.como.as_str(), "folder" | "flag" | "env")
    }

    /// O próximo arquivo que falta, em palavras. Vazio: tem tudo o que a instalação pede.
    pub fn falta(&self, copias: &Copias, dir: &Path) -> String {
        match self.com_entradas() {
            Some(l) => l.faltam(copias, Some(dir)).first().map(|e| e.rotulo.clone()).unwrap_or_default(),
            None if self.precisa_copia() && !copias.contains_key("game") => { let p = self.pede(); if p.is_empty() { "o jogo".into() } else { p } }
            None => String::new(),
        }
    }

    /// Para qual dos arquivos pedidos este caminho é. O erro diz por que não serve.
    pub fn recebe(&self, caminho: &Path, copias: &Copias, dir: &Path) -> Result<String, String> {
        match self.com_entradas() {
            Some(l) => l.recebe(caminho, copias, Some(dir)),
            None => self.confere_copia(caminho).map(|()| "game".to_string()),
        }
    }

    /// Os arquivos que a pessoa deu, com o rótulo de cada um (fora a cópia principal).
    pub fn outros_arquivos(&self, copias: &Copias) -> Vec<(String, String)> {
        let principal = self.id_da_copia();
        self.lancador.as_ref().into_iter().flat_map(|l| &l.entradas).filter(|e| e.id != principal)
            .filter_map(|e| copias.get(&e.id).map(|p| (e.rotulo.clone(), p.to_string_lossy().into_owned()))).collect()
    }

    /// O que o preparo instala com o aceite de quem instala.
    pub fn aceites(&self) -> Vec<String> {
        self.lancador.as_ref().and_then(|l| l.prepare.as_ref()).map(|p| p.aceites.clone()).unwrap_or_default()
    }

    /// O jogo recebe o caminho da cópia a cada abertura: sem ela, abre para dar erro.
    pub fn joga_com_copia(&self) -> bool {
        self.lancador.as_ref().is_some_and(|l| l.joga_com_copia() && !l.faltam(&Copias::new(), None).is_empty()) || matches!(self.como.as_str(), "flag" | "env")
    }

    /// As extensões em que a cópia vem, ditas pelo perfil.
    pub fn extensoes(&self) -> Vec<&str> {
        self.principal().map(|e| e.extensoes()).unwrap_or_default()
    }

    /// Os códigos do disco ou do cartucho deste jogo (BLUS31197).
    pub fn codigos(&self) -> &[String] {
        self.principal().map(|e| e.confere.ids.as_slice()).unwrap_or(&[])
    }

    /// Dá para conferir uma pasta: o perfil diz o que ela tem.
    pub fn confere_pasta(&self) -> bool {
        match self.principal() {
            Some(e) => !e.confere.arquivo.is_empty() || !e.contem.is_empty(),
            None => !self.contem.is_empty(),
        }
    }

    /// A cópia é um arquivo (ROM, imagem de disco), uma pasta, ou qualquer um.
    pub fn quer_arquivo(&self) -> bool {
        match self.principal() {
            Some(e) => e.aceita_arquivo(),
            // Quem lê uma pasta mas diz como a imagem se extrai aceita a imagem: o Tungsten a extrai.
            None => self.aceita.contains("file") || self.aceita.contains("iso") || self.aceita.is_empty() || self.extrai(),
        }
    }

    /// A imagem do disco é extraída aqui (Xbox, Xbox 360, PS2, PSP).
    pub fn extrai(&self) -> bool {
        matches!(self.extrair.as_str(), "xdvdfs" | "iso9660")
    }

    /// Os nomes pelos quais o programa do jogo é reconhecido.
    pub(super) fn nomes(&self) -> Vec<&str> {
        let repo = self.repo.rsplit('/').next().unwrap_or("");
        [self.nome.as_str(), self.jogo.as_str(), repo, self.id.as_str()].into_iter().filter(|n| !n.is_empty()).collect()
    }
    pub fn quer_pasta(&self) -> bool {
        match self.principal() {
            Some(e) => e.aceita_pasta(),
            None => self.aceita.contains("folder"),
        }
    }

    /// O que a pessoa precisa ter, em palavras.
    pub fn pede(&self) -> String {
        // Vários arquivos obrigatórios (os discos, a atualização, as chaves): todos.
        let todos: Vec<String> = self.com_entradas().map(|l| l.faltam(&Copias::new(), None).iter().map(|e| e.rotulo.clone()).collect()).unwrap_or_default();
        if todos.len() > 1 { return todos.iter().enumerate().map(|(i, t)| format!("{}. {t}", i + 1)).collect::<Vec<_>>().join("  ") }
        self.principal().map(|e| e.rotulo.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| self.precisa.clone())
    }

    /// A cópia escolhida serve? O erro diz o que falta.
    pub fn confere_copia(&self, copia: &Path) -> Result<(), String> {
        if let Some(e) = self.principal() { return e.serve(copia) }
        if !copia.exists() {
            return Err("Esse caminho não existe.".into());
        }
        if copia.is_file() && !self.quer_arquivo() {
            return Err("Este port lê uma pasta com os arquivos do jogo, não um arquivo só.".into());
        }
        if copia.is_dir() && !self.quer_pasta() {
            return Err("Este port lê um arquivo (a ROM ou a imagem do disco), não uma pasta.".into());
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
    pacote_da_release(c, p).await
}

/// O pacote como a release o tem AGORA: pelo nome do catálogo, ou pelo padrão dele.
async fn pacote_da_release(c: &reqwest::Client, p: &Port) -> Result<(String, String, String), String> {
    let mut url = reqwest::Url::parse(&format!("https://api.github.com/repos/{}/releases/tags/", p.repo)).map_err(|e| e.to_string())?;
    url.path_segments_mut().map_err(|_| "endereço inválido")?.pop_if_empty().push(&p.tag);
    let json = texto(c, url.as_str()).await.ok_or("O GitHub não respondeu agora (limite de consultas por hora); tente de novo em alguns minutos.")?;
    let r: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    escolher_pacote(&r, p).ok_or_else(|| format!("A release {} não tem o pacote {}.", p.tag, p.pacote()))
}

fn escolher_pacote(release: &Value, p: &Port) -> Option<(String, String, String)> {
    let ruim = |n: &str| { let n = n.to_ascii_lowercase(); ["debug", "symbols", ".pdb", "source", ".sha256", ".sig", ".asc"].iter().any(|x| n.contains(x)) };
    let assets: Vec<&Value> = release["assets"].as_array().into_iter().flatten().collect();
    let nome = |a: &Value| a["name"].as_str().unwrap_or("").to_string();
    let achado = assets.iter().find(|a| !p.arquivo.is_empty() && nome(a) == p.arquivo)
        .or_else(|| assets.iter().find(|a| !p.glob.is_empty() && casa(&p.glob, &nome(a)) && !ruim(&nome(a))))?;
    let sha = achado["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_ascii_lowercase();
    Some((nome(achado), s(achado, "browser_download_url"), sha))
}

/// Por que o download não serviu.
enum Falha {
    /// O endereço do catálogo já não existe, ou o arquivo de lá não é o que ele diz: a release
    /// pode ter mudado depois do catálogo (as "nightly" trocam os arquivos na mesma tag).
    Mudou(String),
    Outra(String),
}

impl Falha {
    fn texto(self) -> String {
        match self { Falha::Mudou(t) | Falha::Outra(t) => t }
    }
}

/// Baixa para o disco, dizendo o andamento, e confere o SHA-256.
async fn baixar_pacote(url: &str, destino: &Path, sha: &str, obra: &Obra) -> Result<(), Falha> {
    let r = baixar_para(url, destino, sha, obra).await;
    if r.is_err() { let _ = std::fs::remove_file(destino); }
    r
}

async fn baixar_para(url: &str, destino: &Path, sha: &str, obra: &Obra) -> Result<(), Falha> {
    use sha2::Digest;
    use std::io::Write;
    // Sem limite para o total (há pacotes de vários GB), mas uma conexão muda não segura a
    // instalação para sempre.
    let c = reqwest::Client::builder().user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(30)).read_timeout(std::time::Duration::from_secs(60)).build().unwrap_or_default();
    let r = c.get(url).send().await.map_err(|e| Falha::Outra(format!("não baixou o pacote: {e}")))?;
    if matches!(r.status().as_u16(), 404 | 410) {
        return Err(Falha::Mudou("O pacote não está mais no endereço da release.".into()));
    }
    let mut r = r.error_for_status().map_err(|e| Falha::Outra(format!("não baixou o pacote: {e}")))?;
    let total = r.content_length().unwrap_or(0);
    if let Some(d) = destino.parent() {
        std::fs::create_dir_all(d).map_err(|e| Falha::Outra(format!("não deu para criar {}: {e}", d.display())))?;
        if let Some(livre) = crate::download::livre_no_volume(d).filter(|l| *l < total.saturating_add(256 << 20)) {
            return Err(Falha::Outra(format!("Falta espaço em disco: o pacote tem {} MB e há {} MB livres.", total >> 20, livre >> 20)));
        }
    }
    let mut arq = std::fs::File::create(destino).map_err(|e| Falha::Outra(format!("{}: {e}", destino.display())))?;
    let mut soma = sha2::Sha256::new();
    let (mut feito, mut dito) = (0u64, u64::MAX);
    while let Some(pedaco) = r.chunk().await.map_err(|e| Falha::Outra(format!("o download parou: {e}")))? {
        arq.write_all(&pedaco).map_err(|e| Falha::Outra(format!("não deu para gravar o pacote: {e}")))?;
        soma.update(&pedaco);
        feito += pedaco.len() as u64;
        let pct = if total > 0 { feito * 100 / total } else { feito >> 22 };
        if pct != dito {
            dito = pct;
            let texto = if total >= 1 << 20 { format!("Baixando o pacote: {} de {} MB", feito >> 20, total >> 20) } else if total > 0 { format!("Baixando o pacote ({} KB)", total >> 10) } else { format!("Baixando o pacote: {} MB", feito >> 20) };
            obra.diz(if total > 0 { feito as f32 / total as f32 * 0.6 } else { 0.0 }, texto);
        }
    }
    if total > 0 && feito != total {
        return Err(Falha::Outra("o download parou antes do fim.".into()));
    }
    let obtido: String = soma.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if sha.len() == 64 && obtido != sha {
        return Err(Falha::Mudou("O pacote baixado não confere com o SHA-256 da release: nada foi instalado. Tente de novo.".into()));
    }
    Ok(())
}

/// O pacote de um endereço, dentro de `dir/.baixando`, com o SHA-256 quando se sabe qual é.
pub(super) async fn baixar_de(url: &str, nome: &str, sha: &str, dir: &Path, obra: &Obra) -> Result<PathBuf, String> {
    let destino = pasta_do_download(dir, nome)?;
    baixar_pacote(url, &destino, sha, obra).await.map(|()| destino).map_err(Falha::texto)
}

fn pasta_do_download(dir: &Path, nome: &str) -> Result<PathBuf, String> {
    let pasta = dir.join(".baixando");
    // O que uma instalação interrompida deixou não fica ocupando disco.
    let _ = std::fs::remove_dir_all(&pasta);
    rel(nome_repo(&nome.replace('\\', "/"))).map(|n| pasta.join(n)).ok_or_else(|| "O nome do pacote não é válido.".to_string())
}

/// O pacote do port no disco: o do catálogo e, se a release mudou depois dele, o de agora.
async fn obter(c: &reqwest::Client, p: &Port, dir: &Path, obra: &Obra) -> Result<PathBuf, String> {
    let (nome, url, sha) = pacote(c, p).await?;
    let destino = pasta_do_download(dir, &nome)?;
    let motivo = match baixar_pacote(&url, &destino, &sha, obra).await {
        Ok(()) => return Ok(destino),
        Err(Falha::Outra(t)) => return Err(t),
        Err(Falha::Mudou(t)) => t,
    };
    // Só com o SHA-256 que o próprio GitHub dá para o arquivo de agora.
    let (nome, url, sha) = pacote_da_release(c, p).await.ok().filter(|(_, u, h)| h.len() == 64 && !u.is_empty()).ok_or(motivo)?;
    baixar_de(&url, &nome, &sha, dir, obra).await
}

fn tar() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join("tar.exe")
}

pub(super) const PAROU: &str = "Instalação cancelada.";

/// O `tar.exe` do Windows (libarchive) abre zip, 7z, rar, tar.gz e imagens ISO 9660.
fn abrir_com_tar(arquivo: &Path, destino: &Path, obra: &Obra) -> Result<(), String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    let mut filho = std::process::Command::new(tar()).arg("-xf").arg(arquivo).arg("-C").arg(destino).creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn()
        .map_err(|e| format!("não deu para abrir o pacote: {e}"))?;
    let erros = filho.stderr.take().map(|mut e| std::thread::spawn(move || { let mut b = Vec::new(); let _ = e.read_to_end(&mut b); b }));
    let status = loop {
        if let Some(s) = filho.try_wait().map_err(|e| e.to_string())? { break s }
        if obra.parou() {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err(PAROU.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    };
    if status.success() {
        return Ok(());
    }
    let saida = erros.and_then(|t| t.join().ok()).unwrap_or_default();
    let motivo = String::from_utf8_lossy(&saida).lines().last().unwrap_or("").trim().to_string();
    Err(format!("não deu para abrir {}: {motivo}", arquivo.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
}

fn abrir_zip(arquivo: &Path, destino: &Path, obra: &Obra) -> Result<(), String> {
    let f = std::fs::File::open(arquivo).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| format!("pacote inválido: {e}"))?;
    std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        if obra.parou() { return Err(PAROU.into()) }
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

/// Um arquivo que a troca vai mexer e outro programa segura aberto (o jogo rodando).
fn preso(de: &Path, para: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(de).into_iter().flatten().flatten() {
        let (origem, alvo) = (e.path(), para.join(e.file_name()));
        if origem.is_dir() {
            if let Some(p) = alvo.is_dir().then(|| preso(&origem, &alvo)).flatten() { return Some(p) }
        } else if alvo.is_file() {
            liberar(&alvo);
            // 32: violação de compartilhamento.
            if std::fs::OpenOptions::new().write(true).open(&alvo).is_err_and(|e| e.raw_os_error() == Some(32)) { return Some(alvo) }
        }
    }
    None
}

/// O atributo de somente leitura, que muitos pacotes trazem, impede apagar e trocar o arquivo.
fn liberar(p: &Path) {
    if let Ok(m) = std::fs::metadata(p) {
        let mut q = m.permissions();
        if q.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            q.set_readonly(false);
            let _ = std::fs::set_permissions(p, q);
        }
    }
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
            // Era um arquivo na versão de antes e agora é uma pasta.
            if alvo.is_file() { liberar(&alvo); let _ = std::fs::remove_file(&alvo); }
        } else if alvo.is_file() {
            liberar(&alvo);
            std::fs::remove_file(&alvo).map_err(|e| format!("{} está em uso: feche o jogo e tente de novo ({e})", alvo.display()))?;
        }
        std::fs::rename(&origem, &alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
    }
    Ok(())
}

/// Abre o pacote na pasta do port. Uma pasta única por cima (`Jogo-1.2/`) sai. `guardar`: os
/// arquivos de ajustes que a pessoa já tem e o pacote não pode trocar. Devolve o programa de
/// jogar DESTE pacote: na pasta pode haver o da versão anterior, com outro nome.
pub(super) fn abrir_pacote(arquivo: &Path, dir: &Path, nomes: &[&str], guardar: &[PathBuf], obra: &Obra) -> Result<Option<PathBuf>, String> {
    let tmp = dir.join(".abrindo");
    let _ = std::fs::remove_dir_all(&tmp);
    let feito = (|| {
        if extensao(&arquivo.to_string_lossy()) == "zip" {
            // Método de compressão que a nossa leitura não tem (LZMA, Deflate64): o tar tenta.
            if abrir_zip(arquivo, &tmp, obra).is_err() {
                if obra.parou() { return Err(PAROU.to_string()) }
                let _ = std::fs::remove_dir_all(&tmp);
                abrir_com_tar(arquivo, &tmp, obra)?;
            }
        } else {
            abrir_com_tar(arquivo, &tmp, obra)?;
        }
        let dentro: Vec<PathBuf> = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        let raiz = match dentro.as_slice() {
            [] => return Err("O pacote está vazio.".to_string()),
            [unica] if unica.is_dir() => unica.clone(),
            _ => tmp.clone(),
        };
        let jogo = achar::find_exe(&raiz, nomes);
        for g in guardar.iter().filter(|g| dir.join(g).is_file()) {
            let _ = std::fs::remove_file(raiz.join(g));
        }
        // Antes de mexer no primeiro arquivo: com o jogo aberto, a troca parava no meio e
        // deixava metade de cada versão.
        if let Some(p) = preso(&raiz, dir) {
            return Err(format!("{} está em uso: feche o jogo e tente de novo. Nada foi mudado.", p.display()));
        }
        if obra.parou() { return Err(PAROU.to_string()) }
        mesclar(&raiz, dir)?;
        Ok(jogo)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    feito
}

/* --------------------------------------------------------- a cópia */

/// Daqui para cima o arquivo é um disco ou uma ROM grande, que o jogo só lê: um vínculo serve.
const VINCULO: u64 = 64 << 20;

/// Copia um arquivo; os grandes, no mesmo disco, viram um vínculo (não ocupa espaço de novo).
/// OS PEQUENOS SÃO SEMPRE COPIADOS: o vínculo é o próprio arquivo da pessoa, e o port que grava
/// num .ini ou num save da pasta mudava o original dela.
fn copiar_arquivo(de: &Path, para: &Path, obra: &Obra) -> Result<(), String> {
    use std::io::{Read, Write};
    let falhou = |e: std::io::Error| format!("não deu para copiar {}: {e}", de.display());
    if let Some(d) = para.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let m = std::fs::metadata(de).map_err(falhou)?;
    if para.exists() {
        if std::fs::metadata(para).is_ok_and(|b| m.len() == b.len() && m.modified().ok() == b.modified().ok()) { return Ok(()) }
        liberar(para);
        std::fs::remove_file(para).map_err(|e| format!("{} está em uso: feche o jogo e tente de novo ({e})", para.display()))?;
    }
    if m.len() >= VINCULO && std::fs::hard_link(de, para).is_ok() {
        return Ok(());
    }
    // Ao lado, e o nome certo só no fim: uma cópia interrompida não passa por inteira.
    let tmp = para.with_file_name(format!("{}.parte", para.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    let copiar = || {
        if m.len() < VINCULO {
            std::fs::copy(de, &tmp).map_err(falhou)?;
            liberar(&tmp);
            return Ok(());
        }
        let (mut origem, mut destino) = (std::fs::File::open(de).map_err(falhou)?, std::fs::File::create(&tmp).map_err(falhou)?);
        let (mut buf, mut feito) = (vec![0u8; 4 << 20], 0u64);
        loop {
            if obra.parou() { return Err(PAROU.to_string()) }
            let n = origem.read(&mut buf).map_err(falhou)?;
            if n == 0 { break }
            destino.write_all(&buf[..n]).map_err(falhou)?;
            feito += n as u64;
            obra.diz_as_vezes(0.65 + feito as f32 / m.len().max(1) as f32 * 0.3, || format!("Copiando a sua cópia: {} de {} MB", feito >> 20, m.len() >> 20));
        }
        if let Ok(t) = m.modified() { let _ = destino.set_modified(t); }
        Ok(())
    };
    let feito = copiar().and_then(|()| std::fs::rename(&tmp, para).map_err(falhou));
    if feito.is_err() { let _ = std::fs::remove_file(&tmp); }
    feito
}

/// Quanto uma cópia ocupa de verdade: os grandes, no mesmo disco, não ocupam.
fn bytes_a_copiar(de: &Path, para: &Path, mesmo_disco: bool) -> u64 {
    std::fs::read_dir(de).into_iter().flatten().flatten().map(|e| {
        let Ok(m) = e.metadata() else { return 0 };
        let alvo = para.join(e.file_name());
        if m.is_dir() { bytes_a_copiar(&e.path(), &alvo, mesmo_disco) }
        else if (mesmo_disco && m.len() >= VINCULO) || std::fs::metadata(&alvo).is_ok_and(|a| a.len() == m.len()) { 0 }
        else { m.len() }
    }).sum()
}

fn copiar_tudo(de: &Path, para: &Path, n: &mut u64, obra: &Obra) -> Result<(), String> {
    std::fs::create_dir_all(para).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(de).map_err(|e| format!("{}: {e}", de.display()))?.flatten() {
        if obra.parou() { return Err(PAROU.into()) }
        let (origem, alvo) = (e.path(), para.join(e.file_name()));
        if origem.is_dir() {
            copiar_tudo(&origem, &alvo, n, obra)?;
        } else {
            copiar_arquivo(&origem, &alvo, obra)?;
            *n += 1;
            obra.diz_as_vezes(0.8, || format!("Copiando a sua cópia: {n} arquivos"));
        }
    }
    Ok(())
}

fn copiar_pasta(de: &Path, para: &Path, obra: &Obra) -> Result<(), String> {
    let normal = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (a, b) = (normal(de), normal(para));
    if a == b { return Ok(()) }
    // A pasta do port dentro da do jogo: a cópia entraria nela mesma até encher o disco.
    if b.starts_with(&format!("{a}\\")) {
        return Err("A pasta do port está dentro da pasta da sua cópia: mova uma delas e tente de novo.".into());
    }
    let mesmo_disco = de.components().next() == para.components().next();
    let precisa = bytes_a_copiar(de, para, mesmo_disco);
    if let Some(livre) = crate::download::livre_no_volume(para).filter(|l| *l < precisa.saturating_add(256 << 20)) {
        return Err(format!("Falta espaço para copiar o jogo: precisa de {} MB e há {} MB livres.", precisa >> 20, livre >> 20));
    }
    copiar_tudo(de, para, &mut 0, obra)
}

/// Extrai a imagem do disco da pessoa para `destino`, dizendo o andamento.
fn extrair_imagem(tipo: &str, contem: &[String], imagem: &Path, destino: &Path, obra: &Obra) -> Result<(), String> {
    // De qual imagem a pasta veio: o que já está lá só vale se for a mesma.
    let marca = destino.with_file_name(format!(".{}.origem", destino.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    let m = std::fs::metadata(imagem).map_err(|e| format!("{}: {e}", imagem.display()))?;
    let desta = format!("{}|{}|{:?}", imagem.display(), m.len(), m.modified().ok());
    let a_mesma = std::fs::read_to_string(&marca).is_ok_and(|t| t == desta);
    let precisa = disco::size(imagem, tipo).map_err(|e| format!("Não deu para ler a imagem do disco: {e}"))?;
    if let Some(livre) = crate::download::livre_no_volume(destino).filter(|_| !a_mesma) {
        if livre < precisa.saturating_add(256 << 20) {
            return Err(format!("Falta espaço para extrair o disco: precisa de {} MB e há {} MB livres.", precisa >> 20, livre >> 20));
        }
    }
    std::fs::create_dir_all(destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    let _ = std::fs::write(&marca, &desta);
    let diz = |feito: u64, total: u64| {
        let f = if total > 0 { feito as f32 / total as f32 } else { 0.0 };
        obra.diz(0.65 + f * 0.3, format!("Extraindo o disco: {} de {} MB", feito >> 20, total >> 20));
    };
    disco::unpack(imagem, tipo, destino, a_mesma, &diz, &|| obra.parou()).map_err(|e| if obra.parou() { PAROU.to_string() } else { format!("Não deu para extrair a imagem do disco: {e}") })?;
    if let Some(falta) = contem.iter().find(|c| c.contains('.') && !c.contains('*') && rel(c).is_some_and(|r| !destino.join(r).exists())) {
        return Err(format!("A imagem foi extraída, mas não tem {falta}, que o port procura: não parece ser o disco certo."));
    }
    Ok(())
}

/// Uma ROM de N64 na ordem de bytes que o .z64 usa. `None`: não é uma, ou já está nela.
fn para_z64(de: &Path) -> Option<Vec<u8>> {
    let tam = std::fs::metadata(de).ok()?.len();
    if !(0x1000..=256 << 20).contains(&tam) { return None }
    let mut b = std::fs::read(de).ok()?;
    match b[..4] {
        [0x37, 0x80, 0x40, 0x12] => b.chunks_exact_mut(2).for_each(|c| c.swap(0, 1)),
        [0x40, 0x12, 0x37, 0x80] => b.chunks_exact_mut(4).for_each(|c| c.reverse()),
        _ => return None,
    }
    Some(b)
}

const PARA_FORA: &str = "O perfil deste port aponta para fora da pasta dele.";

/// Põe cada arquivo da pessoa onde o perfil manda (`extract`, `into`, `destination`), antes do
/// preparo. Devolve o que cada marca `{input:…}` vira.
fn por_no_lugar(l: &Lancador, copias: &Copias, dir: &Path, obra: &Obra) -> Result<Copias, String> {
    let mut valores = l.valores(copias, dir);
    for e in &l.entradas {
        if obra.parou() { return Err(PAROU.into()) }
        // O que já está na pasta do port fica como está.
        let Some(origem) = valores.get(&e.id).cloned().filter(|_| copias.get(&e.id).is_some_and(|c| c.exists())) else { continue };
        if !e.extrair.is_empty() && origem.is_file() {
            let destino = pasta_extraida(e, dir)?;
            let contem: Vec<String> = std::iter::once(e.confere.arquivo.clone()).chain(e.contem.iter().cloned()).filter(|c| !c.is_empty()).collect();
            extrair_imagem(&e.extrair, &contem, &origem, &destino, obra)?;
            valores.insert(e.id.clone(), destino);
            continue;
        }
        if !e.destino.is_empty() && origem.is_file() {
            copiar_arquivo(&origem, &rel(&e.destino).map(|r| dir.join(r)).ok_or(PARA_FORA)?, obra)?;
        }
        if e.em.is_empty() || !e.extrair.is_empty() { continue }
        let pasta = entradas::pasta_de(dir, &e.em).ok_or(PARA_FORA)?;
        if origem.is_dir() {
            copiar_pasta(&origem, &pasta, obra)?;
            continue;
        }
        let alvo = pasta.join(rel(&e.nome).or_else(|| origem.file_name().map(PathBuf::from)).ok_or("cópia sem nome")?);
        match alvo.extension().is_some_and(|x| x.eq_ignore_ascii_case("z64")).then(|| para_z64(&origem)).flatten() {
            Some(b) => {
                std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
                crate::update_store::atomic(&alvo, &b).map_err(|e| format!("não deu para copiar a ROM: {e}"))?;
            }
            None => copiar_arquivo(&origem, &alvo, obra)?,
        }
    }
    Ok(valores)
}

fn pasta_extraida(e: &Entrada, dir: &Path) -> Result<PathBuf, String> {
    entradas::pasta_de(dir, if e.em.is_empty() { "game-files" } else { &e.em }).ok_or_else(|| PARA_FORA.to_string())
}

/// O que cada marca vira num port já instalado (a imagem que foi extraída é a pasta).
fn valores_instalados(l: &Lancador, copias: &Copias, dir: &Path) -> Copias {
    let mut v = l.valores(copias, dir);
    for e in l.entradas.iter().filter(|e| !e.extrair.is_empty()) {
        if let Ok(p) = pasta_extraida(e, dir) {
            if p.is_dir() && v.get(&e.id).is_none_or(|x| x.is_file()) { v.insert(e.id.clone(), p); }
        }
    }
    v
}

/* ------------------------------------------- o jogo que o port ainda não tem */

/// A pasta em que o port espera os arquivos do jogo: a que traz o aviso
/// `PUT_GAME_FILES_HERE` (os ports de Xbox 360 feitos com o ReXGlue a chamam `game_data_root`).
pub(super) fn pasta_de_espera(dir: &Path) -> Option<PathBuf> {
    super::subpastas(dir, 1, 60).into_iter().find(|d| {
        std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("put_game_files_here"))
    })
}

/// Um caminho de disco (`C:\...`, `C:/...`) escrito num arquivo de ajustes do jogo aponta para
/// algo que existe fora da pasta do port: o jogo já sabe onde está a cópia.
fn copia_nos_ajustes(dir: &Path) -> bool {
    let mut arquivos: Vec<PathBuf> = Vec::new();
    for d in pastas_do_port(dir).iter() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let ext = extensao(&p.to_string_lossy());
            if matches!(ext.as_str(), "toml" | "ini" | "json" | "cfg" | "conf" | "yaml" | "yml") && e.metadata().is_ok_and(|m| m.is_file() && m.len() <= 512 << 10) {
                arquivos.push(p);
            }
        }
    }
    arquivos.iter().take(200).any(|f| {
        let Ok(texto) = std::fs::read_to_string(f) else { return false };
        let b = texto.as_bytes();
        (0..b.len().saturating_sub(2)).filter(|&i| b[i].is_ascii_alphabetic() && b[i + 1] == b':' && (b[i + 2] == b'\\' || b[i + 2] == b'/') && (i == 0 || !b[i - 1].is_ascii_alphanumeric())).any(|i| {
            let fim = texto[i..].find(['"', '\'', '\n', '\r', '\t', '<', '>', '|']).map(|j| i + j).unwrap_or(texto.len());
            let caminho = PathBuf::from(texto[i..fim].trim().replace("\\\\", "\\").replace('/', "\\"));
            !caminho.starts_with(dir) && match std::fs::metadata(&caminho) {
                // Um arquivo grande (a imagem ou a ROM) ou uma pasta: uma cópia, não um atalho qualquer.
                Ok(m) => m.is_dir() || m.len() >= 1 << 20,
                Err(_) => false,
            }
        })
    })
}

/// O port está instalado mas o JOGO não: ele pede a cópia sozinho (`files.how: "self"`), o
/// perfil diz que arquivos a cópia tem, nenhum deles está na pasta do port e o jogo ainda não
/// guardou onde a cópia está. É o caso do port que abre só para pedir o disco.
pub(super) fn falta_jogo(p: &Port, dir: &Path, visto: bool, desde: u64) -> bool {
    if !p.pede_sozinho() || !dir.is_dir() {
        return false;
    }
    let nomes: Vec<&String> = p.contem.iter().filter(|c| !c.contains(['*', '/', '\\'])).collect();
    if nomes.is_empty() {
        /* SEM A LISTA DO QUE A CÓPIA TEM, vale o rastro: o jogo que já recebeu a cópia
         * guarda o caminho dela nos ajustes, ou deixa dados grandes que não vieram no
         * pacote (a ROM copiada, o jogo montado pelo builder). Sem data de instalação
         * não há como comparar, e a dúvida fica a favor de "instalado". */
        return !visto && desde > 0 && !copia_nos_ajustes(dir) && !dados_depois(dir, desde);
    }
    if super::subpastas(dir, 3, 400).iter().any(|d| nomes.iter().all(|n| d.join(n).exists())) {
        return false;
    }
    !copia_nos_ajustes(dir)
}

/// O "tem o jogo" deste port é decidido só pelo rastro (ver `falta_jogo`): uma vez visto,
/// fica guardado, porque a atualização do port deixa os dados do jogo mais velhos que ela.
pub(super) fn so_por_rastro(p: &Port) -> bool {
    p.pede_sozinho() && !p.contem.iter().any(|c| !c.contains(['*', '/', '\\']))
}

/// As pastas do port: a dele e as de mesmo nome que o programa no perfil da pessoa
/// (%APPDATA%\thebigs2).
fn pastas_do_port(dir: &Path) -> Vec<PathBuf> {
    let mut pastas = vec![dir.to_path_buf()];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
            if let Some(nome) = p.file_stem() {
                for base in ["APPDATA", "LOCALAPPDATA"] {
                    if let Some(b) = std::env::var_os(base) { pastas.push(PathBuf::from(b).join(nome)) }
                }
            }
        }
    }
    pastas.truncate(40);
    pastas
}

/// Há dados de jogo (1 MB ou mais) gravados depois da instalação: não é programa, registro
/// nem cache, e não veio no pacote.
fn dados_depois(dir: &Path, desde: u64) -> bool {
    let corte = std::time::UNIX_EPOCH + std::time::Duration::from_secs(desde + 60);
    let mut vistos = 0usize;
    let mut fila: Vec<(PathBuf, u8)> = pastas_do_port(dir).into_iter().map(|d| (d, 0)).collect();
    while let Some((d, n)) = fila.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            vistos += 1;
            if vistos > 30_000 {
                return false;
            }
            let nome = e.file_name().to_string_lossy().to_ascii_lowercase();
            if nome.starts_with('.') || ["cache", "shader", "log", "crash", "dump"].iter().any(|x| nome.contains(x)) {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                if n < 4 { fila.push((e.path(), n + 1)) }
            } else if m.len() >= 1 << 20
                && !matches!(extensao(&nome).as_str(), "exe" | "dll" | "pdb" | "txt" | "zip" | "7z" | "rar" | "tmp" | "part")
                && m.modified().is_ok_and(|t| t > corte)
            {
                return true;
            }
        }
    }
    false
}

/// Põe os arquivos da cópia onde o port os espera (`pasta_de_espera`): a pasta do jogo é
/// copiada, a imagem do disco é extraída. `Ok(false)`: este port não tem pasta de espera, e é
/// ele mesmo que pede a cópia ao abrir.
fn entregar_ao_jogo(p: &Port, copia: &Path, dir: &Path, obra: &Obra) -> Result<bool, String> {
    let Some(destino) = pasta_de_espera(dir) else { return Ok(false) };
    if copia.is_dir() {
        copiar_pasta(copia, &destino, obra)?;
    } else {
        let tipo = ["xdvdfs", "iso9660"].into_iter().find(|t| disco::size(copia, t).is_ok())
            .ok_or("A sua cópia não é uma imagem de disco que dá para extrair (Xbox, Xbox 360, PS2 ou PSP). Abra o jogo: ele mesmo pede a cópia.")?;
        extrair_imagem(tipo, &p.contem, copia, &destino, obra)?;
    }
    if let Some(falta) = p.contem.iter().find(|c| !c.contains(['*', '/', '\\']) && !destino.join(c).exists()) {
        return Err(format!("A cópia foi posta em {}, mas não tem {falta}, que o port procura: não parece ser o jogo certo.", destino.display()));
    }
    Ok(true)
}

/// O port já está na pasta, na versão certa: só falta o jogo. Põe a cópia no lugar.
pub(super) async fn preparar_jogo(p: &Port, copias: &Copias, dir: &Path, obra: &Obra) -> Result<(), String> {
    let c2 = copias.get(p.id_da_copia()).filter(|c| c.exists()).cloned().ok_or_else(|| format!("Falta a cópia: {}.", p.pede()))?;
    obra.diz(0.6, "Preparando o jogo a partir da sua cópia".into());
    let (p2, d2, o2) = (p.clone(), dir.to_path_buf(), obra.clone());
    let entregue = a_parte(move || entregar_ao_jogo(&p2, &c2, &d2, &o2)).await?;
    if !entregue {
        return Err("Este port pede a cópia na janela dele: abra o jogo e escolha a cópia lá (o caminho vai copiado: Ctrl+V).".into());
    }
    obra.diz(1.0, "Pronto".into());
    Ok(())
}

/// Põe a cópia na pasta que o perfil manda (`files.how: "folder"`).
fn entregar_na_pasta(p: &Port, copia: &Path, dir: &Path, obra: &Obra) -> Result<(), String> {
    let destino = match rel(&p.pasta) {
        Some(r) => dir.join(r),
        None if p.pasta.trim() == "." || p.pasta.is_empty() => dir.to_path_buf(),
        None => return Err("O perfil deste port aponta para fora da pasta dele.".into()),
    };
    if copia.is_dir() {
        return copiar_pasta(copia, &destino, obra);
    }
    // A imagem do disco que o jogo lê como pasta: extraída aqui, só leitura.
    if p.extrai() && p.quer_pasta() {
        return extrair_imagem(&p.extrair, &p.contem, copia, &destino, obra);
    }
    // A ROM que o jogo só lê com um nome (`baserom.u.z64`).
    let nome = match p.contem.as_slice() {
        [unico] if unico.contains('.') && !unico.contains(['/', '\\', '*']) && !p.quer_pasta() => std::ffi::OsString::from(unico),
        _ => copia.file_name().ok_or("cópia sem nome")?.to_owned(),
    };
    copiar_arquivo(copia, &destino.join(nome), obra)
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
    /// A pasta do port, o que escrever nos arquivos de ajustes dele antes de abrir, a cópia e o
    /// que cada marca `{input:…}` vale.
    pub dir: String,
    pub config: Vec<ajustes::Config>,
    pub copia: String,
    pub valores: Copias,
}

pub(super) fn arquivo_receita(alvo: &str) -> PathBuf {
    use sha2::Digest;
    let h: String = sha2::Sha256::digest(alvo.replace('/', "\\").to_lowercase().as_bytes()).iter().take(10).map(|b| format!("{b:02x}")).collect();
    super::pasta().join("abrir").join(format!("{h}.json"))
}

/// Os argumentos dos ajustes de linha de comando deste alvo, já resolvidos.
pub(super) fn arquivo_args(alvo: &str) -> PathBuf {
    arquivo_receita(alvo).with_extension("args.json")
}

fn gravar_receita(r: &Receita) {
    let p = arquivo_receita(&r.exe);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(j) = serde_json::to_vec_pretty(r) {
        let _ = crate::update_store::atomic(&p, &j);
    }
}

/// A receita deste alvo, se ele é um port instalado por aqui.
pub(super) fn receita(alvo: &str) -> Option<Receita> {
    let b = alvo.as_bytes();
    if b.len() < 4 || b[1] != b':' || !entradas::de_windows(Path::new(alvo)) {
        return None;
    }
    serde_json::from_slice(&std::fs::read(arquivo_receita(alvo)).ok()?).ok()
}

/// Abre o port com a receita e devolve o processo do jogo à sessão.
pub(super) fn abrir(r: &Receita) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::io::IntoRawHandle;
    let exe = Path::new(&r.exe);
    let mut cmd = std::process::Command::new(exe);
    if !r.dir.is_empty() {
        let dir = Path::new(&r.dir);
        cmd.env("RECOMPLAUNCHER_DATA", entradas::dados(dir));
        // Com a cópia ainda no lugar: um caminho que não existe mais não vai para os ajustes.
        let copia = Some(Path::new(&r.copia)).filter(|c| !r.copia.is_empty() && c.exists());
        let lugares = Lugares { dir, valores: &r.valores, jogo: copia };
        // Falhou (o arquivo preso por outro programa): o jogo abre com os ajustes que tem.
        let _ = ajustes::aplicar(&r.config, dir, copia.map(|_| r.copia.as_str()), &|t| entradas::preencher(t, &lugares));
    }
    if achar::is_script(exe) {
        // O atalho `.cmd` do projeto, sem a janela preta por cima do jogo.
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    }
    // Os ajustes de linha de comando que a pessoa escolheu na aba.
    let dos_ajustes: Vec<String> = std::fs::read(arquivo_args(&r.exe)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    cmd.args(&r.args).args(&dos_ajustes).envs(&r.env)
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

/// Um arquivo pelo nome, nesta pasta ou até `fundo` níveis abaixo.
fn achar_por_nome(raiz: &Path, nome: &str, fundo: u8, teto: usize) -> Option<PathBuf> {
    super::subpastas(raiz, fundo, teto).into_iter().map(|d| d.join(nome)).find(|p| p.is_file())
}

/// O programa de jogar dentro da pasta do port. `do_pacote`: o que as regras escolheram só entre
/// os arquivos do pacote de agora (na pasta pode haver o da versão de antes, "Jogo-v1.0.exe").
fn programa(p: &Port, dir: &Path, do_pacote: Option<&Path>) -> Option<PathBuf> {
    if let Some(r) = rel(&p.start) {
        if dir.join(&r).is_file() {
            return Some(dir.join(r));
        }
        if let Some(achado) = r.file_name().and_then(|n| achar_por_nome(dir, &n.to_string_lossy(), 2, 80)) {
            return Some(achado);
        }
    }
    // O nome do perfil leva a versão (`Play Jogo *.cmd`): o que casar, perto do topo.
    if p.start.contains('*') {
        let padrao = p.start.replace('\\', "/");
        let padrao = padrao.rsplit('/').next().unwrap_or(&padrao).to_string();
        let achado = super::subpastas(dir, 2, 80).into_iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
            .map(|e| e.path()).find(|x| x.is_file() && x.file_name().is_some_and(|n| achar::name_fits(&padrao, &n.to_string_lossy())));
        if achado.is_some() {
            return achado;
        }
    }
    do_pacote.map(|r| dir.join(r)).filter(|x| x.is_file()).or_else(|| achar::find_exe(dir, &p.nomes()).map(|r| dir.join(r)))
}

/// O arquivo é um instalador (pelo nome, ou pelo que o Inno Setup e o NSIS deixam dentro), e
/// não o jogo. É o que impede a aba de dizer "Instalado" para um port cujo "jogo" é o
/// instalador que nunca rodou.
pub(super) fn e_instalador(arquivo: &Path) -> bool {
    achar::looks_like_setup(arquivo) || !achar::kind(arquivo).is_empty()
}

/// O jogo depois que o instalador (ou o setup) do projeto fechou: na pasta do port, onde o
/// perfil diz, na lista de programas do Windows, e por último o arquivo novo do `then_start`
/// nas pastas de sempre. `instalador` nunca é a resposta.
fn jogo_depois_do_instalador(p: &Port, dir: &Path, instalador: &Path, desde: std::time::SystemTime) -> Option<PathBuf> {
    let bom = |x: &PathBuf| x.is_file() && x != instalador && !e_instalador(x);
    if let Some(x) = achar_instalado(p, dir, "").filter(bom) {
        return Some(x);
    }
    if let Some(x) = programa(p, dir, None).filter(bom) {
        return Some(x);
    }
    let depois = rel(&p.depois);
    if let Some(x) = achar::installed_elsewhere(&p.nomes(), dir, depois.as_deref()).filter(bom) {
        return Some(x);
    }
    let nome = depois.as_ref().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned())?;
    let home = pasta_do_usuario();
    let perto = [dir.to_path_buf(), home.join("Games"), home.join("Documents"), home.join("Desktop")];
    achar::find_built(&nome, desde, &perto).filter(bom)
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

/// O programa, `.cmd` e `.bat` inclusive: a biblioteca do Rust já os abre pelo `cmd.exe` com
/// as aspas que ele entende. O `cmd /c "<script>" "<argumento>"` montado à mão perdia as aspas
/// quando o script e um argumento tinham espaço (`C:\Users\Maria Silva\...`), e nada abria.
fn comando(programa: &Path) -> tokio::process::Command {
    tokio::process::Command::new(programa)
}

/// O instalador ou o setup do próprio projeto, com a janela dele, até fechar.
async fn rodar_com_janela(programa: &Path, args: &[String], obra: &Obra) -> Result<(), String> {
    let mut cmd = if achar::is_msi(programa) {
        let mut c = tokio::process::Command::new("msiexec");
        c.arg("/i").arg(programa);
        c
    } else {
        comando(programa)
    };
    for a in args {
        // O NSIS lê o resto da linha depois do `/D=`, sem aspas: com elas (a pasta com espaço) a
        // sugestão era ignorada e o jogo ia para Arquivos de Programas.
        if a.starts_with("/D=") { cmd.raw_arg(a); } else { cmd.arg(a); }
    }
    cmd.current_dir(programa.parent().unwrap_or(Path::new("."))).kill_on_drop(true);
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para abrir {}: {e}", programa.display()))?;
    if let Some(pid) = filho.id() {
        obra.processo(pid);
    }
    let fim = filho.wait().await.map_err(|e| e.to_string());
    obra.sem_processo();
    fim.map(|_| ())
}

/// `progress 0.4 Unpacking menu art` → (0.4, texto).
pub(super) fn linha_de_progresso(l: &str) -> Option<(f32, String)> {
    let resto = l.trim().strip_prefix("progress ")?;
    let (n, texto) = resto.split_once(' ').unwrap_or((resto, ""));
    let n = n.parse::<f32>().ok().filter(|n| n.is_finite())?;
    Some((n.clamp(0.0, 1.0), texto.trim().to_string()))
}

/// O que o preparo disse por último.
#[derive(Default)]
struct Dito {
    erro: String,
    ultima: String,
    /// `wrong-input <id> <motivo>`: um dos arquivos da pessoa não serve.
    errado: Option<(String, String)>,
}

/// O `prepare` do projeto: sem janela, com as linhas de andamento na saída.
async fn rodar_preparo(prep: &Inicio, l: &Lancador, lugares: &Lugares<'_>, log: &Path, obra: &Obra) -> Result<(), String> {
    use tokio::io::BufReader;
    let dir = lugares.dir;
    let programa = prep.programa_em(dir).ok_or_else(|| format!("O pacote não tem o programa de preparo ({}).", prep.program.join(", ")))?;
    // Uma pasta temporária do próprio port: os preparos deixam dezenas de GB para trás, e no
    // disco do Windows pode não caber.
    let temp = dir.join(".vitrine-tmp");
    let _ = std::fs::remove_dir_all(&temp);
    let _ = std::fs::create_dir_all(&temp);
    let mut cmd = comando(&programa);
    cmd.args(prep.args.iter().filter_map(|a| entradas::preencher(a, lugares)))
        .envs(prep.env.iter().filter_map(|(k, v)| entradas::preencher(v, lugares).map(|v| (k.clone(), v))))
        .env("RECOMPLAUNCHER", "1").env("RECOMPLAUNCHER_DATA", entradas::dados(dir))
        .envs(["TEMP", "TMP", "TMPDIR"].map(|k| (k, &temp)))
        .current_dir(dir)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    cmd.creation_flags(0x0800_0000);
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para rodar o preparo: {e}"))?;
    if let Some(pid) = filho.id() {
        obra.processo(pid);
    }
    let (Some(out), Some(err)) = (filho.stdout.take(), filho.stderr.take()) else { return Err("sem saída do preparo".into()) };
    let rotulo = if prep.label.is_empty() { "Preparando o jogo a partir da sua cópia".to_string() } else { prep.label.clone() };
    obra.diz(0.0, format!("{rotulo}. O projeto baixa as próprias ferramentas primeiro: pode levar alguns minutos sem avançar."));
    let dito = std::sync::Arc::new(std::sync::Mutex::new(Dito::default()));
    let ler = |fluxo: Box<dyn tokio::io::AsyncRead + Unpin + Send>, obra: Obra, log: PathBuf, dito: std::sync::Arc<std::sync::Mutex<Dito>>| async move {
        use std::io::Write;
        let (mut leitor, mut buf) = (BufReader::new(fluxo), Vec::new());
        let mut arq = std::fs::OpenOptions::new().create(true).append(true).open(&log).ok();
        while let Some(l) = super::proxima_linha(&mut leitor, &mut buf).await {
            if let Some(a) = arq.as_mut() {
                let _ = writeln!(a, "{l}");
            }
            let t = l.trim();
            let mut d = dito.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((f, texto)) = linha_de_progresso(t) {
                obra.diz(f, texto);
            } else if let Some(r) = t.strip_prefix("wrong-input ") {
                let (id, motivo) = r.split_once(' ').unwrap_or((r, ""));
                d.errado = Some((id.to_string(), motivo.trim().to_string()));
            } else if let Some(e) = t.strip_prefix("error ").or_else(|| t.strip_prefix("@@error ")) {
                d.erro = e.trim().to_string();
            } else if !t.is_empty() {
                d.ultima = t.chars().take(200).collect();
            }
        }
    };
    let a = tokio::spawn(ler(Box::new(out), obra.clone(), log.to_path_buf(), dito.clone()));
    let b = tokio::spawn(ler(Box::new(err), obra.clone(), log.to_path_buf(), dito.clone()));
    let status = filho.wait().await.map_err(|e| e.to_string())?;
    obra.sem_processo();
    let prontos: Vec<PathBuf> = prep.feito.iter().filter_map(|f| entradas::preencher(f, lugares)).map(PathBuf::from).collect();
    let falta = || prontos.iter().find(|p| !p.exists());
    // O preparo pode ter passado o trabalho a outro processo e saído: enquanto o que ele promete
    // não aparece, espera-se a saída fechar. Pronto, um processo que ficou de fundo (o servidor
    // do MSBuild) com a saída aberta não segura mais a instalação.
    super::esperar_saida(a, b, || status.success() && falta().is_some()).await;
    let _ = std::fs::remove_dir_all(&temp);
    let d = dito.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((id, motivo)) = &d.errado {
        let qual = l.entradas.iter().find(|e| &e.id == id).map(|e| e.rotulo.clone()).unwrap_or_else(|| id.clone());
        return Err(format!("O port não aceitou este arquivo: {qual}{}{motivo}", if motivo.is_empty() { "" } else { " — " }));
    }
    if status.success() {
        return match falta() {
            None => Ok(()),
            Some(f) => Err(format!("O preparo do port terminou sem deixar {}. O registro está em {}.", f.strip_prefix(dir).unwrap_or(f).display(), log.display())),
        };
    }
    let motivo = if d.erro.is_empty() { &d.ultima } else { &d.erro };
    Err(if motivo.is_empty() {
        format!("O preparo do port parou (código {}). O registro está em {}.", status.code().unwrap_or(-1), log.display())
    } else {
        format!("{motivo} (registro em {})", log.display())
    })
}

/// O `start` de um `recomplauncher.json`, virado receita.
fn receita_do_lancador(l: &Lancador, lugares: &Lugares) -> Option<Receita> {
    let ini = l.start.as_ref()?;
    let dir = lugares.dir;
    let exe = ini.programa_em(dir)?;
    let args: Vec<String> = ini.args.iter().chain(&l.args_da_edicao(lugares.valores)).filter_map(|a| entradas::preencher(a, lugares)).collect();
    let env: BTreeMap<String, String> = ini.env.iter().filter_map(|(k, v)| entradas::preencher(v, lugares).map(|v| (k.clone(), v))).collect();
    // O Hookshot abre pelo instalador (`HookshotBuilder.exe --play <pasta>`), que só inicia
    // `bin\hookshot.exe` sem a pergunta de atualização e espera. Abrindo o jogo direto, do
    // mesmo jeito, a sessão acompanha o processo do jogo, não o do instalador.
    if let [play, pasta] = args.as_slice() {
        let jogo = Path::new(pasta).join("bin").join("hookshot.exe");
        if play == "--play" && exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("HookshotBuilder.exe")) && jogo.is_file() {
            return Some(Receita { exe: jogo.to_string_lossy().into_owned(), cwd: pasta.clone(), env: BTreeMap::from([("HOOKSHOT_NO_UPDATE_CHECK".to_string(), "1".to_string())]), ..Default::default() });
        }
    }
    Some(Receita { exe: exe.to_string_lossy().into_owned(), args, env, cwd: dir.to_string_lossy().into_owned(), ..com_ajustes(l, lugares) })
}

/// O que o Jogar escreve nos arquivos de ajustes do port antes de abrir.
fn com_ajustes(l: &Lancador, lugares: &Lugares) -> Receita {
    Receita {
        dir: lugares.dir.to_string_lossy().into_owned(),
        config: l.config.iter().filter(|c| !c.game_path.is_empty() || !c.ensure.is_empty() || !c.always.is_empty() || !c.new.is_empty()).cloned().collect(),
        copia: lugares.jogo.map(|j| j.to_string_lossy().into_owned()).unwrap_or_default(),
        valores: lugares.valores.clone(),
        ..Default::default()
    }
}

/// O que ficou pronto: a tag instalada e o que abre o jogo.
#[derive(Debug)]
pub(super) struct Feito {
    pub tag: String,
    pub jogar: Vec<String>,
    /// O port ficou instalado, mas algo que a pessoa precisa saber não deu certo.
    pub aviso: String,
}

/// Aponta um jogo que o instalador do projeto pôs em outro lugar.
pub(super) fn adotar(p: &Port, dir: &Path, dito: &str) -> Option<Feito> {
    let d = Path::new(dito);
    let bom = |x: &PathBuf| x.is_file() && entradas::de_windows(x) && !e_instalador(x);
    // O próprio programa; o que o perfil diz; ou o que as regras escolhem na pasta apontada.
    let exe = Some(d.to_path_buf()).filter(bom).or_else(|| achar_instalado(p, dir, dito))
        .or_else(|| d.is_dir().then(|| achar::find_exe(d, &p.nomes()).map(|r| d.join(r))).flatten().filter(bom))?;
    let r = Receita { cwd: exe.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(), exe: exe.to_string_lossy().into_owned(), ..Default::default() };
    gravar_receita(&r);
    Some(Feito { tag: p.tag.clone(), jogar: vec![r.exe], aviso: String::new() })
}

/// A pessoa trocou a cópia de um port já instalado: o Jogar passa a usar a nova. (A receita
/// guardava o caminho de antes, e o jogo abria com um arquivo que não existia mais.)
pub(super) fn trocar_copia(p: &Port, copias: &Copias, dir: &Path, jogar: &[String]) {
    let Some(alvo) = jogar.first() else { return };
    let Some(antes) = receita(alvo) else { return };
    let do_pacote = std::fs::read(dir.join("recomplauncher.json")).ok().and_then(|b| Lancador::do_texto(&b));
    let Some(l) = do_pacote.filter(|l| l.usa_copia()).or_else(|| p.lancador.clone().filter(Lancador::usa_copia)) else { return };
    let valores = valores_instalados(&l, copias, dir);
    let jogo = l.principal().and_then(|e| valores.get(&e.id)).cloned();
    let lugares = Lugares { dir, valores: &valores, jogo: jogo.as_deref() };
    let nova = match receita_do_lancador(&l, &lugares) {
        Some(r) if r.exe.eq_ignore_ascii_case(alvo) => Receita { colar: antes.colar.clone(), ..r },
        // Outro programa (o Jogar de sempre não veio do `start`): só os ajustes seguem a cópia.
        _ => Receita { exe: antes.exe.clone(), args: antes.args.clone(), env: antes.env.clone(), cwd: antes.cwd.clone(), colar: antes.colar.clone(), ..com_ajustes(&l, &lugares) },
    };
    if nova != antes { gravar_receita(&nova) }
}

/// A cópia que chegou depois da instalação, num port que a pede na janela dele: vai para a área de
/// transferência na próxima abertura.
pub(super) fn dar_para_colar(jogar: &[String], copia: &str) {
    if let Some(r) = jogar.first().and_then(|j| receita(j)).filter(|r| !copia.is_empty() && r.colar != copia) {
        gravar_receita(&Receita { colar: copia.to_string(), ..r });
    }
}

/// Os arquivos de ajustes do port, dentro da pasta dele: a pessoa os muda, e o pacote novo não os
/// pode trocar pelos de fábrica.
fn ajustes_da_pessoa(p: &Port, l: Option<&Lancador>) -> Vec<PathBuf> {
    let dos_ajustes = p.ajustes.as_ref().map(ajustes::ler_config).unwrap_or_default();
    l.map(|l| l.config.as_slice()).unwrap_or_default().iter().chain(&dos_ajustes).flat_map(|c| &c.file)
        .filter_map(|f| f.path.strip_prefix("{install}/").or_else(|| f.path.strip_prefix("{install}\\"))).filter(|r| !r.contains('{')).filter_map(rel).collect()
}

/// Uma etapa que mexe com arquivos, fora do fio que atende os pedidos.
async fn a_parte<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Instala (ou atualiza) um port do catálogo. `instalado`: já há uma versão pronta na pasta.
pub(super) async fn instalar(p: &Port, copias: &Copias, dir: &Path, instalado: bool, obra: &Obra) -> Result<Feito, String> {
    let modo = p.modo();
    if let Modo::Fora(motivo) = modo {
        return Err(format!("{motivo}."));
    }
    // A atualização de um port que guardou o que precisa da cópia dispensa a cópia.
    let dispensa = |l: &Lancador| instalado && l.prepare.as_ref().is_some_and(|x| x.guarda_copia) && l.start.as_ref().is_none_or(|x| x.programa_em(dir).is_some());
    if !p.lancador.as_ref().is_some_and(&dispensa) {
        let falta = p.falta(copias, dir);
        if !falta.is_empty() { return Err(format!("Falta a cópia: {falta}.")) }
    }
    let copia = copias.get(p.id_da_copia()).filter(|c| c.exists()).cloned();
    if let Some(c) = copia.as_ref().filter(|_| p.precisa_copia()) {
        let (p2, c2) = (p.clone(), c.clone());
        a_parte(move || p2.confere_copia(&c2)).await?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    let c = super::http();
    obra.diz(0.0, "Procurando o pacote para Windows".into());
    let baixado = obter(&c, p, dir, obra).await?;
    let nome = baixado.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("pacote sem nome")?;
    let ext = extensao(&nome);

    // O pacote na pasta do port: aberto, ou o próprio programa.
    obra.diz(0.65, "Abrindo o pacote".into());
    let mut instalador: Option<PathBuf> = None;
    let com_perfil = p.lancador.as_ref().is_some_and(|l| l.start.as_ref().is_some_and(Inicio::tem_de_windows));
    let do_pacote: Option<PathBuf> = if matches!(ext.as_str(), "exe" | "msi") {
        let alvo = dir.join(&nome);
        if alvo.exists() {
            liberar(&alvo);
            std::fs::remove_file(&alvo).map_err(|e| format!("{} está em uso: feche o jogo e tente de novo ({e})", alvo.display()))?;
        }
        std::fs::rename(&baixado, &alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
        /* O PROGRAMA BAIXADO É O JOGO OU O INSTALADOR DELE? O catálogo nem sempre diz, e o
         * nome também não ("Jogo-v1.2-win64.exe"). Tratado como jogo, a linha ficava
         * "Instalado" e o Jogar abria um instalador. O conteúdo diz: Inno Setup e NSIS
         * deixam o nome dentro do programa. */
        let diz_que_e_jogo = com_perfil || (matches!(p.tipo.as_str(), "single-exe" | "portable") && p.setup.is_empty());
        if modo == Modo::Instalador || (!diz_que_e_jogo && e_instalador(&alvo)) { instalador = Some(alvo) }
        Some(PathBuf::from(&nome))
    } else {
        let (b, d, o, p2) = (baixado.clone(), dir.to_path_buf(), obra.clone(), p.clone());
        a_parte(move || abrir_pacote(&b, &d, &p2.nomes(), &ajustes_da_pessoa(&p2, p2.lancador.as_ref()), &o)).await?
    };
    let _ = std::fs::remove_dir_all(dir.join(".baixando"));

    // O `recomplauncher.json` do pacote vale mais que o do catálogo, a menos que peça um arquivo
    // que a aba não pediu: aí o do catálogo é o que a pessoa já atendeu.
    let da_pasta = std::fs::read(dir.join("recomplauncher.json")).ok().and_then(|b| Lancador::do_texto(&b));
    let serve = |l: &Lancador| !l.usa_copia() || dispensa(l) || l.faltam(copias, Some(dir)).is_empty();
    let mut lancador: Option<Lancador> = match (da_pasta, p.lancador.clone()) {
        (Some(d), Some(c)) if !serve(&d) && serve(&c) => Some(c),
        (Some(d), _) => Some(d),
        (None, c) => c,
    };
    if let Some(l) = lancador.as_ref().filter(|l| !serve(l)) {
        let falta = l.faltam(copias, Some(dir)).first().map(|e| e.rotulo.clone()).unwrap_or_default();
        return Err(format!("Falta a cópia: {falta}. Diga onde ela está e instale de novo."));
    }
    // Um perfil só com os programas do Mac e do Linux não diz como abrir aqui.
    if let Some(l) = lancador.as_mut() {
        if !l.start.as_ref().is_some_and(Inicio::tem_de_windows) { l.start = None }
        if !l.prepare.as_ref().is_some_and(Inicio::tem_de_windows) { l.prepare = None }
        // O arquivo do pacote tem outro nome (o do perfil não leva a versão): se só há um
        // programa, é ele.
        if let (Some(ini), true, Some(unico)) = (l.start.as_mut(), ext == "exe", &do_pacote) {
            if ini.programa_em(dir).is_none() { ini.program.push(unico.to_string_lossy().into_owned()) }
        }
        if let (Some(ini), true, Some(unico)) = (l.prepare.as_mut(), ext == "exe", &do_pacote) {
            if ini.programa_em(dir).is_none() { ini.program.push(unico.to_string_lossy().into_owned()) }
        }
        if l.usa_dados() { let _ = std::fs::create_dir_all(entradas::dados(dir)); }
    }
    let tem_preparo = lancador.as_ref().is_some_and(|l| l.prepare.is_some());
    let tem_inicio = lancador.as_ref().is_some_and(|l| l.start.as_ref().is_some_and(|i| i.programa_em(dir).is_some()));

    /* O PACOTE QUE ABRIU SEM JOGO DENTRO, só com o instalador do projeto (um zip com
     * `Jogo-Setup.exe`): é um instalador, mesmo que o catálogo não diga. E o setup de
     * primeira vez ao lado do jogo (`Jogo-setup.exe` junto de `Jogo.exe`) roda antes dele. */
    if !tem_preparo && !tem_inicio && instalador.is_none() {
        let do_perfil = rel(&p.setup).and_then(|r| {
            let direto = dir.join(&r);
            if direto.is_file() { Some(direto) } else { r.file_name().and_then(|n| achar_por_nome(dir, &n.to_string_lossy(), 2, 80)) }
        });
        let jogo = programa(p, dir, do_pacote.as_deref());
        instalador = do_perfil.or_else(|| {
            let relativo = jogo.as_ref().and_then(|j| j.strip_prefix(dir).ok());
            achar::find_setup(dir, relativo).map(|r| dir.join(r))
        });
        if modo == Modo::Instalador && instalador.is_none() {
            return Err("O pacote abriu, mas não achei o instalador do projeto dentro dele.".into());
        }
    }

    // Os arquivos da pessoa: extraídos e postos onde o perfil manda.
    let mut valores = copias.clone();
    if let Some(l) = lancador.clone().filter(Lancador::usa_copia) {
        let (c2, d2, o2) = (copias.clone(), dir.to_path_buf(), obra.clone());
        valores = a_parte(move || por_no_lugar(&l, &c2, &d2, &o2)).await?;
    }
    let mut copia = lancador.as_ref().and_then(Lancador::principal).and_then(|e| valores.get(&e.id)).cloned().or(copia);
    // A cópia que o jogo lê como pasta, vinda numa imagem de disco: extraída uma vez (perfil antigo).
    if let Some(img) = copia.clone().filter(|c| c.is_file() && p.extrai() && matches!(p.como.as_str(), "flag" | "env") && !p.aceita.contains("iso") && !p.aceita.contains("file")) {
        let destino = dir.join("disco");
        let (tipo, contem, d2, o2) = (p.extrair.clone(), p.contem.clone(), destino.clone(), obra.clone());
        a_parte(move || extrair_imagem(&tipo, &contem, &img, &d2, &o2)).await?;
        copia = Some(destino);
    }

    let mut rodou: Option<(PathBuf, std::time::SystemTime)> = None;
    if let Some((l, prep)) = lancador.as_ref().and_then(|l| l.prepare.as_ref().map(|x| (l, x))) {
        let logs = dir.join("logs");
        let _ = std::fs::create_dir_all(&logs);
        let lugares = Lugares { dir, valores: &valores, jogo: copia.as_deref() };
        rodar_preparo(prep, l, &lugares, &logs.join(format!("preparo-{}.log", super::agora())), obra).await?;
    } else if let Some(programa) = instalador {
        // O instalador pede a cópia na janela dele: o caminho achado já fica pronto para colar.
        let colado = copia.as_ref().is_some_and(|c| crate::sources::set_clipboard_text(&c.to_string_lossy()));
        obra.diz(0.75, if colado {
            "O instalador do projeto está aberto. O caminho da sua cópia está copiado: cole (Ctrl+V) quando ele pedir".into()
        } else {
            "O instalador do projeto está aberto: siga as etapas na janela dele".into()
        });
        // A pasta do port já vai sugerida: instalado nela, o jogo é achado sem procurar pelo disco.
        let sugestao = if achar::is_msi(&programa) || achar::is_script(&programa) { Vec::new() } else { achar::dir_args(achar::kind(&programa), dir) };
        let desde = std::time::SystemTime::now();
        rodar_com_janela(&programa, &sugestao, obra).await?;
        if let Some(falta) = p.faz.iter().find(|m| rel(m).is_some() && !super::existe(dir, m)) {
            return Err(format!("O setup do projeto fechou sem terminar (falta {falta}). Instale de novo para abrir o setup outra vez."));
        }
        rodou = Some((programa, desde));
    }
    if let Some(c2) = copia.clone().filter(|_| p.como == "folder" && !tem_preparo) {
        obra.diz(0.8, "Preparando a sua cópia".into());
        let (p2, d2, o2) = (p.clone(), dir.to_path_buf(), obra.clone());
        a_parte(move || entregar_na_pasta(&p2, &c2, &d2, &o2)).await?;
    }

    // Como o jogo abre.
    let mut aviso = String::new();
    let lugares = Lugares { dir, valores: &valores, jogo: copia.as_deref() };
    let do_lancador = lancador.as_ref().filter(|l| l.start.is_some()).and_then(|l| receita_do_lancador(l, &lugares));
    let receita = if let Some(r) = do_lancador {
        r
    } else if let Some(ini) = lancador.as_ref().filter(|_| tem_preparo).and_then(|l| l.start.as_ref()) {
        return Err(format!("O preparo terminou, mas não deixou o programa de jogar ({}).", ini.program.join(", ")));
    } else {
        let exe = match &rodou {
            /* SÓ ESTÁ INSTALADO SE O JOGO APARECEU. O instalador fechado no meio, ou
             * cancelado, não deixa jogo nenhum: antes a aba aceitava qualquer programa da
             * pasta (o próprio instalador, inclusive) e dizia "Instalado". */
            Some((instalador, desde)) => {
                let (p2, d2, i2, t2) = (p.clone(), dir.to_path_buf(), instalador.clone(), *desde);
                a_parte(move || Ok(jogo_depois_do_instalador(&p2, &d2, &i2, t2))).await?.ok_or_else(|| format!(
                    "O instalador do projeto fechou e o jogo não apareceu{}: nada foi marcado como instalado. Se você instalou em outra pasta, aperte A e escolha \"Já instalei: dizer onde\"; se fechou o instalador antes do fim, instale de novo.",
                    if p.depois.is_empty() { String::new() } else { format!(" ({})", p.depois) }))?
            }
            None => programa(p, dir, do_pacote.as_deref()).filter(|x| !e_instalador(x)).ok_or_else(|| if p.start.is_empty() {
                "O pacote abriu, mas não tem um programa de jogo dentro dele (só ferramentas ou arquivos): nada foi marcado como instalado.".to_string()
            } else {
                format!("O pacote abriu, mas não tem {}: nada foi marcado como instalado.", p.start)
            })?,
        };
        let mut r = Receita { exe: exe.to_string_lossy().into_owned(), ..lancador.as_ref().map(|l| com_ajustes(l, &lugares)).unwrap_or_default() };
        // O jogo que o instalador pôs em outra pasta abre de lá, não da pasta do port.
        if !exe.starts_with(dir) {
            r.cwd = exe.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        }
        if let Some(c) = copia.as_ref().map(|c| c.to_string_lossy().into_owned()) {
            match p.como.as_str() {
                "flag" => {
                    if !p.flag.is_empty() { r.args.push(p.flag.clone()) }
                    r.args.push(c);
                }
                "env" if !p.env.is_empty() => { r.env.insert(p.env.clone(), c); }
                _ => {}
            }
        }
        r.args.extend(p.args.split_whitespace().map(str::to_string));
        // O jogo pede a cópia no menu dele: os arquivos já vão para a pasta em que ele os
        // espera; sem essa pasta, o caminho achado vai junto na primeira abertura.
        let recebeu = lancador.as_ref().is_some_and(Lancador::usa_copia) || matches!(p.como.as_str(), "folder" | "flag" | "env");
        if let Some(c) = copia.clone().filter(|_| !recebeu) {
            let (p2, c2, d2, o2) = (p.clone(), c.clone(), dir.to_path_buf(), obra.clone());
            match a_parte(move || entregar_ao_jogo(&p2, &c2, &d2, &o2)).await {
                Ok(true) => {}
                Ok(false) => r.colar = c.to_string_lossy().into_owned(),
                Err(e) if obra.parou() => return Err(e),
                // O port está pronto; só a entrega não deu. Antes a instalação inteira falhava.
                Err(e) => { aviso = format!("O port foi instalado, mas a sua cópia não foi posta nele: {e}"); r.colar = c.to_string_lossy().into_owned() }
            }
        }
        r
    };
    if !Path::new(&receita.exe).is_file() {
        return Err(format!("{} não está onde devia depois da instalação: nada foi marcado como instalado.", receita.exe));
    }
    if obra.parou() { return Err(PAROU.into()) }
    gravar_receita(&receita);
    obra.diz(1.0, "Pronto".into());
    Ok(Feito { tag: p.tag.clone(), jogar: vec![receita.exe], aviso })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O preparo em `.cmd` numa pasta com espaço, recebendo um caminho com espaço (a pessoa
    /// "Maria Silva"): `cmd /c "<script>" "<cópia>"` tirava as aspas erradas e não abria nada.
    #[test]
    fn script_com_espacos_recebe_o_argumento_inteiro() {
        let d = std::env::temp_dir().join(format!("vitrine rl cmd {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let script = d.join("preparar jogo.cmd");
        std::fs::write(&script, "@echo off\r\n> \"%~dp0saida.txt\" echo [%~1]\r\n").unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ok = rt.block_on(async { comando(&script).arg(r"C:\Users\Maria Silva\roms\jogo.z64").status().await.unwrap().success() });
        let saida = std::fs::read_to_string(d.join("saida.txt")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&d);
        assert!(ok, "o script não rodou");
        assert_eq!(saida.trim(), r"[C:\Users\Maria Silva\roms\jogo.z64]");
    }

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
        assert_eq!(ports[4].modo(), Modo::Instalador, "o .msi abre pelo instalador do Windows");
        let deb = Port { tag: "v1".into(), glob: "jogo.deb".into(), ..Default::default() };
        assert!(matches!(deb.modo(), Modo::Fora(_)));
    }

    #[test]
    fn o_manifesto_do_hookshot_pede_a_copia_e_prepara() {
        let j = r#"{"format":1,"game":{"kind":"iso_or_folder","label":"Sua cópia de Switch 2"},
          "start":{"program":["Hookshot.AppImage","HookshotBuilder.exe"],"args":["--play","{home}/Games/Hookshot"]},
          "prepare":{"program":["Hookshot.AppImage","HookshotBuilder.exe"],"args":["--cli","--prepare","--game","{game}"],"label":"Building","timeout":7200}}"#;
        let mut h = ler(AMOSTRA).remove(0);
        h.lancador = Lancador::do_texto(j.as_bytes());
        assert!(h.lancador.is_some());
        assert!(h.modo() == Modo::Preparo && h.precisa_copia() && h.quer_arquivo() && h.quer_pasta());
        assert_eq!(h.pede(), "Sua cópia de Switch 2");

        // O `--play` vira o próprio jogo, na pasta que o projeto usa.
        let dir = std::env::temp_dir().join(format!("vitrine-rl-hookshot-{}", std::process::id()));
        let jogo = dir.join("Games/Hookshot");
        std::fs::create_dir_all(jogo.join("bin")).unwrap();
        std::fs::write(dir.join("HookshotBuilder.exe"), b"MZ").unwrap();
        let l = Lancador { start: Some(Inicio { program: vec!["Hookshot.AppImage".into(), "HookshotBuilder.exe".into()], args: vec!["--play".into(), jogo.to_string_lossy().into_owned()], ..Default::default() }), ..Default::default() };
        let nada = Copias::new();
        let lugares = Lugares { dir: &dir, valores: &nada, jogo: None };
        let antes = receita_do_lancador(&l, &lugares).unwrap();
        assert!(antes.exe.ends_with("HookshotBuilder.exe") && antes.args[0] == "--play", "sem o jogo construído, o instalador");
        std::fs::write(jogo.join("bin/hookshot.exe"), b"MZ").unwrap();
        let r = receita_do_lancador(&l, &lugares).unwrap();
        assert!(r.exe.ends_with(r"bin\hookshot.exe") && r.args.is_empty());
        assert_eq!(r.env.get("HOOKSHOT_NO_UPDATE_CHECK").map(String::as_str), Some("1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progresso_caminhos_e_programa_string() {
        assert_eq!(linha_de_progresso("progress 0.4 Unpacking menu art"), Some((0.4, "Unpacking menu art".into())));
        assert_eq!(linha_de_progresso("progress 1"), Some((1.0, String::new())));
        assert_eq!(linha_de_progresso("progresso 0.4"), None);
        let l = Lancador::do_texto(br#"{"start":{"program":"jogo.exe"}}"#).unwrap();
        assert_eq!(l.start.unwrap().program, ["jogo.exe"]);
        assert!(rel("../fora.exe").is_none() && rel(r"C:\x.exe").is_none() && rel("bin/jogo.exe").is_some());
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
        std::fs::write(dir.join("midas.ini"), b"meus ajustes").unwrap();
        assert_eq!(abrir_pacote(&zip_em, &dir, &["Midas"], &[], &obra()).unwrap(), Some(PathBuf::from("midas.exe")));
        assert!(dir.join("midas.exe").is_file() && dir.join("Data/leia.txt").is_file(), "a pasta única de cima sai");
        assert_eq!(std::fs::read(dir.join("Data/save.bin")).unwrap(), b"save", "o que o jogo criou fica");
        assert!(!dir.join(".abrindo").exists());

        let ports = ler(AMOSTRA);
        let midas = &ports[1];
        assert_eq!(programa(midas, &dir, None), Some(dir.join("midas.exe")));
        let rom = base.join("GoldenEye 007 (USA).z64");
        std::fs::write(&rom, b"rom").unwrap();
        assert!(midas.confere_copia(&rom).is_ok() && midas.confere_copia(&base).is_err());
        entregar_na_pasta(midas, &rom, &dir, &obra()).unwrap();
        assert_eq!(std::fs::read(dir.join("Data/baserom.u.z64")).unwrap(), b"rom", "a ROM entra com o nome que o jogo lê");
        // Sem perfil, o executável é o de nome parecido, não a ferramenta.
        let sem = Port { nome: "Midas".into(), ..Default::default() };
        assert_eq!(programa(&sem, &dir, None), Some(dir.join("midas.exe")));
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

    fn obra() -> Obra {
        Obra::nova("teste", &tokio::sync::mpsc::unbounded_channel().0)
    }

    fn zip(em: &Path, arquivos: &[(&str, &[u8])]) {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(em).unwrap());
        for (n, d) in arquivos {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap();
    }

    /// Com o jogo aberto, a atualização não troca nada; e os ajustes da pessoa sobrevivem a ela.
    #[test]
    fn a_atualizacao_e_inteira_ou_nada_e_guarda_os_ajustes() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = pasta_de_teste("atualiza");
        let dir = base.join("port");
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in [("a.dll", "velho"), ("jogo.exe", "velho"), ("ajustes.ini", "meus")] { std::fs::write(dir.join(n), t).unwrap() }
        let mut p = std::fs::metadata(dir.join("a.dll")).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(dir.join("a.dll"), p).unwrap();
        let pacote = base.join("p.zip");
        zip(&pacote, &[("a.dll", b"novo"), ("jogo.exe", b"novo"), ("ajustes.ini", b"fabrica")]);
        let guardar = [PathBuf::from("ajustes.ini")];
        let ler = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();

        let aberto = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("jogo.exe")).unwrap();
        let erro = abrir_pacote(&pacote, &dir, &["Jogo"], &guardar, &obra()).unwrap_err();
        assert!(erro.contains("em uso"), "{erro}");
        assert_eq!((ler("a.dll"), ler("jogo.exe")), ("velho".into(), "velho".into()), "metade de cada versão não abre");
        drop(aberto);
        assert_eq!(abrir_pacote(&pacote, &dir, &["Jogo"], &guardar, &obra()).unwrap(), Some(PathBuf::from("jogo.exe")));
        assert_eq!((ler("a.dll"), ler("jogo.exe"), ler("ajustes.ini")), ("novo".into(), "novo".into(), "meus".into()));
        assert!(!dir.join(".abrindo").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O arquivo pequeno que o port recebe é uma cópia: o que ele grava não muda o da pessoa.
    #[test]
    fn o_port_nao_mexe_no_original_da_pessoa() {
        let base = pasta_de_teste("original");
        std::fs::create_dir_all(base.join("jogo")).unwrap();
        std::fs::write(base.join("jogo/config.ini"), b"da pessoa").unwrap();
        copiar_pasta(&base.join("jogo"), &base.join("port/data"), &obra()).unwrap();
        std::fs::write(base.join("port/data/config.ini"), b"do port").unwrap();
        assert_eq!(std::fs::read(base.join("jogo/config.ini")).unwrap(), b"da pessoa");
        // A pasta do port dentro da do jogo: a cópia entraria nela mesma.
        assert!(copiar_pasta(&base.join("jogo"), &base.join("jogo/port/data"), &obra()).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Do pacote ao Jogar, num port que pede dois arquivos e tem preparo: cada um chega ao programa
    /// no lugar da marca dele, a ROM na ordem de bytes que o nome diz, e o fim é conferido.
    #[test]
    fn o_preparo_recebe_os_arquivos_e_o_jogar_tambem() {
        let base = pasta_de_teste("preparo com espaço");
        let dir = base.join("port");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prepara.cmd"), "@echo off\r\necho progress 0.5 Montando\r\nif not exist \"%~1\" (echo error falta %1& exit /b 3)\r\n> \"%~dp0recebi.txt\" echo %~1^|%~2\r\nif \"%~3\"==\"ruim\" (echo wrong-input upd versao errada& exit /b 2)\r\nif not \"%~3\"==\"nada\" copy /y nul \"%~dp0jogo.exe\" >nul\r\n").unwrap();
        let rom = base.join("minha rom.n64");
        let mut bytes = vec![0u8; 0x1000];
        bytes[..4].copy_from_slice(&[0x40, 0x12, 0x37, 0x80]);
        std::fs::write(&rom, &bytes).unwrap();
        let upd = base.join("update.nsp");
        std::fs::write(&upd, b"u").unwrap();
        let perfil = |extra: &str| Lancador::do_texto(format!(r#"{{"inputs":[{{"id":"rom","role":"game","label":"A ROM","formats":[{{"type":"file","extensions":["z64","n64"]}}],"into":"dados","name":"base.z64"}},
            {{"id":"upd","role":"update","label":"A atualização","formats":[{{"type":"file","extensions":["nsp"]}}]}}],
            "prepare":{{"program":["prepara.cmd"],"args":["{{install}}/dados/base.z64","{{input:upd}}","{extra}"],"done":["{{install}}/jogo.exe"]}},
            "start":{{"program":["jogo.exe"],"args":["--rom","{{input:rom}}","{{input:nao-ha}}"]}}}}"#).as_bytes()).unwrap();
        let copias = Copias::from([("rom".to_string(), rom.clone()), ("upd".to_string(), upd.clone())]);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let rodar = |extra: &str| {
            let l = perfil(extra);
            let valores = por_no_lugar(&l, &copias, &dir, &obra())?;
            let lugares = Lugares { dir: &dir, valores: &valores, jogo: valores.get("rom").map(PathBuf::as_path) };
            rt.block_on(rodar_preparo(l.prepare.as_ref().unwrap(), &l, &lugares, &base.join("log.txt"), &obra()))?;
            receita_do_lancador(&l, &lugares).ok_or_else(|| "sem receita".to_string())
        };
        let erro = rodar("nada").unwrap_err();
        assert!(erro.contains("jogo.exe"), "terminou bem e não deixou o jogo: {erro}");
        let erro = rodar("ruim").unwrap_err();
        assert!(erro.contains("A atualização") && erro.contains("versao errada"), "{erro}");
        let r = rodar("bom").unwrap();
        assert_eq!(&std::fs::read(dir.join("dados/base.z64")).unwrap()[..4], &[0x80, 0x37, 0x12, 0x40]);
        let recebi = String::from_utf8_lossy(&std::fs::read(dir.join("recebi.txt")).unwrap()).into_owned();
        assert!(recebi.contains("base.z64|") && recebi.trim().ends_with("update.nsp"), "{recebi}");
        assert_eq!(r.args, ["--rom".to_string(), rom.to_string_lossy().into_owned()], "a marca sem arquivo sai inteira");
        assert!(!dir.join(".vitrine-tmp").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-rl-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// O defeito de "diz que instalou e não instalou": o instalador fechou sem deixar o jogo, e
    /// a pasta só tem o próprio instalador. Nada pode sair como jogo.
    #[test]
    fn instalador_que_nao_instalou_nao_vira_jogo() {
        let dir = pasta_de_teste("nao-instalou");
        let instalador = dir.join("Night-Watch-win64.exe");
        std::fs::write(&instalador, b"MZ........Inno Setup Setup Data (6.2.0)........").unwrap();
        let p = Port { id: "night-watch-zz9".into(), nome: "Night Watch ZZ9 Recomp".into(), tag: "v1".into(), ..Default::default() };
        assert!(e_instalador(&instalador), "reconhecido pelo conteúdo, mesmo sem 'setup' no nome");
        let desde = std::time::SystemTime::now();
        assert_eq!(jogo_depois_do_instalador(&p, &dir, &instalador, desde), None);
        // E o programa baixado sozinho também não é tomado por jogo.
        assert_eq!(programa(&p, &dir, None).filter(|x| !e_instalador(x)), None);

        // Quando o instalador deixa o jogo na pasta do port, é ele que abre.
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/NightWatch.exe"), vec![0u8; 4096]).unwrap();
        std::fs::write(dir.join("unins000.exe"), vec![0u8; 9000]).unwrap();
        assert_eq!(jogo_depois_do_instalador(&p, &dir, &instalador, desde), Some(dir.join("bin").join("NightWatch.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "Consta como instalado e não está": o pacote na pasta ainda não é o jogo.
    #[test]
    fn port_sem_o_jogo_nao_e_jogo_instalado() {
        // Burst Limit: o perfil diz o que a cópia tem, e a pasta do jogo só traz o aviso.
        let dir = pasta_de_teste("falta-jogo");
        std::fs::write(dir.join("burstlimit.exe"), vec![0u8; 4096]).unwrap();
        std::fs::create_dir_all(dir.join("game_data_root")).unwrap();
        std::fs::write(dir.join("game_data_root/PUT_GAME_FILES_HERE.txt"), b"x").unwrap();
        let p = Port { id: "bl".into(), como: "self".into(), plataforma: "Xbox 360".into(), contem: vec!["default.xex".into(), "LONG2DATA".into()], ..Default::default() };
        assert!(falta_jogo(&p, &dir, false, 0));
        assert_eq!(pasta_de_espera(&dir), Some(dir.join("game_data_root")));
        std::fs::write(dir.join("game_data_root/default.xex"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("game_data_root/LONG2DATA")).unwrap();
        assert!(!falta_jogo(&p, &dir, false, 0));
        let _ = std::fs::remove_dir_all(&dir);

        // DBZ Infinite World: sem perfil no catálogo, um builder que monta o jogo do disco.
        let dir = pasta_de_teste("falta-jogo-builder");
        std::fs::write(dir.join("DBZIW.exe"), vec![0u8; 4096]).unwrap();
        std::fs::create_dir_all(dir.join("dbziw-data/package")).unwrap();
        std::fs::write(dir.join("dbziw-data/package/tools.bin"), vec![0u8; 2 << 20]).unwrap();
        let p = Port { id: "iw".into(), plataforma: "PlayStation 2".into(), ..Default::default() };
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!(so_por_rastro(&p));
        // Instalado agora: o que está na pasta veio no pacote.
        assert!(falta_jogo(&p, &dir, false, agora));
        // Dados grandes gravados bem depois da instalação: o jogo foi montado.
        assert!(!falta_jogo(&p, &dir, false, agora - 3600));
        // Uma vez visto, continua valendo depois de uma atualização do port.
        assert!(!falta_jogo(&p, &dir, true, agora));
        // Sem data de instalação, a dúvida não vira "falta o jogo".
        assert!(!falta_jogo(&p, &dir, false, 0));
        // Jogo livre de PC sem perfil não pede cópia; quem recebe a cópia do Tungsten também não entra.
        assert!(!falta_jogo(&Port { plataforma: "PC".into(), ..Default::default() }, &dir, false, agora));
        assert!(!falta_jogo(&Port { plataforma: "Nintendo 64".into(), como: "folder".into(), ..Default::default() }, &dir, false, agora));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O `then_start` do perfil, na pasta do port, ganha de qualquer palpite.
    #[test]
    fn o_jogo_do_perfil_ganha_depois_do_instalador() {
        let dir = pasta_de_teste("then-start");
        let ports = ler(AMOSTRA);
        let totk = &ports[3];
        std::fs::write(dir.join("TotK-Setup.exe"), b"MZ Nullsoft Install System").unwrap();
        std::fs::write(dir.join("outro.exe"), vec![0u8; 90_000]).unwrap();
        std::fs::write(dir.join("totk.exe"), vec![0u8; 100]).unwrap();
        assert_eq!(jogo_depois_do_instalador(totk, &dir, &dir.join("TotK-Setup.exe"), std::time::SystemTime::now()), Some(dir.join("totk.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A imagem de Xbox vira a pasta que o port lê, sem a pessoa extrair nada.
    #[test]
    fn a_imagem_de_xbox_e_extraida_para_a_pasta_do_port() {
        let base = pasta_de_teste("xiso");
        // Uma imagem mínima: default.xex na raiz.
        let mut img = vec![0u8; 64 * 2048];
        let vd = 32 * 2048;
        img[vd..vd + 20].copy_from_slice(b"MICROSOFT*XBOX*MEDIA");
        img[vd + 20..vd + 24].copy_from_slice(&40u32.to_le_bytes());
        img[vd + 24..vd + 28].copy_from_slice(&2048u32.to_le_bytes());
        let raiz = 40 * 2048;
        for b in &mut img[raiz..raiz + 2048] { *b = 0xFF; }
        let nome = b"default.xex";
        img[raiz..raiz + 4].copy_from_slice(&[0, 0, 0, 0]);
        img[raiz + 4..raiz + 8].copy_from_slice(&44u32.to_le_bytes());
        img[raiz + 8..raiz + 12].copy_from_slice(&5u32.to_le_bytes());
        img[raiz + 12] = 0x20;
        img[raiz + 13] = nome.len() as u8;
        img[raiz + 14..raiz + 14 + nome.len()].copy_from_slice(nome);
        img[44 * 2048..44 * 2048 + 5].copy_from_slice(b"XEX2!");
        let iso = base.join("jogo.iso");
        std::fs::write(&iso, img).unwrap();

        let p = Port { como: "folder".into(), pasta: "game".into(), aceita: "folder".into(), extrair: "xdvdfs".into(), contem: vec!["default.xex".into()], ..Default::default() };
        assert!(p.extrai() && p.quer_arquivo() && p.quer_pasta());
        assert!(p.confere_copia(&iso).is_ok(), "a imagem já não precisa vir extraída");
        let dir = base.join("port");
        entregar_na_pasta(&p, &iso, &dir, &obra()).unwrap();
        assert_eq!(std::fs::read(dir.join("game/default.xex")).unwrap(), b"XEX2!");
        // Uma imagem que não é o disco certo é recusada com a frase certa.
        let outro = Port { contem: vec!["default.xbe".into()], ..p.clone() };
        let erro = entregar_na_pasta(&outro, &iso, &base.join("port2"), &obra()).unwrap_err();
        assert!(erro.contains("default.xbe"), "{erro}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Contra o catálogo de verdade: baixa e abre os pacotes pedidos em `VITRINE_RL_IDS`
    /// (ids separados por vírgula) e diz o que a instalação escolheria, sem rodar nada.
    #[test]
    #[ignore = "Baixa pacotes de verdade do GitHub; exige internet"]
    fn pacotes_de_verdade_tem_jogo() {
        let ids: Vec<String> = std::env::var("VITRINE_RL_IDS").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let c = super::super::http();
            let ports = ler(&texto(&c, CATALOGO).await.expect("catálogo"));
            let base = pasta_de_teste("de-verdade");
            let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
            for id in &ids {
                let Some(p) = ports.iter().find(|p| &p.id == id) else { println!("{id}: fora do catálogo"); continue };
                let dir = base.join(id);
                let r: Result<String, String> = async {
                    let baixado = obter(&c, p, &dir, &Obra::nova(id, &tx)).await?;
                    let nome = baixado.file_name().unwrap().to_string_lossy().into_owned();
                    if matches!(extensao(&nome).as_str(), "exe" | "msi") {
                        return Ok(format!("programa solto {nome}: instalador={} ({})", e_instalador(&baixado), achar::kind(&baixado)));
                    }
                    let do_pacote = abrir_pacote(&baixado, &dir, &p.nomes(), &[], &Obra::nova(id, &tx))?;
                    let _ = std::fs::remove_dir_all(dir.join(".baixando"));
                    let jogo = programa(p, &dir, do_pacote.as_deref());
                    let rel_jogo = jogo.as_ref().and_then(|j| j.strip_prefix(&dir).ok().map(Path::to_path_buf));
                    let setup = achar::find_setup(&dir, rel_jogo.as_deref());
                    Ok(format!("jogo={:?} setup={:?} start_do_perfil={:?}", rel_jogo, setup, p.start))
                }.await;
                println!("{id} [{:?}]: {}", p.modo(), r.unwrap_or_else(|e| format!("ERRO {e}")));
            }
            let _ = std::fs::remove_dir_all(&base);
        });
    }
}
