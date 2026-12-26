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
    /// Quantos por cento dos jogadores têm. Só a consulta de um título a traz.
    pub raridade: Option<f32>,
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
    /// Nome de jogo → título do Xbox achado pelo nome (0: não achou).
    pub titulos_por_nome: Vec<(String, u64)>,
    /// O código do login em andamento e onde digitá-lo. Vazio sem login em andamento.
    pub codigo: String,
    pub link: String,
    /// As contas Xbox guardadas (e-mail) e a ativa, para trocar sem apagar.
    pub contas: Vec<String>,
    pub conta_ativa: String,
    /// O perfil inteiro baixado (Xbox e RetroAchievements). `Arc` porque o retrato é
    /// clonado a cada mudança e o perfil tem dezenas de milhares de conquistas.
    pub perfil: Option<Arc<crate::perfil::Perfil>>,
    /// 0..=100 enquanto o perfil está baixando; `None` parado.
    pub perfil_pct: Option<u8>,
    /// O que o download está fazendo, ou o erro do último.
    pub perfil_etapa: String,
    /// O cartão da última pessoa pedida (`Command::FichaDe`).
    pub ficha: Option<Arc<crate::xbox_social::Ficha>>,
    /// O que "Sincronizar conquistas com o Xbox" faria agora, calculado sem destrancar.
    pub sync_plano: Option<(u64, PlanoSync)>,
}

/// O que a sincronização Steam → Xbox destrancaria, contado antes de destrancar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanoSync {
    /// Trancadas no Xbox e com par na Steam: são as que vão ser destrancadas.
    pub destrancar: usize,
    /// O gamerscore que elas somam.
    pub gamerscore: u32,
    /// Já obtidas no Xbox.
    pub ja: usize,
    /// Obtidas na Steam sem par no Xbox (nome que não casa, ou repetido lá).
    pub sem_par: usize,
}

/// O PAR PROVADO PELAS CONQUISTAS: o nome do jogo engana (World of Tanks de PC e o
/// World of Tanks Console, War Thunder com outra lista no Xbox), as listas não. Nomes em
/// comum (em inglês) sobre a lista menor; medido em 500 jogos de PC, os pares certos
/// ficam de 46% para cima e os errados em 17% ou menos, então a linha é 1/3. Uma lista
/// vazia não prova nada (`None`): a outra regra (nome por nome) continua valendo.
/// `Some(false)` quer dizer OUTRO JOGO: nada é escrito no Xbox, porque nomes genéricos
/// ("First Blood", "Completionist") casariam e destrancar não tem volta.
pub(crate) fn conquistas_batem(steam: &std::collections::HashMap<String, crate::conquistas_extra::Info>, xbox: &[Achievement]) -> Option<bool> {
    let de_steam: std::collections::HashSet<String> = steam.values().map(|i| normalize(&i.title)).filter(|n| !n.is_empty()).collect();
    let de_xbox: std::collections::HashSet<String> = xbox.iter().map(|a| normalize(&a.name)).filter(|n| !n.is_empty()).collect();
    let menor = de_steam.len().min(de_xbox.len());
    if menor == 0 { return None; }
    Some(de_steam.intersection(&de_xbox).count() * 3 >= menor)
}

const OUTRO_JOGO: &str = "o jogo do Xbox com esse nome tem outras conquistas: não é o mesmo jogo, nada foi levado";

/// Conta, sem destrancar nada, o que a sincronização faria com esta lista do Xbox.
fn planejar(list: &[Achievement], pedidas: &[(String, Option<String>)]) -> PlanoSync {
    let por_nome = unique_achievement_names(list);
    let mut p = PlanoSync::default();
    let mut vistas = std::collections::HashSet::new();
    for (nome, ingles) in pedidas {
        match achar_no_xbox(&por_nome, nome, ingles.as_deref()) {
            // Duas da Steam no mesmo par do Xbox contam uma vez.
            Some(a) if !vistas.insert(a.id.clone()) => {}
            Some(a) if a.unlocked => p.ja += 1,
            Some(a) => {
                p.destrancar += 1;
                p.gamerscore += a.gamerscore;
            }
            None => p.sem_par += 1,
        }
    }
    p
}

/* UMA CONTA XBOX SÓ. A tela inicial mostra a sessão desta thread; o jogo aberto pela loja
 * manda presença e conquistas pela conta de jogador do `xodus-cli`. Eram acertadas em
 * passos separados, e a do `xodus-cli` só ao adicionar ou trocar: a tela mostrava xDzLeoz
 * enquanto o jogo aparecia jogando em outra conta. Agora toda conexão (abrir a Vitrine,
 * adicionar, trocar) põe no `xodus-cli` a mesma conta da sessão, e diz quando não deu. */
async fn alinhar_jogador(shared: &Shared) {
    let ok = tokio::task::spawn_blocking(crate::xbox_loja::importar_jogador).await.unwrap_or(false);
    if !ok {
        shared.publish(|s| s.status = "a conta do Xbox não foi ligada aos jogos da loja: presença e conquistas podem ir para outra conta".into());
    }
}

fn publicar_contas(shared: &Shared) {
    let (contas, ativa) = crate::xbox_windows::contas();
    shared.publish(move |s| { s.contas = contas; s.conta_ativa = ativa.unwrap_or_default(); });
}

pub enum Command {
    /// Read-only validation of this exact session, without reloading the catalogue.
    CheckSession,
    Bridge(crate::achievement_watch::Earned),
    /// Como `Bridge`, para jogo sem par no histórico: o título sai do dbox.tools pelo nome.
    BridgeNamed { game: String, appid: u32, earned: crate::achievement_watch::Earned },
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
    /// Como `Achievements`, para jogo sem título conhecido (os da Microsoft Store):
    /// o título sai do nome (`resolve_title`) e volta em `titulos_por_nome`.
    AchievementsNamed(String),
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
        /// O appid da Steam e o `apiname` de cada uma (na mesma ordem dos nomes): com eles
        /// vêm os nomes em inglês, que é como o Xbox responde.
        app_id: u32,
        unlocked_ids: Vec<String>,
    },
    /// Destranca no Xbox as conquistas destes NÚMEROS do próprio Xbox (o GTA VI nos
    /// emuladores de PC: o mod guarda o número que o jogo mandaria). Sem nome para casar,
    /// sem como casar errado. Em silêncio: só a linha de estado e o diário.
    SyncIds { title_id: u64, ids: Vec<String> },
    /// Calcula o que `SyncFromSteam` destrancaria, sem destrancar (`Snapshot::sync_plano`).
    PlanoSync { title_id: u64, unlocked_names: Vec<String>, app_id: u32, unlocked_ids: Vec<String> },
    /// Passa a dizer no perfil que a pessoa está jogando este título.
    ///
    /// A mecânica inteira está em `crate::presence`. A presença em si sai de
    /// `Service::send`, sem esperar esta fila; por aqui passa o resto (o vigia).
    PresenceStart { title_id: u64 },
    /// Para de dizer.
    PresenceStop,
    /// Baixa o perfil inteiro: todos os jogos e todas as conquistas (Xbox e RetroAchievements).
    BaixarPerfil,
    /// A lista de um jogo do perfil que veio sem ela (nada obtido ainda).
    ListaPerfil { title_id: u64, x360: bool },
    /// O gamerscore, a reputação e a biografia de uma pessoa, pelo xuid. Só lê.
    FichaDe(String),
    /// Baixa a arte destes endereços para o vetor de ícones (capas e conquistas do perfil).
    IconesPerfil(Vec<String>),
}

/// Como terminou uma sincronização.
#[derive(Clone, Debug, Default)]
pub struct SyncReport {
    /// Quantas casaram e o Xbox aceitou.
    pub unlocked: usize,
    pub confirmed: Vec<Achievement>,
    /// Só as destrancadas AGORA (o Xbox confirmou depois do pedido). `confirmed` também
    /// leva as que já estavam obtidas, para a ficha; a notificação é só destas.
    pub novas: Vec<Achievement>,
    /// Quantas já estavam obtidas lá.
    pub already: usize,
    /// Nomes que não têm par no Xbox.
    pub unmatched: Vec<String>,
    /// O que o serviço recusou.
    pub failed: Vec<String>,
}

struct Shared {
    /// O runtime da thread do Xbox: as capas do perfil são baixadas nele direto, sem
    /// esperar a fila de comandos (que fica parada enquanto a conta conecta).
    rt: Mutex<Option<tokio::runtime::Handle>>,
    icones: Mutex<Option<tokio::task::JoinHandle<()>>>,
    version: AtomicU64,
    snapshot: Mutex<Snapshot>,
    notifications: Mutex<std::collections::VecDeque<crate::achievement_watch::Earned>>,
    /// As conquistas que a ponte está levando ao Xbox: (título, id da conquista). O vigia
    /// do título não as anuncia de novo (ver `bridge_one`).
    ponte: Mutex<std::collections::HashSet<(u64, String)>>,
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
    presenca: Arc<crate::presence::Presenca<Heartbeat>>,
    shared: Arc<Shared>,
}

