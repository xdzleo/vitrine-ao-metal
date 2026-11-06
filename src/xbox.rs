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

#[cfg(test)]
#[path = "xbox_regression_tests.rs"]
mod regression_tests;

/// Um título da conta, já reduzido ao que a tela mostra.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub title_id: u64,
    pub name: String,
    pub minutes: u32,
    pub unlocked: u16,
    pub total: u16,
    /// Nome de família do pacote, quando o título é um aplicativo instalado.
    ///
    /// É o que permite abrir o jogo: `shell:appsFolder\{pfn}!App` é o caminho
    /// documentado para lançar um aplicativo de pacote no Windows, e é o mesmo
    /// que o menu Iniciar usa por dentro.
    pub pfn: String,
    /// Alvo confirmado pelo Windows para um pacote instalado neste usuário.
    /// Vazio para títulos que só existem no histórico da conta.
    pub launch_target: String,
    /// Endereço da arte de capa. Vazio quando o título não tem.
    ///
    /// É também a CHAVE do cache: quando a Microsoft troca a arte de um jogo, o
    /// endereço muda, e o cache se invalida sozinho sem precisar de versão nem
    /// de data de validade.
    pub cover_url: String,
}

/// Uma conquista, já reduzida ao que a ficha do jogo mostra.
#[derive(Clone, Debug, Default)]
pub struct Achievement {
    pub name: String,
    pub description: String,
    /// Verdadeiro quando ela já foi obtida.
    pub unlocked: bool,
    /// Data de desbloqueio, só a parte do dia. Vazia quando não obtida.
    pub unlocked_on: String,
    pub gamerscore: u32,
    /// Secreta e ainda não obtida: o nome e a descrição não devem aparecer.
    pub secret: bool,
    /// O identificador da conquista no Xbox.
    ///
    /// GUARDADO PORQUE E O QUE O DESBLOQUEIO RECEBE. Sem ele a sincronizacao
    /// teria o nome da conquista e nada com que agir sobre ela.
    pub id: String,
    /// Endereço da arte da conquista. Vazio quando o serviço não mandou uma.
    ///
    /// O ENDEREÇO É A CHAVE DO CACHE, como nas capas: se a arte mudar, o
    /// endereço muda, e o arquivo guardado se invalida sozinho sem ninguém
    /// precisar limpar nada.
    pub icon_url: String,
}

/// O que a interface sabe sobre a conta neste instante.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub session_status: crate::xbox_session::Status,
    pub xuid: String,
    pub gamertag: Option<String>,
    /// A pontuacao total da conta, como texto — ela vem assim do servico.
    pub gamerscore: String,
    /// Endereco da foto do perfil. Vazio ate a conta conectar.
    pub avatar_url: String,
    pub connecting: bool,
    /// Uma frase curta para a faixa de estado. Vazia quando não há o que dizer.
    pub status: String,
    pub games: Vec<Entry>,
    /// As conquistas do titulo que a ficha esta mostrando, e qual titulo e.
    ///
    /// POR QUE SO DE UM: a varredura do perfil traz mais de cem mil conquistas
    /// numa conta grande. Manter todas prontas para a tela seria dezenas de
    /// megabytes de texto que ninguem le. O indice inteiro fica na thread de
    /// trabalho; a interface pede o titulo que esta na frente.
    pub achievements_of: u64,
    pub achievements: Vec<Achievement>,
    /// O código do login em andamento e onde digitá-lo. Vazio sem login em andamento.
    pub codigo: String,
    pub link: String,
    /// As contas Xbox guardadas (e-mail) e a ativa, para trocar sem apagar.
    pub contas: Vec<String>,
    pub conta_ativa: String,
}

fn publicar_contas(shared: &Shared) {
    let (contas, ativa) = crate::xbox_windows::contas();
    shared.publish(move |s| { s.contas = contas; s.conta_ativa = ativa.unwrap_or_default(); });
}

pub enum Command {
    /// Read-only validation of this exact session, without reloading the catalogue.
    CheckSession,
    Bridge(crate::achievement_watch::Earned),
    WatchAchievements(u64),
    /// Entra: a conta guardada, senão o login pelo código, senão o app Xbox aberto.
    Connect,
    /// Esquece a conta guardada.
    SignOut,
    /// Entra com mais uma conta Xbox na janela da Microsoft; a atual fica guardada.
    AddAccount,
    /// Torna ativa uma conta Xbox guardada (saves, conquistas, presença).
    UseAccount(String),
    /// Tira do cofre uma conta Xbox que não é a ativa.
    ForgetAccount(String),
    /// Consulta as conquistas do título; usa o índice local como alternativa.
    Achievements(u64),
    /// Recarrega títulos, tempo jogado e conquistas da conta já conectada.
    Refresh,
    /// Destranca no Xbox as conquistas que a Steam já tem destrancadas.
    ///
    /// O CASAMENTO É PELO NOME EXIBIDO, e não há alternativa: a Steam
    /// identifica cada conquista por um `apiname` (`ACH_WIN_GAME`) que o Xbox
    /// não conhece, e o Xbox usa um identificador próprio que a Steam não
    /// conhece. O texto é a única coisa que as duas publicam sobre a mesma
    /// conquista.
    ///
    /// SEM CASAMENTO CONFIÁVEL NÃO ACONTECE NADA. Chutar um identificador
    /// escreveria uma conquista errada no perfil de alguém, e no Xbox isso não
    /// tem desfazer.
    SyncFromSteam {
        /// O título do Xbox que corresponde ao jogo.
        title_id: u64,
        /// Os nomes exibidos das conquistas já obtidas na Steam.
        unlocked_names: Vec<String>,
    },
    /// Passa a dizer no perfil que a pessoa está jogando este título.
    ///
    /// A mecânica inteira — por que repete, por que 180 s, por que nunca há
    /// DELETE — está em `crate::presence`. Aqui é só o pedido.
    PresenceStart { title_id: u64 },
    /// Para de dizer. O registro morre pelo TTL do lado do Xbox.
    PresenceStop,
}

