//! Isolated Demetrios diagnostics. Credentials are read once, then used in memory.
//! hex-pc registers ONE ordinary PC identity; it never claims console hardware.
use std::{collections::HashMap, time::Duration};
use xodus::{
    licensing::{splicense::SPLicense, utils},
    models::{
        devicecredential::{Authentication, ClientInfo, DeviceAddRequest, DeviceInfo},
        live::ExchangeUserTokenOutcome,
        secrets::{Device, Token},
        soap,
    },
    tokens::{PASSPORT_STS, TokenManager},
};

#[allow(dead_code)]
#[path = "../../src/licensing/content_response.rs"]
mod probe_content_response;

type ProbeResult<T> = Result<T, &'static str>;
const CONTENT_ID: &str = "0bac1c85-9c60-4388-b6c6-27d250e90bca";
const APP: &str = "{d6d5a677-0872-4ab0-9442-bb792fce85c5}";

#[tokio::main]
pub async fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "inspect".into());
    let result = tokio::time::timeout(Duration::from_secs(110), run(&mode)).await;
    match result {
        Ok(Ok(())) => {}
        Ok(Err(stage)) => {
            eprintln!("PROBE failed-stage={stage}");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("PROBE failed-stage=overall-timeout");
            std::process::exit(1);
        }
    }
}

async fn run(mode: &str) -> ProbeResult<()> {
    if !matches!(
        mode,
        "inspect"
            | "tickets"
            | "hex-pc"
            | "xsts"
            | "xsts-license"
            | "xsts-service"
            | "xsts-signed-license"
    ) {
        return Err("unsupported-mode");
    }
    xodus::secrets::init_secrets().map_err(|_| "secret-store-init")?;
    let saved = TokenManager::with_keychain_and_memory();
    let original = saved.get_device_license().map_err(|_| "read-device")?;
    let original_fingerprint = serde_json::to_vec(&original).map_err(|_| "device-fingerprint")?;
    let (user, user_sts) = saved
        .get_license_sts_session()
        .map_err(|_| "read-account")?
        .ok_or("missing-authenticated-account")?;
    if !user.username.eq_ignore_ascii_case("zascote@live.com") {
        return Err("unexpected-account");
    }
    let user_fingerprint =
        serde_json::to_vec(&(user.clone(), user_sts.clone())).map_err(|_| "account-fingerprint")?;
    println!("PROBE mode={mode} owned-account-selected=true");
    println!(
        "PROBE original-device-name length={} ascii-hex={} even-length={}",
        original.username.len(),
        original.username.bytes().all(|b| b.is_ascii_hexdigit()),
        original.username.len() % 2 == 0
    );
    println!(
        "PROBE user-sts-state={:?}",
        xodus::tokens::session::state(&user_sts, chrono::Utc::now())
    );
    let memory = TokenManager::with_memory();
    memory
        .save_user_session(
            user.clone(),
            HashMap::from([(PASSPORT_STS.into(), user_sts.clone())]),
        )
        .map_err(|_| "memory-account")?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "client")?;
    let result = async {
        if mode == "inspect" {
            return Ok(());
        }
        memory
            .save_device_license(&original)
            .map_err(|_| "memory-device")?;
        memory
            .save_device_token(
                PASSPORT_STS.into(),
                saved
                    .get_device_sts_token()
                    .map_err(|_| "read-device-sts")?,
            )
            .map_err(|_| "memory-device-sts")?;
        xodus::tokens::device::ensure_device_credentials(&client, &memory)
            .await
            .map_err(|_| "memory-device-renewal")?;
        match mode {
            "tickets" => {
                content_user_ticket(&client, &memory, user_sts, &user.username).await?;
                Ok(())
            }
            "hex-pc" => {
                // The saved session issued a user ticket with the original device,
                // but not with the new one in the first probe. Keep that user
                // ticket here to isolate only the device authorization header.
                let ticket =
                    content_user_ticket(&client, &memory, user_sts, &user.username).await?;
                provision_hex_pc(&client, &memory).await?;
                content_license(&client, &memory, ticket, &user.puid).await
            }
            "xsts" | "xsts-license" | "xsts-service" | "xsts-signed-license" => {
                xbox_token(&client, &memory, user_sts, &user.puid, mode).await
            }
            _ => Err("unsupported-mode"),
        }
    }
    .await;
    let after_device = saved.get_device_license().map_err(|_| "verify-device")?;
    let after_user = saved
        .get_license_sts_session()
        .map_err(|_| "verify-account")?
        .ok_or("verify-account-missing")?;
    let device_same = serde_json::to_vec(&after_device).map_err(|_| "verify-device-format")?
        == original_fingerprint;
    let account_same =
        serde_json::to_vec(&after_user).map_err(|_| "verify-account-format")? == user_fingerprint;
    println!(
        "PROBE persistent-device-unchanged={device_same} persistent-account-unchanged={account_same}"
    );
    if !device_same || !account_same {
        return Err("persistent-state-changed");
    }
    result
}

