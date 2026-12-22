//! Outgoing chat uses the existing sign-in's real application/device context.
//! Short-lived proof keys stay in memory. No interactive sign-in, registration,
//! credential persistence, fabricated identity or automatic message retries.
use chrono::{DateTime, Utc};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use xodus::{models::{live::ExchangeUserTokenOutcome, secrets::Token, soap}, tokens::TokenManager,
    xal::{RequestSigner, RequestSigning, RequestVerification, SignaturePolicyCache, oauth2::http}};

const LIMIT: usize = 2 * 1024 * 1024;
const MESSAGES: &str = "https://xblmessaging.xboxlive.com/network/Xbox/users/me/conversations/users/";
const RP: &str = "http://xboxlive.com";
const POLICY: &str = "https://title.mgt.xboxlive.com/titles/default/endpoints?type=1";
const DEVICE: &str = "https://device.auth.xboxlive.com/device/authenticate";
const SISU: &str = "https://sisu.xboxlive.com/authorize";
const XSTS: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";

struct Session {
    snapshot:xodus::tokens::UserTokenSnapshot,
    client: Client,
    signer: RequestSigner,
    authorization: String,
    account: String,
    /// Vitrine: o XUID das claims do XSTS (o token em si vem cifrado).
    xid: Option<String>,
}

#[cfg(test)]
fn account_unchanged(tokens: &TokenManager, account: &str, principal: &str) -> Result<(), &'static str> {
    let Some((user, _)) = tokens.get_user_sts_session().map_err(|_| "account-changed")? else { return Err("account-changed"); };
    if user.username != account || user.puid != principal { return Err("account-changed"); }
    Ok(())
}

fn ticket(outcome: ExchangeUserTokenOutcome, now: DateTime<Utc>) -> Result<String, &'static str> {
    if let Some(stage) = super::super::session::rejection(&outcome) { return Err(stage); }
    let response = match outcome {
        ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponseCollection(mut values)) if values.security_tokens.len() == 1 => values.security_tokens.remove(0),
        ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponse(value)) => *value,
        _ => return Err("chat-ticket-response"),
    };
    let created = DateTime::parse_from_rfc3339(&response.lifetime.created).map_err(|_| "chat-ticket-lifetime")?;
    let expires = DateTime::parse_from_rfc3339(&response.lifetime.expires).map_err(|_| "chat-ticket-lifetime")?;
    if expires <= now || expires <= created || created > now + chrono::Duration::minutes(5) { return Err("chat-ticket-lifetime"); }
    let Token::Compact(value) = Token::try_from(response).map_err(|_| "chat-ticket-parse")? else { return Err("chat-ticket-type"); };
    if value.is_empty() { return Err("chat-ticket-empty"); }
    Ok(value)
}

fn fresh_token(value: &Value, now: DateTime<Utc>) -> Result<&str, &'static str> {
    let expires = value["NotAfter"].as_str().and_then(|v| DateTime::parse_from_rfc3339(v).ok()).ok_or("chat-token-lifetime")?;
    if expires <= now { return Err("chat-token-expired"); }
    value["Token"].as_str().filter(|v| !v.is_empty()).ok_or("chat-token-empty")
}

fn authorization(value: Value, now: DateTime<Utc>) -> Result<String, &'static str> {
    fresh_token(&value, now)?;
    let claims = value["DisplayClaims"]["xui"].as_array().filter(|v| v.len() == 1).ok_or("chat-token-claims")?;
    if !claims[0]["xid"].as_str().is_some_and(super::xuid) { return Err("chat-token-claims"); }
    if !claims[0]["prv"].as_str().is_some_and(|v| v.split_ascii_whitespace().any(|v| v == "252")) {
        return Err("privacy-or-access-denied");
    }
    let token = serde_json::from_value(value).map_err(|_| "chat-token-claims")?;
    xodus::api::xbox::get_xsts_auth_header(token).map_err(|_| "chat-token-claims")
}

// XAL's pinned reqwest transport and the backend use different HTTP versions.
// Its public reqwest overload preserves all headers, unlike its http::Request
// overload. Type inference through verify selects that transport without adding
// another dependency. Sign and verify the exact serialized bytes before sending.
async fn signed(request: RequestBuilder, signer: &mut RequestSigner) -> Result<RequestBuilder, &'static str> {
    let exact = request.try_clone().ok_or("chat-request-clone")?.build().map_err(|_| "chat-request-build")?;
    let mut wire = http::Request::builder().method(exact.method().as_str()).uri(exact.url().as_str());
    for (name, value) in exact.headers() { wire = wire.header(name.as_str(), value.as_bytes()); }
    let body = exact.body().map(|v| v.as_bytes().ok_or("chat-request-body")).transpose()?.unwrap_or(&[]).to_vec();
    let wire = wire.body(body).map_err(|_| "chat-request-build")?;
    let legacy = wire.try_into().map_err(|_| "chat-request-build")?;
    let signed = signer.sign_request(legacy, None).await.map_err(|_| "chat-request-signature")?;
    let verified = signer.verify(signed).await.map_err(|_| "chat-request-signature")?;
    let signature = verified.headers().get("Signature").and_then(|v| v.to_str().ok()).ok_or("chat-request-signature")?;
    Ok(request.header("Signature", signature))
}

async fn response(response: reqwest::Response, stage: &'static str, created: bool) -> Result<Value, &'static str> {
    let status = response.status().as_u16();
    eprintln!("NEXUS_SOCIAL_DIAGNOSTIC_V1 {stage} {status}");
    if status != 200 && !(created && status == 201) {
        return Err(match status { 401 => "sign-in-required", 403 => "privacy-or-access-denied", 429 => "rate-limited", _ => "service-unavailable" });
    }
    serde_json::from_slice(&super::super::profile::bounded(response, LIMIT).await?).map_err(|_| "invalid-response")
}

async fn messaging_relying_party(cache: &mut SignaturePolicyCache) -> Result<Option<String>, &'static str> {
    // The pinned XAL audience helper unconditionally prints endpoint details to
    // stdout. Keep the same selection against the already fetched typed NSAL
    // response, but reserve stdout for the one account-bound JSON result.
    // Signing and verification still use the unmodified XAL policy cache.
    let url = reqwest::Url::parse(MESSAGES).map_err(|_| "chat-policy-response")?;
    let endpoints = cache.get_endpoints().ok_or("chat-policy-response")?;
    Ok(endpoints.end_points.iter().filter(|endpoint| {
        endpoint.protocol.eq_ignore_ascii_case(url.scheme())
            && url.host_str().is_some_and(|host| match endpoint.host_type.as_str() {
                "fqdn" => host.eq_ignore_ascii_case(&endpoint.host),
                "wildcard" => host.ends_with(endpoint.host.trim_start_matches('*')),
                _ => false,
            })
            && endpoint.path.as_ref().is_none_or(|path| url.path() == path)
    }).max_by_key(|endpoint| endpoint.host.len()).and_then(|endpoint| endpoint.relying_party.clone()))
}

