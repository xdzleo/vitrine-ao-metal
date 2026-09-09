//! Lazy, isolated BitTorrent transport. aria2 runs only while a job transfers;
//! verified pieces/control files survive pause and power loss. No browser/UI.
use serde_json::{json, Value};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::{
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::*, Security::Cryptography::*, System::JobObjects::*};

#[derive(Debug)]
pub enum Error {
    Cancelled,
    Network,
    Disk,
    Missing,
    Invalid,
}
pub struct Engine {
    child: Child,
    job: HANDLE,
    http: reqwest::Client,
    endpoint: String,
    secret: String,
}
// HANDLE operations are thread-safe; Child mutation requires &mut self, and
// Drop cannot race a borrowed RPC future.
unsafe impl Send for Engine {}
unsafe impl Sync for Engine {}
impl Drop for Engine {
    fn drop(&mut self) {
        // Kill-on-close also covers dashboard failure and an unwinding task.
        unsafe {
            let _ = CloseHandle(self.job);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let parent = exe.parent().unwrap_or(Path::new("."));
    let path = parent.join("media/aria2c.exe");
    #[cfg(test)]
    if !path.is_file() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/aria2/aria2c.exe");
    }
    path
}
impl Engine {
    pub async fn start() -> Result<Self, Error> {
        let path = binary();
        let expected: Value = serde_json::from_str(include_str!("../vendor/aria2/provenance.json"))
            .map_err(|_| Error::Invalid)?;
        use sha2::{Digest, Sha256};
        let bytes = std::fs::read(&path).map_err(|_| Error::Missing)?;
        if format!("{:x}", Sha256::digest(bytes))
            != expected["files"]["aria2c.exe"]["sha256"]
                .as_str()
                .unwrap_or("")
        {
            return Err(Error::Invalid);
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|_| Error::Network)?;
        let port = listener.local_addr().map_err(|_| Error::Network)?.port();
        let mut random = [0u8; 32];
        unsafe {
            BCryptGenRandom(None, &mut random, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
                .ok()
                .map_err(|_| Error::Invalid)?;
        }
        let secret = random
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect::<String>();
        drop(listener);
        let http = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .map_err(|_| Error::Network)?;
        let mut command = std::process::Command::new(path);
        #[cfg(test)]
        if std::env::var_os("VITRINE_TORRENT_FIXTURE").is_some() {
            command.args(["--enable-dht=false", "--enable-dht6=false"]);
        }
        let mut child = command
            .args([
                "--no-conf",
                "--no-proxy=127.0.0.1,localhost",
                "--enable-rpc=true",
                "--rpc-listen-all=false",
                "--rpc-allow-origin-all=false",
                "--seed-time=0",
                "--seed-ratio=0",
                "--max-concurrent-downloads=1",
                "--file-allocation=none",
                "--auto-file-renaming=false",
                "--allow-overwrite=false",
                "--check-integrity=true",
                "--bt-save-metadata=true",
                "--bt-load-saved-metadata=true",
                "--bt-enable-lpd=false",
                "--console-log-level=error",
                "--summary-interval=0",
                "--auto-save-interval=1",
            ])
            .arg(format!("--rpc-listen-port={port}"))
            .arg(format!("--rpc-secret={secret}"))
            .arg(format!("--stop-with-process={}", std::process::id()))
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Error::Missing)?;
        let job = unsafe {
            let job = CreateJobObjectW(None, None).map_err(|_| {
                let _ = child.kill();
                let _ = child.wait();
                Error::Invalid
            })?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as _,
                std::mem::size_of_val(&limits) as u32,
            )
            .is_err()
                || AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).is_err()
            {
                let _ = CloseHandle(job);
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Invalid);
            }
            job
        };
        let engine = Self {
            child,
            job,
            http,
            endpoint: format!("http://127.0.0.1:{port}/jsonrpc"),
            secret,
        };
        for _ in 0..100 {
            if engine.rpc("getVersion", vec![]).await.is_ok() {
                return Ok(engine);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        Err(Error::Network)
    }
    async fn rpc(&self, method: &str, mut params: Vec<Value>) -> Result<Value, Error> {
        params.insert(0, json!(format!("token:{}", self.secret)));
        let body=serde_json::to_vec(&json!({"jsonrpc":"2.0","id":"vitrine","method":format!("aria2.{method}"),"params":params})).map_err(|_|Error::Invalid)?;
        let mut response = self
            .http
            .post(&self.endpoint)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|_| Error::Network)?;
        if !response.status().is_success() {
            return Err(Error::Network);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::Network)? {
            if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
                return Err(Error::Invalid);
            }
            bytes.extend_from_slice(&chunk);
        }
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
        if value.get("error").is_some() {
            return Err(Error::Invalid);
        }
        Ok(value["result"].clone())
    }
    async fn stop(&mut self, gid: &str) {
        let _ = self.rpc("forcePause", vec![json!(gid)]).await;
        let _ = self.rpc("shutdown", vec![]).await;
        // aria2 saves its piece bitmap during pause/shutdown. Drop remains the
        // fallback for an unresponsive child, never the normal pause path.
        for _ in 0..100 {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}
fn number(value: &Value, key: &str) -> u64 {
    value[key]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
fn completed_files(status: &Value, root: &Path) -> Result<Vec<crate::queue::Slot>, Error> {
    let canonical = std::fs::canonicalize(root).map_err(|_| Error::Disk)?;
    status["files"]
        .as_array()
        .ok_or(Error::Invalid)?
        .iter()
        .filter(|f| f["selected"] == "true")
        .map(|file| {
            let path = PathBuf::from(file["path"].as_str().ok_or(Error::Invalid)?);
            let actual = std::fs::canonicalize(&path).map_err(|_| Error::Disk)?;
            let relative = actual
                .strip_prefix(&canonical)
                .map_err(|_| Error::Invalid)?;
            let bytes = number(file, "length");
            if relative.as_os_str().is_empty()
                || std::fs::metadata(&actual).map_err(|_| Error::Disk)?.len() != bytes
            {
                return Err(Error::Invalid);
            }
            Ok(crate::queue::Slot {
                nome: relative.to_string_lossy().into_owned(),
                bytes,
                pronto: true,
                validador: String::new(),
            })
        })
        .collect()
}

pub async fn transfer(
    uri: &str,
    root: &Path,
    progress: &Arc<AtomicU64>,
    cancel: &Arc<AtomicBool>,
    mut size: impl FnMut(u64),
) -> Result<Vec<crate::queue::Slot>, Error> {
    std::fs::create_dir_all(root).map_err(|_| Error::Disk)?;
    let root = std::fs::canonicalize(root).map_err(|_| Error::Disk)?;
    let mut engine = Engine::start().await?;
    let uri = uri.strip_prefix("btih:").map_or_else(
        || uri.to_owned(),
        |hash| format!("magnet:?xt=urn:btih:{hash}"),
    );
    let mut options = json!({"dir":root.to_string_lossy(),"pause-metadata":"false"});
    #[cfg(test)]
    if let Ok(limit) = std::env::var("VITRINE_TORRENT_TEST_MAX_SPEED") {
        options["max-download-limit"] = json!(limit);
    }
    let metadata = root.join(".vitrine-source.torrent");
    let http_torrent = uri.starts_with("http://") || uri.starts_with("https://");
    // Reuse the exact metadata after pause. Re-downloading its HTTP URL would
    // fail on the already existing .torrent or accidentally select new content.
    let added = if http_torrent && metadata.is_file() {
        use base64::Engine as _;
        if std::fs::metadata(&metadata).map_err(|_| Error::Disk)?.len() > 4 * 1024 * 1024 {
            return Err(Error::Invalid);
        }
        let data = std::fs::read(&metadata).map_err(|_| Error::Disk)?;
        engine
            .rpc(
                "addTorrent",
                vec![
                    json!(base64::engine::general_purpose::STANDARD.encode(data)),
                    json!([]),
                    options,
                ],
            )
            .await?
    } else {
        if http_torrent {
            options["out"] = json!(".vitrine-source.torrent");
            options["follow-torrent"] = json!("true");
        }
        engine.rpc("addUri", vec![json!([uri]), options]).await?
    };
    let mut gid = added.as_str().ok_or(Error::Invalid)?.to_owned();
    let mut previous = 0;
    let mut total = 0;
    let mut last_byte = Instant::now();
    loop {
        if cancel.load(Ordering::Acquire) {
            engine.stop(&gid).await;
            return Err(Error::Cancelled);
        }
        let status = engine.rpc("tellStatus", vec![json!(gid)]).await?;
        if let Some(next) = status["followedBy"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(Value::as_str)
        {
            gid = next.into();
            continue;
        }
        let is_torrent = status.get("bittorrent").is_some();
        if is_torrent {
            let bytes = number(&status, "completedLength");
            let length = number(&status, "totalLength");
            if length != total {
                total = length;
                size(total);
            }
            if bytes != previous {
                previous = bytes;
                last_byte = Instant::now();
            }
            progress.store(bytes, Ordering::Relaxed);
            if let Some(free) = crate::download::livre_no_volume(&root) {
                if free < crate::queue::FOLGA_DISCO {
                    engine.stop(&gid).await;
                    return Err(Error::Disk);
                }
            }
        }
        match status["status"].as_str() {
            Some("complete") if is_torrent => {
                let files = completed_files(&status, &root)?;
                engine.stop(&gid).await;
                return Ok(files);
            }
            Some("error") => {
                eprintln!(
                    "torrent transport error code={}",
                    number(&status, "errorCode")
                );
                return Err(if number(&status, "errorCode") == 9 {
                    Error::Disk
                } else {
                    Error::Network
                });
            }
            Some("removed") => return Err(Error::Cancelled),
            _ => {}
        }
        if last_byte.elapsed() > Duration::from_secs(120) {
            engine.stop(&gid).await;
            return Err(Error::Network);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_completed_file_outside_the_download_root() {
        let root =
            std::env::temp_dir().join(format!("vitrine-torrent-path-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let outside = root.with_extension("outside");
        std::fs::write(&outside, b"test").unwrap();
        let value = json!({"files":[{"selected":"true","path":outside,"length":"4"}]});
        assert!(completed_files(&value, &root).is_err());
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir(root);
    }
}