impl Service {
    /// Sobe a thread de trabalho. Não fala com o Xbox até receber um comando.
    pub fn start() -> Self {
        let (commands, mut inbox) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            rt: Mutex::new(None),
            icones: Mutex::new(None),
            version: AtomicU64::new(0),
            snapshot: Mutex::new(Snapshot::default()),
            notifications: Mutex::new(std::collections::VecDeque::new()),
            ponte: Mutex::new(Default::default()),
        });

        let (presenca, quer) = crate::presence::Presenca::nova();
        let presenca = Arc::new(presenca);
        let presence = presenca.clone();
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("vitrine-xbox".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    // Duas já cobrem: a varredura é limitada pela rede, não por
                    // processador, e cada thread a mais só disputa cache com o
                    // desenho.
                    .worker_threads(2)
                    .thread_name("vitrine-xbox-rt")
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        worker.publish(|s| s.status = format!("sem runtime: {error}"));
                        return;
                    }
                };

                *worker.rt.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(runtime.handle().clone());
                runtime.block_on(async move {
                    let mut session: Option<Session> = None;
                    /* O índice inteiro de conquistas vive AQUI, na thread de
                     * trabalho, e nunca atravessa para a interface de uma vez.
                     * Numa conta grande são mais de cem mil entradas; copiá-las
                     * para o retrato seria dezenas de megabytes que ninguém lê.
                     * A ficha pede um título por vez. */
                    let mut index: std::collections::HashMap<u64, Vec<Achievement>> =
                        std::collections::HashMap::new();

                    /* A PRESENÇA TEM A TAREFA DELA, e não espera os comandos desta thread
                     * (ver o topo de `presence.rs`). Daqui ela só recebe a conta. */
                    let vencida = Arc::new(tokio::sync::Notify::new());
                    {
                        let (vencida, worker) = (vencida.clone(), worker.clone());
                        let mut dado = crate::presence::Dado::novo();
                        tokio::spawn(crate::presence::manter(quer, crate::presence::BASE_PERIOD, move || dado.rolar(), move |aviso| {
                            use crate::presence::{Aviso, Falha};
                            match aviso {
                                Aviso::NoAr(t) => diario(&format!("presença: jogando o título {t}")),
                                Aviso::Encerrada => diario("presença: encerrada"),
                                Aviso::Falhou(t, Falha::Vencida) => {
                                    diario(&format!("presença do título {t}: a conta venceu, renovando"));
                                    vencida.notify_one();
                                }
                                Aviso::Falhou(t, Falha::Recusada) => {
                                    diario(&format!("presença do título {t}: o Xbox não aceita presença desta conta"));
                                    worker.publish(|s| s.status = "esta conta do Xbox não mostra o jogo no perfil; entre de novo pela janela da Microsoft".into());
                                }
                                Aviso::Falhou(t, Falha::Rede(e)) => diario(&format!("presença do título {t} falhou ({e}); insistindo")),
                            }
                        }));
                    }

                    let mut achievement_task: Option<tokio::task::JoinHandle<()>> = None;
                    let mut perfil_task: Option<tokio::task::JoinHandle<()>> = None;
                    /* O G ESTIMADO DOS JOGOS (ver `g_estimado.rs`): um título de cada vez, devagar, numa
                     * tarefa à parte. Para com um jogo aberto e durante o download do perfil,
                     * que disputam os mesmos pedidos por conta. */
                    let mut g_task: Option<tokio::task::JoinHandle<()>> = None;
                    let mut g_em = tokio::time::Instant::now() + crate::g_estimado::PASSO;
                    // O perfil guardado aparece já, antes de qualquer conta conectar.
                    // (Com o G estimado, lido aqui e não no primeiro quadro.)
                    let _ = crate::g_estimado::atuais();
                    if let Some(p) = crate::perfil::carregar("") {
                        worker.publish(move |s| s.perfil = Some(Arc::new(p)));
                    }
                    /* O TOKEN DO XBOX LIVE VENCE EM CERCA DE DEZESSEIS HORAS: a cada quatro,
                     * com a conta guardada, ele é refeito em silêncio. Um temporizador
                     * de horas não acorda nada no meio do caminho. */
                    const RENOVAR: std::time::Duration = std::time::Duration::from_secs(4 * 3600);
                    let mut renovar_em = tokio::time::Instant::now() + RENOVAR;
                    let mut renovada_em: Option<tokio::time::Instant> = None;
                    // O título vigiado agora e o que já se viu dele: a renovação troca o
                    // cliente da tarefa sem perder a linha de base.
                    let mut vigiado: Option<(u64, Arc<Mutex<crate::achievement_watch::Delta>>)> = None;
                    /* O JOGO ABERTO, GUARDADO MESMO SEM CONTA (e `vigiado` também): a presença
                     * e o vigia de conquistas ligam quando ela entrar (`religar_jogo`). Antes, o
                     * jogo aberto com a conta ainda fora (a entrada falhou por rede e voltou
                     * minutos depois, ou entrou à mão) passava a sessão inteira sem "jogando" no
                     * perfil e sem aviso das conquistas do Xbox: os dois pedidos chegavam sem
                     * sessão e se perdiam. E trocar de conta no meio do jogo desligava os dois. */
                    let mut jogando: Option<u64> = None;
                    // O vigia do jogo que acabou de fechar, ainda olhando (`DESPEDIDA_DO_VIGIA`).
                    let mut saindo: Option<(u64, tokio::task::AbortHandle)> = None;
                    /* AS CONQUISTAS QUE O XBOX NÃO ACEITOU NA HORA (rede caída, token vencido,
                     * conta ainda entrando): ficam aqui e são tentadas de novo, em vez de se
                     * perderem. (conquista, tentativas já feitas). */
                    let mut pendentes: Vec<Pendente> = carregar_pendentes();
                    let mut repetir_em: Option<tokio::time::Instant> = None;
                    /* A ENTRADA QUE FALHOU POR REDE É TENTADA DE NOVO SOZINHA (2, 4, 8 e
                     * depois 15 minutos). Antes, uma falha na abertura deixava o Tungsten sem
                     * a conta do Xbox até alguém apertar "entrar". */
                    let mut reconectar_em: Option<tokio::time::Instant> = None;
                    let mut reconexoes = 0u32;
                    /* AS JÁ OBTIDAS (`SyncIds`) PEDIDAS SEM A CONTA NO AR: o pedido era largado, e
                     * elas só iam na próxima abertura do jogo com a conta já conectada. */
                    let mut ids_guardados: Option<(u64, Vec<String>)> = None;
                    loop {
                        let command = tokio::select! {
                            _ = std::future::ready(()), if session.is_some() && ids_guardados.is_some() => {
                                let Some((title_id, ids)) = ids_guardados.take() else { continue };
                                Command::SyncIds { title_id, ids }
                            }
                            command = inbox.recv() => match command { Some(c) => c, None => break },
                            _ = async { match reconectar_em { Some(quando) => tokio::time::sleep_until(quando).await, None => std::future::pending().await } } => {
                                reconectar_em = None;
                                if session.is_some() { continue; }
                                Command::Connect
                            }
                            _ = tokio::time::sleep_until(g_em) => {
                                let ocupado = |t: &Option<tokio::task::JoinHandle<()>>| t.as_ref().is_some_and(|t| !t.is_finished());
                                let andou = passo_do_g(&worker, session.as_ref(), jogando.is_none() && !ocupado(&perfil_task), ocupado(&g_task));
                                g_em = tokio::time::Instant::now() + if andou.is_some() { crate::g_estimado::PASSO } else { crate::g_estimado::OCIOSO };
                                if let Some(Some(tarefa)) = andou { g_task = Some(tarefa); }
                                continue;
                            }
                            // O Xbox disse que o token venceu (o PC dormiu, por exemplo): renova já,
                            // em vez de esperar a vez das quatro horas.
                            // Uma vez a cada cinco minutos: o Xbox recusando também o token novo, o
                            // login seria refeito sem parar.
                            _ = vencida.notified() => {
                                let agora = tokio::time::Instant::now();
                                let desde = renovada_em.map_or(agora, |t: tokio::time::Instant| t + std::time::Duration::from_secs(300));
                                renovar_em = renovar_em.min(desde.max(agora));
                                continue;
                            }
                            _ = tokio::time::sleep_until(renovar_em) => {
                                renovar_em = tokio::time::Instant::now() + RENOVAR;
                                renovada_em = Some(tokio::time::Instant::now());
                                if let Some(session) = session.as_mut() {
                                    let renovou = renovar_sessao(session).await;
                                    /* A RENOVAÇÃO QUE FALHOU ERA TENTADA SÓ QUATRO HORAS DEPOIS, e o
                                     * token dura dezesseis: três falhas seguidas (comuns nesta rede) e
                                     * a conta ficava morta até reabrir o Tungsten. */
                                    if !renovou {
                                        renovar_em = tokio::time::Instant::now() + std::time::Duration::from_secs(300);
                                        diario("a sessão do Xbox não renovou; tento de novo em 5 minutos");
                                    }
                                    if renovou {
                                        // A tarefa que vigia o título tinha o cliente velho.
                                        if let (Some(task), Some((title_id, delta))) = (achievement_task.take(), vigiado.as_ref()) {
                                            task.abort();
                                            achievement_task = Some(vigiar_titulo(session.client.clone(), session.xuid.clone(), worker.clone(), *title_id, delta.clone()));
                                        }
                                        // A presença também: com o token velho, o perfil deixava de
                                        // dizer "jogando" no meio de uma sessão longa.
                                        presence.conta(Some(Heartbeat::da(session)));
                                        acordar(&mut pendentes);
                                        repetir_em = (!pendentes.is_empty()).then(tokio::time::Instant::now);
                                    }
                                }
                                continue;
                            }
                            _ = async { match repetir_em { Some(quando) => tokio::time::sleep_until(quando).await, None => std::future::pending().await } } => {
                                repetir_em = None;
                                if let Some(session) = session.as_ref() {
                                    let agora = agora_s();
                                    let mut ficam = Vec::new();
                                    for mut p in std::mem::take(&mut pendentes) {
                                        if agora.saturating_sub(p.desde) > VALIDADE {
                                            diario(&format!("{} · {} · desisti depois de {} tentativas em 7 dias", p.earned.key, p.earned.title, p.tentativas));
                                            continue;
                                        }
                                        if p.quando > agora { ficam.push(p); continue; }
                                        let fim = levar(&worker, session, &mut index, &mut p).await;
                                        if remarcar(&mut p, fim) { ficam.push(p); }
                                    }
                                    pendentes = ficam;
                                    gravar_pendentes(&pendentes);
                                    repetir_em = proxima_tentativa(&pendentes);
                                }
                                continue;
                            }
                        };
                        match command {
                            Command::SignOut => {
                                crate::xbox_conta::sair();
                                crate::xbox_windows::sair();
                                presence.conta(None);
                                if let Some(task) = achievement_task.take() { task.abort(); }
                                session = None;
                                index.clear();
                                /* A RECONEXÃO MARCADA MORRE AQUI: minutos depois de a pessoa sair, a
                                 * entrada era tentada de novo, sozinha. */
                                reconectar_em = None;
                                reconexoes = 0;
                                ids_guardados = None;
                                worker.publish(|s| { *s = Snapshot::default(); s.status = "conta do Xbox esquecida".into(); });
                                publicar_contas(&worker);
                            }
                            Command::ForgetAccount(nome) => {
                                let r = crate::xbox_windows::esquecer(&nome);
                                worker.publish(move |s| s.status = match r { Ok(()) => format!("{nome} tirada das contas Xbox"), Err(e) => short(&e) });
                                publicar_contas(&worker);
                            }
                            Command::AddAccount | Command::UseAccount(_) => {
                                // O vigia segue até a conta nova entrar: a troca pode falhar.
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
                                        match crate::xbox_windows::entrar_pela_janela_com(true).await {
                                            Ok(Some(xauth)) => sessao_de(&worker, xauth).await,
                                            Ok(None) => Err(xau_core::Error::other("login cancelado")),
                                            Err(e) => Err(e),
                                        }
                                    }
                                };
                                match resultado {
                                    Ok(new) => {
                                        // Antes de carregar a conta: com muitas capas, isso leva minutos.
                                        presence.conta(Some(Heartbeat::da(&new)));
                                        religar_jogo(&worker, &new, &mut vigiado, &mut achievement_task);
                                        index.clear();
                                        // Adicionada de novo, a conta volta para a loja também.
                                        if matches!(command, Command::AddAccount) {
                                            if let Some(ativa) = crate::xbox_windows::contas().1 { crate::xbox_loja::lembrar_removida(&ativa, false); }
                                        }
                                        alinhar_jogador(&worker).await;
                                        load(&worker, &new, &mut index).await;
                                        session = Some(new);
                                        /* COMO NO Connect: sem isto, com a conta antes fora (a entrada tinha
                                         * falhado), as conquistas guardadas esperavam a renovação, quatro
                                         * horas depois, e a reconexão marcada seguia de pé. */
                                        reconectar_em = None;
                                        reconexoes = 0;
                                        renovar_em = tokio::time::Instant::now() + RENOVAR;
                                        acordar(&mut pendentes);
                                        repetir_em = (!pendentes.is_empty()).then(tokio::time::Instant::now);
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
                                // O mesmo jogo aberto de novo logo depois de fechar: o vigia novo
                                // assume (os dois avisariam a mesma conquista).
                                if let Some((titulo, despedida)) = saindo.take() {
                                    if titulo == title_id { despedida.abort(); }
                                }
                                let delta: Arc<Mutex<crate::achievement_watch::Delta>> = Arc::default();
                                if let Some(session) = session.as_ref() {
                                    achievement_task = Some(vigiar_titulo(session.client.clone(), session.xuid.clone(), worker.clone(), title_id, delta.clone()));
                                }
                                // Sem conta agora, fica guardado: liga quando ela entrar.
                                vigiado = Some((title_id, delta));
                            }
                            command @ (Command::Bridge(_) | Command::BridgeNamed { .. }) => {
                                let mut p = match command {
                                    Command::Bridge(earned) => Pendente::nova(earned, String::new(), 0),
                                    Command::BridgeNamed { game, appid, earned } => Pendente::nova(earned, game, appid),
                                    _ => unreachable!(),
                                };
                                /* SEM SESSÃO AGORA (a conta ainda entrando, ou caiu): fica para
                                 * depois. Antes, a conquista de jogo sem par no histórico era
                                 * largada aqui em silêncio. */
                                let fim = match session.as_ref() {
                                    Some(session) => levar(&worker, session, &mut index, &mut p).await,
                                    None => { diario(&format!("{} · {} · sem conta do Xbox conectada, guardada", p.earned.key, p.earned.title)); Ponte::Falhou }
                                };
                                if remarcar(&mut p, fim) {
                                    guardar_pendente(&mut pendentes, p);
                                    if session.is_some() { repetir_em = proxima_tentativa(&pendentes); }
                                }
                            }
                            Command::Connect => {
                                // O vigia segue até a conta entrar: a entrada pode falhar.
                                worker.publish(|s| {
                                    s.connecting = true;
                                    s.session_status.checking = true;
                                    s.status = "entrando na conta do Xbox".into();
                                });
                                match connect(&worker).await {
                                    Ok(new) => {
                                        // Antes de carregar a conta: com muitas capas, isso leva minutos.
                                        presence.conta(Some(Heartbeat::da(&new)));
                                        religar_jogo(&worker, &new, &mut vigiado, &mut achievement_task);
                                        index.clear();
                                        alinhar_jogador(&worker).await;
                                        load(&worker, &new, &mut index).await;
                                        session = Some(new);
                                        reconectar_em = None;
                                        reconexoes = 0;
                                        renovar_em = tokio::time::Instant::now() + RENOVAR;
                                        // A conta entrou: o que ficou esperando vai agora.
                                        acordar(&mut pendentes);
                                        repetir_em = (!pendentes.is_empty()).then(tokio::time::Instant::now);
                                    }
                                    Err(error) => {
                                        if crate::xbox_windows::falha_de_rede(&error.to_string()) {
                                            let espera = [120u64, 240, 480, 900][reconexoes.min(3) as usize];
                                            reconexoes += 1;
                                            reconectar_em = Some(tokio::time::Instant::now() + std::time::Duration::from_secs(espera));
                                            diario(&format!("a conta do Xbox não entrou (rede); tento de novo em {} min", espera / 60));
                                        }
                                        worker.publish(|s| {
                                            s.connecting = false;
                                            s.session_status.checking = false;
                                            s.status = short(&error);
                                        })
                                    }
                                }
                                publicar_contas(&worker);
                            }
                            Command::BaixarPerfil => {
                                if perfil_task.as_ref().is_some_and(|t| !t.is_finished()) { continue; }
                                let xbox = session.as_ref().map(|s| (s.client.clone(), s.xuid.clone()));
                                let worker = worker.clone();
                                worker.publish(|s| { s.perfil_pct = Some(0); s.perfil_etapa = "começando".into(); });
                                perfil_task = Some(tokio::spawn(async move {
                                    let w = worker.clone();
                                    let ultimo = Arc::new(std::sync::atomic::AtomicU8::new(0));
                                    let progresso = move |pct: u8, etapa: &str| {
                                        // Só publica quando a porcentagem anda: o retrato é clonado a cada publicação.
                                        if ultimo.swap(pct, Ordering::Relaxed) != pct || pct == 100 {
                                            let etapa = etapa.to_owned();
                                            w.publish(move |s| { s.perfil_pct = Some(pct); s.perfil_etapa = etapa; });
                                        }
                                    };
                                    match crate::perfil::baixar_tudo(xbox, progresso).await {
                                        Ok(p) => {
                                            // As capas, as dos jogos jogados por último primeiro.
                                            let capas: Vec<String> = p.jogos.iter().chain(p.retro.iter()).map(|j| j.imagem.clone()).filter(|u| !u.is_empty()).collect();
                                            let p = Arc::new(p);
                                            worker.publish(move |s| { s.perfil = Some(p); s.perfil_pct = None; s.perfil_etapa.clear(); });
                                            let root = crate::covers::Cache::icons().root().to_path_buf();
                                            let w = worker.clone();
                                            crate::covers::fetch_and_store(&capas, root, crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, move |feitas, total| {
                                                if feitas % 16 == 0 || feitas == total { w.publish(|_| {}); }
                                            }).await;
                                            worker.publish(|_| {});
                                        }
                                        Err(e) => worker.publish(move |s| { s.perfil_pct = None; s.perfil_etapa = e; }),
                                    }
                                }));
                            }
                            Command::ListaPerfil { title_id, x360 } => {
                                let Some(session) = session.as_ref() else { continue };
                                let lista = crate::perfil::lista_do_jogo(&session.client, &session.xuid, title_id, x360).await;
                                if lista.is_empty() { continue; }
                                if let Some(g) = crate::g_estimado::da_lista(&lista) { crate::g_estimado::anotar(title_id, Some(g)); }
                                let icones: Vec<String> = lista.iter().map(|c| c.icone.clone()).filter(|u| !u.is_empty()).collect();
                                let atual = worker.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).perfil.clone();
                                if let Some(atual) = atual {
                                    let mut novo = (*atual).clone();
                                    if let Some(j) = novo.jogos.iter_mut().find(|j| j.title_id == title_id) {
                                        j.conquistas = lista;
                                    }
                                    crate::perfil::guardar(&novo);
                                    let novo = Arc::new(novo);
                                    worker.publish(move |s| s.perfil = Some(novo));
                                }
                                let root = crate::covers::Cache::icons().root().to_path_buf();
                                crate::covers::fetch_and_store(&icones, root, crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, |_, _| {}).await;
                                worker.publish(|_| {});
                            }
                            Command::FichaDe(xuid) => {
                                let Some((client, eu)) = session.as_ref().map(|s| (s.client.clone(), s.xuid == xuid)) else { continue };
                                let worker = worker.clone();
                                tokio::spawn(async move {
                                    let Ok(Ok(perfil)) = tokio::time::timeout(std::time::Duration::from_secs(10), client.get_profile(&xuid)).await else { return };
                                    let Some(mut f) = ficha_de(&perfil, &xuid) else { return };
                                    let pronta = f.clone();
                                    worker.publish(move |s| s.ficha = Some(Arc::new(pronta)));
                                    // Do amigo, o cartão mostra ainda o último jogo e as últimas conquistas nele.
                                    if eu { return; }
                                    if let Some((jogo, arte, conquistas)) = ultimo_jogo_de(client.xauth(), &xuid).await {
                                        (f.jogo, f.jogo_arte, f.conquistas) = (jogo, arte, conquistas);
                                        worker.publish(move |s| s.ficha = Some(Arc::new(f)));
                                    }
                                });
                            }
                            Command::IconesPerfil(urls) => baixar_icones_perfil(&worker, urls),
                            Command::Refresh => {
                                if let Some(session) = session.as_ref() {
                                    refresh_profile(&worker, &session.client, &session.xuid).await;
                                    load(&worker, session, &mut index).await;
                                }
                            }
                            Command::PlanoSync { title_id, unlocked_names, app_id, unlocked_ids } => {
                                let Some(session) = session.as_ref() else { continue };
                                refresh_achievements(&worker, session, &mut index, title_id).await;
                                let ingles = nomes_em_ingles(app_id).await;
                                let pedidas: Vec<(String, Option<String>)> = unlocked_names.iter().enumerate()
                                    .map(|(i, n)| (n.clone(), unlocked_ids.get(i).and_then(|id| ingles.get(id)).map(|info| info.title.clone())))
                                    .collect();
                                let outro = index.get(&title_id).and_then(|l| conquistas_batem(&ingles, l)) == Some(false);
                                /* SEM A LISTA NÃO HÁ PLANO: um plano de "0 a destrancar" travava o botão
                                 * por causa de uma consulta que falhou. */
                                let Some(lista) = index.get(&title_id) else { continue };
                                let plano = if outro { PlanoSync { sem_par: pedidas.len(), ..Default::default() } } else { planejar(lista, &pedidas) };
                                worker.publish(move |s| s.sync_plano = Some((title_id, plano)));
                            }
                            Command::SyncIds { title_id, ids } => {
                                let Some(session) = session.as_ref() else { ids_guardados = Some((title_id, ids)); continue };
                                refresh_achievements(&worker, session, &mut index, title_id).await;
                                let Some(lista) = index.get(&title_id) else {
                                    diario(&format!("título {title_id} · o Xbox não entregou a lista, {} conquistas ficam para a próxima", ids.len()));
                                    continue;
                                };
                                let pedidas: Vec<(String, Option<String>)> = ids.iter().filter_map(|id| nome_do_numero(lista, id)).map(|n| (n, None)).collect();
                                if pedidas.is_empty() { continue; }
                                let report = sync_from_steam(&worker, session, &index, title_id, &pedidas).await;
                                if let Some(list) = index.get_mut(&title_id) {
                                    for c in &report.confirmed { for a in list.iter_mut() { if a.id == c.id { a.unlocked = true; } } }
                                }
                                let (novas, ja, falhas) = (report.unlocked, report.already, report.failed.len());
                                diario(&format!("título {title_id} · pelos números: {novas} destrancadas, {ja} já estavam, {falhas} falharam{}",
                                    if falhas > 0 { format!(" ({})", report.failed.join(", ")) } else { String::new() }));
                                if novas > 0 || falhas > 0 {
                                    worker.publish(move |s| s.status = if falhas > 0 { format!("Xbox: {novas} conquistas levadas, {falhas} não confirmadas") } else { format!("Xbox: {novas} conquistas levadas") });
                                }
                            }
                            Command::SyncFromSteam {
                                title_id,
                                unlocked_names,
                                app_id,
                                unlocked_ids,
                            } => {
                                let Some(session) = session.as_ref() else {
                                    worker.publish(|s| {
                                        s.status = "conecte a conta do Xbox antes".into()
                                    });
                                    continue;
                                };
                                refresh_achievements(&worker, session, &mut index, title_id).await;
                                if !index.contains_key(&title_id) {
                                    // Antes saía "nenhuma das N casou com o Xbox", como se não houvesse par.
                                    worker.publish(|s| s.status = "o Xbox não entregou as conquistas deste jogo agora: tente de novo".into());
                                    continue;
                                }
                                /* O XBOX RESPONDE EM INGLÊS (en-US) e a Steam no idioma do
                                 * cliente: com a Steam em português, nada casava pelo nome.
                                 * O nome em inglês de cada uma vem da página pública da Steam. */
                                let ingles = nomes_em_ingles(app_id).await;
                                let pedidas: Vec<(String, Option<String>)> = unlocked_names
                                    .iter()
                                    .enumerate()
                                    .map(|(i, n)| (n.clone(), unlocked_ids.get(i).and_then(|id| ingles.get(id)).map(|info| info.title.clone())))
                                    .collect();
                                if index.get(&title_id).and_then(|l| conquistas_batem(&ingles, l)) == Some(false) {
                                    worker.publish(|s| s.status = OUTRO_JOGO.into());
                                    continue;
                                }
                                let report = sync_from_steam(
                                    &worker,
                                    session,
                                    &index,
                                    title_id,
                                    &pedidas,
                                )
                                .await;

                                /* A LISTA NA TELA PRECISA REFLETIR O QUE
                                 * ACONTECEU. Sem isto a ficha continuaria
                                 * mostrando trancado o que acabou de ser
                                 * destrancado, e a pessoa apertaria de novo. */
                                /* CADA CONQUISTA DESTRANCADA AVISA, como se tivesse sido ganha
                                 * agora: a mesma notificação do jogo, uma atrás da outra. Antes
                                 * a sincronização só dizia "N destrancadas" na linha de estado. */
                                if !report.novas.is_empty() {
                                    let mut queue = worker.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                                    // Até 5 uma a uma; o resto num aviso só (40 em fila levariam minutos).
                                    const UMA_A_UMA: usize = 5;
                                    for a in report.novas.iter().take(UMA_A_UMA) {
                                        queue.push_back(crate::achievement_watch::Earned {
                                            key: format!("xbox:{title_id}:{}", a.id), title: a.name.clone(), description: a.description.clone(),
                                            icon_url: a.icon_url.clone(), xbox_title: Some(title_id), xbox_account: session.xuid.clone(),
                                            xbox_confirmed: true, gamerscore: a.gamerscore,
                                        });
                                    }
                                    let resto = &report.novas[report.novas.len().min(UMA_A_UMA)..];
                                    if !resto.is_empty() {
                                        queue.push_back(crate::achievement_watch::Earned {
                                            key: format!("xbox:{title_id}:sincronizadas"),
                                            title: format!("Mais {} conquistas destrancadas", resto.len()),
                                            description: resto.iter().take(3).map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
                                                + if resto.len() > 3 { "…" } else { "" },
                                            icon_url: resto[0].icon_url.clone(), xbox_title: Some(title_id), xbox_account: session.xuid.clone(),
                                            xbox_confirmed: true, gamerscore: resto.iter().map(|a| a.gamerscore).sum(),
                                        });
                                    }
                                    drop(queue);
                                    crate::wake::notify();
                                }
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
                                if let Some(list) = index.get(&title_id) {
                                    let plano = planejar(list, &pedidas);
                                    worker.publish(move |s| s.sync_plano = Some((title_id, plano)));
                                }
                            }
                            Command::PresenceStart { title_id } => {
                                // Guardado: com a conta ainda fora, liga quando ela entrar.
                                jogando = Some(title_id);
                                /* SEM CONTA NÃO ACONTECE NADA, e isso é uma
                                 * linha de estado e não um erro: a pessoa pode
                                 * usar a Vitrine inteira sem nunca ter
                                 * conectado o Xbox, e abrir um jogo não pode
                                 * virar uma reclamação por causa disso. */
                                if session.is_none() && reconectar_em.is_none() {
                                    worker.publish(|s| {
                                        s.status =
                                            "conecte a conta do Xbox para aparecer jogando".into()
                                    });
                                }
                            }
                            Command::PresenceStop => {
                                /* AS CONQUISTAS DOS ÚLTIMOS SEGUNDOS: o Xbox só mostra a conquista
                                 * alguns segundos depois de o jogo dá-la, e o vigia olha de 6 em
                                 * 6 s; parado na hora, a ganha logo antes de fechar passava sem
                                 * aviso. Ele fica mais um pouco, como os vigias da Steam, dos
                                 * repacks e dos emuladores (`DESPEDIDA` no main.rs). */
                                if let Some(task) = achievement_task.take() {
                                    saindo = vigiado.as_ref().map(|(titulo, _)| (*titulo, task.abort_handle()));
                                    tokio::spawn(async move {
                                        tokio::time::sleep(DESPEDIDA_DO_VIGIA).await;
                                        task.abort();
                                    });
                                }
                                vigiado = None;
                                jogando = None;
                            }
                            pedido @ (Command::Achievements(_) | Command::AchievementsNamed(_)) => {
                                let title_id = match pedido {
                                    Command::AchievementsNamed(nome) => {
                                        let id = resolve_title(&nome).await.unwrap_or(0);
                                        worker.publish(move |s| {
                                            s.titulos_por_nome.retain(|(n, _)| *n != nome);
                                            s.titulos_por_nome.push((nome, id));
                                        });
                                        id
                                    }
                                    Command::Achievements(id) => id,
                                    _ => 0,
                                };
                                if title_id != 0 {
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
                                // As obtidas sozinhas servem para olhar, não para contar.
                                let inteira = !list.is_empty();
                                if let (false, Some(session)) = (inteira, session.as_ref()) { list = so_as_obtidas(session, title_id).await; }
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
                                    if inteira { contar_no_jogo(&mut s.games, title_id, &list); }
                                    s.achievements_of = title_id;
                                    s.achievements = list;
                                });

                                if !icons.is_empty() {
                                    fetch_icons(&worker, &icons).await;
                                }
                                }
                            }
                        }
                    }
                });
            })
            .expect("não consegui criar a thread do Xbox");

        Self { commands, presenca, shared }
    }

    pub fn account_id(&self) -> String {
        self.shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).xuid.clone()
    }
    pub fn notification(&self) -> Option<crate::achievement_watch::Earned> {
        self.shared.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front()
    }
    pub fn send(&self, command: Command) {
        match command {
            Command::IconesPerfil(urls) => baixar_icones_perfil(&self.shared, urls),
            command => {
                match command {
                    Command::PresenceStart { title_id } => self.presenca.jogo(Some(title_id)),
                    Command::PresenceStop => self.presenca.jogo(None),
                    _ => {}
                }
                let _ = self.commands.send(command);
            }
        }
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

/// Baixa as capas e ícones que o painel do perfil mostra agora. Só o pedido mais novo
/// importa: a pessoa já passou do anterior.
fn baixar_icones_perfil(shared: &Arc<Shared>, urls: Vec<String>) {
    let Some(rt) = shared.rt.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() else { return };
    let w = shared.clone();
    let tarefa = rt.spawn(async move {
        let root = crate::covers::Cache::icons().root().to_path_buf();
        let p = w.clone();
        crate::covers::fetch_and_store(&urls, root, crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, move |_, _| p.publish(|_| {})).await;
    });
    if let Some(velha) = shared.icones.lock().unwrap_or_else(std::sync::PoisonError::into_inner).replace(tarefa) {
        velha.abort();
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
/// O cliente é clonado porque a presença vive fora da fila de comandos. É `Arc`, então o
/// clone é um contador.
struct Heartbeat {
    client: Arc<XboxClient>,
    xuid: String,
}

impl Heartbeat {
    fn da(session: &Session) -> Arc<Self> {
        Arc::new(Self { client: session.client.clone(), xuid: session.xuid.clone() })
    }
}

/// O erro do serviço, no que a presença precisa saber dele.
fn falha_da_presenca(erro: xau_core::Error) -> crate::presence::Falha {
    use crate::presence::Falha;
    match &erro {
        e if e.is_unauthorized() => Falha::Vencida,
        xau_core::Error::HttpStatus { status, .. } if status.as_u16() == 403 => Falha::Recusada,
        e => Falha::Rede(short(e)),
    }
}

impl crate::presence::Conta for Heartbeat {
    fn xuid(&self) -> &str { &self.xuid }
    fn bater(&self, title_id: u64) -> crate::presence::Futuro<'_> {
        // O serviço recebe o título como texto decimal, que é a forma em que
        // ele aparece em toda a API do Xbox.
        let title = title_id.to_string();
        Box::pin(async move { self.client.send_heartbeat(&self.xuid, &title).await.map_err(falha_da_presenca) })
    }
    fn encerrar(&self) -> crate::presence::Futuro<'_> {
        Box::pin(async move { self.client.stop_heartbeat(&self.xuid).await.map_err(falha_da_presenca) })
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
        /* A REDE NÃO RESPONDEU: a conta guardada continua boa. Abrir a janela do login
         * aqui pedia a senha de quem já estava conectado (e a janela também precisa da
         * rede); quem chamou tenta de novo sozinho. */
        Err(error) if crate::xbox_windows::falha_de_rede(&error.to_string()) => return Err(error),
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

/// O pacote de moldes de eventos do XAU oficial (`Events-Data/Events.zip`),
/// em `%LOCALAPPDATA%\\Vitrine\\xbox-eventos`, renovado uma vez por semana.
async fn events_bundle() -> Option<Arc<xau_core::events::EventsBundle>> {
    let dir = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)?.join("Vitrine").join("xbox-eventos");
    let velho = dir
        .join("Data.json")
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age > std::time::Duration::from_secs(7 * 24 * 3600));
    if velho {
        // Baixa o novo à parte: sem rede, o antigo continua valendo.
        let novo = dir.with_extension("novo");
        let _ = std::fs::remove_dir_all(&novo);
        if xau_core::events::EventsBundle::load_or_download(&novo).await.is_ok() {
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::rename(&novo, &dir);
        }
    }
    match xau_core::events::EventsBundle::load_or_download(&dir).await {
        Ok(bundle) => Some(Arc::new(bundle)),
        Err(error) => { eprintln!("xbox: moldes de eventos indisponíveis ({error})"); None }
    }
}

/// O cliente do Xbox Live de uma sessão, com o caminho das conquistas por eventos (os
/// moldes e o token deles) quando há. Devolve também quantos jogos os moldes cobrem.
///
/// UM LUGAR SÓ, PARA A ENTRADA E PARA A RENOVAÇÃO: a renovação montava um cliente
/// sem os eventos, e depois dela nenhum jogo que só aceita telemetria destrancava mais.
/// As conquistas de um título pela conta de PC guardada, sem abrir a sessão. SÓ LÊ. `None`: sem
/// conta, sem rede, ou o Xbox não trouxe a lista.
pub(crate) async fn lista_da_conta(titulo: u64) -> Option<Vec<Achievement>> {
    let xauth = crate::xbox_windows::renovar().await.ok()??;
    let (xauth, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.ok()??;
    let client = XboxClient::new(XboxClientOptions { xauth, ..Default::default() }).ok()?;
    let r = client.get_achievements_for_title(perfil.xuid.as_deref()?, &titulo.to_string()).await.ok()?;
    Some(do_titulo_lista(r.achievements, titulo)).filter(|l| !l.is_empty())
}

/// Como se acha o jogo no Xbox: pelo número dele, ou pelo nome.
pub(crate) enum NoXbox { Numero(u64), Nome(String) }

/// Quantos minutos a conta tem em cada um destes jogos no Xbox, na mesma ordem (0: não jogou lá,
/// ou o jogo não existe lá). SÓ LÊ. `None`: sem conta ou sem rede. Bloqueia.
pub(crate) fn minutos_da_conta(jogos: &[NoXbox]) -> Option<Vec<u32>> {
    if jogos.is_empty() || !crate::xbox_windows::tem_conta() { return None; }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    rt.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(180), async {
        let xauth = crate::xbox_windows::renovar().await.ok()??;
        let (xauth, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.ok()??;
        let client = XboxClient::new(XboxClientOptions { xauth, ..Default::default() }).ok()?;
        let mut titulos = Vec::with_capacity(jogos.len());
        for j in jogos {
            titulos.push(match j { NoXbox::Numero(n) => *n, NoXbox::Nome(n) => resolve_title(n).await.unwrap_or(0) }.to_string());
        }
        let mut ids: Vec<String> = titulos.iter().filter(|t| *t != "0").cloned().collect();
        ids.sort();
        ids.dedup();
        let mapa = if ids.is_empty() { Default::default() } else { client.get_minutes_played_map(perfil.xuid.as_deref()?, &ids, None).await.ok()? };
        Some(titulos.iter().map(|t| mapa.get(t).map_or(0, |m| (*m).clamp(0, u32::MAX as i64) as u32)).collect())
    }).await.ok()? })
}