impl Session {
    async fn new(tokens: &TokenManager, expected: &str) -> Result<Self, &'static str> {
        Self::new_for(tokens, expected, None).await
    }

    /// `app`: o MSA App ID de um jogo (o `MSAAppId` do MicrosoftGame.config). Com ele o
    /// token sai em nome do jogo, que é o que o Connected Storage confere.
    async fn new_for(tokens: &TokenManager, expected: &str, app: Option<&str>) -> Result<Self, &'static str> {
        let client = Client::builder().redirect(reqwest::redirect::Policy::none())
            .timeout(super::super::session::REQUEST_TIMEOUT).user_agent("xodus-nexus-social/1").build().map_err(|_| "http-client")?;
        let (account, device, user, snapshot) = super::super::session::prepare(tokens, &client).await?;
        // An outgoing write must use the actual account/ticket pair stored by
        // sign-in, not independent legacy records that can belong to two sessions.
        if account!=expected{return Err("account-changed");}
        let bound_user=snapshot.user().ok_or("sign-in-required")?;
        if bound_user.puid.is_empty(){return Err("sign-in-required");}
        let app_dado = app.is_some();
        let app = app.filter(|a| a.len() == 16 && a.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or(super::super::login::CLIENT_ID);
        let scope = format!("scope=xboxlive.signin&api-version=2.0&clientid={app}");
        let outcome = xodus::api::live::exchange_user_token(&client, user, account.clone(), device.clone(), None, Some("Silent".into()), app.into(),
            &[(scope, Some(soap::PolicyReference::token_broker()))]).await.map_err(|_| "chat-ticket-request")?;
        let user_ticket = ticket(outcome, Utc::now())?;
        let device_response = xodus::api::live::exchange_device_token(&client, device,
            "{28C08266-F973-4AE6-FFE4-409B249F138F}".into(),
            "scope=service::user.auth.xboxlive.com::MBI_SSL&api-version=2.0".into(), Some(soap::PolicyReference::token_broker()))
            .await.map_err(|_| "chat-device-ticket")?;
        let device_ticket = ticket(ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponse(Box::new(device_response))), Utc::now())?;
        let endpoints = response(client.get(POLICY).header("x-xbl-contract-version", "1").send().await.map_err(|_| "chat-policy-request")?, "chat-policy-http", false).await?;
        let endpoints = serde_json::from_value(endpoints).map_err(|_| "chat-policy-response")?;
        let mut signer = RequestSigner::new();
        signer.signature_policy_cache = SignaturePolicyCache::new(endpoints);
        let rp = messaging_relying_party(&mut signer.signature_policy_cache).await?
            .ok_or("chat-policy-missing")?;
        if rp != RP { return Err("chat-policy-audience"); }
        let request = client.post(DEVICE).header("x-xbl-contract-version", "1").json(&json!({
            "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT","Properties":{
                "AuthMethod":"RPS","RpsTicket":device_ticket,"SiteName":"user.auth.xboxlive.com",
                "Version":xodus::xal::client_params::CLIENT_WINDOWS().client_version,"ProofKey":signer.get_proof_key()}}));
        let device = response(signed(request, &mut signer).await?.send().await.map_err(|_| "chat-device-request")?, "chat-device-http", false).await?;
        let device_token = fresh_token(&device, Utc::now())?;
        let request = client.post(SISU).json(&json!({"AccessToken":user_ticket,"AppId":app,"DeviceToken":device_token,
            "Sandbox":"RETAIL","SiteName":"user.auth.xboxlive.com","ProofKey":signer.get_proof_key()}));
        let sisu = response(signed(request, &mut signer).await?.send().await.map_err(|_| "chat-context-request")?, "chat-context-http", false).await?;
        let user_token = fresh_token(&sisu["UserToken"], Utc::now())?;
        let title_token = fresh_token(&sisu["TitleToken"], Utc::now())?;
        // O Connected Storage recusa XSTS com claim de título ("code 2019"): quem diz o jogo
        // é o SCID e o PFN. Para saves (`app` dado), o token sai sem o TitleToken.
        let mut properties = json!({"SandboxId":"RETAIL","DeviceToken":device_token,"TitleToken":title_token,"UserTokens":[user_token]});
        if app_dado { properties.as_object_mut().map(|o| o.remove("TitleToken")); }
        let request = client.post(XSTS).header("x-xbl-contract-version", "1").json(&json!({
            "RelyingParty":RP,"TokenType":"JWT","Properties":properties}));
        let xsts = response(signed(request, &mut signer).await?.send().await.map_err(|_| "chat-xsts-request")?, "chat-xsts-http", false).await?;
        let xid = xsts["DisplayClaims"]["xui"][0]["xid"].as_str().map(str::to_owned);
        let authorization = authorization(xsts, Utc::now())?;
        tokens.validate_user_token_snapshot(&snapshot).map_err(|_|"account-changed")?;
        Ok(Self { client, signer, authorization, account, snapshot, xid })
    }

    async fn allowed(&mut self, peer: &str) -> Result<(), &'static str> {
        let mut url = reqwest::Url::parse("https://privacy.xboxlive.com/users/me/permission/validate").map_err(|_| "chat-privacy-url")?;
        url.query_pairs_mut().append_pair("setting", "CommunicateUsingText").append_pair("target", &format!("xuid({peer})"));
        let request = self.client.get(url).header("Authorization", &self.authorization)
            .header("X-RequestedServiceVersion", "1").header("x-xbl-contract-version", "1");
        let value = response(signed(request, &mut self.signer).await?.send().await.map_err(|_| "chat-privacy-request")?, "chat-privacy-http", false).await?;
        if value["isAllowed"] != true { return Err("privacy-or-access-denied"); }
        Ok(())
    }

    async fn post(&mut self, request: RequestBuilder) -> Result<Value, &'static str> {
        let request = request.header("Authorization", &self.authorization).header("Accept-Language", "en-US");
        response(signed(request, &mut self.signer).await?.send().await.map_err(|_| "request-unconfirmed")?, "send-http", true).await
    }
}

fn receipt(value: &Value) -> Result<Value, &'static str> {
    if !value["error"].is_null() || !value["errors"].is_null() { return Err("send-unconfirmed"); }
    let id = value["messageId"].as_str().filter(|s| !s.trim().is_empty() && s.len() <= 256
        && !s.chars().any(char::is_control)).ok_or("send-unconfirmed")?;
    Ok(json!({"id":id}))
}

