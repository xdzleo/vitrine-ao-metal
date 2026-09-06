//! A conta do Xbox: entrar, listar os títulos, ler tempo jogado e conquistas.
//!
//! POR QUE FORA DO LAÇO: cada uma dessas operações é uma ida à rede, e a mais
//! pesada — a varredura de conquistas do perfil inteiro — traz dezenas de
//! megabytes de JSON. Nada disso pode acontecer entre dois quadros. Então tudo
//! roda numa thread própria, e o laço de desenho só olha para um retrato
//! pronto.
//!
//! POR QUE UM CONTADOR DE VERSÃO: o laço precisa saber se algo mudou sem pegar
//! trava nenhuma no caso comum, que é "nada mudou". Ler um inteiro atômico
//! custa nada; a trava só é tomada no quadro em que o número mudou, e isso
//! acontece meia dúzia de vezes na vida do programa.
//!
//! A lógica Xbox em si não é reescrita aqui: vem do `xau-core`, que já resolve
//! o login por varredura de memória, o cache de identificadores de serviço e a
//! varredura densa de conquistas. Este arquivo é só a ponte para a interface.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::mpsc;

use xau_core::xbox::client::XboxClientOptions;
use xau_core::xbox::{validate, XboxClient};

/// Um título da conta, já reduzido ao que a tela mostra.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub title_id: u64,
    pub name: String,
    pub minutes: u32,
    pub unlocked: u16,
    pub total: u16,
    /// Endereço da arte de capa. Vazio quando o título não tem.
    ///
    /// É também a CHAVE do cache: quando a Microsoft troca a arte de um jogo, o
    /// endereço muda, e o cache se invalida sozinho sem precisar de versão nem
    /// de data de validade.
    pub cover_url: String,
}

/// O que a interface sabe sobre a conta neste instante.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub gamertag: Option<String>,
    pub connecting: bool,
    /// Uma frase curta para a faixa de estado. Vazia quando não há o que dizer.
    pub status: String,
    pub games: Vec<Entry>,
}

pub enum Command {
    /// Entra pela varredura de memória do aplicativo Xbox aberto.
    Connect,
    /// Recarrega títulos, tempo jogado e conquistas da conta já conectada.
    Refresh,
}

struct Shared {
    version: AtomicU64,
    snapshot: Mutex<Snapshot>,
}

impl Shared {
    fn publish(&self, mutate: impl FnOnce(&mut Snapshot)) {
        {
            let mut guard = self
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mutate(&mut guard);
        }
        self.version.fetch_add(1, Ordering::Release);
    }
}

pub struct Service {
    commands: mpsc::UnboundedSender<Command>,
    shared: Arc<Shared>,
}

impl Service {
    /// Sobe a thread de trabalho. Não fala com o Xbox até receber um comando.
    pub fn start() -> Self {
        let (commands, mut inbox) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            version: AtomicU64::new(0),
            snapshot: Mutex::new(Snapshot::default()),
        });

        let worker = shared.clone();
        std::thread::Builder::new()
            .name("vitrine-xbox".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    // Duas já cobrem: a varredura é limitada pela rede, não por
                    // processador, e cada thread a mais só disputa cache com o
                    // desenho.
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        worker.publish(|s| s.status = format!("sem runtime: {error}"));
                        return;
                    }
                };

                runtime.block_on(async move {
                    let mut session: Option<Session> = None;
                    while let Some(command) = inbox.recv().await {
                        match command {
                            Command::Connect => {
                                worker.publish(|s| {
                                    s.connecting = true;
                                    s.status = "procurando o app do Xbox".into();
                                });
                                match connect(&worker).await {
                                    Ok(new) => {
                                        load(&worker, &new).await;
                                        session = Some(new);
                                    }
                                    Err(error) => worker.publish(|s| {
                                        s.connecting = false;
                                        s.status = short(&error);
                                    }),
                                }
                            }
                            Command::Refresh => {
                                if let Some(session) = session.as_ref() {
                                    worker.publish(|s| s.connecting = true);
                                    load(&worker, session).await;
                                }
                            }
                        }
                    }
                });
            })
            .expect("não consegui criar a thread do Xbox");

        Self { commands, shared }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Devolve o retrato só quando ele mudou desde a última chamada. No caso
    /// comum é uma leitura atômica e nada mais.
    pub fn poll(&self, seen: &mut u64) -> Option<Snapshot> {
        let current = self.shared.version.load(Ordering::Acquire);
        if current == *seen {
            return None;
        }
        *seen = current;
        Some(
            self.shared
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }
}

