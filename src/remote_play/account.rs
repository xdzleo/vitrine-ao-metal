//! A API de conta é a mesma usada por scripts/kessel-login.py do lowlat.
use super::{directory, valid_peer, Login, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zeroize::{Zeroize, Zeroizing};

const API: &str = "https://kessel-api.parsec.app";
#[derive(Serialize, Deserialize)]
struct Saved { session: String, name: String, #[serde(default)] peer: String }
impl Drop for Saved { fn drop(&mut self) { self.session.zeroize(); } }
pub(super) struct Account { pub token: Zeroizing<String>, pub name: String, /// O peer ID deste PC, para quem for conectar.
    pub peer: Option<String> }
#[derive(Clone, Debug)]
pub(super) struct Computer { pub peer: String, pub name: String }

fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(20)).https_only(true).redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().map_err(|_| "Não foi possível iniciar a conexão segura.".into())
}
/// Nome vindo da rede, para uma linha da tela.
fn nome_limpo(nome: &str) -> String {
    let limpo: String = nome.chars().filter(|c| !c.is_control()).take(64).collect();
    if limpo.trim().is_empty() { "Parsec".into() } else { limpo }
}
/// Por que o Parsec recusou a entrada. O corpo pode nem ser JSON (uma página de erro do
/// servidor): o código basta para dizer o que houve.
fn recusa(status: u16, answer: &Value) -> String {
    let codes: Vec<_> = answer.get("codes").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("type").and_then(Value::as_str)).collect();
    if codes.contains(&"ip_unverified") {
        "O Parsec enviou um e-mail para confirmar este acesso. Confirme e entre novamente, ou use seu código de dois fatores.".into()
    } else if status == 429 { "O Parsec limitou as tentativas. Aguarde antes de entrar novamente.".into() }
    else if status >= 500 { format!("O Parsec está com problemas agora ({status}). Tente de novo daqui a pouco.") }
    else { format!("Login recusado pelo Parsec ({status}). Confira a senha e o código de dois fatores.") }
}
async fn body(mut response: reqwest::Response) -> Result<Value> {
    let mut bytes = Zeroizing::new(Vec::new());
    while let Some(chunk) = response.chunk().await.map_err(|_| "A resposta do Parsec foi interrompida.")? {
        if bytes.len() + chunk.len() > 1 << 20 { return Err("Resposta do Parsec maior que o limite.".into()); }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Resposta inválida do Parsec.".into())
}
pub(super) fn load() -> Result<Option<Account>> {
    let data = crate::secrets::load(&directory().join("session.dpapi"))?;
    if data.is_empty() { return Ok(None); }
    let saved: Saved = serde_json::from_str(&data).map_err(|_| "Sessão Parsec inválida.")?;
    if saved.session.is_empty() || saved.session.len() > 4096 { return Err("Sessão Parsec inválida.".into()); }
    Ok(Some(Account { token: Zeroizing::new(saved.session.clone()), name: nome_limpo(&saved.name), peer: Some(saved.peer.clone()).filter(|p| valid_peer(p)) }))
}
pub(super) async fn login(login: Login) -> Result<Account> {
    if !login.email.contains('@') || login.email.len() > 254 || login.password.is_empty() { return Err("Informe o e-mail e a senha da sua conta Parsec.".into()); }
    let mut payload = json!({"email": login.email, "password": &*login.password, "session_scopes": ["ws.host", "ws.client", "api.writer"]});
    if !login.tfa.trim().is_empty() { payload["tfa"] = Value::String(login.tfa.trim().to_owned()); }
    let encoded = Zeroizing::new(payload.to_string());
    if let Some(Value::String(password)) = payload.get_mut("password") { password.zeroize(); }
    if let Some(Value::String(tfa)) = payload.get_mut("tfa") { tfa.zeroize(); }
    let http = http()?;
    let response = http.post(format!("{API}/v2/auth")).header("Content-Type", "application/json").body(encoded.to_string()).send().await
        .map_err(|_| "Não foi possível acessar o login do Parsec.".to_owned())?;
    let status = response.status();
    if !status.is_success() { return Err(recusa(status.as_u16(), &body(response).await.unwrap_or(Value::Null))); }
    let mut answer = body(response).await?;
    let token = match answer.get_mut("session_id").map(Value::take) { Some(Value::String(s)) if !s.is_empty() && s.len() <= 4096 => Zeroizing::new(s), _ => return Err("O Parsec não retornou uma sessão válida.".into()) };
    let peer = answer.get("host_peer_id").and_then(Value::as_str).filter(|p| valid_peer(p)).map(str::to_owned);
    let name = match http.get(format!("{API}/me")).bearer_auth(&*token).send().await {
        Ok(response) if response.status().is_success() => body(response).await.ok().and_then(|v| v.pointer("/data/name").and_then(Value::as_str).map(nome_limpo)).unwrap_or_else(|| "Parsec".into()),
        _ => "Parsec".into(),
    };
    let encoded = Zeroizing::new(serde_json::to_string(&Saved { session: token.to_string(), name: name.clone(), peer: peer.clone().unwrap_or_default() }).map_err(|_| "Não foi possível guardar a sessão.")?);
    if let Err(error) = crate::secrets::save_account(&directory().join("session.dpapi"), &encoded) {
        let _ = http.delete(format!("{API}/auth/sessions")).bearer_auth(&*token).send().await;
        return Err(error);
    }
    Ok(Account { token, name, peer })
}
pub(super) async fn logout(token: &str) -> Result<()> {
    let response = http()?.delete(format!("{API}/auth/sessions")).bearer_auth(token).send().await
        .map_err(|_| "Não foi possível revogar a sessão no Parsec. Tente novamente conectado à internet.".to_owned())?;
    if !response.status().is_success() && !matches!(response.status().as_u16(), 401 | 404) { return Err(format!("O Parsec recusou a saída ({}).", response.status().as_u16())); }
    let path = directory().join("session.dpapi");
    if path.exists() { std::fs::remove_file(path).map_err(|_| "A sessão foi revogada, mas o arquivo local não pôde ser removido.")?; }
    Ok(())
}
pub(super) async fn computers(token: &str) -> Result<Vec<Computer>> {
    let response = http()?.get(format!("{API}/v2/hosts?mode=desktop")).bearer_auth(token).send().await.map_err(|_| "Não foi possível consultar os computadores.")?;
    if !response.status().is_success() { return Err(format!("O Parsec recusou a lista ({}). Entre novamente se a sessão expirou.", response.status().as_u16())); }
    parse_computers(&body(response).await?)
}
fn parse_computers(value: &Value) -> Result<Vec<Computer>> {
    let hosts = value.get("data").and_then(Value::as_array).or_else(|| value.as_array()).ok_or("Lista de computadores inválida.")?;
    Ok(hosts.iter().take(128).filter_map(|pc| {
        let peer = pc.get("peer_id").and_then(Value::as_str)?;
        valid_peer(peer).then(|| Computer { peer: peer.to_owned(), name: pc.get("name").and_then(Value::as_str).unwrap_or(peer).chars().filter(|c| !c.is_control()).take(96).collect() })
    }).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_recusa_do_login_e_dita_mesmo_sem_json() {
        assert!(recusa(403,&Value::Null).contains("Confira a senha"));
        assert!(recusa(429,&Value::Null).contains("limitou"));
        assert!(recusa(503,&Value::Null).contains("problemas"),"servidor fora não é senha errada");
        assert!(recusa(403,&json!({"codes":[{"type":"ip_unverified"}]})).contains("e-mail"));
        assert_eq!(nome_limpo("Ana\n\u{7}"),"Ana"); assert_eq!(nome_limpo("\n"),"Parsec"); assert_eq!(nome_limpo(&"x".repeat(500)).len(),64);
    }
    #[test]
    fn listing_keeps_peer_identity_and_rejects_invalid_entries() {
        let list = parse_computers(&json!({"data":[{"peer_id":"host-1","name":"Sala"},{"peer_id":"bad\nid"},{"name":"incomplete"}]})).unwrap();
        assert_eq!(list.len(),1); assert_eq!(list[0].peer,"host-1"); assert_eq!(list[0].name,"Sala");
        assert!(parse_computers(&json!({"error":"no"})).is_err());
    }
}
