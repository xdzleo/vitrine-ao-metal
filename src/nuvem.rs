//! A conta de armazenamento onde os saves ficam: Google Drive, OneDrive, Dropbox, Box, pCloud,
//! MEGA, um servidor WebDAV (Nextcloud, ownCloud, Koofr…) ou uma pasta que outro programa já
//! sincroniza (o aplicativo do Drive, o Syncthing, um disco de rede).
//!
//! QUEM FALA COM OS PROVEDORES É O RCLONE, um executável só, de código aberto, que entende todos
//! eles. Ele é baixado no primeiro uso, da página oficial, na versão fixada aqui e com o SHA-256
//! conferido. A pasta sincronizada não usa rclone nenhum: é cópia de arquivo.
//!
//! O QUE FICA GUARDADO: o login de navegador (Google e os outros) fica na configuração do rclone,
//! cifrada por uma senha aleatória; a senha dela, e a do MEGA e do WebDAV, ficam cifradas pelo
//! Windows (DPAPI) nesta conta. Nenhuma delas passa por linha de comando, que qualquer programa
//! do PC consegue ler: vão por variável de ambiente ou pela entrada padrão.
//!
//! NO GOOGLE, SÓ O QUE É NOSSO: o acesso pedido é o `drive.file`, em que o programa só enxerga os
//! arquivos que ele mesmo criou. O resto do Drive da pessoa fica fora do alcance.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const VERSAO_RCLONE: &str = "1.76.1";
const RCLONE_ZIP: &str = "https://downloads.rclone.org/v1.76.1/rclone-v1.76.1-windows-amd64.zip";
const RCLONE_ZIP_SHA: &str = "dd427474e0cdb8bf1461c742340c893f153ec7bede92e5c1c80659248ec1dfa8";
const RCLONE_EXE_SHA: &str = "a85e45ea173c71fba29698c784a2af6173a3baafc522e67b409c3de6c4ad80c7";
/// A pasta dos saves na conta da pessoa.
pub const PASTA: &str = "Tungsten Saves";
/// Quanto a pessoa tem para entrar na conta pelo navegador.
const LOGIN: Duration = Duration::from_secs(5 * 60);
/// O nome da conexão na configuração do rclone.
const REMOTO: &str = "tungsten";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Provedor {
    GoogleDrive,
    OneDrive,
    Dropbox,
    Box,
    PCloud,
    Mega,
    WebDav,
    Pasta,
}

impl Provedor {
    pub const TODOS: [Self; 8] = [Self::GoogleDrive, Self::OneDrive, Self::Dropbox, Self::Box, Self::PCloud, Self::Mega, Self::WebDav, Self::Pasta];

    pub fn nome(self) -> &'static str {
        match self {
            Self::GoogleDrive => "Google Drive",
            Self::OneDrive => "OneDrive",
            Self::Dropbox => "Dropbox",
            Self::Box => "Box",
            Self::PCloud => "pCloud",
            Self::Mega => "MEGA",
            Self::WebDav => "Nextcloud, Koofr ou outro WebDAV",
            Self::Pasta => "Pasta sincronizada",
        }
    }
    pub fn frase(self) -> &'static str {
        match self {
            Self::GoogleDrive => "Entre pelo navegador. O Tungsten só enxerga os arquivos que ele mesmo criar no seu Drive.",
            Self::OneDrive => "Entre com a conta Microsoft pelo navegador.",
            Self::Dropbox | Self::Box | Self::PCloud => "Entre com a sua conta pelo navegador.",
            Self::Mega => "Digite o e-mail e a senha. Conta com verificação em duas etapas não entra por aqui.",
            Self::WebDav => "Digite o endereço, o usuário e a senha (de aplicativo, se o serviço tiver).",
            Self::Pasta => "Uma pasta do aplicativo do Drive, do Syncthing ou da rede: quem envia é ele.",
        }
    }
    /// O nome do provedor no rclone.
    fn tipo(self) -> &'static str {
        match self {
            Self::GoogleDrive => "drive",
            Self::OneDrive => "onedrive",
            Self::Dropbox => "dropbox",
            Self::Box => "box",
            Self::PCloud => "pcloud",
            Self::Mega => "mega",
            Self::WebDav => "webdav",
            Self::Pasta => "local",
        }
    }
    /// O login é numa página do navegador?
    pub fn pelo_navegador(self) -> bool {
        matches!(self, Self::GoogleDrive | Self::OneDrive | Self::Dropbox | Self::Box | Self::PCloud)
    }
    /// O que a pessoa digita: (título, dica, escondido).
    pub fn campos(self) -> &'static [(&'static str, &'static str, bool)] {
        match self {
            Self::Mega => &[("E-mail da conta MEGA", "voce@exemplo.com", false), ("Senha da conta MEGA", "A senha fica cifrada neste PC...", true)],
            Self::WebDav => &[
                ("Endereço WebDAV", "https://nuvem.exemplo.com/remote.php/dav/files/voce", false),
                ("Usuário do WebDAV", "Seu usuário ou e-mail...", false),
                ("Senha do WebDAV", "De preferência uma senha de aplicativo...", true),
            ],
            Self::Pasta => &[("Pasta sincronizada", "Exemplo: G:\\Meu Drive", false)],
            _ => &[],
        }
    }
}

/// A conta conectada, guardada cifrada.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Conexao {
    provedor: Provedor,
    /// A senha da configuração do rclone (login de navegador).
    #[serde(default)]
    senha_conf: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    usuario: String,
    /// A senha do MEGA ou do WebDAV, no formato do rclone.
    #[serde(default)]
    senha: String,
    #[serde(default)]
    pasta: PathBuf,
    automatico: bool,
}

/// O que a tela mostra da nuvem dos saves.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    pub conectado: Option<Provedor>,
    /// Quem é a conta, quando se sabe (o usuário, o servidor, a pasta).
    pub conta: String,
    /// Entrando numa conta agora.
    pub entrando: Option<Provedor>,
    pub automatico: bool,
    pub recado: String,
    pub erro: bool,
    /// Há uma credencial própria do Google neste PC.
    pub credencial: bool,
    pub lote: Option<crate::saves::LoteNuvem>,
    /// Quantas vezes uma conta entrou desde que o Tungsten abriu: a tela vê a que acabou de entrar.
    pub entradas: u32,
}

