//! Descompactar o que foi baixado, sem precisar do dobro do disco.
//!
//! O HATCHZIP EXTRAI DE TRÁS PARA A FRENTE e corta o arquivo compactado a cada
//! parte gravada: um `.rar` de 60 GB que vira 70 GB de jogo precisa de ~70 GB
//! livres, e não de 130. É o binário oficial (`vendor/hatchzip`, conferido por
//! hash antes de rodar), chamado como processo separado, sem janela.
//!
//! O QUE ELE GARANTE E A GENTE APROVEITA:
//! - checa o espaço ANTES de tocar no arquivo (saída 3: nada foi mexido);
//! - um arquivo só é cortado depois que o que ele guardava foi gravado e
//!   descarregado no disco;
//! - interrompido (Vitrine fechada, queda de energia), o mesmo comando retoma
//!   de onde parou — o diário fica ao lado do arquivo (`*.hatchzip`).
//!
//! O PROGRESSO VEM DO PRÓPRIO DISCO: o arquivo encolhe conforme a extração
//! anda, então a fração é "quanto do arquivo já foi consumido". Nada de ler a
//! saída de texto de outro programa, que muda de versão para versão.
//!
//! RAR SÓLIDO não pode ser cortado pelo meio: aí a extração é a comum
//! (`--keep-archive`, precisa de espaço para os dois) e o arquivo é apagado no
//! fim, só depois do sucesso.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Como uma extração terminou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fim {
    Ok,
    /// Saída 3: não cabe; o arquivo não foi tocado.
    SemEspaco,
    /// Saída 4: arquivo danificado; nada foi removido.
    Danificado,
    /// Saída 5: tem senha.
    Senha,
    /// A Vitrine está fechando; o diário guarda o ponto para retomar.
    Interrompida,
    /// O binário não está lá ou não confere com o hash publicado.
    SemExtrator,
    Falhou(String),
}

impl Fim {
    pub fn frase(&self) -> String {
        match self {
            Fim::Ok => String::new(),
            Fim::SemEspaco => "sem espaço para descompactar; o arquivo continua inteiro".into(),
            Fim::Danificado => "o arquivo baixado está danificado; baixe de novo".into(),
            Fim::Senha => "o arquivo tem senha; abra a pasta para descompactar".into(),
            Fim::Interrompida => "descompactação pausada; continua na próxima abertura".into(),
            Fim::SemExtrator => "o extrator não está instalado ou foi alterado".into(),
            Fim::Falhou(motivo) => format!("não consegui descompactar: {motivo}"),
        }
    }
}

/// O extrator às vezes diz "danificado" só no texto, com outro código: o zip cortado
/// no meio (medido: "invalid Zip archive: Could not find EOCD"). Mostrar isso em
/// inglês, com "A tenta de novo", prometia um conserto que nunca vem.
///
/// O MESMO VALE PARA O 7Z E PARA O MIOLO ESTRAGADO. Medido com o HatchZip 0.1.8 (o que vem
/// junto) num `.7z` cortado: "not a readable 7z archive: Other("next header offset out of
/// range")"; e o código dele diz também "its compressed data is damaged", "the decompressed
/// data is damaged (length mismatch)", "unexpected data follows the compressed data". O que
/// NÃO é defeito do arquivo fica de fora: o método que o extrator não conhece ("unsupported")
/// não se conserta baixando 40 GB de novo.
pub fn danificado_pelo_texto(linha: &str) -> bool {
    let l = linha.to_ascii_lowercase();
    if l.contains("unsupported") || l.contains("not supported") {
        return false;
    }
    [
        "invalid zip", "eocd", "not a zip", "unexpected end", "corrupt", "truncated", "crc", "checksum", "bad archive",
        "data error", "damaged", "not a readable", "unexpected data", "out of range", "bad signature",
    ]
    .iter()
    .any(|k| l.contains(k))
}

