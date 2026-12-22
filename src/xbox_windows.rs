//! A conta Xbox como num PC Windows: o login que faz a presença ser aceita.
//!
//! POR QUE NÃO SÓ O LOGIN POR CÓDIGO: medido com uma conta de verdade (Forza Motorsport, do
//! próprio histórico), o `presence-heartbeat` responde 403 ao token do login por código. O Xbox
//! só aceita presença de um token cujo dispositivo é um Windows registrado. É o login que o
//! Xodus Nexus usa e que o xau-web trouxe para a crate `msa-device` (em `vendor/`).
//!
//! O CAMINHO:
//! 1. a cada login, um dispositivo novo é registrado na conta Microsoft
//!    (`deviceaddcredential.srf`), como um PC Windows novo;
//! 2. a página de login "inline" do Windows, numa janela da própria Vitrine
//!    (`vitrine.exe --login-xbox`, ver `login_janela.rs`), entrega um token DA, trocado por
//!    RST2 pelo token STS do usuário, de longa duração e preso a esse dispositivo;
//! 3. sempre que preciso, tickets RST2 silenciosos (dispositivo e usuário), um token de
//!    dispositivo com `AuthMethod: RPS` e o SISU: o token do Xbox Live sai sem tela nenhuma.
//!
//! O dispositivo e o STS ficam em `%LOCALAPPDATA%\Vitrine\xbox-windows.bin`, criptografados
//! pelo Windows (DPAPI): só este usuário nesta máquina abre.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use msa_device::{Device, LoginStep, PageMessage, StsToken, UserSession, XBOX_APP_CLIENT_ID};
use xau_core::error::{Error, Result};
use xau_core::oauth::XboxSignedClient;

/// O objeto JavaScript para o qual a página manda as mensagens.
pub const BRIDGE: &str = "XauLogin";
/// A página chega aqui quando o login termina; aí a janela roda `finish_script`.
pub const FINISH_URL_PREFIX: &str = "https://login.live.com/ppsecure/post.srf";

/// O que a janela precisa para abrir o login como o Windows abre.
pub struct LoginPage {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub user_agent: String,
    pub init_script: String,
    pub finish_script: String,
}

