//! Atualizar o VODKA (o emulador de PC do GTA VI) pelos Ajustes do jogo.
//!
//! DE ONDE VEM: as versões oficiais saem só em github.com/skuza-oss/vodka/releases. Cada
//! versão traz `vodka-win64.zip` (a versão portátil: o launcher, o `vodka.exe`, os shaders
//! de troca, as licenças) e `SHA256SUMS.txt`. O zip é PLANO e NÃO TEM NADA DO JOGO (o
//! README do projeto diz que nenhum arquivo do jogo vai nele): extraído por cima da pasta,
//! troca só o que é do VODKA. Saves, configurações e o cache de shaders ficam onde estão.
//!
//! O QUE É CONFERIDO ANTES DE ESCREVER UM BYTE NA PASTA:
//! - o SHA-256 do zip baixado é o da lista da mesma versão;
//! - cada caminho do zip fica dentro da pasta (nada de `..` nem caminho absoluto);
//! - o VODKA não está aberto (o `vodka.exe` e o launcher aceitam ser abertos para escrita).
//!
//! A versão instalada é a do `vodka-launcher.exe` (o recurso de versão do arquivo); sem
//! ela, o primeiro título `## x.y.z` do `CHANGELOG.md` da pasta.
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

const REPOSITORIO: &str = "skuza-oss/vodka";
const ZIP: &str = "vodka-win64.zip";
const SOMAS: &str = "SHA256SUMS.txt";

/// O que os Ajustes mostram do VODKA deste jogo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    /// O alvo do jogo da ficha a que isto se refere.
    pub alvo: String,
    /// A versão instalada ("0.8.1"), vazia se não deu para ler.
    pub instalada: String,
    /// A última versão publicada, quando a consulta respondeu.
    pub ultima: Option<String>,
    /// Consultando ou atualizando agora.
    pub ocupado: bool,
    /// O que aconteceu (erro ou "atualizado para ..."), para a linha e a barra de estado.
    pub mensagem: String,
}

impl Estado {
    /// Há versão nova para instalar?
    pub fn tem_nova(&self) -> bool {
        self.ultima.as_deref().is_some_and(|u| mais_nova(u, &self.instalada))
    }
}

pub enum Comando {
    Consultar(String),
    Atualizar(String),
}

pub struct Servico {
    tx: mpsc::Sender<Comando>,
    rx: mpsc::Receiver<Estado>,
}

/// A pasta do VODKA deste alvo: o executável está na pasta de um GTA VI que tem o VODKA.
pub fn pasta_do_alvo(alvo: &str) -> Option<PathBuf> {
    if !crate::conquistas_gta6::e_alvo_gta6(alvo) {
        return None;
    }
    let pasta = Path::new(alvo).parent()?.to_path_buf();
    (pasta.join("vodka.exe").is_file() || pasta.join("vodka-launcher.exe").is_file()).then_some(pasta)
}

/// A versão instalada nesta pasta.
pub fn versao_instalada(pasta: &Path) -> String {
    versao_do_arquivo(&pasta.join("vodka-launcher.exe"))
        .or_else(|| versao_do_arquivo(&pasta.join("vodka.exe")))
        .or_else(|| std::fs::read_to_string(pasta.join("CHANGELOG.md")).ok().and_then(|t| versao_do_changelog(&t)))
        .unwrap_or_default()
}

fn versao_do_changelog(texto: &str) -> Option<String> {
    texto.lines().find_map(|l| {
        let v = l.strip_prefix("## ")?.split_whitespace().next()?;
        v.chars().next().filter(char::is_ascii_digit).map(|_| v.to_owned())
    })
}

fn versao_do_arquivo(arquivo: &Path) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
    if !arquivo.is_file() {
        return None;
    }
    let nome = HSTRING::from(arquivo.as_os_str());
    unsafe {
        let tamanho = GetFileVersionInfoSizeW(&nome, None);
        if tamanho == 0 || tamanho > 4 << 20 {
            return None;
        }
        let mut buf = vec![0u8; tamanho as usize];
        GetFileVersionInfoW(&nome, 0, tamanho, buf.as_mut_ptr().cast()).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut n = 0u32;
        if !VerQueryValueW(buf.as_ptr().cast(), &HSTRING::from("\\"), &mut ptr, &mut n).as_bool() || (n as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let info = &*(ptr as *const VS_FIXEDFILEINFO);
        let (a, b, c) = (info.dwFileVersionMS >> 16, info.dwFileVersionMS & 0xFFFF, info.dwFileVersionLS >> 16);
        (a | b | c != 0).then(|| format!("{a}.{b}.{c}"))
    }
}

