//! Sondagem SÓ DE LEITURA da API de compras da Microsoft (pedidos e assinaturas), com o
//! token XSTS de `http://mp.microsoft.com/` (o relying party que a configuração de
//! endpoints do Xbox dá para `*.mp.microsoft.com` e `account.microsoft.com`).
//!
//! Só GET. Nada aqui cancela, muda ou pede reembolso. O token nunca é impresso.
use super::profile::xbox_session_for_role;
use std::process::ExitCode;
use std::time::Duration;
use xodus::tokens::TokenManager;

const AUDIENCE: &str = "http://mp.microsoft.com/";

const URLS: &[&str] = &[
    "https://purchase.mp.microsoft.com/v7.0/users/me/orders",
    "https://purchase.mp.microsoft.com/v8.0/users/me/orders",
    "https://purchase.mp.microsoft.com/v7.0/users/me/recurrences",
    "https://purchase.mp.microsoft.com/v8.0/users/me/recurrences",
    "https://purchase.mp.microsoft.com/v7.0/users/me/subscriptions",
    "https://account.microsoft.com/services/api/subscriptions",
    "https://account.microsoft.com/billing/api/orders",
];

/// Única escrita permitida: desligar a renovação automática de UMA assinatura (`autoRenew`),
/// com `COMMERCE_ALLOW_WRITE=1` e o corpo lido do arquivo `COMMERCE_PUT_BODY`.
pub async fn desligar_renovacao(tokens: &TokenManager, url: &str) -> ExitCode {
    let Some(corpo_path) = std::env::var_os("COMMERCE_PUT_BODY") else { eprintln!("falta COMMERCE_PUT_BODY"); return ExitCode::FAILURE };
    let mut corpo: serde_json::Value = match std::fs::read(&corpo_path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(v) => v,
        None => { eprintln!("corpo inválido"); return ExitCode::FAILURE }
    };
    if !url.starts_with("https://purchase.mp.microsoft.com/v8.0/users/me/recurrences/mdr:") || corpo["autoRenew"] != serde_json::json!(false) {
        eprintln!("recusado: só a renovação de uma assinatura, com autoRenew=false");
        return ExitCode::FAILURE;
    }
    let Ok((client, authorization, account, _)) = xbox_session_for_role(tokens, AUDIENCE, false).await else {
        eprintln!("sem sessão"); return ExitCode::FAILURE
    };
    println!("== PUT na conta {account}: {url}");
    let r = client.put(url).header("Authorization", &authorization).header("Content-Type", "application/json")
        .header("Accept", "application/json").header("x-xbl-contract-version", "1")
        .timeout(Duration::from_secs(25)).body(corpo.to_string()).send().await;
    match r {
        Ok(r) => {
            let status = r.status().as_u16();
            let texto = r.text().await.unwrap_or_default();
            println!("   {status}: {}", texto.chars().take(400).collect::<String>().replace('\n', " "));
            if status / 100 == 2 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => { println!("   erro: {e}"); ExitCode::FAILURE }
    }
}

pub async fn run(tokens: &TokenManager, extra: &[String]) -> ExitCode {
    let urls: Vec<String> = if extra.is_empty() { URLS.iter().map(|s| s.to_string()).collect() } else { extra.to_vec() };
    for license in [false, true] {
        let papel = if license { "licenca" } else { "jogador" };
        let (client, authorization, account, xuid) = match xbox_session_for_role(tokens, AUDIENCE, license).await {
            Ok(s) => s,
            Err(stage) => {
                println!("== conta {papel}: sem token para {AUDIENCE} ({stage})");
                continue;
            }
        };
        println!("== conta {papel}: {account} (xuid {})", xuid.as_deref().unwrap_or("?"));
        for url in &urls {
            // Defesa: só GET e OPTIONS (OPTIONS pergunta os métodos aceitos, não executa nada).
            let (metodo, url) = match url.strip_prefix("OPTIONS ") { Some(u) => (reqwest::Method::OPTIONS, u), None => (reqwest::Method::GET, url.as_str()) };
            let resposta = client
                .request(metodo.clone(), url)
                .header("Authorization", &authorization)
                .header("Accept", "application/json")
                .header("x-xbl-contract-version", "1")
                .timeout(Duration::from_secs(25))
                .send()
                .await;
            match resposta {
                Ok(r) => {
                    let status = r.status().as_u16();
                    let tipo = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    let local = ["location", "allow", "access-control-allow-methods"].iter()
                        .filter_map(|h| r.headers().get(*h).and_then(|v| v.to_str().ok()).map(|v| format!("{h}: {v}")))
                        .collect::<Vec<_>>().join(" | ");
                    let corpo = r.text().await.unwrap_or_default();
                    // `COMMERCE_PROBE_DIR`: o corpo inteiro vai para um arquivo (sem o token).
                    if let Some(dir) = std::env::var_os("COMMERCE_PROBE_DIR") {
                        let nome: String = url.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(120).collect();
                        let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{papel}-{nome}.json")), &corpo);
                    }
                    let trecho: String = corpo.chars().take(300).collect();
                    println!("-- GET {url}\n   {status} {tipo} {local}\n   {}", trecho.replace('\n', " "));
                }
                Err(e) => println!("-- GET {url}\n   erro: {}", if e.is_timeout() { "timeout".into() } else { e.to_string() }),
            }
        }
    }
    ExitCode::SUCCESS
}