/// O que a janela faz com uma mensagem da página.
pub enum PageReply {
    Ignore,
    Eval(String),
    Open(String),
    /// Entrou: a conta já está guardada.
    Done,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Conta {
    device: Device,
    user: UserSession,
}

/// O login em andamento: um por vez, numa janela só.
struct Pending {
    device: Device,
    device_sts: StsToken,
    finish: bool,
    busy: bool,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn err(e: msa_device::Error) -> Error {
    Error::other(e.to_string())
}

const LOGIN: &str = "login.live.com";
/// O servidor de login que respondeu por último, e quando: vale por dez minutos.
static LOGIN_BOM: std::sync::Mutex<Option<(std::net::SocketAddr, std::time::Instant)>> = std::sync::Mutex::new(None);

/* O LOGIN DA MICROSOFT TEM VÁRIOS SERVIDORES, E NEM TODOS RESPONDEM DE TODA REDE. Medido
 * nesta máquina atrás de uma VPN: dos 7 endereços que o DNS devolve para `login.live.com`,
 * 4 aceitam a conexão e fecham no meio do aperto de mão. O cliente tenta o primeiro e
 * desiste (trocar de endereço só acontece quando a CONEXÃO falha, não o aperto de mão):
 * a conta do Xbox não renovava e, com ela, sumiam a presença, as conquistas e a lista de
 * jogos. Agora os endereços são testados juntos, vale o primeiro que responder e o
 * cliente é preso a ele. Sem nenhum, um resolvedor público dá outros para tentar. */
async fn http() -> Result<reqwest::Client> {
    let cliente = |preso: Option<std::net::SocketAddr>| {
        let b = reqwest::Client::builder().timeout(Duration::from_secs(30));
        match preso { Some(a) => b.resolve(LOGIN, a), None => b }.build()
    };
    let guardado = *LOGIN_BOM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((endereco, quando)) = guardado {
        if quando.elapsed() < Duration::from_secs(600) { return Ok(cliente(Some(endereco))?); }
    }
    let do_sistema: Vec<std::net::SocketAddr> = tokio::net::lookup_host((LOGIN, 443)).await.map(|a| a.collect()).unwrap_or_default();
    let mut achado = primeiro_que_responde(&do_sistema).await;
    if achado.is_none() {
        let de_fora: Vec<_> = enderecos_publicos().await.into_iter().filter(|a| !do_sistema.contains(a)).collect();
        achado = primeiro_que_responde(&de_fora).await;
    }
    if let Some(endereco) = achado {
        *LOGIN_BOM.lock().unwrap_or_else(|e| e.into_inner()) = Some((endereco, std::time::Instant::now()));
    }
    Ok(cliente(achado)?)
}

/// Testa os endereços ao mesmo tempo e devolve o primeiro que completa o aperto de mão.
async fn primeiro_que_responde(enderecos: &[std::net::SocketAddr]) -> Option<std::net::SocketAddr> {
    let mut testes = tokio::task::JoinSet::new();
    for endereco in enderecos.iter().take(12).copied() {
        testes.spawn(async move {
            let cliente = reqwest::Client::builder().timeout(Duration::from_secs(8)).resolve(LOGIN, endereco).build().ok()?;
            // Qualquer resposta HTTP serve: o que se mede é a conexão segura, não a página.
            cliente.head(format!("https://{LOGIN}/")).send().await.ok().map(|_| endereco)
        });
    }
    while let Some(fim) = testes.join_next().await {
        if let Ok(Some(endereco)) = fim { return Some(endereco); }
    }
    None
}

/// Os endereços de `login.live.com` vistos por um resolvedor público (o DNS de uma VPN
/// costuma devolver só os de uma região).
async fn enderecos_publicos() -> Vec<std::net::SocketAddr> {
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(8)).build() else { return Vec::new() };
    let mut saida = Vec::new();
    for consulta in [format!("https://dns.google/resolve?name={LOGIN}&type=A"), format!("https://cloudflare-dns.com/dns-query?name={LOGIN}&type=A")] {
        let Ok(resposta) = cliente.get(&consulta).header("accept", "application/dns-json").send().await else { continue };
        let Ok(texto) = resposta.text().await else { continue };
        for endereco in enderecos_do_dns(&texto) {
            if !saida.contains(&endereco) { saida.push(endereco); }
        }
    }
    saida
}

/// Os registros A (tipo 1) de uma resposta DNS em JSON.
fn enderecos_do_dns(texto: &str) -> Vec<std::net::SocketAddr> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(texto) else { return Vec::new() };
    v["Answer"].as_array().into_iter().flatten()
        .filter(|a| a["type"].as_u64() == Some(1))
        .filter_map(|a| a["data"].as_str()?.parse::<std::net::Ipv4Addr>().ok())
        .map(|ip| std::net::SocketAddr::new(ip.into(), 443)).collect()
}

fn caminho() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Vitrine").join("xbox-windows.bin"))
}

/// Há uma conta de PC Windows guardada?
pub fn tem_conta() -> bool {
    caminho().is_some_and(|p| p.exists())
}

/// O COFRE: uma cópia de cada conta Xbox que já entrou, em `contas-xbox\`, para trocar de
/// conta sem apagar nenhuma. `xbox-windows.bin` continua sendo a ativa.
fn cofre() -> Option<PathBuf> {
    caminho().and_then(|p| p.parent().map(|d| d.join("contas-xbox")))
}

fn arquivo_no_cofre(nome: &str) -> Option<PathBuf> {
    let seguro: String = nome.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.@".contains(c) { c } else { '_' }).collect();
    cofre().map(|d| d.join(format!("{seguro}.bin")))
}

fn gravar(caminho: &std::path::Path, conta: &Conta) -> Result<()> {
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta)?;
    }
    let json = serde_json::to_vec(conta)?;
    let blob = xau_core::oauth::dpapi::protect(&json)?;
    // Espera o disco antes de trocar o nome: sem isso, o PC que desliga logo em seguida fica
    // com um arquivo do tamanho certo e só zeros dentro, e a conta some.
    let temporario = caminho.with_extension("parcial");
    let mut arquivo = std::fs::File::create(&temporario)?;
    std::io::Write::write_all(&mut arquivo, &blob)?;
    arquivo.sync_all()?;
    drop(arquivo);
    std::fs::rename(&temporario, caminho)?;
    Ok(())
}

