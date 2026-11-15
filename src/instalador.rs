//! Instalar repacks (FitGirl, DODI e afins) pelo controle, sem tela de setup.
//!
//! A RECEITA VEM DO FORK DO HYDRA (`Hydra-xbox-steam`, `services/installer`),
//! onde foi verificada num repack de verdade (Solo Leveling, FitGirl, Inno
//! 5.5.1.ee2) e no instalador offline do GOG:
//!
//! - a FAMÍLIA vem do binário, não do nome: "setup.exe" pode ser qualquer
//!   coisa. Só o que é reconhecido roda em silêncio; o resto não roda sozinho;
//! - Inno: `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /LOG= /DIR=`;
//! - sucesso é o código 0/3010/1641 OU o log dizendo
//!   `Installation process succeeded` (o setup do GOG instala e morre depois);
//! - a pasta do jogo é a linha `Directory for uninstall files:` do log;
//! - apagar o que foi baixado tem travas próprias, e na dúvida NÃO apaga.
//!
//! O QUE É DESTA CASA, no espírito do HatchZip: o repack não precisa ficar
//! inteiro no disco até o fim. O instalador lê os `.bin` em ordem; quando ele
//! já está firme no próximo e largou o anterior há um tempo, o anterior sai.
//! Quem está usando cada arquivo vem do Gerenciador de Reinicialização do
//! Windows, que pergunta ao sistema sem abrir o arquivo — abrir para testar
//! poderia negar o acesso ao próprio instalador no mesmo instante.
//!
//! O RISCO, ESCOLHIDO E ESCRITO: se o instalador falhar depois que partes já
//! saíram, o repack precisa ser baixado de novo. A tela diz isso.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

/* ------------------------------------------------------------------ */
/* Família do instalador                                              */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Familia {
    Inno,
    Nsis,
    Msi,
    Desconhecida,
}

/// As assinaturas moram no começo do executável.
const CABECA: usize = 8 * 1024 * 1024;

/// A família pelo binário. `Desconhecida` é veredito, não erro: não recebe
/// argumento nenhum e não roda sozinha.
pub fn familia(caminho: &Path) -> Familia {
    if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) {
        return Familia::Msi;
    }
    let Ok(mut arquivo) = std::fs::File::open(caminho) else {
        return Familia::Desconhecida;
    };
    let mut cabeca = Vec::with_capacity(CABECA);
    if std::io::Read::read_to_end(&mut std::io::Read::take(&mut arquivo, CABECA as u64), &mut cabeca).is_err()
        || cabeca.len() < 0x40
        || &cabeca[..2] != b"MZ"
    {
        return Familia::Desconhecida;
    }
    let tem = |agulha: &[u8]| cabeca.windows(agulha.len()).any(|w| w == agulha);
    if tem(b"Inno Setup Setup Data") || tem(b"JR.Inno.Setup") {
        Familia::Inno
    } else if tem(b"NullsoftInst") {
        Familia::Nsis
    } else {
        Familia::Desconhecida
    }
}

/// Repack da DODI: `data*.doi` ao lado do instalador. Reconhecido pelo formato, não
/// pelo nome da pasta, como no fork do Hydra (`installer/dodi.ts`).
pub fn e_dodi(setup: &Path) -> bool {
    !arquivos_dodi(setup).is_empty()
}

/// `data1.doi`, `data2.doi`... em ordem natural. Os outros `.doi` (a trilha
/// sonora, por exemplo) são componentes opcionais e ficam de fora.
///
/// OS REPACKS MAIS ANTIGOS DA DODI USAM `data1.dd`: mesmo FreeArc, outra
/// extensão (medido no Attack on Titan 2: caiu no setup silencioso e ficou
/// parado na tela dela, sem porcentagem). Como `.dd` é um nome qualquer, só vale
/// com a assinatura do FreeArc no começo.
fn arquivos_dodi(setup: &Path) -> Vec<PathBuf> {
    let Some(pasta) = setup.parent() else { return Vec::new() };
    let Ok(entradas) = std::fs::read_dir(pasta) else { return Vec::new() };
    let numerado = |n: &str, cauda: &str| {
        n.strip_prefix("data").and_then(|r| r.strip_suffix(cauda)).is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut lista: Vec<PathBuf> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            numerado(&n, ".doi") || (numerado(&n, ".dd") && e_freearc(p))
        })
        .collect();
    lista.sort_by_cached_key(|p| chave_natural(&p.file_name().unwrap_or_default().to_string_lossy()));
    lista
}

/* ------------------------------------------------------------------ */
/* DODI pelo caminho direto                                           */
/* ------------------------------------------------------------------ */

/* O SETUP DA DODI NÃO INSTALA EM SILÊNCIO: é Inno por fora, mas abre uma tela
 * própria que ignora `/VERYSILENT` e espera para sempre (medido no Hollow Knight
 * da DODI: 12 min parado, nem clique nem tecla). O conteúdo está em arquivos
 * FreeArc comuns, e o fork do Hydra (`installer/dodi.ts`) mostrou o caminho:
 * chamar o `unarc.dll` direto.
 *
 * O `unarc.dll` é GPL e NÃO vem com a Vitrine. Ele está dentro do próprio
 * `Setup.exe`, junto com o `arc.ini` e os descompactadores externos (srep, lolz,
 * xtool); o innoextract os tira de lá sem rodar o setup. Como o `unarc.dll` é de
 * 32 bits, quem o carrega é o `unarc_host.exe`, um processo à parte.
 *
 * IGUAL AO HATCHZIP, que não lê FreeArc: o disco nunca precisa de mais que o
 * espaço do jogo. O `.doi` que não vai ser instalado (a trilha sonora) sai antes
 * de começar; o que está sendo lido devolve ao disco, enquanto é lido, o trecho
 * que já ficou para trás (arquivo esparso do NTFS: `FSCTL_SET_ZERO_DATA` desaloca
 * o começo); e cada `.doi` sai inteiro quando termina. O risco é o mesmo das
 * partes `.bin`: se a instalação falhar no meio, o repack precisa ser baixado de
 * novo. */

/// Quanto fica para trás da posição de leitura antes de ser liberado. O FreeArc
/// lê o índice no fim do arquivo e depois os blocos em ordem; a margem cobre o
/// que estiver em trânsito entre o descompactador e os auxiliares.
const MARGEM_LEITURA: u64 = 32 << 20;
/// De quanto em quanto liberar: uma chamada por passo, não por evento.
const PASSO_LIBERAR: u64 = 16 << 20;

/// Marca o arquivo como esparso. Antes de o descompactador abrir: aqui o arquivo
/// ainda é só nosso.
fn tornar_esparso(caminho: &Path) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    use windows::Win32::System::IO::DeviceIoControl;
    let Ok(arquivo) = std::fs::OpenOptions::new().read(true).write(true).open(caminho) else { return false };
    let mut devolvidos = 0u32;
    unsafe { DeviceIoControl(HANDLE(arquivo.as_raw_handle()), FSCTL_SET_SPARSE, None, 0, None, 0, Some(&mut devolvidos), None).is_ok() }
}

/// Devolve ao disco os primeiros `ate` bytes do arquivo. O tamanho do arquivo não
/// muda e o resto continua legível; o que foi liberado passa a ler como zeros.
fn liberar_ate(caminho: &Path, ate: u64) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Ioctl::{FILE_ZERO_DATA_INFORMATION, FSCTL_SET_ZERO_DATA};
    use windows::Win32::System::IO::DeviceIoControl;
    // Compartilha tudo: o descompactador está com o arquivo aberto agora.
    let Ok(arquivo) = std::fs::OpenOptions::new().write(true).share_mode(7).open(caminho) else { return false };
    let faixa = FILE_ZERO_DATA_INFORMATION { FileOffset: 0, BeyondFinalZero: ate as i64 };
    let mut devolvidos = 0u32;
    unsafe {
        DeviceIoControl(
            HANDLE(arquivo.as_raw_handle()),
            FSCTL_SET_ZERO_DATA,
            Some(&faixa as *const _ as *const _),
            std::mem::size_of::<FILE_ZERO_DATA_INFORMATION>() as u32,
            None,
            0,
            Some(&mut devolvidos),
            None,
        )
        .is_ok()
    }
}

/// Até onde liberar, dado o que já foi lido: nunca a margem final, sempre em MB
/// inteiros, e só quando andou um passo desde a última vez.
fn proxima_liberacao(lido: u64, liberado: u64) -> Option<u64> {
    let alvo = lido.checked_sub(MARGEM_LEITURA)? & !((1 << 20) - 1);
    (alvo >= liberado + PASSO_LIBERAR).then_some(alvo)
}

/* ------------------------------------------------------------------ */
/* FitGirl pelo caminho direto                                        */
/* ------------------------------------------------------------------ */

/* O SETUP DA FITGIRL TAMBÉM NÃO SERVE EM SILÊNCIO: ele marca por padrão
 * componentes que BAIXA da internet (Visual C++, .NET) numa página do
 * assistente que o modo silencioso pula, e aborta quando o arquivo não chega
 * (medido no 9 Monkeys of Shaolin: "vc_redist.x86.exe does not exist", 11 ms
 * depois de começar). E esses componentes nunca valem nada aqui. Os `fg-NN.bin`
 * são FreeArc comuns, como os `.doi` da DODI, desempacotados pelo mesmo
 * `unarc.dll` que vem dentro do `setup.exe` — o mesmo caminho direto. */

/// Partes principais da FitGirl: `fg-01.bin`, `fg-02.bin`...
fn principal_fitgirl(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    n.len() > 7 && n.starts_with("fg-") && n.ends_with(".bin") && n[3..n.len() - 4].bytes().all(|b| b.is_ascii_digit())
}

/// Idioma ou conteúdo escolhido no download (`fg-selective-english.bin`): se veio, entra.
fn selecionavel_fitgirl(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    n.starts_with("fg-selective-") && n.ends_with(".bin")
}

