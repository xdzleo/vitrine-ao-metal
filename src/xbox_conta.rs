//! A conta Xbox guardada: login Microsoft uma vez, e a sessão se renova sozinha.
//!
//! O DEFEITO QUE ISTO RESOLVE: a Vitrine entrava raspando o token da memória do app Xbox
//! aberto. Sem o app aberto não entrava, e o token do Xbox Live (XSTS) vence em cerca de
//! dezesseis horas sem ter como ser renovado: o perfil "deslogava" sozinho.
//!
//! O CAMINHO É O DO XODUS NEXUS e do próprio app Xbox de Windows: login Microsoft com o
//! client_id do app Xbox de PC (`000000004424da1f`), e o token do Xbox Live sai do fluxo
//! SISU a partir do token Microsoft. O que fica guardado é o refresh token da Microsoft,
//! criptografado pelo Windows (DPAPI, só este usuário nesta máquina abre). Com ele a
//! Vitrine refaz o token do Xbox quantas vezes precisar, sem pedir login de novo.
//!
//! O LOGIN É PELO CÓDIGO DE DISPOSITIVO, como num console: a tela mostra
//! `microsoft.com/link` e um código, e dá para entrar pelo celular, sem teclado na TV.

use std::path::PathBuf;

use xau_core::oauth::{consts, AuthSession, DeviceCodeFlow, DeviceCodeResponse, XboxSignedClient};

/// `%LOCALAPPDATA%\Vitrine\xbox-conta.bin`.
fn caminho() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Vitrine").join("xbox-conta.bin"))
}

/// Há uma conta guardada para entrar sem pedir nada?
pub fn tem_conta() -> bool {
    caminho().is_some_and(|p| p.exists())
}

/// O token do Xbox Live (`XBL3.0 x=…;…`) a partir do token Microsoft, pelo SISU.
async fn xauth_de(access_token: &str) -> Result<String, xau_core::Error> {
    let client = XboxSignedClient::new()?;
    let (xauth, _) = client.acquire_xauth(access_token, consts::XBOX_LIVE_RELYING_PARTY).await?;
    Ok(xauth)
}

/// Com a conta guardada: troca o refresh token por um token novo e refaz o do Xbox.
/// `None` quando não há conta guardada.
pub async fn renovar() -> Result<Option<String>, xau_core::Error> {
    let Some(caminho) = caminho() else { return Ok(None) };
    let Some(guardada) = AuthSession::load_from(&caminho)? else { return Ok(None) };
    let Some(refresh) = guardada.refresh_token.clone().filter(|r| !r.is_empty()) else { return Ok(None) };
    let token = DeviceCodeFlow::xbox_app_pc()?.refresh(&refresh).await?;
    let mut nova = AuthSession::from_oauth(&token);
    // A Microsoft costuma girar o refresh token; quando não manda outro, o velho vale.
    if nova.refresh_token.is_none() {
        nova.refresh_token = Some(refresh);
    }
    let xauth = xauth_de(&token.access_token).await?;
    nova.xauth = Some(xauth.clone());
    nova.save_to(&caminho)?;
    Ok(Some(xauth))
}

/// Esquece a conta guardada.
pub fn sair() {
    if let Some(caminho) = caminho() {
        let _ = std::fs::remove_file(caminho);
    }
}

#[cfg(test)]
mod presenca {
    /// A presença do Xbox aceita o token do login por código? Lê a conta guardada sem
    /// regravá-la, gera um token, manda uma presença e a encerra.
    #[test]
    #[ignore = "usa a conta guardada e fala com o Xbox"]
    fn a_presenca_aceita_o_login_por_codigo() {
        // MOSTRA UM JOGO NO PERFIL DE VERDADE, para os amigos: só com este pedido explícito.
        assert!(std::env::var_os("VITRINE_PRESENCA_AO_VIVO").is_some(), "este teste aparece no perfil; ligue VITRINE_PRESENCA_AO_VIVO");
        use xau_core::oauth::{consts, AuthSession, DeviceCodeFlow, XboxSignedClient};
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let caminho = super::caminho().unwrap();
            let guardada = AuthSession::load_from(&caminho).unwrap().expect("sem conta guardada");
            let token = DeviceCodeFlow::xbox_app_pc().unwrap().refresh(guardada.refresh_token.as_deref().unwrap()).await.unwrap();
            let (xauth, _) = XboxSignedClient::new().unwrap().acquire_xauth(&token.access_token, consts::XBOX_LIVE_RELYING_PARTY).await.unwrap();
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let xuid = perfil.xuid.unwrap();
            let client = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
            // Um jogo do próprio histórico da conta, e não um título qualquer.
            let lista = client.get_games_list(&xuid).await.unwrap();
            let titulo = lista.titles.iter().find_map(|t| t.title_id.clone().zip(t.name.clone())).expect("historico vazio");
            let r = client.send_heartbeat(&xuid, &titulo.0).await;
            println!("login por codigo, {} ({}): {:?}", titulo.1, titulo.0, r.as_ref().map(|_| "aceito").map_err(|e| e.to_string()));
            let _ = client.stop_heartbeat(&xuid).await;
            // Para comparar: o token do app Xbox aberto, o jeito antigo da Vitrine.
            if let Ok(candidatos) = xau_core::memory::extract_all_candidates_off_runtime(false).await {
                let tokens = candidatos.into_iter().map(|c| c.token);
                if let Ok(Some((xauth, perfil))) = xau_core::xbox::validate::validate_candidates(tokens, 12).await {
                    let xuid = perfil.xuid.unwrap_or_default();
                    let antigo = xau_core::xbox::XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap();
                    let r = antigo.send_heartbeat(&xuid, &titulo.0).await;
                    println!("token do app Xbox, mesmo jogo: {:?}", r.as_ref().map(|_| "aceito").map_err(|e| e.to_string()));
                    let _ = antigo.stop_heartbeat(&xuid).await;
                } else {
                    println!("token do app Xbox: nenhum valido (app fechado?)");
                }
            }
        });
    }
}