async fn provision_hex_pc(client: &reqwest::Client, memory: &TokenManager) -> ProbeResult<()> {
    let random = uuid::Uuid::new_v4().simple().to_string();
    let username = format!("02{}", &random[..14]);
    let password = utils::generate_string(20);
    let request = DeviceAddRequest {
        client_info: ClientInfo::default(),
        authentication: Authentication::new(username.clone(), password.clone()),
        device_info: Some(DeviceInfo {
            id: "DeviceInfo".into(),
            components: xodus::hardware::probe_provision_components(),
            tpm_info: None,
        }),
    };
    println!(
        "PROBE new-pc-device name-length={} ascii-hex=true",
        username.len()
    );
    let response = xodus::api::live::login_device_credential(client, request)
        .await
        .map_err(|_| "register-pc-device")?;
    memory
        .save_device_license(&Device {
            username,
            password,
            puid: response.puid,
            hwid: response.hw_device_id,
            device_id: response.license.binding.device_id.unwrap_or_default(),
            splicense: response.license.splicense_block,
        })
        .map_err(|_| "memory-new-device")?;
    println!("PROBE pc-device-registration=issued");
    xodus::tokens::device::ensure_device_credentials(client, memory)
        .await
        .map_err(|_| "new-device-authentication")?;
    println!("PROBE pc-device-sts=issued");
    Ok(())
}

async fn content_user_ticket(
    client: &reqwest::Client,
    memory: &TokenManager,
    user_sts: Token,
    username: &str,
) -> ProbeResult<String> {
    let Token::Legacy(device_sts) = memory.get_device_sts_token().map_err(|_| "device-sts")? else {
        return Err("device-sts-type");
    };
    let Token::Legacy(user_sts) = user_sts else {
        return Err("user-sts-type");
    };
    let outcome = xodus::api::live::exchange_user_token(
        client,
        user_sts,
        username.into(),
        device_sts,
        None,
        Some("Silent".into()),
        APP.into(),
        &[(
            "www.microsoft.com".into(),
            Some(soap::PolicyReference::mbi_ssl()),
        )],
    )
    .await
    .map_err(|_| "user-ticket-exchange")?;
    let response = match outcome {
        ExchangeUserTokenOutcome::Issued(soap::BodyContent::RequestSecurityTokenResponse(
            response,
        )) => *response,
        ExchangeUserTokenOutcome::Issued(
            soap::BodyContent::RequestSecurityTokenResponseCollection(mut response),
        ) => response
            .security_tokens
            .drain(..)
            .next()
            .ok_or("user-ticket-empty")?,
        ExchangeUserTokenOutcome::Fault(pp) => {
            if let Some(pp) = pp {
                if let Some(status) = pp
                    .req_status
                    .as_deref()
                    .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                {
                    eprintln!("PROBE msa-fault-status=0x{status:08X}");
                }
                println!(
                    "PROBE interactive-auth-indicated={}",
                    pp.inline_auth_url.is_some()
                );
            }
            return Err("user-ticket-refused");
        }
        _ => return Err("user-ticket-response-type"),
    };
    let Token::Compact(user_ticket) = Token::try_from(response).map_err(|_| "user-ticket-parse")?
    else {
        return Err("user-ticket-type");
    };
    println!("PROBE user-content-ticket=issued");
    Ok(xodus::models::secrets::licensing_ticket(user_ticket))
}

