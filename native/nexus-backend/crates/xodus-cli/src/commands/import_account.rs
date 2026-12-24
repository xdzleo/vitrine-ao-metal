//! Vitrine: usa a conta de PC Windows que a Vitrine já tem, sem um segundo login.
//!
//! A Vitrine registra o dispositivo e guarda o STS do usuário pelo mesmo protocolo do
//! Xodus (a crate `msa-device` dela saiu daqui). Este comando recebe os dois no stdin,
//! em JSON (`{"device": Device, "user": {"username", "puid", "sts": LegacyToken}}`),
//! autentica esse mesmo dispositivo e guarda a conta como se o login tivesse sido feito
//! aqui. Nada vai para a tela nem para o log.

use std::collections::HashMap;
use std::io::Read;
use std::process::ExitCode;

use xodus::models::secrets::{Device, LegacyToken, Token, User};
use xodus::tokens::{AccountRole, PASSPORT_STS, TokenManager};

struct Conta {
    device: Device,
    username: String,
    puid: String,
    sts: LegacyToken,
}

fn conta(texto: &str) -> Option<Conta> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    Some(Conta {
        device: serde_json::from_value(v["device"].clone()).ok()?,
        username: v["user"]["username"].as_str()?.to_string(),
        puid: v["user"]["puid"].as_str()?.to_string(),
        sts: serde_json::from_value(v["user"]["sts"].clone()).ok()?,
    })
}

pub async fn run(client: &reqwest::Client, tokens: &TokenManager, so_jogador: bool, so_loja: bool) -> ExitCode {
    let mut entrada = String::new();
    if std::io::stdin().take(1024 * 1024).read_to_string(&mut entrada).is_err() {
        eprintln!("Could not read the account.");
        return ExitCode::FAILURE;
    }
    let Some(conta) = conta(&entrada) else {
        eprintln!("Invalid account.");
        return ExitCode::FAILURE;
    };
    if let Err(error) = tokens.save_device_license(&conta.device) {
        error.report();
        return ExitCode::FAILURE;
    }
    // O mesmo dispositivo, autenticado de novo: o STS do usuário está preso a ele.
    if let Err(error) = xodus::tokens::device::refresh_existing_device_credentials(client, tokens).await {
        error.report();
        return ExitCode::FAILURE;
    }
    let usuario = User { puid: conta.puid, username: conta.username };
    // O STS de cada conta está preso ao dispositivo que a registrou, e o cofre tem um só:
    // trocar de dispositivo quebraria as contas da loja já guardadas. A Vitrine registra
    // as contas Xbox seguintes no mesmo dispositivo; se ele mudou, recusa.
    if let Ok(atual) = tokens.get_device_license() {
        if atual.device_id != conta.device.device_id && tokens.saved_accounts().is_ok_and(|s| !s.is_empty()) {
            eprintln!("This account was registered on a different device than the saved Store accounts.");
            return ExitCode::FAILURE;
        }
    }
    let papeis: &[AccountRole] = if so_jogador {
        &[AccountRole::Xbox]
    } else if so_loja {
        // Só a loja, guardada no cofre: a biblioteca unificada junta todas as guardadas.
        if let Err(error) = tokens.enable_saved_accounts() {
            error.report();
            return ExitCode::FAILURE;
        }
        &[AccountRole::License]
    } else {
        &[AccountRole::License, AccountRole::Xbox]
    };
    for &papel in papeis {
        let tentativa = match tokens.begin_role_login(papel) {
            Ok((tentativa, _)) => tentativa,
            Err(error) => {
                error.report();
                return ExitCode::FAILURE;
            }
        };
        let tokens_do_usuario = HashMap::from([(PASSPORT_STS.to_string(), Token::Legacy(conta.sts.clone()))]);
        if let Err(error) = tokens.complete_role_login(&tentativa, usuario.clone(), tokens_do_usuario) {
            error.report();
            return ExitCode::FAILURE;
        }
    }
    println!("{}", serde_json::json!({ "stored": true }));
    ExitCode::SUCCESS
}
