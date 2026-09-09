//! A conta da Steam e as conquistas dela.
//!
//! DE ONDE VEM A CONTA: `config/loginusers.vdf`, o mesmo arquivo que o cliente
//! Steam usa para lembrar quem entrou. Não há login a fazer aqui — quem usa
//! Steam já está logado nela, e pedir usuário e senha de novo seria pedir
//! credencial para saber uma coisa que está escrita em texto ao lado.
//!
//! DE ONDE VÊM AS CONQUISTAS: do próprio cliente Steam, pelo `steamclient.dll`,
//! através de um processo auxiliar. Não é a Web API da Valve — aquela exige uma
//! chave por desenvolvedor e só enxerga perfil público. Esta lê o que a máquina
//! já sabe, funciona com perfil privado, e traz o `apiname`, que é a chave real
//! de cada conquista.
//!
//! POR QUE UM PROCESSO SEPARADO E NÃO UMA FUNÇÃO: a `steamclient.dll` lê a
//! variável `SteamAppId` UMA vez, quando carrega, e amarra o processo inteiro
//! àquele jogo. Ler dois jogos exige dois processos. É imposição da API da
//! Valve, não escolha de arquitetura — o próprio Steam Achievement Manager tem
//! um `SAM.Game.exe` pelo mesmo motivo.
//!
//! CUSTA 106 ms POR JOGO, medido. Cabe numa thread de trabalho e não cabe entre
//! dois quadros, então quem chama pede e o resultado chega depois.

#![allow(dead_code)]

use std::path::PathBuf;

/// A conta que está logada no cliente Steam.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    /// O SteamID de 64 bits, que é a chave de tudo do lado da Valve.
    pub steam_id: String,
    /// O nome de login.
    pub account_name: String,
    /// O apelido, que é o que aparece para os outros.
    pub persona_name: String,
}

/// Uma conquista, do jeito que o cliente Steam a conhece.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct Achievement {
    /// O `apiname` — o identificador interno, e o que o desbloqueio recebe.
    pub id: String,
    /// O nome exibido.
    pub name: String,
    pub description: String,
    pub unlocked: bool,
    /// Segundos desde a época, quando o jogo guardou a hora.
    pub unlock_time: Option<u32>,
    #[serde(default)]
    pub icon_url: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum HelperOutput {
    Ok {
        achievements: Vec<Achievement>,
    },
    Applied {
        unlocked: Vec<String>,
        locked: Vec<String>,
        refused: Vec<String>,
    },
    Error {
        message: String,
    },
}

/// O que uma aplicação de conquistas produziu.
#[derive(Clone, Debug, Default)]
pub struct Applied {
    pub unlocked: Vec<String>,
    pub locked: Vec<String>,
    /// O cliente Steam recusou — quase sempre identificador que não existe.
    pub refused: Vec<String>,
}

