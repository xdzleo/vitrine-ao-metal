//! Requests from the console client to the running dashboard. Files are written
//! atomically in the user's profile; a directory notification wakes the existing
//! UI loop. No listener, polling thread, or second download engine is needed.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, Storage::FileSystem::*, System::Threading::*},
};

const MAX_REQUEST: u64 = 64 * 1024;
const MAX_REPLY: u64 = 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Download { title: String, uri: String },
    Queue,
}

pub fn valid_uri(uri: &str) -> bool {
    if uri.len() > 32 * 1024 || uri.chars().any(char::is_control) {
        return false;
    }
    if uri.starts_with("magnet:") {
        return crate::queue::infohash_de_magnet(uri).is_some();
    }
    reqwest::Url::parse(uri)
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

impl Request {
    pub fn validate(&self) -> Result<(), String> {
        if let Self::Download { title, uri } = self {
            if title.trim().is_empty() || title.len() > 512 || title.chars().any(char::is_control) {
                return Err("O título deve ter entre 1 e 512 bytes e não pode conter caracteres de controle.".into());
            }
            if !valid_uri(uri) {
                return Err("Use um magnet válido ou um endereço HTTP/HTTPS.".into());
            }
        }
        Ok(())
    }
}

pub fn root() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Vitrine"))
        .ok_or_else(|| "LOCALAPPDATA não está definido.".into())
}

fn folder(root: &Path) -> PathBuf {
    root.join("cli")
}
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("O pedido ou a resposta excedeu o limite de tamanho.".into());
    }
    Ok(bytes)
}

fn atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension(format!("{:016x}.tmp", rand::random::<u64>()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(&temporary, path).map_err(|e| e.to_string())
}

pub struct Ticket {
    pub reply: PathBuf,
}

pub fn submit(root: &Path, request: &Request) -> Result<Ticket, String> {
    request.validate()?;
    let folder = folder(root);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let nonce: u64 = rand::random();
    let name = format!("{now:032x}-{:08x}-{nonce:016x}", std::process::id());
    let path = folder.join(format!("{name}.request"));
    atomic(
        &path,
        &serde_json::to_vec(request).map_err(|e| e.to_string())?,
    )?;
    Ok(Ticket {
        reply: path.with_extension("response"),
    })
}

impl Ticket {
    pub fn wait(&self, timeout: Duration) -> Result<Value, String> {
        let until = Instant::now() + timeout;
        loop {
            if self.reply.is_file() {
                let value = serde_json::from_slice(&read_limited(&self.reply, MAX_REPLY)?)
                    .map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&self.reply);
                return Ok(value);
            }
            if Instant::now() >= until {
                return Err("Pedido salvo, mas o Tungsten não confirmou. Abra ou atualize o Tungsten; o pedido será processado ao abrir.".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

pub struct Pending {
    pub request: Request,
    path: PathBuf,
}

impl Pending {
    pub fn reply(self, value: Value) -> Result<(), String> {
        let reply = self.path.with_extension("response");
        // A crash after the queue was saved can replay a request. Identity-based
        // deduplication in Queue handles this; an old reply must not block it.
        if !reply.exists() {
            atomic(
                &reply,
                &serde_json::to_vec(&value).map_err(|e| e.to_string())?,
            )?;
        }
        fs::remove_file(&self.path).map_err(|e| e.to_string())
    }
}

pub struct Inbox {
    directory: PathBuf,
    notification: HANDLE,
    first: bool,
}

impl Inbox {
    pub fn open(root: &Path) -> Result<Self, String> {
        let directory = folder(root);
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let notification = unsafe {
            FindFirstChangeNotificationW(
                PCWSTR(wide(&directory).as_ptr()),
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME,
            )
            .map_err(|e| e.to_string())?
        };
        Ok(Self {
            directory,
            notification,
            first: true,
        })
    }

    pub fn handle(&self) -> HANDLE {
        self.notification
    }

    pub fn take(&mut self) -> Result<Vec<Pending>, String> {
        let recovering = self.first;
        let signaled = unsafe { WaitForSingleObject(self.notification, 0) } == WAIT_OBJECT_0;
        if !recovering && !signaled {
            return Ok(Vec::new());
        }
        // Rearm BEFORE scanning: a request arriving during the scan signals the
        // handle again, so the UI cannot sleep past it.
        if signaled {
            unsafe {
                FindNextChangeNotification(self.notification).map_err(|e| e.to_string())?;
            }
        }
        self.first = false;
        let mut paths: Vec<_> = fs::read_dir(&self.directory)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e == "request" || (recovering && e == "processing"))
            })
            .collect();
        paths.sort();
        let mut pending = Vec::new();
        for path in paths {
            let claimed = path.with_extension("processing");
            if path != claimed && fs::rename(&path, &claimed).is_err() {
                continue;
            }
            let result = read_limited(&claimed, MAX_REQUEST).and_then(|bytes| {
                let request: Request = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Pedido CLI inválido: {e}"))?;
                request.validate()?;
                Ok(request)
            });
            match result {
                Ok(request) => pending.push(Pending {
                    request,
                    path: claimed,
                }),
                Err(error) => {
                    Pending {
                        request: Request::Queue,
                        path: claimed,
                    }
                    .reply(serde_json::json!({"ok":false,"error":error}))?;
                }
            }
        }
        Ok(pending)
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.notification);
        }
    }
}