/// Bônus (`fg-optional-bonus.bin`, trilha sonora): fica de fora, como os `.doi` opcionais.
fn opcional_fitgirl(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    n.starts_with("fg-optional-") && n.ends_with(".bin")
}

fn e_freearc(caminho: &Path) -> bool {
    use std::io::Read;
    let mut cabeca = [0u8; 4];
    std::fs::File::open(caminho).and_then(|mut f| f.read_exact(&mut cabeca)).is_ok() && &cabeca == b"ArC\x01"
}

/// Os `.bin` da FitGirl a desempacotar, em ordem: principais, depois os
/// escolhidos. Vazio se não é FitGirl ou se alguma parte não é FreeArc (aí
/// vale o setup).
fn arquivos_fitgirl(setup: &Path) -> Vec<PathBuf> {
    let Some(pasta) = setup.parent() else { return Vec::new() };
    let Ok(entradas) = std::fs::read_dir(pasta) else { return Vec::new() };
    let todos: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    let nome = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut principais: Vec<PathBuf> = todos.iter().filter(|p| principal_fitgirl(&nome(p))).cloned().collect();
    let mut escolhidos: Vec<PathBuf> = todos.iter().filter(|p| selecionavel_fitgirl(&nome(p))).cloned().collect();
    if principais.is_empty() { return Vec::new(); }
    principais.sort_by_cached_key(|p| chave_natural(&nome(p)));
    escolhidos.sort_by_cached_key(|p| chave_natural(&nome(p)));
    principais.extend(escolhidos);
    if !principais.iter().all(|p| e_freearc(p)) { return Vec::new(); }
    principais
}

/// Repack da FitGirl que o caminho direto sabe desempacotar.
pub fn e_fitgirl(setup: &Path) -> bool {
    !arquivos_fitgirl(setup).is_empty()
}

/// DODI ou FitGirl: os dois vão pelo caminho direto.
pub fn e_direto(setup: &Path) -> bool {
    e_dodi(setup) || e_fitgirl(setup)
}

fn arquivos_diretos(setup: &Path) -> Vec<PathBuf> {
    if e_dodi(setup) { arquivos_dodi(setup) } else { arquivos_fitgirl(setup) }
}

/// O que veio no download mas o caminho direto não instala.
fn opcionais_diretos(setup: &Path) -> Vec<PathBuf> {
    if e_dodi(setup) { return opcionais_dodi(setup); }
    let Some(pasta) = setup.parent() else { return Vec::new() };
    std::fs::read_dir(pasta)
        .map(|e| e.flatten().map(|e| e.path()).filter(|p| opcional_fitgirl(&p.file_name().unwrap_or_default().to_string_lossy())).collect())
        .unwrap_or_default()
}

/// O setup expande `{app}` e `{tmp}` nos `.ini` dos descompactadores antes de
/// chamá-los (o `CLS.ini` da FitGirl tem `TempPath={app}`); sem o setup, quem
/// expande é a Vitrine, para a pasta de trabalho.
fn expandir_constantes(pasta_ferramentas: &Path, trabalho: &Path) {
    let Ok(entradas) = std::fs::read_dir(pasta_ferramentas) else { return };
    let alvo = trabalho.display().to_string();
    for caminho in entradas.flatten().map(|e| e.path()) {
        if !caminho.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) { continue; }
        let Ok(bytes) = std::fs::read(&caminho) else { continue };
        // Latin-1 de ida e volta: o .ini não é necessariamente UTF-8.
        let texto: String = bytes.iter().map(|&b| b as char).collect();
        if !texto.contains("{app}") && !texto.contains("{tmp}") { continue; }
        let novo = texto.replace("{app}", &alvo).replace("{tmp}", &alvo);
        let _ = std::fs::write(&caminho, novo.chars().map(|c| c as u32).map(|c| if c < 256 { c as u8 } else { b'?' }).collect::<Vec<u8>>());
    }
}

/// Os `.doi` que não são `data*.doi`: componentes opcionais que o caminho direto
/// não instala.
fn opcionais_dodi(setup: &Path) -> Vec<PathBuf> {
    let dados = arquivos_dodi(setup);
    let Some(pasta) = setup.parent() else { return Vec::new() };
    std::fs::read_dir(pasta)
        .map(|e| {
            e.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("doi")) && !dados.contains(p))
                .collect()
        })
        .unwrap_or_default()
}

/// O componente em `media`, só se for byte a byte o de `provenance.json`.
fn componente(nome: &str, procedencia: &str) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let exe = std::env::current_exe().ok()?;
    let caminho = exe
        .ancestors()
        .skip(1)
        .take(2)
        .map(|p| p.join("media").join(nome))
        .find(|p| p.is_file())?;
    let esperado: serde_json::Value = serde_json::from_str(procedencia).ok()?;
    let hash = format!("{:x}", Sha256::digest(std::fs::read(&caminho).ok()?));
    (hash == esperado["files"][nome]["sha256"].as_str()?).then_some(caminho)
}

fn innoextract() -> Option<PathBuf> {
    componente("innoextract.exe", include_str!("../vendor/innoextract/provenance.json"))
}

fn unarc_host() -> Option<PathBuf> {
    componente("unarc_host.exe", include_str!("../vendor/unarc-host/provenance.json"))
}

/* O DESCOMPACTADOR DO REPACK PODE PRECISAR DO VISUAL C++ 2013, e sem ele falha
 * calado. Medido no Attack on Titan 2 da DODI: o `xtool.exe` (64 bits) recria os
 * blocos com o `zlibwapi.dll` do repack, que importa o `MSVCR120.dll`; num
 * Windows sem esse runtime o zlib não carrega, o xtool devolve os dados sem
 * recriar e o unarc para em "failed CRC check" no primeiro arquivo do bloco. O
 * setup conta com o redistribuível que ele mesmo instala — e que a Vitrine não
 * roda.
 *
 * O WINDOWS JÁ TRAZ ESSE RUNTIME com outro nome: `msvcr120_clr0400.dll`, a cópia
 * que o .NET 4 usa, com as mesmas funções. Ela vai para a pasta das ferramentas
 * com o nome que o zlib procura — só ali, só quando o sistema não tem o
 * verdadeiro, e a pasta some no fim. Nada é instalado no sistema. */
fn emprestar_runtime(ferramentas: &Path, sistema: &Path) {
    for versao in ["100", "120"] {
        let nome = format!("msvcr{versao}.dll");
        if ferramentas.join(&nome).exists() || sistema.join(&nome).exists() {
            continue;
        }
        let do_clr = sistema.join(format!("msvcr{versao}_clr0400.dll"));
        if do_clr.is_file() {
            let _ = std::fs::copy(do_clr, ferramentas.join(&nome));
        }
    }
}

/// `C:\Windows\System32`: a Vitrine é de 64 bits, então é a pasta de 64 bits.
fn pasta_do_sistema() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32")
}

/// A Vitrine tem com o que instalar pelo caminho direto (DODI e FitGirl)?
pub fn direto_disponivel() -> bool {
    innoextract().is_some() && unarc_host().is_some()
}

