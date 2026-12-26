//! O motor de torrent, num processo só dele: o rqbit (`torrent_rqbit.rs`) e, quando ele não
//! recebe nada, a libtorrent pela ponte de `native/torrent` (a do Hydra mais o que faltava). Nasce quando há transferência e morre com ela, então a memória da
//! libtorrent nunca fica na Vitrine, e uma falha dela não derruba o console.
//!
//! Conversa pela entrada e saída padrão:
//!   `torrent_host <magnet ou arquivo .torrent> <pasta> [arquivo da DHT]`: uma linha JSON por tique;
//!   `torrent_host --teste`: carrega a ponte, abre uma sessão e responde `ok`.
//! Qualquer linha na entrada, ou a entrada fechada, encerra guardando o que veio.
//!
//! Para medir: `MATRIX_TORRENT_MOTOR=rqbit` ou `libtorrent` usa só aquele, e
//! `MATRIX_TORRENT_AJUSTES=nome=valor;nome=valor` troca ajustes da libtorrent.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]
#[path = "../torrent_rqbit.rs"]
mod rqbit;
use serde_json::{json, Value};
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(100);
const TIQUES_POR_LINHA: u32 = 5;
/// Porta fixa: quem já nos conhece acha de novo na próxima vez. Ocupada, a libtorrent tenta
/// as seguintes, que é o que acontece com dois downloads juntos.
const PORTA: u16 = 26881;
const FINISHED: i32 = 4;
const SEEDING: i32 = 5;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

type Ptr = *mut c_void;

/// `ht_status` de `vendor/hydra-torrent/bridge.h`.
#[repr(C)]
#[derive(Default)]
struct Status {
    wanted: i64,
    done: i64,
    downloaded: i64,
    progress: f64,
    download_rate: i32,
    upload_rate: i32,
    peers: i32,
    seeds: i32,
    state: i32,
    metadata: i32,
}

struct Ponte {
    error: unsafe extern "C" fn() -> *mut c_char,
    string_free: unsafe extern "C" fn(*mut c_char),
    session_open: unsafe extern "C" fn(u16, *const c_char, *mut Ptr) -> c_int,
    session_save: unsafe extern "C" fn(Ptr, *const c_char) -> c_int,
    set: unsafe extern "C" fn(Ptr, *const c_char, *const c_char) -> c_int,
    prepare_file: unsafe extern "C" fn(*const c_char, *const c_char, *mut Ptr) -> c_int,
    private: unsafe extern "C" fn(Ptr, *mut i32) -> c_int,
    resume_load: unsafe extern "C" fn(*mut Ptr, *const c_char, *mut i32) -> c_int,
    resume_save: unsafe extern "C" fn(Ptr, Ptr, *const c_char, i32) -> c_int,
    session_free: unsafe extern "C" fn(Ptr),
    prepare: unsafe extern "C" fn(*const c_char, *const c_char, c_int, c_int, *mut Ptr) -> c_int,
    params_free: unsafe extern "C" fn(Ptr),
    tracker_count: unsafe extern "C" fn(Ptr, *mut i32) -> c_int,
    tracker_get: unsafe extern "C" fn(Ptr, i32, *mut *mut c_char, *mut i32) -> c_int,
    tracker_append: unsafe extern "C" fn(Ptr, *const c_char, i32) -> c_int,
    add: unsafe extern "C" fn(Ptr, Ptr, *mut Ptr) -> c_int,
    remove: unsafe extern "C" fn(Ptr, Ptr, c_int) -> c_int,
    handle_free: unsafe extern "C" fn(Ptr),
    pause: unsafe extern "C" fn(Ptr) -> c_int,
    resume: unsafe extern "C" fn(Ptr) -> c_int,
    status: unsafe extern "C" fn(Ptr, *mut Status) -> c_int,
    info: unsafe extern "C" fn(Ptr, *mut *mut c_char, *mut i64, *mut i32) -> c_int,
    file: unsafe extern "C" fn(Ptr, i32, *mut *mut c_char, *mut i64) -> c_int,
}