/// Uma conquista da lista de um jogo de Xbox 360: nome, descrição, se é secreta, a imagem e
/// quantos por cento dos jogadores a têm.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Do360 { pub numero: u64, pub nome: String, pub descricao: String, pub secreta: bool, pub imagem: String, pub raridade: Option<f32> }

/// A lista oficial de um jogo de Xbox 360, pelo número que está no próprio arquivo do jogo. SÓ LÊ.
/// `None`: sem conta ou sem rede. Bloqueia.
pub(crate) fn lista_do_360(titulo: u32) -> Option<Vec<Do360>> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    rt.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(90), async {
        let xauth = crate::xbox_windows::renovar().await.ok()??;
        let (xauth, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.ok()??;
        let url = xau_core::xbox::constants::query_achievements_360_url(perfil.xuid.as_deref()?, &titulo.to_string());
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().ok()?;
        let r = http.get(url).header("authorization", xauth).header("x-xbl-contract-version", "3").header("accept-language", "pt-BR").send().await.ok()?;
        Some(ler_360(titulo, &r.error_for_status().ok()?.json::<serde_json::Value>().await.ok()?))
    }).await.ok()? })
}

/// A imagem de cada uma fica num endereço feito do número do jogo e do da imagem, em hexadecimal.
fn ler_360(titulo: u32, v: &serde_json::Value) -> Vec<Do360> {
    v["achievements"].as_array().into_iter().flatten().filter_map(|a| {
        let texto = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
        let descricao = Some(texto("lockedDescription")).filter(|d| !d.is_empty()).unwrap_or_else(|| texto("description"));
        Some(Do360 {
            numero: a["id"].as_u64()?, nome: Some(texto("name")).filter(|n| !n.is_empty())?, descricao, secreta: a["isSecret"] == true,
            imagem: a["imageId"].as_u64().filter(|i| *i != 0).map(|i| format!("https://image-ssl.xboxlive.com/global/t.{titulo:08x}/ach/0/{i:x}")).unwrap_or_default(),
            raridade: a["rarity"]["currentPercentage"].as_f64().map(|p| p as f32),
        })
    }).collect()
}

/// As imagens que o Xbox tem para as conquistas deste jogo que vieram SEM IMAGEM, na ordem de
/// `nomes` (o nome em português e o em inglês; vazio: não se sabe). Bloqueia e só lê.
pub(crate) fn imagens_para(jogo: &str, nomes: &[(String, String)]) -> Vec<Option<String>> {
    let lista = tokio::runtime::Builder::new_current_thread().enable_all().build().ok().and_then(|rt| rt.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(90), async { lista_da_conta(resolve_title(jogo).await.filter(|t| *t != 0)?).await }).await.ok()?
    }));
    casar_imagens(&lista.unwrap_or_default(), nomes)
}

/// Nome por nome, e só se as listas são do MESMO JOGO (a regra de `conquistas_batem`: um terço
/// da menor). Nome repetido no Xbox não diz qual é, e fica sem.
fn casar_imagens(xbox: &[Achievement], nomes: &[(String, String)]) -> Vec<Option<String>> {
    let por_nome = unique_achievement_names(xbox);
    let pares: Vec<Option<&Achievement>> = nomes.iter().map(|(pt, en)| achar_no_xbox(&por_nome, pt, Some(en))).collect();
    let menor = xbox.len().min(nomes.len());
    if menor == 0 || pares.iter().flatten().count() * 3 < menor { return vec![None; nomes.len()]; }
    pares.into_iter().map(|a| a.map(|a| a.icon_url.clone()).filter(|u| u.starts_with("http"))).collect()
}

async fn cliente_da_sessao(xauth: String) -> Result<(XboxClient, Option<usize>), xau_core::Error> {
    let events_bundle = events_bundle().await;
    let events_token = match crate::xbox_windows::token_de_eventos(&xauth).await {
        Ok(token) => token,
        Err(error) => { eprintln!("xbox: token de eventos indisponível ({error})"); None }
    };
    if events_bundle.is_some() && events_token.is_none() {
        // Sem aviso, os jogos que só aceitam eventos falhavam um a um sem ninguém saber por quê.
        diario("conquistas por eventos desligadas nesta sessão: o Xbox não deu o token de eventos");
    }
    let eventos = (events_bundle.is_some() && events_token.is_some()).then(|| events_bundle.as_ref().map_or(0, |b| b.supported_titles().len()));
    let client = XboxClient::new(XboxClientOptions { xauth, events_bundle, events_token, ..Default::default() })?;
    Ok((client, eventos))
}