/// O que a pessoa está digitando para entrar (MEGA, WebDAV, pasta), um campo por vez.
#[derive(Default)]
pub struct Formulario {
    provedor: Option<Provedor>,
    valores: Vec<String>,
    pub texto: String,
    /// O campo foi confirmado: o laço passa ao próximo ou conecta.
    pub confirmado: bool,
}

impl Formulario {
    pub fn comecar(&mut self, provedor: Provedor) {
        self.cancelar();
        self.provedor = Some(provedor);
        self.texto = match provedor {
            Provedor::Pasta => pasta_sugerida(),
            Provedor::WebDav => crate::sources::clipboard_url().unwrap_or_default(),
            _ => String::new(),
        };
    }
    /// O campo de agora: (título, dica, escondido).
    pub fn campo(&self) -> (&'static str, &'static str, bool) {
        self.provedor.and_then(|p| p.campos().get(self.valores.len()).copied()).unwrap_or(("Nuvem", "", false))
    }
    /// Guarda o campo. Depois do último, devolve a conta para conectar.
    pub fn avancar(&mut self) -> Option<(Provedor, Vec<String>)> {
        self.confirmado = false;
        let p = self.provedor?;
        self.valores.push(std::mem::take(&mut self.texto));
        if self.valores.len() < p.campos().len() { return None; }
        self.provedor = None;
        Some((p, std::mem::take(&mut self.valores)))
    }
    pub fn cancelar(&mut self) {
        use zeroize::Zeroize;
        self.texto.zeroize();
        self.valores.zeroize();
        self.provedor = None;
        self.confirmado = false;
    }
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
static VERSAO: AtomicU64 = AtomicU64::new(1);
static CONEXAO: Mutex<Option<Option<Conexao>>> = Mutex::new(None);
static CANCELAR: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn trava<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Onde fica tudo o que é da nuvem dos saves neste PC.
pub fn pasta_local() -> PathBuf {
    std::env::var_os("VITRINE_NUVEM_DIR").map(PathBuf::from).unwrap_or_else(|| crate::emulators::directory().join("nuvem"))
}

fn arquivo_conexao() -> PathBuf {
    pasta_local().join("conexao.dpapi")
}
fn arquivo_conf() -> PathBuf {
    pasta_local().join("rclone.conf")
}
fn arquivo_credencial() -> PathBuf {
    pasta_local().join("google.dpapi")
}

fn conexao() -> Option<Conexao> {
    trava(&CONEXAO)
        .get_or_insert_with(|| crate::secrets::load_large(&arquivo_conexao()).ok().and_then(|b| serde_json::from_slice(&b).ok()))
        .clone()
}

fn guardar(c: Option<Conexao>) -> Result<(), String> {
    match &c {
        Some(c) => {
            std::fs::create_dir_all(pasta_local()).map_err(|e| e.to_string())?;
            let json = zeroize::Zeroizing::new(serde_json::to_vec(c).map_err(|e| e.to_string())?);
            crate::secrets::save_large(&arquivo_conexao(), &json).map_err(|e| e.to_string())?;
        }
        None => {
            let _ = std::fs::remove_file(arquivo_conexao());
            let _ = std::fs::remove_file(arquivo_conf());
        }
    }
    *trava(&CONEXAO) = Some(c);
    Ok(())
}

fn conta_de(c: &Conexao) -> String {
    match c.provedor {
        Provedor::Mega => c.usuario.clone(),
        Provedor::WebDav => {
            let servidor = c.url.split("://").nth(1).unwrap_or(&c.url).split('/').next().unwrap_or_default();
            format!("{} em {servidor}", c.usuario)
        }
        Provedor::Pasta => c.pasta.display().to_string(),
        _ => String::new(),
    }
}

/// Muda quando o estado muda: a tela só copia o estado quando há o que ver.
pub fn versao() -> u64 {
    VERSAO.load(Ordering::Acquire)
}
pub fn estado() -> Estado {
    trava(&ESTADO).get_or_insert_with(|| {
        let c = conexao();
        Estado {
            conectado: c.as_ref().map(|c| c.provedor),
            conta: c.as_ref().map(conta_de).unwrap_or_default(),
            automatico: c.as_ref().is_none_or(|c| c.automatico),
            credencial: arquivo_credencial().is_file(),
            ..Default::default()
        }
    }).clone()
}
pub(crate) fn mudar(f: impl FnOnce(&mut Estado)) {
    let _ = estado();
    if let Some(e) = trava(&ESTADO).as_mut() { f(e); }
    VERSAO.fetch_add(1, Ordering::AcqRel);
    crate::wake::notify();
}
fn dizer(recado: impl Into<String>, erro: bool) {
    let recado = recado.into();
    mudar(|e| { e.recado = recado; e.erro = erro; });
}

/// Há uma conta conectada?
pub fn ligada() -> bool {
    conexao().is_some()
}
/// Sincroniza sozinho ao abrir e ao fechar os jogos?
pub fn automatica() -> bool {
    conexao().is_some_and(|c| c.automatico)
}
pub fn alternar_automatico() {
    let Some(mut c) = conexao() else { return };
    c.automatico = !c.automatico;
    let ligado = c.automatico;
    match guardar(Some(c)) {
        Ok(()) => mudar(|e| {
            e.automatico = ligado;
            e.erro = false;
            e.recado = if ligado { "O save desce ao abrir o jogo e sobe ao fechar".into() } else { "Agora os saves só sincronizam quando você mandar".into() };
        }),
        Err(e) => dizer(format!("Não deu para guardar a escolha: {e}"), true),
    }
}

pub fn avisar_sem_conta() {
    dizer("Escolha antes uma das nuvens da lista", true);
}

/// Sai da conta. Os saves que já estão nela ficam lá.
pub fn desconectar() {
    cancelar();
    let _ = guardar(None);
    crate::saves::nuvem_trocou();
    mudar(|e| {
        e.conectado = None;
        e.conta.clear();
        e.lote = None;
        e.erro = false;
        e.recado = "Conta desconectada. Os saves que já estavam na nuvem continuam lá".into();
    });
}

pub fn cancelar() {
    if let Some(c) = trava(&CANCELAR).take() { c.store(true, Ordering::SeqCst); }
}

/// Entra numa conta. `valores`: o que a pessoa digitou, na ordem de `Provedor::campos`.
pub fn conectar(provedor: Provedor, valores: Vec<String>) {
    cancelar();
    let parar = Arc::new(AtomicBool::new(false));
    *trava(&CANCELAR) = Some(parar.clone());
    mudar(|e| { e.entrando = Some(provedor); e.erro = false; e.recado = format!("Conectando: {}…", provedor.nome()); });
    let _ = std::thread::Builder::new().name("vitrine-nuvem-login".into()).spawn(move || {
        // Um login por vez: a porta em que o navegador responde é uma só.
        static UM: Mutex<()> = Mutex::new(());
        let _um = trava(&UM);
        let valores = zeroize::Zeroizing::new(valores);
        let r = if parar.load(Ordering::SeqCst) { Err(CANCELADO.into()) } else { entrar(provedor, &valores, &parar) };
        let _ = std::fs::remove_file(pasta_local().join("novo.conf"));
        // Cancelado por outro login, que já começou: quem fala agora é ele.
        if r.is_err() && parar.load(Ordering::SeqCst) && trava(&CANCELAR).is_some() { return; }
        match r {
            Ok(c) => {
                let (conta, automatico) = (conta_de(&c), c.automatico);
                crate::saves::nuvem_trocou();
                match guardar(Some(c)) {
                    Ok(()) => mudar(|e| {
                        e.conectado = Some(provedor);
                        e.conta = conta;
                        e.automatico = automatico;
                        e.entrando = None;
                        e.lote = None;
                        e.erro = false;
                        e.entradas += 1;
                        e.recado = format!("Conectado. Os saves vão para a pasta {PASTA}");
                    }),
                    Err(erro) => mudar(|e| { e.entrando = None; e.erro = true; e.recado = format!("Não deu para guardar a conta: {erro}"); }),
                }
            }
            Err(erro) => mudar(|e| {
                e.entrando = None;
                e.erro = erro != CANCELADO;
                e.recado = if erro == CANCELADO { "Conexão cancelada".into() } else { format!("Não conectou: {erro}") };
            }),
        }
    });
}

const CANCELADO: &str = "cancelado";

fn aleatorio(n: usize) -> String {
    use rand::Rng;
    const LETRAS: &[u8] = b"abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut r = rand::rngs::OsRng;
    (0..n).map(|_| char::from(LETRAS[r.gen_range(0..LETRAS.len())])).collect()
}

fn entrar(provedor: Provedor, valores: &[String], parar: &AtomicBool) -> Result<Conexao, String> {
    std::fs::create_dir_all(pasta_local()).map_err(|e| e.to_string())?;
    let valor = |i: usize| valores.get(i).map(|v| v.trim().to_string()).unwrap_or_default();
    let mut c = Conexao {
        provedor,
        senha_conf: String::new(),
        url: String::new(),
        usuario: String::new(),
        senha: String::new(),
        pasta: PathBuf::new(),
        automatico: conexao().is_none_or(|c| c.automatico),
    };
    if provedor == Provedor::Pasta {
        c.pasta = PathBuf::from(valor(0));
        if !c.pasta.is_absolute() || !c.pasta.is_dir() { return Err("essa pasta não existe; confira o caminho".into()); }
        Destino::Pasta(c.pasta.join(PASTA)).conferir()?;
        return Ok(c);
    }
    let exe = ferramenta(parar)?;
    if provedor.pelo_navegador() {
        c.senha_conf = aleatorio(40);
        entrar_pelo_navegador(&exe, &c, parar)?;
        dizer(format!("Conferindo o acesso: {}…", provedor.nome()), false);
        // Confere com a configuração nova antes de trocar a que está em uso.
        let conf = pasta_local().join("novo.conf");
        Destino::Rclone(Rclone { exe, conexao: c.clone(), conf: conf.clone() }).conferir()?;
        std::fs::rename(&conf, arquivo_conf()).map_err(|e| format!("não deu para guardar o login: {e}"))?;
        return Ok(c);
    }
    let senha = if provedor == Provedor::WebDav {
        c.url = endereco_webdav(&valor(0))?;
        c.usuario = valor(1);
        valores.get(2)
    } else {
        c.usuario = valor(0);
        valores.get(1)
    };
    if c.usuario.is_empty() { return Err("o usuário ficou vazio".into()); }
    let senha = senha.filter(|s| !s.is_empty()).ok_or("a senha ficou vazia")?;
    // O rclone só aceita a senha no formato dele. Ela vai pela entrada padrão.
    let r = rodar(&exe, &["obscure", "-"], &[], Some(senha.as_bytes()), Duration::from_secs(20), Some(parar), None)?;
    if r.codigo != 0 { return Err(explicar(&r.erro)); }
    c.senha = r.saida.trim().to_string();
    Destino::Rclone(Rclone { exe, conexao: c.clone(), conf: PathBuf::new() }).conferir()?;
    Ok(c)
}

/// O endereço do WebDAV: só HTTPS, a não ser num servidor da própria casa.
fn endereco_webdav(url: &str) -> Result<String, String> {
    let url = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    let u = reqwest::Url::parse(&url).map_err(|_| "o endereço do WebDAV não é válido")?;
    let servidor = u.host_str().unwrap_or_default();
    let casa = match servidor.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip.is_private() || ip.is_loopback(),
        Err(_) => !servidor.is_empty() && !servidor.contains(':') && (!servidor.contains('.') || servidor.ends_with(".local")),
    };
    match u.scheme() {
        "https" => Ok(url),
        "http" if casa => Ok(url),
        "http" => Err("esse endereço é http, sem cifra: a senha iria aberta pela internet. Use https".into()),
        _ => Err("o endereço do WebDAV começa com https://".into()),
    }
}