/// Como terminou uma sincronização.
#[derive(Clone, Debug, Default)]
pub struct SyncReport {
    /// Quantas casaram e o Xbox aceitou.
    pub unlocked: usize,
    pub confirmed: Vec<Achievement>,
    /// Quantas já estavam obtidas lá.
    pub already: usize,
    /// Nomes que não têm par no Xbox.
    pub unmatched: Vec<String>,
    /// O que o serviço recusou.
    pub failed: Vec<String>,
}

struct Shared {
    version: AtomicU64,
    snapshot: Mutex<Snapshot>,
    notifications: Mutex<std::collections::VecDeque<crate::achievement_watch::Earned>>,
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
        crate::wake::notify();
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
            notifications: Mutex::new(std::collections::VecDeque::new()),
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
                    /* O índice inteiro de conquistas vive AQUI, na thread de
                     * trabalho, e nunca atravessa para a interface de uma vez.
                     * Numa conta grande são mais de cem mil entradas; copiá-las
                     * para o retrato seria dezenas de megabytes que ninguém lê.
                     * A ficha pede um título por vez. */
                    let mut index: std::collections::HashMap<u64, Vec<Achievement>> =
                        std::collections::HashMap::new();

                    /* A PRESENÇA NÃO É UM ESTADO PERMANENTE DESTA THREAD: é uma
                     * tarefa que nasce quando um jogo abre e morre quando ele
                     * fecha. Enquanto não há jogo, `Vigia` está vazia, nenhum
                     * temporizador está registrado no runtime, e as threads
                     * dele ficam estacionadas — que é o que faz o menu parado
                     * custar zero. Ver o topo de `presence.rs`. */
                    let mut presence: crate::presence::Vigia<tokio::task::JoinHandle<()>> =
                        crate::presence::Vigia::new();