/// Refaz o token da sessão aberta. `true` quando o cliente foi trocado.
///
/// PELA MESMA CONTA DA SESSÃO, CONFERIDO. A renovação pedia o token só à conta "por
/// código" (`xbox_conta`), que é a reserva antiga: quem entrou pela janela da Microsoft
/// (a conta de PC Windows, o caso normal) NUNCA era renovado, e o token vencia em
/// cerca de dezesseis horas com o Tungsten aberto — dali em diante nenhuma conquista
/// ia para o Xbox. E, com um arquivo velho da conta por código no disco, a renovação
/// trocava o cliente por um DESSA conta: sem presença, sem eventos, e podendo ser outra
/// pessoa. Agora a ordem é a da entrada (PC Windows primeiro), e o token só entra se o
/// Xbox disser que é do mesmo xuid.
async fn renovar_sessao(session: &mut Session) -> bool {
    // A reserva (a conta por código) só é pedida se a de PC Windows não serviu.
    for reserva in [false, true] {
        let pedido = if reserva { crate::xbox_conta::renovar().await } else { crate::xbox_windows::renovar().await };
        let Ok(Some(xauth)) = pedido else { continue };
        let Ok(Some((token, perfil))) = validate::validate_candidates(std::iter::once(xauth), 1).await else { continue };
        if perfil.xuid.as_deref() != Some(session.xuid.as_str()) {
            continue;
        }
        if let Ok((client, _)) = cliente_da_sessao(token).await {
            session.client = Arc::new(client);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod renovacao {
    use super::*;

    /// AO VIVO, SÓ LÊ: confere cada par pelas CONQUISTAS, a prova que não depende do nome.
    /// A lista em inglês da Steam contra a do título no Xbox (pela conta de PC guardada):
    /// nomes em comum sobre a lista menor. `VITRINE_PARES` é a saída de
    /// `paridade_com_o_xbox`; a resposta sai em `<arquivo>.conquistas.tsv`.
    /// Só leitura: como o Xbox descreve as conquistas do GTA VI (SCID, tipo de progresso).
    #[test]
    #[ignore]
    fn gta6_no_xbox() {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta de PC Windows guardada");
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("o Xbox recusou o token");
            let xuid = perfil.xuid.clone().unwrap();
            let (client, _) = cliente_da_sessao(token).await.unwrap();
            eprintln!("SCID: {:?}", client.resolve_service_config_id(&xuid, "2035456122").await);
            eprintln!("por eventos: {}", client.is_event_based_title("2035456122"));
            let r = reqwest::Client::new()
                .get(format!("https://achievements.xboxlive.com/users/xuid({xuid})/achievements?titleId=2035456122&maxItems=3"))
                .header("authorization", client.xauth()).header("x-xbl-contract-version", "2").header("accept-language", "en-US")
                .send().await.unwrap();
            eprintln!("{}", r.status());
            eprintln!("{}", r.text().await.unwrap().chars().take(4000).collect::<String>());
        });
    }

    #[test]
    #[ignore]
    fn paridade_pelas_conquistas() {
        let entrada = std::env::var("VITRINE_PARES").unwrap();
        let pares: Vec<(u32, String, u64, String)> = std::fs::read_to_string(&entrada).unwrap().lines().filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            Some((c.first()?.parse().ok()?, c.get(1)?.to_string(), c.get(2)?.parse().ok()?, c.get(3).unwrap_or(&"").to_string()))
        }).collect();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
        let saida = rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta de PC Windows guardada");
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("o Xbox recusou o token");
            let xuid = perfil.xuid.clone().unwrap();
            let (client, _) = cliente_da_sessao(token).await.unwrap();
            let client = Arc::new(client);
            let vagas = Arc::new(tokio::sync::Semaphore::new(2));
            let mut tarefas = Vec::new();
            for (appid, nome, titulo, casado) in pares {
                let (vagas, client, xuid) = (vagas.clone(), client.clone(), xuid.clone());
                tarefas.push(tokio::spawn(async move {
                    let _vaga = vagas.acquire_owned().await.unwrap();
                    let steam: std::collections::HashSet<String> = tokio::task::spawn_blocking(move || crate::conquistas_extra::steam_schema_lang(appid, "english"))
                        .await.unwrap_or_default().values().map(|i| normalize(&i.title)).filter(|n| !n.is_empty()).collect();
                    let mut xbox = None;
                    for _ in 0..3 {
                        match client.get_achievements_for_title(&xuid, &titulo.to_string()).await {
                            Ok(r) => { xbox = Some(do_titulo_lista(r.achievements, titulo)); break; }
                            Err(_) => tokio::time::sleep(std::time::Duration::from_secs(10)).await,
                        }
                    }
                    let (n_xbox, comuns) = match &xbox {
                        Some(lista) => {
                            let nomes: std::collections::HashSet<String> = lista.iter().map(|a| normalize(&a.name)).filter(|n| !n.is_empty()).collect();
                            (nomes.len().to_string(), steam.intersection(&nomes).count())
                        }
                        None => ("ERRO".into(), 0),
                    };
                    let menor = steam.len().min(n_xbox.parse().unwrap_or(0));
                    let veredito = if menor == 0 { "sem como provar" }
                        else if comuns * 3 >= menor { "MESMO JOGO" }
                        else if comuns == 0 { "ERRADO" } else { "duvida" };
                    format!("{appid}\t{nome}\t{titulo}\t{casado}\t{}\t{n_xbox}\t{comuns}\t{veredito}\n", steam.len())
                }));
            }
            let mut s = String::new();
            for t in tarefas { s.push_str(&t.await.unwrap()); }
            s
        });
        std::fs::write(format!("{entrada}.conquistas.tsv"), saida).unwrap();
    }

    /// AO VIVO, SÓ LÊ: o par do Xbox de cada jogo de uma lista, pelo mesmo caminho da
    /// ponte (dbox, depois a loja), sem o cache. `VITRINE_PARIDADE` é um arquivo com
    /// "appid<TAB>nome" por linha; a resposta sai em `<arquivo>.saida.tsv`.
    #[test]
    #[ignore]
    fn paridade_com_o_xbox() {
        let entrada = std::env::var("VITRINE_PARIDADE").unwrap();
        let linhas: Vec<(String, String)> = std::fs::read_to_string(&entrada).unwrap().lines()
            .filter_map(|l| l.split_once('\t')).map(|(a, n)| (a.to_string(), n.to_string())).collect();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
        let saida = rt.block_on(async {
            let vagas = Arc::new(tokio::sync::Semaphore::new(std::env::var("VITRINE_VAGAS").ok().and_then(|v| v.parse().ok()).unwrap_or(2)));
            let mut tarefas = Vec::new();
            for (appid, nome) in linhas {
                let vagas = vagas.clone();
                tarefas.push(tokio::spawn(async move {
                    let _vaga = vagas.acquire_owned().await.unwrap();
                    let wanted = normalize(&nome);
                    // VITRINE_SO_LOJA: só a segunda fonte (a loja), para quando o dbox não responde.
                    let so_loja = std::env::var_os("VITRINE_SO_LOJA").is_some();
                    let buscar = || async { if so_loja { store_title(&nome, &wanted).await } else { buscar_titulo(&nome, &wanted).await } };
                    let mut r = buscar().await;
                    if r.is_err() { tokio::time::sleep(std::time::Duration::from_secs(5)).await; r = buscar().await; }
                    let (id, casado) = match r { Ok(Some((id, n))) => (id.to_string(), n), Ok(None) => ("-".into(), String::new()), Err(()) => ("ERRO".into(), String::new()) };
                    format!("{appid}\t{nome}\t{id}\t{casado}\n")
                }));
            }
            let mut s = String::new();
            for t in tarefas { s.push_str(&t.await.unwrap()); }
            s
        });
        std::fs::write(format!("{entrada}.saida.tsv"), saida).unwrap();
    }

    /// AO VIVO, SÓ LÊ: o que está destrancado na Steam e não está no Xbox, e por quê.
    /// `VITRINE_APPID=1627720 cargo test --bin vitrine o_que_falta_no_xbox -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn o_que_falta_no_xbox() {
        let appid: u32 = std::env::var("VITRINE_APPID").unwrap().parse().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta de PC Windows guardada");
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("o Xbox recusou o token");
            let xuid = perfil.xuid.clone().unwrap();
            let (client, eventos) = cliente_da_sessao(token).await.unwrap();
            let nome = steam_store_name(appid).await.unwrap_or_default();
            let titulo = match std::env::var("VITRINE_TITULO").ok().and_then(|t| t.parse::<u64>().ok()) {
                Some(t) => t,
                None => procurar_titulo(&nome).await.unwrap().expect("sem versao no Xbox"),
            };
            println!("{nome} · appid {appid} · titulo {titulo} · por eventos: {} (caminho de eventos {:?})", client.is_event_based_title(&titulo.to_string()), eventos);
            let lista = do_titulo_lista(client.get_achievements_for_title(&xuid, &titulo.to_string()).await.unwrap().achievements, titulo);
            let steam = crate::steam_account::achievements(appid).unwrap();
            let ingles = nomes_em_ingles(appid).await;
            let por_nome = unique_achievement_names(&lista);
            let (mut ok, mut faltam, mut sem_par) = (0, Vec::new(), Vec::new());
            for a in steam.iter().filter(|a| a.unlocked) {
                let en = ingles.get(&a.id).map(|i| i.title.clone());
                match achar_no_xbox(&por_nome, &a.name, en.as_deref()) {
                    Some(x) if x.unlocked => ok += 1,
                    Some(x) => faltam.push(format!("{} -> {} (id {})", a.name, x.name, x.id)),
                    None => sem_par.push(format!("{} / {}", a.name, en.unwrap_or_default())),
                }
            }
            println!("Steam: {} de {} destrancadas · Xbox: {} de {}", steam.iter().filter(|a| a.unlocked).count(), steam.len(), lista.iter().filter(|a| a.unlocked).count(), lista.len());
            println!("nas duas: {ok}");
            println!("TEM PAR E NAO ESTA NO XBOX ({}):", faltam.len());
            for f in &faltam { println!("  {f}"); }
            println!("SEM PAR DE MESMO NOME ({}):", sem_par.len());
            for f in &sem_par { println!("  {f}"); }
        });
    }

    /// A fila do G estimado com a conta guardada, só leitura: três jogos, um passo de cada
    /// vez, e o arquivo numa pasta à parte.
    #[test]
    #[ignore = "usa a conta guardada e fala com o Xbox"]
    fn fila_do_g_estimado_de_verdade() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let (xauth, perfil) = xau_core::xbox::validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().unwrap();
            let client = Arc::new(XboxClient::new(xau_core::xbox::client::XboxClientOptions { xauth, ..Default::default() }).unwrap());
            let session = Session { client, xuid: perfil.xuid.unwrap() };
            let pasta = std::env::temp_dir().join(format!("vitrine-g-{}", std::process::id()));
            unsafe { std::env::set_var("LOCALAPPDATA", &pasta) };
            let jogo = |title_id: u64, x360: bool| crate::perfil::Jogo { title_id, x360, total: 1, ..Default::default() };
            let snapshot = Snapshot { perfil: Some(Arc::new(crate::perfil::Perfil { jogos: vec![jogo(1892245301, false), jogo(1297287142, true), jogo(2059211995, false)], ..Default::default() })), ..Default::default() };
            let shared = Arc::new(Shared { rt: Mutex::new(None), icones: Mutex::new(None), version: AtomicU64::new(0), snapshot: Mutex::new(snapshot), notifications: Default::default(), ponte: Default::default() });
            assert!(passo_do_g(&shared, None, true, false).is_none(), "sem conta, nada");
            assert!(passo_do_g(&shared, Some(&session), false, false).is_none(), "com um jogo aberto, nada");
            for _ in 0..3 {
                passo_do_g(&shared, Some(&session), true, false).unwrap().unwrap().await.unwrap();
            }
            assert!(passo_do_g(&shared, Some(&session), true, false).is_none(), "a fila acabou");
            println!("{:?}", crate::g_estimado::atuais());
            assert_eq!(crate::g_estimado::atuais().len(), 3);
            assert!(shared.version.load(Ordering::Acquire) > 0, "a tela foi avisada");
            assert!(pasta.join("Vitrine").join("g-estimado.json").is_file());
            let _ = std::fs::remove_dir_all(pasta);
        });
    }

    /// AO VIVO, SÓ LÊ: entra com a conta guardada, renova a sessão e confere que ela
    /// continua a mesma conta e com o caminho das conquistas por eventos. Não destranca
    /// nada. `cargo test --bin vitrine renovacao -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_sessao_renovada_e_a_mesma_conta_e_guarda_os_eventos() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let xauth = match crate::xbox_windows::renovar().await {
                Ok(Some(x)) => x,
                Ok(None) => panic!("sem conta de PC Windows guardada"),
                Err(e) => panic!("a conta de PC Windows nao renovou: {e}"),
            };
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("o Xbox recusou o token");
            let xuid = perfil.xuid.clone().unwrap();
            let (client, eventos) = cliente_da_sessao(token).await.unwrap();
            println!("sessao: {} · eventos {:?}", perfil.gamertag.clone().unwrap_or_default(), eventos);
            let antes = client.has_events_path();
            let mut session = Session { client: Arc::new(client), xuid: xuid.clone() };
            let primeiro = Arc::as_ptr(&session.client);
            assert!(renovar_sessao(&mut session).await, "a renovacao nao trocou o cliente");
            assert_ne!(primeiro, Arc::as_ptr(&session.client));
            assert_eq!(session.xuid, xuid);
            assert_eq!(session.client.has_events_path(), antes, "a renovacao perdeu as conquistas por eventos");
            // O cliente novo fala com o Xbox como a mesma conta.
            let lista = session.client.get_achievements_for_title(&xuid, "790047319").await;
            println!("leitura com o cliente renovado: {}", lista.map(|r| format!("{} conquistas", r.achievements.len())).unwrap_or_else(|e| format!("erro {e}")));
            // A conta por código guardada (reserva antiga), se há: é a mesma pessoa?
            match crate::xbox_conta::renovar().await {
                Ok(Some(x)) => match validate::validate_candidates(std::iter::once(x), 1).await {
                    Ok(Some((_, p))) => println!("conta por codigo guardada: {} · mesma conta: {}", p.gamertag.unwrap_or_default(), p.xuid.as_deref() == Some(xuid.as_str())),
                    outro => println!("conta por codigo guardada: token recusado ({})", outro.is_err()),
                },
                Ok(None) => println!("conta por codigo guardada: nenhuma"),
                Err(e) => println!("conta por codigo guardada: nao renova ({e})"),
            }
        });
    }
}

/* A CONQUISTA QUE O XBOX NÃO ACEITOU NA HORA NÃO SE PERDE MAIS. Eram quatro
 * tentativas em seis minutos, só na memória: fechar o Tungsten, uma rede que
 * demorasse mais que isso ou a conta entrando depois, e a conquista ficava só
 * na Steam, sem aviso. Agora a fila mora no disco (`conquistas-pendentes.json`)
 * e vale por sete dias: três tentativas de dois em dois minutos, depois de
 * quinze em quinze, e todas de novo quando a conta entra ou a sessão renova.
 *
 * SÓ ENTRA AQUI O QUE FOI GANHO COM O JOGO ABERTO, visto pelo vigia. Não é
 * sincronização do histórico: essa continua só a pedido. */

/// Uma conquista esperando o Xbox.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct Pendente {
    earned: crate::achievement_watch::Earned,
    /// Jogo sem par no histórico: o título sai pelo nome (e pelo appid da Steam).
    #[serde(default)] jogo: String,
    #[serde(default)] appid: u32,
    #[serde(default)] tentativas: u32,
    /// Quando foi ganha e quando tentar de novo (segundos desde 1970).
    #[serde(default)] desde: u64,
    #[serde(default)] quando: u64,
}

impl Pendente {
    fn nova(earned: crate::achievement_watch::Earned, jogo: String, appid: u32) -> Self {
        Self { earned, jogo, appid, tentativas: 0, desde: agora_s(), quando: 0 }
    }
}

/// Por quanto tempo uma conquista pendente continua sendo tentada.
const VALIDADE: u64 = 7 * 24 * 3600;

fn agora_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Quanto esperar antes da próxima tentativa, dadas as já feitas.
fn espera(tentativas: u32) -> u64 {
    if tentativas < 3 { 120 } else { 15 * 60 }
}

/// A conquista que não foi agora: `true` quando fica na fila, já com a hora de tentar de novo.
///
/// A DE OUTRA CONTA ESPERA A CONTA DELA. Era descartada: quem trocava de conta do Xbox com
/// uma conquista na fila (rede caída) a perdia, mesmo voltando para a conta certa depois.
fn remarcar(p: &mut Pendente, fim: Ponte) -> bool {
    match fim {
        Ponte::Falhou => {
            p.quando = agora_s() + espera(p.tentativas);
            p.tentativas += 1;
            true
        }
        // Trocar de conta acorda a fila (`acordar`); a hora é só para a validade correr.
        Ponte::OutraConta => {
            p.quando = agora_s() + 3600;
            true
        }
        Ponte::Confirmada | Ponte::SemPar | Ponte::Nada => false,
    }
}

fn pasta_vitrine() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine")
}

fn arquivo_pendentes() -> std::path::PathBuf {
    pasta_vitrine().join("conquistas-pendentes.json")
}

fn carregar_pendentes() -> Vec<Pendente> {
    ler_pendentes(&arquivo_pendentes())
}

fn ler_pendentes(arquivo: &std::path::Path) -> Vec<Pendente> {
    std::fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar_pendentes(pendentes: &[Pendente]) {
    escrever_pendentes(&arquivo_pendentes(), pendentes);
}

fn escrever_pendentes(arquivo: &std::path::Path, pendentes: &[Pendente]) {
    if pendentes.is_empty() {
        let _ = std::fs::remove_file(arquivo);
    } else if let Ok(bytes) = serde_json::to_vec_pretty(pendentes) {
        let _ = crate::update_store::atomic(arquivo, &bytes);
    }
}

/// Guarda uma conquista para tentar de novo. Uma por chave, e no máximo 64: a fila é
/// para o que o vigia viu, não para um histórico.
fn guardar_pendente(pendentes: &mut Vec<Pendente>, nova: Pendente) {
    if por_na_fila(pendentes, nova) {
        gravar_pendentes(pendentes);
    }
}

fn por_na_fila(pendentes: &mut Vec<Pendente>, nova: Pendente) -> bool {
    if pendentes.len() >= 64 || pendentes.iter().any(|p| p.earned.key == nova.earned.key && p.earned.xbox_account == nova.earned.xbox_account) {
        return false;
    }
    pendentes.push(nova);
    true
}

/// A conta entrou ou a sessão renovou: todas valem tentar agora.
fn acordar(pendentes: &mut [Pendente]) {
    for p in pendentes { p.quando = 0; }
}

/// O instante da tentativa mais próxima, ou nada com a fila vazia.
fn proxima_tentativa(pendentes: &[Pendente]) -> Option<tokio::time::Instant> {
    let agora = agora_s();
    pendentes.iter().map(|p| p.quando.saturating_sub(agora)).min()
        .map(|s| tokio::time::Instant::now() + std::time::Duration::from_secs(s.max(1)))
}

/* O DIÁRIO DA PONTE: uma linha por conquista que tentou ir ao Xbox, com o que
 * aconteceu. "Às vezes não destranca" não tinha como ser respondido: a única
 * pista era a linha de estado, que a próxima mensagem apagava. Fica em
 * `%LOCALAPPDATA%\Vitrine\conquistas-xbox.log`, e recomeça ao passar de 256 KB. */
fn diario(linha: &str) {
    use std::io::Write;
    let arquivo = pasta_vitrine().join("conquistas-xbox.log");
    if std::fs::metadata(&arquivo).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&arquivo, arquivo.with_extension("log.antigo"));
    }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&arquivo) {
        let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {linha}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    }
}