/* O LOGIN DE NAVEGADOR, NUM PROCESSO SÓ. O rclone escuta em 127.0.0.1:53682, a pessoa entra na
 * página do próprio provedor (a senha dela nunca passa por aqui) e a resposta volta para o
 * rclone, que grava o acesso numa configuração que JÁ NASCEU CIFRADA: por isso ela é criada
 * vazia e cifrada antes. O navegador quem abre é o Tungsten, sem os direitos de administrador. */
fn entrar_pelo_navegador(exe: &Ferramenta, c: &Conexao, parar: &AtomicBool) -> Result<(), String> {
    let conf = pasta_local().join("novo.conf");
    let _ = std::fs::remove_file(&conf);
    let conf_txt = conf.display().to_string();
    let minuto = Duration::from_secs(60);
    let certo = |r: Saida| if r.codigo == 0 { Ok(()) } else { Err(explicar(&r.erro)) };
    certo(rodar(exe, &["config", "create", "base", "local", "--config", &conf_txt, "--ask-password=false"], &[], None, minuto, Some(parar), None)?)?;
    // A senha chega pela variável de ambiente: na linha de comando fica só o nome dela.
    let cmd = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\System32\\cmd.exe /d /c echo %TUNGSTEN_RC%";
    certo(rodar(exe, &["config", "encryption", "set", "--config", &conf_txt, "--ask-password=false", "--password-command", &cmd],
        &[("TUNGSTEN_RC".into(), c.senha_conf.clone())], None, minuto, Some(parar), None)?)?;
    // Conferido, e não suposto: sem a cifra, o login ficaria aberto no disco.
    if !std::fs::read_to_string(&conf).unwrap_or_default().contains("RCLONE_ENCRYPT") { return Err("não deu para cifrar o login neste PC".into()); }

    let pagina = pasta_local().join("pagina.html");
    std::fs::write(&pagina, PAGINA).map_err(|e| e.to_string())?;
    let modelo = format!("config_template_file={}", pagina.display());
    let mut args: Vec<&str> = vec!["config", "create", REMOTO, c.provedor.tipo(), "config_is_local=true", "config_auth_no_browser=true", &modelo];
    match c.provedor {
        Provedor::GoogleDrive => args.push("scope=drive.file"),
        // Sem o acesso a sites do SharePoint, que conta de empresa costuma barrar.
        Provedor::OneDrive => args.push("access_scopes=Files.Read Files.ReadWrite Files.Read.All Files.ReadWrite.All offline_access"),
        _ => {}
    }
    args.extend(["--config", &conf_txt, "--ask-password=false"]);
    let env = ambiente_do_login(c);
    // A credencial de todos do rclone precisa ser pedida por nome.
    if c.provedor == Provedor::GoogleDrive && env.len() == 1 { args.push("config_shared_client_id=true"); }
    let nome = c.provedor.nome();
    let abriu = AtomicBool::new(false);
    let linha = |l: &str| {
        let Some(url) = l.split_whitespace().find(|p| p.starts_with("http://127.0.0.1:53682/auth?state=")) else { return };
        if abriu.swap(true, Ordering::SeqCst) { return; }
        crate::launch::hand_to_system(url);
        dizer(format!("{nome}: entre na página que abriu no navegador. Apertar A aqui cancela"), false);
    };
    let r = rodar(exe, &args, &env, None, LOGIN, Some(parar), Some(&linha))?;
    if r.codigo != 0 {
        if r.erro.contains("access_denied") { return Err("o acesso foi recusado na página".into()); }
        if r.erro.contains("53682") && r.erro.contains("bind") { return Err("outro login está usando a porta 53682; feche-o e tente de novo".into()); }
        return Err(explicar(&r.erro));
    }
    Ok(())
}