                    let mut achievement_task: Option<tokio::task::JoinHandle<()>> = None;
                    /* O TOKEN DO XBOX LIVE VENCE EM CERCA DE DEZESSEIS HORAS: a cada quatro,
                     * com a conta guardada, ele é refeito em silêncio. Um temporizador
                     * de horas não acorda nada no meio do caminho. */
                    const RENOVAR: std::time::Duration = std::time::Duration::from_secs(4 * 3600);
                    let mut renovar_em = tokio::time::Instant::now() + RENOVAR;
                    loop {
                        let command = tokio::select! {
                            command = inbox.recv() => match command { Some(c) => c, None => break },
                            _ = tokio::time::sleep_until(renovar_em) => {
                                renovar_em = tokio::time::Instant::now() + RENOVAR;
                                if let Some(session) = session.as_mut() {
                                    if let Ok(Some(xauth)) = crate::xbox_conta::renovar().await {
                                        if let Ok(client) = XboxClient::new(XboxClientOptions { xauth, ..Default::default() }) {
                                            session.client = Arc::new(client);
                                        }
                                    }
                                }
                                continue;
                            }
                        };
                        match command {
                            Command::SignOut => {
                                crate::xbox_conta::sair();
                                crate::xbox_windows::sair();
                                presence.parar();
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                session = None;
                                index.clear();
                                worker.publish(|s| { *s = Snapshot::default(); s.status = "conta do Xbox esquecida".into(); });
                                publicar_contas(&worker);
                            }
                            Command::ForgetAccount(nome) => {
                                let r = crate::xbox_windows::esquecer(&nome);
                                worker.publish(move |s| s.status = match r { Ok(()) => format!("{nome} tirada das contas Xbox"), Err(e) => short(&e) });
                                publicar_contas(&worker);
                            }
                            Command::AddAccount | Command::UseAccount(_) => {
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                worker.publish(|s| { s.connecting = true; s.session_status.checking = true; s.status = "trocando a conta do Xbox".into(); });
                                let resultado = match &command {
                                    Command::UseAccount(nome) => match crate::xbox_windows::usar(nome) {
                                        Ok(()) => match crate::xbox_windows::renovar().await {
                                            Ok(Some(xauth)) => sessao_de(&worker, xauth).await,
                                            Ok(None) => Err(xau_core::Error::other("essa conta não está guardada")),
                                            Err(e) => Err(e),
                                        },
                                        Err(e) => Err(e),
                                    },
                                    _ => {
                                        worker.publish(|s| s.status = "entre com a outra conta na janela da Microsoft".into());
                                        match crate::xbox_windows::entrar_pela_janela().await {
                                            Ok(Some(xauth)) => sessao_de(&worker, xauth).await,
                                            Ok(None) => Err(xau_core::Error::other("login cancelado")),
                                            Err(e) => Err(e),
                                        }
                                    }
                                };
                                match resultado {
                                    Ok(new) => {
                                        presence.parar();
                                        index.clear();
                                        // Saves na nuvem e amigos (`xodus-cli`) seguem a conta nova.
                                        let _ = tokio::task::spawn_blocking(crate::xbox_loja::importar_jogador).await;
                                        load(&worker, &new, &mut index).await;
                                        session = Some(new);
                                    }
                                    Err(error) => worker.publish(move |s| { s.connecting = false; s.session_status.checking = false; s.status = short(&error); }),
                                }
                                publicar_contas(&worker);
                            }
                            Command::CheckSession => {
                                if let Some(session) = session.as_ref() {
                                    worker.publish(|s| s.session_status.checking = true);
                                    let result = check_session(&session.client, &session.xuid).await;
                                    worker.publish(|s| s.session_status.complete(result, local_validation_time()));
                                } else {
                                    worker.publish(|s| s.session_status = Default::default());
                                }
                            }
                            Command::WatchAchievements(title_id) => {
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                if let Some(session) = session.as_ref() {
                                    let client = session.client.clone(); let xuid = session.xuid.clone(); let worker = worker.clone();
                                    achievement_task = Some(tokio::spawn(async move {
                                        let mut delta = crate::achievement_watch::Delta::default();
                                        loop {
                                            client.clear_achievements_cache();
                                            if let Ok(response) = client.get_achievements_for_title(&xuid, &title_id.to_string()).await {
                                                let list: Vec<_> = response.achievements.into_iter().map(map_achievement).collect();
                                                let ids = delta.observe(list.iter().map(|a|(a.id.clone(),a.unlocked)));
                                                let mut queue = worker.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                                                for a in list.into_iter().filter(|a|ids.contains(&a.id)) {
                                                    queue.push_back(crate::achievement_watch::Earned {
                                                        key:format!("xbox:{title_id}:{}",a.id), title:a.name, description:a.description,
                                                        icon_url:a.icon_url, xbox_title:Some(title_id), xbox_account:xuid.clone(), xbox_confirmed:true, gamerscore:a.gamerscore,
                                                    });
                                                }
                                                drop(queue);
                                                if !ids.is_empty() { crate::wake::notify(); }
                                            }
                                            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                                        }
                                    }));
                                }
                            }
                            Command::Bridge(mut earned) => {
                                let (Some(session), Some(title_id)) = (session.as_ref(), earned.xbox_title) else { continue; };
                                if earned.xbox_account.is_empty() || earned.xbox_account != session.xuid { continue; }
                                refresh_achievements(&worker, session, &mut index, title_id).await;
                                let report = sync_from_steam(&worker, session, &index, title_id, &[earned.title.clone()]).await;
                                if let Some(confirmed) = report.confirmed.first() {
                                    earned.xbox_confirmed = true; earned.gamerscore = confirmed.gamerscore;
                                    if earned.icon_url.is_empty() { earned.icon_url = confirmed.icon_url.clone(); }
                                    if let Some(list) = index.get_mut(&title_id) {
                                        for a in list { if a.id == confirmed.id { a.unlocked = true; } }
                                    }
                                    worker.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push_back(earned);
                                    crate::wake::notify();
                                } else if !report.failed.is_empty() {
                                    worker.publish(|s|s.status = format!("Xbox nao confirmou a conquista: {}",report.failed.join(", ")));
                                }
                            }
                            Command::Connect => {
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                worker.publish(|s| {
                                    s.connecting = true;
                                    s.session_status.checking = true;
                                    s.status = "entrando na conta do Xbox".into();
                                });
                                match connect(&worker).await {
                                    Ok(new) => {
                                        presence.parar();
                                        index.clear();
                                        load(&worker, &new, &mut index).await;
                                        session = Some(new);
                                    }
                                    Err(error) => worker.publish(|s| {
                                        s.connecting = false;
                                        s.session_status.checking = false;
                                        s.status = short(&error);
                                    }),
                                }
                                publicar_contas(&worker);
                            }
                            Command::Refresh => {
                                if let Some(session) = session.as_ref() {
                                    refresh_profile(&worker, &session.client, &session.xuid).await;
                                    load(&worker, session, &mut index).await;
                                }
                            }
                            Command::SyncFromSteam {
                                title_id,
                                unlocked_names,
                            } => {
                                let Some(session) = session.as_ref() else {
                                    worker.publish(|s| {
                                        s.status = "conecte a conta do Xbox antes".into()
                                    });
                                    continue;
                                };
                                refresh_achievements(&worker, session, &mut index, title_id).await;
                                let report = sync_from_steam(
                                    &worker,
                                    session,
                                    &index,
                                    title_id,
                                    &unlocked_names,
                                )
                                .await;

                                /* A LISTA NA TELA PRECISA REFLETIR O QUE
                                 * ACONTECEU. Sem isto a ficha continuaria
                                 * mostrando trancado o que acabou de ser
                                 * destrancado, e a pessoa apertaria de novo. */
                                if report.unlocked > 0 {
                                    if let Some(list) = index.get_mut(&title_id) {
                                        for achievement in list.iter_mut() {
                                            if report.confirmed.iter().any(|ok|ok.id == achievement.id) { achievement.unlocked = true; }
                                        }
                                        let published = list.clone();
                                        worker.publish(move |s| {
                                            if s.achievements_of == title_id {
                                                s.achievements = published;
                                            }
                                        });
                                    }
                                }

                                let message = if report.unlocked == 0 && report.already == 0 {
                                    format!(
                                        "nenhuma das {} casou com o Xbox",
                                        report.unmatched.len()
                                    )
                                } else {
                                    format!(
                                        "{} destrancadas no Xbox, {} ja estavam, {} sem par",
                                        report.unlocked,
                                        report.already,
                                        report.unmatched.len()
                                    )
                                };
                                worker.publish(move |s| s.status = message);
                            }
                            Command::PresenceStart { title_id } => {
                                /* SEM CONTA NÃO ACONTECE NADA, e isso é uma
                                 * linha de estado e não um erro: a pessoa pode
                                 * usar a Vitrine inteira sem nunca ter
                                 * conectado o Xbox, e abrir um jogo não pode
                                 * virar uma reclamação por causa disso. */
                                let Some(session) = session.as_ref() else {
                                    worker.publish(|s| {
                                        s.status =
                                            "conecte a conta do Xbox para aparecer jogando".into()
                                    });
                                    continue;
                                };

                                /* JÁ NO AR, NADA A FAZER. Recriar a tarefa
                                 * funcionaria — abortar e subir outra é barato
                                 * — mas gastaria um POST de graça toda vez que
                                 * o mesmo jogo fosse aberto duas vezes sem
                                 * fechar no meio, e o serviço do Xbox conta
                                 * requisição. */
                                if presence.batendo() == Some(title_id) {
                                    continue;
                                }

                                let batida = Heartbeat {
                                    client: session.client.clone(),
                                    xuid: session.xuid.clone(),
                                };
                                let mut dado = crate::presence::Dado::novo();
                                /* A tarefa é criada no runtime desta thread e o
                                 * `Vigia` guarda o cabo dela. Abortar é a única
                                 * saída — ver o comentário do `Vigia` sobre
                                 * largar um `JoinHandle`. */
                                presence.comecar(
                                    title_id,
                                    tokio::spawn(crate::presence::laco(
                                        batida,
                                        title_id,
                                        crate::presence::BASE_PERIOD,
                                        move || dado.rolar(),
                                    )),
                                );
                            }
                            Command::PresenceStop => {
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                /* PARAR DE BATER É O DESLIGAMENTO INTEIRO. Não
                                 * há DELETE porque o DELETE do Xbox não tem
                                 * escopo e apagaria a presença de tudo o que
                                 * este xuid tenha registrado, inclusive de
                                 * outro programa da máquina. */
                                presence.parar();
                            }
                            Command::Achievements(title_id) => {
                                if let Some(session) = session.as_ref() {
                                    refresh_achievements(&worker, session, &mut index, title_id).await;
                                }
                                /* Ordenar na entrega, e não no índice: as
                                 * obtidas primeiro, e dentro delas as mais
                                 * recentes na frente. É a ordem que faz sentido
                                 * olhar, e ordenar uma lista de dezenas custa
                                 * nada comparado a manter o índice ordenado. */
                                let mut list =
                                    index.get(&title_id).cloned().unwrap_or_default();
                                list.sort_by(|a, b| {
                                    b.unlocked
                                        .cmp(&a.unlocked)
                                        .then(b.unlocked_on.cmp(&a.unlocked_on))
                                });
                                // Publica a lista antes das imagens. Todas as imagens
                                // deste título entram no cache para a rolagem completa.
                                let icons: Vec<String> = list
                                    .iter()
                                    .map(|a| a.icon_url.clone())
                                    .filter(|url| !url.is_empty())
                                    .collect();

                                worker.publish(move |s| {
                                    if let Some(game) = s.games.iter_mut().find(|g|g.title_id == title_id) {
                                        game.total = list.len().min(u16::MAX as usize) as u16;
                                        game.unlocked = list.iter().filter(|a|a.unlocked).count().min(u16::MAX as usize) as u16;
                                    }
                                    s.achievements_of = title_id;
                                    s.achievements = list;
                                });

                                if !icons.is_empty() {
                                    fetch_icons(&worker, &icons).await;
                                }
                            }
                        }
                    }
                });
            })
            .expect("não consegui criar a thread do Xbox");

        Self { commands, shared }
    }

    pub fn account_id(&self) -> String {
        self.shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).xuid.clone()
    }
    pub fn notification(&self) -> Option<crate::achievement_watch::Earned> {
        self.shared.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front()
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

fn local_validation_time() -> String {
    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}/{:02}/{:04} às {:02}:{:02}", time.wDay,time.wMonth,time.wYear,time.wHour,time.wMinute)
}

