//! Detect transitions, never replay a profile's achievement history.
use std::{collections::HashSet, io::{BufRead, BufReader}, process::{Child, Stdio}, sync::mpsc};
use std::os::windows::process::CommandExt;
use crate::{game_session::Game, steam_account::Achievement};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Earned {
    pub key: String,
    pub title: String,
    pub description: String,
    pub icon_url: String,
    pub xbox_title: Option<u64>,
    pub xbox_account: String,
    pub xbox_confirmed: bool,
    pub gamerscore: u32,
}
#[derive(Default)]
pub struct Delta { known: HashSet<String>, obtained: HashSet<String>, initialized: bool }
impl Delta {
    pub fn observe(&mut self, values: impl IntoIterator<Item = (String, bool)>) -> Vec<String> {
        let mut earned = Vec::new();
        let mut count = 0;
        for (id, unlocked) in values {
            if id.is_empty() { continue; }
            count += 1;
            if unlocked && self.obtained.insert(id.clone()) && self.initialized && self.known.contains(&id) {
                earned.push(id.clone());
            }
            self.known.insert(id);
        }
        // Empty/error responses must not establish a baseline.
        if count > 0 { self.initialized = true; }
        earned
    }
}
/// Outra conta entrou na Steam? NÃO SABER NÃO É TROCAR: a Steam regrava o arquivo das contas,
/// e uma leitura que falhava nesse instante matava o vigia pelo resto do jogo.
fn trocou_de_conta(vista: &mut Option<String>, agora: Option<String>) -> bool {
    match (&*vista, agora) {
        (_, None) => false,
        (None, agora) => { *vista = agora; false }
        (Some(antes), Some(agora)) => *antes != agora,
    }
}
pub struct SteamWatch { child: Child, rx: mpsc::Receiver<Earned> }
impl SteamWatch {
    pub fn start(game: Game) -> Result<Self, String> {
        let root = crate::installed::steam_root().ok_or("Steam não encontrada")?;
        let helper = std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("steam_achievements.exe");
        let mut child = std::process::Command::new(helper).arg(root).arg(game.steam_id.to_string()).arg("watch")
            .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().map_err(|e| e.to_string())?;
        let stdout = child.stdout.take().ok_or("Sem canal de conquistas")?;
        let (tx, rx) = mpsc::channel();
        let mut account = crate::steam_account::logged_account().map(|a| a.steam_id);
        std::thread::spawn(move || {
            let mut delta = Delta::default();
            let mut art = crate::steam_art::load(game.steam_id);
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if trocou_de_conta(&mut account, crate::steam_account::logged_account().map(|a| a.steam_id)) { break; }
                #[derive(serde::Deserialize)]
                struct Response { status: String, #[serde(default)] achievements: Vec<Achievement> }
                let Ok(mut response) = serde_json::from_str::<Response>(&line) else { continue; };
                if response.status != "ok" { continue; }
                let earned = delta.observe(response.achievements.iter().map(|a|(a.id.clone(),a.unlocked)));
                for a in response.achievements.drain(..).filter(|a| earned.contains(&a.id)) {
                    if !art.contains_key(&a.id) { art = crate::steam_art::load(game.steam_id); }
                    let event = Earned { key: format!("steam:{}:{}", game.steam_id, a.id),
                        title: a.name, description: a.description, icon_url: art.get(&a.id).cloned().unwrap_or_default(),
                        xbox_title: game.xbox_id, xbox_account: game.xbox_account.clone(), xbox_confirmed: false, gamerscore: 0 };
                    if tx.send(event).is_err() { return; }
                    crate::wake::notify();
                }
            }
        });
        Ok(Self { child, rx })
    }
    pub fn poll(&self) -> Option<Earned> { self.rx.try_recv().ok() }
}
impl Drop for SteamWatch {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn so_outra_conta_para_o_vigia() {
        let mut vista = None;
        assert!(!trocou_de_conta(&mut vista, None));
        assert!(!trocou_de_conta(&mut vista, Some("a".into())), "a primeira que se leu");
        assert!(!trocou_de_conta(&mut vista, None), "arquivo sendo regravado");
        assert!(!trocou_de_conta(&mut vista, Some("a".into())));
        assert!(trocou_de_conta(&mut vista, Some("b".into())));
    }
    #[test]
    fn history_errors_duplicates_and_relocks_do_not_create_unlocks() {
        let mut d = Delta::default();
        assert!(d.observe(Vec::new()).is_empty());
        assert!(d.observe([("old".into(),true),("new".into(),false)]).is_empty());
        assert!(d.observe(Vec::new()).is_empty());
        assert_eq!(d.observe([("new".into(),true),("new".into(),true)]),vec!["new"]);
        assert!(d.observe([("old".into(),false),("new".into(),false)]).is_empty());
        assert!(d.observe([("old".into(),true),("new".into(),true)]).is_empty());
        assert!(d.observe([("newly_discovered_history".into(),true)]).is_empty());
    }
}