impl Ponte {
    fn carregar() -> Result<Self, String> {
        let caminho = caminho_da_ponte();
        let largo: Vec<u16> = OsStr::new(&caminho).encode_wide().chain(Some(0)).collect();
        unsafe {
            let modulo = LoadLibraryW(largo.as_ptr());
            if modulo.is_null() {
                return Err("nao carregou a ponte".into());
            }
            macro_rules! f {
                ($nome:literal) => {{
                    let simbolo = GetProcAddress(modulo, concat!($nome, "\0").as_ptr() as *const c_char);
                    if simbolo.is_null() {
                        return Err(concat!("ponte sem ", $nome).into());
                    }
                    std::mem::transmute(simbolo)
                }};
            }
            Ok(Self {
                error: f!("ht_error"),
                string_free: f!("ht_string_free"),
                session_open: f!("ht_session_open"),
                session_save: f!("ht_session_save"),
                set: f!("ht_set"),
                prepare_file: f!("ht_prepare_file"),
                private: f!("ht_private"),
                resume_load: f!("ht_resume_load"),
                resume_save: f!("ht_resume_save"),
                session_free: f!("ht_session_free"),
                prepare: f!("ht_prepare"),
                params_free: f!("ht_params_free"),
                tracker_count: f!("ht_tracker_count"),
                tracker_get: f!("ht_tracker_get"),
                tracker_append: f!("ht_tracker_append"),
                add: f!("ht_add"),
                remove: f!("ht_remove"),
                handle_free: f!("ht_handle_free"),
                pause: f!("ht_pause"),
                resume: f!("ht_resume"),
                status: f!("ht_get_status"),
                info: f!("ht_info"),
                file: f!("ht_file"),
            })
        }
    }

    /// Transforma o código de retorno da ponte em `Result`.
    unsafe fn ok(&self, codigo: c_int) -> Result<(), String> {
        if codigo == 0 {
            return Ok(());
        }
        let erro = (self.error)();
        Err(self.texto(erro).unwrap_or_else(|| "erro da ponte".into()))
    }

    /// Copia e devolve à ponte um texto que é dela.
    unsafe fn texto(&self, p: *mut c_char) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let texto = CStr::from_ptr(p).to_string_lossy().into_owned();
        (self.string_free)(p);
        Some(texto)
    }

    /// Os trackers de reserva entram num nível depois dos do magnet: são para quando
    /// os dele já morreram, o que é a regra em magnet antigo.
    unsafe fn reforcar_trackers(&self, params: Ptr) -> Result<(), String> {
        let reserva: Vec<String> =
            serde_json::from_str(include_str!("../../vendor/hydra-torrent/trackers.json")).map_err(|e| e.to_string())?;
        let mut quantos = 0;
        self.ok((self.tracker_count)(params, &mut quantos))?;
        let mut conhecidos = std::collections::HashSet::new();
        let mut maior = -1;
        for i in 0..quantos {
            let (mut url, mut nivel) = (null_mut(), 0);
            self.ok((self.tracker_get)(params, i, &mut url, &mut nivel))?;
            conhecidos.extend(self.texto(url));
            maior = maior.max(nivel);
        }
        for url in reserva.iter().filter(|u| !conhecidos.contains(*u)) {
            let c = CString::new(url.as_str()).map_err(|e| e.to_string())?;
            self.ok((self.tracker_append)(params, c.as_ptr(), maior + 1))?;
        }
        Ok(())
    }

    unsafe fn arquivos(&self, torrent: Ptr) -> Result<Vec<Value>, String> {
        let (mut nome, mut tamanho, mut quantos) = (null_mut(), 0, 0);
        self.ok((self.info)(torrent, &mut nome, &mut tamanho, &mut quantos))?;
        let _ = self.texto(nome);
        let mut lista = Vec::with_capacity(quantos.max(0) as usize);
        for i in 0..quantos {
            let (mut caminho, mut bytes) = (null_mut(), 0);
            self.ok((self.file)(torrent, i, &mut caminho, &mut bytes))?;
            lista.push(json!({"caminho": self.texto(caminho), "bytes": bytes}));
        }
        Ok(lista)
    }
}

/// A ponte fica em `media`, junto com os outros componentes.
fn caminho_da_ponte() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent()
        .unwrap_or(Path::new("."))
        .join("media/hydra_torrent_bridge.dll")
}