/// O progresso que a tela lê: milésimos do arquivo já consumidos.
#[derive(Default)]
pub struct Progresso {
    pub milesimos: AtomicU32,
    /// De quantos compactados é a tarefa, e qual é o da vez (de 0): os milésimos são só dele.
    pub conjuntos: AtomicU32,
    pub conjunto: AtomicU32,
    pub parar: AtomicBool,
    /// RAR sólido: a extração comum, que mantém o arquivo até o fim (ver `extrair`).
    pub manter: AtomicBool,
}

impl Progresso {
    /// 0 a 1 da tarefa inteira. Com vários compactados, cada um vale uma parte igual: a barra
    /// voltava a 0 a cada um.
    pub fn fracao(&self) -> f32 {
        let deste = self.milesimos.load(Ordering::Relaxed) as f32 / 1000.0;
        let n = self.conjuntos.load(Ordering::Relaxed).max(1) as f32;
        ((self.conjunto.load(Ordering::Relaxed) as f32 + deste) / n).clamp(0.0, 1.0)
    }
}

fn binario() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let parent = exe.parent().unwrap_or(Path::new("."));
    let path = parent.join("media/hatchzip.exe");
    if !path.is_file() {
        // Rodando de `cargo run`/`cargo test`: o binário conferido da árvore.
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/hatchzip/hatchzip.exe");
    }
    path
}

/// O binário, só se for byte a byte o publicado em `provenance.json`.
fn conferido() -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let esperado: serde_json::Value =
        serde_json::from_str(include_str!("../vendor/hatchzip/provenance.json")).ok()?;
    let path = binario();
    let bytes = std::fs::read(&path).ok()?;
    let hash = format!("{:x}", Sha256::digest(bytes));
    (hash == esperado["files"]["hatchzip.exe"]["sha256"].as_str()?).then_some(path)
}

/* ------------------------------------------------------------------ */
/* Quais arquivos são compactados                                     */
/* ------------------------------------------------------------------ */

/// Os compactados de um download: os da raiz da pasta ou, sem nenhum nela, os das pastas logo
/// abaixo.
///
/// O TORRENT TRAZ A PASTA DELE. A release em `.rar` por torrent fica em `Tarefa\\Release\\x.rar`,
/// e olhando só a raiz nada era descompactado: o download terminava como "arquivos". (Pelo
/// Real-Debrid a pasta comum some, e lá funcionava.)
pub fn conjuntos(pasta: &Path) -> Vec<PathBuf> {
    let na_raiz = conjuntos_em(pasta);
    if !na_raiz.is_empty() {
        return na_raiz;
    }
    let mut out: Vec<PathBuf> = subpastas(pasta).iter().flat_map(|p| conjuntos_em(p)).collect();
    out.sort();
    out
}