/// Instala um repack da DODI ou da FitGirl sem o setup dele.
///
/// CADA `.doi` SAI ASSIM QUE TERMINA DE SER DESEMPACOTADO, e aqui isso é certeza,
/// não dedução: é o próprio descompactador que diz que passou para o próximo.
/// Se a Vitrine fechar no meio, os que já saíram estão inteiros no destino; a
/// próxima abertura desempacota só os que restam.
pub fn instalar_direto(setup: &Path, destino: &Path, apagar_partes: bool, progresso: &Arc<Progresso>) -> Resultado {
    use std::io::BufRead;
    use std::os::windows::process::CommandExt;
    let falha = |motivo: String| {
        progresso.fase.store(2, Ordering::Release);
        Resultado { motivo, ..Default::default() }
    };
    let (Some(innoextract), Some(unarc_host)) = (innoextract(), unarc_host()) else {
        return falha("faltam componentes do Tungsten para instalar pelo caminho direto".into());
    };
    let arquivos = arquivos_diretos(setup);
    if arquivos.is_empty() {
        return falha("as partes do repack não estão mais na pasta".into());
    }
    let trabalho = std::env::temp_dir().join(format!(
        "vitrine-dodi-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
    ));
    let resultado = (|| -> Result<(), String> {
        let ferramentas = std::process::Command::new(&innoextract)
            .args(["-e", "-q", "-s", "-I", "tmp", "-d"])
            .arg(&trabalho)
            .arg(setup)
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|_| "o innoextract não abriu".to_string())?;
        let dll = trabalho.join("tmp").join("unarc.dll");
        if !ferramentas.success() || !dll.is_file() {
            return Err("o setup deste repack não traz o descompactador (unarc.dll)".into());
        }
        emprestar_runtime(&trabalho.join("tmp"), &pasta_do_sistema());
        let _ = std::fs::create_dir_all(destino);
        if apagar_partes {
            // O que não vai ser instalado não ocupa espaço durante a instalação.
            for opcional in opcionais_diretos(setup) {
                let bytes = std::fs::metadata(&opcional).map_or(0, |m| m.len());
                if std::fs::remove_file(&opcional).is_ok() {
                    progresso.liberados.fetch_add(bytes, Ordering::Relaxed);
                }
            }
        }
        let esparsos: Vec<bool> = arquivos.iter().map(|a| apagar_partes && tornar_esparso(a)).collect();
        let temporario = trabalho.join("w");
        let _ = std::fs::create_dir_all(&temporario);
        expandir_constantes(&trabalho.join("tmp"), &temporario);
        let tamanhos: Vec<u64> = arquivos.iter().map(|p| std::fs::metadata(p).map_or(0, |m| m.len())).collect();
        progresso.partes.store(arquivos.len() as u32, Ordering::Relaxed);
        progresso.total.store(tamanhos.iter().sum(), Ordering::Relaxed);
        /* ELEVADO, COMO O PRÓPRIO SETUP DA DODI (que pede administrador no
         * manifesto): o `cls-lolz` cria memória compartilhada em `Global\`, e sem
         * elevação ele para numa caixa "Can't create read mapping!". Medido. O
         * progresso vem por arquivo: elevado, ele não devolve a saída padrão. */
        let progresso_arquivo = trabalho.join("progresso.jsonl");
        let aspas = |p: &Path| format!("\"{}\"", p.display());
        let mut parametros = format!(
            "--dll {} --dest {} --temp {} --progresso {}",
            aspas(&dll),
            aspas(destino),
            aspas(&temporario),
            aspas(&progresso_arquivo)
        );
        for arquivo in &arquivos {
            parametros.push(' ');
            parametros.push_str(&aspas(arquivo));
        }
        let filho = abrir_como(&unarc_host, &parametros, dll.parent().unwrap_or(&trabalho), "runas", false)
            .ok_or("o Windows não deixou o desempacotador rodar como administrador")?;
        // Quanto de cada arquivo já voltou ao disco antes de ele sair inteiro.
        let mut liberado = vec![0u64; arquivos.len()];
        let mut atual = 0usize;
        // Só libera um arquivo cujo total, segundo o FreeArc, é o tamanho dele no
        // disco: aí o "lido" é posição no arquivo, e o que ficou para trás não
        // volta a ser lido.
        let mut confere = vec![false; arquivos.len()];
        let mut apagar = |i: usize, liberado: &[u64]| {
            if apagar_partes && std::fs::remove_file(&arquivos[i]).is_ok() {
                progresso.apagadas.fetch_add(1, Ordering::Relaxed);
                progresso.liberados.fetch_add(tamanhos[i].saturating_sub(liberado[i]), Ordering::Relaxed);
            }
        };
        let mut erro = None;
        let mut causa: Option<String> = None;
        let mut terminou = false;
        let mut lidos = 0usize;
        let mut codigo = None;
        let mut pendentes: std::collections::VecDeque<String> = Default::default();
        loop {
            if progresso.parar.load(Ordering::Acquire) {
                filho.matar();
                return Err(String::new());
            }
            if pendentes.is_empty() {
                if codigo.is_some() {
                    break;
                }
                codigo = filho.esperar(250);
                // Lê só linhas inteiras: a última pode estar no meio da escrita.
                let texto = std::fs::read_to_string(&progresso_arquivo).unwrap_or_default();
                let inteiras = texto.rfind('\n').map_or(0, |i| i + 1);
                if inteiras > lidos {
                    pendentes.extend(texto[lidos..inteiras].lines().map(str::to_string));
                    lidos = inteiras;
                }
                continue;
            }
            let linha = pendentes.pop_front().unwrap_or_default();
            let Ok(valor) = serde_json::from_str::<serde_json::Value>(&linha) else { continue };
            match valor["event"].as_str() {
                Some("archive") => {
                    let i = valor["index"].as_u64().unwrap_or(0) as usize;
                    atual = i.min(arquivos.len() - 1);
                    progresso.atual.store(i as u32 + 1, Ordering::Relaxed);
                    // Começou o próximo: o anterior já saiu inteiro.
                    if i > 0 {
                        apagar(i - 1, &liberado);
                    }
                }
                Some("total") => {
                    let bytes = valor["bytes"].as_u64().unwrap_or(0);
                    confere[atual] = bytes == tamanhos[atual];
                }
                Some("progress") => {
                    let lido = valor["read"].as_u64().unwrap_or(0);
                    progresso.lido.store(lido, Ordering::Relaxed);
                    let antes: u64 = tamanhos[..atual].iter().sum();
                    let dentro = lido.saturating_sub(antes).min(tamanhos[atual]);
                    if esparsos[atual] && confere[atual] {
                        if let Some(ate) = proxima_liberacao(dentro, liberado[atual]) {
                            if liberar_ate(&arquivos[atual], ate) {
                                progresso.liberados.fetch_add(ate - liberado[atual], Ordering::Relaxed);
                                liberado[atual] = ate;
                            }
                        }
                    }
                }
                Some("file") => {
                    progresso.arquivos.fetch_add(1, Ordering::Relaxed);
                }
                Some("error") => erro = Some(valor["message"].as_str().unwrap_or("o desempacotador falhou").to_string()),
                // A causa dita pelo próprio unarc ("unsupported compression method"):
                // a primeira é a que vale, as seguintes são consequência dela.
                Some("unarc_error") => if causa.is_none() {
                    causa = valor["message"].as_str().filter(|m| !m.is_empty()).map(|m| m.trim_start_matches("ERROR: ").to_string());
                },
                Some("done") => terminou = true,
                _ => {}
            }
        }
        if !terminou || codigo != Some(0) {
            let geral = erro.unwrap_or_else(|| "o desempacotador parou no meio".into());
            return Err(match causa { Some(causa) => format!("{geral}: {causa}"), None => geral });
        }
        apagar(arquivos.len() - 1, &liberado);
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&trabalho);
    match resultado {
        Ok(()) => {
            progresso.fase.store(1, Ordering::Release);
            Resultado { ok: true, codigo: Some(0), pasta: Some(destino.to_path_buf()), motivo: String::new() }
        }
        // A Vitrine fechando não é falha: a próxima abertura continua.
        Err(motivo) if motivo.is_empty() => Resultado { motivo: FECHOU.into(), ..Default::default() },
        Err(motivo) => falha(motivo),
    }
}

/// Nomes que jamais rodam sozinhos. `unins000.exe` É Inno e aceita
/// `/VERYSILENT` com prazer — num desinstalador, isso é desinstalar calado.
fn recusado(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    n.starts_with("unins") || n.contains("uninstall") || n.starts_with("remove") || n.starts_with("cleanup")
}

/// O instalador de uma pasta baixada, descendo pastas que só embrulham outra.
///
/// Desce só quando não há escolha (uma subpasta e nenhum instalador ali). Com
/// mais de um instalador, só age se um se chamar `setup.exe`.
pub fn achar(pasta: &Path) -> Option<PathBuf> {
    let mut dir = pasta.to_path_buf();
    for _ in 0..=2 {
        let mut instaladores: Vec<PathBuf> = std::fs::read_dir(&dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("msi")))
            .filter(|p| !recusado(&p.file_stem().unwrap_or_default().to_string_lossy()))
            .filter(|p| familia(p) != Familia::Desconhecida)
            .collect();
        instaladores.sort();
        match instaladores.len() {
            0 => {}
            1 => return instaladores.pop(),
            _ => {
                return instaladores
                    .into_iter()
                    .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("setup.exe")));
            }
        }
        let subpastas: Vec<PathBuf> = std::fs::read_dir(&dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if subpastas.len() != 1 {
            return None;
        }
        dir = subpastas.into_iter().next()?;
    }
    None
}

/// O programa e os argumentos que fazem a família instalar sem perguntar.
/// `None`: não há modo silencioso confiável, e o instalador abre normal.
fn argumentos(familia: Familia, setup: &Path, destino: &Path, log: &Path) -> Option<(PathBuf, String)> {
    let aspas = |p: &Path| format!("\"{}\"", p.display());
    match familia {
        // `/SAVEINF`: o Inno grava ali as escolhas (os componentes inclusive)
        // ANTES de copiar o primeiro arquivo — é o que permite uma segunda
        // tentativa sem os componentes de download (ver `sem_extras_de_sistema`).
        Familia::Inno => Some((setup.to_path_buf(), format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /LOG={} /DIR={} /SAVEINF={}",
            aspas(log),
            aspas(destino),
            aspas(&log.with_extension("inf"))
        ))),
        // `/D=` do NSIS: último argumento e SEM aspas, mesmo com espaço.
        Familia::Nsis => Some((setup.to_path_buf(), format!("/S /D={}", destino.display()))),
        Familia::Msi => Some((PathBuf::from("msiexec.exe"), format!(
            "/i {} /qn /norestart INSTALLDIR={}",
            aspas(setup),
            aspas(destino)
        ))),
        Familia::Desconhecida => None,
    }
}

/* ------------------------------------------------------------------ */
/* Os .bin de um repack                                               */
/* ------------------------------------------------------------------ */

/// Ordem natural: `fg-2.bin` antes de `fg-10.bin`.
fn chave_natural(nome: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut texto = String::new();
    let mut numero = String::new();
    for c in nome.chars() {
        if c.is_ascii_digit() {
            numero.push(c);
        } else {
            if !numero.is_empty() {
                out.push((std::mem::take(&mut texto), numero.parse().unwrap_or(0)));
                numero.clear();
            }
            texto.push(c.to_ascii_lowercase());
        }
    }
    out.push((texto, numero.parse().unwrap_or(0)));
    out
}

/// As partes que o instalador lê em sequência, em ordem.
///
/// OPCIONAIS FICAM DE FORA (`fg-optional-*`, `fg-selective-*`): são lidas só
/// se aquele idioma/extra for instalado, e em qualquer ordem. Saem no fim.
pub fn partes_principais(pasta: &Path) -> Vec<PathBuf> {
    let Ok(entradas) = std::fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut bins: Vec<PathBuf> = entradas
        .flatten()
        .map(|e| e.path())
        // `.bin` da FitGirl, `.doi` da DODI.
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bin") || e.eq_ignore_ascii_case("doi")))
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            !n.contains("optional") && !n.contains("selective")
        })
        .collect();
    bins.sort_by_cached_key(|p| chave_natural(&p.file_name().unwrap_or_default().to_string_lossy()));
    bins
}

/* ------------------------------------------------------------------ */
/* Quando uma parte pode sair                                         */
/* ------------------------------------------------------------------ */

