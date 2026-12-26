//! DIRETO PARA O JOGO: o launcher que fica entre o "Jogar" e o jogo não aparece.
//!
//! Três caminhos, do melhor para o que sobra:
//!
//! 1. O PRÓPRIO JOGO SABE PULAR. Cyberpunk 2077 e The Witcher 3 (`--launcher-skip`) e Baldur's Gate 3
//!    (`--skip-launcher`) têm um parâmetro para isso: o launcher nem abre.
//! 2. O LAUNCHER É DO JOGO, e não tem parâmetro. Ele abre atrás da arte do jogo que está abrindo, e o
//!    "Jogar" dele é apertado pela acessibilidade do Windows, como faz um leitor de tela.
//! 3. O CLIENTE É DE UMA LOJA (Rockstar, EA, Ubisoft…). Aberto com "abra este jogo", ele segue
//!    sozinho: só precisa ficar atrás da arte. Nele nada é apertado, porque o "Jogar" à vista pode ser
//!    o de outro jogo.
//!
//! NADA É CONTORNADO: o launcher continua rodando, com o login, a licença, a atualização e a nuvem
//! dele. E o que precisa da pessoa aparece: um pedido de senha, uma atualização que demora, um aviso.
//! O Y mostra o launcher na hora, e a chave fica em Configurações, Aplicativos.

use crate::bridge_model::{Action, Row};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static LIGADO: AtomicBool = AtomicBool::new(true);
pub fn escolher(ligado: bool) { LIGADO.store(ligado, Ordering::Release); }
pub fn ligado() -> bool { LIGADO.load(Ordering::Acquire) }

/// O parâmetro com que o jogo da Steam pula o launcher dele.
fn da_steam(appid: u32) -> Option<&'static str> {
    match appid {
        1091500 | 292030 => Some("--launcher-skip"), // Cyberpunk 2077, The Witcher 3
        1086940 => Some("--skip-launcher"),          // Baldur's Gate 3
        _ => None,
    }
}

/// O mesmo, para o executável instalado por fora da Steam (GOG).
fn do_executavel(exe: &str) -> Option<&'static str> {
    let nome = exe.rsplit(['/', '\\']).next().unwrap_or(exe).to_ascii_lowercase();
    match nome.as_str() {
        "redprelauncher.exe" | "redlauncher.exe" => Some("--launcher-skip"),
        _ => None,
    }
}

/// Os parâmetros para abrir este executável sem o launcher.
pub fn parametros(exe: &str) -> Option<&'static str> {
    ligado().then(|| do_executavel(exe)).flatten()
}

/// Um jogo da Steam com parâmetro próprio: o que passar ao `steam.exe`.
///
/// PELA LINHA DE COMANDO E NÃO POR `steam://run/…//parâmetros`: pelo endereço a Steam para e pergunta
/// à pessoa se aceita os parâmetros, numa janela dela. As opções de inicialização que a pessoa pôs no
/// jogo continuam valendo.
pub fn pela_steam(alvo: &str) -> Option<String> {
    let id = crate::inicio_steam::appid(alvo)?;
    parametros_da_steam(id).map(|p| format!("-applaunch {id} {p}"))
}
/// Só os parâmetros do jogo, para quem o pede à Steam de outro jeito (`inicio_steam`).
pub fn parametros_da_steam(id: u32) -> Option<&'static str> { ligado().then(|| da_steam(id)).flatten() }

/// Quanto tempo um launcher fica escondido, à espera de o jogo abrir sozinho.
pub const DO_JOGO: Duration = Duration::from_secs(20);
/// O cliente de uma loja confere a conta, a nuvem e a versão antes de abrir o jogo.
pub const DO_CLIENTE: Duration = Duration::from_secs(45);
/// Depois do "Jogar" apertado.
pub const DEPOIS_DE_APERTAR: Duration = Duration::from_secs(20);