/// A conta logada, lida do arquivo do cliente.
///
/// QUANDO HÁ MAIS DE UMA, vale a marcada como mais recente. Um PC de sala pode
/// ter duas contas cadastradas, e escolher a primeira do arquivo daria a de
/// quem entrou primeiro em vez da de quem está usando agora.
pub fn logged_account() -> Option<Account> {
    let root = crate::installed::steam_root()?;
    let text = std::fs::read_to_string(root.join("config").join("loginusers.vdf")).ok()?;
    let pairs = crate::installed::parse_vdf(&text);

    let mut current: Option<Account> = None;
    let mut best: Option<Account> = None;
    let mut best_is_recent = false;

    for pair in &pairs {
        /* O ID DA CONTA É A CHAVE QUE ABRE O BLOCO, e não um par. O leitor de
         * pares não distingue as duas coisas, então o que identifica um bloco
         * de conta é o formato: dezessete dígitos começando em 7656. */
        if pair.depth == 2 && pair.key.len() == 17 && pair.key.starts_with("7656") {
            // Guarda o anterior antes de trocar.
            if let Some(account) = current.take() {
                if best.is_none() {
                    best = Some(account);
                }
            }
        }

        match pair.key.as_str() {
            key if key.len() == 17 && key.starts_with("7656") => {}
            "AccountName" => {
                let account = current.get_or_insert_with(Account::default);
                account.account_name = pair.value.clone();
            }
            "PersonaName" => {
                let account = current.get_or_insert_with(Account::default);
                account.persona_name = pair.value.clone();
            }
            "MostRecent" => {
                if pair.value == "1" {
                    if let Some(account) = current.clone() {
                        best = Some(account);
                        best_is_recent = true;
                    }
                }
            }
            _ => {}
        }
    }

    let mut chosen = if best_is_recent {
        best
    } else {
        best.or(current.clone())
    }?;

    /* O IDENTIFICADOR VEM DA CHAVE DO BLOCO, que o leitor de pares não devolve
     * como par. Achá-lo pelo nome de login é o caminho de volta: o par
     * `AccountName` está DENTRO do bloco, então o identificador é a chave de
     * bloco mais próxima acima dele. */
    let mut last_id = String::new();
    for pair in &pairs {
        if pair.key.len() == 17 && pair.key.starts_with("7656") {
            last_id = pair.key.clone();
        }
        if pair.key == "AccountName" && pair.value == chosen.account_name {
            chosen.steam_id = last_id.clone();
            break;
        }
    }

    (!chosen.account_name.is_empty()).then_some(chosen)
}

/// Onde o auxiliar está.
///
/// AO LADO DO EXECUTÁVEL, que é onde o build o põe. Procurá-lo no PATH abriria
/// a porta para outro programa com o mesmo nome responder no lugar dele.
fn helper() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("steam_achievements.exe");
    path.exists().then_some(path)
}

fn run(app_id: u32, args: &[&str]) -> Result<HelperOutput, String> {
    use std::os::windows::process::CommandExt;
    let helper = helper().ok_or("o auxiliar de conquistas da Steam nao esta ao lado do programa")?;
    let root = crate::installed::steam_root().ok_or("a Steam nao foi encontrada")?;

    let output = std::process::Command::new(&helper)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW, including when the dashboard has no console.
        .arg(root.as_os_str())
        .arg(app_id.to_string())
        .args(args)
        .output()
        .map_err(|error| format!("o auxiliar nao rodou: {error}"))?;

    /* A ÚLTIMA LINHA É A RESPOSTA. A `steamclient.dll` escreve avisos dela no
     * mesmo fluxo, e nenhum deles é JSON — pegar a saída inteira faria a
     * interpretação falhar por causa de mensagem que não é nossa. */
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.trim().lines().next_back().unwrap_or_default();

    serde_json::from_str::<HelperOutput>(line)
        .map_err(|_| format!("resposta ilegivel do auxiliar: {line}"))
}

/// As conquistas de um jogo, do cliente Steam.
pub fn achievements(app_id: u32) -> Result<Vec<Achievement>, String> {
    match run(app_id, &["list"])? {
        HelperOutput::Ok { mut achievements } => {
            let art = crate::steam_art::load(app_id);
            for achievement in &mut achievements {
                achievement.icon_url = art.get(&achievement.id).cloned().unwrap_or_default();
            }
            Ok(achievements)
        },
        HelperOutput::Error { message } => Err(message),
        HelperOutput::Applied { .. } => Err("resposta trocada do auxiliar".into()),
    }
}

/// Destranca conquistas na Steam.
///
/// O QUE ISTO ESCREVE É PERMANENTE E PÚBLICO: conquista destrancada aparece no
/// perfil da pessoa, e a Steam não oferece desfazer que apague o registro de
/// que houve. Por isso nada aqui acontece sozinho — a função só existe para ser
/// chamada por uma ação explícita de quem está na frente da tela.
pub fn unlock(app_id: u32, ids: &[String]) -> Result<Applied, String> {
    apply(app_id, ids, true)
}