pub(super) async fn send(tokens: &TokenManager, expected: &str, peer: &str, message: &str) -> Result<Value, &'static str> {
    let mut session = Session::new(tokens, expected).await?;
    session.allowed(peer).await?;
    tokens.validate_user_token_snapshot(&session.snapshot).map_err(|_|"account-changed")?;
    let request = super::send_builder(&session.client, peer, message);
    let value = session.post(request).await?;
    tokens.validate_user_token_snapshot(&session.snapshot).map_err(|_|"account-changed")?;
    Ok(json!({"schema":1,"kind":"sent","account":session.account,"items":[receipt(&value)?]}))
}


// ---------------------------------------------------------------- Vitrine: saves na nuvem do Xbox
//
// Connected Storage (titlestorage.xboxlive.com), pelos mesmos caminhos que o
// xgameruntime do Nexus usa (`src/System/XGameSave.cpp`): lista `GET /`, container
// `GET|PUT /<nome>,savedgame`, blob `GET|PUT /<atom>` (acima de 4 MB, em blocos por `/atoms`), trava `PUT|DELETE /lock`.
// Usa a mesma sessao assinada do chat (XSTS para http://xboxlive.com).

fn storage_base(xuid: &str, scid: &str) -> Result<String, &'static str> {
    let ok = scid.len() == 36 && scid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    if !ok || !super::xuid(xuid) { return Err("cloud-save-id"); }
    Ok(format!("https://titlestorage.xboxlive.com/connectedstorage/users/xuid({xuid})/scids/{}", scid.to_ascii_lowercase()))
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Nome de arquivo seguro para um nome de container/blob (que pode ter `/`, `|`, `:`).
fn safe(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

/// O nome de arquivo de um container/blob, único na pasta. `safe` junta nomes diferentes ("a/b" e
/// "a_b", ou dois em japonês), e o Windows não separa maiúsculas: o segundo apagava o primeiro,
/// e um envio depois mandava os dados de um no lugar do outro.
fn unico(usados: &mut std::collections::HashSet<String>, nome: &str) -> String {
    let mut base: String = safe(nome).chars().take(120).collect();
    if base.ends_with('.') { base.pop(); base.push('_'); }
    if base.is_empty() { base.push('_'); }
    let raiz = base.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reservado = matches!(raiz.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || raiz.len() == 4 && (raiz.starts_with("COM") || raiz.starts_with("LPT")) && raiz.ends_with(|c: char| c.is_ascii_digit());
    if reservado { base.insert(0, '_'); }
    let (mut nome, mut n) = (base.clone(), 2);
    while !usados.insert(nome.to_ascii_lowercase()) { nome = format!("{base}~{n}"); n += 1; }
    nome
}

/// Até aqui o blob vai num PUT só; acima, em blocos deste tamanho. É o corte do xgameruntime.
const BLOCO: usize = 4 * 1024 * 1024;
/// O espaço de um jogo inteiro na nuvem é 256 MB: um blob maior que isso não é save.
const MAIOR_BLOB: usize = 256 * 1024 * 1024;

/// O identificador do bloco `n`: o contador em oito casas, em base64 (o Azure pede todos do mesmo
/// tamanho). Vai igual no pedido do bloco e na lista que fecha o envio.
fn id_do_bloco(n: usize) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(format!("{n:08}"))
}

/// O endereço de um bloco, a partir do que o Xbox deu para o blob. Só vale https no armazenamento
/// da Microsoft: o save da pessoa não vai para outro lugar porque uma resposta mandou.
fn url_do_bloco(blob: &str, id: &str) -> Result<reqwest::Url, &'static str> {
    let url = reqwest::Url::parse(blob).map_err(|_| "cloud-save-blob-uri")?;
    let casa = url.host_str().unwrap_or("").to_ascii_lowercase();
    let confere = url.scheme() == "https" && url.username().is_empty() && url.password().is_none() && url.port().is_none()
        && [".blob.core.windows.net", ".blob.storage.azure.net", ".xboxlive.com"].iter().any(|f| casa.ends_with(f));
    if !confere {
        eprintln!("NEXUS_CLOUD_SAVE_ERRO blob fora da Microsoft: {casa}");
        return Err("cloud-save-blob-uri");
    }
    // O endereço vem assinado: entra no fim, sem reescrever o que já está na consulta.
    let blob = blob.split('#').next().unwrap_or(blob);
    let liga = if url.query().is_some() { '&' } else { '?' };
    reqwest::Url::parse(&format!("{blob}{liga}comp=block&blockid={}", enc(id))).map_err(|_| "cloud-save-blob-uri")
}

