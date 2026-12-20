//! O status do SEU perfil no Xbox, para o menu rápido: online ou não, e em que jogo a
//! conta aparece, do jeito que os amigos veem.
//!
//! DA API DO XBOX MESMO (`userpresence.xboxlive.com`, a presença da própria conta), pelo
//! `xodus-cli native-social presence` que o Tungsten já leva: a sessão e os tokens moram
//! lá, e daqui só sai o estado e o nome dos títulos. Lido quando o menu rápido abre e de
//! novo a cada `A_CADA` enquanto ele fica aberto; fechado, nada é pedido.

use std::os::windows::process::CommandExt;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Com o menu aberto, a cada quanto o status é lido de novo.
pub const A_CADA: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presenca {
    pub online: bool,
    /// "Jogando Forza Horizon 5 · PC", "Online", "Ausente", "Offline".
    pub frase: String,
}

type Retrato = Arc<Mutex<(u64, Option<Presenca>)>>;

pub struct Servico {
    pedir: mpsc::Sender<()>,
    retrato: Retrato,
}

impl Servico {
    pub fn start() -> Self {
        let (pedir, pedidos) = mpsc::channel::<()>();
        let retrato: Retrato = Arc::default();
        let r = retrato.clone();
        let _ = std::thread::Builder::new().name("vitrine-presenca-xbox".into()).spawn(move || {
            while pedidos.recv().is_ok() {
                // Vários pedidos acumulados viram uma leitura só.
                while pedidos.try_recv().is_ok() {}
                let lida = ler_da_api();
                let mut g = r.lock().unwrap_or_else(|e| e.into_inner());
                g.1 = lida;
                g.0 += 1;
                drop(g);
                crate::wake::notify();
            }
        });
        Self { pedir, retrato }
    }

    pub fn pedir(&self) {
        let _ = self.pedir.send(());
    }

    /// `Some` quando chegou leitura nova: `None` dentro dele é "sem conta Xbox, ou o
    /// Xbox não respondeu" (o cartão some).
    pub fn poll(&self, visto: &mut u64) -> Option<Option<Presenca>> {
        let g = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        if g.0 == *visto {
            return None;
        }
        *visto = g.0;
        Some(g.1.clone())
    }
}

fn ler_da_api() -> Option<Presenca> {
    let cli = crate::xbox_loja::ferramenta()?;
    let mut filho = std::process::Command::new(cli)
        .args(["native-social", "presence"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    /* A SAÍDA É LIDA ENQUANTO ELE RODA, numa thread: esperar ele sair sem ler deixava o
     * cano encher (4 KB) com uma resposta maior, ele parava na escrita e só morria pelo
     * prazo, sem status nenhum. */
    let mut cano = filho.stdout.take()?;
    let leitor = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut cano, &mut s);
        s
    });
    // Sem resposta em 20 s (rede caída), desiste: a próxima abertura do menu tenta de novo.
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if inicio.elapsed() < Duration::from_secs(20) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = filho.kill();
                let _ = filho.wait();
                return None;
            }
        }
    }
    let saida = leitor.join().ok()?;
    let json = saida.lines().rev().find_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok())?;
    traduzir(&json)
}

/// O aparelho como a pessoa fala.
fn aparelho(tipo: &str) -> &'static str {
    match tipo {
        "WindowsOneCore" | "Win32" | "PC" | "Windows" => "PC",
        "Scarlett" | "XboxOne" | "Durango" | "Xbox360" | "XboxSeries" => "Xbox",
        "iOS" | "Android" => "celular",
        "Web" => "navegador",
        _ => "",
    }
}

/// O que a API respondeu, em uma frase. Pura, para testar.
pub fn traduzir(json: &serde_json::Value) -> Option<Presenca> {
    let item = json["items"].get(0)?;
    let estado = item["state"].as_str().unwrap_or("");
    // O jogo: o título em tela cheia e ativo; não o menu do Xbox nem o app dele.
    let generico = |n: &str| matches!(n, "Home" | "Xbox App" | "Xbox" | "Online" | "Xbox app" | "Microsoft Store");
    let titulos = item["titles"].as_array().cloned().unwrap_or_default();
    let jogo = titulos.iter()
        .filter(|t| t["title"].as_str().is_some_and(|n| !n.is_empty() && !generico(n)))
        .max_by_key(|t| (t["placement"].as_str() == Some("Full"), t["state"].as_str() == Some("Active")));
    let frase = match (estado, jogo) {
        ("Online" | "Away", Some(t)) => {
            let nome = t["title"].as_str().unwrap_or("");
            match aparelho(t["device"].as_str().unwrap_or("")) {
                "" => format!("Jogando {nome}"),
                onde => format!("Jogando {nome} · {onde}"),
            }
        }
        ("Online", None) => "Online".into(),
        ("Away", None) => "Ausente".into(),
        ("Offline", _) => "Offline".into(),
        _ => return None,
    };
    Some(Presenca { online: matches!(estado, "Online" | "Away"), frase })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_status_do_xbox_vira_uma_frase() {
        let p = |v: serde_json::Value| traduzir(&serde_json::json!({ "kind": "presence", "items": [v] }));
        // Resposta real desta conta, 13/11/2026.
        assert_eq!(p(serde_json::json!({ "state": "Offline", "titles": [] })), Some(Presenca { online: false, frase: "Offline".into() }));
        assert_eq!(p(serde_json::json!({ "state": "Online", "titles": [
            { "device": "WindowsOneCore", "title": "Home", "state": "Active", "placement": "Background" },
            { "device": "WindowsOneCore", "title": "Forza Horizon 5", "state": "Active", "placement": "Full" }] })).unwrap().frase,
            "Jogando Forza Horizon 5 · PC");
        assert_eq!(p(serde_json::json!({ "state": "Online", "titles": [{ "device": "Scarlett", "title": "Home", "placement": "Full" }] })).unwrap().frase, "Online");
        assert_eq!(p(serde_json::json!({ "state": "Away", "titles": [] })).unwrap(), Presenca { online: true, frase: "Ausente".into() });
        assert_eq!(traduzir(&serde_json::json!({ "items": [] })), None);
    }
}