/// O que o rclone precisa para abrir a configuração cifrada (e a credencial própria do Google).
fn ambiente_do_login(c: &Conexao) -> Vec<(String, String)> {
    let mut v = vec![("RCLONE_CONFIG_PASS".to_string(), c.senha_conf.clone())];
    if c.provedor == Provedor::GoogleDrive {
        if let Some((id, segredo)) = credencial_google() {
            v.push(("RCLONE_DRIVE_CLIENT_ID".into(), id));
            v.push(("RCLONE_DRIVE_CLIENT_SECRET".into(), segredo));
        }
    }
    v
}

const PAGINA: &str = r#"<!doctype html><html lang="pt-BR"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Tungsten</title>
<style>body{margin:0;height:100vh;display:grid;place-items:center;background:#0e0f13;color:#f3f3f5;font:20px/1.5 "Segoe UI",sans-serif;text-align:center}h1{font-weight:600;margin:0 0 8px}p{color:#a9abb5;margin:0;max-width:34em}</style>
<div>{{ if .OK }}<h1>Conta conectada</h1><p>Pode fechar esta página e voltar ao Tungsten.</p>{{ else }}<h1>Não conectou</h1><p>{{ .Description }}</p><p>Volte ao Tungsten e tente de novo.</p>{{ end }}</div></html>
"#;

/* ------------------------------------------------------------------ */
/* A credencial própria do Google                                      */
/* ------------------------------------------------------------------ */

/* POR QUE EXISTE: sem ela, o Drive usa a credencial que o rclone divide com todo mundo, e o autor
 * dele avisou que ela terá limite pesado a partir de abril de 2027. Quem cria a sua no Google
 * Cloud (tipo "App para computador") baixa um `client_secret_….json`, e é ele que entra aqui.
 * Compilar com TUNGSTEN_GOOGLE_ID e TUNGSTEN_GOOGLE_SECRET põe uma para todo mundo. */
fn credencial_google() -> Option<(String, String)> {
    if let Some(c) = crate::secrets::load_large(&arquivo_credencial()).ok().and_then(|b| ler_credencial(&b).ok()) { return Some(c); }
    match (option_env!("TUNGSTEN_GOOGLE_ID"), option_env!("TUNGSTEN_GOOGLE_SECRET")) {
        (Some(id), Some(segredo)) if !id.is_empty() => Some((id.into(), segredo.into())),
        _ => None,
    }
}

fn ler_credencial(json: &[u8]) -> Result<(String, String), String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "o arquivo não é uma credencial do Google")?;
    if v.get("web").is_some() { return Err("essa credencial é de site: no Google Cloud, crie uma do tipo App para computador".into()); }
    let i = &v["installed"];
    match (i["client_id"].as_str(), i["client_secret"].as_str()) {
        (Some(id), Some(s)) if id.ends_with(".apps.googleusercontent.com") && !s.is_empty() => Ok((id.into(), s.into())),
        _ => Err("o arquivo não é uma credencial do Google".into()),
    }
}