/// Os números de uma versão ("v0.8.1-rc.2" → [0, 8, 1] e se é prévia).
fn numeros(v: &str) -> (Vec<u64>, bool) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let (base, previa) = match v.split_once('-') {
        Some((b, _)) => (b, true),
        None => (v, false),
    };
    (base.split('.').map(|p| p.parse().unwrap_or(0)).collect(), previa)
}

/// `nova` é mais nova que `velha`? Sem versão instalada conhecida, qualquer publicada é.
pub fn mais_nova(nova: &str, velha: &str) -> bool {
    if velha.trim().is_empty() {
        return !nova.trim().is_empty();
    }
    let ((mut a, pa), (mut b, pb)) = (numeros(nova), numeros(velha));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    match a.cmp(&b) {
        std::cmp::Ordering::Equal => pb && !pa,
        o => o == std::cmp::Ordering::Greater,
    }
}

/// A última versão publicada: (nome, endereço do zip, endereço das somas).
struct Versao {
    nome: String,
    zip: String,
    somas: String,
}

fn versao_de(json: &serde_json::Value) -> Option<Versao> {
    let nome = json["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_owned();
    let endereco = |n: &str| {
        json["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(n))?["browser_download_url"].as_str().map(str::to_owned)
    };
    Some(Versao { nome, zip: endereco(ZIP)?, somas: endereco(SOMAS)? })
}

/// A soma da lista para este arquivo (`<hex>  nome` ou `<hex> *nome`).
fn soma_de(lista: &str, arquivo: &str) -> Option<String> {
    lista.lines().find_map(|l| {
        let mut c = l.split_whitespace();
        let hex = c.next()?;
        let nome = c.next()?.trim_start_matches('*');
        (nome == arquivo && hex.len() == 64 && hex.chars().all(|ch| ch.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
    })
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Este arquivo da pasta está aberto por um programa (o VODKA rodando)?
fn em_uso(arquivo: &Path) -> bool {
    arquivo.is_file() && std::fs::OpenOptions::new().write(true).open(arquivo).is_err()
}

/// Extrai o zip por cima da pasta, em duas partes: primeiro TODOS os arquivos vão para
/// `<nome>.tungsten-novo`; só com todos no disco, e nenhum dos velhos em uso, é que trocam de
/// lugar. Disco cheio, ou o VODKA aberto durante o download, não deixa a pasta com metade de
/// uma versão e metade da outra.
fn extrair(zip: &[u8], pasta: &Path) -> Result<usize, String> {
    let mut arq = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| format!("o zip veio estragado ({e})"))?;
    // Primeiro confere tudo: nenhum caminho fora da pasta.
    for i in 0..arq.len() {
        let f = arq.by_index(i).map_err(|e| e.to_string())?;
        if f.enclosed_name().is_none() {
            return Err(format!("o zip tem um caminho fora da pasta ({}), nada foi trocado", f.name()));
        }
    }
    let mut novos: Vec<(PathBuf, PathBuf)> = Vec::new();
    let r = escrever_novos(&mut arq, pasta, &mut novos).and_then(|()| match novos.iter().find(|(_, d)| em_uso(d)) {
        Some((_, d)) => Err(format!("{} está em uso: feche o VODKA e tente de novo; nada foi trocado", d.file_name().unwrap_or_default().to_string_lossy())),
        None => novos.iter().try_for_each(|(novo, destino)| std::fs::rename(novo, destino).map_err(|e| format!("{}: {e}", destino.display()))),
    });
    if r.is_err() {
        for (novo, _) in &novos {
            let _ = std::fs::remove_file(novo);
        }
    }
    r.map(|()| novos.len())
}

/// A primeira parte de [`extrair`]: escreve os `.tungsten-novo` e anota cada par (novo, destino).
fn escrever_novos(arq: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, pasta: &Path, novos: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    for i in 0..arq.len() {
        let mut f = arq.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        let destino = pasta.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&destino).map_err(|e| format!("{}: {e}", destino.display()))?;
            continue;
        }
        if let Some(p) = destino.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        let novo = destino.with_file_name(format!("{}.tungsten-novo", destino.file_name().unwrap_or_default().to_string_lossy()));
        novos.push((novo.clone(), destino));
        let mut saida = std::fs::File::create(&novo).map_err(|e| format!("{}: {e}", novo.display()))?;
        std::io::copy(&mut f, &mut saida).map_err(|e| format!("{}: {e}", novo.display()))?;
    }
    Ok(())
}

struct Http {
    rt: tokio::runtime::Runtime,
    c: reqwest::Client,
}

impl Http {
    fn novo() -> Option<Self> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        let c = reqwest::Client::builder().connect_timeout(Duration::from_secs(30)).timeout(Duration::from_secs(600)).user_agent("Tungsten").build().ok()?;
        Some(Self { rt, c })
    }
    fn bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        self.rt.block_on(async {
            let r = self.c.get(url).header("accept", "application/vnd.github+json, */*").send().await.map_err(|e| format!("sem resposta do GitHub ({e})"))?;
            if !r.status().is_success() {
                return Err(format!("o GitHub respondeu {}", r.status()));
            }
            r.bytes().await.map(|b| b.to_vec()).map_err(|e| format!("o download parou ({e})"))
        })
    }
    fn ultima(&self) -> Result<Versao, String> {
        let corpo = self.bytes(&format!("https://api.github.com/repos/{REPOSITORIO}/releases/latest"))?;
        let json: serde_json::Value = serde_json::from_slice(&corpo).map_err(|_| "a resposta do GitHub não é a esperada".to_string())?;
        versao_de(&json).ok_or_else(|| format!("a última versão não traz {ZIP} e {SOMAS}"))
    }
}

