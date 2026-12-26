//! Lazy, isolated BitTorrent transport. An engine runs only while a job transfers;
//! verified pieces survive pause and power loss. No browser/UI.
//!
//! QUEM BAIXA É O `torrent_host.exe`: o rqbit, com a libtorrent de reserva, para magnet e
//! para link `.torrent`. O link ia para o aria2; hoje o arquivo é baixado aqui e entregue ao
//! mesmo motor do magnet. As medidas estão em `docs/DOWNLOADS-CLASSICOS.md`.
use serde_json::{json, Value};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::*, System::JobObjects::*};

/// Tempo sem receber um byte até a tentativa ser dada por perdida. Longo de
/// propósito: um torrent frio demora a achar alguém, e recomeçar a busca atrapalha.
const SEM_BYTES: Duration = Duration::from_secs(15 * 60);

#[derive(Debug)]
pub enum Error {
    Cancelled,
    Network,
    /// Ninguém entregou nada em `SEM_BYTES`.
    SemPares,
    Disk,
    /// Um arquivo que já estava completo não está mais lá.
    Sumiu,
    Missing,
    Invalid,
}

/// O que a tela precisa saber além dos bytes. Atômicos, como o progresso: o
/// publicador lê sem esperar.
#[derive(Default)]
pub struct Vivo {
    pub fase: AtomicU8,
    pub pares: AtomicU32,
    pub fontes: AtomicU32,
    pub velocidade: AtomicU64,
    /// O máximo de bytes por segundo; zero, sem limite. Quem escreve é a fila.
    pub limite: AtomicU64,
}
pub const FASE_BUSCANDO: u8 = 0;
pub const FASE_CONFERINDO: u8 = 1;
pub const FASE_BAIXANDO: u8 = 2;

impl Vivo {
    /// Muda quando a linha da tela precisa mudar, mesmo sem chegar byte nenhum.
    pub fn assinatura(&self) -> u64 {
        u64::from(self.fase.load(Ordering::Relaxed)) << 32 | u64::from(self.pares.load(Ordering::Relaxed))
    }
    fn anotar(&self, fase: u8, pares: u64, fontes: u64, velocidade: u64) {
        self.fase.store(fase, Ordering::Relaxed);
        self.pares.store(pares.min(u64::from(u32::MAX)) as u32, Ordering::Relaxed);
        self.fontes.store(fontes.min(u64::from(u32::MAX)) as u32, Ordering::Relaxed);
        self.velocidade.store(velocidade, Ordering::Relaxed);
    }
}

/// Prende o processo à Vitrine: se ela cair, ele cai junto.
fn prender(child: &mut Child) -> Result<HANDLE, Error> {
    unsafe {
        let job = CreateJobObjectW(None, None).map_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
            Error::Invalid
        })?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as _,
            std::mem::size_of_val(&limits) as u32,
        )
        .is_err()
            || AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).is_err()
        {
            let _ = CloseHandle(job);
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Invalid);
        }
        Ok(job)
    }
}

/// Roda um auxiliar nosso (as janelas de login) até o fim. Se a Tungsten cair antes, ele e o
/// navegador que ele abriu caem junto: sozinho, ficava invisível e segurava o `vitrine.exe`,
/// e a atualização não conseguia trocar o arquivo.
pub fn esperar_preso(comando: &mut std::process::Command) -> std::io::Result<std::process::ExitStatus> {
    let mut child = comando.spawn()?;
    let job = prender(&mut child).map_err(|_| std::io::Error::other("não consegui prender o auxiliar"))?;
    let fim = child.wait();
    unsafe {
        // Terminou por bem: o navegador ainda pode estar gravando a sessão. Ele fecha sozinho.
        let livre = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &livre as *const _ as _, std::mem::size_of_val(&livre) as u32);
        let _ = CloseHandle(job);
    }
    fim
}