async fn content_license(
    client: &reqwest::Client,
    memory: &TokenManager,
    user_ticket: String,
    puid: &str,
) -> ProbeResult<()> {
    let Token::Legacy(device_sts) = memory.get_device_sts_token().map_err(|_| "device-sts")? else {
        return Err("device-sts-type");
    };
    let response = xodus::api::live::exchange_device_token(
        client,
        device_sts,
        APP.into(),
        "www.microsoft.com".into(),
        Some(soap::PolicyReference::mbi_ssl()),
    )
    .await
    .map_err(|_| "device-ticket-exchange")?;
    let Token::Compact(device_ticket) =
        Token::try_from(response).map_err(|_| "device-ticket-parse")?
    else {
        return Err("device-ticket-type");
    };
    println!("PROBE device-content-ticket=issued");
    request_content_license(client, memory, device_ticket, user_ticket, puid).await
}

async fn request_content_license(
    client: &reqwest::Client,
    memory: &TokenManager,
    device_ticket: String,
    user_ticket: String,
    puid: &str,
) -> ProbeResult<()> {
    let result = xodus::licensing::content::get_license_content(
        client,
        device_ticket,
        user_ticket,
        puid.into(),
        CONTENT_ID.into(),
        "BR".into(),
    )
    .await;
    match result {
        Ok((_content, license)) => save_issued_content(memory, license)?,
        Err(error) => {
            eprintln!("PROBE content-license=refused reason={error}");
            return Err("content-license");
        }
    }
    Ok(())
}

fn save_issued_content(
    memory: &TokenManager,
    license: xodus::models::devicecredential::License,
) -> ProbeResult<()> {
    println!("PROBE content-license=issued");
    let content =
        SPLicense::parse_base64(&license.splicense_block).map_err(|_| "content-license-block")?;
    println!("PROBE content-key-count={}", content.content_keys.len());
    let device = memory.get_device_license().map_err(|_| "device-license")?;
    let device = SPLicense::parse_base64(&device.splicense).map_err(|_| "device-license-block")?;
    let key = device
        .encrypted_device_key
        .ok_or("missing-device-key")?
        .derive_device_key();
    let output = std::path::Path::new("demetrios-probe-ciks");
    for (id, encrypted) in content.content_keys {
        let unpacked = encrypted.unpack(&key).map_err(|_| "content-key-unpack")?;
        std::fs::create_dir_all(output).map_err(|_| "key-output-directory")?;
        let mut bytes = id.to_bytes_le().to_vec();
        bytes.extend_from_slice(&*unpacked);
        std::fs::write(output.join(format!("{id}.cik")), bytes).map_err(|_| "key-output")?;
    }
    println!("PROBE issued-content-keys-saved=true");
    Ok(())
}

