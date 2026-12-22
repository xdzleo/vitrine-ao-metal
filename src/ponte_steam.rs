//! Ponte repack/Xbox → Steam ("conquistas_steam=1" nas preferências).
//!
//! Conquista ganha num repack ou num jogo do Xbox é desbloqueada também na conta
//! Steam, no mesmo jogo, pelo auxiliar `steam_achievements` (o mesmo caminho do
//! Steam Achievement Manager: `SetAchievement` + `StoreStats` pelo cliente).
//!
//! SÓ COM A OPÇÃO LIGADA: desbloquear na Steam é permanente e aparece no perfil
//! (ver `steam_account::unlock`). Ligar a opção é a ação explícita da pessoa.
//!
//! COMO CASA:
//! - Repack: o emulador da Steam grava o `apiname` e o appid é o do jogo, então
//!   a conquista é a mesma, sem adivinhar nada.
//! - Xbox: não há appid nem `apiname`. O jogo é achado na loja da Steam pelo nome
//!   e a conquista pelo nome normalizado (`normalize_achievement`), comparado com
//!   o nome no idioma do cliente e com o nome em inglês.
//!
//! O cliente Steam precisa estar aberto e o jogo precisa estar na conta (comprado,
//! ou adicionado à biblioteca de forma que o cliente aceite as estatísticas dele).
//! Se não estiver, o auxiliar recusa e a Vitrine só avisa.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use crate::steam_account::{normalize_achievement, Achievement};

static LIGADA: AtomicBool = AtomicBool::new(false);

pub fn escolher(ligada: bool) {
    LIGADA.store(ligada, Ordering::Relaxed);
}

pub fn ligada() -> bool {
    LIGADA.load(Ordering::Relaxed)
}

enum Pedido {
    /// Conquista de repack: appid e `apiname` exatos.
    Repack { appid: u32, api: String, titulo: String },
    /// Conquista do Xbox: o jogo pelo nome (ou appid, se a Vitrine já sabe) e a conquista pelo nome.
    Xbox { jogo: String, appid: u32, titulo: String },
}

pub struct Ponte {
    tx: mpsc::Sender<Pedido>,
    rx: mpsc::Receiver<String>,
}

impl Ponte {
    pub fn start() -> Self {
        let (tx, pedidos) = mpsc::channel::<Pedido>();
        let (avisos, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-ponte-steam".into()).spawn(move || {
            let mut jogos: HashMap<String, Option<u32>> = HashMap::new();
            let mut listas: HashMap<u32, Vec<Achievement>> = HashMap::new();
            let mut ingles: HashMap<u32, HashMap<String, crate::conquistas_extra::Info>> = HashMap::new();
            let mut conta = None;
            while let Ok(pedido) = pedidos.recv() {
                // As listas são da conta aberta na Steam: com outra, "já estava" seria mentira.
                let agora = crate::steam_account::logged_account().map(|c| c.steam_id);
                if agora.is_some() && agora != conta { listas.clear(); conta = agora; }
                let aviso = atender(pedido, &mut jogos, &mut listas, &mut ingles, false);
                eprintln!("conquistas na steam: {aviso}");
                if avisos.send(aviso).is_err() { return; }
                crate::wake::notify();
            }
        });
        Self { tx, rx }
    }

    /// Uma conquista que o observador de repack ou do Xbox acabou de ver.
    /// `jogo`/`appid_do_jogo` são do jogo aberto pela Vitrine.
    pub fn conquista(&self, earned: &crate::achievement_watch::Earned, jogo: &str, appid_do_jogo: u32) {
        if !ligada() { return; }
        let pedido = if let Some(resto) = earned.key.strip_prefix("repack:") {
            let Some((appid, api)) = resto.split_once(':') else { return };
            let Ok(appid) = appid.parse() else { return };
            Pedido::Repack { appid, api: api.to_owned(), titulo: earned.title.clone() }
        } else if earned.key.starts_with("xbox:") && !jogo.is_empty() {
            Pedido::Xbox { jogo: jogo.to_owned(), appid: appid_do_jogo, titulo: earned.title.clone() }
        } else {
            return;
        };
        let _ = self.tx.send(pedido);
    }

    pub fn aviso(&self) -> Option<String> {
        self.rx.try_recv().ok()
    }
}

/// A conquista da lista da Steam que tem esse nome (no idioma do cliente ou em inglês).
///
/// DUAS COM O MESMO NOME NÃO CASAM: ia a primeira da lista, e o desbloqueio na Steam é
/// permanente. É a mesma regra da ida ao Xbox (`unique_achievement_names`): na dúvida,
/// nada.
pub fn casar<'a>(lista: &'a [Achievement], ingles: &HashMap<String, crate::conquistas_extra::Info>, titulo: &str) -> Option<&'a Achievement> {
    let alvo = normalize_achievement(titulo);
    if alvo.is_empty() { return None; }
    let unica = |achadas: Vec<&'a Achievement>| match achadas.as_slice() { [uma] => Some(Some(*uma)), [] => None, _ => Some(None) };
    if let Some(r) = unica(lista.iter().filter(|a| normalize_achievement(&a.name) == alvo).collect()) { return r; }
    unica(lista.iter().filter(|a| ingles.get(&a.id).is_some_and(|i| normalize_achievement(&i.title) == alvo)).collect()).flatten()
}