/// Leva uma pendente ao Xbox: acha o título pelo nome quando o jogo não tem par no
/// histórico, põe a conta da sessão quando o jogo abriu antes de ela entrar, e segue
/// para `bridge_one`.
async fn levar(
    worker: &Arc<Shared>,
    session: &Session,
    index: &mut std::collections::HashMap<u64, Vec<Achievement>>,
    p: &mut Pendente,
) -> Ponte {
    if !p.earned.xbox_account.is_empty() && p.earned.xbox_account != session.xuid {
        // Uma linha por troca de conta, e não uma por hora.
        if p.quando == 0 { diario(&format!("{} · {} · ganha em outra conta do Xbox, espera ela voltar", p.earned.key, p.earned.title)); }
        return Ponte::OutraConta;
    }
    if p.earned.xbox_title.is_none() {
        if p.jogo.is_empty() { return Ponte::Nada; }
        let oficial = if p.appid != 0 { steam_store_name(p.appid).await } else { None };
        let mut titulo = Ok(None);
        for nome in oficial.iter().chain(std::iter::once(&p.jogo)) {
            titulo = procurar_titulo(nome).await;
            if matches!(titulo, Ok(Some(_))) { break; }
        }
        match titulo {
            Ok(Some(id)) => p.earned.xbox_title = Some(id),
            Ok(None) => {
                let jogo = p.jogo.clone();
                diario(&format!("{} · {} · {jogo}: sem versão no Xbox", p.earned.key, p.earned.title));
                worker.publish(move |s| s.status = format!("{jogo}: sem versão no Xbox para levar a conquista"));
                return Ponte::SemPar;
            }
            // A busca não respondeu: não é "sem versão", é "tente de novo".
            Err(()) => {
                diario(&format!("{} · {} · {}: a busca do título no Xbox não respondeu, guardada", p.earned.key, p.earned.title, p.jogo));
                return Ponte::Falhou;
            }
        }
    }
    if p.earned.xbox_account.is_empty() { p.earned.xbox_account = session.xuid.clone(); }
    bridge_one(worker, session, index, p.earned.clone()).await
}

/// Vigia as conquistas de um título na conta: o que destrancar enquanto o jogo roda
/// vira aviso. `delta` vem de fora para a linha de base sobreviver à troca do cliente.
fn vigiar_titulo(
    client: Arc<XboxClient>,
    xuid: String,
    worker: Arc<Shared>,
    title_id: u64,
    delta: Arc<Mutex<crate::achievement_watch::Delta>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            client.clear_achievements_cache();
            if let Ok(response) = client.get_achievements_for_title(&xuid, &title_id.to_string()).await {
                let list = do_titulo_lista(response.achievements, title_id);
                let ids = delta.lock().unwrap_or_else(std::sync::PoisonError::into_inner).observe(list.iter().map(|a| (a.id.clone(), a.unlocked)));
                /* O QUE A PONTE ESTÁ LEVANDO JÁ TEM AVISO NA TELA (o do jogo, que ganha o
                 * selo na confirmação). Comparar pelo NOME não bastava: a conquista de
                 * repack vem em português e a do Xbox em inglês, e saíam dois avisos da
                 * mesma conquista. Pelo id do Xbox não há idioma. */
                let levadas = worker.ponte.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                let mut avisou = false;
                let mut queue = worker.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                for a in list.into_iter().filter(|a| ids.contains(&a.id) && !levadas.contains(&(title_id, a.id.clone()))) {
                    avisou = true;
                    queue.push_back(crate::achievement_watch::Earned {
                        key: format!("xbox:{title_id}:{}", a.id), title: a.name, description: a.description,
                        icon_url: a.icon_url, xbox_title: Some(title_id), xbox_account: xuid.clone(), xbox_confirmed: true, gamerscore: a.gamerscore,
                    });
                }
                drop(queue);
                if avisou { crate::wake::notify(); }
            }
            // Perto do tempo real sem passar do limite de consultas do Xbox Live.
            tokio::time::sleep(std::time::Duration::from_secs(6)).await;
        }
    })
}

/// Quanto o vigia do título segue depois de o jogo fechar (o `DESPEDIDA` do main.rs).
const DESPEDIDA_DO_VIGIA: std::time::Duration = std::time::Duration::from_secs(20);

/// A sessão acabou de entrar (ou trocou de conta) com um jogo aberto: liga nela o vigia de
/// conquistas dele. LINHA DE BASE NOVA: a conta pode ser outra, e com a
/// linha da conta de antes o histórico desta viraria aviso.
fn religar_jogo(
    worker: &Arc<Shared>,
    session: &Session,
    vigiado: &mut Option<(u64, Arc<Mutex<crate::achievement_watch::Delta>>)>,
    achievement_task: &mut Option<tokio::task::JoinHandle<()>>,
) {
    if let Some(task) = achievement_task.take() { task.abort(); }
    if let Some((title_id, delta)) = vigiado.as_mut() {
        *delta = Arc::default();
        *achievement_task = Some(vigiar_titulo(session.client.clone(), session.xuid.clone(), worker.clone(), *title_id, delta.clone()));
    }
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

    /* CONQUISTAS POR EVENTOS: com o pacote de moldes do XAU oficial e o token
     * de eventos, o `unlock_achievement` do xau-core manda telemetria nos jogos
     * que só aceitam assim, e o desbloqueio comum nos outros. Sem um dos dois,
     * só o comum (como antes). */
    let (client, eventos) = cliente_da_sessao(token).await?;
    if let Some(n) = eventos {
        shared.publish(move |s| s.status = format!("conquistas por eventos ativas ({n} jogos)"));
    }

    let gamertag = profile.gamertag.clone();
    let connected_xuid = xuid.clone();
    // O perfil baixado é da conta, não da sessão: o desta conta continua (ou volta do disco).
    let atual = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).perfil.clone();
    let perfil = match atual {
        Some(p) if p.xuid == connected_xuid || p.xuid.is_empty() => Some(p),
        _ => crate::perfil::carregar(&connected_xuid).filter(|p| p.xuid == connected_xuid || p.xuid.is_empty()).map(Arc::new),
    };
    shared.publish(move |s| {
        if s.xuid != connected_xuid {
            let (pct, etapa) = (s.perfil_pct, std::mem::take(&mut s.perfil_etapa));
            *s = Snapshot::default();
            s.perfil_pct = pct;
            s.perfil_etapa = etapa;
        }
        s.perfil = perfil;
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

/// As contagens do jogo saem da lista que chegou. LISTA VAZIA NÃO É "NENHUMA CONQUISTA": é a
/// consulta que falhou (rede, conta fora, limite de pedidos), e zerava as contagens do jogo
/// na biblioteca até a próxima carga da conta.
fn contar_no_jogo(games: &mut [Entry], title_id: u64, list: &[Achievement]) {
    if list.is_empty() { return; }
    if let Some(game) = games.iter_mut().find(|g| g.title_id == title_id) {
        game.total = list.len().min(u16::MAX as usize) as u16;
        game.unlocked = list.iter().filter(|a| a.unlocked).count().min(u16::MAX as usize) as u16;
    }
}

/// A conquista é deste título? O Xbox lista cada uma com os títulos a que pertence; uma
/// linha de outro título (resposta trocada, cache de outro jogo) não pode valer aqui,
/// nem como "obtida" nem como alvo de desbloqueio. Como o `xodus-cli` faz.
fn do_titulo(a: &xau_core::models::Achievement, title_id: u64) -> bool {
    let id = title_id.to_string();
    a.title_associations.is_empty() || a.title_associations.iter().any(|t| t.id.as_deref() == Some(id.as_str()))
}

/// Um passo da fila do G estimado. `None`: nada a fazer agora (sem conta, ocupado com outra coisa
/// ou fila vazia). `Some(None)`: a pergunta anterior ainda não voltou.
fn passo_do_g(shared: &Arc<Shared>, session: Option<&Session>, livre: bool, perguntando: bool) -> Option<Option<tokio::task::JoinHandle<()>>> {
    let perfil = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).perfil.clone()?;
    if crate::g_estimado::absorver(&perfil) { shared.publish(|_| {}); }
    if perguntando { return Some(None); }
    let alvo = session.filter(|_| livre).and_then(|s| Some((s, crate::g_estimado::proximo(&perfil)?)));
    let Some((session, (title_id, x360))) = alvo else {
        if crate::g_estimado::guardar(true) { levar_porcentagens(shared); }
        return None;
    };
    let (client, xuid, shared) = (session.client.clone(), session.xuid.clone(), shared.clone());
    Some(Some(tokio::spawn(async move {
        let lista = crate::perfil::lista_do_jogo(&client, &xuid, title_id, x360).await;
        // Vazia: a rede caiu ou o Xbox não respondeu. Mais tarde, de novo.
        if lista.is_empty() { return crate::g_estimado::falhou(title_id); }
        crate::g_estimado::chegou(title_id, &lista);
        if crate::g_estimado::guardar(false) { levar_porcentagens(&shared); }
    })))
}

/// Avisa a tela, com as porcentagens da fila já nas listas do perfil (e no arquivo dele).
fn levar_porcentagens(shared: &Arc<Shared>) {
    if !crate::g_estimado::tem_porcentagens() { return shared.publish(|_| {}); }
    let mudou = std::cell::Cell::new(false);
    shared.publish(|s| {
        let Some(p) = &s.perfil else { return };
        let mut novo = (**p).clone();
        if crate::g_estimado::completar(&mut novo) { s.perfil = Some(Arc::new(novo)); mudou.set(true); }
    });
    if !mudou.get() { return; }
    let perfil = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).perfil.clone();
    if let Some(p) = perfil { crate::perfil::guardar(&p); }
}

/// As conquistas de um título, só as que são dele.
fn do_titulo_lista(list: Vec<xau_core::models::Achievement>, title_id: u64) -> Vec<Achievement> {
    list.into_iter().filter(|a| do_titulo(a, title_id)).map(map_achievement).collect()
}

fn map_achievement(a: xau_core::models::Achievement) -> Achievement {
    /* REVOGADA NÃO É OBTIDA. O Xbox mantém `Achieved` numa conquista que tirou da conta
     * (`isRevoked`): contada como obtida, a ponte dizia "já está lá" e nunca a levava de
     * novo, e o selo aparecia numa conquista que a conta não tem. */
    let unlocked = a.progress_state.eq_ignore_ascii_case("Achieved") && !crate::perfil::revogada(&a);
    let gamerscore = a.rewards.iter().find(|r|r.ty.as_deref().is_some_and(|t|t.eq_ignore_ascii_case("Gamerscore")))
        .and_then(|r|r.value.as_deref()).and_then(|v|v.parse().ok()).unwrap_or(0);
    let icon_url = a.media_assets.iter().find(|m|m.ty.as_deref().is_some_and(|t|t.eq_ignore_ascii_case("Icon")) && m.url.is_some())
        .or_else(||a.media_assets.iter().find(|m|m.url.is_some())).and_then(|m|m.url.clone()).unwrap_or_default();
    let raridade = a.rarity.as_ref().and_then(|r| r.current_percentage.as_deref()).and_then(|p| p.parse().ok());
    let unlocked_on = if unlocked { a.progression.as_ref().and_then(|p|p.time_unlocked.as_deref())
        .map(crate::perfil::dia_local).unwrap_or_default() } else { String::new() };
    Achievement { id:a.id, name:a.name, description:a.description.unwrap_or_default(),
        unlocked, unlocked_on, gamerscore, secret:a.is_secret && !unlocked, icon_url, raridade }
}

/// Os nomes em inglês das conquistas de um jogo da Steam (`apiname` → info), guardados na
/// memória: a página da Steam é lida uma vez por jogo por sessão.
async fn nomes_em_ingles(app_id: u32) -> std::collections::HashMap<String, crate::conquistas_extra::Info> {
    static GUARDADOS: Mutex<Option<std::collections::HashMap<u32, std::collections::HashMap<String, crate::conquistas_extra::Info>>>> = Mutex::new(None);
    if app_id == 0 {
        return Default::default();
    }
    if let Some(m) = GUARDADOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().and_then(|g| g.get(&app_id)) {
        return m.clone();
    }
    let m = tokio::task::spawn_blocking(move || crate::conquistas_extra::steam_schema_lang(app_id, "english")).await.unwrap_or_default();
    if !m.is_empty() {
        GUARDADOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(Default::default).insert(app_id, m.clone());
    }
    m
}

/// Leva UMA conquista ganha fora do Xbox para a conta, casada pelo nome; a
/// notificação ganha o selo só depois da confirmação do servidor.
async fn bridge_one(
    worker: &Arc<Shared>,
    session: &Session,
    index: &mut std::collections::HashMap<u64, Vec<Achievement>>,
    mut earned: crate::achievement_watch::Earned,
) -> Ponte {
    let Some(title_id) = earned.xbox_title else { return Ponte::Nada };
    let rotulo = format!("{} · {} · título {title_id}", earned.key, earned.title);
    // `levar` já separou; aqui é a última conferência antes de destrancar.
    if earned.xbox_account != session.xuid { return Ponte::OutraConta; }
    refresh_achievements(worker, session, index, title_id).await;
    // Sem a lista do título (rede, token): não é "sem par", é "tente de novo".
    if !index.contains_key(&title_id) {
        diario(&format!("{rotulo} · o Xbox não entregou a lista de conquistas do jogo, guardada"));
        return Ponte::Falhou;
    }
    /* O NOME EM INGLÊS TAMBÉM: a conquista de repack vem com o nome em português (a página
     * da Steam em `l=brazilian`) e o Xbox responde em inglês. A chave traz appid e apiname. */
    let mut partes = earned.key.splitn(3, ':');
    let (origem, app, api) = (partes.next(), partes.next(), partes.next());
    /* SEM OS NOMES EM INGLÊS NÃO SE SABE SE HÁ PAR. A página da Steam que não respondia
     * deixava só o nome em português para comparar com a lista em inglês do Xbox, e a
     * conquista era dada como "sem par" para sempre, em vez de tentada de novo. */
    let mut faltou_o_ingles = false;
    let mut outro_jogo = false;
    /* PELO NÚMERO (o GTA VI dos emuladores): o mod guarda o número da conquista no Xbox.
     * O nome que vai para o casamento é o do próprio Xbox, e só ele (o português não entra:
     * nenhum nome traduzido pode cair numa outra conquista). */
    let pelo_numero = match (origem, app) {
        (Some("gta6"), Some(id)) => match index.get(&title_id).and_then(|l| nome_do_numero(l, id)) {
            Some(nome) => Some(nome),
            None => {
                diario(&format!("{rotulo} · o Xbox não tem a conquista número {id} (ou o nome dela se repete), não foi levada"));
                return Ponte::SemPar;
            }
        },
        _ => None,
    };
    let ingles = match (origem, app.and_then(|a| a.parse::<u32>().ok()), api) {
        (Some("repack" | "steam"), Some(app_id), Some(api)) => {
            let nomes = nomes_em_ingles(app_id).await;
            faltou_o_ingles = nomes.is_empty();
            outro_jogo = index.get(&title_id).and_then(|l| conquistas_batem(&nomes, l)) == Some(false);
            crate::conquistas_extra::info_de(&nomes, api).map(|i| i.title.clone())
        }
        _ => None,
    };
    if outro_jogo {
        diario(&format!("{rotulo} · {OUTRO_JOGO}"));
        return Ponte::Nada;
    }
    let pedida = match pelo_numero { Some(nome) => (nome, None), None => (earned.title.clone(), ingles) };
    // O vigia do título não anuncia de novo a conquista que está indo por aqui.
    if let Some(alvo) = index.get(&title_id).and_then(|lista| achar_no_xbox(&unique_achievement_names(lista), &pedida.0, pedida.1.as_deref()).map(|a| a.id.clone())) {
        worker.ponte.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((title_id, alvo));
    }
    let report = sync_from_steam(worker, session, index, title_id, &[pedida]).await;
    if let Some(confirmed) = report.confirmed.first() {
        earned.xbox_confirmed = true;
        earned.gamerscore = confirmed.gamerscore;
        if earned.icon_url.is_empty() { earned.icon_url = confirmed.icon_url.clone(); }
        if let Some(list) = index.get_mut(&title_id) {
            for a in list { if a.id == confirmed.id { a.unlocked = true; } }
        }
        diario(&format!("{rotulo} · {}", if report.already > 0 { "já estava destrancada no Xbox" } else { "destrancada no Xbox" }));
        worker.notifications.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push_back(earned);
        crate::wake::notify();
        Ponte::Confirmada
    } else if !report.failed.is_empty() {
        diario(&format!("{rotulo} · falhou, guardada: {}", report.failed.join(", ")));
        worker.publish(|s| s.status = format!("Xbox nao confirmou a conquista (tento de novo): {}", report.failed.join(", ")));
        Ponte::Falhou
    } else if faltou_o_ingles {
        diario(&format!("{rotulo} · os nomes em inglês da Steam não vieram, guardada"));
        Ponte::Falhou
    } else {
        diario(&format!("{rotulo} · sem conquista de mesmo nome no Xbox{}", ingles_do_diario(&report)));
        // Antes era silêncio: a conquista saía no jogo, sem selo, e ninguém sabia por quê.
        let nome = earned.title.clone();
        worker.publish(move |s| s.status = format!("{nome}: sem conquista de mesmo nome na versão do Xbox, não foi levada"));
        Ponte::SemPar
    }
}