fn emitir(linha: &Value) -> bool {
    let mut saida = std::io::stdout().lock();
    writeln!(saida, "{linha}").and_then(|_| saida.flush()).is_ok()
}

/// O que já foi conferido, guardado na pasta do download ao parar por bem.
const RETOMAR: &str = ".vitrine-retomar.dat";

/// Guarda o que já está conferido, para o próximo começo não reler o jogo inteiro.
///
/// A ORDEM IMPORTA: primeiro a lista das peças, depois os arquivos são descarregados no
/// disco, e só então a lista passa a valer. Ao contrário, uma queda de luz deixaria a lista
/// dizendo que há no disco o que o Windows ainda não tinha gravado.
unsafe fn guardar(ponte: &Ponte, sessao: Ptr, torrent: Ptr, pasta: &Path) -> Result<(), String> {
    let (vale, espera) = (pasta.join(RETOMAR), pasta.join(".vitrine-retomar.espera"));
    let c = CString::new(espera.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    ponte.ok((ponte.resume_save)(sessao, torrent, c.as_ptr(), 8000))?;
    for arquivo in ponte.arquivos(torrent)? {
        let caminho = pasta.join(arquivo["caminho"].as_str().unwrap_or_default());
        match std::fs::OpenOptions::new().write(true).open(&caminho) {
            Ok(f) => f.sync_all().map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    std::fs::rename(espera, vale).map_err(|e| e.to_string())
}

/// Primeiro o rqbit. Quem já vinha pela libtorrent continua nela, que tem a lista das peças.
fn baixar(origem: &str, pasta: &str, dht: Option<&str>) -> Result<Value, String> {
    let parar = Arc::new(AtomicBool::new(false));
    let limite = Arc::new(AtomicU32::new(0));
    {
        let (parar, limite) = (parar.clone(), limite.clone());
        std::thread::spawn(move || {
            // "limite 5000000" segura a velocidade (zero solta). Qualquer outra linha, ou a
            // Vitrine fechando o canal, é para parar.
            for linha in std::io::stdin().lock().lines().map_while(Result::ok) {
                let Some(n) = linha.strip_prefix("limite ").and_then(|n| n.trim().parse::<u64>().ok()) else { break };
                limite.store(n.min(i32::MAX as u64) as u32, Ordering::Relaxed);
            }
            parar.store(true, Ordering::Release);
        });
    }
    let raiz = Path::new(pasta);
    let motor = std::env::var("MATRIX_TORRENT_MOTOR").unwrap_or_default();
    if motor != "libtorrent" && !raiz.join(RETOMAR).is_file() {
        match rqbit::baixar(origem, raiz, dht.map(|d| Path::new(d).with_extension("json")).as_deref(), &parar, &limite, emitir) {
            rqbit::Fim::Pronto(fim) => return Ok(fim),
            rqbit::Fim::Trocar(motivo) if motor == "rqbit" => return Err(motivo),
            rqbit::Fim::Trocar(motivo) => {
                emitir(&json!({"aviso": format!("rqbit: {motivo}; segue pela libtorrent")}));
            }
        }
    }
    por_libtorrent(&Ponte::carregar()?, origem, pasta, dht, &parar, &limite)
}

fn por_libtorrent(ponte: &Ponte, origem: &str, pasta: &str, dht: Option<&str>, parar: &AtomicBool, limite: &AtomicU32) -> Result<Value, String> {
    let raiz = PathBuf::from(pasta);
    let magnet = origem.starts_with("magnet:");
    let origem = CString::new(origem).map_err(|e| e.to_string())?;
    let pasta = CString::new(pasta).map_err(|e| e.to_string())?;
    let dht = dht.map(CString::new).transpose().map_err(|e| e.to_string())?;
    let dht_ptr = dht.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
    unsafe {
        let mut sessao = null_mut();
        ponte.ok((ponte.session_open)(PORTA, dht_ptr, &mut sessao))?;
        for ajuste in std::env::var("MATRIX_TORRENT_AJUSTES").unwrap_or_default().split(';') {
            if let Some((nome, valor)) = ajuste.split_once('=') {
                let (nome, valor) = (CString::new(nome).unwrap_or_default(), CString::new(valor).unwrap_or_default());
                ponte.ok((ponte.set)(sessao, nome.as_ptr(), valor.as_ptr()))?;
            }
        }
        let mut params = null_mut();
        let mut privado = 0;
        if magnet {
            ponte.ok((ponte.prepare)(origem.as_ptr(), pasta.as_ptr(), 0, 0, &mut params))?;
        } else {
            ponte.ok((ponte.prepare_file)(origem.as_ptr(), pasta.as_ptr(), &mut params))?;
            ponte.ok((ponte.private)(params, &mut privado))?;
        }
        // Torrent privado só fala com o tracker dele.
        if privado == 0 {
            ponte.reforcar_trackers(params)?;
        }
        /* SÓ VALE UMA VEZ: a lista sai do disco assim que é lida, e volta quando a parada for
         * por bem. Se o PC cair no meio, não há lista velha para acreditar: confere tudo. */
        let guardado = raiz.join(RETOMAR);
        if guardado.is_file() {
            let c = CString::new(guardado.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            let mut usou = 0;
            let _ = ponte.ok((ponte.resume_load)(&mut params, c.as_ptr(), &mut usou));
            let _ = std::fs::remove_file(&guardado);
        }
        let mut torrent = null_mut();
        ponte.ok((ponte.add)(sessao, params, &mut torrent))?;
        (ponte.params_free)(params);
        ponte.ok((ponte.resume)(torrent))?;

        let mut tique = 0;
        let mut fim = json!({"parou": true});
        let mut tem_metadados = false;
        let mut limitado = 0;
        loop {
            if parar.load(Ordering::Acquire) {
                break;
            }
            let pedido = limite.load(Ordering::Relaxed);
            if pedido != limitado {
                limitado = pedido;
                let valor = CString::new(pedido.to_string()).unwrap_or_default();
                let _ = ponte.ok((ponte.set)(sessao, c"download_rate_limit".as_ptr(), valor.as_ptr()));
            }
            let mut s = Status::default();
            ponte.ok((ponte.status)(torrent, &mut s))?;
            tem_metadados = s.metadata != 0;
            if s.metadata != 0 && (s.state == FINISHED || s.state == SEEDING) {
                fim = json!({"fim": ponte.arquivos(torrent)?});
                break;
            }
            if tique % TIQUES_POR_LINHA == 0 {
                let viva = emitir(&json!({
                    "metadados": s.metadata != 0, "estado": s.state, "total": s.wanted, "feito": s.done,
                    "velocidade": s.download_rate, "pares": s.peers, "fontes": s.seeds,
                }));
                if !viva {
                    break;
                }
            }
            tique += 1;
            std::thread::sleep(TICK);
        }
        // Só depois de a sessão fechar o disco está escrito e a Vitrine pode conferir.
        let _ = (ponte.pause)(torrent);
        if tem_metadados && fim.get("parou").is_some() {
            if let Err(erro) = guardar(ponte, sessao, torrent, &raiz) {
                emitir(&json!({"aviso": format!("sem lista para retomar: {erro}")}));
            }
        }
        if !dht_ptr.is_null() {
            let _ = (ponte.session_save)(sessao, dht_ptr);
        }
        let _ = (ponte.remove)(sessao, torrent, 0);
        (ponte.handle_free)(torrent);
        (ponte.session_free)(sessao);
        Ok(fim)
    }
}

fn teste(ponte: &Ponte) -> Result<Value, String> {
    unsafe {
        let mut sessao = null_mut();
        ponte.ok((ponte.session_open)(0, std::ptr::null(), &mut sessao))?;
        (ponte.session_free)(sessao);
    }
    Ok(json!({"ok": true}))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match args.as_slice() {
        [opcao] if opcao == "--teste" => Ponte::carregar().and_then(|ponte| teste(&ponte)),
        [origem, pasta] => baixar(origem, pasta, None),
        [origem, pasta, dht] => baixar(origem, pasta, Some(dht)),
        _ => Err("uso: torrent_host <magnet ou .torrent> <pasta> [arquivo da DHT]".into()),
    };
    let linha = resultado.unwrap_or_else(|erro| json!({"erro": erro}));
    let falhou = linha.get("erro").is_some();
    emitir(&linha);
    std::process::exit(i32::from(falhou));
}