/// Usa o `client_secret_….json` mais novo da pasta Downloads; com uma já guardada, esquece-a.
pub fn alternar_credencial() {
    if arquivo_credencial().is_file() {
        let _ = std::fs::remove_file(arquivo_credencial());
        mudar(|e| { e.credencial = false; e.erro = false; e.recado = "Credencial removida. Conecte o Google Drive de novo".into(); });
        return;
    }
    let achado = crate::sources::downloads_folder().into_iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy().to_lowercase(); n.starts_with("client_secret") && n.ends_with(".json") }))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    let r = achado.ok_or_else(|| "Nenhum client_secret….json na pasta Downloads: baixe a credencial no Google Cloud".to_string()).and_then(|p| {
        let b = zeroize::Zeroizing::new(crate::update_store::read_bounded(&p, 64 * 1024).map_err(|e| e.to_string())?);
        ler_credencial(&b)?;
        std::fs::create_dir_all(pasta_local()).map_err(|e| e.to_string())?;
        crate::secrets::save_large(&arquivo_credencial(), &b).map_err(|e| e.to_string())
    });
    match r {
        Ok(()) => mudar(|e| { e.credencial = true; e.erro = false; e.recado = "Credencial guardada. Conecte o Google Drive de novo para usá-la".into(); }),
        Err(e) => dizer(e, true),
    }
}

/// Uma pasta que algum programa de nuvem já sincroniza neste PC, para o campo abrir preenchido.
pub fn pasta_sugerida() -> String {
    let env = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let dropbox = env("LOCALAPPDATA").and_then(|l| std::fs::read(l.join("Dropbox/info.json")).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| ["personal", "business"].iter().find_map(|k| v[*k]["path"].as_str().map(PathBuf::from)));
    // O aplicativo do Google Drive monta um disco com "Meu Drive" dentro.
    let drive = (b'D'..=b'Z').filter(|l| disco_pronto(*l))
        .flat_map(|l| ["Meu Drive", "My Drive"].map(|n| PathBuf::from(format!("{}:\\{n}", l as char)))).find(|p| p.is_dir());
    let icloud = env("USERPROFILE").map(|u| u.join("iCloudDrive"));
    [drive, env("OneDrive"), dropbox, icloud].into_iter().flatten().find(|p| p.is_dir()).map(|p| p.display().to_string()).unwrap_or_default()
}

/// Um disco deste PC. O de rede fica de fora: perguntar por um que caiu leva segundos.
fn disco_pronto(letra: u8) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    let raiz = windows::core::HSTRING::from(format!("{}:\\", letra as char));
    // 2 removível, 3 fixo (o do Google Drive se mostra como fixo).
    matches!(unsafe { GetDriveTypeW(&raiz) }, 2 | 3)
}

/* ------------------------------------------------------------------ */
/* O rclone                                                            */
/* ------------------------------------------------------------------ */

/// O executável conferido. O arquivo fica aberto enquanto ele vale: ninguém o troca entre a
/// conferência e o uso (o Tungsten roda como administrador, e o rclone herda isso).
#[derive(Clone)]
struct Ferramenta {
    exe: PathBuf,
    _preso: Arc<std::fs::File>,
}

fn ferramenta(parar: &AtomicBool) -> Result<Ferramenta, String> {
    static PRONTA: Mutex<Option<Ferramenta>> = Mutex::new(None);
    let mut pronta = trava(&PRONTA);
    if let Some(f) = &*pronta { return Ok(f.clone()); }
    let dir = crate::emulators::directory().join("ferramentas").join(format!("rclone-{VERSAO_RCLONE}"));
    let exe = dir.join("rclone.exe");
    let confere = || crate::update_store::sha256(&exe).ok().as_deref() == Some(RCLONE_EXE_SHA);
    if !exe.is_file() || !confere() { instalar(&dir, &exe, parar)?; }
    // Só leitura para os outros: sem escrita e sem apagar.
    let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(&exe).map_err(|e| format!("rclone: {e}"))?;
    if !confere() { return Err("o rclone baixado não confere com o oficial".into()); }
    let f = Ferramenta { exe: exe.clone(), _preso: Arc::new(preso) };
    *pronta = Some(f.clone());
    Ok(f)
}

fn instalar(dir: &Path, exe: &Path, parar: &AtomicBool) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let pacote = dir.join(format!("rclone-{}.zip", aleatorio(6)));
    let passo = std::cell::Cell::new(u32::MAX);
    let trazer = || -> Result<(), String> {
        let r = crate::runtimes::baixar(RCLONE_ZIP, &pacote, parar, &|f| {
            let p = (f * 10.0) as u32;
            if passo.replace(p) != p { dizer(format!("Baixando o rclone, que fala com as nuvens… {}%", p * 10), false); }
        });
        if parar.load(Ordering::SeqCst) { return Err(CANCELADO.into()); }
        r?;
        if crate::update_store::sha256(&pacote).ok().as_deref() != Some(RCLONE_ZIP_SHA) { return Err("o rclone baixado não confere com o oficial".into()); }
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&pacote).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let nome = zip.file_names().find(|n| n.ends_with("/rclone.exe")).map(str::to_string).ok_or("o pacote veio sem o rclone.exe")?;
        let mut dados = Vec::new();
        zip.by_name(&nome).map_err(|e| e.to_string())?.take(200 * 1024 * 1024).read_to_end(&mut dados).map_err(|e| e.to_string())?;
        crate::update_store::atomic(exe, &dados).map_err(|e| e.to_string())
    };
    let r = trazer();
    let _ = std::fs::remove_file(&pacote);
    r
}

struct Saida {
    codigo: i32,
    saida: String,
    erro: String,
}

