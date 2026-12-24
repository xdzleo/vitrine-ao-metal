//! O COMPONENTE NUNCA ENTRA NUM JOGO ONLINE. A trava pelos nomes dos arquivos
//! (`protected.txt`) vê o anti-cheat que está na pasta; o VAC da Valve não deixa arquivo
//! nenhum nela, e um jogo de servidor pode vigiar o próprio processo. A ficha da loja da
//! Steam diz as duas coisas: sem resposta dela, ou sem saber qual é o jogo, não se entra.
use std::{collections::HashMap, path::PathBuf, sync::Mutex, time::{Duration, Instant}};

const UM_JOGADOR: u32 = 2;
const VAC: u32 = 8;
const MMO: u32 = 20;
const PVP_ONLINE: u32 = 36;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parecer { Pode, NaoPode, Esperando }

enum Ficha { Sabida(Vec<u32>), Pedida, Falhou(Instant) }
static FICHAS: Mutex<Option<HashMap<u32, Ficha>>> = Mutex::new(None);

fn arquivo() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Vitrine").join("jogos-categorias.txt"))
}
/// Uma linha por jogo: `appid:2,22,36`.
fn ler(texto: &str) -> HashMap<u32, Vec<u32>> {
    texto.lines().filter_map(|l| {
        let (id, categorias) = l.trim().split_once(':')?;
        let lista: Vec<u32> = categorias.split(',').filter_map(|c| c.parse().ok()).collect();
        (!lista.is_empty()).then_some((id.parse().ok()?, lista))
    }).collect()
}
/// A pasta é a de uma loja (e não uma cópia solta): é o jogo que fala com os servidores.
pub fn de_loja(caminho: &str) -> bool {
    let c = caminho.to_ascii_lowercase().replace('/', "\\");
    ["steam:", "com.epicgames", "uplay:", "origin2:", "vitrine-loja:", "\\steamapps\\", "\\epic games\\", "\\xboxgames\\", "\\windowsapps\\", "\\ea games\\", "\\origin games\\",
        "\\ubisoft game launcher\\", "\\battle.net\\", "\\riot games\\", "\\rockstar games\\", "\\gog galaxy\\games\\"].iter().any(|p| c.contains(p))
}
fn julgar(categorias: &[u32], loja: bool) -> Parecer {
    let tem = |c| categorias.contains(&c);
    if !tem(UM_JOGADOR) || tem(VAC) || loja && (tem(MMO) || tem(PVP_ONLINE)) { Parecer::NaoPode } else { Parecer::Pode }
}
pub fn parecer(steam_id: u32, loja: bool) -> Parecer {
    // Cópia solta, sem ficha: valem as travas dos arquivos. De loja e sem ficha: não se entra.
    if steam_id == 0 { return if loja { Parecer::NaoPode } else { Parecer::Pode }; }
    let mut trava = FICHAS.lock().unwrap_or_else(|e| e.into_inner());
    let fichas = trava.get_or_insert_with(|| arquivo().and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| ler(&t).into_iter().map(|(id, c)| (id, Ficha::Sabida(c))).collect()).unwrap_or_default());
    match fichas.get(&steam_id) {
        Some(Ficha::Sabida(c)) => return julgar(c, loja),
        Some(Ficha::Pedida) => return Parecer::Esperando,
        Some(Ficha::Falhou(quando)) if quando.elapsed() < Duration::from_secs(60) => return Parecer::Esperando,
        _ => {}
    }
    fichas.insert(steam_id, Ficha::Pedida);
    drop(trava);
    let _ = std::thread::Builder::new().name("jogo-online".into()).spawn(move || {
        let resposta = baixar(steam_id);
        let mut trava = FICHAS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(fichas) = trava.as_mut() else { return };
        fichas.insert(steam_id, resposta.map_or_else(|| Ficha::Falhou(Instant::now()), Ficha::Sabida));
        let texto: String = fichas.iter().filter_map(|(id, f)| match f {
            Ficha::Sabida(c) => Some(format!("{id}:{}\n", c.iter().map(u32::to_string).collect::<Vec<_>>().join(","))),
            _ => None,
        }).collect();
        if let Some(p) = arquivo().filter(|_| !texto.is_empty()) { let _ = std::fs::write(p, texto); }
    });
    Parecer::Esperando
}
/// O jogo tem o anti-cheat da Valve? Espera a resposta da loja: não chamar da thread da tela.
pub fn tem_vac(steam_id: u32) -> Option<bool> {
    let sabida = arquivo().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| ler(&t).remove(&steam_id));
    sabida.or_else(|| baixar(steam_id)).map(|c| c.contains(&VAC))
}
fn categorias(v: &serde_json::Value, appid: u32) -> Option<Vec<u32>> {
    let lista: Vec<u32> = v[appid.to_string()]["data"]["categories"].as_array()?.iter()
        .filter_map(|c| c["id"].as_u64().map(|n| n as u32)).collect();
    (!lista.is_empty()).then_some(lista)
}
fn baixar(appid: u32) -> Option<Vec<u32>> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    rt.block_on(async {
        let v: serde_json::Value = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().ok()?
            .get(format!("https://store.steampowered.com/api/appdetails?appids={appid}&filters=categories"))
            .send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
        categorias(&v, appid)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn online_fica_de_fora() {
        assert_eq!(julgar(&[1, 8, 36], true), Parecer::NaoPode); // Counter-Strike 2
        assert_eq!(julgar(&[1, 36, 9], true), Parecer::NaoPode); // só online
        assert_eq!(julgar(&[2, 1, 36], true), Parecer::NaoPode); // Elden Ring da loja
        assert_eq!(julgar(&[2, 1, 36], false), Parecer::Pode); // a cópia solta não vai aos servidores
        assert_eq!(julgar(&[2, 8], false), Parecer::NaoPode);
        assert_eq!(julgar(&[2, 22], true), Parecer::Pode); // Lies of P
    }
    #[test]
    fn de_loja_sem_ficha_nao_entra() {
        assert_eq!(parecer(0, true), Parecer::NaoPode);
        assert_eq!(parecer(0, false), Parecer::Pode);
        assert!(de_loja(r"D:\SteamLibrary\steamapps\common\Jogo\jogo.exe"));
        assert!(de_loja("steam://rungameid/730"));
        assert!(!de_loja(r"D:\Jogos\Cuphead\Cuphead.exe"));
    }
    #[test]
    fn guarda_e_le() {
        let m = ler("730:1,8,36\n\nlixo\n1627720:2,22\n9:\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m[&1627720], vec![2, 22]);
        let v = serde_json::json!({"730": {"success": true, "data": {"categories": [{"id": 1}, {"id": 8}]}}});
        assert_eq!(categorias(&v, 730), Some(vec![1, 8]));
        assert_eq!(categorias(&serde_json::json!({"9": {"success": false}}), 9), None);
    }
}
