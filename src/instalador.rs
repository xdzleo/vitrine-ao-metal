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
        Familia::Inno => Some((setup.to_path_buf(), format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /LOG={} /DIR={}",
            aspas(log),
            aspas(destino)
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
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bin")))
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

    let Some(processo) = abrir(&programa, &args, &pasta_repack) else {
        return Resultado { motivo: "o Windows não abriu o instalador (permissão recusada?)".into(), ..Default::default() };
    };

    let inicio = std::time::Instant::now();
    let mut consumo = Consumo::new(partes.len());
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
        }
    };

    let texto = std::fs::read_to_string(log).unwrap_or_default();
    let ok = matches!(codigo, Some(0) | Some(3010) | Some(1641)) || sucesso_no_log(&texto);
    let pasta = pasta_do_log(&texto).or_else(|| destino.is_dir().then(|| destino.to_path_buf()));
    progresso.fase.store(if ok { 1 } else { 2 }, Ordering::Release);
    // O log fica quando deu errado: é o único rastro de onde o instalador parou.
    if ok {
        let _ = std::fs::remove_file(log);
    }
    Resultado {
        ok,
        codigo,
        pasta,
        motivo: if ok {
            String::new()
        } else if codigo.is_none() {
            "a Vitrine fechou durante a instalação".into()
        } else {
            format!("o instalador saiu com o código {} (log em {})", codigo.unwrap_or(0), log.display())
        },
    }
}

/// O processo do instalador. `ShellExecuteEx`, e não `CreateProcess`: repack
/// pede administrador no manifesto, e só o shell sabe pedir a elevação.
struct Processo(windows::Win32::Foundation::HANDLE);

impl Processo {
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
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let arquivo = setup.as_os_str().encode_wide_nul();
    let parametros = std::ffi::OsStr::new(args).encode_wide_nul();
    let diretorio = pasta.as_os_str().encode_wide_nul();
    let verbo = std::ffi::OsStr::new("open").encode_wide_nul();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verbo.as_ptr()),
        lpFile: PCWSTR(arquivo.as_ptr()),
        lpParameters: PCWSTR(parametros.as_ptr()),
        // O diretório de trabalho é a pasta do instalador: SFX sem destino
        // extrai no diretório de trabalho, que poderia ser qualquer lugar.
        lpDirectory: PCWSTR(diretorio.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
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

/// O executável do jogo numa pasta instalada: o mais raso, e entre os mais
/// rasos o maior — o jogo pesa mais que o lançador de configurações ao lado.
pub fn executavel(pasta: &Path) -> Option<PathBuf> {
    let mut melhor: Option<(usize, u64, PathBuf)> = None;
    let mut pilha = vec![(pasta.to_path_buf(), 0usize)];
    while let Some((dir, nivel)) = pilha.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for entrada in entradas.flatten() {
            let p = entrada.path();
            let nome = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if p.is_dir() {
                if nivel < 4 && !PASTAS_REDIST.contains(&nome.as_str()) {
                    pilha.push((p, nivel + 1));
                }
                continue;
            }
            if !nome.ends_with(".exe") || recusado(&nome) || nome.starts_with("setup") || nome.starts_with("install")
                || EXE_AUXILIAR.contains(&nome.as_str()) || EXE_REDIST.iter().any(|r| nome.starts_with(r))
            {
                continue;
            }
            let bytes = entrada.metadata().map(|m| m.len()).unwrap_or(0);
            let melhor_que = |(n, b, _): &(usize, u64, PathBuf)| nivel < *n || (nivel == *n && bytes > *b);
            if melhor.as_ref().is_none_or(melhor_que) {
                melhor = Some((nivel, bytes, p));
            }
        }
    }
    melhor.map(|(_, _, p)| p)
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
        return Some("a pasta baixada não está dentro da pasta de downloads da Vitrine");
    }
    if !baixado.exists() {
        return Some("a pasta já não existe");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let _ = std::fs::remove_dir_all(&dir);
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
            Some("a pasta baixada não está dentro da pasta de downloads da Vitrine"));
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