fn subpastas(pasta: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(pasta).map(|e| e.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// O jogo já está solto na pasta, e o compactado é um pedaço dele (o `data.zip` que o jogo lê).
/// Descompactar consome o arquivo: o jogo ficava sem os próprios dados.
///
/// É solto quando há o executável do jogo (ou o instalador) ao lado do compactado. Só em outra
/// pasta (o `Crack\\Jogo.exe` de uma release em `.rar`), vale quem pesa mais.
pub fn jogo_solto(pasta: &Path, conjuntos: &[PathBuf]) -> bool {
    let ao_lado = conjuntos.iter().filter_map(|c| c.parent()).any(|dir| {
        std::fs::read_dir(dir).is_ok_and(|e| {
            e.flatten().any(|e| {
                let nome = e.file_name().to_string_lossy().to_ascii_lowercase();
                nome.ends_with(".exe") && !crate::instalador::e_redistribuivel(&nome)
                    && (nome.starts_with("setup") || !crate::instalador::nao_e_o_jogo(&nome))
            })
        })
    });
    ao_lado || (crate::instalador::executavel(pasta).is_some() && {
        let compactado: u64 = conjuntos.iter().map(|c| tamanho(&partes(c))).sum();
        compactado.saturating_mul(2) < crate::instalador::tamanho_da_pasta(pasta)
    })
}

/// A primeira parte de cada conjunto compactado da pasta (sem descer nela).
///
/// UMA ENTRADA POR CONJUNTO: `Jogo.part1.rar` representa `part2..partN`;
/// `Jogo.rar` representa `.r00..`; `Jogo.7z.001` representa `.002..`. O
/// HatchZip aceita qualquer parte, mas passar todas seria extrair N vezes.
fn conjuntos_em(pasta: &Path) -> Vec<PathBuf> {
    let Ok(entradas) = std::fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| primeira_parte(&nome_minusculo(p)))
        .collect();
    out.sort();
    out
}

fn nome_minusculo(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub use crate::queue::primeira_parte;

/// Todas as partes de um conjunto, para medir o tamanho que resta.
fn partes(primeira: &Path) -> Vec<PathBuf> {
    let Some(pasta) = primeira.parent() else {
        return vec![primeira.to_path_buf()];
    };
    /* SÓ O QUE É DESTE CONJUNTO, PELO NOME EXATO. Antes valia "começa com o nome e termina
     * em .rar": ao lado de `Jogo.rar` (sólido), o `Jogo.Update.rar` entrava na lista e era
     * APAGADO junto no fim da extração, sem nunca ter sido descompactado. */
    enum Forma {
        /// `x.part1.rar`, `x.part2.rar`…
        Partes,
        /// `x.rar`, `x.r00`, `x.r01`… (`x.s00` depois do `.r99`).
        RarAntigo,
        /// `x.7z.001`, `x.7z.002`…
        Volumes,
    }
    let nome = nome_minusculo(primeira);
    let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (raiz, forma) = if let Some(b) = nome.strip_suffix(".rar") {
        match b.rsplit_once(".part") {
            Some((r, n)) if digitos(n) => (r.to_string(), Forma::Partes),
            _ => (b.to_string(), Forma::RarAntigo),
        }
    } else if let Some(b) = nome.strip_suffix(".001") {
        (b.to_string(), Forma::Volumes)
    } else {
        return vec![primeira.to_path_buf()];
    };
    let Ok(entradas) = std::fs::read_dir(pasta) else {
        return vec![primeira.to_path_buf()];
    };
    entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = nome_minusculo(p);
            let Some(resto) = n.strip_prefix(raiz.as_str()) else { return false };
            match forma {
                Forma::Partes => resto.strip_prefix(".part").and_then(|r| r.strip_suffix(".rar")).is_some_and(digitos),
                Forma::RarAntigo => {
                    resto == ".rar"
                        || resto.strip_prefix('.').is_some_and(|r| {
                            r.len() == 3 && matches!(r.as_bytes()[0], b'r'..=b'z') && digitos(&r[1..])
                        })
                }
                Forma::Volumes => resto.strip_prefix('.').is_some_and(|r| r.len() >= 3 && digitos(r)),
            }
        })
        .collect()
}

fn tamanho(partes: &[PathBuf]) -> u64 {
    partes.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum()
}

/// Há uma extração interrompida nesta pasta?
pub fn tem_diario(pasta: &Path) -> bool {
    let aqui = |dir: &Path| std::fs::read_dir(dir).is_ok_and(|entradas| {
        entradas.flatten().any(|e| nome_minusculo(&e.path()).ends_with(".hatchzip"))
    });
    aqui(pasta) || subpastas(pasta).iter().any(|p| aqui(p))
}

/* ------------------------------------------------------------------ */
/* Extrair                                                            */
/* ------------------------------------------------------------------ */