impl Session {
    fn xuid(&self) -> Result<String, &'static str> {
        self.xid.clone().filter(|s| super::xuid(s)).ok_or("cloud-save-auth")
    }

    /// Um pedido, com mais duas tentativas quando a rede ou o serviço tropeça: um save são
    /// dezenas de pedidos, e um só que falhasse jogava fora o download inteiro. A trava não se
    /// repete: a primeira pode ter valido, e a segunda acharia a própria trava no caminho.
    async fn storage(&mut self, method: reqwest::Method, url: &str, pfn: &str, extra: &[(&str, &str)], body: Option<Vec<u8>>)
        -> Result<(u16, Vec<u8>), &'static str> {
        let trava = url.contains("/lock?");
        let mut vez = 0;
        loop {
            let r = self.storage_uma_vez(method.clone(), url, pfn, extra, body.clone()).await;
            let tropeco = match &r { Err(_) => true, Ok((st, _)) => *st == 429 || *st >= 500 };
            if !tropeco || trava || vez == 2 { return r; }
            vez += 1;
            tokio::time::sleep(std::time::Duration::from_secs(2 * vez)).await;
        }
    }

    async fn storage_uma_vez(&mut self, method: reqwest::Method, url: &str, pfn: &str, extra: &[(&str, &str)], body: Option<Vec<u8>>)
        -> Result<(u16, Vec<u8>), &'static str> {
        // Os 15 s dos outros pedidos não dão para um arquivo grande numa internet comum.
        let mut request = self.client.request(method, url).timeout(std::time::Duration::from_secs(180))
            .header("Authorization", &self.authorization)
            .header("x-xbl-contract-version", "107")
            .header("x-xbl-pfn", pfn);
        for (k, v) in extra { request = request.header(*k, *v); }
        if let Some(b) = body { request = request.body(b); }
        // Assina quando a politica do Xbox pede; se o host nao estiver na politica, vai sem assinatura.
        let (request, assinado) = match signed(request.try_clone().ok_or("cloud-save-request")?, &mut self.signer).await {
            Ok(r) => (r, true),
            Err(_) => (request, false),
        };
        let response = request.send().await.map_err(|_| "cloud-save-request")?;
        let status = response.status().as_u16();
        let cabecalhos: Vec<String> = response.headers().iter()
            .filter(|(k, _)| k.as_str().starts_with("x-") || k.as_str() == "www-authenticate")
            .map(|(k, v)| format!("{k}={}", v.to_str().unwrap_or("?"))).collect();
        let bytes = response.bytes().await.map_err(|_| "cloud-save-response")?.to_vec();
        eprintln!("NEXUS_CLOUD_SAVE_HTTP {status} assinado={assinado}");
        if status >= 400 {
            eprintln!("NEXUS_CLOUD_SAVE_ERRO {:?} {}", cabecalhos, String::from_utf8_lossy(&bytes[..bytes.len().min(400)]));
        }
        Ok((status, bytes))
    }

    /// Um blob maior que `BLOCO`: reserva o lugar, manda os blocos direto ao armazenamento e fecha
    /// com a lista deles. Nada aparece no save antes de o contêiner apontar para o blob.
    async fn blob_grande(&mut self, base: &str, pfn: &str, guid: &str, dados: &[u8]) -> Result<(), &'static str> {
        const JSON: &[(&str, &str)] = &[("Content-Type", "application/json"), ("Accept", "application/json")];
        let corpo = serde_json::to_vec(&json!({"size": dados.len()})).map_err(|_| "cloud-save-json")?;
        let (st, b) = self.storage(reqwest::Method::POST, &format!("{base}/atoms/{guid}"), pfn, JSON, Some(corpo)).await?;
        if !(200..300).contains(&st) { eprintln!("cloud blob reserve status {st}"); return Err("cloud-save-http"); }
        let v: Value = serde_json::from_slice(&b).map_err(|_| "cloud-save-json")?;
        let destino = v["blobUri"].as_str().ok_or("cloud-save-blob-uri")?;
        let mut ids = Vec::new();
        for (n, bloco) in dados.chunks(BLOCO).enumerate() {
            let id = id_do_bloco(n);
            self.bloco(url_do_bloco(destino, &id)?, bloco).await?;
            ids.push(id);
        }
        let corpo = serde_json::to_vec(&json!({"blockIds": ids, "size": dados.len()})).map_err(|_| "cloud-save-json")?;
        let (st, _) = self.storage(reqwest::Method::POST, &format!("{base}/atoms/{guid}?commit=true"), pfn, JSON, Some(corpo)).await?;
        if !(200..300).contains(&st) { eprintln!("cloud blob commit status {st}"); return Err("cloud-save-http"); }
        Ok(())
    }

    /// Um bloco, com até três tentativas (repetir o mesmo bloco só o regrava). O endereço já traz a
    /// permissão: o token da conta NÃO vai junto, nem o endereço sai no registro.
    async fn bloco(&self, url: reqwest::Url, dados: &[u8]) -> Result<(), &'static str> {
        let mut vez = 0;
        loop {
            let r = self.client.put(url.clone()).timeout(std::time::Duration::from_secs(180))
                .header("x-ms-version", "2015-04-05").header("Content-Type", "application/octet-stream")
                .body(dados.to_vec()).send().await;
            let erro = match r {
                Ok(r) => {
                    let st = r.status().as_u16();
                    eprintln!("NEXUS_CLOUD_SAVE_BLOCO {st}");
                    if st == 201 { return Ok(()); }
                    if st != 408 && st != 429 && st < 500 {
                        let motivo = r.headers().get("x-ms-error-code").and_then(|v| v.to_str().ok()).unwrap_or("?").to_string();
                        eprintln!("NEXUS_CLOUD_SAVE_ERRO bloco {motivo}");
                        return Err("cloud-save-http");
                    }
                    "cloud-save-http"
                }
                Err(_) => "cloud-save-request",
            };
            if vez == 2 { return Err(erro); }
            vez += 1;
            tokio::time::sleep(std::time::Duration::from_secs(2 * vez)).await;
        }
    }
}