/// O instalador precisa estar firme numa parte por este tempo antes de ela
/// valer como "a atual" — uma olhada rápida em todas no começo não conta.
pub const FIRME_S: f64 = 8.0;
/// E a anterior precisa estar largada há este tempo antes de sair.
pub const LARGADA_S: f64 = 10.0;

/// A decisão de quando apagar, sem tocar em disco nem em processo.
#[derive(Default)]
pub struct Consumo {
    usada: Vec<bool>,
    em_uso_desde: Vec<Option<f64>>,
    ultimo_uso: Vec<f64>,
    apagada: Vec<bool>,
}

impl Consumo {
    pub fn new(partes: usize) -> Self {
        Self {
            usada: vec![false; partes],
            em_uso_desde: vec![None; partes],
            ultimo_uso: vec![f64::NEG_INFINITY; partes],
            apagada: vec![false; partes],
        }
    }

    /// A parte em que o instalador está firme agora.
    pub fn atual(&self, agora: f64) -> Option<usize> {
        (0..self.usada.len())
            .rev()
            .find(|&i| self.em_uso_desde[i].is_some_and(|desde| agora - desde >= FIRME_S))
    }

    /// Quais partes olhar neste giro: da primeira não apagada até duas depois
    /// da atual. Perguntar por todas a cada segundo seria trabalho à toa.
    pub fn janela(&self, agora: f64) -> std::ops::Range<usize> {
        let inicio = self.apagada.iter().position(|a| !a).unwrap_or(self.usada.len());
        let fim = match self.atual(agora) {
            Some(i) => (i + 3).min(self.usada.len()),
            None => self.usada.len(),
        };
        inicio..fim.max(inicio)
    }

    /// Registra quem está em uso agora (`None`: não perguntado neste giro) e
    /// devolve as partes que podem sair.
    pub fn giro(&mut self, em_uso: &[Option<bool>], agora: f64) -> Vec<usize> {
        for (i, uso) in em_uso.iter().enumerate().take(self.usada.len()) {
            match uso {
                Some(true) => {
                    self.usada[i] = true;
                    self.ultimo_uso[i] = agora;
                    self.em_uso_desde[i].get_or_insert(agora);
                }
                Some(false) => self.em_uso_desde[i] = None,
                None => {}
            }
        }
        let Some(atual) = self.atual(agora) else {
            return Vec::new();
        };
        (0..atual)
            .filter(|&i| {
                !self.apagada[i]
                    && self.usada[i]
                    && em_uso.get(i).copied().flatten() == Some(false)
                    && agora - self.ultimo_uso[i] >= LARGADA_S
            })
            .collect()
    }

    pub fn marcar_apagada(&mut self, i: usize) {
        if let Some(a) = self.apagada.get_mut(i) {
            *a = true;
        }
    }

    pub fn apagadas(&self) -> usize {
        self.apagada.iter().filter(|a| **a).count()
    }
}

/// Algum processo está com o arquivo aberto? Pergunta ao Gerenciador de
/// Reinicialização, que não abre o arquivo. `None`: não deu para saber — e
/// "não sei" nunca vira "pode apagar".
pub fn em_uso(caminho: &Path) -> Option<bool> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows::Win32::System::RestartManager::*;
    let largo: Vec<u16> = caminho.as_os_str().encode_wide_nul();
    let mut chave = [0u16; (CCH_RM_SESSION_KEY + 1) as usize];
    let mut sessao = 0u32;
    unsafe {
        if RmStartSession(&mut sessao, 0, PWSTR(chave.as_mut_ptr())) != ERROR_SUCCESS {
            return None;
        }
        let nomes = [PCWSTR(largo.as_ptr())];
        let resposta = if RmRegisterResources(sessao, Some(&nomes), None, None) == ERROR_SUCCESS {
            let (mut preciso, mut quantos, mut motivos) = (0u32, 0u32, 0u32);
            let r = RmGetList(sessao, &mut preciso, &mut quantos, None, &mut motivos);
            if r == ERROR_MORE_DATA {
                Some(true)
            } else if r == ERROR_SUCCESS {
                Some(preciso > 0)
            } else {
                None
            }
        } else {
            None
        };
        let _ = RmEndSession(sessao);
        resposta
    }
}

trait Largo {
    fn encode_wide_nul(&self) -> Vec<u16>;
}
impl Largo for std::ffi::OsStr {
    fn encode_wide_nul(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0)).collect()
    }
}

/* ------------------------------------------------------------------ */
/* Instalar                                                           */
/* ------------------------------------------------------------------ */

/// O motivo de quando a Vitrine fecha no meio: não é falha, é pausa. Quem recebe
/// não mexe em nada, e a próxima abertura continua pelo bilhete.
pub const FECHOU: &str = "o Tungsten fechou durante a instalação";

/// O que a tela lê enquanto instala.
#[derive(Default)]
pub struct Progresso {
    /// 0 instalando, 1 instalou, 2 falhou.
    pub fase: AtomicU8,
    pub partes: AtomicU32,
    pub atual: AtomicU32,
    pub apagadas: AtomicU32,
    pub liberados: AtomicU64,
    pub arquivos: AtomicU32,
    /// Bytes já lidos dos `.doi` e o total deles. Só no caminho direto da DODI,
    /// onde o próprio descompactador conta; zero nos outros.
    pub lido: AtomicU64,
    pub total: AtomicU64,
    pub parar: AtomicBool,
}

#[derive(Clone, Debug, Default)]
pub struct Resultado {
    pub ok: bool,
    pub codigo: Option<u32>,
    /// Onde o jogo ficou, lido do log; o `/DIR` pedido quando o log não diz.
    pub pasta: Option<PathBuf>,
    pub motivo: String,
}

/// Um log novo para cada instalação. Único: um log órfão de outra sessão faria
/// a primeira leitura relatar o progresso de outra instalação.
pub fn novo_log() -> PathBuf {
    std::env::temp_dir().join(format!(
        "vitrine-instalacao-{}-{}.log",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
    ))
}

/// O próprio instalador disse que terminou? O setup do GOG instala tudo e só
/// depois morre, então o código de saída sozinho não decide.
pub fn sucesso_no_log(log: &str) -> bool {
    log.contains("Installation process succeeded")
}

/* ------------------------------------------------------------------ */
/* Depois de instalar: os extras do script                            */
/* ------------------------------------------------------------------ */

/* O JOGO JÁ ESTÁ INSTALADO E O SETUP AINDA NÃO SAIU. Depois do "Installation
 * process succeeded", o script da FitGirl roda extras com tela e ESPERA cada um:
 * o QuickSFV conferindo os arquivos (não fecha sozinho quando termina) e o
 * `dxwebsetup.exe` sem `/Q` (fica no contrato). Medido no Hollow Knight da
 * FitGirl: o setup ficaria parado para sempre atrás da janela.
 *
 * Quem diz o que está rodando é o próprio log ("-- Run entry --", com o arquivo e
 * os parâmetros). O conferidor e os redistribuíveis (DirectX, Visual C++) são
 * fechados e NADA roda no lugar, por escolha do dono: o jogo já está no disco, e o
 * Windows dele já tem o que precisa. O resto fica como está. */

/// O que fazer com um passo pós-instalação do script.
#[derive(Debug, PartialEq, Eq)]
pub enum Extra {
    /// Conferência ou redistribuível: fecha, e nada no lugar.
    Fechar,
    /// Desconhecido: fica.
    Deixar,
}

pub fn extra(arquivo: &str) -> Extra {
    let nome = arquivo.rsplit(['\\', '/']).next().unwrap_or(arquivo).to_ascii_lowercase();
    let fechar = nome.starts_with("quicksfv")
        || nome == "dxwebsetup.exe"
        || nome == "dxsetup.exe"
        || nome.starts_with("vcredist")
        || nome.starts_with("vc_redist");
    if fechar { Extra::Fechar } else { Extra::Deixar }
}

/// O último passo pós-instalação do log: (arquivo, parâmetros).
pub fn ultimo_extra(log: &str) -> Option<(String, String)> {
    let depois = &log[log.find("Installation process succeeded")?..];
    let bloco = depois.rsplit("-- Run entry --").next().filter(|_| depois.contains("-- Run entry --"))?;
    let valor = |chave: &str| {
        bloco.lines().find_map(|l| l.split_once(chave).map(|(_, v)| v.trim().to_string())).unwrap_or_default()
    };
    let arquivo = valor("Filename:");
    (!arquivo.is_empty()).then(|| (arquivo, valor("Parameters:")))
}

/// Os processos que descendem de `raiz`: (pid, nome do executável).
fn descendentes(raiz: u32) -> Vec<(u32, String)> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut todos = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(foto, &mut e).is_ok() {
            loop {
                let fim = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                todos.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..fim])));
                if Process32NextW(foto, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(foto);
    }
    let mut achados: Vec<(u32, String)> = Vec::new();
    let mut fila = vec![raiz];
    while let Some(pai) = fila.pop() {
        for (pid, ppid, nome) in &todos {
            if *ppid == pai && *pid != raiz && !achados.iter().any(|(p, _)| p == pid) {
                achados.push((*pid, nome.clone()));
                fila.push(*pid);
            }
        }
    }
    achados
}

fn encerrar(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 0);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

/// Cuida do passo pós-instalação que estiver rodando agora, uma vez por passo.
fn cuidar_dos_extras(setup_pid: u32, log: &str, tratado: &mut String) {
    let Some((arquivo, parametros)) = ultimo_extra(log) else { return };
    let chave = format!("{arquivo}|{parametros}|{}", log.matches("-- Run entry --").count());
    if *tratado == chave {
        return;
    }
    let acao = extra(&arquivo);
    if acao == Extra::Deixar {
        *tratado = chave;
        return;
    }
    let nome = Path::new(&arquivo).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let filhos: Vec<u32> = descendentes(setup_pid).into_iter().filter(|(_, n)| n.to_ascii_lowercase() == nome).map(|(p, _)| p).collect();
    if filhos.is_empty() {
        // Ainda não abriu: a próxima volta pega.
        return;
    }
    for pid in descendentes(setup_pid).into_iter().filter(|(p, _)| filhos.contains(p) || descendentes(filhos[0]).iter().any(|(d, _)| d == p)).map(|(p, _)| p) {
        encerrar(pid);
    }
    for pid in &filhos {
        encerrar(*pid);
    }
    *tratado = chave;
}