/// Descompacta um conjunto para `destino`, cortando o arquivo enquanto anda.
///
/// BLOQUEIA até terminar: quem chama roda numa thread própria. O progresso é
/// lido do tamanho das partes a cada meio segundo.
pub fn extrair(primeira: &Path, destino: &Path, progresso: &Arc<Progresso>) -> Fim {
    let Some(exe) = conferido() else {
        return Fim::SemExtrator;
    };
    let partes_antes = partes(primeira);
    let total = tamanho(&partes_antes).max(1);
    let fim = rodar(&exe, primeira, destino, false, &partes_antes, total, progresso);
    match fim {
        // RAR sólido: o modo que corta não serve. Extração comum, e o arquivo
        // sai só depois do sucesso — mesmo resultado, pico de disco maior.
        Fim::Falhou(ref motivo) if motivo.to_ascii_lowercase().contains("solid") => {
            progresso.manter.store(true, Ordering::Relaxed);
            progresso.milesimos.store(0, Ordering::Relaxed);
            let fim = rodar(&exe, primeira, destino, true, &partes_antes, total, progresso);
            progresso.manter.store(false, Ordering::Relaxed);
            if fim == Fim::Ok {
                for parte in &partes_antes {
                    let _ = std::fs::remove_file(parte);
                }
            }
            fim
        }
        outro => outro,
    }
}

/// Um objeto de tarefa do Windows que encerra o filho junto com a Vitrine.
struct Emprego(windows::Win32::Foundation::HANDLE);

impl Emprego {
    fn prender(filho: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::System::JobObjects::*;
        unsafe {
            let emprego = CreateJobObjectW(None, None).ok()?;
            let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                emprego,
                JobObjectExtendedLimitInformation,
                &limites as *const _ as _,
                std::mem::size_of_val(&limites) as u32,
            )
            .is_err()
                || AssignProcessToJobObject(emprego, HANDLE(filho.as_raw_handle())).is_err()
            {
                let _ = CloseHandle(emprego);
                return None;
            }
            Some(Self(emprego))
        }
    }
}

