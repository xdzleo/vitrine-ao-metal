#[cfg(unix)]
use std::fs::Permissions;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

#[cfg(unix)]
use tokio::net::UnixListener;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use xodus::tokens::TokenManager;

mod connection;
mod account_metadata;
mod simple_context;
mod store_license;
mod store_updates;
mod utils;

const XML_MAGIC: u32 = 0x58445358;
const PROTO_MAGIC: u32 = 0x58445350;

#[tokio::main]
async fn main() {
    let filter = tracing_subscriber::EnvFilter::from_env("XODUS_LOG");
    let registry =
        tracing_subscriber::registry().with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr).with_filter(filter));

    #[cfg(feature = "tokio_console")]
    {
        use tracing::level_filters::LevelFilter;
        use tracing_subscriber::filter::Targets;

        let console_filter = Targets::new()
            .with_target("tokio", LevelFilter::TRACE)
            .with_target("runtime", LevelFilter::TRACE);
        let console_layer = console_subscriber::spawn().with_filter(console_filter);
        registry.with(console_layer).init();
    }
    #[cfg(not(feature = "tokio_console"))]
    {
        registry.init();
    }

    if let Err(error) = xodus::secrets::init_secrets() {
        xodus::tokens::store::TokenStoreError::from(error).report();
        std::process::exit(1);
    }
    let tokens = Arc::new(TokenManager::with_keychain_and_memory());
    if let Err(error) =
        xodus::tokens::device::ensure_device_credentials(&reqwest::Client::new(), &tokens).await
    {
        error.report();
        std::process::exit(1);
    }
    let xodus::models::secrets::Token::Legacy(device_token) = (match tokens.get_device_sts_token() {
        Ok(token) => token,
        Err(error) => {
            error.report();
            std::process::exit(1);
        }
    }) else {
        xodus::tokens::store::TokenStoreError::DeviceAuthentication.report();
        std::process::exit(1);
    };

    let context = simple_context::SimpleContext::new(device_token, tokens);
    let cancellation = CancellationToken::new();
    let trigger = cancellation.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c()
            .await
            .expect("Failure to handle ctrl_c");
        trigger.cancel();
    });
    #[cfg(windows)]
    {
        let mut args = std::env::args_os().skip(1);
        let jogo = (args.next().as_deref() == Some(std::ffi::OsStr::new("--jogar"))).then(|| args.next()).flatten();
        ponte_tcp(context, cancellation, jogo.map(std::path::PathBuf::from)).await;
    }
    #[cfg(unix)]
    {
        let runtime_dir = utils::get_runtime_dir();
        let socket_path = format!("{runtime_dir}/xodus.sock");
        let listener = UnixListener::bind(&socket_path).expect("Unable to bind to socket");
        let mode = 0o600;
        let perms = Permissions::from_mode(mode);
        _ = tokio::fs::set_permissions(&socket_path, perms).await;
        loop {
            let accept = tokio::select! {
                r = listener.accept() => r,
                _ = cancellation.cancelled() => break,
            }
            .expect("Failed to accept");

            let token = cancellation.clone();
            let context = context.clone();
            tokio::spawn(async move {
                connection::router::route(accept.0, token, context).await
            });
        }
        _ = tokio::fs::remove_file(socket_path).await;
    }
}

/// Vitrine: no Windows o serviço ouve em 127.0.0.1, numa porta livre, e só atende quem
/// mandar primeiro a chave de 64 caracteres. Porta e chave saem numa linha JSON no
/// stdout (`{"port":..,"key":..}`); quem abre o jogo as passa como `XODUS_BRIDGE_PORT` e
/// `XODUS_BRIDGE_KEY`, que é como o `xgameruntime.dll` do Nexus se conecta.
///
/// Com `--jogar <exe>` o próprio serviço abre o jogo com as duas variáveis, imprime
/// `{"pid":..}` do jogo e sai com o código dele quando ele fecha: quem abriu acompanha o
/// jogo, e o serviço nunca fica sobrando.
#[cfg(windows)]
async fn ponte_tcp(context: simple_context::SimpleContext, cancellation: CancellationToken, jogo: Option<std::path::PathBuf>) {
    use tokio::io::AsyncReadExt;
    let mut bytes = [0u8; 32];
    let ok = unsafe {
        windows_sys::Win32::Security::Cryptography::BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            windows_sys::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if ok != 0 {
        eprintln!("could not create the bridge key");
        std::process::exit(1);
    }
    let chave: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("Unable to bind the bridge");
    let porta = listener.local_addr().expect("bridge address").port();
    if let Some(exe) = jogo {
        let mut comando = tokio::process::Command::new(&exe);
        if let Some(pasta) = exe.parent() {
            comando.current_dir(pasta);
        }
        comando.env("XODUS_BRIDGE_PORT", porta.to_string()).env("XODUS_BRIDGE_KEY", &chave);
        let mut filho = match comando.spawn() {
            Ok(filho) => filho,
            Err(error) => {
                eprintln!("could not start the game: {error}");
                std::process::exit(1);
            }
        };
        // Quem abriu acompanha o JOGO, não este processo: o PID dele numa linha.
        println!("{}", serde_json::json!({ "pid": filho.id() }));
        tokio::spawn(async move {
            let codigo = filho.wait().await.ok().and_then(|s| s.code()).unwrap_or(1);
            std::process::exit(codigo);
        });
    } else {
        println!("{}", serde_json::json!({ "port": porta, "key": chave }));
    }
    let chave = Arc::new(chave.into_bytes());
    loop {
        let accept = tokio::select! {
            r = listener.accept() => r,
            _ = cancellation.cancelled() => break,
        };
        let Ok((mut socket, _)) = accept else { continue };
        let token = cancellation.clone();
        let context = context.clone();
        let chave = chave.clone();
        tokio::spawn(async move {
            let mut recebida = [0u8; 64];
            let lida = tokio::time::timeout(std::time::Duration::from_secs(5), socket.read_exact(&mut recebida)).await;
            let confere = recebida.iter().zip(chave.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;
            if matches!(lida, Ok(Ok(_))) && confere {
                connection::router::route(socket, token, context).await
            }
        });
    }
}