fn atualizar(http: &Http, pasta: &Path) -> Result<String, String> {
    for exe in ["vodka.exe", "vodka-launcher.exe"] {
        if em_uso(&pasta.join(exe)) {
            return Err("feche o VODKA (o jogo e o launcher) antes de atualizar".into());
        }
    }
    let v = http.ultima()?;
    let somas = String::from_utf8_lossy(&http.bytes(&v.somas)?).into_owned();
    let esperada = soma_de(&somas, ZIP).ok_or_else(|| format!("{SOMAS} não tem a soma do {ZIP}"))?;
    let zip = http.bytes(&v.zip)?;
    if sha256(&zip) != esperada {
        return Err("o zip baixado não confere com o SHA-256 publicado; nada foi trocado".into());
    }
    let n = extrair(&zip, pasta)?;
    Ok(format!("VODKA atualizado para {} ({n} arquivos)", v.nome))
}

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = mpsc::channel::<Comando>();
        let (saida, rx) = mpsc::channel::<Estado>();
        let _ = std::thread::Builder::new().name("vitrine-vodka".into()).spawn(move || {
            let Some(http) = Http::novo() else { return };
            // A última versão vale por 10 minutos: abrir e fechar a ficha não pergunta de novo.
            let mut ultima: Option<(std::time::Instant, String)> = None;
            for c in entrada {
                let (alvo, atualiza) = match c {
                    Comando::Consultar(a) => (a, false),
                    Comando::Atualizar(a) => (a, true),
                };
                let Some(pasta) = pasta_do_alvo(&alvo) else { continue };
                let mut e = Estado { alvo: alvo.clone(), ..Default::default() };
                if atualiza {
                    match atualizar(&http, &pasta) {
                        Ok(m) => { e.mensagem = m; ultima = None; }
                        Err(m) => e.mensagem = m,
                    }
                }
                e.instalada = versao_instalada(&pasta);
                match ultima.as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(600)) {
                    Some((_, v)) => e.ultima = Some(v.clone()),
                    None => match http.ultima() {
                        Ok(v) => {
                            ultima = Some((std::time::Instant::now(), v.nome.clone()));
                            e.ultima = Some(v.nome);
                        }
                        Err(m) => if e.mensagem.is_empty() { e.mensagem = m },
                    },
                }
                if saida.send(e).is_err() {
                    return;
                }
                crate::wake::notify();
            }
        });
        Self { tx, rx }
    }

    pub fn send(&self, c: Comando) {
        let _ = self.tx.send(c);
    }

    pub fn poll(&self) -> Option<Estado> {
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versoes() {
        assert!(mais_nova("0.8.2", "0.8.1"));
        assert!(mais_nova("v0.9.0", "0.8.10"));
        assert!(!mais_nova("0.8.1", "0.8.1"));
        assert!(!mais_nova("0.8.0", "0.8.1"));
        assert!(mais_nova("0.8.1", "0.8.1-rc.4"), "a estável depois da prévia");
        assert!(!mais_nova("0.8.1-rc.4", "0.8.1"));
        assert!(mais_nova("0.8.1", ""), "sem versão conhecida, a publicada vale");
    }

    #[test]
    fn le_a_soma_e_o_changelog() {
        let lista = "e12bd35aa927ef22825e6ae130b85f83de66baf06bf6e869c755f0d3662de040  vodka-win64.zip\na5b59e1f3f02591679fad84805f5798c4045b4c84c454e01946bfff11847a2a2  VODKA-Setup.exe\n";
        assert_eq!(soma_de(lista, ZIP).as_deref(), Some("e12bd35aa927ef22825e6ae130b85f83de66baf06bf6e869c755f0d3662de040"));
        assert_eq!(soma_de(lista, "outro.zip"), None);
        assert_eq!(versao_do_changelog("# Changelog\n\n## 0.8.1 - Launcher fix\n## 0.8.0 - x").as_deref(), Some("0.8.1"));
        let json = serde_json::json!({"tag_name": "v0.8.1", "assets": [
            {"name": "vodka-win64.zip", "browser_download_url": "https://z"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://s"}]});
        let v = versao_de(&json).unwrap();
        assert_eq!((v.nome.as_str(), v.zip.as_str(), v.somas.as_str()), ("0.8.1", "https://z", "https://s"));
    }

    #[test]
    fn extrai_por_cima_e_recusa_caminho_de_fora() {
        use std::io::Write;
        let pasta = std::env::temp_dir().join(format!("tungsten-vodka-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("vodka.exe"), b"velho").unwrap();
        std::fs::write(pasta.join("levels.rpf"), b"jogo").unwrap();
        let zip_de = |nomes: &[(&str, &[u8])]| {
            let mut buf = std::io::Cursor::new(Vec::new());
            let mut z = zip::ZipWriter::new(&mut buf);
            for (n, b) in nomes {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
            buf.into_inner()
        };
        let bom = zip_de(&[("vodka.exe", b"novo"), ("shader-replace/a.dxil", b"s")]);
        assert_eq!(extrair(&bom, &pasta), Ok(2));
        assert_eq!(std::fs::read(pasta.join("vodka.exe")).unwrap(), b"novo");
        assert_eq!(std::fs::read(pasta.join("levels.rpf")).unwrap(), b"jogo", "o que é do jogo fica");
        assert!(pasta.join("shader-replace").join("a.dxil").is_file());
        let mau = zip_de(&[("vodka.exe", b"x"), ("../fora.txt", b"x")]);
        assert!(extrair(&mau, &pasta).is_err());
        assert_eq!(std::fs::read(pasta.join("vodka.exe")).unwrap(), b"novo", "zip ruim não troca nada");
        // Um arquivo do fim da lista aberto por um programa: os do começo também não trocam.
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::write(pasta.join("z.dll"), b"velha").unwrap();
        let aberto = std::fs::OpenOptions::new().read(true).share_mode(1).open(pasta.join("z.dll")).unwrap();
        let outro = zip_de(&[("vodka.exe", b"mais novo"), ("z.dll", b"nova")]);
        assert!(extrair(&outro, &pasta).is_err());
        assert_eq!(std::fs::read(pasta.join("vodka.exe")).unwrap(), b"novo", "em uso: nada pela metade");
        assert!(!pasta.join("vodka.exe.tungsten-novo").exists(), "sem sobras");
        drop(aberto);
        assert_eq!(extrair(&outro, &pasta), Ok(2));
        assert_eq!(std::fs::read(pasta.join("z.dll")).unwrap(), b"nova");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Com o VODKA desta máquina e a rede: `-- --ignored vodka_desta_maquina --nocapture`.
    /// Só consulta; não atualiza.
    #[test]
    #[ignore]
    fn vodka_desta_maquina() {
        let (pasta, _) = crate::conquistas_gta6::do_launcher().expect("sem o launcher do VODKA");
        let alvo = pasta.join("vodka-launcher.exe");
        assert!(pasta_do_alvo(&alvo.to_string_lossy()).is_some());
        let http = Http::novo().unwrap();
        let v = http.ultima().unwrap();
        println!("instalada {} · última {} · {}", versao_instalada(&pasta), v.nome, v.zip);
    }
}