/// Roda o rclone até o fim, com limite de tempo. `linha`: cada linha do erro padrão, na hora.
fn rodar(f: &Ferramenta, args: &[&str], env: &[(String, String)], entrada: Option<&[u8]>, limite: Duration, parar: Option<&AtomicBool>, linha: Option<&dyn Fn(&str)>) -> Result<Saida, String> {
    use std::process::Stdio;
    let mut c = std::process::Command::new(&f.exe);
    c.args(args).stdin(if entrada.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW);
    // As variáveis RCLONE_* da pessoa não mudam o que este rclone faz.
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_uppercase().starts_with("RCLONE_") { c.env_remove(k); }
    }
    c.envs(env.iter().map(|(k, v)| (k, v)));
    let mut filho = c.spawn().map_err(|e| format!("o rclone não abriu: {e}"))?;
    // Fechar o Tungsten no meio do login não deixa o rclone preso na porta.
    let _preso = prender(&filho);
    if let (Some(dados), Some(mut p)) = (entrada, filho.stdin.take()) { let _ = p.write_all(dados); }
    let mut so = filho.stdout.take().ok_or("sem a saída do rclone")?;
    let se = filho.stderr.take().ok_or("sem a saída do rclone")?;
    let fio = std::thread::spawn(move || { let mut v = Vec::new(); let _ = so.read_to_end(&mut v); String::from_utf8_lossy(&v).into_owned() });
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let fio_erro = std::thread::spawn(move || {
        for l in std::io::BufRead::lines(std::io::BufReader::new(se)).map_while(Result::ok) { let _ = tx.send(l); }
    });
    let inicio = Instant::now();
    let mut erro = String::new();
    let juntar = |erro: &mut String| while let Ok(l) = rx.try_recv() {
        if let Some(f) = linha { f(&l); }
        if erro.len() < 64 * 1024 { erro.push_str(&l); erro.push('\n'); }
    };
    let fim = loop {
        juntar(&mut erro);
        match filho.try_wait() {
            Ok(Some(s)) => break Ok(s.code().unwrap_or(-1)),
            Err(e) => break Err(e.to_string()),
            Ok(None) => {}
        }
        let motivo = if parar.is_some_and(|p| p.load(Ordering::SeqCst)) { CANCELADO } else if inicio.elapsed() > limite { DEMOROU } else {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        };
        let _ = filho.kill();
        let _ = filho.wait();
        break Err(motivo.to_string());
    };
    let saida = fio.join().unwrap_or_default();
    let _ = fio_erro.join();
    juntar(&mut erro);
    Ok(Saida { codigo: fim?, saida, erro })
}

const DEMOROU: &str = "a nuvem demorou demais para responder";

struct Preso(windows::Win32::Foundation::HANDLE);
impl Drop for Preso {
    fn drop(&mut self) { unsafe { let _ = windows::Win32::Foundation::CloseHandle(self.0); } }
}
fn prender(filho: &std::process::Child) -> Option<Preso> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};
    unsafe {
        let job = Preso(CreateJobObjectW(None, None).ok()?);
        let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&limites as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of_val(&limites) as u32).ok()?;
        AssignProcessToJobObject(job.0, HANDLE(filho.as_raw_handle())).ok()?;
        Some(job)
    }
}

/// O erro do rclone, em inglês e comprido, dito para quem está no sofá.
fn explicar(erro: &str) -> String {
    let e = erro.to_lowercase();
    let tem = |l: &[&str]| l.iter().any(|x| e.contains(x));
    if tem(&["invalid_grant", "token expired", "expired_access_token", "couldn't fetch token", "empty token", "unauthenticated", "token has been revoked"]) {
        "o login da nuvem venceu: conecte a conta de novo em Configurações › Saves na nuvem".into()
    } else if tem(&["storagequotaexceeded", "insufficient_space", "insufficientstorage", "insufficient storage", "over quota", "quota has been exceeded", "quotalimitreached"]) {
        "a nuvem está cheia".into()
    } else if tem(&["ratelimit", "rate limit", "too many requests", "error 429"]) {
        "a nuvem pediu para esperar: muitos pedidos agora".into()
    } else if tem(&["no such host", "dial tcp", "connection reset", "i/o timeout", "network is unreachable", "tls handshake", "deadline exceeded"]) {
        "sem internet, ou a nuvem não respondeu".into()
    } else if tem(&["401 unauthorized", "couldn't login", "authentication failed", "status 401"]) {
        "usuário ou senha não aceitos".into()
    } else if tem(&["403 forbidden", "error 403", "access denied", "permission denied"]) {
        "a nuvem recusou o acesso".into()
    } else {
        let l = erro.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("o rclone parou sem dizer por quê");
        // Sem a data e o nível que o rclone põe na frente.
        let l = l.split_once(" : ").or_else(|| l.split_once(": ")).filter(|(a, _)| a.starts_with("20") && a.len() < 40).map_or(l, |(_, b)| b);
        l.chars().take(160).collect()
    }
}

/* ------------------------------------------------------------------ */
/* Os arquivos na nuvem                                                */
/* ------------------------------------------------------------------ */

#[derive(Clone)]
pub struct Rclone {
    exe: Ferramenta,
    conexao: Conexao,
    conf: PathBuf,
}

/// Onde os saves ficam. As pastas de dentro são uma por jogo.
#[derive(Clone)]
pub enum Destino {
    Rclone(Rclone),
    Pasta(PathBuf),
}

/// O destino da conta conectada.
pub fn destino() -> Result<Destino, String> {
    let c = conexao().ok_or("nenhuma nuvem conectada")?;
    if c.provedor == Provedor::Pasta {
        if !c.pasta.is_dir() { return Err(format!("a pasta {} não está disponível agora", c.pasta.display())); }
        return Ok(Destino::Pasta(c.pasta.join(PASTA)));
    }
    Ok(Destino::Rclone(Rclone { exe: ferramenta(&AtomicBool::new(false))?, conexao: c, conf: arquivo_conf() }))
}