async fn xbox_token(
    client: &reqwest::Client,
    memory: &TokenManager,
    user_sts: Token,
    puid: &str,
    probe_mode: &str,
) -> ProbeResult<()> {
    let original_user_sts = user_sts.clone();
    let Token::Legacy(device_sts) = memory
        .get_device_sts_token()
        .map_err(|_| "xbox-device-sts")?
    else {
        return Err("xbox-device-sts-type");
    };
    let Token::Legacy(user_sts) = user_sts else {
        return Err("xbox-user-sts-type");
    };
    let response = xodus::api::live::exchange_device_token(
        client,
        device_sts.clone(),
        "{28C08266-F973-4AE6-FFE4-409B249F138F}".into(),
        "scope=service::user.auth.xboxlive.com::MBI_SSL&api-version=2.0".into(),
        Some(soap::PolicyReference::token_broker()),
    )
    .await
    .map_err(|error| {
        if let Some(stage) = xodus::api::live::exchange_failure_stage(&error) {
            eprintln!("PROBE xbox-exchange-category={stage}");
        }
        "xbox-device-rps-exchange"
    })?;
    let Token::Compact(device_rps) =
        Token::try_from(response).map_err(|_| "xbox-device-rps-parse")?
    else {
        return Err("xbox-device-rps-type");
    };
    println!("PROBE xbox-device-rps=issued");
    let outcome = xodus::api::live::exchange_user_token(
        client,
        user_sts,
        "USERNAME".into(),
        device_sts,
        None,
        Some("Silent".into()),
        "000000004424da1f".into(),
        &[
            (
                "scope=xboxlive.signin&api-version=2.0&clientid=000000004424da1f".into(),
                Some(soap::PolicyReference::token_broker()),
            ),
            ("http://Passport.NET/tb".into(), None),
        ],
    )
    .await
    .map_err(|error| {
        if let Some(stage) = xodus::api::live::exchange_failure_stage(&error) {
            eprintln!("PROBE xbox-exchange-category={stage}");
        }
        "xbox-user-rps-exchange"
    })?;
    let selected = xodus::auth::issued_user_tokens(outcome).map_err(|_| "xbox-user-rps-parse")?;
    println!("PROBE xbox-user-rps=issued");
    let mut auth = xodus::xal::XalAuthenticator::new(
        xodus::xal::XalAppParameters {
            client_id: "000000004424da1f".into(),
            title_id: Some("704208617".into()),
            auth_scopes: vec![],
            redirect_uri: None,
            client_secret: None,
        },
        xodus::xal::XalClientParameters {
            user_agent: "XAL GRTS 2025.11.20251105.000".into(),
            device_type: xodus::xal::DeviceType::WIN32,
            client_version: "10.0.22621".into(),
            query_display: String::new(),
        },
        "RETAIL".into(),
    );
    let device = auth
        .get_device_token_rps(device_rps)
        .await
        .map_err(|error| {
            xbox_error("device-auth", &error);
            "xbox-device-auth"
        })?;
    println!("PROBE xbox-device-token=issued");
    let sisu = auth
        .sisu_authorize_rps(&selected.token, &device.token, None)
        .await
        .map_err(|error| {
            xbox_error("sisu", &error);
            "xbox-sisu"
        })?;
    println!("PROBE xbox-win32-device-sign-in=issued");
    if let Some(claims) = &device.display_claims {
        let mut keys: Vec<_> = claims.xdi.keys().cloned().collect();
        keys.sort();
        println!("PROBE device-claim-fields={}", keys.join(","));
        if let Some(id) = claims.xdi.get("did") {
            println!(
                "PROBE xbox-device-id length={} ascii-hex={}",
                id.len(),
                id.bytes().all(|b| b.is_ascii_hexdigit())
            );
        }
    }
    let result = auth
        .get_xsts_token(
            Some(&device),
            Some(&sisu.title_token),
            Some(&sisu.user_token),
            "http://licensing.xboxlive.com",
        )
        .await;
    match result {
        Ok(token) => {
            println!(
                "PROBE xbox-licensing-xsts=issued token-nonempty={}",
                !token.token.is_empty()
            );
            if probe_mode == "xsts-service" {
                license_service(client, &auth, &token).await?;
            }
            if probe_mode == "xsts-signed-license" {
                let user_ticket = content_user_ticket(
                    client,
                    memory,
                    original_user_sts.clone(),
                    "zascote@live.com",
                )
                .await?;
                signed_content_license(client, memory, &auth, &token, user_ticket, puid).await?;
            }
            if probe_mode == "xsts-license" {
                let user_ticket =
                    content_user_ticket(client, memory, original_user_sts, "zascote@live.com")
                        .await?;
                let userhash = token
                    .display_claims
                    .as_ref()
                    .and_then(|c| c.xui.first())
                    .and_then(|c| c.get("uhs"))
                    .filter(|s| !s.is_empty())
                    .ok_or("xsts-userhash-missing")?;
                let authorization = format!("XBL3.0 x={userhash};{}", token.token);
                println!(
                    "PROBE content-request-auth=xbox-xsts endpoint=existing-v7-pc body=existing-msa"
                );
                request_content_license(client, memory, authorization, user_ticket, puid).await?;
            }
        }
        Err(xodus::xal::Error::JsonHttpResponseError { status, body, .. }) => {
            eprintln!("PROBE xbox-licensing-xsts=refused http={}", status.as_u16());
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(code) = value.get("XErr").and_then(serde_json::Value::as_u64) {
                    eprintln!("PROBE xbox-xerr={code}");
                }
            }
            return Err("xbox-licensing-xsts");
        }
        Err(_) => return Err("xbox-licensing-xsts"),
    }
    Ok(())
}

