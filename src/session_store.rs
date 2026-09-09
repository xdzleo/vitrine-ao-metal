//! Durable session checkpoints. Only the session worker reads/writes these files.
use serde::{Deserialize, Serialize};
use std::os::windows::fs::OpenOptionsExt;
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Played {
    pub seconds: u64,
    pub last_played: u64,
    pub sessions: u64,
    #[serde(skip)]
    pub label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Identity {
    pub pid: u32,
    pub created: u64,
    pub exe: PathBuf,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Active {
    pub target: String,
    pub name: String,
    pub steam_id: u32,
    pub xbox_id: Option<u64>,
    pub processes: Vec<Identity>,
    pub checkpoint: u64,
}
#[derive(Default, Serialize, Deserialize)]
struct Data {
    version: u32,
    history: BTreeMap<String, Played>,
    active: Option<Active>,
}
pub struct Store {
    dir: PathBuf,
    data: Data,
    _lock: File,
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn date_label(unix: u64) -> String {
    use windows::Win32::{Foundation::*, System::Time::*};
    let ticks = unix.saturating_add(11644473600).saturating_mul(10_000_000);
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err()
        {
            return String::new();
        }
    }
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}",
        local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute
    )
}
pub fn directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
}
impl Store {
    pub fn open(dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(0)
            .open(dir.join("session.lock"))?;
        let mut data = Data {
            version: 1,
            ..Default::default()
        };
        match File::open(dir.join("session.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(mut file) => {
                let mut bytes = Vec::new();
                Read::by_ref(&mut file)
                    .take(4 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)?;
                match serde_json::from_slice::<Data>(&bytes) {
                    Ok(saved)
                        if bytes.len() <= 4 * 1024 * 1024
                            && saved.version == 1
                            && saved.history.len() <= 4096 =>
                    {
                        data = saved
                    }
                    _ => {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "Histórico inválido; arquivo preservado para recuperação",
                        ))
                    }
                }
            }
        }
        Ok(Self {
            dir,
            data,
            _lock: lock,
        })
    }
    pub fn active(&self) -> Option<&Active> {
        self.data.active.as_ref()
    }
    pub fn history(&self) -> BTreeMap<String, Played> {
        let mut history = self.data.history.clone();
        for p in history.values_mut() {
            p.label = date_label(p.last_played);
        }
        history
    }
    pub fn begin(&mut self, active: Active) -> std::io::Result<()> {
        if !self.data.history.contains_key(&active.target) && self.data.history.len() >= 4096 {
            if let Some(oldest) = self
                .data
                .history
                .iter()
                .min_by_key(|(_, v)| v.last_played)
                .map(|(k, _)| k.clone())
            {
                self.data.history.remove(&oldest);
            }
        }
        let played = self.data.history.entry(active.target.clone()).or_default();
        played.sessions = played.sessions.saturating_add(1);
        played.last_played = played.last_played.max(active.checkpoint);
        self.data.active = Some(active);
        self.save()
    }
    pub fn checkpoint(&mut self, identities: Vec<Identity>, at: u64) -> std::io::Result<()> {
        if let Some(active) = self.data.active.as_mut() {
            // A backwards clock never subtracts playtime; a huge jump is not gameplay.
            let elapsed = at.saturating_sub(active.checkpoint).min(24 * 60 * 60);
            let played = self.data.history.entry(active.target.clone()).or_default();
            played.seconds = played.seconds.saturating_add(elapsed);
            played.last_played = played.last_played.max(at);
            active.checkpoint = active.checkpoint.max(at);
            active.processes = identities;
        }
        self.save()
    }
    /// Normal live checkpoints use monotonic elapsed time; wall-clock is metadata only.
    pub fn elapsed(
        &mut self,
        identities: Vec<Identity>,
        at: u64,
        seconds: u64,
    ) -> std::io::Result<()> {
        if let Some(active) = self.data.active.as_mut() {
            let played = self.data.history.entry(active.target.clone()).or_default();
            played.seconds = played.seconds.saturating_add(seconds);
            played.last_played = played.last_played.max(at);
            active.checkpoint = at;
            active.processes = identities;
        }
        self.save()
    }
    pub fn end(&mut self) -> std::io::Result<()> {
        self.data.active = None;
        self.save()
    }
    fn save(&self) -> std::io::Result<()> {
        atomic_write(
            &self.dir.join("session.json"),
            &serde_json::to_vec(&self.data)?,
        )
    }
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use windows::{core::PCWSTR, Win32::Storage::FileSystem::*};
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    let wide = |p: &Path| {
        p.as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    unsafe {
        MoveFileExW(
            PCWSTR(wide(&temporary).as_ptr()),
            PCWSTR(wide(path).as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoints_survive_restart_without_double_counting_and_lock_other_writers() {
        let dir =
            std::env::temp_dir().join(format!("vitrine-session-{}-{}", std::process::id(), now()));
        let mut store = Store::open(dir.clone()).unwrap();
        assert!(Store::open(dir.clone()).is_err());
        store
            .begin(Active {
                target: "game.exe".into(),
                name: "Game".into(),
                steam_id: 0,
                xbox_id: None,
                processes: vec![],
                checkpoint: 100,
            })
            .unwrap();
        store.checkpoint(vec![], 115).unwrap();
        drop(store);
        let mut store = Store::open(dir.clone()).unwrap();
        assert_eq!(store.history()["game.exe"].seconds, 15);
        store.checkpoint(vec![], 120).unwrap();
        store.checkpoint(vec![], 120).unwrap();
        store.end().unwrap();
        drop(store);
        let store = Store::open(dir.clone()).unwrap();
        assert!(store.active().is_none());
        assert_eq!(store.history()["game.exe"].seconds, 20);
        assert_eq!(store.history()["game.exe"].sessions, 1);
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn live_elapsed_is_independent_of_wall_clock_changes() {
        let dir =
            std::env::temp_dir().join(format!("vitrine-clock-{}-{}", std::process::id(), now()));
        let mut store = Store::open(dir.clone()).unwrap();
        store
            .begin(Active {
                target: "game".into(),
                name: "Game".into(),
                steam_id: 0,
                xbox_id: None,
                processes: vec![],
                checkpoint: 100,
            })
            .unwrap();
        store.elapsed(vec![], 1_000_000, 7).unwrap();
        store.elapsed(vec![], 50, 3).unwrap();
        assert_eq!(store.history()["game"].seconds, 10);
        assert_eq!(store.history()["game"].last_played, 1_000_000);
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn corrupt_file_is_preserved() {
        let dir =
            std::env::temp_dir().join(format!("vitrine-corrupt-{}-{}", std::process::id(), now()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("session.json"), b"broken").unwrap();
        assert!(Store::open(dir.clone()).is_err());
        assert_eq!(std::fs::read(dir.join("session.json")).unwrap(), b"broken");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
