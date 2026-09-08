//! Bounded, data-only protocol. UI providers never execute in the renderer.
#![allow(dead_code)]
use serde::{Deserialize, Serialize};

pub const MAX_ROWS: usize = 96;
pub const MAX_MESSAGE: usize = 128 * 1024;
pub const MAX_TEXT: usize = 2048;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub hwnd: u64,
    pub pid: u32,
    pub born: u64,
    pub exe: String,
    pub title: String,
    pub class: String,
}
impl Target {
    pub fn same_window(&self, other: &Self) -> bool {
        self.hwnd == other.hwnd && self.pid == other.pid && self.born == other.born
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Action {
    Invoke,
    Toggle,
    Select,
    Expand,
    Edit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub id: usize,
    pub name: String,
    pub automation_id: String,
    pub action: Action,
    pub password: bool,
    pub checked: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub target: Target,
    pub generation: u64,
    pub rows: Vec<Row>,
    pub notices: Vec<String>,
    pub truncated: bool,
    pub error: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    Inspect {
        target: Target,
    },
    Act {
        target: Target,
        generation: u64,
        id: usize,
        text: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub executables: Vec<String>,
    #[serde(default)]
    pub preferred_names: Vec<String>,
    #[serde(default)]
    pub crash: bool,
}
pub fn profiles() -> Vec<Profile> {
    serde_json::from_str(include_str!("../launcher_profiles/builtin.json"))
        .expect("bundled profiles")
}
pub fn classify<'a>(profiles: &'a [Profile], exe: &str) -> Option<&'a Profile> {
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    profiles
        .iter()
        .find(|p| p.executables.iter().any(|v| v.eq_ignore_ascii_case(file)))
}
pub fn bounded(text: &str, count: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(count)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_match_exact_executables() {
        let p = profiles();
        assert!(classify(&p, "C:\\Games\\REDlauncher.exe").is_some());
        assert!(classify(&p, "fakeREDlauncher.exe").is_none());
        assert!(classify(&p, "Launcher.exe").is_none());
        assert!(classify(&p, "Cyberpunk2077.exe").is_none());
    }
    #[test]
    fn recycled_handles_are_not_the_same_window() {
        let a = Target {
            hwnd: 1,
            pid: 2,
            born: 3,
            ..Default::default()
        };
        assert!(!a.same_window(&Target {
            born: 4,
            ..a.clone()
        }));
        assert!(!a.same_window(&Target {
            pid: 4,
            ..a.clone()
        }));
    }
    #[test]
    fn untrusted_labels_are_bounded_unicode() {
        assert_eq!(bounded("Olá\n\0 mundo", 4), "Olá ");
    }
}