fn ingles_do_diario(report: &SyncReport) -> String {
    if report.unmatched.is_empty() { String::new() } else { format!(" (procurei por: {})", report.unmatched.join(", ")) }
}

/// Como terminou a ida de uma conquista ao Xbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ponte {
    /// O Xbox confirmou (agora, ou já tinha).
    Confirmada,
    /// Não há conquista de mesmo nome lá: tentar de novo não muda nada.
    SemPar,
    /// Rede, token ou o Xbox ainda não confirmou: vale tentar de novo.
    Falhou,
    /// Ganha em outra conta do Xbox: espera ela ser a conectada.
    OutraConta,
    /// Sem título, ou é outro jogo com o mesmo nome: nada a fazer.
    Nada,
}

/* O TÍTULO DO XBOX DE QUALQUER JOGO, PELO NOME: o dbox.tools (o mesmo do
 * `xau search`) conhece todo título com Xbox Live, jogado ou não. Vale só o que
 * tem SCID (Xbox Live de verdade: tira os "Guide for ...") e cujo nome é o do
 * jogo ou começa por ele (as edições: "Sekiro: Shadows Die Twice - GOTY
 * Edition"). Guardado em `xbox-titulos.json`; o que não achou tenta de novo
 * depois de uma semana. */
fn titles_file() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Vitrine").join("xbox-titulos.json")
}

/// 0: o nome é o do jogo; 1: é o do jogo mais só edição ("GOTY Edition", "Voidheart
/// Edition", "Remastered", "(PC)"); nada: é outro jogo.
///
/// OUTRO JOGO COM O MESMO COMEÇO NÃO VALE. Valia qualquer nome que começasse pelo do jogo,
/// e ganhava o mais curto: "Hollow Knight" ia para "Hollow Knight: Silksong" (mais curto que
/// "Hollow Knight: Voidheart Edition") assim que o dbox desse o SCID dele, e "Portal" para
/// "Portal 2". A ponte então destrancava NA CONTINUAÇÃO, no Xbox e sem desfazer, as
/// conquistas de mesmo nome: as duas Hollow Knight têm dez ("Protected", "Masked", "Steel
/// Soul"...).
fn nota_do_nome(nome: &str, wanted: &str) -> Option<u8> {
    let normalizado = normalize(nome);
    if normalizado == wanted { return Some(0); }
    if wanted.len() < 4 || !normalizado.starts_with(wanted) { return None; }
    sobra_do_nome(nome, wanted).filter(|sobra| so_edicao(sobra)).map(|_| 1)
}

/// O que sobra de `nome` depois do começo que, normalizado, é `wanted`.
fn sobra_do_nome<'a>(nome: &'a str, wanted: &str) -> Option<&'a str> {
    let mut feito = String::new();
    for (i, ch) in nome.char_indices() {
        if feito.len() >= wanted.len() { return (feito == wanted).then(|| &nome[i..]); }
        feito.push_str(&normalize(ch.encode_utf8(&mut [0; 4])));
    }
    (feito == wanted).then_some("")
}

/// A sobra do nome é só edição do mesmo jogo, e não uma continuação ("2", "II") nem outro
/// jogo ("Silksong", "Knights", "Still Alive").
fn so_edicao(sobra: &str) -> bool {
    const EDICAO: &[&str] = &["edition", "goty", "game", "of", "the", "year", "definitive", "complete", "deluxe",
        "ultimate", "enhanced", "remastered", "remaster", "redux", "hd", "director", "directors", "s", "cut",
        "anniversary", "special", "gold", "standard", "premium", "collector", "collectors", "digital", "legendary",
        "windows", "win10", "pc", "xbox", "one", "series", "x", "for", "10"];
    const CONTINUACAO: &[&str] = &["ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii"];
    let palavras: Vec<String> = sobra.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(str::to_lowercase).collect();
    let Some(primeira) = palavras.first() else { return false };
    if primeira.chars().all(|c| c.is_ascii_digit()) || CONTINUACAO.contains(&primeira.as_str()) { return false; }
    // "Console Edition" é outro jogo (Rust, RimWorld, Don't Starve Together): outra lista
    // de conquistas, feita para o console.
    if palavras.iter().any(|p| p == "console") { return false; }
    palavras.last().is_some_and(|p| p == "edition") || palavras.iter().all(|p| EDICAO.contains(&p.as_str()))
}

/// A melhor entrada da busca do dbox para este nome (normalizado), ou nada.
pub(crate) fn pick_title(items: &[serde_json::Value], wanted: &str) -> Option<u64> {
    pick_title_nomeado(items, wanted).map(|(id, _)| id)
}

/// Como `pick_title`, com o nome da entrada escolhida.
fn pick_title_nomeado(items: &[serde_json::Value], wanted: &str) -> Option<(u64, String)> {
    let mut best: Option<(u8, usize, u64, &str)> = None;
    for it in items {
        if it["service_config_id"].as_str().is_none_or(str::is_empty) { continue; }
        let bruto = it["name"].as_str().unwrap_or("");
        let name = normalize(bruto);
        if name.contains("guide") || name.contains("walkthrough") { continue; }
        let Some(grade) = nota_do_nome(bruto, wanted) else { continue };
        // dbox devolve `title_id` em decimal depois do `normalise_title_ids` do xau.
        let Some(id) = it["title_id"].as_str().and_then(|t| t.parse::<u64>().ok()).or_else(|| it["title_id"].as_u64()) else { continue };
        if best.is_none_or(|b| (grade, name.len()) < (b.0, b.1)) { best = Some((grade, name.len(), id, bruto)); }
    }
    best.map(|b| (b.2, b.3.to_string()))
}

/// O nome oficial de um appid na loja Steam (o do repack pode vir com sobras da fonte).
async fn steam_store_name(appid: u32) -> Option<String> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&filters=basic");
    let v: serde_json::Value = reqwest::Client::new().get(url).timeout(std::time::Duration::from_secs(10)).send().await.ok()?.json().await.ok()?;
    v[appid.to_string()]["data"]["name"].as_str().map(str::to_string)
}

/// A loja escolhe pelo nome: jogo (não complemento), nome igual ou edição dele.
pub(crate) fn pick_store_product(products: &[serde_json::Value], wanted: &str) -> Option<String> {
    pick_store_product_nomeado(products, wanted).map(|(id, _)| id)
}

/// Como `pick_store_product`, com o nome do produto escolhido.
fn pick_store_product_nomeado(products: &[serde_json::Value], wanted: &str) -> Option<(String, String)> {
    candidatos_da_loja(products, wanted).into_iter().next()
}

/// Os produtos que servem, do melhor para o pior (sem repetir). VÁRIOS, E NÃO SÓ O
/// MELHOR: a loja tem dois produtos com o mesmo nome em muitos jogos (Halo Infinite,
/// Red Dead Redemption 2), e só um traz o `XboxTitleId`; ficar no primeiro dava "sem
/// versão no Xbox" para jogos que estão lá.
fn candidatos_da_loja(products: &[serde_json::Value], wanted: &str) -> Vec<(String, String)> {
    let mut todos: Vec<(u8, usize, String, String)> = Vec::new();
    for p in products {
        if p["Type"].as_str() != Some("Game") { continue; }
        let bruto = p["Title"].as_str().unwrap_or("");
        let name = normalize(bruto);
        if ["upgrade", "soundtrack", "artbook", "bundle", "pass"].iter().any(|w| name.contains(w)) { continue; }
        let Some(grade) = nota_do_nome(bruto, wanted) else { continue };
        let Some(id) = p["ProductId"].as_str() else { continue };
        if !todos.iter().any(|t| t.2 == id) { todos.push((grade, name.len(), id.to_string(), bruto.to_string())); }
    }
    todos.sort_by_key(|t| (t.0, t.1));
    todos.into_iter().map(|t| (t.2, t.3)).collect()
}

/// O Xbox Title ID de um produto da loja, só se ele tem Xbox Live.
pub(crate) fn store_xbox_title(product: &serde_json::Value) -> Option<u64> {
    if product["Properties"]["XboxLiveTier"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("None")) { return None; }
    product["AlternateIds"].as_array()?.iter()
        .find(|a| a["IdType"].as_str() == Some("XboxTitleId"))
        .and_then(|a| a["Value"].as_str()?.parse::<u64>().ok())
        .filter(|&id| id != 0)
}

/// `Err` quando a loja não respondeu: aí não se sabe se o jogo existe lá.
async fn store_title(game: &str, wanted: &str) -> Result<Option<(u64, String)>, ()> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build().map_err(|_| ())?;
    /* O NOME INTEIRO, DEPOIS O COMEÇO, DEPOIS A PRIMEIRA PALAVRA: a busca da loja não acha
     * "Diablo IV" nem "Titanfall 2" porque lá os nomes são "Diablo® IV" e "Titanfall® 2",
     * mas acha pelo começo. A escolha continua pela nota do nome, que recusa continuação. */
    let limpo = |t: &str| t.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect::<String>()
        .split_whitespace().collect::<Vec<_>>().join(" ");
    let inteiro = limpo(game);
    let comeco = limpo(game.split([':', '-', '–']).next().unwrap_or(game));
    let primeira = inteiro.split_whitespace().next().unwrap_or("").to_string();
    let mut feitas: Vec<String> = Vec::new();
    for query in [inteiro, comeco, primeira] {
        if query.chars().count() < 3 || feitas.contains(&query) { continue; }
        feitas.push(query.clone());
        let suggest: serde_json::Value = http
            .get("https://displaycatalog.mp.microsoft.com/v7.0/productFamilies/autosuggest")
            .query(&[("market", "US"), ("languages", "en-US"), ("query", query.as_str()), ("productFamilyNames", "Games")])
            .send().await.map_err(|_| ())?.json().await.map_err(|_| ())?;
        let products: Vec<serde_json::Value> = suggest["Results"].as_array().into_iter().flatten()
            .flat_map(|r| r["Products"].as_array().cloned().unwrap_or_default()).collect();
        let candidatos: Vec<(String, String)> = candidatos_da_loja(&products, wanted).into_iter().take(6).collect();
        if candidatos.is_empty() { continue; }
        let ids = candidatos.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(",");
        let details: serde_json::Value = http
            .get("https://displaycatalog.mp.microsoft.com/v7.0/products")
            .query(&[("bigIds", ids.as_str()), ("market", "US"), ("languages", "en-US")])
            .send().await.map_err(|_| ())?.json().await.map_err(|_| ())?;
        // Na ordem da nota, o primeiro que tem título do Xbox.
        for (id, nome) in &candidatos {
            let titulo = details["Products"].as_array().into_iter().flatten()
                .find(|p| p["ProductId"].as_str() == Some(id.as_str())).and_then(store_xbox_title);
            if let Some(t) = titulo { return Ok(Some((t, nome.clone()))); }
        }
    }
    Ok(None)
}

pub(crate) async fn resolve_title(game: &str) -> Option<u64> {
    procurar_titulo(game).await.ok().flatten()
}

/// Como `resolve_title`, dizendo quando NÃO DEU PARA SABER (`Err`): a busca não
/// respondeu. UMA QUEDA DE REDE VIRAVA "sem versão no Xbox" POR SETE DIAS: o zero
/// ia para o cache, e nesse tempo nenhuma conquista daquele jogo era levada.
async fn procurar_titulo(game: &str) -> Result<Option<u64>, ()> {
    let wanted = normalize(game);
    if wanted.is_empty() { return Ok(None); }
    let file = titles_file();
    let mut cache: std::collections::HashMap<String, (u64, u64)> =
        std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Some(&(id, when)) = cache.get(&wanted) {
        if id != 0 || now.saturating_sub(when) < 7 * 24 * 3600 { return Ok((id != 0).then_some(id)); }
    }
    let found = buscar_titulo(game, &wanted).await?.map(|(id, _)| id);
    cache.insert(wanted, (found.unwrap_or(0), now));
    if let Ok(bytes) = serde_json::to_vec(&cache) { let _ = crate::update_store::atomic(&file, &bytes); }
    Ok(found)
}

/// O nome sem a edição de PC no fim: "Batman: Arkham City - Game of the Year Edition" →
/// "Batman: Arkham City", "Mafia II (Classic)" → "Mafia II". O Xbox costuma ter o jogo com
/// o nome curto, e a nota do nome só aceita edição a mais do lado do Xbox. Só sai palavra
/// de edição, e com uma forte entre elas: "Mega Man X" fica como está.
fn sem_edicao(nome: &str) -> Option<String> {
    const EDICAO: &[&str] = &["edition", "goty", "game", "of", "the", "year", "definitive", "complete", "deluxe",
        "ultimate", "enhanced", "remastered", "remaster", "redux", "hd", "director", "directors", "s", "cut",
        "anniversary", "special", "gold", "standard", "premium", "collector", "collectors", "legendary"];
    const FORTE: &[&str] = &["edition", "goty", "year", "definitive", "complete", "deluxe", "ultimate", "enhanced",
        "remastered", "remaster", "redux", "cut", "anniversary", "gold", "legendary", "premium", "collectors"];
    let mut base = nome.trim().to_string();
    // Parênteses no fim: "(2009)", "(Classic)", "(Retired)".
    while base.ends_with(')') {
        let Some(i) = base.rfind('(') else { break };
        base = base[..i].trim_end().to_string();
    }
    let palavras: Vec<(usize, String)> = base.match_indices(|c: char| c.is_alphanumeric()).fold(Vec::<(usize, String)>::new(), |mut v, (i, c)| {
        match v.last_mut() { Some((ini, p)) if ini.saturating_add(p.len()) == i => p.push_str(c), _ => v.push((i, c.to_string())) }
        v
    }).into_iter().map(|(i, p)| (i, p.to_lowercase())).collect();
    // O começo mais curto cujo resto é todo edição (com uma palavra forte).
    for k in 1..palavras.len() {
        let resto = &palavras[k..];
        // Resto começando em "Edition": a palavra antes é o nome da edição ("Emperor Edition").
        if resto[0].1 == "edition" { continue; }
        if resto.iter().all(|(_, p)| EDICAO.contains(&p.as_str())) && resto.iter().any(|(_, p)| FORTE.contains(&p.as_str())) {
            base = base[..palavras[k].0].trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
            break;
        }
    }
    (base != nome.trim() && normalize(&base).len() >= 4).then_some(base)
}

/// A busca em si, sem o cache: o título e o nome com que casou (do dbox ou da loja).
/// Sem nada pelo nome inteiro, tenta de novo pelo nome sem a edição de PC.
async fn buscar_titulo(game: &str, wanted: &str) -> Result<Option<(u64, String)>, ()> {
    let achado = buscar_titulo_pelo_nome(game, wanted).await?;
    if achado.is_some() { return Ok(achado); }
    match sem_edicao(game) {
        Some(base) => buscar_titulo_pelo_nome(&base, &normalize(&base)).await,
        None => Ok(None),
    }
}

async fn buscar_titulo_pelo_nome(game: &str, wanted: &str) -> Result<Option<(u64, String)>, ()> {
    let dbox = xau_core::dbox::DBoxClient::new().map_err(|_| ())?;
    // Sem pontuação, e só o começo do nome: o dbox procura texto, e "Sekiro:
    // Shadows..." não acha "Sekiro: Shadows ... - GOTY Edition".
    let clean: String = game.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let head = game.split([':', '-', '–']).next().unwrap_or(game).trim().to_string();
    let first = clean.split_whitespace().next().unwrap_or("").to_string();
    let mut found = None;
    // Todas as buscas responderam? Só então "não achei" vale como "não existe".
    let mut respondeu = true;
    for query in [head, clean.split_whitespace().collect::<Vec<_>>().join(" "), first] {
        if query.chars().count() < 3 { continue; }
        match dbox.search(&query).await {
            Ok(v) => {
                if let Some(achado) = pick_title_nomeado(v["items"].as_array().map(Vec::as_slice).unwrap_or(&[]), wanted) {
                    found = Some(achado);
                    break;
                }
            }
            Err(_) => respondeu = false,
        }
    }
    /* O DBOX ATRASA nos lançamentos recentes (Black Myth: Wukong saiu no Xbox
     * em 2025 e lá só existe a trilha sonora). A fonte que nunca atrasa é o
     * catálogo da própria Microsoft Store: o produto traz `XboxTitleId`. */
    if found.is_none() {
        match store_title(game, wanted).await {
            Ok(achado) => found = achado,
            Err(()) => respondeu = false,
        }
    }
    if found.is_none() && !respondeu {
        return Err(());
    }
    Ok(found)
}