fn xbox_error(stage: &str, error: &xodus::xal::Error) {
    match error {
        xodus::xal::Error::JsonHttpResponseError { status, body, .. } => {
            eprintln!("PROBE xbox-stage={stage} http={}", status.as_u16());
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
                if let Some(code) = value.get("XErr").and_then(serde_json::Value::as_u64) {
                    eprintln!("PROBE xbox-xerr={code}");
                }
            }
        }
        xodus::xal::Error::ReqwestError(error) => {
            eprintln!(
                "PROBE xbox-stage={stage} transport=true timeout={} http={}",
                error.is_timeout(),
                error.status().map(|s| s.as_u16()).unwrap_or(0)
            );
        }
        _ => eprintln!("PROBE xbox-stage={stage} category=client-or-format"),
    }
}

async fn license_service(
    client: &reqwest::Client,
    auth: &xodus::xal::XalAuthenticator,
    token: &xodus::xal::response::XSTSToken,
) -> ProbeResult<()> {
    use xodus::xal::extensions::SigningReqwestBuilder;
    let userhash = token
        .display_claims
        .as_ref()
        .and_then(|c| c.xui.first())
        .and_then(|c| c.get("uhs"))
        .filter(|s| !s.is_empty())
        .ok_or("xsts-userhash-missing")?;
    let authorization = format!("XBL3.0 x={userhash};{}", token.token);
    let mut signer = auth.request_signer();
    let legacy = reqwest_legacy::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "legacy-client")?;
    let signed = legacy
        .get("https://licensing.xboxlive.com/")
        .header("Authorization", authorization)
        .header("x-xbl-contract-version", "1")
        .sign(&mut signer, None)
        .await
        .map_err(|_| "license-service-signature")?
        .build()
        .map_err(|_| "license-service-request")?;
    if !signed.headers().contains_key("Signature")
        || !signed.headers().contains_key("Authorization")
    {
        return Err("license-service-signature-headers-missing");
    }
    if let Some(endpoints) = signer.signature_policy_cache.get_endpoints() {
        for endpoint in endpoints.end_points.iter().filter(|e| {
            e.host == "licensing.xboxlive.com" || e.host == "licensing.mp.microsoft.com"
        }) {
            println!(
                "PROBE endpoint-metadata host={} path-present={} rp-present={} signature-policy={}",
                endpoint.host,
                endpoint.path.is_some(),
                endpoint.relying_party.is_some(),
                endpoint.signature_policy_index.unwrap_or(-1)
            );
        }
    }
    let mut request = client.get("https://licensing.xboxlive.com/");
    for (name, value) in signed.headers() {
        request = request.header(name.as_str(), value.as_bytes());
    }
    let mut response = request
        .send()
        .await
        .map_err(|_| "license-service-transport")?;
    let status = response.status().as_u16();
    println!("PROBE licensing-service-root-http={status} request-signed=true");
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "license-service-response")?
    {
        if bytes.len() + chunk.len() > 65536 {
            return Err("license-service-response-size");
        }
        bytes.extend_from_slice(&chunk);
    }
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
        if let Some(object) = value.as_object() {
            let mut keys: Vec<_> = object
                .keys()
                .filter(|s| {
                    s.len() <= 48 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                .cloned()
                .collect();
            keys.sort();
            keys.truncate(12);
            println!("PROBE licensing-service-root-fields={}", keys.join(","));
            if let Some(code) = value.get("XErr").and_then(serde_json::Value::as_u64) {
                println!("PROBE licensing-service-xerr={code}");
            }
        }
    }
    if status == 404 {
        return Err("license-service-content-route-undiscovered");
    }
    if !(200..300).contains(&status) {
        return Err("license-service-root-refused");
    }
    Ok(())
}