impl Rclone {
    fn ambiente(&self) -> Vec<(String, String)> {
        let c = &self.conexao;
        if c.provedor.pelo_navegador() { return ambiente_do_login(c); }
        let k = |n: &str| format!("RCLONE_CONFIG_{}_{n}", REMOTO.to_uppercase());
        let mut v = vec![(k("TYPE"), c.provedor.tipo().to_string()), (k("USER"), c.usuario.clone()), (k("PASS"), c.senha.clone())];
        if c.provedor == Provedor::WebDav { v.push((k("URL"), c.url.clone())); }
        v
    }
    fn rodar(&self, args: &[&str], limite: Duration) -> Result<Saida, String> {
        // Sem configuração em arquivo (MEGA e WebDAV), o rclone não procura a da pessoa.
        let conf = if self.conf.as_os_str().is_empty() { "NUL".to_string() } else { self.conf.display().to_string() };
        let mut a = args.to_vec();
        a.extend(["--config", &conf, "--ask-password=false", "--log-level", "ERROR", "--retries", "2", "--low-level-retries", "4", "--contimeout", "10s", "--timeout", "60s"]);
        rodar(&self.exe, &a, &self.ambiente(), None, limite, None, None)
    }
    /// O mesmo, com o código de saída diferente de zero já como erro.
    fn fazer(&self, args: &[&str], limite: Duration) -> Result<(), String> {
        let s = self.rodar(args, limite)?;
        if s.codigo == 0 { Ok(()) } else { Err(explicar(&s.erro)) }
    }
    fn em(&self, resto: &str) -> String {
        if resto.is_empty() { format!("{REMOTO}:{PASTA}") } else { format!("{REMOTO}:{PASTA}/{resto}") }
    }
    fn lsjson(&self, onde: &str, extra: &[&str], limite: Duration) -> Result<Vec<String>, String> {
        let em = self.em(onde);
        let mut a = vec!["lsjson", em.as_str(), "--files-only", "--no-modtime", "--no-mimetype"];
        a.extend(extra);
        let s = self.rodar(&a, limite)?;
        // 3: a pasta não existe ainda.
        if s.codigo == 3 { return Ok(Vec::new()); }
        if s.codigo != 0 { return Err(explicar(&s.erro)); }
        let v: Vec<serde_json::Value> = serde_json::from_str(&s.saida).map_err(|_| "a nuvem respondeu algo que não deu para ler")?;
        Ok(v.iter().filter_map(|i| i["Path"].as_str().map(str::to_string)).collect())
    }
}

/// Um envio ou uma descida de save grande numa internet lenta ainda termina.
const TRANSFERENCIA: Duration = Duration::from_secs(60 * 60);

impl Destino {
    /// Os arquivos da pasta de um jogo. Pasta que ainda não existe é vazia.
    pub fn listar(&self, chave: &str, limite: Duration) -> Result<Vec<String>, String> {
        match self {
            Destino::Pasta(raiz) => Ok(nomes(&raiz.join(chave), false)),
            Destino::Rclone(r) => r.lsjson(chave, &[], limite),
        }
    }

    /// Todos os jogos de uma vez: a chave de cada um e os arquivos dele.
    pub fn listar_tudo(&self) -> Result<HashMap<String, Vec<String>>, String> {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        match self {
            Destino::Pasta(raiz) => for chave in nomes(raiz, true) {
                let v = nomes(&raiz.join(&chave), false);
                m.insert(chave, v);
            },
            Destino::Rclone(r) => for p in r.lsjson("", &["-R", "--max-depth", "2", "--fast-list"], Duration::from_secs(300))? {
                if let Some((chave, nome)) = p.split_once('/') { m.entry(chave.into()).or_default().push(nome.into()); }
            },
        }
        Ok(m)
    }

    pub fn enviar(&self, arquivo: &Path, chave: &str, nome: &str) -> Result<(), String> {
        match self {
            Destino::Pasta(raiz) => {
                let dir = raiz.join(chave);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                copiar(arquivo, &dir.join(nome))
            }
            Destino::Rclone(r) => r.fazer(&["copyto", &arquivo.display().to_string(), &r.em(&format!("{chave}/{nome}"))], TRANSFERENCIA),
        }
    }

    pub fn baixar(&self, chave: &str, nome: &str, arquivo: &Path) -> Result<(), String> {
        match self {
            Destino::Pasta(raiz) => copiar(&raiz.join(chave).join(nome), arquivo),
            Destino::Rclone(r) => r.fazer(&["copyto", &r.em(&format!("{chave}/{nome}")), &arquivo.display().to_string()], TRANSFERENCIA),
        }
    }

    pub fn apagar(&self, chave: &str, nome: &str) -> Result<(), String> {
        match self {
            Destino::Pasta(raiz) => std::fs::remove_file(raiz.join(chave).join(nome)).map_err(|e| e.to_string()),
            Destino::Rclone(r) => r.fazer(&["deletefile", &r.em(&format!("{chave}/{nome}"))], Duration::from_secs(60)),
        }
    }

    /// Escreve, lê de volta e apaga um arquivo: a conta aceita de verdade o que vem depois.
    fn conferir(&self) -> Result<(), String> {
        let (marca, nome) = (aleatorio(16), format!("teste-{}.txt", aleatorio(6)));
        let (ida, volta) = (pasta_local().join("ida.txt"), pasta_local().join("volta.txt"));
        let _ = std::fs::remove_file(&volta);
        std::fs::write(&ida, &marca).map_err(|e| e.to_string())?;
        let r = self.enviar(&ida, "teste", &nome).and_then(|()| self.baixar("teste", &nome, &volta));
        let voltou = std::fs::read_to_string(&volta).unwrap_or_default();
        if r.is_ok() { let _ = self.apagar("teste", &nome); }
        match self {
            Destino::Pasta(raiz) => { let _ = std::fs::remove_dir(raiz.join("teste")); }
            Destino::Rclone(c) if r.is_ok() => { let _ = c.rodar(&["rmdir", &c.em("teste")], Duration::from_secs(30)); }
            _ => {}
        }
        let _ = std::fs::remove_file(&ida);
        let _ = std::fs::remove_file(&volta);
        r?;
        if voltou == marca { Ok(()) } else { Err("a nuvem não devolveu o arquivo de teste".into()) }
    }
}

fn nomes(dir: &Path, pastas: bool) -> Vec<String> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir() == pastas)
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

