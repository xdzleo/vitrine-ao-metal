//! Abrir um jogo pelo Matrix a partir do atalho que o Matrix pôs na Steam.
//!
//! O atalho chama `vitrine_shell.exe --jogo <número>`. O NÚMERO NÃO DIZ NADA A NINGUÉM: é a
//! soma do alvo do jogo, e só abre o que já está na biblioteca do Matrix. Não há caminho nem
//! comando na linha, então um atalho mexido não faz o Matrix executar outra coisa.
//!
//! O supervisor deixa o pedido na pasta `links` (a mesma dos links do site, que o Matrix já
//! vigia; ver `deep_link::Vigia`) e fica de pé ENQUANTO O JOGO ESTÁ ABERTO: é por esse
//! processo que a Steam mostra "Em execução" e conta o tempo.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// A opção da linha de comando do atalho.
pub const OPCAO: &str = "--jogo";
const PASTA: &str = "links";
/// Um pedido mais velho que isto não abre mais nada: a pessoa já desistiu dele.
const VALE: Duration = Duration::from_secs(180);

/// O número de um jogo do Matrix: a soma (FNV-1a de 64 bits) do alvo, sem ligar para maiúsculas.
pub fn id_do_alvo(alvo: &str) -> String {
    let soma = alvo.trim().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{soma:016x}")
}

pub fn id_valido(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Deixa o pedido para o Matrix, com nome temporário primeiro: ele nunca lê pela metade.
pub fn pedir(raiz: &Path, id: &str) -> std::io::Result<()> {
    let pasta = raiz.join(PASTA);
    std::fs::create_dir_all(&pasta)?;
    // O que ficou da vez anterior não pode dizer que este jogo já fechou.
    let _ = std::fs::remove_file(estado(raiz));
    let unico = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let nome = format!("{unico}-{}", std::process::id());
    let temporario = pasta.join(format!("{nome}.tmp"));
    std::fs::write(&temporario, id)?;
    std::fs::rename(&temporario, pasta.join(format!("{nome}.jogo")))
}

/// O último pedido da pasta, que é esvaziada. Confere de novo: quem escreve ali não precisa
/// ser o supervisor.
pub fn recolher(raiz: &Path) -> Option<String> {
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(raiz.join(PASTA)).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jogo")).collect();
    arquivos.sort();
    let mut ultimo = None;
    for a in arquivos {
        let novo = a.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|i| i < VALE);
        if let Some(id) = std::fs::read_to_string(&a).ok().map(|t| t.trim().to_string()).filter(|t| novo && id_valido(t)) { ultimo = Some(id); }
        let _ = std::fs::remove_file(&a);
    }
    ultimo
}

/* ------------------------------ o que está aberto ------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao { Jogando, Recusado }

fn estado(raiz: &Path) -> PathBuf { raiz.join("cartuchos").join("aberto.txt") }

/// O Matrix diz o que houve com o jogo pedido. `None`: nada aberto.
pub fn dizer(raiz: &Path, agora: Option<(&str, Situacao)>) {
    let p = estado(raiz);
    match agora {
        Some((id, s)) => {
            let _ = std::fs::create_dir_all(raiz.join("cartuchos"));
            let _ = std::fs::write(p, format!("{id} {}", if s == Situacao::Jogando { "jogando" } else { "recusado" }));
        }
        None => { let _ = std::fs::remove_file(p); }
    }
}

pub fn situacao(raiz: &Path, id: &str) -> Option<Situacao> {
    let t = std::fs::read_to_string(estado(raiz)).ok()?;
    let (de, como) = t.trim().split_once(' ')?;
    if de != id { return None; }
    match como { "jogando" => Some(Situacao::Jogando), "recusado" => Some(Situacao::Recusado), _ => None }
}

/// Espera o jogo pedido abrir e fechar. `matrix_aberto`: a janela do Matrix existe? `passo`:
/// quanto dormir entre as olhadas.
///
/// Sai quando o jogo fecha, quando o Matrix recusa, quando ele some no meio (15 olhadas) ou
/// quando nada abriu em `paciencia` olhadas.
pub fn esperar(raiz: &Path, id: &str, paciencia: u32, passo: Duration, matrix_aberto: impl Fn() -> bool) {
    let (mut comecou, mut sem_matrix) = (false, 0);
    for olhada in 0u64.. {
        match situacao(raiz, id) {
            Some(Situacao::Recusado) => { let _ = std::fs::remove_file(estado(raiz)); return; }
            Some(Situacao::Jogando) => comecou = true,
            None if comecou => return,
            None if olhada >= paciencia as u64 => return,
            None => {}
        }
        if comecou {
            sem_matrix = if matrix_aberto() { 0 } else { sem_matrix + 1 };
            if sem_matrix >= 15 { return; }
        }
        std::thread::sleep(passo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("matrix-abrir-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn o_numero_e_estavel_e_nao_diz_o_caminho() {
        let a = id_do_alvo(r"D:\Jogos\Hades\Hades.exe");
        assert_eq!(a, id_do_alvo(r"d:\jogos\hades\HADES.exe"));
        assert_ne!(a, id_do_alvo(r"D:\Jogos\Hades II\Hades2.exe"));
        assert!(id_valido(&a));
        for ruim in ["", "abc", "../../../windows", "0123456789ABCDEF", "0123456789abcdeg", "0123456789abcdef0"] { assert!(!id_valido(ruim), "{ruim}"); }
    }

    #[test]
    fn o_pedido_chega_uma_vez_e_o_lixo_nao() {
        let r = pasta("pedido");
        assert_eq!(recolher(&r), None);
        let (a, b) = (id_do_alvo("a"), id_do_alvo("b"));
        pedir(&r, &a).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        pedir(&r, &b).unwrap();
        std::fs::write(r.join("links").join("zz.jogo"), "calc.exe").unwrap();
        std::fs::write(r.join("links").join("site.link"), "https://exemplo.com").unwrap();
        assert_eq!(recolher(&r), Some(b), "o último clique vale");
        assert_eq!(recolher(&r), None);
        assert!(r.join("links").join("site.link").exists(), "o link do site é de outro dono");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_espera_acaba_quando_o_jogo_fecha() {
        let r = pasta("espera");
        let id = id_do_alvo("x");
        let ms = Duration::from_millis(2);
        // Nada abriu: desiste.
        esperar(&r, &id, 3, ms, || true);
        // Recusado: sai na hora e limpa.
        dizer(&r, Some((&id, Situacao::Recusado)));
        esperar(&r, &id, 1_000_000, ms, || true);
        assert_eq!(situacao(&r, &id), None);
        // Abriu e fechou.
        dizer(&r, Some((&id, Situacao::Jogando)));
        let (r2, id2) = (r.clone(), id.clone());
        let t = std::thread::spawn(move || esperar(&r2, &id2, 1_000_000, Duration::from_millis(2), || true));
        std::thread::sleep(Duration::from_millis(60));
        assert!(!t.is_finished());
        dizer(&r, None);
        t.join().unwrap();
        // O Matrix sumiu com o jogo aberto: não fica para sempre.
        dizer(&r, Some((&id, Situacao::Jogando)));
        esperar(&r, &id, 1_000_000, ms, || false);
        let _ = std::fs::remove_dir_all(&r);
    }
}