fn ler_de(caminho: &std::path::Path) -> Result<Option<Conta>> {
    let Ok(blob) = std::fs::read(caminho) else { return Ok(None) };
    let json = xau_core::oauth::dpapi::unprotect(&blob)?;
    Ok(Some(serde_json::from_slice(&json)?))
}

fn guardar(conta: &Conta) -> Result<()> {
    let caminho = caminho().ok_or_else(|| Error::other("sem LOCALAPPDATA"))?;
    // A conta que estava ativa vai para o cofre antes de dar lugar a outra.
    if let Ok(Some(antiga)) = ler() {
        if antiga.user.username != conta.user.username {
            if let Some(c) = arquivo_no_cofre(&antiga.user.username) { let _ = gravar(&c, &antiga); }
        }
    }
    gravar(&caminho, conta)?;
    if let Some(c) = arquivo_no_cofre(&conta.user.username) { let _ = gravar(&c, conta); }
    Ok(())
}

fn ler() -> Result<Option<Conta>> {
    let Some(caminho) = caminho() else { return Ok(None) };
    ler_de(&caminho)
}

/// As contas Xbox guardadas (e-mail), em ordem, e a ativa.
pub fn contas() -> (Vec<String>, Option<String>) {
    let ativa = ler().ok().flatten();
    // A ativa de antes do cofre existir entra nele aqui.
    if let Some(a) = &ativa {
        if let Some(c) = arquivo_no_cofre(&a.user.username).filter(|c| !c.exists()) { let _ = gravar(&c, a); }
    }
    let mut nomes: Vec<String> = cofre()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "bin"))
        .filter_map(|e| ler_de(&e.path()).ok().flatten().map(|c| c.user.username))
        .collect();
    nomes.sort();
    nomes.dedup();
    (nomes, ativa.map(|a| a.user.username))
}

/// Torna ativa uma conta do cofre.
pub fn usar(nome: &str) -> Result<()> {
    let origem = arquivo_no_cofre(nome).ok_or_else(|| Error::other("sem LOCALAPPDATA"))?;
    let conta = ler_de(&origem)?.ok_or_else(|| Error::other("essa conta não está guardada"))?;
    guardar(&conta)
}

/// Tira uma conta do cofre. A ativa não sai por aqui: troque antes.
pub fn esquecer(nome: &str) -> Result<()> {
    if ler().ok().flatten().is_some_and(|a| a.user.username == nome) {
        return Err(Error::other("é a conta ativa; troque para outra antes"));
    }
    if let Some(c) = arquivo_no_cofre(nome) { let _ = std::fs::remove_file(c); }
    Ok(())
}

/// A conta guardada em claro, como JSON `{device, user: {username, puid, sts}}`: o que o
/// `xodus-cli import-account` recebe (ver `xbox_loja.rs`), para os jogos da Microsoft Store
/// usarem o mesmo login, sem um segundo. Nada sai do processo além do que quem chama mandar.
pub fn conta_json() -> Option<Vec<u8>> {
    let conta = ler().ok()??;
    serde_json::to_vec(&conta).ok()
}

/// Uma conta do cofre como o JSON que o `xodus-cli import-account` lê: é assim que cada conta
/// Xbox guardada vira também conta da loja.
pub fn conta_json_de(nome: &str) -> Option<Vec<u8>> {
    let conta = ler_de(&arquivo_no_cofre(nome)?).ok()??;
    serde_json::to_vec(&conta).ok()
}

/// Esquece a conta de PC Windows.
pub fn sair() {
    if let Some(caminho) = caminho() {
        let _ = std::fs::remove_file(caminho);
    }
}