/// Escreve ao lado e troca o nome: quem sincroniza a pasta nunca envia um arquivo pela metade.
fn copiar(de: &Path, para: &Path) -> Result<(), String> {
    let mut novo = para.as_os_str().to_os_string();
    novo.push(".tmp");
    let novo = PathBuf::from(novo);
    std::fs::copy(de, &novo).and_then(|_| std::fs::rename(&novo, para)).map_err(|e| { let _ = std::fs::remove_file(&novo); e.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credencial_do_google_so_a_de_computador() {
        let boa = br#"{"installed":{"client_id":"1-a.apps.googleusercontent.com","client_secret":"s"}}"#;
        assert_eq!(ler_credencial(boa).unwrap(), ("1-a.apps.googleusercontent.com".into(), "s".into()));
        assert!(ler_credencial(br#"{"web":{"client_id":"1-a.apps.googleusercontent.com","client_secret":"s"}}"#).unwrap_err().contains("computador"));
        assert!(ler_credencial(b"{}").is_err());
        assert!(ler_credencial(b"oi").is_err());
    }

    #[test]
    fn webdav_so_cifrado_fora_de_casa() {
        assert_eq!(endereco_webdav("nuvem.exemplo.com/dav").unwrap(), "https://nuvem.exemplo.com/dav");
        assert!(endereco_webdav("http://192.168.0.10:8080/dav").is_ok());
        assert!(endereco_webdav("http://nas/dav").is_ok());
        assert!(endereco_webdav("http://nuvem.exemplo.com/dav").is_err());
        assert!(endereco_webdav("http://[2001:db8::1]/dav").is_err());
        assert!(endereco_webdav("ftp://nuvem.exemplo.com").is_err());
    }

    #[test]
    fn os_erros_do_rclone_viram_frase() {
        assert!(explicar("oauth2: \"invalid_grant\" \"Token has been expired or revoked.\"").contains("conecte a conta de novo"));
        assert!(explicar("googleapi: Error 403: The user's Drive storage quota has been exceeded., storageQuotaExceeded").contains("cheia"));
        assert!(explicar("dial tcp: lookup www.googleapis.com: no such host").contains("internet"));
        assert_eq!(explicar("2026/12/22 13:00:00 ERROR : algo novo"), "algo novo");
    }

    #[test]
    fn o_formulario_passa_campo_a_campo() {
        let mut f = Formulario::default();
        f.comecar(Provedor::Mega);
        assert_eq!((f.campo().0, f.campo().2), ("E-mail da conta MEGA", false));
        f.texto = "a@b".into();
        assert!(f.avancar().is_none());
        assert_eq!((f.campo().0, f.campo().2), ("Senha da conta MEGA", true));
        f.texto = "s".into();
        assert_eq!(f.avancar().unwrap(), (Provedor::Mega, vec!["a@b".to_string(), "s".into()]));
        assert!(f.texto.is_empty() && f.avancar().is_none());
    }

    #[test]
    fn pasta_guarda_lista_e_devolve() {
        let base = std::env::temp_dir().join(format!("vitrine-nuvem-pasta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let d = Destino::Pasta(base.join(PASTA));
        assert!(d.listar("jogo", LOGIN).unwrap().is_empty(), "pasta que não existe é vazia");
        let f = base.join("a.zip");
        std::fs::write(&f, b"abc").unwrap();
        d.enviar(&f, "jogo", "v1.zip").unwrap();
        assert_eq!(d.listar("jogo", LOGIN).unwrap(), ["v1.zip"]);
        assert_eq!(d.listar_tudo().unwrap()["jogo"], ["v1.zip"]);
        d.baixar("jogo", "v1.zip", &base.join("b.zip")).unwrap();
        assert_eq!(std::fs::read(base.join("b.zip")).unwrap(), b"abc");
        d.apagar("jogo", "v1.zip").unwrap();
        assert!(d.listar("jogo", LOGIN).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Baixa o rclone de verdade e fala com um servidor WebDAV levantado neste PC.
    /// Conecta uma pasta em `VITRINE_NUVEM_DIR`, para capturar as telas de quem tem conta.
    #[test]
    #[ignore = "prepara a pasta das capturas"]
    fn conta_para_capturas() {
        let dir = std::env::var_os("VITRINE_NUVEM_DIR").map(PathBuf::from).expect("VITRINE_NUVEM_DIR");
        let pasta = dir.join("Meu Drive");
        std::fs::create_dir_all(&pasta).unwrap();
        guardar(Some(Conexao { provedor: Provedor::Pasta, senha_conf: String::new(), url: String::new(), usuario: String::new(), senha: String::new(), pasta, automatico: false })).unwrap();
    }

    #[test]
    #[ignore = "baixa o rclone e abre um servidor local"]
    fn webdav_de_verdade() {
        let base = std::env::temp_dir().join(format!("vitrine-nuvem-dav-{}", std::process::id()));
        std::fs::create_dir_all(base.join("servidor")).unwrap();
        let f = ferramenta(&AtomicBool::new(false)).unwrap();
        let mut servidor = std::process::Command::new(&f.exe)
            .args(["serve", "webdav", &base.join("servidor").display().to_string(), "--addr", "127.0.0.1:53999", "--user", "ana", "--pass", "segredo", "--config", "NUL"])
            .creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let campos = |senha: &str| ["http://127.0.0.1:53999", "ana", senha].map(String::from).to_vec();
            let c = entrar(Provedor::WebDav, &campos("segredo"), &AtomicBool::new(false)).unwrap();
            let e = entrar(Provedor::WebDav, &campos("errada"), &AtomicBool::new(false)).err().unwrap();
            assert!(e.contains("senha"), "{e}");
            let d = Destino::Rclone(Rclone { exe: f.clone(), conexao: c, conf: PathBuf::new() });
            assert!(d.listar("jogo", LOGIN).unwrap().is_empty());
            let a = base.join("a.zip");
            std::fs::write(&a, b"abc").unwrap();
            let nome = "Pokémon & Cia 22-12-2026 14h30 SALA (1-2-3-abcd).zip";
            d.enviar(&a, "jogo", nome).unwrap();
            assert_eq!(d.listar("jogo", LOGIN).unwrap(), [nome]);
            assert_eq!(d.listar_tudo().unwrap()["jogo"], [nome]);
            d.baixar("jogo", nome, &base.join("b.zip")).unwrap();
            assert_eq!(std::fs::read(base.join("b.zip")).unwrap(), b"abc");
            d.apagar("jogo", nome).unwrap();
            assert!(d.listar("jogo", LOGIN).unwrap().is_empty());
        }));
        let _ = servidor.kill();
        let _ = servidor.wait();
        let _ = std::fs::remove_dir_all(&base);
        if let Err(e) = r { std::panic::resume_unwind(e); }
    }
}