fn number(value: &Value, key: &str) -> u64 {
    value[key]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
/// Arquivo de enchimento de torrent: `.pad/1234`, ou o `_____padding_file_0_` do BitComet.
fn enchimento(caminho: &str) -> bool {
    let mut partes = caminho.rsplit(['/', '\\']);
    let nome = partes.next().unwrap_or("");
    nome.starts_with("_____padding_file_") || partes.next().is_some_and(|p| p.eq_ignore_ascii_case(".pad"))
}
/// O que falta não cabe no volume? O que já está na pasta não conta: a retomada é dele.
fn nao_cabe(root: &Path, total: u64) -> bool {
    let falta = total.saturating_sub(crate::download::ocupado_em(root));
    crate::download::livre_no_volume(root).is_some_and(|livre| !crate::reserva_disco::prometer(root, total, falta, livre))
}

/// Quantos motores estão abertos agora.
static ABERTOS: AtomicUsize = AtomicUsize::new(0);
struct Aberto;
impl Aberto {
    /// Conta mais um, e diz com quantos ele divide a casa (ele incluído).
    fn novo() -> (Self, usize) {
        (Self, ABERTOS.fetch_add(1, Ordering::Relaxed) + 1)
    }
}
impl Drop for Aberto {
    fn drop(&mut self) {
        ABERTOS.fetch_sub(1, Ordering::Relaxed);
    }
}
/// Quantos pares o motor pode ter. Um torrent só usa 600 (medido em `docs/DOWNLOADS-CLASSICOS.md`);
/// com vários juntos cada novo leva menos, para a soma não afogar o roteador.
fn pares_para(juntos: usize) -> usize {
    (1200 / juntos.max(1)).clamp(200, 600)
}
fn completed_files(status: &Value, root: &Path) -> Result<Vec<crate::queue::Slot>, Error> {
    let canonical = std::fs::canonicalize(root).map_err(|_| Error::Disk)?;
    status["files"]
        .as_array()
        .ok_or(Error::Invalid)?
        .iter()
        .filter(|f| f["selected"] == "true")
        /* O ENCHIMENTO NÃO EXISTE NO DISCO. Torrent com os arquivos alinhados aos pedaços
         * lista arquivos de enchimento, e a libtorrent não os grava: conferi-los fazia o
         * download terminar em 100% e recomeçar dizendo "sem espaço", para sempre. */
        .filter(|f| !f["path"].as_str().is_some_and(|p| enchimento(p) && !Path::new(p).exists()))
        .map(|file| {
            let path = PathBuf::from(file["path"].as_str().ok_or(Error::Invalid)?);
            let actual = std::fs::canonicalize(&path).map_err(|_| Error::Sumiu)?;
            let relative = actual
                .strip_prefix(&canonical)
                .map_err(|_| Error::Invalid)?;
            let bytes = number(file, "length");
            if relative.as_os_str().is_empty()
                || std::fs::metadata(&actual).map_err(|_| Error::Disk)?.len() != bytes
            {
                return Err(Error::Invalid);
            }
            Ok(crate::queue::Slot {
                nome: relative.to_string_lossy().into_owned(),
                bytes,
                pronto: true,
                validador: String::new(),
            })
        })
        .collect()
}

/// Componentes conferidos: o `torrent_host.exe` ao lado da Vitrine e a ponte em
/// `media`, só se for byte a byte a publicada em `provenance.json`.
fn motor_de_torrent() -> Result<PathBuf, Error> {
    use sha2::{Digest, Sha256};
    let exe = std::env::current_exe().map_err(|_| Error::Missing)?;
    // `cargo test` roda de `release/deps`, que tem um `torrent_host.exe` sem a
    // ponte ao lado: vale a pasta que tiver os dois.
    let pasta = exe
        .ancestors()
        .skip(1)
        .take(2)
        .find(|p| p.join("torrent_host.exe").is_file() && p.join("media/hydra_torrent_bridge.dll").is_file())
        .ok_or(Error::Missing)?;
    let host = pasta.join("torrent_host.exe");
    let esperado: Value = serde_json::from_str(include_str!("../vendor/hydra-torrent/provenance.json"))
        .map_err(|_| Error::Invalid)?;
    let ponte = std::fs::read(pasta.join("media/hydra_torrent_bridge.dll")).map_err(|_| Error::Missing)?;
    if format!("{:x}", Sha256::digest(ponte))
        != esperado["files"]["hydra_torrent_bridge.dll"]["sha256"].as_str().unwrap_or("")
    {
        return Err(Error::Invalid);
    }
    Ok(host)
}

/// O que o aria2 deixou na pasta de um download que recomeça pela libtorrent. Os
/// pedaços do jogo ficam e são reaproveitados; só saem os arquivos de controle dele.
fn tirar_restos_do_aria2(root: &Path) {
    let Ok(entradas) = std::fs::read_dir(root) else {
        return;
    };
    for entrada in entradas.flatten() {
        let nome = entrada.file_name().to_string_lossy().into_owned();
        let hash_torrent = nome.strip_suffix(".torrent").is_some_and(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if entrada.path().is_file() && (nome.ends_with(".aria2") || nome.starts_with("[METADATA]") || hash_torrent) {
            let _ = std::fs::remove_file(entrada.path());
        }
    }
}

struct Hospede {
    child: Child,
    job: HANDLE,
    entrada: Option<ChildStdin>,
}
// HANDLE pode ser usado de qualquer linha, e mexer no `Child` exige `&mut self`.
unsafe impl Send for Hospede {}
unsafe impl Sync for Hospede {}
impl Drop for Hospede {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.job);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Hospede {
    /// Pede para parar guardando o que veio. A sessão fecha com calma; o `Drop`
    /// fica só para um processo que não responda.
    async fn parar(&mut self) {
        if let Some(mut entrada) = self.entrada.take() {
            let _ = entrada.write_all(b"pare\n");
        }
        // Fechar inclui descarregar no disco o que veio, e num HD isso passa de dez segundos.
        for _ in 0..1500 {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

async fn pelo_hospedeiro(
    origem: &std::ffi::OsStr,
    pasta: &Path,
    root: &Path,
    progress: &Arc<AtomicU64>,
    cancel: &Arc<AtomicBool>,
    vivo: &Arc<Vivo>,
    size: &mut impl FnMut(u64),
) -> Result<Vec<crate::queue::Slot>, Error> {
    let host = motor_de_torrent()?;
    tirar_restos_do_aria2(root);
    let (_aberto, juntos) = Aberto::novo();
    let mut child = std::process::Command::new(host)
        .env("MATRIX_TORRENT_PARES", pares_para(juntos).to_string())
        .arg(origem)
        .arg(pasta)
        .args(arquivo_da_dht())
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Missing)?;
    let saida = child.stdout.take().ok_or(Error::Missing)?;
    let entrada = child.stdin.take();
    let job = prender(&mut child)?;
    let mut hospede = Hospede { child, job, entrada };
    let (linhas, mut recebe) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for linha in std::io::BufReader::new(saida).lines().map_while(Result::ok) {
            if linhas.send(linha).is_err() {
                break;
            }
        }
    });
    let (mut anterior, mut total, mut limite) = (0, 0, 0);
    let mut ultimo_byte = Instant::now();
    loop {
        let pedido = vivo.limite.load(Ordering::Relaxed);
        if pedido != limite {
            limite = pedido;
            if let Some(entrada) = hospede.entrada.as_mut() {
                let _ = entrada.write_all(format!("limite {limite}\n").as_bytes());
            }
        }
        if cancel.load(Ordering::Acquire) {
            hospede.parar().await;
            return Err(Error::Cancelled);
        }
        if ultimo_byte.elapsed() > SEM_BYTES {
            hospede.parar().await;
            return Err(Error::SemPares);
        }
        let linha = match tokio::time::timeout(Duration::from_millis(250), recebe.recv()).await {
            Err(_) => continue,
            // O motor morreu sem dizer nada: outra tentativa, sem perder o que veio.
            Ok(None) => return Err(Error::Network),
            Ok(Some(linha)) => linha,
        };
        let valor: Value = serde_json::from_str(&linha).map_err(|_| Error::Invalid)?;
        if let Some(erro) = valor.get("erro") {
            eprintln!("torrent host: {erro}");
            return Err(Error::Invalid);
        }
        if let Some(aviso) = valor.get("aviso") {
            eprintln!("torrent host: {aviso}");
            continue;
        }
        if let Some(lista) = valor["fim"].as_array() {
            let _ = hospede.child.wait();
            let files: Vec<Value> = lista
                .iter()
                .map(|f| {
                    json!({"selected": "true", "length": f["bytes"].as_u64().unwrap_or(0).to_string(),
                           "path": root.join(f["caminho"].as_str().unwrap_or(""))})
                })
                .collect();
            return completed_files(&json!({ "files": files }), root);
        }
        let inteiro = |chave: &str| valor[chave].as_i64().unwrap_or(0).max(0) as u64;
        let (feito, tamanho, estado) = (inteiro("feito"), inteiro("total"), inteiro("estado"));
        // Estados da libtorrent: 1 e 7 conferem o disco, 2 busca os metadados.
        let fase = match (valor["metadados"].as_bool().unwrap_or(false), estado) {
            (_, 1 | 7) => FASE_CONFERINDO,
            (false, _) => FASE_BUSCANDO,
            _ => FASE_BAIXANDO,
        };
        /* CONFERIR O DISCO NÃO É FALTA DE PARES. Num HD, reler 100 GB passa dos quinze
         * minutos: a retomada era dada por "ninguém tem isso" no meio da conferência, e a
         * seguinte começava a conferir tudo de novo. */
        if fase == FASE_CONFERINDO {
            ultimo_byte = Instant::now();
        }
        /* ANTES DE SABER O TORRENT, O MOTOR DIZ ZERO: num retomar, a linha cairia
         * de 40% para 0% e voltaria. Os números só valem baixando. */
        if fase == FASE_BAIXANDO {
            if tamanho != total {
                total = tamanho;
                size(total);
                // Sabido o tamanho, diz logo que não cabe, em vez de encher o disco primeiro.
                if nao_cabe(root, total) {
                    hospede.parar().await;
                    return Err(Error::Disk);
                }
            }
            if feito != anterior {
                anterior = feito;
                ultimo_byte = Instant::now();
            }
            progress.store(feito, Ordering::Relaxed);
        }
        vivo.anotar(fase, inteiro("pares"), inteiro("fontes"), inteiro("velocidade"));
        if let Some(free) = crate::download::livre_no_volume(root) {
            if free < crate::queue::FOLGA_DISCO {
                hospede.parar().await;
                return Err(Error::Disk);
            }
        }
    }
}

pub async fn transfer(
    uri: &str,
    pasta: &Path,
    progress: &Arc<AtomicU64>,
    cancel: &Arc<AtomicBool>,
    vivo: &Arc<Vivo>,
    mut size: impl FnMut(u64),
) -> Result<Vec<crate::queue::Slot>, Error> {
    std::fs::create_dir_all(pasta).map_err(|_| Error::Disk)?;
    let root = std::fs::canonicalize(pasta).map_err(|_| Error::Disk)?;
    let uri = uri.strip_prefix("btih:").map_or_else(
        || uri.to_owned(),
        |hash| format!("magnet:?xt=urn:btih:{hash}"),
    );
    let resultado = if uri.starts_with("magnet:") {
        pelo_hospedeiro(uri.as_ref(), pasta, &root, progress, cancel, vivo, &mut size).await
    } else {
        // Guardado na primeira vez: depois da pausa vale o mesmo torrent, ainda que o link mude.
        let arquivo = root.join(".vitrine-source.torrent");
        if !arquivo.is_file() {
            buscar_torrent(&uri, &arquivo).await?;
        }
        // Sem o `\\?\` do Windows, que a ponte não precisa entender.
        pelo_hospedeiro(pasta.join(".vitrine-source.torrent").as_os_str(), pasta, &root, progress, cancel, vivo, &mut size).await
    };
    if let Err(erro) = &resultado {
        eprintln!("torrent: parou: {erro:?}");
    }
    resultado
}

/// Baixa o arquivo `.torrent` do link. Página de erro ou de aviso não é torrent: um torrent
/// é sempre um dicionário, que começa com `d`.
async fn buscar_torrent(uri: &str, destino: &Path) -> Result<(), Error> {
    const MAIOR: usize = 10 * 1024 * 1024;
    let cliente = reqwest::Client::builder().timeout(Duration::from_secs(60)).build().map_err(|_| Error::Network)?;
    let mut resposta = cliente.get(uri).send().await.map_err(|_| Error::Network)?;
    if !resposta.status().is_success() {
        return Err(if matches!(resposta.status().as_u16(), 401 | 403 | 404 | 410) { Error::Invalid } else { Error::Network });
    }
    let mut bytes = Vec::new();
    while let Some(parte) = resposta.chunk().await.map_err(|_| Error::Network)? {
        if bytes.len() + parte.len() > MAIOR {
            return Err(Error::Invalid);
        }
        bytes.extend_from_slice(&parte);
    }
    if bytes.first() != Some(&b'd') {
        return Err(Error::Invalid);
    }
    let espera = destino.with_extension("novo");
    std::fs::write(&espera, bytes).and_then(|_| std::fs::rename(&espera, destino)).map_err(|_| Error::Disk)
}

/// Onde ficam os contatos da rede de pares entre um download e outro.
fn arquivo_da_dht() -> Option<PathBuf> {
    let pasta = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Vitrine");
    std::fs::create_dir_all(&pasta).ok()?;
    Some(pasta.join("torrent-dht.dat"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ponte_e_trackers_batem_com_a_procedencia() {
        use sha2::{Digest, Sha256};
        let esperado: Value = serde_json::from_str(include_str!("../vendor/hydra-torrent/provenance.json")).unwrap();
        for nome in ["hydra_torrent_bridge.dll", "trackers.json", "bridge.h"] {
            let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/hydra-torrent").join(nome)).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), esperado["files"][nome]["sha256"].as_str().unwrap(), "{nome}");
        }
    }
    #[test]
    fn so_os_controles_do_aria2_saem_da_pasta() {
        let root = std::env::temp_dir().join(format!("vitrine-restos-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let some = ["fg-01.bin.aria2", "[METADATA]Hollow Knight", "bd92b25e40186c62f774aebb441439461b89f9a7.torrent"];
        let ficam = ["fg-01.bin", "setup.exe", "jogo.torrent"];
        for nome in some.iter().chain(&ficam) {
            std::fs::write(root.join(nome), b"x").unwrap();
        }
        tirar_restos_do_aria2(&root);
        assert!(some.iter().all(|nome| !root.join(nome).exists()));
        assert!(ficam.iter().all(|nome| root.join(nome).exists()));
        let _ = std::fs::remove_dir_all(root);
    }
    /// O arquivo de enchimento que a libtorrent não grava não reprova o download; o do jogo
    /// que sumiu do disco reprova, e com o motivo certo.
    #[test]
    fn enchimento_do_torrent_nao_reprova_o_download() {
        let root = std::env::temp_dir().join(format!("vitrine-torrent-pad-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Jogo")).unwrap();
        std::fs::write(root.join("Jogo/jogo.bin"), b"test").unwrap();
        let arquivo = |nome: &str, bytes: &str| json!({"selected": "true", "path": root.join(nome), "length": bytes});
        let bons = json!({"files": [arquivo("Jogo/jogo.bin", "4"), arquivo("Jogo/.pad/1020", "1020"), arquivo("Jogo/_____padding_file_0_x", "9")]});
        assert_eq!(completed_files(&bons, &root).unwrap().len(), 1);
        let falta = json!({"files": [arquivo("Jogo/jogo.bin", "4"), arquivo("Jogo/steam_api64.dll", "9")]});
        assert!(matches!(completed_files(&falta, &root), Err(Error::Sumiu)));
        let _ = std::fs::remove_dir_all(root);
    }
    #[test]
    fn rejects_completed_file_outside_the_download_root() {
        let root =
            std::env::temp_dir().join(format!("vitrine-torrent-path-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let outside = root.with_extension("outside");
        std::fs::write(&outside, b"test").unwrap();
        let value = json!({"files":[{"selected":"true","path":outside,"length":"4"}]});
        assert!(completed_files(&value, &root).is_err());
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir(root);
    }
}

#[cfg(test)]
mod preso {
    use super::*;
    /// O auxiliar devolve o código dele; e o que ele deixou rodando ao sair por bem continua.
    #[test]
    fn o_auxiliar_devolve_o_codigo_e_cai_se_a_dona_cair() {
        let fim = esperar_preso(std::process::Command::new("cmd").args(["/c", "exit 3"])).unwrap();
        assert_eq!(fim.code(), Some(3));
        // A dona caiu: o Windows fecha o identificador do job, e o filho morre.
        let mut filho = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let job = prender(&mut filho).unwrap();
        assert!(filho.try_wait().unwrap().is_none());
        unsafe { let _ = CloseHandle(job); }
        let inicio = std::time::Instant::now();
        while filho.try_wait().unwrap().is_none() {
            assert!(inicio.elapsed().as_secs() < 5, "ficou órfão");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}