#[derive(Deserialize)]
struct Source {
    downloads: Vec<Download>,
}
#[derive(Deserialize)]
struct Download {
    title: String,
    uris: Vec<String>,
}

pub fn select_source(bytes: &[u8], query: &str) -> Result<Request, String> {
    if query.trim().is_empty() {
        return Err("Informe um texto para --match.".into());
    }
    let source: Source =
        serde_json::from_slice(bytes).map_err(|e| format!("Fonte JSON inválida: {e}"))?;
    let query = query.to_lowercase();
    let mut matches: Vec<_> = source
        .downloads
        .into_iter()
        .filter(|d| d.title.to_lowercase().contains(&query) && d.uris.iter().any(|u| valid_uri(u)))
        .collect();
    if matches.len() != 1 {
        let titles: Vec<_> = matches.iter().take(10).map(|d| d.title.as_str()).collect();
        return Err(format!(
            "{} resultados; use --match mais específico. {}",
            matches.len(),
            titles.join("; ")
        ));
    }
    let download = matches.pop().unwrap();
    let request = Request::Download {
        title: download.title,
        uri: download.uris.into_iter().find(|u| valid_uri(u)).unwrap(),
    };
    request.validate()?;
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "vitrine-cli-{}-{:x}",
            std::process::id(),
            rand::random::<u64>()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn rejects_commands_and_control_characters() {
        for uri in [
            "file:///C:/app.exe",
            "steam://run/1",
            "magnet:?xt=urn:btih:invalid",
            "https://host/file\nnext",
        ] {
            assert!(Request::Download {
                title: "Jogo".into(),
                uri: uri.into()
            }
            .validate()
            .is_err());
        }
        assert!(Request::Download {
            title: "Jogo\nuri=other".into(),
            uri: "https://host/file".into()
        }
        .validate()
        .is_err());
        assert!(serde_json::from_str::<Request>(r#"{"command":"run","exe":"cmd.exe"}"#).is_err());
    }

    #[test]
    fn source_selection_requires_one_usable_release() {
        let source = br#"{"downloads":[{"title":"Ocarina (1998)","uris":["https://host/old"]},{"title":"Ocarina (2026) [NUP]","uris":["file:///bad","https://host/new"]}]}"#;
        assert!(select_source(source, "ocarina").is_err());
        assert!(select_source(source, "missing").is_err());
        assert!(
            matches!(select_source(source,"2026").unwrap(), Request::Download{title,uri} if title.contains("2026") && uri=="https://host/new")
        );
    }

    #[test]
    fn directory_notification_claim_reply_and_crash_recovery() {
        let root = temp();
        let mut inbox = Inbox::open(&root).unwrap();
        assert!(inbox.take().unwrap().is_empty());
        let ticket = submit(&root, &Request::Queue).unwrap();
        assert_eq!(
            unsafe { WaitForSingleObject(inbox.handle(), 2000) },
            WAIT_OBJECT_0
        );
        let first = inbox.take().unwrap();
        assert_eq!(first.len(), 1);
        assert!(
            inbox.take().unwrap().is_empty(),
            "claimed requests cannot be dispatched twice"
        );
        drop(first); // Simulate exit before the download service acknowledged it.
        drop(inbox);
        let mut inbox = Inbox::open(&root).unwrap();
        let recovered = inbox.take().unwrap();
        assert_eq!(recovered.len(), 1);
        recovered
            .into_iter()
            .next()
            .unwrap()
            .reply(serde_json::json!({"ok":true}))
            .unwrap();
        assert_eq!(ticket.wait(Duration::from_secs(1)).unwrap()["ok"], true);
        drop(inbox);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupt_and_oversized_requests_are_rejected_individually() {
        let root = temp();
        let mut inbox = Inbox::open(&root).unwrap();
        fs::write(folder(&root).join("bad.request"), b"broken").unwrap();
        fs::write(
            folder(&root).join("huge.request"),
            vec![b' '; MAX_REQUEST as usize + 1],
        )
        .unwrap();
        let ticket = submit(&root, &Request::Queue).unwrap();
        let pending = inbox.take().unwrap();
        assert_eq!(pending.len(), 1);
        for name in ["bad", "huge"] {
            let value: Value = serde_json::from_slice(
                &fs::read(folder(&root).join(format!("{name}.response"))).unwrap(),
            )
            .unwrap();
            assert_eq!(value["ok"], false);
        }
        pending
            .into_iter()
            .next()
            .unwrap()
            .reply(serde_json::json!({"ok":true}))
            .unwrap();
        ticket.wait(Duration::from_secs(1)).unwrap();
        drop(inbox);
        fs::remove_dir_all(root).unwrap();
    }
}