/// Registra o dispositivo deste login e devolve a página.
pub async fn start() -> Result<LoginPage> {
    let http = http().await?;
    /* O MESMO DISPOSITIVO PARA TODAS AS CONTAS, como num PC Windows com vários usuários: o
     * STS de cada conta fica preso ao dispositivo que a registrou, e as contas da loja no
     * `xodus-cli` usam o dispositivo da primeira. Um dispositivo novo só sem nenhuma conta. */
    let existente = ler().ok().flatten().map(|c| c.device).or_else(|| {
        contas().0.first().and_then(|n| arquivo_no_cofre(n)).and_then(|c| ler_de(&c).ok().flatten()).map(|c| c.device)
    });
    let device = match existente {
        Some(d) => d,
        None => msa_device::provision_device(&http).await.map_err(err)?,
    };
    let device_sts = msa_device::authenticate_device(&http, &device).await.map_err(err)?;
    *PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(Pending { device, device_sts, finish: false, busy: false });
    let correlation = msa_device::new_correlation_id();
    Ok(LoginPage {
        url: msa_device::inline_login_url(XBOX_APP_CLIENT_ID),
        headers: msa_device::inline_login_headers(&correlation).into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        user_agent: msa_device::INLINE_LOGIN_USER_AGENT.to_string(),
        init_script: msa_device::inline_login_init_script(BRIDGE),
        finish_script: msa_device::inline_login_finish_script(BRIDGE),
    })
}

/// Uma mensagem da página.
pub async fn on_message(body: &str) -> Result<PageReply> {
    let da = match msa_device::parse_page_message(body) {
        PageMessage::ContextRequest(ctx) => return Ok(PageReply::Eval(msa_device::host_context_reply_script(&ctx))),
        PageMessage::Other => return Ok(PageReply::Ignore),
        PageMessage::Token(da) => da,
    };
    let (device, device_sts, finish) = {
        let mut guarda = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let p = guarda.as_mut().ok_or_else(|| Error::other("nenhum login em andamento"))?;
        // Um `ServerData` repetido (a página recarregou) não troca de novo um token já gasto.
        if p.busy {
            return Ok(PageReply::Ignore);
        }
        p.busy = true;
        (p.device.clone(), p.device_sts.clone(), p.finish)
    };
    match msa_device::exchange_login(&http().await?, &device_sts, da, finish).await.map_err(err)? {
        LoginStep::Finalize(url) => {
            if let Some(p) = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
                p.finish = true;
                p.busy = false;
            }
            Ok(PageReply::Open(url))
        }
        LoginStep::Done(mut user) => {
            *PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            // Confere já que o Xbox aceita, antes de dar o login por feito.
            issue_xauth(&device, &mut user).await?;
            guardar(&Conta { device, user })?;
            Ok(PageReply::Done)
        }
    }
}

/// Um token do Xbox Live novo, sem tela, do dispositivo e do STS guardados.
async fn issue_xauth(device: &Device, user: &mut UserSession) -> Result<String> {
    issue_for(device, user, None).await
}

/* O TOKEN DE EVENTOS: as conquistas "por eventos" (as que o Xbox só aceita
 * como telemetria do jogo, ver `xau_core::events`) exigem um token emitido para
 * `http://events.xboxlive.com`, e não o do Xbox Live comum. É a mesma chamada
 * SISU com outro relying party: sem administrador, sem outro app. O XAU oficial
 * não consegue isso e o captura do tráfego do Solitaire; o `xau-rs` recomenda
 * este caminho. Um token de outro tipo é aceito com 200 e IGNORADO pelo
 * servidor, então só serve o que `is_events_rp_token` reconhece. */
/* TRÊS TENTATIVAS, CADA UMA COM CONEXÃO NOVA. Escolher um servidor que respondeu não
 * basta nesta rede: o MESMO endereço completa um aperto de mão e fecha o seguinte no
 * meio (medido: 7 de 18 renovações seguidas falharam com "unexpected EOF during
 * handshake"). Uma falha dessas na abertura deixava o Tungsten sem a conta do Xbox, e
 * com ela sem conquistas, até alguém entrar de novo. O servidor guardado é esquecido
 * entre as tentativas, para a escolha valer de novo. */