impl Drop for Emprego {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rodar(
    exe: &Path,
    primeira: &Path,
    destino: &Path,
    manter: bool,
    partes: &[PathBuf],
    total: u64,
    progresso: &Arc<Progresso>,
) -> Fim {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut comando = Command::new(exe);
    comando
        .arg("extract")
        .arg(primeira)
        .arg("-o")
        .arg(destino)
        // `-y`: fora de um terminal a confirmação é obrigatória pela linha de
        // comando. A checagem de espaço continua valendo.
        .arg("-y")
        .arg("-q")
        // Senha nunca é perguntada: sem terminal, ficaria esperando para sempre.
        .env_remove("HATCHZIP_PASSWORD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS: sem console piscando,
        // e a navegação da Vitrine continua com prioridade sobre o disco.
        .creation_flags(0x0800_0000 | 0x0000_4000);
    if manter {
        comando.arg("--keep-archive");
    }
    let mut filho = match comando.spawn() {
        Ok(filho) => filho,
        Err(erro) => return Fim::Falhou(erro.to_string()),
    };
    /* SE A VITRINE MORRER, O EXTRATOR VAI JUNTO: o diário guarda o ponto, e a
     * próxima abertura retoma. Um extrator órfão correria contra o retomado. */
    let _emprego = Emprego::prender(&filho);
    // O erro chega pela saída de erro; lida numa thread para o cano não encher.
    let leitor = filho.stderr.take().map(|mut cano| {
        std::thread::spawn(move || {
            let mut texto = String::new();
            let _ = std::io::Read::read_to_string(&mut cano, &mut texto);
            texto
        })
    });
    let status = loop {
        match filho.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if progresso.parar.load(Ordering::Acquire) {
            /* PARAR É SEGURO: o diário só registra o que já está no disco, e o
             * mesmo comando retoma. Matar no meio de um lote só refaz o lote. */
            let _ = filho.kill();
            let _ = filho.wait();
            return Fim::Interrompida;
        }
        if !manter {
            let resta = tamanho(partes);
            let feito = 1.0 - resta as f64 / total as f64;
            progresso.milesimos.store((feito.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
        } else {
            /* SÓLIDO NÃO ENCOLHE, MAS É LIDO DO COMEÇO AO FIM, uma vez: quanto o extrator já
             * leu do disco é quanto do arquivo já passou. Sem isto, a linha ficava em 0% a
             * extração inteira. Teto de 99%: o 100% é o código de saída que diz. */
            use std::os::windows::io::AsRawHandle;
            let lido = crate::piloto::lido_pelo_processo(filho.as_raw_handle());
            if lido > 0 {
                let feito = (lido as f64 / total as f64).min(0.99);
                progresso.milesimos.fetch_max((feito * 1000.0) as u32, Ordering::Relaxed);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    let erro = leitor.and_then(|t| t.join().ok()).unwrap_or_default();
    match status.and_then(|s| s.code()) {
        Some(0) => {
            progresso.milesimos.store(1000, Ordering::Relaxed);
            Fim::Ok
        }
        Some(3) => Fim::SemEspaco,
        Some(4) => Fim::Danificado,
        Some(5) => Fim::Senha,
        Some(130) => Fim::Interrompida,
        Some(codigo) => {
            let linha = erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
            if danificado_pelo_texto(linha) {
                return Fim::Danificado;
            }
            Fim::Falhou(if linha.is_empty() { format!("código {codigo}") } else { linha.to_string() })
        }
        None => Fim::Falhou("o extrator parou sem código".into()),
    }
}

#[cfg(test)]
mod testes_danificado {
    #[test]
    fn zip_cortado_e_danificado() {
        assert!(super::danificado_pelo_texto("error: this is not a ZIP archive HatchZip can read: invalid Zip archive: Could not find EOCD"));
        assert!(!super::danificado_pelo_texto("access denied"));
        assert!(!super::danificado_pelo_texto(""));
    }

    /// As frases do HatchZip 0.1.8 para um 7z cortado e um miolo estragado (a primeira,
    /// medida num `.7z` cortado ao meio); e a do método que ele não conhece, que não é defeito.
    #[test]
    fn sete_z_cortado_e_miolo_estragado_sao_danificados() {
        for linha in [
            "error: not a readable 7z archive: Other(\"next header offset out of range\")",
            "error: its compressed data is damaged (invalid distance too far back)",
            "error: the decompressed data is damaged (length mismatch)",
            "error: unexpected data follows the compressed data at byte 1048576",
        ] {
            assert!(super::danificado_pelo_texto(linha), "{linha}");
        }
        assert!(!super::danificado_pelo_texto("error: not a readable 7z archive: UnsupportedCompressionMethod(\"BCJ2\")"));
        assert!(!super::danificado_pelo_texto("error: the compression method is not supported"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_primeira_parte_de_cada_conjunto() {
        for nome in ["jogo.zip", "jogo.7z", "jogo.rar", "jogo.part1.rar", "jogo.part01.rar", "jogo.7z.001", "jogo.zip.001"] {
            assert!(primeira_parte(nome), "{nome}");
        }
        for nome in ["jogo.part2.rar", "jogo.part10.rar", "jogo.r00", "jogo.7z.002", "jogo.zip.parcial",
            "jogo.zip.hatchzip", "jogo.zip.hatchzip-tail", "setup.exe", "fg-01.bin"] {
            assert!(!primeira_parte(nome), "{nome}");
        }
    }

    #[test]
    fn partes_de_um_rar_em_volumes() {
        let dir = std::env::temp_dir().join("vitrine-hatch-partes");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["Jogo.part1.rar", "Jogo.part2.rar", "Jogo.part3.rar", "Outro.zip", "setup.exe"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let p = partes(&dir.join("Jogo.part1.rar"));
        assert_eq!(p.len(), 3);
        assert_eq!(conjuntos(&dir).len(), 2, "Jogo.part1.rar e Outro.zip");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Outro arquivo com o mesmo começo de nome não é parte do conjunto: no RAR sólido as
    /// partes são apagadas no fim, e o `Jogo.Update.rar` ia junto sem ser descompactado.
    #[test]
    fn o_arquivo_vizinho_de_nome_parecido_nao_e_parte() {
        let dir = std::env::temp_dir().join(format!("vitrine-hatch-vizinho-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["Jogo.rar", "Jogo.r00", "Jogo.r01", "Jogo.Update.rar", "Jogos.rar", "Jogo.part2.rar", "Jogo.rar.hatchzip",
            "Extra.part1.rar", "Extra.part2.rar", "Extra.DLC.part1.rar", "Dados.7z.001", "Dados.7z.002", "Dados.7z.0010", "Dados.7z.extra.001"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let nomes = |primeira: &str| {
            let mut v: Vec<String> = partes(&dir.join(primeira)).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        };
        assert_eq!(nomes("Jogo.rar"), ["Jogo.r00", "Jogo.r01", "Jogo.rar"]);
        assert_eq!(nomes("Extra.part1.rar"), ["Extra.part1.rar", "Extra.part2.rar"]);
        assert_eq!(nomes("Dados.7z.001"), ["Dados.7z.001", "Dados.7z.0010", "Dados.7z.002"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A release em `.rar` que o torrent pôs numa pasta própria também é descompactada; o
    /// `data.zip` do jogo solto, não.
    #[test]
    fn acha_o_compactado_na_pasta_do_torrent_e_poupa_o_do_jogo() {
        let dir = std::env::temp_dir().join(format!("vitrine-hatch-torrent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let por = |nome: &str, bytes: usize| {
            let p = dir.join(nome);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0u8; bytes]).unwrap();
        };
        por("release/Jogo-GRUPO/jogo.part1.rar", 900);
        por("release/Jogo-GRUPO/jogo.part2.rar", 900);
        por("release/Jogo-GRUPO/Crack/Jogo.exe", 50);
        let release = dir.join("release");
        let achados = conjuntos(&release);
        assert_eq!(achados, [release.join("Jogo-GRUPO/jogo.part1.rar")]);
        assert!(!jogo_solto(&release, &achados), "o crack ao lado não é o jogo");
        por("solto/Jogo/Jogo.exe", 50);
        por("solto/Jogo/data.zip", 900);
        assert!(jogo_solto(&dir.join("solto"), &conjuntos(&dir.join("solto"))));
        por("fundo/Jogo/bin/Jogo.exe", 900);
        por("fundo/Jogo/musica.zip", 50);
        assert!(jogo_solto(&dir.join("fundo"), &conjuntos(&dir.join("fundo"))));
        por("so/Jogo.zip", 50);
        assert!(!jogo_solto(&dir.join("so"), &conjuntos(&dir.join("so"))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_binario_publicado_confere() {
        assert!(conferido().is_some(), "vendor/hatchzip/hatchzip.exe tem que bater com provenance.json");
    }

    /// Os arquivos de teste do próprio HatchZip (`crates/cli/tests/fixtures`),
    /// pelo mesmo caminho que um download percorre.
    #[test]
    #[ignore = "VITRINE_HATCH_FIXTURES aponta para os arquivos de teste do HatchZip"]
    fn formatos_reais() {
        let raiz = PathBuf::from(std::env::var("VITRINE_HATCH_FIXTURES").unwrap());
        // `so`: um arquivo só da pasta (a `codecs` do HatchZip tem um de cada método).
        let copiar_so = |origem: &Path, nome: &str, so: Option<&str>| {
            let dir = std::env::temp_dir().join(format!("vitrine-hatch-real-{nome}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            for e in std::fs::read_dir(origem).unwrap().flatten() {
                if e.path().is_file() && so.is_none_or(|so| e.file_name().to_string_lossy() == so) {
                    std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
                }
            }
            dir
        };
        let copiar = |origem: &Path, nome: &str| copiar_so(origem, nome, None);
        let rodar = |dir: &Path| -> Fim {
            let achados = conjuntos(dir);
            assert_eq!(achados.len(), 1, "um conjunto so em {dir:?}: {achados:?}");
            extrair(&achados[0], dir, &Arc::new(Progresso::default()))
        };
        let sobrou = |dir: &Path| -> Vec<String> {
            std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| { let n = n.to_ascii_lowercase(); n.ends_with(".rar") || n.ends_with(".7z") || n.contains(".r0") || n.contains(".hatchzip") })
                .collect()
        };
        for (nome, pasta, so) in [("rar4-volumes", "rar/rar4", None), ("rar5-volumes", "rar/rar5", None), ("7z", "codecs", Some("7z-lzma.7z"))] {
            let dir = copiar_so(&raiz.join(pasta), nome, so);
            assert_eq!(rodar(&dir), Fim::Ok, "{nome}");
            assert!(sobrou(&dir).is_empty(), "{nome}: sobrou {:?}", sobrou(&dir));
            println!("  {nome}: ok, arquivo consumido");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // Sólido: o modo que corta recusa, e a extração comum resolve.
        for (nome, pasta) in [("rar4-solido", "rar/rar4-solid"), ("rar5-solido", "rar/rar5-solid")] {
            let dir = copiar(&raiz.join(pasta), nome);
            assert_eq!(rodar(&dir), Fim::Ok, "{nome}");
            assert!(sobrou(&dir).is_empty(), "{nome}: sobrou {:?}", sobrou(&dir));
            println!("  {nome}: ok, extraido sem cortar e apagado no fim");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // Senha: responde, não fica esperando alguém digitar, e não toca no arquivo.
        for (nome, pasta) in [("rar4-senha", "rar/rar4-pw"), ("rar5-senha", "rar/rar5-pw")] {
            let dir = copiar(&raiz.join(pasta), nome);
            let antes = tamanho(&partes(&dir.join("set.rar")));
            let fim = rodar(&dir);
            assert_eq!(fim, Fim::Senha, "{nome}");
            assert_eq!(tamanho(&partes(&dir.join("set.rar"))), antes, "{nome}: o arquivo fica inteiro");
            println!("  {nome}: {}", fim.frase());
            let _ = std::fs::remove_dir_all(&dir);
        }
        // Danificado: o download veio errado, nada é removido.
        let dir = std::env::temp_dir().join("vitrine-hatch-real-danificado");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = std::fs::read(raiz.join("codecs/7z-lzma.7z")).unwrap();
        let meio = bytes.len() / 2;
        bytes.truncate(meio);
        std::fs::write(dir.join("ruim.7z"), &bytes).unwrap();
        let fim = rodar(&dir);
        println!("  danificado: {fim:?}");
        // "Danificado", e não um "não consegui" em inglês: o A baixa de novo.
        assert_eq!(fim, Fim::Danificado);
        assert!(dir.join("ruim.7z").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Extração de verdade, cortando o arquivo: ele some no fim e os arquivos
    /// ficam inteiros.
    #[test]
    fn extrai_e_o_arquivo_some() {
        let dir = std::env::temp_dir().join("vitrine-hatch-extrai");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("Jogo.zip");
        {
            let arquivo = std::fs::File::create(&zip).unwrap();
            let mut z = zip::ZipWriter::new(arquivo);
            let op = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for i in 0..4 {
                z.start_file(format!("Jogo/dados{i}.pak"), op).unwrap();
                std::io::Write::write_all(&mut z, &vec![i as u8; 2 * 1024 * 1024]).unwrap();
            }
            z.start_file("Jogo/Jogo.exe", op).unwrap();
            std::io::Write::write_all(&mut z, b"MZ conteudo").unwrap();
            z.finish().unwrap();
        }
        let progresso = Arc::new(Progresso::default());
        assert_eq!(extrair(&zip, &dir, &progresso), Fim::Ok);
        assert!(!zip.exists(), "o arquivo compactado e consumido");
        assert_eq!(std::fs::read(dir.join("Jogo/Jogo.exe")).unwrap(), b"MZ conteudo");
        assert_eq!(std::fs::metadata(dir.join("Jogo/dados3.pak")).unwrap().len(), 2 * 1024 * 1024);
        assert_eq!(progresso.milesimos.load(Ordering::Relaxed), 1000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