async fn check_session(client: &XboxClient, xuid: &str) -> crate::xbox_session::Health {
    use crate::xbox_session::Health;
    // Same accepted bearer and account. Never log, export or try to decode it.
    match tokio::time::timeout(std::time::Duration::from_secs(15), validate::validate_token(client.xauth())).await {
        Ok(Ok(profile)) => checked_account_health(xuid, profile.as_ref()),
        Ok(Err(_)) | Err(_) => Health::Unavailable,
    }
}

fn checked_account_health(xuid: &str, profile: Option<&validate::ValidatedProfile>) -> crate::xbox_session::Health {
    use crate::xbox_session::Health;
    if !xuid.is_empty() && profile.and_then(|p|p.xuid.as_deref()) == Some(xuid) {
        Health::Validated
    } else { Health::Rejected }
}

/// A batida de verdade: um POST no serviço de presença do Xbox.
///
/// POR QUE `send_heartbeat` E NÃO `send_heartbeat_bulk`: o pedido em lote existe
/// para quem afirma vários títulos ao mesmo tempo, e a Vitrine afirma um — ela
/// observa um processo por vez. Um heartbeat de um título já É a afirmação do
/// conjunto inteiro; o lote não mudaria nada além de somar uma alocação de
/// vetor a cada três minutos.
///
/// O CLIENTE É CLONADO PARA DENTRO DA TAREFA porque a tarefa vive além do
/// comando que a criou — ela sobrevive à volta do laço de comandos e só termina
/// quando o jogo fecha. É `Arc`, então o clone é um contador.
struct Heartbeat {
    client: Arc<XboxClient>,
    xuid: String,
}