async fn issue_for(device: &Device, user: &mut UserSession, relying_party: Option<&str>) -> Result<String> {
    let mut ultimo = None;
    for tentativa in 0..3u64 {
        if tentativa > 0 {
            *LOGIN_BOM.lock().unwrap_or_else(|e| e.into_inner()) = None;
            tokio::time::sleep(Duration::from_millis(600 * tentativa)).await;
        }
        match issue_uma_vez(device, user, relying_party).await {
            Ok(token) => return Ok(token),
            Err(erro) => {
                let de_rede = falha_de_rede(&erro.to_string());
                ultimo = Some(erro);
                // Recusa do servidor não melhora repetindo.
                if !de_rede { break; }
            }
        }
    }
    Err(ultimo.unwrap_or_else(|| Error::other("o login não respondeu")))
}

/// A mensagem é de conexão que não se fez (e não de um servidor que respondeu "não")?
pub fn falha_de_rede(mensagem: &str) -> bool {
    let m = mensagem.to_ascii_lowercase();
    ["error making a request", "error sending request", "handshake", "unexpected eof", "timed out", "timeout", "connection", "dns error", "connect"]
        .iter().any(|sinal| m.contains(sinal))
}

async fn issue_uma_vez(device: &Device, user: &mut UserSession, relying_party: Option<&str>) -> Result<String> {
    let http = http().await?;
    let device_sts = msa_device::authenticate_device(&http, device).await.map_err(err)?;
    let tickets = msa_device::xbox_tickets(&http, &device_sts, user, XBOX_APP_CLIENT_ID).await.map_err(err)?;
    if let Some(sts) = tickets.renewed_sts {
        user.sts = sts;
    }
    let signed = XboxSignedClient::new()?;
    let dev = signed.request_device_token_rps(&tickets.device_rps).await?;
    let sisu = signed.sisu_auth_rps_for(&tickets.user_ticket, XBOX_APP_CLIENT_ID, &dev.token, relying_party).await?;
    sisu.xauth_header().ok_or_else(|| Error::other("SISU sem AuthorizationToken"))
}

/// Com a conta guardada: um token novo, e o STS renovado guardado de volta.
pub async fn renovar() -> Result<Option<String>> {
    let Some(mut conta) = ler()? else { return Ok(None) };
    let xauth = issue_xauth(&conta.device, &mut conta.user).await?;
    guardar(&conta)?;
    Ok(Some(xauth))
}

/// O token é mesmo de eventos? Pelo certificado conhecido, ou por ser OUTRO que não o do
/// token comum da mesma conta.
///
/// O CERTIFICADO MUDA. O `xau-core` só conhecia um antigo: desde novembro de 2026 todo token
/// de eventos era recusado aqui, e as conquistas dos jogos que só aceitam eventos ficaram
/// desligadas. O pedido vai com o `RelyingParty` de eventos; se ele fosse ignorado, voltaria
/// um token comum, com o certificado do comum.
fn e_de_eventos(token: &str, comum: &str) -> bool {
    use xau_core::events::etw::{is_events_rp_token, token_certificate};
    is_events_rp_token(token)
        || matches!((token_certificate(token), token_certificate(comum)), (Some(a), Some(b)) if a != b)
}

/// O token de eventos da conta guardada, só quando é mesmo um token de eventos. `comum` é o
/// da sessão (ver `e_de_eventos`).
pub async fn token_de_eventos(comum: &str) -> Result<Option<String>> {
    let Some(mut conta) = ler()? else { return Ok(None) };
    let token = issue_for(&conta.device, &mut conta.user, Some(xau_core::oauth::consts::XBOX_EVENTS_RELYING_PARTY)).await?;
    guardar(&conta)?;
    Ok(e_de_eventos(&token, comum).then_some(token))
}

/// Abre a janela do login (`vitrine.exe --login-xbox`) e espera ela fechar. Devolve o token
/// quando a pessoa entrou.
pub async fn entrar_pela_janela() -> Result<Option<String>> {
    entrar_pela_janela_com(false).await
}

/// `nova`: um perfil de navegador limpo, sem a sessão da Microsoft de antes. Sem isso, a
/// página entra direto na conta que já estava logada e "Adicionar conta Xbox" trazia a
/// mesma conta de novo.
pub async fn entrar_pela_janela_com(nova: bool) -> Result<Option<String>> {
    let exe = std::env::current_exe()?;
    let saida = tokio::task::spawn_blocking(move || crate::torrent::esperar_preso(std::process::Command::new(exe).arg("--login-xbox").args(nova.then_some("--nova-conta"))))
        .await
        .map_err(|e| Error::other(e.to_string()))??;
    if !saida.success() {
        return Ok(None);
    }
    renovar().await
}