/// Instala em silêncio e acompanha até o fim. BLOQUEIA: roda numa thread.
///
/// `apagar_partes`: apaga cada `.bin` assim que o instalador o larga.
pub fn instalar(setup: &Path, destino: &Path, log: &Path, apagar_partes: bool, progresso: &Arc<Progresso>) -> Resultado {
    let familia = familia(setup);
    let pasta_repack = setup.parent().unwrap_or(Path::new(".")).to_path_buf();
    /* FAMÍLIA DESCONHECIDA ABRE NORMAL: chutar argumento pode instalar no lugar
     * errado. Sem saber o que ela lê nem para onde vai, nada é apagado — e sem
     * pasta conhecida, o repack fica. */
    let Some((programa, args)) = argumentos(familia, setup, destino, log) else {
        let Some(processo) = abrir(setup, "", &pasta_repack) else {
            return Resultado { motivo: "o Windows não abriu o instalador (permissão recusada?)".into(), ..Default::default() };
        };
        let codigo = loop {
            if let Some(codigo) = processo.esperar(1000) {
                break codigo;
            }
        };
        let ok = matches!(codigo, 0 | 3010 | 1641);
        progresso.fase.store(if ok { 1 } else { 2 }, Ordering::Release);
        return Resultado {
            ok,
            codigo: Some(codigo),
            pasta: None,
            motivo: format!("o instalador saiu com o código {codigo}"),
        };
    };
    let _ = std::fs::create_dir_all(destino);
    let partes = partes_principais(&pasta_repack);
    let tamanhos: Vec<u64> = partes.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).collect();
    progresso.partes.store(partes.len() as u32, Ordering::Relaxed);

    let Some((mut codigo, mut consumidas)) = executar(&programa, &args, &pasta_repack, log, &partes, &tamanhos, apagar_partes, progresso) else {
        return Resultado { motivo: "o Windows não abriu o instalador (permissão recusada?)".into(), ..Default::default() };
    };
    let mut log = log.to_path_buf();
    let mut texto = std::fs::read_to_string(&log).unwrap_or_default();

    /* SEGUNDA TENTATIVA, SEM OS COMPONENTES DE DOWNLOAD. Repacks da FitGirl
     * marcam por padrão componentes que o setup BAIXA da internet (Visual C++,
     * .NET) numa página do assistente; em silêncio a página não existe, o
     * arquivo não chega à pasta temporária e o Inno aborta na hora (medido no
     * 9 Monkeys of Shaolin: "vc_redist.x86.exe does not exist", 11 ms depois de
     * começar). Os componentes vêm do `/SAVEINF`, gravado antes da cópia; sai só
     * o que é redistribuível do sistema — o mesmo que a Vitrine já não roda depois
     * de instalar. Só tenta de novo se nenhuma parte do repack foi apagada. */
    let ok_primeira = matches!(codigo, Some(0) | Some(3010) | Some(1641)) || sucesso_no_log(&texto);
    if !ok_primeira && codigo.is_some() && consumidas == 0 && familia == Familia::Inno && faltou_arquivo_temporario(&texto) {
        let inf = std::fs::read_to_string(log.with_extension("inf")).unwrap_or_default();
        if let Some(manter) = componentes_do_inf(&inf).and_then(|todos| sem_extras_de_sistema(&todos)) {
            let segundo = log.with_file_name(format!("{}-sem-extras.log", log.file_stem().unwrap_or_default().to_string_lossy()));
            if let Some((programa, args)) = argumentos(familia, setup, destino, &segundo) {
                let args = format!("{args} /COMPONENTS=\"{}\"", manter.join(","));
                progresso.fase.store(0, Ordering::Release);
                if let Some((c, a)) = executar(&programa, &args, &pasta_repack, &segundo, &partes, &tamanhos, apagar_partes, progresso) {
                    codigo = c;
                    consumidas = a;
                    log = segundo;
                    texto = std::fs::read_to_string(&log).unwrap_or_default();
                }
            }
        }
    }
    let _ = consumidas;

    let ok = matches!(codigo, Some(0) | Some(3010) | Some(1641)) || sucesso_no_log(&texto);
    let pasta = pasta_do_log(&texto).or_else(|| destino.is_dir().then(|| destino.to_path_buf()));
    progresso.fase.store(if ok { 1 } else { 2 }, Ordering::Release);
    // O log fica quando deu errado: é o único rastro de onde o instalador parou.
    if ok {
        let _ = std::fs::remove_file(&log);
        let _ = std::fs::remove_file(log.with_extension("inf"));
    }
    Resultado {
        ok,
        codigo,
        pasta,
        motivo: if ok {
            String::new()
        } else if codigo.is_none() {
            FECHOU.into()
        } else if faltou_arquivo_temporario(&texto) {
            format!("o instalador precisava baixar um componente e não conseguiu em modo silencioso (log em {})", log.display())
        } else {
            format!("o instalador saiu com o código {} (log em {})", codigo.unwrap_or(0), log.display())
        },
    }
}

/// Roda o instalador e vigia as partes até ele sair. `None` se não abriu;
/// senão (código de saída, ou `None` se a Vitrine parou de vigiar; partes apagadas).
#[allow(clippy::too_many_arguments)]
fn executar(programa: &Path, args: &str, pasta_repack: &Path, log: &Path, partes: &[PathBuf], tamanhos: &[u64],
    apagar_partes: bool, progresso: &Arc<Progresso>) -> Option<(Option<u32>, usize)> {
    let processo = abrir(programa, args, pasta_repack)?;

    let inicio = std::time::Instant::now();
    let mut consumo = Consumo::new(partes.len());
    let setup_pid = unsafe { windows::Win32::System::Threading::GetProcessId(processo.0) };
    let mut extra_tratado = String::new();
    let codigo = loop {
        if let Some(codigo) = processo.esperar(1000) {
            break Some(codigo);
        }
        if progresso.parar.load(Ordering::Acquire) {
            // A Vitrine fechando NÃO derruba a instalação: o instalador segue
            // sozinho. Só o vigia para — e então para de apagar.
            break None;
        }
        let agora = inicio.elapsed().as_secs_f64();
        if apagar_partes && !partes.is_empty() {
            let janela = consumo.janela(agora);
            let mut uso = vec![None; partes.len()];
            for i in janela {
                uso[i] = em_uso(&partes[i]);
            }
            for i in consumo.giro(&uso, agora) {
                if std::fs::remove_file(&partes[i]).is_ok() {
                    consumo.marcar_apagada(i);
                    progresso.liberados.fetch_add(tamanhos[i], Ordering::Relaxed);
                }
            }
            progresso.apagadas.store(consumo.apagadas() as u32, Ordering::Relaxed);
            if let Some(i) = consumo.atual(agora) {
                progresso.atual.store(i as u32 + 1, Ordering::Relaxed);
            }
        }
        if let Ok(texto) = std::fs::read_to_string(log) {
            progresso.arquivos.store(texto.matches("Successfully installed the file").count() as u32, Ordering::Relaxed);
            if sucesso_no_log(&texto) {
                cuidar_dos_extras(setup_pid, &texto, &mut extra_tratado);
            }
        }
    };
    Some((codigo, consumo.apagadas()))
}

/// O setup abortou porque um arquivo da pasta temporária dele (`is-XXXX.tmp`)
/// não existia: o sintoma de um componente que seria baixado numa página do
/// assistente que o modo silencioso pula.
pub fn faltou_arquivo_temporario(log: &str) -> bool {
    log.contains("User canceled the installation process")
        && log.lines().any(|l| l.contains("does not exist") && l.contains("\\is-") && l.contains(".tmp\\"))
}

/// A linha `Components=` do INF do `/SAVEINF`.
pub fn componentes_do_inf(inf: &str) -> Option<Vec<String>> {
    let linha = inf.lines().find_map(|l| l.trim().strip_prefix("Components="))?;
    let todos: Vec<String> = linha.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    (!todos.is_empty()).then_some(todos)
}

/// Componente que é redistribuível do sistema (Visual C++, DirectX, .NET,
/// PhysX, XNA, OpenAL, pré-requisitos da Unreal), pelo nome.
pub fn extra_de_sistema(nome: &str) -> bool {
    let nome = nome.to_ascii_lowercase();
    nome.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).any(|t| {
        let digitos = |resto: &str| !resto.is_empty() && resto.chars().all(|c| c.is_ascii_digit());
        matches!(t, "vc" | "vcredist" | "vcrt" | "msvc" | "redist" | "redists" | "redistributable" | "directx" | "dx"
            | "dotnet" | "netfx" | "physx" | "xna" | "openal" | "prereq" | "prereqs" | "ue4prereq" | "ue5prereq")
            || t.starts_with("vcredist") || t.starts_with("directx") || t.starts_with("dotnet") || t.starts_with("physx")
            || t.strip_prefix("dx").is_some_and(digitos) || t.strip_prefix("net").is_some_and(digitos)
            || t.strip_prefix("vc").is_some_and(digitos)
    })
}

/// Os componentes sem os extras de sistema; `None` se não sobra nada ou se nada sai.
pub fn sem_extras_de_sistema(todos: &[String]) -> Option<Vec<String>> {
    let manter: Vec<String> = todos.iter().filter(|c| !extra_de_sistema(c)).cloned().collect();
    (!manter.is_empty() && manter.len() < todos.len()).then_some(manter)
}

/// O processo do instalador. `ShellExecuteEx`, e não `CreateProcess`: repack
/// pede administrador no manifesto, e só o shell sabe pedir a elevação.
struct Processo(windows::Win32::Foundation::HANDLE);