impl crate::presence::Batida for Heartbeat {
    fn bater(&self, title_id: u64) -> crate::presence::Futuro<'_> {
        // O serviço recebe o título como texto decimal, que é a forma em que
        // ele aparece em toda a API do Xbox.
        let title = title_id.to_string();
        Box::pin(async move {
            self.client
                .send_heartbeat(&self.xuid, &title)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

/// Entra na conta lendo o token do aplicativo Xbox aberto.
///
/// A varredura devolve vários candidatos porque o processo guarda mais de uma
/// coisa parecida com um token; validar contra o Xbox é o que separa o bom dos
/// restos. Doze é o teto do que vale tentar — passar disso é gastar segundos
/// para achar um token que já teria aparecido.
async fn connect(shared: &Arc<Shared>) -> Result<Session, xau_core::Error> {
    /* A CONTA DE PC WINDOWS PRIMEIRO: é a única com que o Xbox aceita a presença (o login por
     * código leva 403 nela). Guardada, entra sem tela nenhuma; senão, a janela do login da
     * Microsoft abre uma vez (ver `xbox_windows.rs`). */
    match crate::xbox_windows::renovar().await {
        Ok(Some(xauth)) => return sessao_de(shared, xauth).await,
        Ok(None) => {}
        Err(error) => shared.publish(move |s| s.status = format!("a conta do Xbox não renovou ({}), entre de novo", short(&error))),
    }
    shared.publish(|s| s.status = "entre na conta na janela da Microsoft".into());
    match crate::xbox_windows::entrar_pela_janela().await {
        Ok(Some(xauth)) => {
            // A conta por código, de antes, fica sem uso.
            crate::xbox_conta::sair();
            return sessao_de(shared, xauth).await;
        }
        Ok(None) => shared.publish(|s| s.status = "login cancelado".into()),
        Err(error) => shared.publish(move |s| s.status = format!("o login não terminou ({})", short(&error))),
    }
    // A conta por código de antes ainda serve para tudo menos a presença.
    match crate::xbox_conta::renovar().await {
        Ok(Some(xauth)) => return sessao_de(shared, xauth).await,
        Ok(None) => {}
        Err(error) => shared.publish(move |s| s.status = format!("a conta guardada não renovou ({}), entre de novo", short(&error))),
    }
    // Por último, a reserva mais antiga: o token do app Xbox aberto. Não se renova.
    connect_pela_memoria(shared).await
}

/// Uma sessão a partir de um token do Xbox Live já pronto.
async fn sessao_de(shared: &Arc<Shared>, xauth: String) -> Result<Session, xau_core::Error> {
    let validated = validate::validate_candidates(std::iter::once(xauth), 1).await?;
    let (token, profile) = validated.ok_or_else(|| xau_core::Error::memory("o Xbox recusou o token da conta"))?;
    abrir_sessao(shared, token, profile).await
}

async fn connect_pela_memoria(shared: &Arc<Shared>) -> Result<Session, xau_core::Error> {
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
    abrir_sessao(shared, token, profile).await
}

async fn abrir_sessao(
    shared: &Arc<Shared>,
    token: String,
    profile: validate::ValidatedProfile,
) -> Result<Session, xau_core::Error> {

    let xuid = profile
        .xuid
        .clone()
        .ok_or_else(|| xau_core::Error::memory("token validado sem xuid"))?;

    let client = XboxClient::new(XboxClientOptions {
        xauth: token,
        ..Default::default()
    })?;

    let gamertag = profile.gamertag.clone();
    let connected_xuid = xuid.clone();
    shared.publish(move |s| {
        if s.xuid != connected_xuid { *s = Snapshot::default(); }
        s.xuid = connected_xuid;
        s.gamertag = gamertag;
        s.connecting = false;
        s.status = "conta conectada".into();
        s.session_status.complete(crate::xbox_session::Health::Validated, local_validation_time());
    });

    /* O RESTO DO PERFIL — pontuação e foto — vem de outra chamada.
     *
     * A validação do token só devolve o apelido e o identificador, porque é só
     * disso que ela precisa para dizer "este token vale". O perfil completo é
     * uma segunda ida, e ela vem DEPOIS de o apelido já estar na tela: quem
     * conectou quer ver que conectou, não esperar mais uma resposta para saber.
     *
     * FALHAR AQUI NÃO DESFAZ A CONEXÃO. A conta está ligada; o que pode faltar
     * é o número e a imagem, e a tela sabe viver sem os dois. */
    refresh_profile(shared, &client, &xuid).await;

    Ok(Session {
        client: Arc::new(client),
        xuid,
    })
}

pub fn merge_library(lib: &mut crate::library::Library, games: &[Entry], same_account: bool) {
    use crate::library::{Library, Source};
    let previous: std::collections::HashMap<u64, usize> = (0..lib.len())
        .filter(|&i|lib.source[i] == Source::Xbox).map(|i|(lib.title_id[i],i)).collect();
    let mut updated = Library::default();
    // Os da Microsoft Store (ver `xbox_loja.rs`) vêm de outro serviço e ficam.
    for i in 0..lib.len() { if lib.source[i] != Source::Xbox || lib.target(i).starts_with(crate::xbox_loja::PREFIXO) { lib.copy_entry(i,&mut updated); } }
    for game in games.iter().filter(|game| !game.launch_target.is_empty()) {
        let i = updated.push(&game.name,Source::Xbox,game.minutes,game.title_id);
        updated.unlocked[i] = game.unlocked; updated.total[i] = game.total;
        updated.set_cover_key(i,&game.cover_url);
        updated.set_target(i,&game.launch_target);
        if let Some(&old) = previous.get(&game.title_id).filter(|_|same_account) {
            updated.favorite[i] = lib.favorite[old]; updated.completion[i] = lib.completion[old];
            if lib.cover_key(old) == game.cover_url { updated.cover[i] = lib.cover[old]; }
        }
    }
    *lib = updated;
}

fn map_achievement(a: xau_core::models::Achievement) -> Achievement {
    let unlocked = a.progress_state.eq_ignore_ascii_case("Achieved");
    let gamerscore = a.rewards.iter().find(|r|r.ty.as_deref().is_some_and(|t|t.eq_ignore_ascii_case("Gamerscore")))
        .and_then(|r|r.value.as_deref()).and_then(|v|v.parse().ok()).unwrap_or(0);
    let icon_url = a.media_assets.iter().find(|m|m.ty.as_deref().is_some_and(|t|t.eq_ignore_ascii_case("Icon")) && m.url.is_some())
        .or_else(||a.media_assets.iter().find(|m|m.url.is_some())).and_then(|m|m.url.clone()).unwrap_or_default();
    let unlocked_on = if unlocked { a.progression.as_ref().and_then(|p|p.time_unlocked.as_deref())
        .map(|t|t.split('T').next().unwrap_or("").to_owned()).unwrap_or_default() } else { String::new() };
    Achievement { id:a.id, name:a.name, description:a.description.unwrap_or_default(),
        unlocked, unlocked_on, gamerscore, secret:a.is_secret && !unlocked, icon_url }
}

async fn refresh_achievements(shared: &Arc<Shared>, session: &Session,
    index: &mut std::collections::HashMap<u64, Vec<Achievement>>, title_id: u64) {
    shared.publish(|s| s.status = "lendo conquistas do jogo".into());
    match session.client.get_achievements_for_title(&session.xuid, &title_id.to_string()).await {
        Ok(response) if !response.achievements.is_empty() => {
            index.insert(title_id, response.achievements.into_iter().map(map_achievement).collect());
            return;
        }
        Err(error) => { let message = short(&error); shared.publish(|s|s.status=message); }
        _ => {}
    }
    if index.contains_key(&title_id) { return; }
    // Mesmo fallback do Hydra. Só é consultado quando a API do título não
    // fornece a lista; a conexão do perfil não varre todas as conquistas.
    if let Ok(all) = session.client.get_all_unlocked_achievements(&session.xuid, false).await {
        let id = title_id.to_string();
        let list = all.into_iter().filter(|a|a.title_associations.iter().any(|t|t.id.as_deref() == Some(&id)))
            .map(map_achievement).collect();
        index.insert(title_id,list);
    }
}

// Mesmo contrato peoplehub usado pelo /profile do sidecar Hydra.
// Nunca associa dados de outra pessoa nem apaga valores por campo ausente.
fn apply_profile(snapshot: &mut Snapshot, profile: &xau_core::models::Profile, xuid: &str) {
    let Some(person) = profile.people.iter().find(|p| p.xuid.as_deref() == Some(xuid)) else { return; };
    if let Some(tag) = person.gamertag.as_deref().filter(|s| !s.trim().is_empty())
        .or(person.unique_modern_gamertag.as_deref().filter(|s| !s.trim().is_empty())) {
        snapshot.gamertag = Some(tag.to_owned());
    }
    if let Some(score) = person.gamer_score.as_deref().and_then(|s| s.parse::<u64>().ok()) {
        snapshot.gamerscore = score.to_string();
    }
    if let Some(url) = person.display_pic_raw.as_deref().filter(|s| !s.is_empty()) {
        snapshot.avatar_url = url.to_owned();
    }
}

async fn refresh_profile(shared: &Arc<Shared>, client: &XboxClient, xuid: &str) {
    match client.get_profile(xuid).await {
        Ok(profile) => {
            let mut avatar = String::new();
            shared.publish(|s| {
                apply_profile(s, &profile, xuid);
                if profile.people.iter().any(|person| person.xuid.as_deref() == Some(xuid)) {
                    s.session_status.complete(crate::xbox_session::Health::Validated, local_validation_time());
                }
                avatar.clone_from(&s.avatar_url);
            });
            // A foto não espera a fila de capas do catálogo. O cache e o
            // upload são os mesmos dos ícones, fora do laço de renderização.
            if !avatar.is_empty() {
                fetch_icons(shared, &[avatar]).await;
            }
        }
        Err(error) => { let message = short(&error); shared.publish(|s| {
            if error.is_unauthorized() { s.session_status.complete(crate::xbox_session::Health::Rejected, String::new()); }
            s.status = format!("Perfil indisponível: {message}");
        }); }
    }
}

/// Traz a biblioteca inteira: títulos, tempo jogado e conquistas.
///
/// A ordem importa para a tela aparecer cedo. Os títulos chegam primeiro e já
/// são publicados — a grade enche. Tempo jogado e conquistas entram depois, em
/// cima do que já está na tela, porque são as consultas caras.
async fn load(
    shared: &Arc<Shared>,
    session: &Session,
    _index: &mut std::collections::HashMap<u64, Vec<Achievement>>,
) {
    shared.publish(|s| s.status = "verificando jogos instalados".into());

    let list = match session.client.get_games_list(&session.xuid).await {
        Ok(list) => list,
        Err(error) => {
            shared.publish(|s| {
                if error.is_unauthorized() { s.session_status.complete(crate::xbox_session::Health::Rejected, String::new()); }
                s.connecting = false;
                s.status = short(&error);
            });
            return;
        }
    };

    let mut entries: Vec<Entry> = Vec::with_capacity(list.titles.len());
    let mut ids: Vec<String> = Vec::with_capacity(list.titles.len());
    let mut scids: Vec<(String, String)> = Vec::new();
    let mut installed_packages = std::collections::HashMap::new();

    for title in list.titles {
        let (Some(id), Some(name)) = (title.title_id, title.name) else {
            continue;
        };
        if let Some(scid) = title.service_config_id.clone() {
            scids.push((id.clone(), scid));
        }
        let pfn = title.pfn.clone().unwrap_or_default();
        let launch_target = installed_packages.entry(pfn.clone())
            .or_insert_with(|| crate::installed_package::launch_target(&pfn).unwrap_or_default()).clone();
        entries.push(Entry {
            title_id: id.parse().unwrap_or(0),
            name,
            cover_url: title.display_image.clone().unwrap_or_default(),
            pfn,
            launch_target: launch_target.clone(),
            unlocked: title.achievement.as_ref().map_or(0, |a| a.current_achievements.clamp(0,u16::MAX as i32) as u16),
            total: title.achievement.as_ref().map_or(0, |a| a.total_achievements.clamp(0,u16::MAX as i32) as u16),
            ..Default::default()
        });
        if !launch_target.is_empty() { ids.push(id); }
    }

    // Semear o cache de identificadores de serviço aqui evita uma consulta por
    // título mais adiante — é a mesma economia que a ponte do Hydra faz.
    session.client.warm_scid_cache_bulk(scids);

    let published: Vec<Entry> = entries.clone();
    shared.publish(move |s| {
        s.games = published;
        s.status = "lendo tempo de jogo".into();
    });

    if !ids.is_empty() {
        if let Ok(minutes) = session.client.get_minutes_played_map(&session.xuid, &ids, None).await {
            for entry in &mut entries {
                if let Some(value) = minutes.get(&entry.title_id.to_string()) {
                    entry.minutes = (*value).clamp(0,u32::MAX as i64) as u32;
                }
            }
        }
    }
    // Contagens vêm do resumo dos títulos. A lista detalhada é buscada
    // ao abrir a ficha, sem bloquear o menu varrendo o histórico inteiro.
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
/// Baixa a arte de capa dos títulos que ainda não estão no cache.
///
/// O trabalho em si é o mesmo do catálogo e mora em `covers::fetch_and_store`;
/// aqui só se decide QUAIS endereços e como o progresso é anunciado.
async fn fetch_covers(shared: &Arc<Shared>, entries: &[Entry]) {
    let urls: Vec<String> = entries
        .iter()
        .filter(|entry| !entry.launch_target.is_empty())
        .map(|entry| entry.cover_url.clone())
        .collect();

    let cache = crate::covers::Cache::open();
    let root = cache.root().to_path_buf();

    covers_progress(shared, &urls, root).await;
}

async fn covers_progress(shared: &Arc<Shared>, urls: &[String], root: std::path::PathBuf) {
    let shared = shared.clone();
    crate::covers::fetch_and_store(
        urls,
        root,
        crate::covers::COVER_WIDTH,
        crate::covers::COVER_HEIGHT,
        move |done, total| {
            shared.publish(move |s| s.status = format!("capas {done} de {total}"));
        },
    )
    .await;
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

/// Baixa e guarda a arte das conquistas, no tamanho do ícone.
///
/// É o mesmo caminho das capas — `fetch_and_store` já resolve lotes, cache,
/// redimensionamento e BC7 — com outro tamanho e outra pasta.
async fn fetch_icons(shared: &Arc<Shared>, urls: &[String]) {
    let cache = crate::covers::Cache::icons();
    let root = cache.root().to_path_buf();
    let progress = shared.clone();

    crate::covers::fetch_and_store(
        urls,
        root,
        crate::covers::ICON_SIDE,
        crate::covers::ICON_SIDE,
        move |done, total| {
            progress.publish(move |s| s.status = format!("conquistas {done} de {total}"));
        },
    )
    .await;

    // Zerar a faixa no fim: deixar "conquistas 64 de 64" para sempre seria
    // dizer que algo ainda está acontecendo quando já acabou.
    shared.publish(|s| s.status.clear());
}

/// A mesma normalização de nome que a Steam usa deste lado.
///
/// Uma só para as duas pontas: duas normalizações diferentes casariam conjuntos
/// diferentes, e o defeito apareceria como conquista que sincroniza num sentido
/// e não no outro.
fn normalize(name: &str) -> String {
    crate::steam_account::normalize_achievement(name)
}

/// Destranca no Xbox o que a Steam já tem destrancado.
///
/// O QUE ISTO ESCREVE NÃO TEM DESFAZER. O Xbox não oferece trancar de volta:
/// uma conquista destrancada fica no perfil, com data, para sempre. Por isso
/// aqui não há nada automático — a função só roda quando alguém pediu, e só
/// age no que casou com certeza.
///
/// O CASAMENTO É PELO NOME EXIBIDO porque não há outra chave em comum: a Steam
/// identifica por `apiname` e o Xbox por um identificador próprio, e nenhum dos
/// dois publica o do outro. Sem par, a conquista entra em `unmatched` e nada
/// acontece — chutar um identificador escreveria a conquista errada no perfil
/// de alguém.
async fn sync_from_steam(
    shared: &Arc<Shared>,
    session: &Session,
    index: &std::collections::HashMap<u64, Vec<Achievement>>,
    title_id: u64,
    unlocked_names: &[String],
) -> SyncReport {
    let mut report = SyncReport::default();

    let Some(list) = index.get(&title_id) else {
        report.unmatched = unlocked_names.to_vec();
        return report;
    };

    let by_name = unique_achievement_names(list);

    let Ok(xuid) = xau_core::types::Xuid::try_from(session.xuid.as_str()) else {
        report.failed.push("identificador da conta invalido".into());
        return report;
    };
    let Ok(title) = xau_core::types::TitleId::try_from(title_id.to_string()) else {
        report.failed.push("identificador do titulo invalido".into());
        return report;
    };

    let total = unlocked_names.len();
    for (done, name) in unlocked_names.iter().enumerate() {
        let Some(Some(target)) = by_name.get(&normalize(name)) else {
            report.unmatched.push(name.clone());
            continue;
        };

        // Já obtida lá não vira uma ida à rede. É o caso comum de quem
        // sincroniza duas vezes, e escrever de novo não muda nada.
        if target.unlocked {
            report.already += 1;
            report.confirmed.push((*target).clone());
            continue;
        }

        let Ok(achievement_id) = xau_core::types::AchievementId::new(target.id.clone()) else {
            report.failed.push(name.clone());
            continue;
        };

        match session
            .client
            .unlock_achievement(&title, &xuid, &achievement_id)
            .await
        {
            Ok(_) => {
                // POST accepted is not enough for an "unlocked" badge. Read back
                // the exact achievement from the same authenticated account.
                let mut confirmed = None;
                for attempt in 0..3 {
                    if attempt > 0 { tokio::time::sleep(std::time::Duration::from_secs(2)).await; }
                    session.client.clear_achievements_cache();
                    if let Ok(response) = session.client.get_achievements_for_title(&session.xuid,&title_id.to_string()).await {
                        confirmed = response.achievements.into_iter().map(map_achievement).find(|a|a.id == target.id && a.unlocked);
                        if confirmed.is_some() { break; }
                    }
                }
                if let Some(achievement) = confirmed { report.unlocked += 1; report.confirmed.push(achievement); }
                else { report.failed.push(format!("{name}: Xbox ainda nao confirmou o desbloqueio")); }
            },
            Err(error) => {
                report.failed.push(format!("{name}: {}", short(&error)));
            }
        }

        // Uma por vez e com aviso: uma lista de sessenta conquistas leva
        // dezenas de segundos, e uma tela parada nesse tempo parece travada.
        let at = done + 1;
        shared.publish(move |s| s.status = format!("sincronizando {at} de {total}"));
    }

    report
}

fn unique_achievement_names(list: &[Achievement]) -> std::collections::HashMap<String, Option<&Achievement>> {
    let mut result = std::collections::HashMap::new();
    for achievement in list {
        let key = normalize(&achievement.name);
        if !key.is_empty() {
            result.entry(key).and_modify(|found: &mut Option<&Achievement>| {
                if found.is_some_and(|a| a.id != achievement.id) { *found = None; }
            }).or_insert(Some(achievement));
        }
    }
    result
}
#[cfg(test)]
mod bridge_regressions {
    use super::*;
    #[test]
    fn ambiguous_names_never_choose_the_first_achievement() {
        let list = vec![Achievement { id:"1".into(), name:"Vitoria!".into(), ..Default::default() },
            Achievement { id:"2".into(), name:"Vitoria".into(), ..Default::default() }];
        assert!(unique_achievement_names(&list)["vitoria"].is_none());
    }
}