#[cfg(test)]
mod tests {
    /// Para cada jogo instalado na Steam: há par no histórico do Xbox, e as
    /// conquistas casam pelo nome? SÓ LÊ: não regrava a conta, não desbloqueia nada.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada e a Steam desta máquina"]
    fn diagnostico_ponte_steam_xbox() {
        use crate::steam_account::normalize_achievement as norm;
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut conta = super::ler().unwrap().expect("sem conta de PC Windows guardada");
            let xauth = super::issue_xauth(&conta.device, &mut conta.user).await.unwrap();
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            let lista = client.get_games_list(&xuid).await.unwrap();
            let xbox: Vec<(String, String)> = lista.titles.iter().filter_map(|t| t.title_id.clone().zip(t.name.clone())).collect();
            println!("XBOX: {} jogos no historico", xbox.len());
            for (id, n) in &xbox { println!("HIST|{id}|{n}|{}", norm(n)); }
            let mut steam = crate::installed::steam_games();
            steam.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            println!("STEAM: {} jogos instalados", steam.len());
            for game in steam {
                let wanted = norm(&game.name);
                // 1) o histórico; 2) o dbox.tools, que conhece todo jogo com Xbox Live.
                let mut title = xbox.iter().find(|(_, n)| norm(n) == wanted).map(|(id, _)| id.clone());
                let mut origem = "historico";
                if title.is_none() {
                    origem = "dbox";
                    title = crate::xbox::resolve_title(&game.name).await.map(|id| id.to_string());
                }
                let Some(title) = title else {
                    println!("LINHA|{}|{}|sem par no Xbox||||", game.name, game.app_id);
                    continue;
                };
                let xa = client.get_achievements_for_title(&xuid, &title).await;
                let xnames: Vec<String> = match xa {
                    Ok(r) => r.achievements.into_iter().map(|a| a.name).collect(),
                    Err(e) => { println!("LINHA|{}|{}|par {} mas erro ao ler conquistas: {}||||", game.name, game.app_id, title, e); continue; }
                };
                let xset: std::collections::HashSet<String> = xnames.iter().map(|n| norm(n)).collect();
                let app = game.app_id;
                let (pt, en) = tokio::task::spawn_blocking(move || {
                    (crate::conquistas_extra::steam_schema_lang(app, "brazilian"), crate::conquistas_extra::steam_schema_lang(app, "english"))
                }).await.unwrap();
                let casa = |m: &std::collections::HashMap<String, crate::conquistas_extra::Info>| m.values().filter(|i| xset.contains(&norm(&i.title))).count();
                let exemplo_x = xnames.first().cloned().unwrap_or_default();
                let exemplo_s = en.values().next().map(|i| i.title.clone()).unwrap_or_default();
                println!("LINHA|{}|{}|par {} ({origem})|{}|{}|{}|{} | xbox ex: {} | steam ex: {}",
                    game.name, game.app_id, title, en.len().max(pt.len()), xnames.len(), casa(&pt), casa(&en), exemplo_x, exemplo_s);
            }
        });
    }

    #[test]
    #[ignore = "usa a conta de PC Windows guardada; so le"]
    fn diagnostico_contrato_conquistas() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut conta = super::ler().unwrap().expect("sem conta");
            let xauth = super::issue_xauth(&conta.device, &mut conta.user).await.unwrap();
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let http = reqwest::Client::new();
            for versao in ["1", "2", "4"] {
                let url = format!("https://achievements.xboxlive.com/users/xuid({xuid})/achievements?titleId=25273293&maxItems=1000");
                let r = http.get(&url).header("Authorization", &xauth).header("x-xbl-contract-version", versao).header("Accept-Language", "pt-BR").send().await.unwrap();
                let status = r.status();
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let lista = v["achievements"].as_array().cloned().unwrap_or_default();
                println!("CONTRATO {versao}: {status} {} conquistas; ex: {:?}", lista.len(), lista.first().map(|a| a["name"].clone()));
            }
        });
    }

    /// Um token com o certificado `x5t` no cabeçalho, no formato do Xbox.
    fn token_com(x5t: &str) -> String {
        const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let json = format!(r#"{{"alg":"RSA-OAEP","x5t":"{x5t}"}}"#);
        let mut b64 = String::new();
        for c in json.as_bytes().chunks(3) {
            let n = c.iter().fold(0u32, |n, b| (n << 8) | *b as u32) << (8 * (3 - c.len()));
            for i in 0..=c.len() {
                b64.push(ABC[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
        }
        format!("XBL3.0 x=1;{b64}.a.b.c.d")
    }

    /// O certificado dos eventos já mudou e pode mudar de novo: vale o conhecido e vale o que
    /// não é o do token comum. O comum e o que não se lê, nunca.
    #[test]
    fn token_de_eventos_vale_com_certificado_novo() {
        let comum = token_com("COMUM");
        assert!(super::e_de_eventos(&token_com("9wLGzMJDNzXXXX"), &comum), "o antigo");
        assert!(super::e_de_eventos(&token_com("Tj0G3nlgV8eg12RNBQzq0g9iy44"), "lixo"), "o de agora");
        assert!(super::e_de_eventos(&token_com("O_PROXIMO"), &comum));
        assert!(!super::e_de_eventos(&token_com("COMUM"), &comum), "o pedido foi ignorado: veio um comum");
        assert!(!super::e_de_eventos(&token_com("O_PROXIMO"), "lixo"), "sem com que comparar");
        assert!(!super::e_de_eventos("lixo", &comum));
    }

    /// O token de eventos sai pela conta guardada e é mesmo de eventos; o pacote
    /// de moldes do XAU carrega e monta um evento. SÓ LÊ: nada é enviado.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada; nada e enviado ao Xbox"]
    fn eventos_token_e_moldes() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut conta = super::ler().unwrap().expect("sem conta");
            let token = super::issue_for(&conta.device, &mut conta.user, Some(xau_core::oauth::consts::XBOX_EVENTS_RELYING_PARTY)).await.unwrap();
            let comum = super::issue_xauth(&conta.device, &mut conta.user).await.unwrap();
            println!("EVENTOS token de eventos reconhecido: {}", xau_core::events::etw::is_events_rp_token(&token));
            println!("EVENTOS token comum reconhecido como de eventos: {}", xau_core::events::etw::is_events_rp_token(&comum));
            // Só o cabeçalho do JWE (algoritmo e certificado), que não é segredo.
            for (qual, t) in [("eventos", &token), ("comum", &comum)] {
                println!("EVENTOS cabeçalho {qual}: {}", t.split_once(';').and_then(|(_, j)| j.split('.').next()).unwrap_or("?"));
            }
            assert!(super::e_de_eventos(&token, &comum));
            assert!(!super::e_de_eventos(&comum, &comum));
            let dir = std::env::temp_dir().join(format!("vitrine-eventos-{}", std::process::id()));
            let bundle = xau_core::events::EventsBundle::load_or_download(&dir).await.unwrap();
            println!("EVENTOS {} jogos com moldes", bundle.supported_titles().len());
            let mut titulos: Vec<&String> = bundle.supported_titles().iter().collect();
            titulos.sort();
            let titulo = titulos[0].clone();
            let data: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("Data.json")).unwrap()).unwrap();
            let conquista = data[&titulo]["Achievements"].as_object().unwrap().keys().next().unwrap().clone();
            let corpo = bundle.render_event(&titulo, &conquista, "2535400000000000").unwrap();
            println!("EVENTOS molde {titulo}/{conquista}: {} bytes, sobrou REPLACE: {}", corpo.len(), corpo.contains("REPLACE"));
            assert!(!corpo.contains("REPLACEXUID") && !corpo.contains("REPLACESEQ"));
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn os_enderecos_do_login_saem_da_resposta_do_dns() {
        let r = r#"{"Status":0,"Answer":[{"name":"login.live.com.","type":5,"data":"login.msa.msidentity.com."},{"name":"x","type":1,"data":"20.190.157.11"},{"name":"x","type":1,"data":"lixo"},{"name":"x","type":28,"data":"2603::1"}]}"#;
        assert_eq!(super::enderecos_do_dns(r), vec!["20.190.157.11:443".parse::<std::net::SocketAddr>().unwrap()]);
        assert!(super::enderecos_do_dns("não é json").is_empty());
    }

    /// O perfil MOSTRA o jogo depois da batida? Manda a presença de um jogo do histórico
    /// (`VITRINE_PRESENCA_JOGO`, por nome; senão o primeiro), espera e lê o que o Xbox diz
    /// da própria conta. `VITRINE_PRESENCA_MANTER` deixa a presença no ar em vez de encerrar.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada e fala com o Xbox"]
    fn a_presenca_aparece_no_perfil() {
        // MOSTRA UM JOGO NO PERFIL DE VERDADE, para os amigos: só com este pedido explícito.
        assert!(std::env::var_os("VITRINE_PRESENCA_AO_VIVO").is_some(), "este teste aparece no perfil; ligue VITRINE_PRESENCA_AO_VIVO");
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut conta = super::ler().unwrap().expect("sem conta de PC Windows guardada");
            let xauth = super::issue_xauth(&conta.device, &mut conta.user).await.unwrap();
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let cabecalho = xauth.clone();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            let lista = client.get_games_list(&xuid).await.unwrap();
            let quer = std::env::var("VITRINE_PRESENCA_JOGO").unwrap_or_default().to_lowercase();
            let titulo = lista.titles.iter().filter_map(|t| t.title_id.clone().zip(t.name.clone()))
                .find(|(_, n)| quer.is_empty() || n.to_lowercase() == quer).expect("jogo fora do histórico");
            println!("xuid {xuid} · auth com {} caracteres", cabecalho.len());
            let leitor = reqwest::Client::new();
            let ler = || async {
                let r = leitor.get(format!("https://userpresence.xboxlive.com/users/xuid({xuid})?level=all"))
                    .header("Authorization", &cabecalho).header("x-xbl-contract-version", "3").header("Accept", "application/json").header("Accept-Language", "en-US")
                    .send().await;
                match r {
                    Ok(r) => { let status = r.status(); println!("presença lida ({status}): {}", r.text().await.unwrap_or_default().chars().take(900).collect::<String>()); }
                    Err(e) => println!("presença lida: ERRO {e}"),
                }
            };
            ler().await;
            let r = client.send_heartbeat(&xuid, &titulo.0).await;
            println!("batida de {} ({}): {:?}", titulo.1, titulo.0, r.as_ref().map(|_| "aceita").map_err(|e| e.to_string()));
            for espera in [3u64, 10, 25] {
                tokio::time::sleep(std::time::Duration::from_secs(espera)).await;
                ler().await;
            }
            if std::env::var_os("VITRINE_PRESENCA_MANTER").is_none() { let _ = client.stop_heartbeat(&xuid).await; }
        });
    }

    /// A presença do Xbox aceita o token desta conta? Usa a conta guardada (sem login),
    /// manda uma presença de um jogo do próprio histórico e a encerra.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada e fala com o Xbox"]
    fn a_presenca_aceita_a_conta_de_pc_windows() {
        // MOSTRA UM JOGO NO PERFIL DE VERDADE, para os amigos: só com este pedido explícito.
        assert!(std::env::var_os("VITRINE_PRESENCA_AO_VIVO").is_some(), "este teste aparece no perfil; ligue VITRINE_PRESENCA_AO_VIVO");
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            // Sem regravar a conta: daqui ela só é lida.
            let mut conta = super::ler().unwrap().expect("sem conta de PC Windows guardada");
            let xauth = super::issue_xauth(&conta.device, &mut conta.user).await.unwrap();
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            let lista = client.get_games_list(&xuid).await.unwrap();
            let titulo = lista.titles.iter().find_map(|t| t.title_id.clone().zip(t.name.clone())).unwrap();
            let r = client.send_heartbeat(&xuid, &titulo.0).await;
            println!("conta de PC Windows, {} ({}): {:?}", titulo.1, titulo.0, r.as_ref().map(|_| "aceito").map_err(|e| e.to_string()));
            let _ = client.stop_heartbeat(&xuid).await;
            assert!(r.is_ok());
        });
    }
}
