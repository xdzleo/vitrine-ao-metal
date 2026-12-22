//! Os jogos instalados pela Epic Games e pela GOG, lidos do disco e do registro, sem as lojas
//! abertas e sem conta nenhuma.
//!
//! EPIC: um arquivo `.item` (JSON) por jogo em `ProgramData`, escrito pelo próprio cliente. O jogo
//! abre pelo endereço que a Epic põe nos atalhos dela: é o cliente que faz o login e a nuvem dele.
//! GOG: uma chave de registro por jogo, com o executável. Ele abre direto, sem o Galaxy.

use crate::installed::{Game, Store};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const EPIC: &str = "com.epicgames.launcher://apps/";

/// O alvo é um jogo que o cliente da Epic abre?
pub fn e_epic(alvo: &str) -> bool {
    alvo.starts_with(EPIC)
}

fn manifestos() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\ProgramData")).join("Epic\\EpicGamesLauncher\\Data\\Manifests")
}

/// Onde cada jogo da Epic está, da última leitura.
static PASTAS: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

/// Os jogos das duas lojas, instalados por inteiro.
pub fn jogos() -> Vec<Game> {
    let mut v = da_epic();
    v.extend(gog());
    v
}

fn da_epic() -> Vec<Game> {
    let v = epic(&manifestos());
    *PASTAS.lock().unwrap_or_else(|e| e.into_inner()) = v.iter().map(|g| (g.target.clone(), g.install_dir.clone())).collect();
    v
}

/// A pasta de um jogo da Epic, pelo alvo dele.
pub fn pasta(alvo: &str) -> Option<PathBuf> {
    if !e_epic(alvo) { return None; }
    let lida = PASTAS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(a, _)| a == alvo).map(|(_, p)| p.clone());
    lida.or_else(|| da_epic().into_iter().find(|g| g.target == alvo).map(|g| g.install_dir))
}

fn epic(dir: &Path) -> Vec<Game> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("item")))
        .filter_map(|p| crate::update_store::read_bounded(&p, 4 * 1024 * 1024).ok())
        .filter_map(|b| ler_item(&b)).collect()
}

fn ler_item(json: &[u8]) -> Option<Game> {
    let v: serde_json::Value = serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json)).ok()?;
    let t = |c: &str| v[c].as_str().unwrap_or_default().trim();
    if v["bIsIncompleteInstall"].as_bool() == Some(true) || v["bIsApplication"].as_bool() == Some(false) { return None; }
    // A Unreal Engine e os complementos dela também têm manifesto.
    let categorias: Vec<&str> = v["AppCategories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).collect();
    if !categorias.is_empty() && !categorias.contains(&"games") { return None; }
    // Um conteúdo extra aponta para o jogo principal.
    let (app, principal) = (t("AppName"), t("MainGameAppName"));
    if !principal.is_empty() && principal != app { return None; }
    let pasta = PathBuf::from(t("InstallLocation"));
    let nome: String = t("DisplayName").chars().filter(|c| !matches!(c, '™' | '®' | '©' | '℠')).collect();
    if nome.is_empty() || !pasta.is_absolute() || !pasta.is_dir() { return None; }
    // Os códigos entram num endereço: só o que a Epic usa neles.
    let limpo = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    let (ns, item) = (t("CatalogNamespace"), t("CatalogItemId"));
    if !limpo(app) { return None; }
    let id = if limpo(ns) && limpo(item) { format!("{ns}%3A{item}%3A{app}") } else { app.to_string() };
    Some(Game { name: nome, app_id: 0, target: format!("{EPIC}{id}?action=launch&silent=true"), cover_url: String::new(), store: Store::Vitrine, install_dir: pasta })
}

fn gog() -> Vec<Game> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE as HKLM;
    const JOGOS: &str = "SOFTWARE\\WOW6432Node\\GOG.com\\Games";
    crate::instalado_onde::filhas(HKLM, JOGOS).into_iter().filter_map(|id| {
        let chave = format!("{JOGOS}\\{id}");
        let t = |c: &str| crate::instalado_onde::ler_texto(HKLM, &chave, c).map(|s| s.trim().to_string()).unwrap_or_default();
        do_registro(&t("gameName"), &t("exe"), &t("path"), &t("dependsOn"), &t("launchParam"))
    }).collect()
}

fn do_registro(nome: &str, exe: &str, pasta: &str, principal: &str, parametros: &str) -> Option<Game> {
    // Um extra depende do jogo; e um clássico do DOSBox não abre sem os parâmetros dele.
    if nome.is_empty() || !principal.is_empty() || !parametros.is_empty() || !crate::installed::is_playable_local_target(exe) { return None; }
    let install_dir = Some(PathBuf::from(pasta)).filter(|p| p.is_dir()).or_else(|| Path::new(exe).parent().map(Path::to_path_buf))?;
    Some(Game { name: nome.into(), app_id: 0, target: exe.into(), cover_url: String::new(), store: Store::Vitrine, install_dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_os_manifestos_da_epic() {
        let d = std::env::temp_dir().join(format!("vitrine-epic-{}", std::process::id()));
        let jogo = d.join("Hades");
        std::fs::create_dir_all(&jogo).unwrap();
        let item = |nome: &str, app: &str, principal: &str, categoria: &str, incompleto: bool, local: &Path| serde_json::json!({
            "FormatVersion": 0, "bIsIncompleteInstall": incompleto, "bIsApplication": true, "DisplayName": nome, "InstallLocation": local,
            "AppCategories": ["public", categoria, "applications"], "AppName": app, "MainGameAppName": principal,
            "CatalogNamespace": "min", "CatalogItemId": "fb39bac8278a4126989f0fe12e7353af", "LaunchExecutable": "x64/Hades.exe",
        }).to_string();
        for (n, t) in [
            item("Hades™", "Min", "Min", "games", false, &jogo),
            item("Extra", "MinDlc", "Min", "games", false, &jogo),
            item("Unreal Engine", "UE_5.5", "UE_5.5", "engines", false, &jogo),
            item("Baixando", "Outro", "Outro", "games", true, &jogo),
            item("Apagado", "Sumiu", "Sumiu", "games", false, &d.join("nada")),
            item("Endereço torto", "a&b", "a&b", "games", false, &jogo),
            "estragado".into(),
        ].into_iter().enumerate() { std::fs::write(d.join(format!("{n}.item")), t).unwrap(); }
        let v = epic(&d);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].name.as_str(), v[0].target.as_str()), ("Hades", "com.epicgames.launcher://apps/min%3Afb39bac8278a4126989f0fe12e7353af%3AMin?action=launch&silent=true"));
        assert!(e_epic(&v[0].target) && crate::launch::e_endereco(&v[0].target));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gog_so_o_jogo_que_abre_direto() {
        let exe = std::env::temp_dir().join(format!("vitrine-gog-{}.exe", std::process::id()));
        std::fs::write(&exe, b"x").unwrap();
        let e = exe.display().to_string();
        assert_eq!(do_registro("Jogo", &e, "", "", "").unwrap().target, e);
        assert!(do_registro("Extra", &e, "", "123", "").is_none());
        assert!(do_registro("Antigo", &e, "", "", "-conf dosbox.conf").is_none());
        let _ = std::fs::remove_file(&exe);
    }
}