struct Session {
    client: Arc<XboxClient>,
    xuid: String,
}

/// Entra na conta lendo o token do aplicativo Xbox aberto.
///
/// A varredura devolve vários candidatos porque o processo guarda mais de uma
/// coisa parecida com um token; validar contra o Xbox é o que separa o bom dos
/// restos. Doze é o teto do que vale tentar — passar disso é gastar segundos
/// para achar um token que já teria aparecido.
async fn connect(shared: &Arc<Shared>) -> Result<Session, xau_core::Error> {
    let candidates = xau_core::memory::extract_all_candidates_off_runtime(false).await?;
    if candidates.is_empty() {
        return Err(xau_core::Error::memory(
            "nenhum token na memória — abra o app do Xbox e entre na conta",
        ));
    }

    shared.publish(|s| s.status = format!("validando {} candidatos", candidates.len()));

    let tokens = candidates.into_iter().map(|c| c.token);
    let validated = validate::validate_candidates(tokens, 12).await?;
    let (token, profile) = validated.ok_or_else(|| {
        xau_core::Error::memory("achei tokens mas nenhum valeu — reabra o app do Xbox")
    })?;

    let xuid = profile
        .xuid
        .clone()
        .ok_or_else(|| xau_core::Error::memory("token validado sem xuid"))?;

    let client = XboxClient::new(XboxClientOptions {
        xauth: token,
        ..Default::default()
    })?;

    let gamertag = profile.gamertag.clone();
    shared.publish(move |s| {
        s.gamertag = gamertag;
        s.status = "conta conectada".into();
    });

    Ok(Session {
        client: Arc::new(client),
        xuid,
    })
}

/// Traz a biblioteca inteira: títulos, tempo jogado e conquistas.
///
/// A ordem importa para a tela aparecer cedo. Os títulos chegam primeiro e já
/// são publicados — a grade enche. Tempo jogado e conquistas entram depois, em
/// cima do que já está na tela, porque são as consultas caras.
async fn load(shared: &Arc<Shared>, session: &Session) {
    shared.publish(|s| s.status = "lendo a biblioteca".into());

    let list = match session.client.get_games_list(&session.xuid).await {
        Ok(list) => list,
        Err(error) => {
            shared.publish(|s| {
                s.connecting = false;
                s.status = short(&error);
            });
            return;
        }
    };

    let mut entries: Vec<Entry> = Vec::with_capacity(list.titles.len());
    let mut ids: Vec<String> = Vec::with_capacity(list.titles.len());
    let mut scids: Vec<(String, String)> = Vec::new();

    for title in list.titles {
        let (Some(id), Some(name)) = (title.title_id, title.name) else {
            continue;
        };
        if let Some(scid) = title.service_config_id.clone() {
            scids.push((id.clone(), scid));
        }
        entries.push(Entry {
            title_id: id.parse().unwrap_or(0),
            name,
            cover_url: title.display_image.clone().unwrap_or_default(),
            ..Default::default()
        });
        ids.push(id);
    }

    // Semear o cache de identificadores de serviço aqui evita uma consulta por
    // título mais adiante — é a mesma economia que a ponte do Hydra faz.
    session.client.warm_scid_cache_bulk(scids);

    let published: Vec<Entry> = entries.clone();
    shared.publish(move |s| {
        s.games = published;
        s.status = "lendo tempo de jogo".into();
    });

    if let Ok(minutes) = session
        .client
        .get_minutes_played_map(&session.xuid, &ids, None)
        .await
    {
        for (entry, id) in entries.iter_mut().zip(ids.iter()) {
            if let Some(value) = minutes.get(id) {
                entry.minutes = (*value).max(0) as u32;
            }
        }
    }

    let published: Vec<Entry> = entries.clone();
    shared.publish(move |s| {
        s.games = published;
        s.status = "lendo conquistas".into();
    });

    /* Uma varredura densa do perfil inteiro, em vez de uma consulta por título.
     * São milhares de títulos; consultar um a um levaria minutos e esbarraria
     * no limite de requisições do Xbox. O `false` pede também as bloqueadas,
     * que é o que permite mostrar "35 / 42" em vez de só "35". */
    match session
        .client
        .get_all_unlocked_achievements(&session.xuid, false)
        .await
    {
        Ok(all) => {
            let mut counts: std::collections::HashMap<String, (u16, u16)> =
                std::collections::HashMap::new();
            for achievement in all {
                let Some(title) = achievement
                    .title_associations
                    .first()
                    .and_then(|a| a.id.clone())
                else {
                    continue;
                };
                let slot = counts.entry(title).or_insert((0, 0));
                slot.1 = slot.1.saturating_add(1);
                if achievement.progress_state.eq_ignore_ascii_case("Achieved") {
                    slot.0 = slot.0.saturating_add(1);
                }
            }

            for (entry, id) in entries.iter_mut().zip(ids.iter()) {
                if let Some((unlocked, total)) = counts.get(id) {
                    entry.unlocked = *unlocked;
                    entry.total = *total;
                }
            }

            let published: Vec<Entry> = entries.clone();
            shared.publish(move |s| s.games = published);
        }
        Err(error) => {
            let message = short(&error);
            let published: Vec<Entry> = entries.clone();
            shared.publish(move |s| {
                s.games = published;
                s.status = message;
            });
        }
    }

    fetch_covers(shared, &entries).await;

    shared.publish(move |s| {
        s.games = entries;
        s.connecting = false;
        s.status.clear();
    });
}