impl Processo {
    fn matar(&self) {
        unsafe {
            let _ = windows::Win32::System::Threading::TerminateProcess(self.0, 1);
        }
    }
    fn esperar(&self, ms: u32) -> Option<u32> {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        unsafe {
            if WaitForSingleObject(self.0, ms) != WAIT_OBJECT_0 {
                return None;
            }
            let mut codigo = 0u32;
            GetExitCodeProcess(self.0, &mut codigo).ok()?;
            Some(codigo)
        }
    }
}

impl Drop for Processo {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn abrir(setup: &Path, args: &str, pasta: &Path) -> Option<Processo> {
    abrir_como(setup, args, pasta, "open", true)
}

/// `runas` pede a elevação (o aviso do UAC, onde o Windows mostra um).
fn abrir_como(setup: &Path, args: &str, pasta: &Path, verbo: &str, visivel: bool) -> Option<Processo> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    let arquivo = setup.as_os_str().encode_wide_nul();
    let parametros = std::ffi::OsStr::new(args).encode_wide_nul();
    let diretorio = pasta.as_os_str().encode_wide_nul();
    let verbo = std::ffi::OsStr::new(verbo).encode_wide_nul();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verbo.as_ptr()),
        lpFile: PCWSTR(arquivo.as_ptr()),
        lpParameters: PCWSTR(parametros.as_ptr()),
        // O diretório de trabalho é a pasta do instalador: SFX sem destino
        // extrai no diretório de trabalho, que poderia ser qualquer lugar.
        lpDirectory: PCWSTR(diretorio.as_ptr()),
        nShow: if visivel { SW_SHOWNORMAL.0 } else { SW_HIDE.0 },
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).ok()?;
    }
    (!info.hProcess.is_invalid()).then_some(Processo(info.hProcess))
}

/* ------------------------------------------------------------------ */
/* Onde o jogo ficou                                                  */
/* ------------------------------------------------------------------ */

/// A pasta do jogo pelo log do Inno: `Directory for uninstall files:`.
pub fn pasta_do_log(log: &str) -> Option<PathBuf> {
    let linha = log.lines().find_map(|l| l.split_once("Directory for uninstall files:").map(|(_, d)| d.trim()))?;
    let pasta = PathBuf::from(linha);
    (pasta.is_dir() && pasta.parent().is_some() && !de_sistema(&pasta)).then_some(pasta)
}

fn de_sistema(p: &Path) -> bool {
    let p = p.to_string_lossy().to_ascii_lowercase();
    [std::env::temp_dir(), PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())),
        PathBuf::from(std::env::var_os("PROGRAMDATA").unwrap_or_default()),
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())]
        .iter()
        .map(|r| r.to_string_lossy().to_ascii_lowercase())
        .any(|r| !r.is_empty() && p.starts_with(&r))
}

const PASTAS_REDIST: [&str; 14] = ["_commonredist", "commonredist", "steamworks shared", "redist", "redists", "_redist",
    "directx", "dotnet", "dotnetfx", "vcredist", "openal", "physx", "prerequisites", "prereq"];
const EXE_REDIST: [&str; 11] = ["vcredist", "vc_redist", "dotnetfx", "dxsetup", "dxwebsetup", "directx", "oalinst",
    "xnafx", "physx", "ue4prereqsetup", "uninstall"];
const EXE_AUXILIAR: [&str; 10] = ["quicksfv.exe", "unitycrashhandler32.exe", "unitycrashhandler64.exe", "crashreportclient.exe",
    "crashpad_handler.exe", "unrealcefsubprocess.exe", "epicwebhelper.exe", "dotnet.exe", "javaw.exe", "java.exe"];
/// Pastas que nunca têm o jogo: anti-cheat (o crack roda o jogo sem ele), os cracks
/// alternativos que a FitGirl deixa ao lado (`NoDVD`) e as ferramentas do motor.
const PASTAS_NAO_JOGO: [&str; 7] = ["easyanticheat", "battleye", "nodvd", "crack", "cracks", "thirdparty", "__installer"];
/// Começos de nome de executável que não são o jogo.
const EXE_NAO_JOGO: [&str; 9] = ["easyanticheat", "eac_", "battleye", "beservice", "be_service", "language selector",
    "languageselector", "language changer", "start_protected_game"];

/// O nome (em minúsculas) é de um executável que com certeza não é o jogo.
pub fn nao_e_o_jogo(nome: &str) -> bool {
    recusado(nome) || nome.starts_with("setup") || nome.starts_with("install")
        || EXE_AUXILIAR.contains(&nome) || EXE_REDIST.iter().any(|r| nome.starts_with(r))
        || EXE_NAO_JOGO.iter().any(|r| nome.starts_with(r))
}

/// O executável do jogo numa pasta instalada.
///
/// O DA UNREAL GANHA (`*-Win64-Shipping.exe`): é o jogo, e o lançador da raiz só o abre.
/// Depois, o MAIOR: o jogo pesa mais que o lançador de configurações ao lado. A regra
/// antiga era "o mais raso primeiro", e com ela o Dragon Ball FighterZ abria o
/// instalador do EasyAntiCheat (0,8 MB, uma pasta abaixo) no lugar do jogo (178 MB, três).
pub fn executavel(pasta: &Path) -> Option<PathBuf> {
    let mut melhor: Option<(bool, u64, std::cmp::Reverse<usize>, PathBuf)> = None;
    let mut pilha = vec![(pasta.to_path_buf(), 0usize)];
    while let Some((dir, nivel)) = pilha.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for entrada in entradas.flatten() {
            let p = entrada.path();
            let nome = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if p.is_dir() {
                if nivel < 4 && !PASTAS_REDIST.contains(&nome.as_str()) && !PASTAS_NAO_JOGO.contains(&nome.as_str()) {
                    pilha.push((p, nivel + 1));
                }
                continue;
            }
            if !nome.ends_with(".exe") || nao_e_o_jogo(&nome) {
                continue;
            }
            let unreal = nome.ends_with("-shipping.exe");
            let bytes = entrada.metadata().map(|m| m.len()).unwrap_or(0);
            let chave = (unreal, bytes, std::cmp::Reverse(nivel));
            if melhor.as_ref().is_none_or(|(u, b, n, _)| chave > (*u, *b, *n)) {
                melhor = Some((unreal, bytes, std::cmp::Reverse(nivel), p));
            }
        }
    }
    melhor.map(|(_, _, _, p)| p)
}

/* ------------------------------------------------------------------ */
/* Apagar o que foi baixado                                           */
/* ------------------------------------------------------------------ */

/// `filho` está dentro de `pai` (ou é ele)? Por componentes, para que
/// `Jogos\Hades` não pareça conter `Jogos\Hades2`.
pub fn dentro(pai: &Path, filho: &Path) -> bool {
    let a: Vec<String> = pai.components().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).collect();
    let b: Vec<String> = filho.components().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).collect();
    b.len() >= a.len() && a == b[..a.len()]
}