fn appid_pelo_nome(jogo: &str) -> Option<u32> {
    // Instalado na Steam primeiro: sem rede e sem engano de edição.
    let chave = crate::steam::chave(jogo);
    if let Some(g) = crate::installed::steam_games().into_iter().find(|g| crate::steam::chave(&g.name) == chave) {
        return Some(g.app_id);
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    rt.block_on(crate::sources::buscar_na_loja(jogo)).map(|(appid, _)| appid)
}

fn atender(
    pedido: Pedido,
    jogos: &mut HashMap<String, Option<u32>>,
    listas: &mut HashMap<u32, Vec<Achievement>>,
    ingles: &mut HashMap<u32, HashMap<String, crate::conquistas_extra::Info>>,
    so_conferir: bool,
) -> String {
    let (appid, titulo, api) = match pedido {
        Pedido::Repack { appid, api, titulo } => (appid, titulo, Some(api)),
        Pedido::Xbox { jogo, appid, titulo } => {
            /* SÓ O QUE FOI ACHADO FICA GUARDADO. Uma busca que falhava (rede) deixava o
             * jogo como "não existe na Steam" até fechar o Tungsten, e o mesmo valia
             * para os nomes em inglês, abaixo: daí em diante nenhuma conquista casava. */
            let appid = if appid != 0 { Some(appid) } else {
                match jogos.get(&jogo).copied().flatten() {
                    Some(id) => Some(id),
                    None => { let achado = appid_pelo_nome(&jogo); if achado.is_some() { jogos.insert(jogo.clone(), achado); } achado }
                }
            };
            let Some(appid) = appid else { return format!("\"{jogo}\" não foi achado na Steam") };
            (appid, titulo, None)
        }
    };
    if !listas.contains_key(&appid) {
        match crate::steam_account::achievements(appid) {
            /* LISTA VAZIA É O QUE O CLIENTE DEVOLVE PARA JOGO QUE NÃO ESTÁ NA CONTA, e não fica
             * guardada: pode ser só a Steam ainda abrindo, e daí em diante nenhuma conquista
             * deste jogo ia, até fechar o Tungsten. */
            Ok(l) if l.is_empty() => return format!("\"{titulo}\": o jogo {appid} não está na sua biblioteca Steam"),
            Ok(l) => { listas.insert(appid, l); }
            Err(e) => return format!("\"{titulo}\": a Steam não abriu as conquistas do jogo {appid} ({e})"),
        }
    }
    let lista = listas.get_mut(&appid).expect("inserida acima");
    let id = match &api {
        Some(api) => lista.iter().find(|a| a.id.eq_ignore_ascii_case(api)).map(|a| a.id.clone()),
        None => {
            if ingles.get(&appid).is_none_or(|m| m.is_empty()) {
                ingles.insert(appid, crate::conquistas_extra::steam_schema_lang(appid, "english"));
            }
            casar(lista, &ingles[&appid], &titulo).map(|a| a.id.clone())
        }
    };
    let Some(id) = id else { return format!("\"{titulo}\" não existe no jogo {appid} da Steam") };
    if lista.iter().any(|a| a.id == id && a.unlocked) {
        return format!("\"{titulo}\" já estava desbloqueada na Steam");
    }
    if so_conferir {
        return format!("\"{titulo}\" casou com {id} no jogo {appid} da Steam (só conferido, nada desbloqueado)");
    }
    match crate::steam_account::unlock(appid, std::slice::from_ref(&id)) {
        Ok(r) if r.unlocked.contains(&id) => {
            if let Some(a) = lista.iter_mut().find(|a| a.id == id) { a.unlocked = true; }
            format!("\"{titulo}\" desbloqueada também na Steam")
        }
        Ok(_) => format!("\"{titulo}\": a Steam recusou o desbloqueio"),
        Err(e) => format!("\"{titulo}\": a Steam recusou o desbloqueio ({e})"),
    }
}

/// Diagnóstico (`--ponte-steam-conferir <jogo> <conquista>`): o caminho inteiro
/// de uma conquista do Xbox, menos o desbloqueio.
pub fn conferir(jogo: &str, titulo: &str) -> String {
    atender(Pedido::Xbox { jogo: jogo.into(), appid: 0, titulo: titulo.into() },
        &mut HashMap::new(), &mut HashMap::new(), &mut HashMap::new(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(id: &str, name: &str) -> Achievement {
        Achievement { id: id.into(), name: name.into(), ..Default::default() }
    }

    #[test]
    fn casa_pelo_nome_do_cliente_ou_em_ingles() {
        let lista = vec![a("ACH_1", "Primeira Vitória"), a("ACH_2", "Mestre do Jogo")];
        let mut en = HashMap::new();
        en.insert("ACH_2".to_string(), crate::conquistas_extra::Info { title: "Game Master™".into(), ..Default::default() });
        assert_eq!(casar(&lista, &en, "primeira vitoria").map(|a| a.id.as_str()), Some("ACH_1"));
        assert_eq!(casar(&lista, &en, "Game Master").map(|a| a.id.as_str()), Some("ACH_2"));
        assert_eq!(casar(&lista, &en, "Outra"), None);
        assert_eq!(casar(&lista, &en, ""), None);
        // Duas com o mesmo nome: nenhuma, em vez da primeira.
        let repetida = vec![a("ACH_1", "Sobrevivente"), a("ACH_9", "Sobrevivente!"), a("ACH_2", "Mestre do Jogo")];
        assert_eq!(casar(&repetida, &en, "Sobrevivente"), None);
        assert_eq!(casar(&repetida, &en, "Game Master").map(|a| a.id.as_str()), Some("ACH_2"));
    }
}