/// Baixa a arte de capa dos títulos que ainda não estão no cache.
///
/// POR QUE EM LOTES E NÃO DE UMA VEZ: quinhentos downloads simultâneos afogam
/// a conexão e fazem o serviço responder com recusa por excesso. Oito de cada
/// vez mantém a rede ocupada sem passar do ponto, e é o mesmo teto que o resto
/// deste programa usa para trabalho paralelo.
///
/// POR QUE COMPRIMIR EM LOTE E NÃO UMA A UMA: a compressão é o gargalo, e
/// dividi-la pelos núcleos custa 4,8 ms por capa em vez de 27,6. Juntar o lote
/// baixado e mandar tudo de uma vez é o que permite isso.
async fn fetch_covers(shared: &Arc<Shared>, entries: &[Entry]) {
    let cache = crate::covers::Cache::open();

    let pending: Vec<&Entry> = entries
        .iter()
        .filter(|entry| !entry.cover_url.is_empty() && cache.get(&entry.cover_url).is_none())
        .collect();

    if pending.is_empty() {
        return;
    }

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
    {
        Ok(client) => client,
        Err(_) => return,
    };

    const BATCH: usize = 8;
    let total = pending.len();
    let mut done = 0usize;

    for chunk in pending.chunks(BATCH) {
        let mut downloads = Vec::with_capacity(chunk.len());
        for entry in chunk {
            let client = client.clone();
            let url = entry.cover_url.clone();
            downloads.push(async move {
                let bytes = client.get(&url).send().await.ok()?.bytes().await.ok()?;
                Some((url, bytes.to_vec()))
            });
        }

        let mut sources: Vec<(String, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for download in downloads {
            if let Some(pair) = download.await {
                sources.push(pair);
            }
        }

        /* A compressão é trabalho de processador e bloqueia; mandá-la para o
         * pool de tarefas bloqueantes impede que ela pare as threads que estão
         * cuidando da rede. */
        let cache_root = cache.root().to_path_buf();
        let encoded = tokio::task::spawn_blocking(move || {
            let cache = crate::covers::Cache::at(cache_root);
            crate::covers::prepare_many(&sources, |key, blocks| {
                let _ = cache.put(key, blocks);
            })
        })
        .await
        .unwrap_or(0);

        done += encoded;
        shared.publish(move |s| s.status = format!("capas {done} de {total}"));
    }
}

/// Erro de biblioteca vira uma linha que cabe na faixa de estado. A mensagem
/// inteira vai para a saída padrão, para quem estiver depurando.
fn short(error: &xau_core::Error) -> String {
    let text = error.to_string();
    eprintln!("xbox: {text}");
    match text.char_indices().nth(70) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

impl Service {
    /// Mudou algo desde `seen`, sem copiar o retrato?
    ///
    /// O `poll` clona a lista inteira de títulos, o que é barato uma vez e caro
    /// numa pergunta feita a cada despertar. Esta versão lê um inteiro atômico
    /// e pronto.
    pub fn changed(&self, seen: &mut u64) -> bool {
        let current = self.shared.version.load(Ordering::Acquire);
        let changed = current != *seen;
        *seen = current;
        changed
    }
}
