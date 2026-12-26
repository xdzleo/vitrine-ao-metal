//! O espaço já prometido aos downloads que estão andando.
//!
//! Com um download por vez, "cabe no disco?" é o livre contra o que falta dele. Com vários
//! juntos, cada um via o mesmo espaço livre, todos começavam, e o disco enchia com todos pela
//! metade. Aqui cada um que anda anota quanto ainda vai gravar, e a conta do seguinte desconta.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

struct Item {
    pasta: PathBuf,
    /// Zero enquanto o tamanho não é conhecido.
    total: u64,
    feito: Arc<AtomicU64>,
}

static ANDANDO: Mutex<Vec<Item>> = Mutex::new(Vec::new());

fn lista() -> MutexGuard<'static, Vec<Item>> {
    ANDANDO.lock().unwrap_or_else(|e| e.into_inner())
}

/// O torrent usa o caminho por extenso do Windows (`\\?\C:\...`), e a fila, o curto: é a mesma pasta.
fn curto(pasta: &Path) -> PathBuf {
    let texto = pasta.to_string_lossy();
    match texto.strip_prefix(r"\\?\") {
        Some(resto) => match resto.strip_prefix(r"UNC\") {
            Some(rede) => PathBuf::from(format!(r"\\{rede}")),
            None => PathBuf::from(resto),
        },
        None => pasta.to_path_buf(),
    }
}

fn mesmo_volume(a: &Path, b: &Path) -> bool {
    let volume = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    volume(a) == volume(b)
}

fn dos_outros_em(lista: &[Item], pasta: &Path) -> u64 {
    lista
        .iter()
        .filter(|i| i.pasta != pasta && mesmo_volume(&i.pasta, pasta))
        .fold(0, |soma, i| soma.saturating_add(i.total.saturating_sub(i.feito.load(Ordering::Relaxed))))
}

/// A anotação de um download. Some sozinha quando ele para, por qualquer motivo.
pub struct Reserva(PathBuf);

impl Drop for Reserva {
    fn drop(&mut self) {
        lista().retain(|i| i.pasta != self.0);
    }
}

/// `feito` é o contador de bytes do próprio download: a reserva encolhe com ele.
pub fn abrir(pasta: &Path, total: u64, feito: Arc<AtomicU64>) -> Reserva {
    let pasta = curto(pasta);
    let mut lista = lista();
    lista.retain(|i| i.pasta != pasta);
    lista.push(Item { pasta: pasta.clone(), total, feito });
    Reserva(pasta)
}

/// Quanto os outros downloads ainda vão gravar no volume desta pasta.
pub fn dos_outros(pasta: &Path) -> u64 {
    dos_outros_em(&lista(), &curto(pasta))
}

/// Sabido o tamanho: cabe junto com os outros? Cabendo, já fica anotado, sem soltar a trava no
/// meio: de dois que perguntam no mesmo instante, um leva o espaço e só o outro espera.
pub fn prometer(pasta: &Path, total: u64, falta: u64, livre: u64) -> bool {
    let pasta = &*curto(pasta);
    let mut lista = lista();
    let precisa = falta.saturating_add(dos_outros_em(&lista, pasta)).saturating_add(crate::queue::FOLGA_DISCO);
    if livre < precisa {
        return false;
    }
    if let Some(item) = lista.iter_mut().find(|i| i.pasta == pasta) {
        item.total = total;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const GB: u64 = 1 << 30;

    /// Um volume que nenhum outro teste usa: a lista é uma só no processo.
    #[test]
    fn dois_juntos_nao_levam_o_mesmo_espaco() {
        let (a, b, c) = (Path::new("Q:\\J\\a"), Path::new("q:\\J\\b"), Path::new("R:\\J\\c"));
        let andou = Arc::new(AtomicU64::new(0));
        let ra = abrir(a, 0, andou.clone());
        let _rb = abrir(b, 0, Arc::default());
        // Do jeito que o torrent pergunta.
        assert!(prometer(Path::new(r"\\?\Q:\J\a"), 60 * GB, 60 * GB, 100 * GB));
        assert!(!prometer(Path::new(r"\\?\Q:\J\b"), 60 * GB, 60 * GB, 100 * GB));
        assert!(!prometer(b, 60 * GB, 60 * GB, 100 * GB), "o espaço já é do primeiro");
        assert!(prometer(c, 60 * GB, 60 * GB, 100 * GB), "outro disco não tem nada com isso");
        // O recusado não fica segurando espaço de ninguém.
        assert_eq!(dos_outros(a), 0);

        // O que o primeiro já gravou saiu do livre: não conta duas vezes.
        andou.store(50 * GB, Ordering::Relaxed);
        assert_eq!(dos_outros(b), 10 * GB);
        assert!(!prometer(b, 60 * GB, 60 * GB, 50 * GB));

        drop(ra);
        assert_eq!(dos_outros(b), 0);
        assert!(prometer(b, 60 * GB, 60 * GB, 100 * GB));
    }
}