/// Os nomes do botão num launcher sem perfil, dentro da pasta do próprio jogo.
const JOGAR: [&str; 11] = ["jogar", "play", "play game", "start game", "launch game", "launch", "start", "iniciar jogo", "iniciar", "jugar", "jouer"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passo {
    Esperar,
    /// O "Jogar" deste launcher está na linha com este número.
    Apertar(usize),
    /// Ele precisa da pessoa.
    Mostrar,
}

/// O que fazer com o que se leu do launcher escondido. `nomes`: os do perfil dele, se tem.
pub fn decidir(linhas: &[Row], nomes: &[String], apertar: bool, apertou: bool) -> Passo {
    let pede_login = |r: &Row| r.password || r.action == Action::Edit && {
        let n = r.name.to_lowercase();
        ["mail", "senha", "password", "usuário", "username"].iter().any(|p| n.contains(p))
    };
    if linhas.iter().any(pede_login) { return Passo::Mostrar; }
    if !apertar || apertou { return Passo::Esperar; }
    let e_jogar = |r: &&Row| {
        let n = r.name.trim().to_lowercase();
        matches!(r.action, Action::Invoke | Action::Select)
            && if nomes.is_empty() { JOGAR.contains(&n.as_str()) } else { nomes.iter().any(|p| p.to_lowercase() == n) }
    };
    linhas.iter().find(e_jogar).map_or(Passo::Esperar, |r| Passo::Apertar(r.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(id: usize, nome: &str, action: Action, password: bool) -> Row {
        Row { id, name: nome.into(), automation_id: String::new(), action, password, checked: false }
    }

    #[test]
    fn os_jogos_que_sabem_pular() {
        assert_eq!(pela_steam("steam://rungameid/1091500").as_deref(), Some("-applaunch 1091500 --launcher-skip"));
        assert_eq!(pela_steam("steam://rungameid/1086940").as_deref(), Some("-applaunch 1086940 --skip-launcher"));
        // O resto abre como sempre abriu, e um endereço com parâmetros não é mexido.
        for a in ["steam://rungameid/35140", "steam://run/1091500//+connect", "C:\\x\\Cyberpunk2077.exe", "steam://rungameid/1091500 -x"] { assert!(pela_steam(a).is_none(), "{a}"); }
        assert_eq!(parametros("D:\\GOG\\Cyberpunk 2077\\REDprelauncher.exe"), Some("--launcher-skip"));
        assert_eq!(parametros("D:\\GOG\\Cyberpunk 2077\\bin\\x64\\Cyberpunk2077.exe"), None);
    }

    #[test]
    fn aperta_so_o_jogar_e_uma_vez() {
        let linhas = [l(0, "Configurações", Action::Invoke, false), l(1, " JOGAR ", Action::Invoke, false), l(2, "Jogar em modo de segurança", Action::Invoke, false)];
        let nomes = ["Jogar".to_string(), "Play".to_string()];
        assert_eq!(decidir(&linhas, &nomes, true, false), Passo::Apertar(1));
        assert_eq!(decidir(&linhas, &nomes, true, true), Passo::Esperar, "não insiste");
        assert_eq!(decidir(&linhas, &nomes, false, false), Passo::Esperar, "no cliente de uma loja, o Jogar pode ser de outro jogo");
        assert_eq!(decidir(&linhas[..1], &nomes, true, false), Passo::Esperar, "atualizando: o botão ainda não está lá");
        assert_eq!(decidir(&[l(4, "Play Game", Action::Invoke, false)], &[], true, false), Passo::Apertar(4));
        // Uma caixa de marcar ou um campo com esse nome não é o botão.
        assert_eq!(decidir(&[l(5, "Play", Action::Toggle, false)], &[], true, false), Passo::Esperar);
    }

    #[test]
    fn o_login_e_sempre_da_pessoa() {
        let jogar = l(0, "Jogar", Action::Invoke, false);
        for campo in [l(1, "Senha", Action::Edit, true), l(1, "E-mail", Action::Edit, false), l(1, "Email address", Action::Edit, false)] {
            for apertar in [true, false] { assert_eq!(decidir(&[jogar.clone(), campo.clone()], &[], apertar, false), Passo::Mostrar); }
        }
        // A busca do cliente não é um login.
        assert_eq!(decidir(&[l(1, "Buscar jogos", Action::Edit, false)], &[], false, false), Passo::Esperar);
    }
}
