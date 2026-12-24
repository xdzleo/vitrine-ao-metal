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
    /// Empty means a dedicated launcher executable. Otherwise only these
    /// window classes are launcher UI; the same process can later host a game.
    #[serde(default)]
    pub window_classes: Vec<String>,
    /// Owner-drawn launchers without UIA actions use controller mouse input.
    #[serde(default)]
    pub mouse_classes: Vec<String>,
    /// Title fragments that mark the GAME window when launcher and game share a
    /// window class. Shadow of the Tomb Raider build 492 draws both in
    /// `TR11NxApp`; only the game's title carries "build". Without this the
    /// game was presented as a launcher and closed after the launch deadline.
    #[serde(default)]
    pub game_titles: Vec<String>,
    /// While its game is opening the launcher stays behind the artwork (see
    /// `sem_launcher`). `press`: it belongs to one game, so its Play button may
    /// be pressed. `hide`: a store client, whose visible Play button can belong
    /// to another game.
    #[serde(default)]
    pub skip: Skip,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Skip { #[default] Never, Press, Hide }
impl Profile {
    pub fn matches_class(&self, class: &str) -> bool {
        self.window_classes.is_empty() || self.window_classes.iter().any(|c|c==class)
    }
    pub fn controller_mouse(&self, class: &str) -> bool { self.mouse_classes.iter().any(|c|c==class) }
    pub fn is_game_title(&self, title: &str) -> bool { self.game_titles.iter().any(|t| !t.is_empty() && title.contains(t.as_str())) }
}
pub fn profiles() -> Vec<Profile> {
    serde_json::from_str(include_str!("../launcher_profiles/builtin.json"))
        .expect("bundled profiles")
}
/// One immutable profile set is shared by input routing and game detection.
/// Otherwise a user-added launcher could be counted as a game and disable input.
pub fn installed_profiles()->&'static [Profile]{
    static INSTALLED:std::sync::OnceLock<Vec<Profile>>=std::sync::OnceLock::new();
    INSTALLED.get_or_init(||{
        let mut profiles=profiles();
        if let Some(base)=std::env::var_os("LOCALAPPDATA"){
            let path=std::path::PathBuf::from(base).join("Vitrine/launcher_profiles.json");
            if let Ok(file)=std::fs::File::open(path){
                use std::io::Read;
                let mut text=String::new();
                if file.take(65537).read_to_string(&mut text).is_ok()&&text.len()<=65536{append_profiles(&mut profiles,&text);}
            }
        }
        profiles
    })
}
fn append_profiles(profiles:&mut Vec<Profile>,text:&str){
    if let Ok(extra)=serde_json::from_str::<Vec<Profile>>(text){
        profiles.extend(extra.into_iter().take(32).filter(|p|{
            !p.executables.is_empty()&&p.executables.len()<=16
                &&p.window_classes.len()<=16&&p.mouse_classes.len()<=16
                &&p.window_classes.iter().chain(&p.mouse_classes).all(|c|!c.is_empty()&&c.len()<=128)
                &&p.executables.iter().all(|e|e.len()<=128&&e.to_ascii_lowercase().ends_with(".exe")&&!e.contains(['\\','/','*','?']))
        }));
    }
}
pub fn classify<'a>(profiles: &'a [Profile], exe: &str) -> Option<&'a Profile> {
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    // A bundled entry may name its folder too: the Rockstar client is just "Launcher.exe".
    let inside = |v: &str| exe.len() > v.len() && exe.is_char_boundary(exe.len() - v.len()) && exe[exe.len() - v.len()..].eq_ignore_ascii_case(v)
        && exe.as_bytes()[exe.len() - v.len() - 1] == b'\\';
    profiles
        .iter()
        .find(|p| p.executables.iter().any(|v| if v.contains('\\') { inside(v) } else { v.eq_ignore_ascii_case(file) }))
}
pub fn classify_window<'a>(profiles: &'a [Profile], target: &Target) -> Option<&'a Profile> {
    classify(profiles,&target.exe).filter(|p|p.matches_class(&target.class)&&!p.is_game_title(&target.title))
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
        assert_eq!(classify(&p, "C:\\Program Files\\Rockstar Games\\Launcher\\Launcher.exe").unwrap().name, "Rockstar Games");
        assert!(classify(&p, "C:\\Jogos\\Outro\\Launcher.exe").is_none() && classify(&p, "C:\\FakeRockstar Games\\Launcher\\Launcher.exe").is_none());
        // A Steam nunca é escondida; e só se aperta o "Jogar" de um launcher de um jogo só.
        assert_eq!(classify(&p, "steamwebhelper.exe").unwrap().skip, Skip::Never);
        assert_eq!(classify(&p, "REDlauncher.exe").unwrap().skip, Skip::Press);
        for loja in ["upc.exe", "EADesktop.exe", "RockstarGamesLauncher.exe", "EpicGamesLauncher.exe", "Battle.net.exe"] { assert_eq!(classify(&p, loja).unwrap().skip, Skip::Hide, "{loja}"); }
        assert!(classify(&p, "Cyberpunk2077.exe").is_none());
        // Batman: Arkham Asylum/City GOTY: o launcher é um executável próprio
        // (WinForms) e o jogo é outro; nada do launcher pode contar como jogo.
        let batman = classify(&p, "C:\\Steam\\steamapps\\common\\Batman Arkham Asylum GOTY\\Binaries\\BmLauncher.exe").expect("BmLauncher");
        assert!(batman.window_classes.is_empty(), "launcher dedicado: toda janela dele é launcher");
        assert!(classify(&p, "ShippingPC-BmGame.exe").is_none());
    }
    #[test]
    fn one_executable_can_host_a_launcher_and_the_game() {
        let p=profiles();let mut t=Target{exe:"D:/Games/SOTTR.exe".into(),class:"TR11NxApp".into(),..Default::default()};
        assert!(classify_window(&p,&t).unwrap().controller_mouse(&t.class));
        t.class="#32770".into();assert!(classify_window(&p,&t).is_some());
        assert!(!classify_window(&p,&t).unwrap().controller_mouse(&t.class));
        t.class="cdcSystemWindowClass".into();assert!(classify_window(&p,&t).is_none());
        // Build 492: same class, the game title carries "build".
        t.class="TR11NxApp".into();t.title="Shadow of the Tomb Raider v1.0 build 492.0_64".into();assert!(classify_window(&p,&t).is_none());
        t.title="Shadow of the Tomb Raider".into();assert!(classify_window(&p,&t).is_some());
        t.class="TR11NxApp".into();t.exe="D:/Other/FakeSOTTR.exe".into();assert!(classify_window(&p,&t).is_none());
        assert!(classify(&p,"REDlauncher.exe").unwrap().matches_class("Anything"));
    }
    #[test]
    fn local_profiles_use_the_same_launcher_game_classification(){
        let mut p=profiles();
        append_profiles(&mut p,r#"[{"name":"Custom","executables":["Custom.EXE"],"window_classes":["LauncherUI"]},{"name":"Bad","executables":["*.exe"]}]"#);
        let mut t=Target{exe:"C:/Games/Custom.exe".into(),class:"LauncherUI".into(),..Default::default()};
        assert!(classify_window(&p,&t).is_some());
        t.class="GameUI".into();assert!(classify_window(&p,&t).is_none());
        assert!(classify(&p,"*.exe").is_none());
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