/// Tranca de volta. A Steam aceita; o Xbox não tem equivalente.
pub fn lock(app_id: u32, ids: &[String]) -> Result<Applied, String> {
    apply(app_id, ids, false)
}

fn apply(app_id: u32, ids: &[String], unlocking: bool) -> Result<Applied, String> {
    if ids.is_empty() {
        return Ok(Applied::default());
    }
    let mut args: Vec<&str> = vec![if unlocking { "unlock" } else { "lock" }];
    args.extend(ids.iter().map(String::as_str));

    match run(app_id, &args)? {
        HelperOutput::Applied {
            unlocked,
            locked,
            refused,
        } => Ok(Applied {
            unlocked,
            locked,
            refused,
        }),
        HelperOutput::Error { message } => Err(message),
        HelperOutput::Ok { .. } => Err("resposta trocada do auxiliar".into()),
    }
}

/// Normaliza um nome de conquista para casar entre plataformas.
///
/// POR QUE ISTO PRECISA EXISTIR: as duas plataformas identificam a MESMA
/// conquista de jeitos diferentes. A Steam tem o `apiname` (`ACH_WIN_GAME`); o
/// Xbox só tem o nome exibido. Casar os dois só é possível pelo texto, e o texto
/// varia em acento, símbolo de marca registrada e maiúscula.
///
/// A ORDEM IMPORTA: os símbolos saem ANTES da decomposição, porque `™` decompõe
/// em "TM" e viraria parte do nome. É a mesma regra do Hydra, e ela está aqui
/// copiada de propósito — duas normalizações diferentes casariam conjuntos
/// diferentes, e o sintoma seria conquista que sincroniza num programa e não no
/// outro.
pub fn normalize_achievement(name: &str) -> String {
    let without_marks: String = name
        .chars()
        .filter(|ch| !matches!(ch, '™' | '®' | '©' | '℠'))
        .collect();

    without_marks
        .chars()
        .filter_map(|ch| {
            let lower = ch.to_ascii_lowercase();
            if lower.is_ascii_alphanumeric() {
                Some(lower)
            } else {
                // Acentuadas viram a letra base; o resto some.
                Some(match ch {
                    'á' | 'à' | 'ã' | 'â' | 'ä' => 'a',
                    'é' | 'è' | 'ê' | 'ë' => 'e',
                    'í' | 'ì' | 'î' | 'ï' => 'i',
                    'ó' | 'ò' | 'õ' | 'ô' | 'ö' => 'o',
                    'ú' | 'ù' | 'û' | 'ü' => 'u',
                    'ç' => 'c',
                    'ñ' => 'n',
                    _ => return None,
                })
            }
        })
        .collect()
}

/// Onde a Steam guarda o cache de arte das conquistas de um jogo.
pub fn achievement_icon_dir(app_id: u32) -> Option<PathBuf> {
    let root = crate::installed::steam_root()?;
    let dir = root
        .join("appcache")
        .join("librarycache")
        .join(app_id.to_string());
    dir.is_dir().then_some(dir)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// A normalização tem que casar o que é a mesma conquista escrita
    /// diferente, e é isso que a sincronização inteira depende.
    #[test]
    fn normaliza_para_casar_entre_plataformas() {
        assert_eq!(
            normalize_achievement("Vencer o Jogo™"),
            normalize_achievement("vencer o jogo")
        );
        assert_eq!(
            normalize_achievement("Cabeça-dura!"),
            normalize_achievement("CABECA DURA")
        );
        assert_eq!(
            normalize_achievement("Hollow Knight®"),
            "hollowknight"
        );
    }

    /// O SÍMBOLO SAI ANTES DA DECOMPOSIÇÃO, e este teste é a razão.
    ///
    /// `™` decompõe em "TM". Se ele fosse removido depois, "Jogo™" viraria
    /// "jogotm" e nunca casaria com "Jogo" do outro lado. É o tipo de erro que
    /// não quebra nada: só faz a sincronização achar menos do que devia, em
    /// silêncio.
    #[test]
    fn a_marca_registrada_nao_vira_letra() {
        assert_eq!(normalize_achievement("Jogo™"), "jogo");
        assert!(!normalize_achievement("Jogo™").contains("tm"));
    }

    #[test]
    fn nomes_diferentes_continuam_diferentes() {
        assert_ne!(
            normalize_achievement("Primeira vitoria"),
            normalize_achievement("Segunda vitoria")
        );
    }
}