const LENDO: &str = "lendo conquistas do jogo";

/// Lê a lista INTEIRA do título para o índice. Sem resposta do Xbox o índice fica como
/// estava: quem escreve no Xbox trata a falta da lista como "tente de novo".
///
/// SÓ A LISTA INTEIRA ENTRA AQUI. Quando a consulta do título falhava, entravam as já obtidas
/// (de outra consulta): a conquista nova não estava entre elas e era dada como "sem par no
/// Xbox", para sempre; e o jogo aparecia completo (12 de 12) na biblioteca.
async fn refresh_achievements(shared: &Arc<Shared>, session: &Session,
    index: &mut std::collections::HashMap<u64, Vec<Achievement>>, title_id: u64) {
    shared.publish(|s| s.status = LENDO.into());
    match session.client.get_achievements_for_title(&session.xuid, &title_id.to_string()).await {
        Ok(response) if response.achievements.iter().any(|a| do_titulo(a, title_id)) => {
            index.insert(title_id, do_titulo_lista(response.achievements, title_id));
        }
        // O Xbox respondeu que não há nenhuma: não é falha. A lista de antes, se há, continua.
        Ok(response) if response.achievements.is_empty() => { index.entry(title_id).or_default(); }
        Err(error) => { let message = short(&error); shared.publish(|s|s.status=message); }
        _ => {}
    }
    shared.publish(|s| if s.status == LENDO { s.status.clear(); });
}

/// Só as já obtidas do título, para a ficha mostrar algo quando a consulta dele não traz a
/// lista (mesmo caminho do Hydra). NUNCA vai para o índice: ver `refresh_achievements`.
async fn so_as_obtidas(session: &Session, title_id: u64) -> Vec<Achievement> {
    let Ok(all) = session.client.get_all_unlocked_achievements(&session.xuid, false).await else { return Vec::new() };
    let id = title_id.to_string();
    all.into_iter().filter(|a|a.title_associations.iter().any(|t|t.id.as_deref() == Some(&id))).map(map_achievement).collect()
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

/// O cartão de uma pessoa, do mesmo contrato. A reputação de hoje vira as estrelas de antes.
fn ficha_de(perfil: &xau_core::models::Profile, xuid: &str) -> Option<crate::xbox_social::Ficha> {
    let p = perfil.people.iter().find(|p| p.xuid.as_deref() == Some(xuid))?;
    let d = p.detail.clone().unwrap_or_default();
    let limpo = |t: Option<String>| t.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    Some(crate::xbox_social::Ficha {
        xuid: xuid.into(),
        gamerscore: p.gamer_score.as_deref().and_then(|s| s.parse().ok()).unwrap_or(0),
        estrelas: match p.xbox_one_rep.as_deref() { Some("GoodPlayer") => 5, Some("NeedsWork") => 3, Some("AvoidMe" | "InDangerOfBeingAvoided") => 1, _ => 0 },
        conta: limpo(d.account_tier), local: limpo(d.location), bio: limpo(d.bio),
        anos: d.tenure.as_deref().and_then(|t| t.trim().parse().ok()).unwrap_or(0),
        ..Default::default()
    })
}

/// O último jogo de alguém, a arte dele e as das quatro últimas conquistas nele. Só leitura; quem
/// esconde o histórico não tem nada aqui.
async fn ultimo_jogo_de(xauth: &str, xuid: &str) -> Option<(String, String, Vec<String>)> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).build().ok()?;
    let ler = |url: String| {
        let r = http.get(url).header("authorization", xauth).header("x-xbl-contract-version", "2").header("accept-language", "pt-BR");
        async move { r.send().await.ok()?.error_for_status().ok()?.json::<serde_json::Value>().await.ok() }
    };
    let v = ler(format!("https://titlehub.xboxlive.com/users/xuid({xuid})/titles/titlehistory/decoration/image?maxItems=1")).await?;
    let t = v["titles"].get(0)?;
    let nome = t["name"].as_str().filter(|n| !n.trim().is_empty())?.to_string();
    let id = t["titleId"].as_str().filter(|i| i.bytes().all(|b| b.is_ascii_digit())).unwrap_or("0");
    let v = ler(format!("https://achievements.xboxlive.com/users/xuid({xuid})/achievements?titleId={id}&unlockedOnly=true&orderBy=UnlockTime&maxItems=4")).await.unwrap_or_default();
    let icones = v["achievements"].as_array().into_iter().flatten().filter_map(|a| {
        let m = a["mediaAssets"].as_array()?.iter().find(|m| m["type"].as_str() == Some("Icon"))?;
        m["url"].as_str().filter(|u| u.starts_with("http")).map(str::to_string)
    }).take(4).collect();
    Some((nome, t["displayImage"].as_str().unwrap_or_default().to_string(), icones))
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
    unlocked: &[(String, Option<String>)],
) -> SyncReport {
    let mut report = SyncReport::default();

    let Some(list) = index.get(&title_id) else {
        report.unmatched = unlocked.iter().map(|(n, _)| n.clone()).collect();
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

    let total = unlocked.len();
    /* DUAS DA STEAM NO MESMO PAR DO XBOX (o nome em português de uma é o em inglês da outra,
     * ou nomes repetidos na Steam) VÃO UMA VEZ, como o `planejar` já contava: eram duas idas
     * ao Xbox (meio minuto cada nos jogos por eventos), "2 destrancadas" de uma conquista só e
     * dois avisos dela. */
    let mut vistas = std::collections::HashSet::new();
    for (done, (name, ingles)) in unlocked.iter().enumerate() {
        let Some(target) = achar_no_xbox(&by_name, name, ingles.as_deref()) else {
            report.unmatched.push(name.clone());
            continue;
        };
        if !vistas.insert(target.id.clone()) { continue; }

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
                /* EVENTO DEMORA MAIS: a telemetria passa por uma fila antes de virar
                 * conquista, e o servidor responde 200 até para evento ignorado.
                 * Então espera mais (cerca de 30 s) e o selo continua só na releitura. */
                let event_based = session.client.is_event_based_title(&title_id.to_string());
                let (attempts, pause) = if event_based { (11, 3) } else { (3, 2) };
                for attempt in 0..attempts {
                    if attempt > 0 { tokio::time::sleep(std::time::Duration::from_secs(pause)).await; }
                    session.client.clear_achievements_cache();
                    if let Ok(response) = session.client.get_achievements_for_title(&session.xuid,&title_id.to_string()).await {
                        confirmed = do_titulo_lista(response.achievements, title_id).into_iter().find(|a|a.id == target.id && a.unlocked);
                        if confirmed.is_some() { break; }
                    }
                }
                if let Some(achievement) = confirmed { report.unlocked += 1; report.novas.push(achievement.clone()); report.confirmed.push(achievement); }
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

/// A conquista do Xbox com esse nome: o da Steam (idioma do cliente) ou, se não casar, o
/// em inglês. Nome repetido na lista do Xbox (`None` no mapa) não casa: na dúvida, nada.
fn achar_no_xbox<'a>(
    by_name: &std::collections::HashMap<String, Option<&'a Achievement>>,
    nome: &str,
    ingles: Option<&str>,
) -> Option<&'a Achievement> {
    match by_name.get(&normalize(nome)) {
        Some(achado) => *achado,
        None => ingles.and_then(|n| by_name.get(&normalize(n)).copied().flatten()),
    }
}

/// O nome no Xbox da conquista deste número, quando o nome é só dela (o casamento de
/// `sync_from_steam` é pelo nome: nome repetido levaria a outra, então não vale).
fn nome_do_numero(list: &[Achievement], id: &str) -> Option<String> {
    let a = list.iter().find(|a| a.id == id)?;
    let nome = normalize(&a.name);
    (!nome.is_empty() && list.iter().filter(|b| normalize(&b.name) == nome).count() == 1).then(|| a.name.clone())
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
    fn lista_do_360_com_a_imagem_de_cada_uma() {
        let v = serde_json::json!({ "achievements": [
            { "id": 9, "titleId": 1313671254, "name": "Vitória", "description": "Você venceu.", "lockedDescription": "Vença.", "isSecret": false, "imageId": 26, "rarity": { "currentPercentage": 41.5 } },
            { "id": 10, "name": "", "imageId": 3 }, { "id": 11, "name": "Sem imagem", "description": "D", "isSecret": true }] });
        let l = ler_360(0x4E4D_0856, &v);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].numero, l[0].descricao.as_str(), l[0].imagem.as_str(), l[0].raridade), (9, "Vença.", "https://image-ssl.xboxlive.com/global/t.4e4d0856/ach/0/1a", Some(41.5)));
        assert_eq!((l[1].descricao.as_str(), l[1].secreta, l[1].imagem.as_str()), ("D", true, ""));
        assert!(ler_360(1, &serde_json::json!({})).is_empty());
    }

    /// `VITRINE_360=4E4D0856`: ao vivo, só lê.
    #[test]
    #[ignore = "usa a conta do Xbox guardada; só lê"]
    fn lista_do_360_de_verdade() {
        let n = u32::from_str_radix(&std::env::var("VITRINE_360").unwrap(), 16).unwrap();
        let l = lista_do_360(n).expect("sem resposta");
        eprintln!("{} conquistas, {} com imagem", l.len(), l.iter().filter(|a| !a.imagem.is_empty()).count());
        for a in l.iter().take(3) { eprintln!("{a:?}"); }
    }

    #[test]
    fn imagem_do_xbox_so_do_mesmo_jogo_e_do_mesmo_nome() {
        let a = |id: &str, name: &str| Achievement { id: id.into(), name: name.into(), icon_url: format!("https://x/{id}.png"), ..Default::default() };
        let n = |pt: &str, en: &str| (pt.to_string(), en.to_string());
        let xbox = [a("1", "Primeiro Sangue"), a("2", "The End"), a("3", "Repetida"), a("4", "Repetida")];
        let r = casar_imagens(&xbox, &[n("Primeiro sangue!", ""), n("O fim", "The End"), n("Repetida", ""), n("Outra", "")]);
        assert_eq!(r, [Some("https://x/1.png".into()), Some("https://x/2.png".into()), None, None]);
        // Um nome comum em listas grandes não faz delas o mesmo jogo.
        let outro: Vec<_> = (0..9).map(|k| n(&format!("Coisa {k}"), "")).chain([n("Primeiro Sangue", "")]).collect();
        let grande: Vec<_> = (0..9).map(|k| a(&format!("{}", k + 10), &format!("Feito {k}"))).chain([a("1", "Primeiro Sangue")]).collect();
        assert!(casar_imagens(&grande, &outro).iter().all(Option::is_none));
        assert_eq!(casar_imagens(&[], &[n("A", "")]), [None]);
    }

    /// O 403 é da conta, o 401 é do token, e o resto passa.
    #[test]
    fn cada_erro_do_xbox_tem_a_espera_dele() {
        use crate::presence::Falha;
        let http = |n: u16| xau_core::Error::HttpStatus { status: reqwest::StatusCode::from_u16(n).unwrap(), body: String::new() };
        assert_eq!(falha_da_presenca(http(403)), Falha::Recusada);
        assert_eq!(falha_da_presenca(http(401)), Falha::Vencida);
        assert_eq!(falha_da_presenca(xau_core::Error::Unauthorized), Falha::Vencida);
        assert!(matches!(falha_da_presenca(http(503)), Falha::Rede(_)));
    }

    /// AO VIVO: só o pedido de encerrar, sem dizer jogo nenhum antes. Diz se o Xbox o aceita.
    #[test]
    #[ignore = "usa a conta de PC Windows guardada e fala com o Xbox"]
    fn o_fim_da_presenca_e_aceito_pelo_xbox() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("token recusado");
            let (client, _) = cliente_da_sessao(token).await.unwrap();
            let conta = Heartbeat { client: Arc::new(client), xuid: perfil.xuid.unwrap() };
            let fim = crate::presence::Conta::encerrar(&conta).await;
            println!("encerrar sem presença no ar: {fim:?}");
            fim.unwrap();
        });
    }

    /// AO VIVO, pelo caminho do aplicativo (`presence::manter`): abre o último jogo da conta, lê o
    /// perfil, fecha e lê de novo. O perfil mostra o jogo por uns vinte segundos.
    #[test]
    #[ignore = "mostra um jogo no perfil de verdade"]
    fn a_presenca_aparece_e_some_do_perfil() {
        assert!(std::env::var_os("VITRINE_PRESENCA_AO_VIVO").is_some(), "este teste aparece no perfil; ligue VITRINE_PRESENCA_AO_VIVO");
        use std::time::{Duration, Instant};
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let (token, perfil) = validate::validate_candidates(std::iter::once(xauth), 1).await.unwrap().expect("token recusado");
            let xuid = perfil.xuid.unwrap();
            let (client, _) = cliente_da_sessao(token.clone()).await.unwrap();
            let lista = client.get_games_list(&xuid).await.unwrap();
            let (id, nome) = lista.titles.iter().find_map(|t| t.title_id.clone().zip(t.name.clone())).unwrap();
            println!("jogo: {nome} ({id})");
            let leitor = reqwest::Client::new();
            let inicio = Instant::now();
            // O estado e os títulos em primeiro plano; nada da conta é impresso.
            let ler = |quando: &'static str| { let (leitor, token, xuid) = (&leitor, &token, &xuid); async move {
                let r = leitor.get(format!("https://userpresence.xboxlive.com/users/xuid({xuid})?level=all"))
                    .header("Authorization", token).header("x-xbl-contract-version", "3").header("Accept", "application/json").header("Accept-Language", "en-US")
                    .timeout(Duration::from_secs(15)).send().await;
                let v: serde_json::Value = match r { Ok(r) => r.json().await.unwrap_or_default(), Err(e) => { println!("leitura falhou: {e}"); return None; } };
                let titulos: Vec<String> = v["devices"].as_array().into_iter().flatten()
                    .flat_map(|d| d["titles"].as_array().into_iter().flatten())
                    .map(|t| format!("{} [{}]", t["name"].as_str().unwrap_or("?"), t["id"].as_str().unwrap_or("?"))).collect();
                let estado = v["state"].as_str().unwrap_or("?").to_string();
                println!("{:5.1}s {quando}: {estado} {titulos:?} último: {}", inicio.elapsed().as_secs_f32(), v["lastSeen"]["titleName"]);
                // Leitura que falhou não conta como "sumiu".
                (estado != "?").then(|| titulos.join("|"))
            }};
            ler("antes").await;
            let (presenca, quer) = crate::presence::Presenca::nova();
            let mut dado = crate::presence::Dado::novo();
            let tarefa = tokio::spawn(crate::presence::manter(quer, crate::presence::BASE_PERIOD, move || dado.rolar(), move |a| println!("{:5.1}s aviso: {a:?}", inicio.elapsed().as_secs_f32())));
            presenca.conta(Some(Arc::new(Heartbeat { client: Arc::new(client), xuid: xuid.clone() })));
            presenca.jogo(id.parse().ok());
            let mut apareceu = false;
            for espera in [3, 7, 10] {
                tokio::time::sleep(Duration::from_secs(espera)).await;
                apareceu |= ler("aberto").await.is_some_and(|t| t.contains(&format!("[{id}]")));
            }
            presenca.jogo(None);
            let mut sumiu = false;
            for espera in [3, 7, 15] {
                tokio::time::sleep(Duration::from_secs(espera)).await;
                sumiu = ler("fechado").await.is_some_and(|t| !t.contains(&format!("[{id}]")));
            }
            drop(presenca);
            tarefa.await.unwrap();
            println!("APARECEU: {apareceu} · SUMIU: {sumiu}");
            assert!(apareceu && sumiu);
        });
    }

    /// A conta que entra com o jogo já aberto liga o vigia dele, com linha de
    /// base nova; sem jogo, nada liga. Nada sai para a rede: as tarefas nascem num runtime
    /// de uma thread que nunca chega a rodá-las.
    #[test]
    fn a_conta_que_entra_com_o_jogo_aberto_liga_o_vigia() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (session, worker) = (sessao_de_teste(), trabalhador_de_teste());
            let mut tarefa = None;
            let mut vigiado = None;
            religar_jogo(&worker, &session, &mut vigiado, &mut tarefa);
            assert!(tarefa.is_none(), "sem jogo aberto, nada liga");

            let velha: Arc<Mutex<crate::achievement_watch::Delta>> = Arc::default();
            velha.lock().unwrap().observe([("a".to_string(), true)]);
            vigiado = Some((42, velha.clone()));
            religar_jogo(&worker, &session, &mut vigiado, &mut tarefa);
            assert!(tarefa.is_some(), "o vigia do título liga");
            let (titulo, nova) = vigiado.clone().unwrap();
            assert_eq!(titulo, 42);
            assert!(!Arc::ptr_eq(&nova, &velha), "linha de base nova: a conta pode ser outra");
            if let Some(t) = tarefa.take() { t.abort(); }
        });
    }

    #[test]
    fn lista_vazia_nao_zera_as_contagens_do_jogo() {
        let mut games = vec![Entry { title_id: 42, unlocked: 12, total: 50, ..Default::default() }];
        contar_no_jogo(&mut games, 42, &[]);
        assert_eq!((games[0].unlocked, games[0].total), (12, 50), "a consulta que falhou não apaga nada");
        let lista = vec![Achievement { id: "1".into(), unlocked: true, ..Default::default() }, Achievement { id: "2".into(), ..Default::default() }];
        contar_no_jogo(&mut games, 42, &lista);
        assert_eq!((games[0].unlocked, games[0].total), (1, 2));
    }

    /// Uma sessão que nunca vai à rede nos testes (o token não vale nada).
    fn sessao_de_teste() -> Session {
        let client = XboxClient::new(XboxClientOptions { xauth: "XBL3.0 x=0;teste".into(), ..Default::default() }).unwrap();
        Session { client: Arc::new(client), xuid: "2533274800000000".into() }
    }

    fn trabalhador_de_teste() -> Arc<Shared> {
        Arc::new(Shared { rt: Mutex::new(None), icones: Mutex::new(None), version: AtomicU64::new(0),
            snapshot: Mutex::new(Snapshot::default()), notifications: Mutex::new(Default::default()), ponte: Mutex::new(Default::default()) })
    }

    /// Duas da Steam que caem na mesma do Xbox contam (e vão) uma vez, como no plano. A do
    /// Xbox já está obtida: nada sai para a rede.
    #[test]
    fn duas_da_steam_no_mesmo_par_do_xbox_contam_uma_vez() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (session, worker) = (sessao_de_teste(), trabalhador_de_teste());
            let mut index = std::collections::HashMap::new();
            index.insert(42u64, vec![Achievement { id: "7".into(), name: "Lab Rat".into(), unlocked: true, ..Default::default() }]);
            let pedidas = vec![("Rato de Laboratório".to_string(), Some("Lab Rat".to_string())), ("Lab Rat".to_string(), None)];
            let r = sync_from_steam(&worker, &session, &index, 42, &pedidas).await;
            assert_eq!((r.already, r.confirmed.len(), r.unmatched.len()), (1, 1, 0));
            assert_eq!(planejar(&index[&42], &pedidas), PlanoSync { ja: 1, ..Default::default() });
        });
    }

    fn ganha(chave: &str) -> crate::achievement_watch::Earned {
        crate::achievement_watch::Earned { key: chave.into(), title: "Primeira vitória".into(), description: String::new(), icon_url: String::new(),
            xbox_title: Some(42), xbox_account: "2533".into(), xbox_confirmed: false, gamerscore: 0 }
    }

    /// A fila sobrevive a fechar o Tungsten: o que foi gravado volta igual, sem repetir
    /// a mesma conquista, e o arquivo some quando a fila esvazia.
    /// A que falhou volta em dois minutos; a de outra conta fica esperando; o resto sai da fila.
    #[test]
    fn o_que_fica_na_fila_do_xbox() {
        let e = crate::achievement_watch::Earned { key: "repack:1:A".into(), title: "T".into(), description: String::new(), icon_url: String::new(),
            xbox_title: Some(1), xbox_account: "1".into(), xbox_confirmed: false, gamerscore: 0 };
        let mut p = Pendente::nova(e.clone(), String::new(), 0);
        let daqui = |p: &Pendente| p.quando.saturating_sub(agora_s());
        for esperado in [120, 120, 120, 900, 900] {
            assert!(remarcar(&mut p, Ponte::Falhou));
            assert!(daqui(&p).abs_diff(esperado) <= 2, "{} em vez de {esperado}", daqui(&p));
        }
        assert_eq!(p.tentativas, 5);
        assert!(remarcar(&mut p, Ponte::OutraConta), "a conta dela pode voltar");
        assert!(daqui(&p) > 900 && p.tentativas == 5, "não é uma tentativa");
        for fim in [Ponte::Confirmada, Ponte::SemPar, Ponte::Nada] { assert!(!remarcar(&mut p, fim)); }
        // A mesma conquista em duas contas são duas; na mesma, uma.
        let mut fila = vec![p];
        assert!(!por_na_fila(&mut fila, Pendente::nova(e.clone(), String::new(), 0)));
        assert!(por_na_fila(&mut fila, Pendente::nova(crate::achievement_watch::Earned { xbox_account: "2".into(), ..e }, String::new(), 0)));
    }

    #[test]
    fn pendentes_voltam_do_disco_sem_repetir() {
        let arquivo = std::env::temp_dir().join(format!("vitrine-pendentes-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&arquivo);
        assert!(ler_pendentes(&arquivo).is_empty(), "sem arquivo, fila vazia");
        let mut fila = Vec::new();
        assert!(por_na_fila(&mut fila, Pendente::nova(ganha("steam:1:A"), String::new(), 0)));
        assert!(!por_na_fila(&mut fila, Pendente::nova(ganha("steam:1:A"), String::new(), 0)), "a mesma chave entra uma vez");
        let mut sem_par = ganha("repack:7:B");
        sem_par.xbox_title = None;
        sem_par.xbox_account.clear();
        assert!(por_na_fila(&mut fila, Pendente::nova(sem_par, "Hades".into(), 1145360)));
        fila[0].tentativas = 5;
        escrever_pendentes(&arquivo, &fila);
        let lidas = ler_pendentes(&arquivo);
        assert_eq!(lidas.len(), 2);
        assert_eq!((lidas[0].earned.key.as_str(), lidas[0].tentativas, lidas[0].earned.xbox_title), ("steam:1:A", 5, Some(42)));
        assert_eq!((lidas[1].jogo.as_str(), lidas[1].appid, lidas[1].earned.xbox_title), ("Hades", 1145360, None));
        assert!(lidas[1].desde > 0, "a data em que foi ganha vale para a validade");
        escrever_pendentes(&arquivo, &[]);
        assert!(!arquivo.exists(), "fila vazia não deixa arquivo");
        // Arquivo estragado não derruba a abertura.
        std::fs::write(&arquivo, b"{isto nao e json").unwrap();
        assert!(ler_pendentes(&arquivo).is_empty());
        let _ = std::fs::remove_file(&arquivo);
    }

    #[test]
    fn a_fila_tem_teto_e_o_ritmo_das_tentativas() {
        let mut fila = Vec::new();
        for i in 0..80 { por_na_fila(&mut fila, Pendente::nova(ganha(&format!("steam:1:{i}")), String::new(), 0)); }
        assert_eq!(fila.len(), 64);
        assert_eq!((espera(0), espera(2), espera(3), espera(40)), (120, 120, 900, 900));
        for p in fila.iter_mut() { p.quando = u64::MAX; }
        acordar(&mut fila);
        assert!(fila.iter().all(|p| p.quando == 0), "a conta entrou: todas valem agora");
        assert!(proxima_tentativa(&fila).is_some() && proxima_tentativa(&[]).is_none());
    }
    #[test]
    fn revogada_e_de_outro_titulo_nao_contam() {
        let linha = |id: &str, estado: &str, revogada: Option<&str>, titulo: u64| -> xau_core::models::Achievement {
            serde_json::from_value(serde_json::json!({"id": id, "name": format!("Conquista {id}"), "progressState": estado,
                "isRevoked": revogada, "titleAssociations": [{"id": titulo}]})).unwrap()
        };
        let lista = do_titulo_lista(vec![
            linha("1", "Achieved", None, 42),
            linha("2", "Achieved", Some("true"), 42),
            linha("3", "Achieved", None, 43),
            linha("4", "NotStarted", None, 42),
        ], 42);
        let ids: Vec<(&str, bool)> = lista.iter().map(|a| (a.id.as_str(), a.unlocked)).collect();
        assert_eq!(ids, vec![("1", true), ("2", false), ("4", false)]);
    }
    #[test]
    fn ambiguous_names_never_choose_the_first_achievement() {
        let list = vec![Achievement { id:"1".into(), name:"Vitoria!".into(), ..Default::default() },
            Achievement { id:"2".into(), name:"Vitoria".into(), ..Default::default() }];
        assert!(unique_achievement_names(&list)["vitoria"].is_none());
    }
}

#[cfg(test)]
mod titulo_por_nome {
    use super::*;
    #[test]
    fn escolhe_o_jogo_com_xbox_live_e_nao_os_guias() {
        let items: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"title_id":"1940516407","name":"Guide For Sekiro Shadows Die Twice","service_config_id":null},
            {"title_id":"790047319","name":"Sekiro: Shadows Die Twice - GOTY Edition","service_config_id":"0cc30100-99e4-4e69-88ec-330e2f172a57"},
            {"title_id":"5","name":"Cuphead jump game","service_config_id":null},
            {"title_id":"623325843","name":"Cuphead","service_config_id":"07340100-90e7-4da5-8ca0-e0d225273293"}
        ]"#).unwrap();
        assert_eq!(pick_title(&items, &normalize("Sekiro: Shadows Die Twice")), Some(790047319));
        assert_eq!(pick_title(&items, &normalize("Cuphead")), Some(623325843));
        assert_eq!(pick_title(&items, &normalize("Batman: Arkham Asylum GOTY Edition")), None);
        assert_eq!(sem_edicao("Batman: Arkham City - Game of the Year Edition").as_deref(), Some("Batman: Arkham City"));
        assert_eq!(sem_edicao("Grand Theft Auto IV: The Complete Edition").as_deref(), Some("Grand Theft Auto IV"));
        assert_eq!(sem_edicao("The Elder Scrolls IV: Oblivion Game of the Year Edition (2009)").as_deref(), Some("The Elder Scrolls IV: Oblivion"));
        assert_eq!(sem_edicao("Mafia II (Classic)").as_deref(), Some("Mafia II"));
        assert_eq!(sem_edicao("Tomb Raider Game of the Year").as_deref(), Some("Tomb Raider"));
        assert_eq!(sem_edicao("Deus Ex: Human Revolution - Director's Cut").as_deref(), Some("Deus Ex: Human Revolution"));
        assert_eq!(sem_edicao("Mega Man X"), None);
        let info = |t: &str| crate::conquistas_extra::Info { title: t.into(), description: String::new(), icon: String::new(), hidden: false };
        let xb = |t: &str| Achievement { name: t.into(), ..Default::default() };
        let steam: std::collections::HashMap<String, crate::conquistas_extra::Info> =
            ["First Blood", "Tank Ace", "Sniper", "Survivor", "Completionist", "Medal A", "Medal B"].iter().enumerate().map(|(i, t)| (i.to_string(), info(t))).collect();
        let outro: Vec<Achievement> = ["First Blood", "Completionist", "Rookie", "Veteran", "Hero", "Legend", "Champion"].iter().map(|t| xb(t)).collect();
        assert_eq!(conquistas_batem(&steam, &outro), Some(false), "2 nomes genéricos de 7 não fazem o mesmo jogo");
        let mesmo: Vec<Achievement> = ["First Blood", "Tank Ace", "Sniper", "Other"].iter().map(|t| xb(t)).collect();
        assert_eq!(conquistas_batem(&steam, &mesmo), Some(true));
        assert_eq!(conquistas_batem(&steam, &[]), None, "lista vazia não prova nada");
        assert_eq!(sem_edicao("Halo Infinite"), None);
        assert_eq!(sem_edicao("Total War: ROME II - Emperor Edition"), None, "edição com nome próprio fica");
    }

    /// Outro jogo com o mesmo começo de nome não vale: só a edição do mesmo jogo. Os nomes
    /// são os da busca do dbox (o Silksong com o SCID que ainda falta lá).
    #[test]
    fn a_continuacao_nao_passa_por_edicao() {
        let items: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"title_id":"1668241504","name":"Hollow Knight: Silksong","service_config_id":"00000000-0000-0000-0000-0000636f5860"},
            {"title_id":"2059211995","name":"Hollow Knight: Voidheart Edition","service_config_id":"00000000-0000-0000-0000-00007abd14db"},
            {"title_id":"1","name":"Portal Knights","service_config_id":"a"},
            {"title_id":"2","name":"Portal 2","service_config_id":"b"},
            {"title_id":"3","name":"Portal: Still Alive","service_config_id":"c"},
            {"title_id":"4","name":"Hades' Star: DARK NEBULA","service_config_id":"d"},
            {"title_id":"5","name":"Fallout 76 B.E.T.A.","service_config_id":"e"},
            {"title_id":"6","name":"Fallout 76 - PC","service_config_id":"f"},
            {"title_id":"7","name":"Dark Souls II: Scholar of the First Sin","service_config_id":"g"},
            {"title_id":"8","name":"Halo 3: ODST Campaign Edition","service_config_id":"h"},
            {"title_id":"9","name":"NieR:Automata BECOME AS GODS Edition","service_config_id":"i"},
            {"title_id":"10","name":"Hades™ II","service_config_id":"j"}
        ]"#).unwrap();
        assert_eq!(pick_title(&items, &normalize("Hollow Knight")), Some(2059211995));
        assert_eq!(pick_title(&items, &normalize("Portal")), None);
        assert_eq!(pick_title(&items, &normalize("Hades")), None);
        assert_eq!(pick_title(&items, &normalize("Fallout 76")), Some(6));
        assert_eq!(pick_title(&items, &normalize("Dark Souls")), None);
        assert_eq!(pick_title(&items, &normalize("Halo")), None);
        assert_eq!(pick_title(&items, &normalize("NieR:Automata™")), Some(9));
        let produtos: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"ProductId":"A","Title":"Portal Knights","Type":"Game"},
            {"ProductId":"B","Title":"Hollow Knight: Silksong","Type":"Game"},
            {"ProductId":"C","Title":"Hollow Knight: Voidheart Edition","Type":"Game"}
        ]"#).unwrap();
        assert_eq!(pick_store_product(&produtos, &normalize("Portal")), None);
        assert_eq!(pick_store_product(&produtos, &normalize("Hollow Knight")).as_deref(), Some("C"));
    }

    #[test]
    fn a_loja_escolhe_o_jogo_e_le_o_title_id() {
        let products: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"ProductId":"9N1FHD9S3FP3","Title":"Black Myth: Wukong Deluxe Edition Upgrade","Type":"Game"},
            {"ProductId":"9P5VV5ZP5CSD","Title":"Black Myth: Wukong Deluxe Edition Upgrade","Type":"Durable"},
            {"ProductId":"9MV90FHCV6LZ","Title":"Black Myth: Wukong Digital Deluxe Edition","Type":"Game"},
            {"ProductId":"9NWQ1Q1FR0C9","Title":"Black Myth: Wukong","Type":"Game"}
        ]"#).unwrap();
        assert_eq!(pick_store_product(&products, &normalize("Black Myth: Wukong")).as_deref(), Some("9NWQ1Q1FR0C9"));
        let product: serde_json::Value = serde_json::from_str(r#"{"Properties":{"XboxLiveTier":"Full"},
            "AlternateIds":[{"IdType":"LegacyXboxProductId","Value":"x"},{"IdType":"XboxTitleId","Value":"1955966351"}]}"#).unwrap();
        assert_eq!(store_xbox_title(&product), Some(1955966351));
        let sem_live: serde_json::Value = serde_json::from_str(r#"{"Properties":{"XboxLiveTier":"None"},
            "AlternateIds":[{"IdType":"XboxTitleId","Value":"5"}]}"#).unwrap();
        assert_eq!(store_xbox_title(&sem_live), None);
    }
}