/// Por que NÃO apagar a pasta baixada, ou `None` quando pode. Na dúvida, não.
pub fn recusa_apagar(baixado: &Path, raiz: &Path, instalado: Option<&Path>) -> Option<&'static str> {
    let Some(instalado) = instalado else {
        return Some("não sei em que pasta o jogo foi instalado");
    };
    if dentro(baixado, instalado) {
        return Some("o jogo foi instalado dentro da própria pasta baixada");
    }
    if dentro(baixado, raiz) {
        return Some("a pasta baixada contém a raiz de downloads");
    }
    if !dentro(raiz, baixado) {
        return Some("a pasta baixada não está dentro da pasta de downloads do Tungsten");
    }
    if !baixado.exists() {
        return Some("a pasta já não existe");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("vitrine-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn fitgirl_vai_pelo_caminho_direto_e_deixa_os_bonus() {
        let pasta = pasta_de_teste("fitgirl");
        let arc = |nome: &str| std::fs::write(pasta.join(nome), b"ArC\x01resto").unwrap();
        std::fs::write(pasta.join("setup.exe"), b"MZ").unwrap();
        for nome in ["fg-10.bin", "fg-02.bin", "fg-01.bin", "fg-selective-english.bin", "fg-optional-bonus.bin"] { arc(nome); }
        let setup = pasta.join("setup.exe");
        let nomes: Vec<String> = arquivos_fitgirl(&setup).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(nomes, ["fg-01.bin", "fg-02.bin", "fg-10.bin", "fg-selective-english.bin"], "ordem natural, escolhidos depois, bônus fora");
        assert!(e_fitgirl(&setup) && e_direto(&setup) && !e_dodi(&setup));
        let opcionais: Vec<String> = opcionais_diretos(&setup).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(opcionais, ["fg-optional-bonus.bin"]);
        // Uma parte que não é FreeArc: o caminho direto não sabe, vale o setup.
        std::fs::write(pasta.join("fg-03.bin"), b"Rar!").unwrap();
        assert!(!e_fitgirl(&setup));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn constantes_do_inno_nos_ini_viram_a_pasta_de_trabalho() {
        let pasta = pasta_de_teste("cls-ini");
        std::fs::write(pasta.join("CLS.ini"), concat!("[Srep]\n", "TempPath={app}\n", "[x]\n", "ldmfTempPath={tmp}\n")).unwrap();
        std::fs::write(pasta.join("arc.ini"), "sem constante").unwrap();
        let trabalho = Path::new(r"C:\T\w");
        expandir_constantes(&pasta, trabalho);
        let texto = std::fs::read_to_string(pasta.join("CLS.ini")).unwrap_or_default();
        assert!(texto.contains(r"TempPath=C:\T\w") && texto.contains(r"ldmfTempPath=C:\T\w") && !texto.contains("{app}"));
        assert_eq!(std::fs::read_to_string(pasta.join("arc.ini")).unwrap(), "sem constante");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn download_que_o_silencio_pulou_e_os_componentes_de_sistema() {
        // O log real do 9 Monkeys of Shaolin (FitGirl), trecho do aborto.
        let log = concat!(
            "2026-11-07 04:14:48.284   Defaulting to Abort for suppressed message box (Abort/Retry/Ignore):\n",
            "                          The source file \"C:\\Users\\admin\\AppData\\Local\\Temp\\is-GGIB8.tmp\\vc_redist.x86.exe\" does not exist.\n",
            "2026-11-07 04:14:48.284   User canceled the installation process.\n");
        assert!(faltou_arquivo_temporario(log));
        assert!(!faltou_arquivo_temporario("Installation process succeeded"));
        let todos = componentes_do_inf("[Setup]\nLang=en\nComponents=text,directx,vc_2019_x86,vc_2019_x64,dotnet471\n").unwrap();
        assert_eq!(sem_extras_de_sistema(&todos).unwrap(), ["text"]);
        for nome in ["vcredist2015", "dx9", "net48", "physx", "ue4prereq", "redist\\vc"] { assert!(extra_de_sistema(nome), "{nome}"); }
        for nome in ["text", "english", "bonus", "hd_textures", "dlc_voices", "vcomic"] { assert!(!extra_de_sistema(nome), "{nome}"); }
        assert!(sem_extras_de_sistema(&["text".to_string()]).is_none(), "nada a tirar: sem segunda tentativa");
    }

    /// O Dragon Ball FighterZ da FitGirl, na forma: o jogo três pastas abaixo, o
    /// instalador do anti-cheat uma abaixo e um crack alternativo em `NoDVD`.
    #[test]
    fn o_executavel_e_o_jogo_e_nao_o_anti_cheat() {
        let dir = std::env::temp_dir().join(format!("vitrine-exe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let arquivo = |rel: &str, bytes: usize| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0u8; bytes]).unwrap();
        };
        arquivo("EasyAntiCheat/EasyAntiCheat_Setup.exe", 800);
        arquivo("NoDVD/Steamworks Fix/RED/Binaries/Win64/RED-Win64-Shipping.exe", 9000);
        arquivo("RED/Binaries/Win64/RED-Win64-Shipping.exe", 9000);
        arquivo("Engine/Binaries/ThirdParty/Steamworks/Steamv141/Win64/Language Selector.exe", 20000);
        arquivo("unins000.exe", 30000);
        let exe = executavel(&dir).unwrap();
        assert!(exe.ends_with("RED/Binaries/Win64/RED-Win64-Shipping.exe"), "{exe:?}");
        assert!(!exe.to_string_lossy().contains("NoDVD"));
        // Sem Unreal: o maior, mesmo mais fundo que um lançador pequeno na raiz.
        let _ = std::fs::remove_dir_all(&dir);
        arquivo("Launcher.exe", 500);
        arquivo("bin/x64/Game.exe", 7000);
        assert!(executavel(&dir).unwrap().ends_with("bin/x64/Game.exe"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn partes_em_ordem_natural_sem_opcionais() {
        let dir = std::env::temp_dir().join("vitrine-instalador-partes");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["fg-10.bin", "fg-2.bin", "fg-01.bin", "fg-optional-bonus.bin", "fg-selective-english.bin", "setup.exe"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let nomes: Vec<String> = partes_principais(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into()).collect();
        assert_eq!(nomes, ["fg-01.bin", "fg-2.bin", "fg-10.bin"]);
    }

    /// Um repack da DODI de verdade, pelo caminho direto, numa pasta temporária e
    /// sem apagar nada. `VITRINE_DODI_SETUP` aponta para o `Setup.exe` dele.
    #[test]
    #[ignore = "VITRINE_DODI_SETUP aponta para o Setup.exe de um repack da DODI"]
    fn dodi_real_pelo_caminho_direto() {
        let setup = PathBuf::from(std::env::var("VITRINE_DODI_SETUP").unwrap());
        assert!(direto_disponivel(), "innoextract e unarc_host em media/");
        let destino = std::env::temp_dir().join(format!("vitrine-dodi-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&destino);
        let progresso = Arc::new(Progresso::default());
        let r = instalar_direto(&setup, &destino, false, &progresso);
        let exe = executavel(&destino);
        println!("{r:?} | exe {exe:?} | {} de {} bytes | {} arquivos", progresso.lido.load(Ordering::Relaxed), progresso.total.load(Ordering::Relaxed), progresso.arquivos.load(Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(&destino);
        assert!(r.ok, "{}", r.motivo);
        assert!(exe.is_some(), "o jogo instalado tem executável");
        assert_eq!(progresso.lido.load(Ordering::Relaxed), progresso.total.load(Ordering::Relaxed));
        assert!(!arquivos_dodi(&setup).is_empty(), "sem apagar_partes, nada sai");
    }

    /// A procedência abre e bate com o binário. Um BOM no JSON já fez a Vitrine
    /// achar que o componente não era confiável e não instalar nada.
    #[test]
    fn componentes_da_dodi_batem_com_a_procedencia() {
        use sha2::{Digest, Sha256};
        for (pasta, nome, texto) in [
            ("innoextract", "innoextract.exe", include_str!("../vendor/innoextract/provenance.json")),
            ("unarc-host", "unarc_host.exe", include_str!("../vendor/unarc-host/provenance.json")),
        ] {
            let esperado: serde_json::Value = serde_json::from_str(texto).unwrap_or_else(|e| panic!("{pasta}: {e}"));
            let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor").join(pasta).join(nome)).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), esperado["files"][nome]["sha256"].as_str().unwrap(), "{nome}");
        }
    }

    /// O CENÁRIO DO HATCHZIP: disco com pouco mais que o espaço do jogo final, e o
    /// repack apagado enquanto instala. `VITRINE_DODI_SETUP` aponta para o
    /// `Setup.exe` de um repack que PODE SER APAGADO, `VITRINE_DODI_DESTINO` para a
    /// pasta do jogo no mesmo disco. Imprime o menor espaço livre visto.
    #[test]
    #[ignore = "VITRINE_DODI_SETUP e VITRINE_DODI_DESTINO; apaga o repack"]
    fn dodi_real_com_o_disco_cheio() {
        let setup = PathBuf::from(std::env::var("VITRINE_DODI_SETUP").unwrap());
        let destino = PathBuf::from(std::env::var("VITRINE_DODI_DESTINO").unwrap());
        let livre = || crate::download::livre_no_volume(&setup.parent().unwrap().to_path_buf()).unwrap_or(0);
        let inicio = livre();
        let menor = Arc::new(AtomicU64::new(inicio));
        let fim = Arc::new(AtomicBool::new(false));
        let vigia = {
            let (menor, fim, setup) = (menor.clone(), fim.clone(), setup.clone());
            std::thread::spawn(move || {
                while !fim.load(Ordering::Relaxed) {
                    let agora = crate::download::livre_no_volume(&setup.parent().unwrap().to_path_buf()).unwrap_or(0);
                    menor.fetch_min(agora, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            })
        };
        let progresso = Arc::new(Progresso::default());
        let r = instalar_direto(&setup, &destino, true, &progresso);
        fim.store(true, Ordering::Relaxed);
        let _ = vigia.join();
        println!(
            "{r:?}\nlivre no inicio {} MB, menor {} MB, no fim {} MB | liberados durante {} MB | arquivos {}",
            inicio >> 20,
            menor.load(Ordering::Relaxed) >> 20,
            livre() >> 20,
            progresso.liberados.load(Ordering::Relaxed) >> 20,
            progresso.arquivos.load(Ordering::Relaxed)
        );
        assert!(r.ok, "{}", r.motivo);
        assert!(executavel(&destino).is_some());
        assert!(arquivos_diretos(&setup).is_empty(), "as partes do repack saem");
    }

    /// O log de verdade do Hollow Knight da FitGirl, no trecho que importa.
    #[test]
    fn extras_depois_de_instalar_saem_da_frente() {
        let log = "x Dest filename: C:\\J\\_Redist\\QuickSFV.EXE\n\
            2026 Installation process succeeded.\n\
            2026   -- Run entry --\n2026   Run as: Original user\n2026   Type: Exec\n\
            2026   Filename: C:\\J\\_Redist\\QuickSFV.exe\n2026   Parameters: fitgirl.md5\n";
        assert_eq!(ultimo_extra(log), Some(("C:\\J\\_Redist\\QuickSFV.exe".into(), "fitgirl.md5".into())));
        let depois = format!("{log}2026   -- Run entry --\n2026   Filename: C:\\J\\_Redist\\dxwebsetup.exe\n");
        assert_eq!(ultimo_extra(&depois), Some(("C:\\J\\_Redist\\dxwebsetup.exe".into(), String::new())));
        assert_eq!(ultimo_extra("2026   -- Run entry --\nFilename: antes.exe\nInstallation process succeeded."), None, "antes do sucesso não conta");
        // Nenhum redistribuível roda: nem com tela, nem em silêncio.
        for arquivo in ["C:\\J\\_Redist\\QuickSFV.exe", "C:\\J\\dxwebsetup.exe", "C:\\J\\DXSETUP.exe", "C:\\J\\VC_redist.x64.exe", "C:\\J\\vcredist_x86.exe"] {
            assert_eq!(extra(arquivo), Extra::Fechar, "{arquivo}");
        }
        assert_eq!(extra("C:\\J\\Jogo.exe"), Extra::Deixar);
    }

    #[test]
    fn libera_so_o_que_ficou_para_tras_da_margem() {
        const MB: u64 = 1 << 20;
        assert_eq!(proxima_liberacao(20 * MB, 0), None, "dentro da margem nada sai");
        assert_eq!(proxima_liberacao(40 * MB, 0), None, "menos de um passo além da margem");
        assert_eq!(proxima_liberacao(50 * MB, 0), Some(18 * MB));
        assert_eq!(proxima_liberacao(50 * MB + 12345, 0), Some(18 * MB), "sempre em MB inteiros");
        assert_eq!(proxima_liberacao(60 * MB, 18 * MB), None, "ainda não andou um passo");
        assert_eq!(proxima_liberacao(70 * MB, 18 * MB), Some(38 * MB));
    }

    /// O NTFS devolve o começo e o resto continua legível, com o arquivo aberto por
    /// outro processo, como o descompactador estaria.
    #[test]
    fn arquivo_esparso_devolve_o_comeco_e_o_resto_fica() {
        use std::io::{Read, Seek, SeekFrom, Write};
        let caminho = std::env::temp_dir().join(format!("vitrine-esparso-{}.doi", std::process::id()));
        let mut f = std::fs::File::create(&caminho).unwrap();
        for i in 0..8u8 {
            f.write_all(&vec![i + 1; 1 << 20]).unwrap();
        }
        drop(f);
        assert!(tornar_esparso(&caminho));
        let mut leitor = std::fs::File::open(&caminho).unwrap();
        assert!(liberar_ate(&caminho, 4 << 20));
        let mut byte = [0u8; 1];
        leitor.seek(SeekFrom::Start((4 << 20) + 10)).unwrap();
        leitor.read_exact(&mut byte).unwrap();
        assert_eq!(byte[0], 5, "o que não foi liberado continua igual");
        leitor.seek(SeekFrom::Start(10)).unwrap();
        leitor.read_exact(&mut byte).unwrap();
        assert_eq!(byte[0], 0, "o começo foi devolvido");
        assert_eq!(std::fs::metadata(&caminho).unwrap().len(), 8 << 20, "o tamanho não muda");
        drop(leitor);
        let _ = std::fs::remove_file(&caminho);
    }

    #[test]
    fn partes_da_dodi_tambem_contam() {
        let dir = std::env::temp_dir().join(format!("vitrine-dodi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["data2.doi", "data1.doi", "OST.doi", "Setup.exe"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let nomes: Vec<String> = partes_principais(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        let dodi = e_dodi(&dir.join("Setup.exe"));
        let dados: Vec<String> = arquivos_dodi(&dir.join("Setup.exe")).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(dados, ["data1.doi", "data2.doi"], "a trilha sonora é opcional");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(nomes, ["data1.doi", "data2.doi", "OST.doi"]);
        assert!(dodi, "data*.doi ao lado do Setup.exe e repack da DODI");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn runtime_emprestado_so_quando_falta() {
        let dir = std::env::temp_dir().join(format!("vitrine-runtime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (ferramentas, sistema) = (dir.join("tmp"), dir.join("System32"));
        std::fs::create_dir_all(&ferramentas).unwrap();
        std::fs::create_dir_all(&sistema).unwrap();
        std::fs::write(sistema.join("msvcr120_clr0400.dll"), b"clr120").unwrap();
        std::fs::write(sistema.join("msvcr100_clr0400.dll"), b"clr100").unwrap();
        // O sistema tem o 100 de verdade: esse não é emprestado.
        std::fs::write(sistema.join("msvcr100.dll"), b"de verdade").unwrap();
        emprestar_runtime(&ferramentas, &sistema);
        let emprestado = std::fs::read(ferramentas.join("msvcr120.dll")).ok();
        let sobrou = ferramentas.join("msvcr100.dll").exists();
        // O repack que traz o seu fica com o seu.
        std::fs::write(ferramentas.join("msvcr120.dll"), b"do repack").unwrap();
        emprestar_runtime(&ferramentas, &sistema);
        let do_repack = std::fs::read(ferramentas.join("msvcr120.dll")).ok();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(emprestado.as_deref(), Some(&b"clr120"[..]));
        assert!(!sobrou);
        assert_eq!(do_repack.as_deref(), Some(&b"do repack"[..]));
    }

    #[test]
    fn dodi_antiga_com_partes_dd() {
        let dir = std::env::temp_dir().join(format!("vitrine-dodi-dd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let setup = dir.join("Setup.exe");
        std::fs::write(&setup, b"x").unwrap();
        // `.dd` sem a assinatura do FreeArc é um arquivo qualquer.
        std::fs::write(dir.join("data1.dd"), b"imagem de disco").unwrap();
        assert!(!e_dodi(&setup));
        for n in ["data2.dd", "data1.dd"] {
            std::fs::write(dir.join(n), b"ArC\x01\0\0\x06\x07").unwrap();
        }
        let dados: Vec<String> = arquivos_dodi(&setup).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        let direto = e_direto(&setup);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(dados, ["data1.dd", "data2.dd"]);
        assert!(direto, "vai pelo caminho direto, o que mostra a porcentagem");
    }

    fn uso(n: usize, abertos: &[usize]) -> Vec<Option<bool>> {
        (0..n).map(|i| Some(abertos.contains(&i))).collect()
    }

    /// Leitura em sequência: a parte 0 só sai quando a 1 está firme e a 0 foi
    /// largada há tempo.
    #[test]
    fn apaga_so_o_que_ficou_para_tras() {
        let mut c = Consumo::new(4);
        let mut t = 0.0;
        while t < 30.0 {
            assert!(c.giro(&uso(4, &[0]), t).is_empty(), "lendo a primeira: nada sai");
            t += 1.0;
        }
        // Passa para a parte 1. Antes de ela ficar firme e da 0 esfriar, nada.
        let mut saiu = Vec::new();
        while saiu.is_empty() {
            saiu = c.giro(&uso(4, &[1]), t);
            if saiu.is_empty() {
                assert!(t - 30.0 < LARGADA_S.max(FIRME_S) + 0.5, "demorou demais para liberar");
            }
            t += 1.0;
        }
        assert_eq!(saiu, [0]);
        assert!(t - 30.0 >= LARGADA_S, "a 0 ficou largada pelo tempo minimo");
    }

    /// Uma olhada rápida em todas no começo (verificação) não apaga nada.
    #[test]
    fn olhada_rapida_nao_conta() {
        let mut c = Consumo::new(5);
        for t in 0..5 {
            let aberto = [t as usize];
            assert!(c.giro(&uso(5, &aberto), t as f64).is_empty());
        }
        for t in 5..20 {
            assert!(c.giro(&uso(5, &[]), t as f64).is_empty(), "sem parte firme, nada sai");
        }
        assert!(c.atual(20.0).is_none());
    }

    /// Não saber (consulta falhou) nunca vira "pode apagar".
    #[test]
    fn nao_sei_nao_apaga() {
        let mut c = Consumo::new(2);
        for t in 0..20 {
            c.giro(&uso(2, &[0]), t as f64);
        }
        for t in 20..60 {
            let r = c.giro(&[None, Some(true)], t as f64);
            assert!(r.is_empty(), "a 0 nao foi confirmada como largada");
        }
    }

    #[test]
    fn travas_de_apagar() {
        let raiz = Path::new("D:\\Vitrine\\Jogos");
        let baixado = Path::new("D:\\Vitrine\\Jogos\\Hades [3f2a91c4]");
        assert_eq!(recusa_apagar(baixado, raiz, None), Some("não sei em que pasta o jogo foi instalado"));
        assert_eq!(recusa_apagar(baixado, raiz, Some(Path::new("D:\\Vitrine\\Jogos\\Hades [3f2a91c4]\\Jogo"))),
            Some("o jogo foi instalado dentro da própria pasta baixada"));
        assert_eq!(recusa_apagar(raiz, raiz, Some(Path::new("D:\\Games\\Hades"))),
            Some("a pasta baixada contém a raiz de downloads"));
        assert!(!dentro(Path::new("D:\\Jogos\\Hades"), Path::new("D:\\Jogos\\Hades2")));
        assert_eq!(recusa_apagar(Path::new("C:\\Windows"), raiz, Some(Path::new("D:\\Games\\X"))),
            Some("a pasta baixada não está dentro da pasta de downloads do Tungsten"));
    }

    #[test]
    fn nunca_roda_desinstalador() {
        for n in ["unins000", "Uninstall", "uninstall_game", "remove", "cleanup"] {
            assert!(recusado(n), "{n}");
        }
        assert!(!recusado("setup"));
    }

    #[test]
    fn argumentos_do_inno_e_do_nsis() {
        let setup = Path::new("D:\\R\\setup.exe");
        let (programa, a) = argumentos(Familia::Inno, setup, Path::new("D:\\Jogos\\Hades II"), Path::new("C:\\T\\l.log")).unwrap();
        assert_eq!(programa, setup);
        assert!(a.contains("/VERYSILENT") && a.contains("/DIR=\"D:\\Jogos\\Hades II\"") && a.contains("/LOG=\"C:\\T\\l.log\""));
        let (_, n) = argumentos(Familia::Nsis, setup, Path::new("D:\\Jogos\\Hades II"), Path::new("x")).unwrap();
        assert!(n.ends_with("/D=D:\\Jogos\\Hades II"), "NSIS: /D= por ultimo e sem aspas");
        let (msi, m) = argumentos(Familia::Msi, Path::new("D:\\R\\j.msi"), Path::new("D:\\J"), Path::new("x")).unwrap();
        assert_eq!(msi, Path::new("msiexec.exe"));
        assert!(m.contains("/i \"D:\\R\\j.msi\"") && m.contains("/qn"));
        assert!(argumentos(Familia::Desconhecida, setup, Path::new("a"), Path::new("b")).is_none());
    }

    #[test]
    fn pasta_lida_do_log() {
        let dir = std::env::temp_dir().join("vitrine-instalador-log");
        std::fs::create_dir_all(&dir).unwrap();
        let log = format!("2026-10-31 Log opened.\nDirectory for uninstall files: {}\nInstallation process succeeded.\n", dir.display());
        assert_eq!(pasta_do_log(&log), None, "pasta dentro do temporario nunca e a do jogo");
        assert_eq!(pasta_do_log("nada aqui"), None);
    }
}