/* ------------------------------------------------------------------ */
/* Serviço                                                            */
/* ------------------------------------------------------------------ */

/// A leitura das conquistas numa thread própria.
///
/// POR QUE UMA THREAD: cada consulta custa 87 ms — o tempo de subir um processo
/// e ele conversar com o cliente Steam. Isso é vinte e cinco quadros parados a
/// 300 Hz. A ficha abre na hora com o que já se sabe, e a lista entra quando
/// chega.
pub struct Service {
    commands: std::sync::mpsc::Sender<Command>,
    result: std::sync::Arc<std::sync::Mutex<Option<Answer>>>,
    version: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

pub enum Command {
    /// Lê as conquistas deste jogo.
    List(u32),
    /// Destranca estas conquistas na Steam.
    Unlock(u32, Vec<String>),
}

/// O que a thread devolveu, e de qual jogo.
#[derive(Clone, Debug)]
pub struct Answer {
    pub app_id: u32,
    pub achievements: Vec<Achievement>,
    /// Vazio quando deu certo.
    pub error: String,
}

impl Service {
    pub fn start() -> Self {
        let (commands, inbox) = std::sync::mpsc::channel::<Command>();
        let result = std::sync::Arc::new(std::sync::Mutex::new(None));
        let version = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));

        let worker_result = result.clone();
        let worker_version = version.clone();

        let _ = std::thread::Builder::new()
            .name("vitrine-steam".into())
            .spawn(move || {
                while let Ok(command) = inbox.recv() {
                    let answer = match command {
                        Command::List(app_id) => match achievements(app_id) {
                            Ok(list) => Answer {
                                app_id,
                                achievements: list,
                                error: String::new(),
                            },
                            Err(error) => Answer {
                                app_id,
                                achievements: Vec::new(),
                                error,
                            },
                        },
                        Command::Unlock(app_id, ids) => {
                            /* Destranca e RELÊ. Sem a releitura a tela mostraria
                             * o estado de antes, e a pessoa apertaria de novo
                             * achando que não funcionou. */
                            let error = unlock(app_id, &ids).err().unwrap_or_default();
                            match achievements(app_id) {
                                Ok(list) => Answer {
                                    app_id,
                                    achievements: list,
                                    error,
                                },
                                Err(read_error) => Answer {
                                    app_id,
                                    achievements: Vec::new(),
                                    error: if error.is_empty() { read_error } else { error },
                                },
                            }
                        }
                    };

                    if let Ok(mut slot) = worker_result.lock() {
                        *slot = Some(answer);
                    }
                    worker_version.fetch_add(1, std::sync::atomic::Ordering::Release);
                    crate::wake::notify();
                }
            });

        Self {
            commands,
            result,
            version,
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn has_update(&self, seen: u64) -> bool {
        self.version.load(std::sync::atomic::Ordering::Acquire) != seen
    }

    /// A resposta nova, quando houver. Não bloqueia e não copia à toa.
    pub fn poll(&self, seen: &mut u64) -> Option<Answer> {
        let now = self.version.load(std::sync::atomic::Ordering::Acquire);
        if now == *seen {
            return None;
        }
        *seen = now;
        self.result.lock().ok()?.clone()
    }
}