/// `{account, op, scid?, pfn?, titleId?, dir?, container?}` → JSON do resultado.
pub(super) async fn cloud(tokens: &TokenManager, expected: &str, input: &Value) -> Result<Value, &'static str> {
    // Para saves, sempre sem claim de título; o App ID do jogo é opcional ("" = o do Nexus).
    let app = if input["op"] == "titles" { None } else { Some(input["msaAppId"].as_str().unwrap_or("")) };
    let mut s = Session::new_for(tokens, expected, app).await?;
    let xuid = s.xuid()?;
    let op = input["op"].as_str().ok_or("cloud-save-op")?;
    if op == "titles" {
        // O SCID e o PFN de cada jogo da conta, sem ele estar instalado.
        // Mil jogos cortavam a lista de quem tem mais: os mais antigos ficavam "sem save". Se o
        // serviço não aceitar o número maior, vale o de antes.
        let mut v = Err("titlehub-http");
        for limite in [5000, 1000] {
            let url = format!("https://titlehub.xboxlive.com/users/xuid({xuid})/titles/titleHistory/decoration/scid,productId?maxItems={limite}");
            let request = s.client.get(url).header("Authorization", &s.authorization).header("x-xbl-contract-version", "2").header("Accept-Language", "en-US")
                .timeout(std::time::Duration::from_secs(60));
            v = match request.send().await {
                Ok(r) => response(r, "titlehub-http", false).await,
                Err(_) => Err("cloud-save-request"),
            };
            if v.is_ok() { break; }
        }
        let v = v?;
        let items: Vec<Value> = v["titles"].as_array().into_iter().flatten().map(|t| json!({
            "titleId": t["titleId"], "name": t["name"], "pfn": t["pfn"], "scid": t["serviceConfigId"], "type": t["type"],
            "devices": t["devices"], "productId": t["productId"],
        })).collect();
        return Ok(json!({"schema":1,"kind":"cloud-titles","account":s.account,"xuid":xuid,"items":items}));
    }
    if op == "title-detail" {
        // Tudo o que a titlehub sabe de um título (para achar o pacote de retrocompatibilidade).
        let id = input["titleId"].as_str().filter(|s| !s.is_empty() && s.len() <= 12 && s.bytes().all(|b| b.is_ascii_digit())).ok_or("cloud-save-title")?;
        let url = format!("https://titlehub.xboxlive.com/users/xuid({xuid})/titles/titleid({id})/decoration/detail,scid,productId,alternateTitleId,image,gamePass");
        let request = s.client.get(url).header("Authorization", &s.authorization).header("x-xbl-contract-version", "2").header("Accept-Language", "en-US");
        let v = response(request.send().await.map_err(|_| "cloud-save-request")?, "titlehub-http", false).await?;
        return Ok(json!({"schema":1,"kind":"cloud-title-detail","item":v["titles"][0]}));
    }
    if op == "probe" {
        // Pesquisa: um GET num caminho de titlestorage.xboxlive.com (e só nele), com `{xuid}`
        // trocado pelo da conta. Devolve status e o começo do corpo.
        let path = input["path"].as_str().filter(|p| p.starts_with('/') && p.len() < 1024 && !p.contains("..") && !p.contains('@')).ok_or("cloud-save-path")?;
        let url = format!("https://titlestorage.xboxlive.com{}", path.replace("{xuid}", &xuid));
        let pfn = input["pfn"].as_str().unwrap_or("");
        let versao = input["contract"].as_str().unwrap_or("107").to_string();
        let mut request = s.client.get(&url).header("Authorization", &s.authorization).header("x-xbl-contract-version", versao.as_str());
        if !pfn.is_empty() { request = request.header("x-xbl-pfn", pfn); }
        let request = match signed(request.try_clone().ok_or("cloud-save-request")?, &mut s.signer).await { Ok(r) => r, Err(_) => request };
        let response = request.send().await.map_err(|_| "cloud-save-request")?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(|_| "cloud-save-response")?;
        return Ok(json!({"schema":1,"kind":"cloud-probe","status":status,"body":String::from_utf8_lossy(&bytes[..bytes.len().min(1500)])}));
    }
    let scid = input["scid"].as_str().ok_or("cloud-save-scid")?;
    let pfn = input["pfn"].as_str().filter(|p| !p.is_empty() && p.len() <= 256 && !p.chars().any(char::is_control)).ok_or("cloud-save-pfn")?;
    let base = storage_base(&xuid, scid)?;
    match op {
        "list" => {
            let (st, b) = s.storage(reqwest::Method::GET, &base, pfn, &[], None).await?;
            if st == 404 { return Ok(json!({"schema":1,"kind":"cloud-list","items":[]})); }
            if st != 200 { eprintln!("cloud list status {st}"); return Err("cloud-save-http"); }
            let v: Value = serde_json::from_slice(&b).map_err(|_| { eprintln!("NEXUS_CLOUD_SAVE_BODY {}", String::from_utf8_lossy(&b[..b.len().min(300)])); "cloud-save-json" })?;
            Ok(json!({"schema":1,"kind":"cloud-list","items":v["blobs"]}))
        }
        "download" => {
            let dir = std::path::PathBuf::from(input["dir"].as_str().ok_or("cloud-save-dir")?);
            let (st, b) = s.storage(reqwest::Method::GET, &base, pfn, &[], None).await?;
            if st != 200 && st != 404 { eprintln!("cloud list status {st}"); return Err("cloud-save-http"); }
            let lista: Value = if st == 404 { json!({"blobs":[]}) } else { serde_json::from_slice(&b).map_err(|_| "cloud-save-json")? };
            // Vitrine: `reuse` é a pasta de um download anterior. O contêiner que não mudou
            // (mesma data de gravação e, se a cópia o guardou, mesmo etag) é copiado dela em
            // vez de vir da rede: depois de jogar muda um contêiner, não os dezesseis.
            let anterior = input["reuse"].as_str().map(std::path::PathBuf::from);
            let guardado: Value = anterior.as_ref().and_then(|a| std::fs::read(a.join("index.json")).ok())
                .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            // Vitrine: o andamento em bytes, uma linha por contêiner pronto, para a barra da ficha.
            let total: u64 = lista["blobs"].as_array().into_iter().flatten()
                .filter(|c| c["fileName"].as_str().is_some_and(|f| f.ends_with(",savedgame")))
                .filter_map(|c| c["size"].as_u64()).sum();
            let mut feito = 0u64;
            eprintln!("NEXUS_CLOUD_SAVE_ANDAMENTO 0 {total}");
            let mut index = Vec::new();
            // Os dois arquivos que ficam ao lado das pastas dos containers.
            let mut pastas = std::collections::HashSet::from(["index.json".to_string(), "conta.vitrine".to_string()]);
            for c in lista["blobs"].as_array().into_iter().flatten() {
                let file = c["fileName"].as_str().unwrap_or("");
                let Some(nome) = file.strip_suffix(",savedgame") else { continue };
                feito += c["size"].as_u64().unwrap_or(0);
                let nome_pasta = unico(&mut pastas, nome);
                let igual = guardado["containers"].as_array().into_iter().flatten().find(|g| {
                    g["name"] == nome && g["clientFileTime"].is_string() && g["clientFileTime"] == c["clientFileTime"]
                        && (g["etag"].is_null() || g["etag"] == c["etag"])
                });
                if let (Some(g), Some(a)) = (igual, anterior.as_ref()) {
                    let copiado = (|| -> Option<Value> {
                        let (de, para) = (a.join(g["folder"].as_str()?), dir.join(&nome_pasta));
                        std::fs::create_dir_all(&para).ok()?;
                        for b in g["blobs"].as_array()? {
                            let arquivo = b["file"].as_str().filter(|f| !f.is_empty() && !f.contains(['/', '\\']) && *f != "..")?;
                            let bytes = std::fs::copy(de.join(arquivo), para.join(arquivo)).ok()?;
                            if b["size"].as_u64() != Some(bytes) { return None; }
                        }
                        Some(json!({"name": nome, "folder": nome_pasta, "displayName": c["displayName"], "clientFileTime": c["clientFileTime"], "etag": c["etag"], "blobs": g["blobs"]}))
                    })();
                    if let Some(entrada) = copiado { index.push(entrada); eprintln!("NEXUS_CLOUD_SAVE_ANDAMENTO {feito} {total}"); continue; }
                }
                let (st, b) = s.storage(reqwest::Method::GET, &format!("{base}/{},savedgame", enc(nome)), pfn, &[], None).await?;
                if st != 200 { eprintln!("cloud container status {st}"); return Err("cloud-save-http"); }
                let cont: Value = serde_json::from_slice(&b).map_err(|_| "cloud-save-json")?;
                let pasta = dir.join(&nome_pasta);
                std::fs::create_dir_all(&pasta).map_err(|_| "cloud-save-write")?;
                let mut blobs = Vec::new();
                let mut arquivos = std::collections::HashSet::new();
                for (blob, atom) in cont["atoms"].as_object().into_iter().flatten() {
                    let atom = atom.as_str().ok_or("cloud-save-json")?;
                    let (st, dados) = s.storage(reqwest::Method::GET, &format!("{base}/{atom}"), pfn, &[], None).await?;
                    if st != 200 { eprintln!("cloud blob status {st}"); return Err("cloud-save-http"); }
                    let arquivo = unico(&mut arquivos, blob);
                    std::fs::write(pasta.join(&arquivo), &dados).map_err(|_| "cloud-save-write")?;
                    blobs.push(json!({"name": blob, "file": arquivo, "size": dados.len()}));
                }
                index.push(json!({"name": nome, "folder": nome_pasta, "displayName": c["displayName"], "clientFileTime": c["clientFileTime"], "etag": c["etag"], "blobs": blobs}));
                eprintln!("NEXUS_CLOUD_SAVE_ANDAMENTO {feito} {total}");
            }
            let index = json!({"scid": scid, "pfn": pfn, "containers": index});
            std::fs::write(dir.join("index.json"), serde_json::to_vec_pretty(&index).map_err(|_| "cloud-save-json")?).map_err(|_| "cloud-save-write")?;
            Ok(json!({"schema":1,"kind":"cloud-download","containers":index["containers"]}))
        }
        "upload" => {
            // Le um container de `dir` (o mesmo formato do download) e grava na nuvem.
            let dir = std::path::PathBuf::from(input["dir"].as_str().ok_or("cloud-save-dir")?);
            let container = input["container"].as_str().ok_or("cloud-save-container")?;
            let index: Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).map_err(|_| "cloud-save-read")?).map_err(|_| "cloud-save-json")?;
            let c = index["containers"].as_array().into_iter().flatten().find(|c| c["name"] == container).ok_or("cloud-save-container")?.clone();
            let pasta = dir.join(c["folder"].as_str().ok_or("cloud-save-json")?);
            let (st, _) = s.storage(reqwest::Method::PUT, &format!("{base}/lock?friendlyName=Vitrine"), pfn, &[("x-xbl-lock-ver", "1"), ("Content-Type", "application/json")], Some(Vec::new())).await?;
            if st != 200 && st != 201 { eprintln!("cloud lock status {st}"); return Err("cloud-save-lock"); }
            let resultado: Result<Value, &'static str> = async {
                let mut atoms = serde_json::Map::new();
                for b in c["blobs"].as_array().into_iter().flatten() {
                    let nome = b["name"].as_str().ok_or("cloud-save-json")?;
                    let dados = std::fs::read(pasta.join(b["file"].as_str().ok_or("cloud-save-json")?)).map_err(|_| "cloud-save-read")?;
                    if dados.len() > MAIOR_BLOB { return Err("cloud-save-blob-too-large"); }
                    let guid = uuid::Uuid::new_v4().to_string().to_ascii_uppercase();
                    let atom = format!("{guid},binary");
                    if dados.len() > BLOCO {
                        s.blob_grande(&base, pfn, &guid, &dados).await?;
                    } else {
                        let (st, _) = s.storage(reqwest::Method::PUT, &format!("{base}/{atom}"), pfn, &[("Content-Type", "application/octet-stream")], Some(dados)).await?;
                        if !(200..300).contains(&st) { eprintln!("cloud blob put status {st}"); return Err("cloud-save-http"); }
                    }
                    atoms.insert(nome.to_string(), json!(atom));
                }
                // Sete casas, como o xgameruntime grava. O chrono não tem `%.7f` (só 3, 6 e
                // 9) e um especificador desconhecido derruba o processo com a trava pega.
                let agora = chrono::Utc::now();
                let agora = format!("{}.{:07}Z", agora.format("%Y-%m-%dT%H:%M:%S"), agora.timestamp_subsec_nanos() / 100);
                let display = c["displayName"].as_str().unwrap_or(container);
                let corpo = serde_json::to_vec(&json!({"atoms": atoms})).map_err(|_| "cloud-save-json")?;
                let url = format!("{base}/{},savedgame?clientFileTime={}&displayName={}", enc(container), enc(&agora), enc(display));
                let (st, _) = s.storage(reqwest::Method::PUT, &url, pfn, &[("Content-Type", "application/json")], Some(corpo)).await?;
                if !(200..300).contains(&st) { eprintln!("cloud container put status {st}"); return Err("cloud-save-http"); }
                Ok(json!({"schema":1,"kind":"cloud-upload","container":container,"blobs":atoms.len(),"clientFileTime":agora}))
            }.await;
            let enviado = resultado.is_ok();
            let _ = s.storage(reqwest::Method::DELETE, &format!("{base}/lock?newSavesUploaded={enviado}"), pfn, &[], None).await;
            resultado
        }
        _ => Err("cloud-save-op"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bloco_vai_so_para_o_armazenamento_da_microsoft() {
        assert_eq!(id_do_bloco(0), "MDAwMDAwMDA=");
        assert_eq!(id_do_bloco(12).len(), id_do_bloco(0).len());
        let u = url_do_bloco("https://conta.blob.core.windows.net/c/b?sv=2015&sig=a%2Fb%3D", &id_do_bloco(1)).unwrap();
        assert_eq!(u.as_str(), "https://conta.blob.core.windows.net/c/b?sv=2015&sig=a%2Fb%3D&comp=block&blockid=MDAwMDAwMDE%3D");
        assert!(url_do_bloco("https://conta.blob.core.windows.net/c/b", "x").unwrap().as_str().ends_with("/c/b?comp=block&blockid=x"));
        for ruim in ["http://conta.blob.core.windows.net/b?s=1", "https://exemplo.com/b?s=1", "https://blob.core.windows.net.exemplo.com/b",
            "https://u:s@conta.blob.core.windows.net/b", "https://conta.blob.core.windows.net:8443/b", "nada"] {
            assert!(url_do_bloco(ruim, "x").is_err(), "{ruim}");
        }
    }

    #[test]
    fn nomes_diferentes_nunca_viram_o_mesmo_arquivo() {
        let mut u = std::collections::HashSet::new();
        let nomes = ["Save/1", "Save_1", "save_1", "\u{30bb}\u{30fc}", "\u{30c7}\u{30fc}", "fim.", "", "..", "CON", "con.dat", "AutoSave-3"];
        let v: Vec<String> = nomes.iter().map(|n| super::unico(&mut u, n)).collect();
        let distintos: std::collections::HashSet<String> = v.iter().map(|s| s.to_ascii_lowercase()).collect();
        assert_eq!(distintos.len(), nomes.len(), "{v:?}");
        assert!(v.iter().all(|s| !s.is_empty() && !s.ends_with('.')), "{v:?}");
        assert_eq!((v[0].as_str(), v[8].as_str(), v[10].as_str()), ("Save_1", "_CON", "AutoSave-3"));
        assert_eq!(super::unico(&mut u, &"x".repeat(400)).len(), 120);
    }
    #[test]
    fn chat_session_receipt_requires_a_real_id_without_errors() {
        assert_eq!(super::receipt(&serde_json::json!({"messageId":"server-id"})).unwrap(), serde_json::json!({"id":"server-id"}));
        for value in [serde_json::json!({}),serde_json::json!({"messageId":" "}),serde_json::json!({"messageId":"x".repeat(257)}),
            serde_json::json!({"messageId":"bad\u{0}id"}),serde_json::json!({"messageId":"id","error":"not-accepted"})] {
            assert!(super::receipt(&value).is_err());
        }
    }
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener, thread};
    use xodus::models::secrets::{LegacyToken, User};

    fn policy(host: &str, protocol: &str) -> RequestSigner {
        let endpoints = serde_json::from_value(json!({"EndPoints":[{"Protocol":protocol,"Host":host,"HostType":"fqdn","SignaturePolicyIndex":0}],
            "SignaturePolicies":[{"Version":1,"SupportedAlgorithms":["ES256"],"MaxBodyBytes":8192,"SupportedSignatureTypes":["XBL"]}],"Certs":[],"RootCerts":[]})).unwrap();
        let mut signer = RequestSigner::new();
        signer.signature_policy_cache = SignaturePolicyCache::new(endpoints);
        signer
    }
    fn wire(request: &reqwest::Request) -> http::Request<Vec<u8>> {
        let mut builder = http::Request::builder().method(request.method().as_str()).uri(request.url().as_str());
        for (name, value) in request.headers() { builder = builder.header(name.as_str(), value.as_bytes()); }
        builder.body(request.body().and_then(|v| v.as_bytes()).unwrap_or(&[]).to_vec()).unwrap()
    }
    #[test]
    fn chat_session_policy_lookup_keeps_stdout_machine_readable() {
        const CHILD: &str = "NEXUS_TEST_CHAT_POLICY_STDOUT";
        if std::env::var_os(CHILD).is_some() {
            let endpoints = serde_json::from_value(json!({"EndPoints":[{
                "Protocol":"https","Host":"xblmessaging.xboxlive.com","HostType":"fqdn","RelyingParty":RP
            }]})).unwrap();
            let mut cache = SignaturePolicyCache::new(endpoints);
            println!("NEXUS_TEST_FRAME_BEGIN");
            let value = tokio::runtime::Runtime::new().unwrap().block_on(messaging_relying_party(&mut cache)).unwrap();
            println!("{}", json!({"audience":value}));
            println!("NEXUS_TEST_FRAME_END");
            return;
        }
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","commands::native_social::chat_session::tests::chat_session_policy_lookup_keeps_stdout_machine_readable","--nocapture"])
            .env(CHILD, "1").output().unwrap();
        assert!(child.status.success());
        let stdout = String::from_utf8(child.stdout).unwrap();
        let frame = stdout.split_once("NEXUS_TEST_FRAME_BEGIN\n").unwrap().1
            .split_once("\nNEXUS_TEST_FRAME_END").unwrap().0;
        let value: Value = serde_json::from_str(frame).expect("policy lookup must not mix diagnostics with JSON stdout");
        assert_eq!(value, json!({"audience":RP}));
    }
    #[tokio::test]
    async fn chat_session_quiet_audience_matches_pinned_policy_selection_without_fallback() {
        let endpoint = |host: &str, kind: &str, rp: &str| json!({
            "Protocol":"https","Host":host,"HostType":kind,"RelyingParty":rp
        });
        let exact = endpoint("xblmessaging.xboxlive.com", "fqdn", RP);
        let wildcard = endpoint("*.xboxlive.com", "wildcard", "synthetic-broad");
        let mut wrong_path = exact.clone(); wrong_path["Path"] = json!("/other");
        let mut matching_path = exact.clone(); matching_path["Path"] = json!("/network/Xbox/users/me/conversations/users/");
        let mut wrong_protocol = exact.clone(); wrong_protocol["Protocol"] = json!("http");
        for entries in [
            vec![], vec![exact.clone()], vec![wildcard.clone(), exact.clone()], vec![exact, wildcard],
            vec![endpoint("XBLMESSAGING.XBOXLIVE.COM", "fqdn", RP)], vec![matching_path], vec![wrong_path],
            vec![wrong_protocol], vec![endpoint("xblmessaging.xboxlive.com.evil.test", "fqdn", RP)],
            vec![endpoint("xblmessaging.xboxlive.com", "unknown", RP)],
            vec![endpoint("xblmessaging.xboxlive.com", "fqdn", "synthetic-wrong-audience")],
        ] {
            let mut cache = SignaturePolicyCache::new(serde_json::from_value(json!({"EndPoints":entries})).unwrap());
            assert_eq!(messaging_relying_party(&mut cache).await.unwrap(),
                cache.find_relying_party_for_url(super::MESSAGES).await.unwrap());
        }
        assert_eq!(messaging_relying_party(&mut SignaturePolicyCache::default()).await.unwrap_err(), "chat-policy-response");
    }
    #[tokio::test]
    async fn chat_session_signature_preserves_exact_bytes_and_rejects_tampering() {
        let mut signer = policy("fixture.invalid", "https");
        let client = Client::new();
        for post in [false, true] {
            let builder = if post { client.post("https://fixture.invalid/thread?maxItems=100").json(&json!({"parts":[{"contentType":"text","version":0,"text":"SYNTHETIC \" čeština 🐱"}]})) }
                else { client.get("https://fixture.invalid/thread?maxItems=100") };
            let builder = builder.header("Authorization", "SYNTHETIC_NOT_A_TOKEN");
            let before = builder.try_clone().unwrap().build().unwrap();
            let after = signed(builder, &mut signer).await.unwrap().build().unwrap();
            assert_eq!(before.method(), after.method()); assert_eq!(before.url(), after.url());
            assert_eq!(before.body().and_then(|v| v.as_bytes()), after.body().and_then(|v| v.as_bytes()));
            for (name, value) in before.headers() { assert_eq!(after.headers().get(name), Some(value)); }
            assert!(signer.verify(wire(&after).try_into().unwrap()).await.is_ok());
            let mut tampered = wire(&after); *tampered.body_mut() = b"different body".to_vec();
            if post { assert!(signer.verify(tampered.try_into().unwrap()).await.is_err()); }
            let mut tampered = wire(&after); tampered.headers_mut().insert("Authorization", "DIFFERENT".parse().unwrap());
            assert!(signer.verify(tampered.try_into().unwrap()).await.is_err());
        }
    }

    fn user_ticket(kind: &str, created: &str, expires: &str) -> ExchangeUserTokenOutcome {
        let response = serde_json::from_value(json!({"TokenType":kind,"AppliesTo":{"EndpointReference":{"Address":"synthetic.invalid"}},
            "Lifetime":{"Created":created,"Expires":expires},"RequestedSecurityToken":{"BinarySecurityToken":{"@Id":"synthetic","$value":"SYNTHETIC"}}})).unwrap();
        ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponse(Box::new(response)))
    }
    #[test]
    fn chat_session_issued_tickets_keep_the_server_type_and_require_fresh_lifetimes() {
        let now = DateTime::parse_from_rfc3339("2026-10-26T12:00:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(ticket(user_ticket("urn:passport:compact", "2026-10-26T11:00:00Z", "2026-10-26T13:00:00Z"), now).unwrap(), "SYNTHETIC");
        assert_eq!(ticket(user_ticket("urn:passport:delegationcompact", "2026-10-26T11:00:00Z", "2026-10-26T13:00:00Z"), now).unwrap(), "d=SYNTHETIC");
        for (created, expires) in [("bad", "bad"), ("2026-10-26T11:00:00Z", "2026-10-26T12:00:00Z"),
            ("2026-10-26T14:00:00Z", "2026-10-26T13:00:00Z"), ("2026-10-26T13:00:00Z", "2026-10-26T14:00:00Z")] {
            assert!(ticket(user_ticket("urn:passport:delegationcompact", created, expires), now).is_err());
        }
        assert!(ticket(user_ticket("UNKNOWN", "2026-10-26T11:00:00Z", "2026-10-26T13:00:00Z"), now).is_err());
        assert!(ticket(ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponseCollection(
            soap::RequestSecurityTokenResponseCollection { security_tokens: vec![] })), now).is_err());
    }
    #[test]
    fn chat_session_xsts_requires_one_real_user_communications_and_unexpired_token() {
        let now = DateTime::parse_from_rfc3339("2026-10-26T12:00:00Z").unwrap().with_timezone(&Utc);
        let good = json!({"NotAfter":"2026-10-26T13:00:00Z","Token":"SYNTHETIC","DisplayClaims":{"xui":[{"xid":"42","uhs":"synthetic-hash","prv":"1 252 3"}]}});
        assert_eq!(authorization(good.clone(), now).unwrap(), "XBL3.0 x=synthetic-hash;SYNTHETIC");
        for (path, replacement) in [("/NotAfter", json!("2026-10-26T12:00:00Z")), ("/NotAfter", json!("bad")),
            ("/Token", json!("")), ("/DisplayClaims/xui/0/uhs", json!("")), ("/DisplayClaims/xui", json!([])),
            ("/DisplayClaims/xui/0/xid", json!("../invalid")), ("/DisplayClaims/xui/0/prv", json!("1252 52"))] {
            let mut value = good.clone(); *value.pointer_mut(path).unwrap() = replacement;
            assert!(authorization(value, now).is_err());
        }
        let mut value = good; value["DisplayClaims"]["xui"].as_array_mut().unwrap().push(json!({"xid":"43","uhs":"other","prv":"252"}));
        assert!(authorization(value, now).is_err());
    }
    fn stored() -> Token {
        Token::Legacy(LegacyToken { key_name:None, token:"SYNTHETIC".into(), binary_secret:None, tpm_key:None,
            lifetime:soap::Timestamp { id:None, created:"2000-01-01T00:00:00Z".into(), expires:"2099-01-01T00:00:00Z".into() } })
    }
    #[test]
    fn chat_session_writes_require_atomic_identity_and_reject_same_name_different_principal() {
        let manager = TokenManager::with_memory();
        manager.save_user(&User { username:"synthetic".into(), puid:"first".into() }).unwrap();
        manager.save_user_token(xodus::tokens::PASSPORT_STS.into(), stored()).unwrap();
        assert!(account_unchanged(&manager, "synthetic", "first").is_err());
        manager.save_user_session(User { username:"synthetic".into(), puid:"first".into() },
            std::collections::HashMap::from([(xodus::tokens::PASSPORT_STS.into(), stored())])).unwrap();
        assert!(account_unchanged(&manager, "synthetic", "first").is_ok());
        assert!(account_unchanged(&manager, "other", "first").is_err());
        manager.save_user_session(User { username:"synthetic".into(), puid:"second".into() },
            std::collections::HashMap::from([(xodus::tokens::PASSPORT_STS.into(), stored())])).unwrap();
        assert!(account_unchanged(&manager, "synthetic", "first").is_err());
        manager.remove_persistent().unwrap();
        assert!(account_unchanged(&manager, "synthetic", "second").is_err());
    }

    #[tokio::test]
    async fn chat_session_post_is_signed_once_without_retries_redirects_or_error_payloads() {
        for status in [200, 201, 302, 401, 403, 429, 500, 0] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = listener.try_clone().unwrap();
            let task = thread::spawn(move || {
                let (mut socket, _) = server.accept().unwrap(); socket.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
                let mut bytes = Vec::new(); let mut chunk = [0u8; 2048];
                loop {
                    let n = socket.read(&mut chunk).unwrap(); assert!(n > 0); bytes.extend_from_slice(&chunk[..n]);
                    if let Some(end) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
                        let len = headers.lines().find_map(|v| v.strip_prefix("content-length: ").and_then(|v| v.parse::<usize>().ok())).unwrap_or(0);
                        if bytes.len() >= end + 4 + len { break; }
                    }
                    assert!(bytes.len() < 16384);
                }
                if status != 0 {
                    let body = if status == 200 || status == 201 { r#"{"messageId":"synthetic-receipt","conversationId":"synthetic-thread"}"# } else { "PRIVATE_SERVER_ERROR" };
                    write!(socket, "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nLocation: http://127.0.0.1:1/blocked\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                }
                bytes
            });
            let client = Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(2)).build().unwrap();
            let mut session = Session { client, signer:policy("127.0.0.1", "http"), authorization:"SYNTHETIC_NOT_A_TOKEN".into(), account:"synthetic".into(), snapshot: {let m=TokenManager::with_memory();m.save_user_session(xodus::models::secrets::User{username:"synthetic".into(),puid:"synthetic".into()},std::collections::HashMap::from([(xodus::tokens::PASSPORT_STS.into(),Token::Compact("synthetic".into()))])).unwrap();m.user_token_snapshot().unwrap()}, xid: None };
            let body = json!({"parts":[{"contentType":"text","version":0,"text":"synthetic-only"}]});
            let request = session.client.post(format!("http://{address}/fixture")).header("x-xbl-contract-version", "1").json(&body);
            let result = session.post(request).await;
            let captured = String::from_utf8(task.join().unwrap()).unwrap();
            assert!(captured.starts_with("POST /fixture HTTP/1.1\r\n"));
            let headers = captured.split_once("\r\n\r\n").unwrap().0.to_ascii_lowercase();
            assert!(headers.contains("\r\nsignature: ")); assert!(headers.contains("\r\nauthorization: synthetic_not_a_token"));
            assert!(headers.contains("\r\nx-xbl-contract-version: 1"));
            assert_eq!(serde_json::from_str::<Value>(captured.split_once("\r\n\r\n").unwrap().1).unwrap(), body);
            match status { 200|201 => assert_eq!(result.unwrap()["messageId"], "synthetic-receipt"),
                401 => assert_eq!(result.unwrap_err(), "sign-in-required"), 403 => assert_eq!(result.unwrap_err(), "privacy-or-access-denied"),
                429 => assert_eq!(result.unwrap_err(), "rate-limited"), 0 => assert_eq!(result.unwrap_err(), "request-unconfirmed"),
                _ => assert_eq!(result.unwrap_err(), "service-unavailable") }
            listener.set_nonblocking(true).unwrap();
            assert!(matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock), "unexpected retry or redirect");
        }
    }
}
