//! Console client for the running dashboard. It never owns or downloads into
//! the queue itself, so running it repeatedly cannot create a second writer.
#[path = "../download_cli.rs"]
mod download_cli;
#[path = "../queue.rs"]
mod queue;

use download_cli::Request;
use std::time::Duration;

const HELP: &str = "Vitrine CLI\n\
  vitrine_cli download <URI> --title <TITULO>\n\
  vitrine_cli download --source <URL_JSON> --match <TEXTO_UNICO>\n\
  vitrine_cli queue\n\n\
A Vitrine atualizada precisa estar aberta. A resposta é JSON; código 0 confirma\n\
que a fila gravou o pedido. Repetir o mesmo endereço usa o mesmo download.\n";

async fn command(args: &[String]) -> Result<serde_json::Value, String> {
    let request = match args.first().map(String::as_str) {
        Some("queue") if args.len() == 1 => Request::Queue,
        Some("download") => {
            let (mut uri, mut title, mut source, mut query) = (None, None, None, None);
            let mut args = args[1..].iter();
            while let Some(arg) = args.next() {
                let target = match arg.as_str() {
                    "--title" => &mut title,
                    "--source" => &mut source,
                    "--match" => &mut query,
                    s if !s.starts_with('-') && uri.is_none() => {
                        uri = Some(arg.clone());
                        continue;
                    }
                    _ => return Err(format!("Opção desconhecida ou repetida: {arg}")),
                };
                if target.is_some() {
                    return Err(format!("Opção repetida: {arg}"));
                }
                *target = Some(
                    args.next()
                        .ok_or_else(|| format!("Falta o valor de {arg}"))?
                        .clone(),
                );
            }
            match (uri, title, source, query) {
                (Some(uri), Some(title), None, None) => Request::Download { title, uri },
                (None, None, Some(source), Some(query)) => {
                    let url = reqwest::Url::parse(&source).map_err(|_| "URL de fonte inválida.")?;
                    if !matches!(url.scheme(), "http" | "https") {
                        return Err("A fonte precisa usar HTTP/HTTPS.".into());
                    }
                    let client = reqwest::Client::builder()
                        .timeout(Duration::from_secs(60))
                        .user_agent("Vitrine-CLI")
                        .build()
                        .map_err(|e| e.to_string())?;
                    let mut response = client
                        .get(url)
                        .send()
                        .await
                        .map_err(|e| format!("Não consultei a fonte: {e}"))?
                        .error_for_status()
                        .map_err(|e| format!("A fonte recusou a consulta: {e}"))?;
                    let mut bytes = Vec::new();
                    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
                        if bytes.len() + chunk.len() > 64 * 1024 * 1024 {
                            return Err("A fonte excedeu 64 MiB.".into());
                        }
                        bytes.extend_from_slice(&chunk);
                    }
                    download_cli::select_source(&bytes, &query)?
                }
                _ => {
                    return Err(
                        "Use URI com --title, ou --source com --match. Consulte --help.".into(),
                    )
                }
            }
        }
        _ => return Err("Comando inválido. Consulte --help.".into()),
    };
    let ticket = download_cli::submit(&download_cli::root()?, &request)?;
    ticket.wait(Duration::from_secs(15))
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h" | "help") {
        print!("{HELP}");
        return;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime CLI");
    let response = runtime
        .block_on(command(&args))
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}));
    println!("{}", serde_json::to_string(&response).unwrap());
    if response["ok"] != true {
        std::process::exit(1);
    }
}