#[cfg(test)]
mod casamento_por_idioma {
    use super::*;

    #[test]
    fn casa_pelo_nome_da_steam_ou_em_ingles() {
        let list = vec![
            Achievement { id: "1".into(), name: "First Victory".into(), ..Default::default() },
            Achievement { id: "2".into(), name: "Old Friend".into(), ..Default::default() },
            Achievement { id: "3".into(), name: "Old Friend".into(), ..Default::default() },
        ];
        let por_nome = unique_achievement_names(&list);
        // Steam em português: o nome não casa, o em inglês casa.
        assert_eq!(achar_no_xbox(&por_nome, "Primeira vitória", Some("First Victory")).map(|a| a.id.as_str()), Some("1"));
        // Steam em inglês: casa direto.
        assert_eq!(achar_no_xbox(&por_nome, "First Victory", None).map(|a| a.id.as_str()), Some("1"));
        // Sem o nome em inglês, não chuta.
        assert!(achar_no_xbox(&por_nome, "Primeira vitória", None).is_none());
        // Nome repetido no Xbox: nunca escolhe um dos dois (destrancar não tem volta).
        assert!(achar_no_xbox(&por_nome, "Velho amigo", Some("Old Friend")).is_none());
    }
}

#[cfg(test)]
mod plano_de_sincronizar {
    use super::*;

    #[test]
    fn conta_o_que_destranca_o_gamerscore_o_que_ja_esta_e_o_sem_par() {
        let a = |id: &str, nome: &str, obtida: bool, g: u32| Achievement { id: id.into(), name: nome.into(), unlocked: obtida, gamerscore: g, ..Default::default() };
        let xbox = vec![a("1", "First Victory", false, 10), a("2", "Old Friend", true, 20), a("3", "Hard Mode", false, 50), a("4", "Twin", false, 5), a("5", "Twin", false, 5)];
        let pedidas = vec![
            ("Primeira vitória".to_string(), Some("First Victory".to_string())), // casa pelo inglês
            ("Hard Mode".to_string(), None),                                     // casa direto
            ("Velho amigo".to_string(), Some("Old Friend".to_string())),         // já obtida
            ("Gêmeas".to_string(), Some("Twin".to_string())),                    // repetida no Xbox
            ("Só na Steam".to_string(), None),                                   // sem par
        ];
        assert_eq!(planejar(&xbox, &pedidas), PlanoSync { destrancar: 2, gamerscore: 60, ja: 1, sem_par: 2 });
    }
}
