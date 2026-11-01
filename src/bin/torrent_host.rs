//! O motor de magnets: a libtorrent, pela mesma ponte do Hydra, num processo só
//! dela. Nasce quando há transferência e morre com ela, então a memória da
//! libtorrent nunca fica na Vitrine, e uma falha dela não derruba o console.
//!
//! Conversa pela entrada e saída padrão:
//!   `torrent_host <magnet> <pasta>`: uma linha JSON por tique;
//!   `torrent_host --teste`: carrega a ponte, abre uma sessão e responde `ok`.
//! Qualquer linha na entrada, ou a entrada fechada, encerra guardando o que veio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde_json::{json, Value};
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(100);
const TIQUES_POR_LINHA: u32 = 5;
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
    session_new: unsafe extern "C" fn(u16, *mut Ptr) -> c_int,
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
                session_new: f!("ht_session_new"),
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

fn baixar(ponte: &Ponte, magnet: &str, pasta: &str) -> Result<Value, String> {
    let magnet = CString::new(magnet).map_err(|e| e.to_string())?;
    let pasta = CString::new(pasta).map_err(|e| e.to_string())?;
    let parar = Arc::new(AtomicBool::new(false));
    {
        let parar = parar.clone();
        std::thread::spawn(move || {
            let mut linha = String::new();
            let _ = std::io::stdin().lock().read_line(&mut linha);
            parar.store(true, Ordering::Release);
        });
    }
    unsafe {
        let mut sessao = null_mut();
        ponte.ok((ponte.session_new)(0, &mut sessao))?;
        let mut params = null_mut();
        ponte.ok((ponte.prepare)(magnet.as_ptr(), pasta.as_ptr(), 0, 0, &mut params))?;
        ponte.reforcar_trackers(params)?;
        let mut torrent = null_mut();
        ponte.ok((ponte.add)(sessao, params, &mut torrent))?;
        (ponte.params_free)(params);
        ponte.ok((ponte.resume)(torrent))?;

        let mut tique = 0;
        let mut fim = json!({"parou": true});
        loop {
            if parar.load(Ordering::Acquire) {
                break;
            }
            let mut s = Status::default();
            ponte.ok((ponte.status)(torrent, &mut s))?;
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
        let _ = (ponte.remove)(sessao, torrent, 0);
        (ponte.handle_free)(torrent);
        (ponte.session_free)(sessao);
        Ok(fim)
    }
}

fn teste(ponte: &Ponte) -> Result<Value, String> {
    unsafe {
        let mut sessao = null_mut();
        ponte.ok((ponte.session_new)(0, &mut sessao))?;
        (ponte.session_free)(sessao);
    }
    Ok(json!({"ok": true}))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = Ponte::carregar().and_then(|ponte| match args.as_slice() {
        [opcao] if opcao == "--teste" => teste(&ponte),
        [magnet, pasta] if magnet.starts_with("magnet:") => baixar(&ponte, magnet, pasta),
        _ => Err("uso: torrent_host <magnet> <pasta>".into()),
    });
    let linha = resultado.unwrap_or_else(|erro| json!({"erro": erro}));
    let falhou = linha.get("erro").is_some();
    emitir(&linha);
    std::process::exit(i32::from(falhou));
}