async fn signed_content_license(
    client: &reqwest::Client,
    memory: &TokenManager,
    auth: &xodus::xal::XalAuthenticator,
    token: &xodus::xal::response::XSTSToken,
    user_ticket: String,
    puid: &str,
) -> ProbeResult<()> {
    use xodus::{
        models::licensing::{DeviceContext, LicenseContentRequest, LicenseUserIdentity},
        xal::extensions::SigningReqwestBuilder,
    };
    let userhash = token
        .display_claims
        .as_ref()
        .and_then(|c| c.xui.first())
        .and_then(|c| c.get("uhs"))
        .filter(|s| !s.is_empty())
        .ok_or("xsts-userhash-missing")?;
    let authorization = format!("XBL3.0 x={userhash};{}", token.token);
    let body=serde_json::to_vec(&LicenseContentRequest {
        content_id:CONTENT_ID.into(), market:"BR".into(), client_challenge: "PD94bWwgdmVyc2lvbj0iMS4wIiBlbmNvZGluZz0idXRmLTgiID8+PENsaWVudENoYWxsZW5nZSB4bWxuczp4c2k9Imh0dHA6Ly93d3cudzMub3JnLzIwMDEvWE1MU2NoZW1hLWluc3RhbmNlIiB4bWxuczp4c2Q9Imh0dHA6Ly93d3cudzMub3JnLzIwMDEvWE1MU2NoZW1hIiB4bWxucz0iaHR0cDovL3NjaGVtYXMubWljcm9zb2Z0LmNvbS9vbmVzdG9yZS9zZWN1cml0eS9ta21zL0xpY1JlcS92MSIgVmVyc2lvbj0iMiI+PExpY2Vuc2VQcm90b2NvbFZlcnNpb24+NTwvTGljZW5zZVByb3RvY29sVmVyc2lvbj48U2lnbmluZ0tleVZlcnNpb24+MTwvU2lnbmluZ0tleVZlcnNpb24+PENsaWVudFZlcnNpb24+MjwvQ2xpZW50VmVyc2lvbj48L0NsaWVudENoYWxsZW5nZT4=".into(),
        concurrency_mode:"Rude".into(),license_version:4,need_key:true,key_only:true,
        device_context:DeviceContext::default(),users:HashMap::from([(utils::generate_suid(), vec![LicenseUserIdentity {
            identity_type:"Msa".into(),identity_value:user_ticket,local_ticket_reference:puid.into(),
        }])]),
    }).map_err(|_|"signed-content-body")?;
    let legacy = reqwest_legacy::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "legacy-client")?;
    let mut signer = auth.request_signer();
    let signed = legacy
        .post("https://licensing.mp.microsoft.com/v7.0/licenses/content")
        .header("Authorization", authorization)
        .header("Content-Type", "application/json")
        .header("from", "XboxLicenseManager")
        .header(
            "User-Agent",
            "XboxLm-PC/Microsoft.GamingServices_32.107.4002.0_x64__8wekyb3d8bbwe",
        )
        .body(body)
        .sign(&mut signer, None)
        .await
        .map_err(|_| "signed-content-signature")?
        .build()
        .map_err(|_| "signed-content-request")?;
    if !["Signature", "Authorization", "Content-Type"]
        .iter()
        .all(|h| signed.headers().contains_key(*h))
    {
        return Err("signed-content-headers-missing");
    }
    let bytes = signed
        .body()
        .and_then(|b| b.as_bytes())
        .ok_or("signed-content-body-missing")?
        .to_vec();
    serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|_| "signed-content-invalid-json")?;
    println!(
        "PROBE outgoing-signature-present=true authorization-present=true content-type=application/json json-valid=true"
    );
    let mut request = client.post("https://licensing.mp.microsoft.com/v7.0/licenses/content");
    for (name, value) in signed.headers() {
        request = request.header(name.as_str(), value.as_bytes());
    }
    request = request.body(bytes);
    println!(
        "PROBE content-request-auth=xbox-xsts endpoint=existing-v7-pc body=existing-msa signature=xbl-es256"
    );
    let (_content, license) = probe_content_response::fetch(request)
        .await
        .map_err(|error| {
            eprintln!("PROBE signed-content-license=refused reason={error}");
            "signed-content-license"
        })?;
    save_issued_content(memory, license)
}
