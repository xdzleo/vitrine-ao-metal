//! O motor principal de torrent: o rqbit (`librqbit`, Apache-2.0), em Rust, dentro do
//! `torrent_host.exe`. A libtorrent fica de reserva para o que ele não alcança: par que só
//! aceita conversa cifrada e torrent mantido por servidor web (o rqbit não faz nenhum dos dois).
use librqbit::{
    limits::LimitsConfig, AddTorrent, AddTorrentOptions, ConnectionOptions, DhtSessionConfig, ListenerMode, ListenerOptions, Magnet,
    ManagedTorrent, PeerConnectionOptions, Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Medido em `docs/DOWNLOADS-CLASSICOS.md`: com os 128 de fábrica, um torrent de muitos pares
/// lentos ficava em um quarto da velocidade.
const PARES: usize = 600;
/// A Vitrine manda menos quando há outros torrents andando juntos.
fn pares() -> usize {
    std::env::var("MATRIX_TORRENT_PARES").ok().and_then(|n| n.parse().ok()).filter(|n| *n > 0).unwrap_or(PARES)
}
const ESPERA_DO_PAR: Duration = Duration::from_secs(5);
/// Sem receber nada por este tempo, a libtorrent tenta.
const DESISTE: Duration = Duration::from_secs(60);
/// O que o rqbit guarda para retomar: a lista das peças e os metadados do magnet.
const GUARDADO: &str = ".vitrine-rqbit";
const TIQUE: Duration = Duration::from_millis(500);

pub enum Fim {
    /// Acabou ou pararam: a última linha para a Vitrine.
    Pronto(Value),
    /// Não andou, e por quê: a vez é da libtorrent.
    Trocar(String),
}

/// Quem é o torrent, antes de abrir a rede: a identidade, se é privado, e o arquivo.
struct Origem {
    hash: String,
    privado: bool,
    arquivo: Option<Vec<u8>>,
}

fn origem(texto: &str) -> Result<Origem, String> {
    if texto.starts_with("magnet:") {
        let magnet = Magnet::parse(texto).map_err(|e| e.to_string())?;
        let hash = magnet.as_id20().ok_or("magnet só da versão 2")?;
        return Ok(Origem { hash: hash.as_string(), privado: false, arquivo: None });
    }
    let bytes = std::fs::read(texto).map_err(|e| e.to_string())?;
    let torrent = librqbit::torrent_from_bytes(&bytes).map_err(|e| e.to_string())?;
    Ok(Origem { hash: torrent.info_hash.as_string(), privado: torrent.info.data.private, arquivo: Some(bytes.clone()) })
}

/// A lista das peças só vale se a última parada foi por bem.
///
/// O rqbit confere uma amostra do que a lista diz e acredita no resto. Depois de uma queda de
/// luz isso não basta: a lista pode dizer que há no disco o que o Windows não chegou a gravar.
/// A marca nasce só depois de os arquivos serem descarregados, e morre assim que é lida.
fn preparar_guardado(pasta: &Path, hash: &str) -> PathBuf {
    let guardado = pasta.join(GUARDADO);
    let marca = guardado.join("limpo");
    let vale = std::fs::read_to_string(&marca).is_ok_and(|m| m == hash);
    let _ = std::fs::remove_file(&marca);
    if !vale {
        let _ = std::fs::remove_dir_all(&guardado);
    }
    guardado
}

fn arquivos(torrent: &ManagedTorrent, pasta: &Path) -> Result<Vec<Value>, String> {
    let saida = torrent.output_folder().to_path_buf();
    torrent
        .with_metadata(|m| {
            m.file_infos
                .iter()
                .filter(|f| !f.attrs.padding)
                .map(|f| {
                    let inteiro = saida.join(&f.relative_filename);
                    let caminho = inteiro.strip_prefix(pasta).unwrap_or(&inteiro).to_string_lossy().into_owned();
                    json!({"caminho": caminho, "bytes": f.len})
                })
                .collect()
        })
        .map_err(|e| e.to_string())
}

/// Descarrega no disco o que veio e só então dá a lista por boa.
fn guardar(torrent: &ManagedTorrent, pasta: &Path, guardado: &Path, hash: &str) -> Result<(), String> {
    let mut todos: Vec<PathBuf> = arquivos(torrent, pasta)?.iter().filter_map(|f| f["caminho"].as_str()).map(|c| pasta.join(c)).collect();
    todos.extend(std::fs::read_dir(guardado).map_err(|e| e.to_string())?.flatten().map(|e| e.path()));
    for caminho in todos {
        match std::fs::OpenOptions::new().write(true).open(&caminho) {
            Ok(f) => f.sync_all().map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    std::fs::write(guardado.join("limpo"), hash).map_err(|e| e.to_string())
}

async fn abrir(pasta: &Path, guardado: &Path, dht: Option<&Path>, privado: bool, ajuste: &dyn Fn(&str) -> Option<u32>) -> Result<Arc<Session>, String> {
    // Os testes rodam só dentro do PC: sem rede de pares, sem porta aberta para fora.
    let local = ajuste("enable_dht") == Some(0);
    let trackers = if privado || local {
        Default::default()
    } else {
        let lista: Vec<String> = serde_json::from_str(include_str!("../vendor/hydra-torrent/trackers.json")).map_err(|e| e.to_string())?;
        lista.iter().filter_map(|u| u.parse().ok()).collect()
    };
    let opcoes = |porta: Option<u16>| SessionOptions {
        /* A PORTA DA DHT TEM QUE SER DITA. Sem ela, o rqbit reusa a que está escrita no arquivo
         * da DHT, que é um só: o segundo torrent achava a porta ocupada pelo primeiro, a sessão
         * nem abria, e ele caía na reserva. */
        dht: (!local).then(|| DhtSessionConfig {
            port: Some(porta.unwrap_or(0)),
            persistence: dht.map(|d| librqbit::dht::DhtPersistenceConfig { config_filename: Some(d.to_path_buf()), dump_interval: Some(Duration::from_secs(20)) }),
            ..Default::default()
        }),
        disable_local_service_discovery: local,
        fastresume: true,
        persistence: Some(SessionPersistenceConfig::Json { folder: Some(guardado.to_path_buf()) }),
        listen: porta.map(|p| ListenerOptions {
            mode: ListenerMode::TcpOnly,
            listen_addr: (std::net::Ipv6Addr::UNSPECIFIED, p).into(),
            enable_upnp_port_forwarding: true,
            ..Default::default()
        }),
        connect: Some(ConnectionOptions {
            peer_opts: Some(PeerConnectionOptions { connect_timeout: Some(ESPERA_DO_PAR), ..Default::default() }),
            ..Default::default()
        }),
        ratelimits: LimitsConfig { download_bps: ajuste("download_rate_limit").and_then(std::num::NonZeroU32::new), upload_bps: None },
        trackers: std::collections::HashSet::clone(&trackers),
        peer_limit: Some(pares()),
        ..Default::default()
    };
    // Porta fixa, e as seguintes para vários downloads juntos. Sem nenhuma, baixa do mesmo jeito.
    if !local {
        for porta in super::PORTA..super::PORTA + 5 {
            if let Ok(sessao) = Session::new_with_opts(pasta.to_path_buf(), opcoes(Some(porta))).await {
                return Ok(sessao);
            }
        }
    }
    Session::new_with_opts(pasta.to_path_buf(), opcoes(None)).await.map_err(|e| format!("{e:#}"))
}

pub fn baixar(texto: &str, pasta: &Path, dht: Option<&Path>, parar: &AtomicBool, limite: &AtomicU32, emitir: impl Fn(&Value) -> bool) -> Fim {
    let rodar = async {
        let o = origem(texto)?;
        let guardado = preparar_guardado(pasta, &o.hash);
        let ajustes = std::env::var("MATRIX_TORRENT_AJUSTES").unwrap_or_default();
        let ajuste = |nome: &str| ajustes.split(';').find_map(|a| a.split_once('=').filter(|(n, _)| *n == nome)?.1.parse().ok());
        let sessao = abrir(pasta, &guardado, dht, o.privado, &ajuste).await?;
        // Retomando, a sessão já traz o torrent com os metadados: não procura de novo.
        let mut torrent = sessao.with_torrents(|t| t.map(|(_, h)| h.clone()).find(|h| h.info_hash().as_string() == o.hash));
        let mut achar = {
            let (sessao, texto, arquivo) = (sessao.clone(), texto.to_owned(), o.arquivo.clone());
            let falta = torrent.is_none();
            tokio::spawn(async move {
                if !falta {
                    return Ok(None);
                }
                let qual = arquivo.map_or_else(|| AddTorrent::from_url(texto), AddTorrent::from_bytes);
                let opcoes = AddTorrentOptions { overwrite: true, ..Default::default() };
                sessao.add_torrent(qual, Some(opcoes)).await.map(|r| r.into_handle()).map_err(|e| format!("{e:#}"))
            })
        };
        let (mut feito, mut andou, mut limitado) = (0, Instant::now(), 0);
        let fim = loop {
            let pedido = limite.load(Ordering::Relaxed);
            if pedido != limitado {
                limitado = pedido;
                sessao.ratelimits.set_download_bps(std::num::NonZeroU32::new(pedido));
            }
            if parar.load(Ordering::Acquire) {
                break Fim::Pronto(json!({"parou": true}));
            }
            if andou.elapsed() > DESISTE {
                break Fim::Trocar("nada chegou".into());
            }
            let Some(t) = &torrent else {
                match tokio::time::timeout(TIQUE, &mut achar).await {
                    Ok(Ok(Ok(achado))) => { torrent = achado; andou = Instant::now(); }
                    Ok(Ok(Err(erro))) => break Fim::Trocar(erro),
                    Ok(Err(erro)) => break Fim::Trocar(erro.to_string()),
                    Err(_) => {
                        if !emitir(&json!({"metadados": false, "estado": 2, "total": 0, "feito": 0, "velocidade": 0, "pares": 0, "fontes": 0})) {
                            break Fim::Pronto(json!({"parou": true}));
                        }
                    }
                }
                continue;
            };
            let s = t.stats();
            if let Some(erro) = s.error {
                break Fim::Trocar(erro);
            }
            // O mesmo número que a libtorrent dá: 1 confere o disco, 3 baixa.
            let conferindo = matches!(s.state, TorrentStatsState::Initializing { .. });
            if s.finished && !conferindo {
                break Fim::Pronto(json!({"fim": arquivos(t, pasta)?}));
            }
            if conferindo || s.progress_bytes != feito {
                feito = s.progress_bytes;
                andou = Instant::now();
            }
            let (velocidade, pares) = s.live.map_or((0, 0), |l| ((l.download_speed.mbps * 1_048_576.0) as u64, l.snapshot.peer_stats.live));
            if !emitir(&json!({
                "metadados": true, "estado": if conferindo { 1 } else { 3 }, "total": s.total_bytes, "feito": s.progress_bytes,
                "velocidade": velocidade, "pares": pares, "fontes": 0,
            })) {
                break Fim::Pronto(json!({"parou": true}));
            }
            tokio::time::sleep(TIQUE).await;
        };
        achar.abort();
        sessao.stop().await;
        let acabou = matches!(&fim, Fim::Pronto(v) if v.get("fim").is_some());
        let parou = matches!(&fim, Fim::Pronto(_)) && !acabou;
        match &torrent {
            Some(t) if parou && !matches!(t.stats().state, TorrentStatsState::Initializing { .. }) => {
                if let Err(erro) = guardar(t, pasta, &guardado, &o.hash) {
                    emitir(&json!({"aviso": format!("sem lista para retomar: {erro}")}));
                }
            }
            _ => {}
        }
        drop((torrent, sessao));
        if !parou {
            let _ = std::fs::remove_dir_all(&guardado);
        }
        Ok::<_, String>(fim)
    };
    match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => {
            let fim = rt.block_on(rodar).unwrap_or_else(Fim::Trocar);
            rt.shutdown_timeout(Duration::from_secs(2));
            fim
        }
        Err(erro) => Fim::Trocar(erro.to_string()),
    }
}
