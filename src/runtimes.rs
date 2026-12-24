//! RUNTIMES QUE O JOGO PEDE E O WINDOWS NÃO TEM: só o que falta, calado.
//!
//! A REGRA ANTIGA (até a 1.19.16): fechar o DirectX e o Visual C++ dos instaladores e não
//! rodar nada no lugar, "porque o Windows já tem". Não tem. Medido no PC do dono em
//! 17/12/2026, um Windows 11 de quem joga muito: faltavam o Visual C++ 2010 e o 2013, o XNA 4,
//! o OpenAL, o PhysX antigo e o .NET 3.5. O jogo que pede um deles instala e não abre.
//!
//! A REGRA NOVA, ESCOLHIDA PELO DONO (17/12/2026): só o que faltar. Os redistribuíveis que o
//! instalador do jogo roda continuam fechados (o script roda todos, sempre, e alguns param numa
//! tela). Depois de instalar, a Tungsten lê quais DLLs o executável do jogo pede (a tabela de
//! importação dele e a das DLLs do próprio jogo que ele carrega) e procura cada uma onde o
//! Windows procuraria. O runtime que falta, e só ele, é instalado em silêncio: primeiro o
//! instalador que veio com o jogo, senão o oficial, baixado de quem o publica. Nos dois casos
//! só roda com a assinatura digital válida da Microsoft (da NVIDIA no PhysX, da Creative no
//! OpenAL). O que o PC já tem nunca roda de novo.
//!
//! O QUE ESTA LEITURA NÃO VÊ: a DLL que o jogo carrega à mão (`LoadLibrary`), fora da tabela.
//! Os jogos de .NET dizem o que pedem nos metadados: o .NET 2/3.5 (sem um `.config` que aceite
//! o 4) e o XNA.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Bits {
    X86,
    X64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Runtime {
    Vc2005,
    Vc2008,
    Vc2010,
    Vc2012,
    Vc2013,
    /// O 2015, 2017, 2019 e 2022: um pacote só, e o mais novo serve para todos.
    Vc2015,
    /// As DLLs do DirectX que o Windows não traz: D3DX 9, 10 e 11, XInput 1.3, XAudio 2.7, XACT,
    /// X3DAudio (o pacote de junho de 2010).
    DirectX,
    Xna31,
    Xna40,
    NetFx35,
    OpenAl,
    /// O PhysX de sistema antigo (9.x), o do `PhysXLoader.dll`.
    PhysX,
}

impl Runtime {
    /// O Visual C++ instala uma arquitetura por vez; os outros trazem as duas juntas.
    fn por_arquitetura(self) -> bool {
        matches!(self, Runtime::Vc2005 | Runtime::Vc2008 | Runtime::Vc2010 | Runtime::Vc2012 | Runtime::Vc2013 | Runtime::Vc2015)
    }

    /// O número de versão que o instalador do Visual C++ traz no próprio arquivo.
    fn versao_do_vc(self) -> Option<u32> {
        Some(match self {
            Runtime::Vc2005 => 8,
            Runtime::Vc2008 => 9,
            Runtime::Vc2010 => 10,
            Runtime::Vc2012 => 11,
            Runtime::Vc2013 => 12,
            Runtime::Vc2015 => 14,
            _ => return None,
        })
    }

    fn assinante(self) -> &'static str {
        match self {
            Runtime::PhysX => "NVIDIA Corporation",
            Runtime::OpenAl => "Creative Labs Inc",
            _ => "Microsoft Corporation",
        }
    }
}

/// Um runtime que falta, numa arquitetura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Falta {
    pub runtime: Runtime,
    pub bits: Bits,
}

impl Falta {
    pub fn new(runtime: Runtime, bits: Bits) -> Self {
        Falta { runtime, bits: if runtime.por_arquitetura() { bits } else { Bits::X86 } }
    }

    pub fn nome(&self) -> String {
        let base = match self.runtime {
            Runtime::Vc2005 => "Visual C++ 2005",
            Runtime::Vc2008 => "Visual C++ 2008",
            Runtime::Vc2010 => "Visual C++ 2010",
            Runtime::Vc2012 => "Visual C++ 2012",
            Runtime::Vc2013 => "Visual C++ 2013",
            Runtime::Vc2015 => "Visual C++ 2015-2022",
            Runtime::DirectX => "DirectX 9 (junho de 2010)",
            Runtime::Xna31 => "XNA 3.1",
            Runtime::Xna40 => "XNA 4.0",
            Runtime::NetFx35 => ".NET Framework 3.5",
            Runtime::OpenAl => "OpenAL",
            Runtime::PhysX => "PhysX antigo",
        };
        if self.runtime.por_arquitetura() {
            format!("{base} ({})", if self.bits == Bits::X64 { "64 bits" } else { "32 bits" })
        } else {
            base.to_string()
        }
    }
}

/* ------------------------------------------------------------------ */
/* Que DLL é de que runtime                                           */
/* ------------------------------------------------------------------ */

/// O Visual C++ de uma DLL, pelo nome sem `.dll`: `msvcp100` é o 2010, `vcruntime140_1` o 2015+.
/// A versão de depuração (`msvcr100d`) não vem em redistribuível nenhum: `None`.
fn vc_da_dll(n: &str) -> Option<Runtime> {
    // `mfcm` antes de `mfc`: o prefixo mais longo primeiro.
    const PREFIXOS: [&str; 11] = ["vcruntime", "vccorlib", "msvcr", "msvcp", "msvcm", "concrt", "vcomp", "vcamp", "mfcm", "mfc", "atl"];
    let prefixo = PREFIXOS.iter().find(|p| n.starts_with(**p))?;
    let resto = &n[prefixo.len()..];
    let digitos = resto.bytes().take_while(u8::is_ascii_digit).count();
    let (numero, depois) = resto.split_at(digitos);
    // `u` é o MFC em Unicode; `_1`, `_2`, `_atomic_wait` são partes do 2015+. Outra letra é
    // a versão de depuração (`d`) ou um nome que não é de runtime.
    if !(depois.is_empty() || depois == "u" || depois.starts_with('_')) {
        return None;
    }
    Some(match numero {
        "80" => Runtime::Vc2005,
        "90" => Runtime::Vc2008,
        "100" => Runtime::Vc2010,
        "110" => Runtime::Vc2012,
        "120" => Runtime::Vc2013,
        "140" => Runtime::Vc2015,
        // O OpenMP do 2005 não tinha número.
        "" if *prefixo == "vcomp" && depois.is_empty() => Runtime::Vc2005,
        _ => return None,
    })
}

/// As DLLs do pacote do DirectX de junho de 2010 (as que o Windows não traz).
fn do_directx(n: &str) -> bool {
    let numero = |prefixo: &str| n.strip_prefix(prefixo).and_then(|v| v.parse::<u32>().ok());
    n.starts_with("d3dx9_")
        || n.starts_with("d3dx10")
        || n.starts_with("d3dx11_")
        || n.starts_with("xactengine")
        || n.starts_with("xapofx")
        || n.starts_with("x3daudio1_")
        || matches!(n, "xinput1_1" | "xinput1_2" | "xinput1_3")
        || numero("xaudio2_").is_some_and(|v| v <= 7)
        || numero("d3dcompiler_").is_some_and(|v| (33..=43).contains(&v))
        || numero("d3dcsx_").is_some_and(|v| v <= 43)
}

/// O runtime que traz a DLL, pelo nome. `None`: não é de runtime nenhum (é do jogo ou do
/// próprio Windows), ou é uma que nenhum redistribuível traz.
pub fn runtime_da_dll(dll: &str) -> Option<Runtime> {
    let n = dll.to_ascii_lowercase();
    let n = n.strip_suffix(".dll").unwrap_or(&n);
    if let Some(vc) = vc_da_dll(n) {
        return Some(vc);
    }
    if do_directx(n) {
        return Some(Runtime::DirectX);
    }
    match n {
        "openal32" | "wrap_oal" => Some(Runtime::OpenAl),
        "physxloader" | "physxcore" | "physxcooking" | "physxdevice" | "nxcooking" | "physxupdateloader" => Some(Runtime::PhysX),
        _ => None,
    }
}

/* ------------------------------------------------------------------ */
/* Ler a tabela de importação                                         */
/* ------------------------------------------------------------------ */

struct Leitor {
    arquivo: std::fs::File,
    tamanho: u64,
}

impl Leitor {
    fn abrir(caminho: &Path) -> Option<Self> {
        let arquivo = std::fs::File::open(caminho).ok()?;
        let tamanho = arquivo.metadata().ok()?.len();
        Some(Leitor { arquivo, tamanho })
    }

    fn ler(&mut self, onde: u64, quanto: usize) -> Option<Vec<u8>> {
        use std::io::{Read, Seek, SeekFrom};
        if onde >= self.tamanho {
            return None;
        }
        let quanto = quanto.min((self.tamanho - onde) as usize);
        self.arquivo.seek(SeekFrom::Start(onde)).ok()?;
        let mut buf = vec![0u8; quanto];
        self.arquivo.read_exact(&mut buf).ok()?;
        Some(buf)
    }
}

fn u16_em(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}

fn u32_em(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

fn u64_em(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from(u32_em(b, o)?) | (u64::from(u32_em(b, o + 4)?) << 32))
}

/// O que um executável ou uma DLL diz de si.
#[derive(Debug)]
struct Modulo {
    bits: Bits,
    /// (DLL, carregada só quando usada): o "delay load" é o que o programa pode dispensar.
    importa: Vec<(String, bool)>,
    /// A versão do .NET dos metadados ("v2.0.50727"), quando é .NET.
    clr: Option<String>,
    metadados: Vec<u8>,
}

fn ler_modulo(caminho: &Path) -> Option<Modulo> {
    let mut l = Leitor::abrir(caminho)?;
    let cab = l.ler(0, 0x10000)?;
    if cab.get(..2)? != b"MZ" {
        return None;
    }
    let pe = u32_em(&cab, 0x3C)? as usize;
    if cab.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let bits = match u16_em(&cab, pe + 4)? {
        0x14c => Bits::X86,
        0x8664 => Bits::X64,
        _ => return None,
    };
    let quantas_secoes = u16_em(&cab, pe + 6)? as usize;
    let opcional = pe + 24;
    let tabela_de_secoes = opcional + u16_em(&cab, pe + 20)? as usize;
    let (diretorios, quantos, base) = match u16_em(&cab, opcional)? {
        0x20b => (opcional + 112, u32_em(&cab, opcional + 108)?, u64_em(&cab, opcional + 24)?),
        0x10b => (opcional + 96, u32_em(&cab, opcional + 92)?, u64::from(u32_em(&cab, opcional + 28)?)),
        _ => return None,
    };
    let cabecalhos = u32_em(&cab, opcional + 60)?;
    let diretorio = |i: u32| -> u32 {
        if i >= quantos {
            return 0;
        }
        u32_em(&cab, diretorios + 8 * i as usize).unwrap_or(0)
    };
    // (endereço na memória, tamanho na memória, onde começa no arquivo, tamanho no arquivo)
    let mut secoes = Vec::new();
    for i in 0..quantas_secoes.min(96) {
        let s = tabela_de_secoes + i * 40;
        secoes.push((u32_em(&cab, s + 12)?, u32_em(&cab, s + 8)?, u32_em(&cab, s + 20)?, u32_em(&cab, s + 16)?));
    }
    let no_arquivo = |rva: u32| -> Option<u64> {
        if rva < cabecalhos {
            return Some(u64::from(rva));
        }
        secoes
            .iter()
            .find(|(va, virtual_, _, cru)| rva >= *va && rva - va < (*virtual_).max(*cru))
            .map(|(va, _, ponteiro, _)| u64::from(*ponteiro) + u64::from(rva - va))
    };
    let texto = |l: &mut Leitor, rva: u32| -> Option<String> {
        let b = l.ler(no_arquivo(rva)?, 260)?;
        let fim = b.iter().position(|&c| c == 0)?;
        let s = std::str::from_utf8(&b[..fim]).ok()?;
        (!s.is_empty() && s.bytes().all(|c| c.is_ascii_graphic() || c == b' ')).then(|| s.to_string())
    };
    let mut m = Modulo { bits, importa: Vec::new(), clr: None, metadados: Vec::new() };
    if let Some(tabela) = no_arquivo(diretorio(1)).filter(|_| diretorio(1) != 0).and_then(|o| l.ler(o, 20 * 1024)) {
        for d in tabela.chunks_exact(20) {
            let nome = u32_em(d, 12).unwrap_or(0);
            if nome == 0 {
                break;
            }
            if let Some(s) = texto(&mut l, nome) {
                m.importa.push((s, false));
            }
        }
    }
    if let Some(tabela) = no_arquivo(diretorio(13)).filter(|_| diretorio(13) != 0).and_then(|o| l.ler(o, 32 * 512)) {
        for d in tabela.chunks_exact(32) {
            let (atributos, nome) = (u32_em(d, 0).unwrap_or(0), u32_em(d, 4).unwrap_or(0));
            if nome == 0 {
                break;
            }
            // Os antigos guardam o endereço já somado à base da imagem.
            let nome = if atributos & 1 == 1 { nome } else { u64::from(nome).saturating_sub(base) as u32 };
            if let Some(s) = texto(&mut l, nome) {
                m.importa.push((s, true));
            }
        }
    }
    if diretorio(14) != 0 {
        if let Some(cor) = no_arquivo(diretorio(14)).and_then(|o| l.ler(o, 72)) {
            let (rva, tamanho) = (u32_em(&cor, 8).unwrap_or(0), u32_em(&cor, 12).unwrap_or(0));
            if let Some(md) = no_arquivo(rva).and_then(|o| l.ler(o, (tamanho as usize).min(32 << 20))) {
                if md.starts_with(b"BSJB") {
                    let n = (u32_em(&md, 12).unwrap_or(0) as usize).min(256);
                    m.clr = md.get(16..16 + n).map(|v| String::from_utf8_lossy(v).trim_end_matches('\0').to_string());
                    m.metadados = md;
                }
            }
        }
    }
    Some(m)
}

/* ------------------------------------------------------------------ */
/* Onde o Windows procura                                             */
/* ------------------------------------------------------------------ */

fn pasta_do_windows() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")).unwrap_or_else(|| "C:\\Windows".into()))
}

/// A pasta do sistema de cada arquitetura: num Windows de 64 bits, a de 32 é a `SysWOW64`.
fn pasta_do_sistema(bits: Bits) -> PathBuf {
    let raiz = pasta_do_windows();
    let wow = raiz.join("SysWOW64");
    if bits == Bits::X86 && wow.is_dir() { wow } else { raiz.join("System32") }
}

/// Os lugares onde o Windows acha uma DLL que não está ao lado do executável.
struct Busca {
    pastas: [Vec<PathBuf>; 2],
    sxs: Option<Vec<String>>,
}

impl Busca {
    fn new() -> Self {
        let path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_dir()).collect()).unwrap_or_default();
        let para = |bits: Bits| {
            let mut v = vec![pasta_do_sistema(bits), pasta_do_windows()];
            v.extend(path.iter().cloned());
            v
        };
        Busca { pastas: [para(Bits::X86), para(Bits::X64)], sxs: None }
    }

    fn acha(&mut self, dll: &str, bits: Bits) -> bool {
        // Sem extensão, o Windows procura ".dll"; com outra (`winspool.drv`), procura essa.
        let dll = if Path::new(dll).extension().is_some() { dll.to_string() } else { format!("{dll}.dll") };
        self.pastas[bits as usize].iter().any(|p| p.join(&dll).is_file()) || self.no_winsxs(&dll, bits)
    }

    /// O Visual C++ 2005 e o 2008 moram lado a lado em `WinSxS`, e não na pasta do sistema.
    fn no_winsxs(&mut self, dll: &str, bits: Bits) -> bool {
        let n = dll.to_ascii_lowercase();
        let n = n.strip_suffix(".dll").unwrap_or(&n);
        let versao = match vc_da_dll(n) {
            Some(Runtime::Vc2005) => "vc80",
            Some(Runtime::Vc2008) => "vc90",
            _ => return false,
        };
        let parte = if n.starts_with("mfc") {
            "mfc"
        } else if n.starts_with("atl") {
            "atl"
        } else if n.starts_with("vcomp") {
            "openmp"
        } else {
            "crt"
        };
        let prefixo = format!("{}_microsoft.{versao}.{parte}_", if bits == Bits::X64 { "amd64" } else { "x86" });
        let sxs = self.sxs.get_or_insert_with(|| {
            std::fs::read_dir(pasta_do_windows().join("WinSxS"))
                .map(|e| {
                    e.flatten()
                        .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
                        .filter(|n| n.contains("_microsoft.vc80.") || n.contains("_microsoft.vc90."))
                        .collect()
                })
                .unwrap_or_default()
        });
        sxs.iter().any(|d| d.starts_with(&prefixo))
    }
}

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dword_da_maquina(chave: &str, valor: &str) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
    let (c, v) = (largo(chave), largo(valor));
    let mut dado = 0u32;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut dado as *mut u32 as *mut _), Some(&mut n))
    };
    (r == ERROR_SUCCESS).then_some(dado)
}

fn netfx35_instalado() -> bool {
    dword_da_maquina(r"SOFTWARE\Microsoft\NET Framework Setup\NDP\v3.5", "Install") == Some(1)
}

fn xna_instalado(r: Runtime) -> bool {
    let w = pasta_do_windows();
    match r {
        Runtime::Xna40 => w.join(r"Microsoft.NET\assembly\GAC_32\Microsoft.Xna.Framework.Game\v4.0_4.0.0.0__842cf8be1de50553").is_dir(),
        Runtime::Xna31 => w.join(r"assembly\GAC_32\Microsoft.Xna.Framework.Game\3.1.0.0__6d5c3888ef60e27d").is_dir(),
        _ => false,
    }
}

/// O `.config` ao lado do executável deixa um jogo do .NET 2 rodar no 4, que o Windows já tem.
fn aceita_o_4(exe: &Path) -> bool {
    let mut config = exe.as_os_str().to_os_string();
    config.push(".config");
    std::fs::read_to_string(PathBuf::from(config)).is_ok_and(|t| {
        let t = t.to_ascii_lowercase();
        t.contains("supportedruntime") && t.contains("v4.0")
    })
}

/* ------------------------------------------------------------------ */
/* O exame                                                            */
/* ------------------------------------------------------------------ */

/// O que o jogo pede e o Windows não tem.
#[derive(Debug, Default)]
pub struct Exame {
    /// Cada runtime que falta, com as DLLs que o acusaram e em que arquitetura (vazio quando
    /// vem dos metadados do .NET).
    pub faltam: BTreeMap<Falta, Vec<(String, Bits)>>,
    /// DLLs que não estão em lugar nenhum e não são de runtime: do próprio jogo (um repack
    /// quebrado, um antivírus que apagou). Vão para o diário.
    pub ausentes: Vec<String>,
}

/// Quantos módulos o exame lê, no máximo: o executável e as DLLs do jogo que ele puxa.
const MODULOS_MAX: usize = 64;

/// O que falta para o executável abrir.
#[cfg(test)]
pub fn examinar(exe: &Path) -> Exame {
    examinar_varios(&[exe.to_path_buf()])
}

/// Quantos executáveis de um jogo o exame lê, no máximo.
const EXECUTAVEIS_MAX: usize = 16;

/* O JOGO NÃO É UM EXECUTÁVEL SÓ. O da Unreal tem o lançador na raiz e o jogo em
 * `Binaries\Win64` (o que pede o `XAPOFX1_5` do DirectX de 2010); outros trazem o de 32 e
 * o de 64 bits, ou a ferramenta de configuração ao lado. O exame lê o principal e os
 * outros executáveis da pasta, menos os redistribuíveis, os desinstaladores e o
 * anti-cheat, que não são o jogo. */
/// O que falta para o jogo instalado em `pasta` abrir; `principal` primeiro, quando há.
pub fn examinar_jogo(pasta: &Path, principal: Option<&Path>) -> Exame {
    let mut achados: Vec<(u64, PathBuf)> = Vec::new();
    let mut pilha = vec![(pasta.to_path_buf(), 0u32)];
    while let Some((dir, nivel)) = pilha.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for e in entradas.flatten() {
            let p = e.path();
            let nome = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if p.is_dir() {
                if nivel < 4 && !crate::instalador::pasta_sem_jogo(&nome) {
                    pilha.push((p, nivel + 1));
                }
            } else if nome.ends_with(".exe") && !crate::instalador::nao_e_o_jogo(&nome) && !crate::instalador::e_redistribuivel(&nome) {
                achados.push((e.metadata().map_or(0, |m| m.len()), p));
            }
        }
    }
    // Os maiores primeiro: o jogo pesa mais que as ferramentas ao lado.
    achados.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut exes: Vec<PathBuf> = principal.filter(|p| p.is_file()).map(Path::to_path_buf).into_iter().collect();
    for (_, p) in achados {
        if exes.len() >= EXECUTAVEIS_MAX {
            break;
        }
        if !exes.contains(&p) {
            exes.push(p);
        }
    }
    examinar_varios(&exes)
}

/// O exame de cada executável, somado, com uma busca só (a lista do `WinSxS` é lida uma vez).
fn examinar_varios(exes: &[PathBuf]) -> Exame {
    let mut exame = Exame::default();
    let mut busca = Busca::new();
    for exe in exes {
        let Some(pasta) = exe.parent() else { continue };
        // O Windows procura as DLLs na pasta do executável, mesmo as que outra DLL pede.
        let mut fila = vec![exe.to_path_buf()];
        let mut vistos: HashSet<String> = HashSet::new();
        let mut lidos = 0usize;
        while let Some(arquivo) = fila.pop() {
            if lidos >= MODULOS_MAX {
                break;
            }
            lidos += 1;
            let Some(m) = ler_modulo(&arquivo) else { continue };
            if lidos == 1 {
                do_dotnet(exe, pasta, &m, &mut exame);
            }
            for (dll, atrasada) in &m.importa {
                let n = dll.to_ascii_lowercase();
                if n.starts_with("api-ms-") || n.starts_with("ext-ms-") {
                    continue;
                }
                if !vistos.insert(format!("{}{n}", m.bits as u8)) {
                    continue;
                }
                let local = pasta.join(dll);
                if local.is_file() {
                    fila.push(local);
                    continue;
                }
                if busca.acha(&n, m.bits) {
                    continue;
                }
                match runtime_da_dll(&n) {
                    Some(r) => {
                        let lista = exame.faltam.entry(Falta::new(r, m.bits)).or_default();
                        if !lista.contains(&(n.clone(), m.bits)) {
                            lista.push((n, m.bits));
                        }
                    }
                    None if !atrasada && !exame.ausentes.iter().any(|a| a.eq_ignore_ascii_case(dll)) => exame.ausentes.push(dll.clone()),
                    None => {}
                }
            }
        }
    }
    exame
}

/// O .NET 2/3.5 e o XNA, que um jogo de .NET pede pelos metadados.
fn do_dotnet(exe: &Path, pasta: &Path, m: &Modulo, exame: &mut Exame) {
    let Some(clr) = &m.clr else { return };
    let antigo = clr.starts_with("v1.") || clr.starts_with("v2.");
    if antigo && !aceita_o_4(exe) && !netfx35_instalado() {
        exame.faltam.entry(Falta::new(Runtime::NetFx35, m.bits)).or_default();
    }
    // "Microsoft.Xna.Framework.Game" inteiro é o nome de um assembly do XNA. O MonoGame e o FNA
    // usam o mesmo espaço de nomes, mas nenhum se chama assim: não confundem.
    if memchr::memmem::find(&m.metadados, b"\0Microsoft.Xna.Framework.Game\0").is_some()
        && !pasta.join("Microsoft.Xna.Framework.Game.dll").is_file()
    {
        // O XNA 4 roda no .NET 4; o 3.1, no 2.
        let r = if antigo { Runtime::Xna31 } else { Runtime::Xna40 };
        if !xna_instalado(r) {
            exame.faltam.entry(Falta::new(r, Bits::X86)).or_default();
        }
    }
}

/// O runtime já está no PC (depois de instalar, a conferência).
fn presente(f: Falta, dlls: &[(String, Bits)]) -> bool {
    match f.runtime {
        Runtime::NetFx35 => netfx35_instalado(),
        Runtime::Xna31 | Runtime::Xna40 => xna_instalado(f.runtime),
        _ => {
            let mut busca = Busca::new();
            dlls.iter().all(|(d, b)| busca.acha(d, *b))
        }
    }
}

/* ------------------------------------------------------------------ */
/* De onde vem o instalador do runtime                                */
/* ------------------------------------------------------------------ */

/// O instalador oficial, de quem publica o runtime.
struct Oficial {
    url: &'static str,
    arquivo: &'static str,
}

fn oficial(f: Falta) -> Option<Oficial> {
    use Bits::*;
    use Runtime::*;
    let (url, arquivo) = match (f.runtime, f.bits) {
        (Vc2005, X86) => ("https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x86.EXE", "vc2005_x86.exe"),
        (Vc2005, X64) => ("https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x64.EXE", "vc2005_x64.exe"),
        (Vc2008, X86) => ("https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x86.exe", "vc2008_x86.exe"),
        (Vc2008, X64) => ("https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x64.exe", "vc2008_x64.exe"),
        (Vc2010, X86) => ("https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x86.exe", "vc2010_x86.exe"),
        (Vc2010, X64) => ("https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x64.exe", "vc2010_x64.exe"),
        (Vc2012, X86) => ("https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x86.exe", "vc2012_x86.exe"),
        (Vc2012, X64) => ("https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x64.exe", "vc2012_x64.exe"),
        (Vc2013, X86) => ("https://aka.ms/highdpimfc2013x86enu", "vc2013_x86.exe"),
        (Vc2013, X64) => ("https://aka.ms/highdpimfc2013x64enu", "vc2013_x64.exe"),
        (Vc2015, X86) => ("https://aka.ms/vs/17/release/vc_redist.x86.exe", "vc2015_x86.exe"),
        (Vc2015, X64) => ("https://aka.ms/vs/17/release/vc_redist.x64.exe", "vc2015_x64.exe"),
        (DirectX, _) => ("https://download.microsoft.com/download/8/4/A/84A35BF1-DAFE-4AE8-82AF-AD2AE20B6B14/directx_Jun2010_redist.exe", "directx_Jun2010_redist.exe"),
        (Xna40, _) => ("https://download.microsoft.com/download/A/C/2/AC2C903B-E6E8-42C2-9FD7-BEBAC362A930/xnafx40_redist.msi", "xnafx40_redist.msi"),
        (Xna31, _) => ("https://download.microsoft.com/download/5/9/1/5912526C-B950-4662-99B6-119A83E60E5C/xnafx31_redist.msi", "xnafx31_redist.msi"),
        (OpenAl, _) => ("https://www.openal.org/downloads/oalinst.zip", "oalinst.zip"),
        (PhysX, _) => ("https://us.download.nvidia.com/Windows/9.13.0604/PhysX-9.13.0604-SystemSoftware-Legacy.msi", "PhysX-Legacy.msi"),
        // O .NET 3.5 é um recurso do próprio Windows: liga pelo DISM.
        (NetFx35, _) => return None,
    };
    Some(Oficial { url, arquivo })
}

/// A versão principal do arquivo (10 no `vcredist` do 2010).
fn versao_principal(arquivo: &Path) -> Option<u32> { versao_do_arquivo(arquivo).map(|v| v[0]) }

/// A versão do arquivo, do recurso de versão dele.
pub(crate) fn versao_do_arquivo(arquivo: &Path) -> Option<[u32; 4]> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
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
        let (a, b) = (info.dwFileVersionMS, info.dwFileVersionLS);
        Some([a >> 16, a & 0xffff, b >> 16, b & 0xffff])
    }
}

/// A arquitetura pelo nome do instalador (`vcredist_x64.exe`, `VC_redist.x86.exe`).
fn bits_do_nome(nome: &str) -> Option<Bits> {
    if nome.contains("x64") || nome.contains("amd64") {
        Some(Bits::X64)
    } else if nome.contains("x86") {
        Some(Bits::X86)
    } else {
        None
    }
}

/// O instalador do runtime que veio com o jogo ou com o repack (`_CommonRedist`, `Redist`...),
/// pelo nome e pela versão. A assinatura é conferida depois.
fn do_jogo(f: Falta, onde: &[PathBuf]) -> Option<PathBuf> {
    // O nome primeiro, e a versão só de quem passou por ele. Antes a versão era lida de
    // TODO arquivo (e a lista inteira guardada): a pasta do instalador pode ser a
    // Downloads, e com dezenas de milhares de arquivos (o antivírus abrindo cada .exe)
    // a procura levava minutos por runtime, com a barra parada.
    let serve = |p: &Path| -> bool {
        let nome = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        match f.runtime {
            r if r.por_arquitetura() => {
                (nome.starts_with("vcredist") || nome.starts_with("vc_redist"))
                    && nome.ends_with(".exe")
                    && bits_do_nome(&nome) == Some(f.bits)
                    && {
                        // O do 2005 é um IExpress: a versão no arquivo é a do embrulho
                        // (6.00.2900), e só ele, entre os Visual C++, vem assim.
                        let versao = versao_principal(p);
                        versao == r.versao_do_vc() || (r == Runtime::Vc2005 && versao == Some(6))
                    }
            }
            Runtime::DirectX => nome == "dxsetup.exe" && p.with_file_name("dsetup.dll").is_file(),
            Runtime::Xna40 => nome == "xnafx40_redist.msi",
            Runtime::Xna31 => nome == "xnafx31_redist.msi",
            Runtime::OpenAl => nome == "oalinst.exe",
            _ => false,
        }
    };
    for raiz in onde {
        let mut pilha = vec![(raiz.clone(), 0u32)];
        while let Some((dir, nivel)) = pilha.pop() {
            let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
            for e in entradas.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if nivel < 4 {
                        pilha.push((p, nivel + 1));
                    }
                } else if serve(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/* ------------------------------------------------------------------ */
/* Assinatura digital                                                 */
/* ------------------------------------------------------------------ */

/// A assinatura Authenticode do arquivo é íntegra, a cadeia chega a uma raiz confiável do
/// Windows, e quem assinou é `quem` (o nome do certificado: "Microsoft Corporation").
pub fn assinado_por(arquivo: &Path, quem: &str) -> bool {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    let caminho: Vec<u16> = largo(&arquivo.to_string_lossy());
    let acao = GUID::from_u128(0x00aac56b_cd44_11d0_8cc2_00c04fc295ee);
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(caminho.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut dados = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let rc = unsafe { WinVerifyTrust(HWND::default(), &acao as *const GUID as *mut GUID, &mut dados as *mut _ as *mut core::ffi::c_void) };
    dados.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(HWND::default(), &acao as *const GUID as *mut GUID, &mut dados as *mut _ as *mut core::ffi::c_void) };
    rc == 0 && nome_do_signatario(arquivo).is_some_and(|n| n == quem)
}

/// O nome de quem assinou (o signatário do PKCS#7 embutido).
fn nome_do_signatario(arquivo: &Path) -> Option<String> {
    use windows::Win32::Security::Cryptography::{
        CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext, CertGetNameStringW, CryptMsgClose, CryptMsgGetParam,
        CryptQueryObject, CERT_FIND_SUBJECT_CERT, CERT_INFO, CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
        CERT_QUERY_FORMAT_FLAG_BINARY, CERT_QUERY_OBJECT_FILE, CMSG_SIGNER_CERT_INFO_PARAM, HCERTSTORE, PKCS_7_ASN_ENCODING,
        X509_ASN_ENCODING,
    };
    let caminho: Vec<u16> = largo(&arquivo.to_string_lossy());
    unsafe {
        let mut loja = HCERTSTORE::default();
        let mut msg: *mut core::ffi::c_void = std::ptr::null_mut();
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            caminho.as_ptr() as *const _,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            None,
            None,
            None,
            Some(&mut loja),
            Some(&mut msg),
            None,
        )
        .ok()?;
        let mut tam = 0u32;
        let _ = CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, None, &mut tam);
        let mut buf = vec![0u8; tam as usize];
        let ok = CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, Some(buf.as_mut_ptr() as *mut _), &mut tam).is_ok();
        let mut nome = None;
        if ok {
            let ctx = CertFindCertificateInStore(
                loja,
                X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                0,
                CERT_FIND_SUBJECT_CERT,
                Some(buf.as_ptr() as *const CERT_INFO as *const _),
                None,
            );
            if !ctx.is_null() {
                let mut texto = [0u16; 512];
                let n = CertGetNameStringW(ctx, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut texto)) as usize;
                if n > 1 {
                    nome = Some(String::from_utf16_lossy(&texto[..n - 1]));
                }
                let _ = CertFreeCertificateContext(Some(ctx));
            }
        }
        let _ = CryptMsgClose(Some(msg));
        let _ = CertCloseStore(loja, 0);
        nome
    }
}

/* ------------------------------------------------------------------ */
/* Baixar e rodar                                                     */
/* ------------------------------------------------------------------ */

pub(crate) fn baixar(url: &str, destino: &Path, parar: &AtomicBool, passo: &dyn Fn(f32)) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| format!("sem rede ({e})"))?;
    rt.block_on(async {
        use std::io::Write;
        let cliente = reqwest::Client::builder()
            .timeout(Duration::from_secs(3600))
            .connect_timeout(Duration::from_secs(30))
            // Uma conexão muda (o Wi-Fi que caiu) não segura a instalação por uma hora.
            .read_timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| format!("sem rede ({e})"))?;
        let mut resposta = cliente.get(url).send().await.map_err(|_| "o download não começou (sem internet?)".to_string())?;
        if !resposta.status().is_success() {
            return Err(format!("o servidor respondeu {}", resposta.status().as_u16()));
        }
        let total = resposta.content_length().unwrap_or(0);
        let mut saida = std::fs::File::create(destino).map_err(|e| format!("não consegui gravar o download: {e}"))?;
        let mut feito = 0u64;
        while let Some(pedaco) = resposta.chunk().await.map_err(|_| "a conexão caiu no meio do download".to_string())? {
            if parar.load(Ordering::Acquire) {
                return Err(crate::instalador::FECHOU.into());
            }
            saida.write_all(&pedaco).map_err(|e| format!("não consegui gravar o download: {e}"))?;
            feito += pedaco.len() as u64;
            if total > 0 {
                passo(feito as f32 / total as f32);
            }
        }
        Ok(())
    })
}

/// Quanto um instalador de runtime pode demorar.
const LIMITE: Duration = Duration::from_secs(20 * 60);

/// Quantas vezes o instalador de um runtime lê o próprio pacote: o Visual C++, o XNA e o PhysX
/// são MSI por dentro (o pacote, a cópia no cache do Windows Installer, a leitura dela), como os
/// jogos em MSI e Burn (ver `instalador::leituras_do_pacote`).
const LEITURAS: f64 = 3.0;

/// Roda numa área invisível, como os instaladores dos jogos: um aviso que escape do modo
/// calado não aparece na tela de quem joga, e o piloto o responde.
///
/// A PORCENTAGEM, como a dos jogos: a barra do instalador, quando ele mostra uma; senão quanto
/// ele (e o serviço do Windows Installer, que é quem lê o MSI) já leu de `carga` bytes.
fn rodar(programa: &Path, args: &str, pasta: &Path, parar: &AtomicBool, carga: u64, fracao: &dyn Fn(f32)) -> Result<u32, String> {
    let windows_installer = crate::piloto::LeituraDoWindowsInstaller::comecar();
    let mut e = crate::piloto::abrir(programa, args, pasta, crate::piloto::Modo::Runtime, None)?;
    let inicio = Instant::now();
    loop {
        if let Some(c) = e.esperar(1000) {
            fracao(1.0);
            return Ok(c);
        }
        if parar.load(Ordering::Acquire) {
            return Err(crate::instalador::FECHOU.into());
        }
        if let Some(motivo) = e.desistiu() {
            e.matar();
            return Err(motivo);
        }
        if inicio.elapsed() > LIMITE {
            e.matar();
            return Err("o instalador do runtime não terminou em 20 minutos".into());
        }
        if let Some(b) = e.barra() {
            fracao(b);
        } else if carga > 0 {
            let lido = e.lido() + windows_installer.lido();
            if lido > 0 {
                fracao((lido as f64 / carga as f64).min(0.99) as f32);
            }
        }
    }
}

/// A última porcentagem que o DISM escreveu (`[=====   45.3%   ]`, uma por linha, com `\r`).
fn ultima_porcentagem(texto: &str) -> Option<f32> {
    let mut achada = None;
    for (i, _) in texto.match_indices('%') {
        let antes = &texto[..i];
        // O fim da letra que não é número (`k + 1` cortaria uma letra de 2 bytes ao meio).
        let comeco = antes
            .char_indices()
            .rev()
            .find(|&(_, c)| !(c.is_ascii_digit() || c == '.' || c == ','))
            .map_or(0, |(k, c)| k + c.len_utf8());
        if let Ok(n) = antes[comeco..].replace(',', ".").parse::<f32>() {
            if (0.0..=100.0).contains(&n) {
                achada = Some(n / 100.0);
            }
        }
    }
    achada
}

/// Acrescenta um pedaço da saída do DISM ao fim guardado, que fica com os últimos 256 caracteres.
///
/// SÓ ASCII: o DISM em português escreve "Manutenção" e "Versão" na página de código do
/// console, e cada byte acima de 127 virava uma letra de 2 bytes; o corte por posição podia
/// cair no meio dela, e o pânico fechava o Tungsten. Da saída só interessa a porcentagem.
fn guardar_fim(fim: &mut String, pedaco: &[u8]) {
    fim.extend(pedaco.iter().filter(|&&b| b != 0).map(|&b| if b.is_ascii() { b as char } else { '?' }));
    if fim.len() > 512 {
        let corte = fim.len() - 256;
        *fim = fim[corte..].to_string();
    }
}

/// Liga o .NET 3.5, que é um recurso do Windows (vem do Windows Update). A porcentagem é a
/// do próprio DISM, lida da saída dele.
fn ligar_netfx35(parar: &AtomicBool, fracao: &dyn Fn(f32)) -> Result<u32, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    let mut filho = std::process::Command::new(pasta_do_sistema(Bits::X64).join("dism.exe"))
        .args(["/Online", "/Enable-Feature", "/FeatureName:NetFx3", "/All", "/NoRestart"])
        .creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("o DISM não abriu ({e})"))?;
    // O fim do que ele escreveu, lido noutra thread: o cano cheio pararia o DISM.
    let fim = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    if let Some(mut saida) = filho.stdout.take() {
        let fim = fim.clone();
        let _ = std::thread::Builder::new().name("vitrine-dism".into()).spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = saida.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if let Ok(mut f) = fim.lock() {
                    guardar_fim(&mut f, &buf[..n]);
                }
            }
        });
    }
    let inicio = Instant::now();
    loop {
        if let Ok(Some(s)) = filho.try_wait() {
            return Ok(s.code().unwrap_or(1) as u32);
        }
        if parar.load(Ordering::Acquire) {
            return Err(crate::instalador::FECHOU.into());
        }
        if inicio.elapsed() > Duration::from_secs(40 * 60) {
            let _ = filho.kill();
            return Err("o Windows não ligou o .NET 3.5 em 40 minutos".into());
        }
        if let Some(f) = fim.lock().ok().and_then(|f| ultima_porcentagem(&f)) {
            fracao(f);
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
}

fn tirar_do_zip(zip: &Path, nome: &str, destino: &Path) -> Option<PathBuf> {
    let mut arquivo = zip::ZipArchive::new(std::fs::File::open(zip).ok()?).ok()?;
    for i in 0..arquivo.len() {
        let mut e = arquivo.by_index(i).ok()?;
        if e.name().to_ascii_lowercase().rsplit('/').next() == Some(nome) {
            let saida = destino.join(nome);
            let mut f = std::fs::File::create(&saida).ok()?;
            std::io::copy(&mut e, &mut f).ok()?;
            return Some(saida);
        }
    }
    None
}

/// 0 instalou; 1638 e 5100, já havia um mais novo; 3010 e 1641, falta reiniciar (o runtime já
/// serve sem isso).
fn codigo_bom(c: u32) -> bool {
    matches!(c, 0 | 1638 | 1641 | 3010 | 5100)
}

/// Roda o instalador de um runtime em silêncio. `fracao`: a porcentagem dele, de 0 a 1.
fn rodar_instalador(f: Falta, arquivo: &Path, temporaria: &Path, parar: &AtomicBool, fracao: &dyn Fn(f32)) -> Result<(), String> {
    let pasta = arquivo.parent().unwrap_or(temporaria).to_path_buf();
    let msi = |arquivo: &Path| format!("/i \"{}\" /qn /norestart", arquivo.display());
    // O do sistema, pelo caminho inteiro: nenhum `msiexec.exe` de outra pasta entra no lugar.
    let msiexec = pasta_do_sistema(Bits::X64).join("msiexec.exe");
    let tamanho = std::fs::metadata(arquivo).map_or(0, |m| m.len());
    let carga = (tamanho as f64 * LEITURAS) as u64;
    let codigo = match f.runtime {
        Runtime::Vc2005 | Runtime::Vc2008 => rodar(arquivo, "/q", &pasta, parar, carga, fracao)?,
        Runtime::Vc2010 => rodar(arquivo, "/q /norestart", &pasta, parar, carga, fracao)?,
        Runtime::Vc2012 | Runtime::Vc2013 | Runtime::Vc2015 => rodar(arquivo, "/install /quiet /norestart", &pasta, parar, carga, fracao)?,
        Runtime::Xna31 | Runtime::Xna40 | Runtime::PhysX => rodar(&msiexec, &msi(arquivo), &pasta, parar, carga, fracao)?,
        Runtime::OpenAl => rodar(arquivo, "/s", &pasta, parar, tamanho, fracao)?,
        Runtime::NetFx35 => ligar_netfx35(parar, fracao)?,
        Runtime::DirectX => {
            let nome = arquivo.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if nome == "dxsetup.exe" {
                // Lê só os `.cab` do que falta, que ninguém sabe de antemão: a régua é a pasta.
                rodar(arquivo, "/silent", &pasta, parar, crate::instalador::tamanho_da_pasta(&pasta), fracao)?
            } else {
                // O pacote de junho de 2010 se extrai (a primeira metade da barra) e roda o
                // `DXSETUP` de dentro (a segunda).
                let dx = temporaria.join("directx");
                let _ = std::fs::remove_dir_all(&dx);
                std::fs::create_dir_all(&dx).map_err(|e| format!("não consegui criar {}: {e}", dx.display()))?;
                let extraiu = rodar(arquivo, &format!("/Q /T:\"{}\"", dx.display()), &pasta, parar, tamanho, &|x| fracao(x * 0.5))?;
                let setup = dx.join("DXSETUP.exe");
                if extraiu != 0 || !setup.is_file() {
                    return Err(format!("o pacote do DirectX não se extraiu (código {})", extraiu as i32));
                }
                if !assinado_por(&setup, Runtime::DirectX.assinante()) {
                    return Err("o DXSETUP extraído não tem a assinatura da Microsoft".into());
                }
                let pasta_dx = crate::instalador::tamanho_da_pasta(&dx);
                rodar(&setup, "/silent", &dx, parar, pasta_dx, &|x| fracao(0.5 + x * 0.5))?
            }
        }
    };
    if codigo_bom(codigo) {
        Ok(())
    } else {
        Err(format!("o instalador saiu com o código {}", codigo as i32))
    }
}

/// O que a instalação dos runtimes fez.
#[derive(Debug, Default)]
pub struct Relatorio {
    pub instalados: Vec<String>,
    /// (nome, motivo).
    pub falharam: Vec<(String, String)>,
}

/// Instala, em silêncio, cada runtime que falta. `onde`: as pastas em que o jogo e o repack
/// podem ter trazido os instaladores. `passo`: o que dizer na tela, e a fração quando há.
pub fn instalar(exame: &Exame, onde: &[PathBuf], parar: &AtomicBool, passo: &dyn Fn(String, Option<f32>)) -> Relatorio {
    let mut relatorio = Relatorio::default();
    let temporaria = std::env::temp_dir().join(format!("vitrine-runtimes-{}", std::process::id()));
    let quantos = exame.faltam.len();
    for (k, (f, dlls)) in exame.faltam.iter().enumerate() {
        if parar.load(Ordering::Acquire) {
            break;
        }
        // Um anterior pode ter trazido este junto.
        if presente(*f, dlls) {
            continue;
        }
        // Mais de um: a linha diz qual da lista é este.
        let passo = |texto: String, fracao: Option<f32>| {
            passo(if quantos > 1 { format!("{texto} · {} de {quantos}", k + 1) } else { texto }, fracao)
        };
        match instalar_um(*f, dlls, onde, &temporaria, parar, &passo) {
            Ok(()) => {
                crate::piloto::anotar(&format!("[runtimes] instalei {}", f.nome()));
                relatorio.instalados.push(f.nome());
            }
            Err(m) => {
                crate::piloto::anotar(&format!("[runtimes] não instalei {}: {m}", f.nome()));
                if m != crate::instalador::FECHOU {
                    relatorio.falharam.push((f.nome(), m));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&temporaria);
    relatorio
}

fn instalar_um(f: Falta, dlls: &[(String, Bits)], onde: &[PathBuf], temporaria: &Path, parar: &AtomicBool,
    passo: &dyn Fn(String, Option<f32>)) -> Result<(), String> {
    let quem = f.runtime.assinante();
    let mut motivo = String::new();
    let instalando = format!("instalando {}, que o jogo pede", f.nome());
    let andando = |x: f32| passo(instalando.clone(), Some(x));
    // Primeiro o que veio com o jogo: sem download.
    if let Some(local) = do_jogo(f, onde) {
        if assinado_por(&local, quem) {
            passo(instalando.clone(), Some(0.0));
            match rodar_instalador(f, &local, temporaria, parar, &andando) {
                Ok(()) if presente(f, dlls) => return Ok(()),
                Ok(()) => motivo = format!("o instalador que veio com o jogo ({}) não resolveu", local.display()),
                Err(m) if m == crate::instalador::FECHOU => return Err(m),
                Err(m) => motivo = m,
            }
        } else {
            motivo = format!("o instalador que veio com o jogo ({}) não tem a assinatura de {quem}", local.display());
        }
        crate::piloto::anotar(&format!("[runtimes] {}: {motivo}; vou pelo oficial", f.nome()));
    }
    if f.runtime == Runtime::NetFx35 {
        let ligando = format!("ligando o {} no Windows, que o jogo pede (pode demorar)", f.nome());
        passo(ligando.clone(), Some(0.0));
        let codigo = ligar_netfx35(parar, &|x| passo(ligando.clone(), Some(x)))?;
        return if codigo_bom(codigo) && presente(f, dlls) {
            Ok(())
        } else {
            Err(format!("o Windows não ligou o recurso (código {})", codigo as i32))
        };
    }
    let Some(of) = oficial(f) else {
        return Err(if motivo.is_empty() { "não sei de onde baixar".into() } else { motivo });
    };
    std::fs::create_dir_all(temporaria).map_err(|e| format!("não consegui criar {}: {e}", temporaria.display()))?;
    let baixado = temporaria.join(of.arquivo);
    let rotulo = format!("baixando {}, que o jogo pede", f.nome());
    passo(rotulo.clone(), Some(0.0));
    baixar(of.url, &baixado, parar, &|fracao| passo(rotulo.clone(), Some(fracao)))?;
    let instalador = if f.runtime == Runtime::OpenAl {
        tirar_do_zip(&baixado, "oalinst.exe", temporaria).ok_or("o pacote do OpenAL veio sem o oalinst.exe")?
    } else {
        baixado
    };
    if !assinado_por(&instalador, quem) {
        let _ = std::fs::remove_file(&instalador);
        return Err(format!("o arquivo baixado não tem a assinatura digital de {quem}: não rodei"));
    }
    passo(instalando.clone(), Some(0.0));
    rodar_instalador(f, &instalador, temporaria, parar, &andando)?;
    if presente(f, dlls) {
        Ok(())
    } else {
        Err("o instalador oficial terminou e o runtime continua faltando".into())
    }
}

/* ------------------------------------------------------------------ */
/* Testes                                                             */
/* ------------------------------------------------------------------ */

#[cfg(test)]
mod tests {
    use super::*;

    /// Ao vivo, COMO ADMINISTRADOR: `VITRINE_RT_ARQUIVO`, o instalador de um Visual C++ 2010 de
    /// 32 bits (de preferência um que o PC já tem: ele só confere e repara). Mostra a
    /// porcentagem que a aba Downloads receberia enquanto ele roda.
    #[test]
    #[ignore]
    fn porcentagem_de_um_runtime_de_verdade() {
        let arquivo = PathBuf::from(std::env::var("VITRINE_RT_ARQUIVO").expect("VITRINE_RT_ARQUIVO"));
        let parar = AtomicBool::new(false);
        let vistas = std::sync::Mutex::new(Vec::<u32>::new());
        let inicio = Instant::now();
        let falta = Falta { runtime: Runtime::Vc2010, bits: Bits::X86 };
        let r = rodar_instalador(falta, &arquivo, &std::env::temp_dir(), &parar, &|x| {
            let pct = (x * 100.0).round() as u32;
            let mut v = vistas.lock().unwrap();
            if v.last() != Some(&pct) {
                println!("{:>6.1} s  {pct:>3}%", inicio.elapsed().as_secs_f32());
                v.push(pct);
            }
        });
        let v = vistas.into_inner().unwrap();
        println!("{r:?} em {:.1} s; {} porcentagens", inicio.elapsed().as_secs_f32(), v.len());
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(v.last(), Some(&100), "{v:?}");
    }

    #[test]
    fn porcentagem_do_dism() {
        // Como ele escreve num cano (medido: `/AnalyzeComponentStore`, que só lê).
        let saida = "\r\nDeployment Image Servicing and Management tool\r\nVersion: 10.0.26100.9549\r\n\r\n\
                     Image Version: 10.0.26300.9711\r\n\r\n\r[==                         4.7%                           ] \r\n\
                     \r[===========================56.1%                          ] \r\n";
        let perto = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-4);
        assert!(perto(ultima_porcentagem(saida), 0.561));
        assert!(perto(ultima_porcentagem("\r[==========================100.0%==========================] \r\n"), 1.0));
        // Num Windows em português, a vírgula.
        assert!(perto(ultima_porcentagem("\r[=========   45,3%    ] "), 0.453));
        // Nada que seja porcentagem: versões, variáveis, o que passa de 100.
        assert_eq!(ultima_porcentagem("Version: 10.0.26100.9549\r\n%TEMP%\r\n"), None);
        assert_eq!(ultima_porcentagem("150%"), None);
        assert_eq!(ultima_porcentagem(""), None);
        // Letra de 2 bytes colada no número: o corte cai depois dela, não no meio.
        assert_eq!(ultima_porcentagem("Opera\u{e7}\u{e3}o45%"), Some(0.45));
        assert_eq!(ultima_porcentagem("\u{e3}%"), None);
    }

    #[test]
    fn o_instalador_do_jogo_e_achado_pelo_nome() {
        let raiz = std::env::temp_dir().join(format!("vitrine-rt-do-jogo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let redist = raiz.join("_CommonRedist").join("OpenAL");
        std::fs::create_dir_all(&redist).unwrap();
        for i in 0..50 {
            std::fs::write(raiz.join(format!("dado{i}.pak")), b"x").unwrap();
        }
        std::fs::write(redist.join("oalinst.exe"), b"MZ").unwrap();
        // Um vcredist sem recurso de versão não passa pela versão.
        std::fs::write(redist.join("vcredist_x64.exe"), b"MZ").unwrap();
        let onde = [raiz.clone()];
        assert_eq!(do_jogo(Falta::new(Runtime::OpenAl, Bits::X86), &onde), Some(redist.join("oalinst.exe")));
        assert_eq!(do_jogo(Falta::new(Runtime::Vc2010, Bits::X64), &onde), None);
        assert_eq!(do_jogo(Falta::new(Runtime::DirectX, Bits::X86), &onde), None);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O DISM em português escreve acentos na página de código do console (850): o fim
    /// guardado não pode quebrar em nenhum tamanho de leitura, e a porcentagem continua lá.
    #[test]
    fn a_saida_do_dism_em_portugues_nao_quebra_o_corte() {
        let mut saida = b"\r\nFerramenta de Gerenciamento e Manuten\x87\xc6o de Imagens de Implanta\x87\xc6o\r\nVers\xc6o: 10.0.26100.1\r\n\r\n".to_vec();
        // Linhas de tamanhos diferentes: com todas do mesmo tamanho, o corte antigo caía sempre
        // no começo de uma letra e o teste passava no código quebrado.
        for i in 0..12 {
            saida.extend_from_slice(format!("Habilitando o(s) recurso(s) {i}\r\n").as_bytes());
            saida.extend_from_slice(b"Opera\x87\xc6o conclu\xa1da com \x88xito.\r\n");
        }
        saida.extend_from_slice(b"\r[===========================56,1%                          ] \r\n");
        for passo in 1..=64 {
            let mut fim = String::new();
            for pedaco in saida.chunks(passo) {
                guardar_fim(&mut fim, pedaco);
                assert!(fim.len() <= 512 + passo);
            }
            assert!(fim.is_ascii());
            assert!((ultima_porcentagem(&fim).unwrap() - 0.561).abs() < 1e-4, "passo {passo}");
        }
    }

    #[test]
    fn cada_dll_no_seu_runtime() {
        assert_eq!(runtime_da_dll("MSVCR100.dll"), Some(Runtime::Vc2010));
        assert_eq!(runtime_da_dll("msvcp120.dll"), Some(Runtime::Vc2013));
        assert_eq!(runtime_da_dll("msvcp110.dll"), Some(Runtime::Vc2012));
        assert_eq!(runtime_da_dll("VCRUNTIME140_1.dll"), Some(Runtime::Vc2015));
        assert_eq!(runtime_da_dll("msvcp140_atomic_wait.dll"), Some(Runtime::Vc2015));
        assert_eq!(runtime_da_dll("mfc140u.dll"), Some(Runtime::Vc2015));
        assert_eq!(runtime_da_dll("mfcm90u.dll"), Some(Runtime::Vc2008));
        assert_eq!(runtime_da_dll("MSVCR80.dll"), Some(Runtime::Vc2005));
        assert_eq!(runtime_da_dll("vcomp.dll"), Some(Runtime::Vc2005));
        assert_eq!(runtime_da_dll("vcomp120.dll"), Some(Runtime::Vc2013));
        // Depuração e as do próprio Windows: de runtime nenhum.
        assert_eq!(runtime_da_dll("msvcr100d.dll"), None);
        assert_eq!(runtime_da_dll("vcruntime140d.dll"), None);
        assert_eq!(runtime_da_dll("msvcrt.dll"), None);
        assert_eq!(runtime_da_dll("mfc42.dll"), None);
        assert_eq!(runtime_da_dll("atl.dll"), None);
        assert_eq!(runtime_da_dll("msvcp60.dll"), None);
        // O DirectX que o Windows não traz, e o que ele traz.
        assert_eq!(runtime_da_dll("d3dx9_43.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("D3DX11_43.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("d3dx10.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("XINPUT1_3.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("xaudio2_7.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("X3DAudio1_7.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("d3dcompiler_43.dll"), Some(Runtime::DirectX));
        assert_eq!(runtime_da_dll("xinput1_4.dll"), None);
        assert_eq!(runtime_da_dll("xinput9_1_0.dll"), None);
        assert_eq!(runtime_da_dll("xaudio2_9.dll"), None);
        assert_eq!(runtime_da_dll("d3dcompiler_47.dll"), None);
        assert_eq!(runtime_da_dll("d3d9.dll"), None);
        assert_eq!(runtime_da_dll("d3dx9d_43.dll"), None);
        assert_eq!(runtime_da_dll("OpenAL32.dll"), Some(Runtime::OpenAl));
        assert_eq!(runtime_da_dll("PhysXLoader.dll"), Some(Runtime::PhysX));
        // O PhysX novo (3, 4, 5) vem com o jogo: não é o de sistema.
        assert_eq!(runtime_da_dll("PhysX3_x64.dll"), None);
        assert_eq!(runtime_da_dll("steam_api.dll"), None);
    }

    #[test]
    fn nomes_na_tela() {
        assert_eq!(Falta::new(Runtime::Vc2010, Bits::X86).nome(), "Visual C++ 2010 (32 bits)");
        assert_eq!(Falta::new(Runtime::Vc2015, Bits::X64).nome(), "Visual C++ 2015-2022 (64 bits)");
        // O DirectX instala as duas arquiteturas de uma vez: uma falta só.
        assert_eq!(Falta::new(Runtime::DirectX, Bits::X64), Falta::new(Runtime::DirectX, Bits::X86));
        assert_eq!(Falta::new(Runtime::DirectX, Bits::X64).nome(), "DirectX 9 (junho de 2010)");
    }

    /// Um executável mínimo com uma tabela de importação de verdade.
    pub(crate) fn exe_que_importa(bits: Bits, dlls: &[&str], atrasadas: &[&str]) -> Vec<u8> {
        let mut f = vec![0u8; 0x400];
        f[..2].copy_from_slice(b"MZ");
        f[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        let pe = 0x80;
        f[pe..pe + 4].copy_from_slice(b"PE\0\0");
        let maquina: u16 = if bits == Bits::X64 { 0x8664 } else { 0x14c };
        f[pe + 4..pe + 6].copy_from_slice(&maquina.to_le_bytes());
        f[pe + 6..pe + 8].copy_from_slice(&1u16.to_le_bytes());
        let (magia, tam_opcional): (u16, u16) = if bits == Bits::X64 { (0x20b, 240) } else { (0x10b, 224) };
        f[pe + 20..pe + 22].copy_from_slice(&tam_opcional.to_le_bytes());
        let opc = pe + 24;
        f[opc..opc + 2].copy_from_slice(&magia.to_le_bytes());
        f[opc + 60..opc + 64].copy_from_slice(&0x200u32.to_le_bytes());
        let (dirs, quantos) = if bits == Bits::X64 { (opc + 112, opc + 108) } else { (opc + 96, opc + 92) };
        f[quantos..quantos + 4].copy_from_slice(&16u32.to_le_bytes());
        // Uma seção: RVA 0x1000, no arquivo em 0x400.
        let s = opc + tam_opcional as usize;
        f[s..s + 5].copy_from_slice(b".idat");
        f[s + 8..s + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        f[s + 12..s + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        f[s + 16..s + 20].copy_from_slice(&0x1000u32.to_le_bytes());
        f[s + 20..s + 24].copy_from_slice(&0x400u32.to_le_bytes());
        let mut secao = vec![0u8; 0x1000];
        // Os nomes a partir de 0x800 da seção.
        let mut nomes = 0x800usize;
        let mut nome_rva = |secao: &mut Vec<u8>, dll: &str| -> u32 {
            secao[nomes..nomes + dll.len()].copy_from_slice(dll.as_bytes());
            let rva = 0x1000 + nomes as u32;
            nomes += dll.len() + 1;
            rva
        };
        for (i, dll) in dlls.iter().enumerate() {
            let rva = nome_rva(&mut secao, dll);
            secao[i * 20 + 12..i * 20 + 16].copy_from_slice(&rva.to_le_bytes());
            secao[i * 20 + 16..i * 20 + 20].copy_from_slice(&0x1F00u32.to_le_bytes());
        }
        f[dirs + 8..dirs + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        f[dirs + 12..dirs + 16].copy_from_slice(&(((dlls.len() + 1) * 20) as u32).to_le_bytes());
        if !atrasadas.is_empty() {
            let inicio = 0x400usize;
            for (i, dll) in atrasadas.iter().enumerate() {
                let rva = nome_rva(&mut secao, dll);
                let d = inicio + i * 32;
                secao[d..d + 4].copy_from_slice(&1u32.to_le_bytes());
                secao[d + 4..d + 8].copy_from_slice(&rva.to_le_bytes());
            }
            f[dirs + 13 * 8..dirs + 13 * 8 + 4].copy_from_slice(&(0x1000u32 + inicio as u32).to_le_bytes());
            f[dirs + 13 * 8 + 4..dirs + 13 * 8 + 8].copy_from_slice(&(((atrasadas.len() + 1) * 32) as u32).to_le_bytes());
        }
        f.extend(secao);
        f
    }

    #[test]
    fn le_a_tabela_de_importacao_e_acha_o_que_falta() {
        let pasta = std::env::temp_dir().join(format!("vitrine-runtimes-teste-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        // O jogo de 32 bits pede o kernel32 (o Windows tem), a DLL dele (ao lado), uma DLL que não
        // existe em lugar nenhum e não é de runtime, e uma que só ele usa quando precisa.
        let exe = pasta.join("Jogo.exe");
        std::fs::write(&exe, exe_que_importa(Bits::X86, &["KERNEL32.dll", "motor.dll", "sumiu_do_repack.dll"], &["opcional_qualquer.dll"])).unwrap();
        // A DLL do jogo pede o Visual C++ de depuração (nenhum redistribuível traz) e uma do
        // DirectX com um nome que não existe (`d3dx9_99`): um falso "d3dx9" que o Windows não tem.
        std::fs::write(pasta.join("motor.dll"), exe_que_importa(Bits::X86, &["d3dx9_99.dll", "msvcr100d.dll", "USER32.dll"], &[])).unwrap();
        let m = ler_modulo(&exe).unwrap();
        assert_eq!(m.bits, Bits::X86);
        assert_eq!(
            m.importa,
            vec![("KERNEL32.dll".into(), false), ("motor.dll".into(), false), ("sumiu_do_repack.dll".into(), false), ("opcional_qualquer.dll".into(), true)]
        );
        let exame = examinar(&exe);
        assert_eq!(exame.faltam.keys().copied().collect::<Vec<_>>(), vec![Falta::new(Runtime::DirectX, Bits::X86)]);
        assert_eq!(exame.faltam[&Falta::new(Runtime::DirectX, Bits::X86)], vec![("d3dx9_99.dll".to_string(), Bits::X86)]);
        // O que não é de runtime vai para o diário; o atrasado que falta, não.
        assert_eq!(exame.ausentes, vec!["sumiu_do_repack.dll".to_string(), "msvcr100d.dll".to_string()]);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn jogo_de_64_bits_procura_na_pasta_de_64() {
        let pasta = std::env::temp_dir().join(format!("vitrine-runtimes-teste64-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let exe = pasta.join("Jogo64.exe");
        std::fs::write(&exe, exe_que_importa(Bits::X64, &["KERNEL32.dll", "api-ms-win-crt-runtime-l1-1-0.dll", "ucrtbase.dll"], &[])).unwrap();
        let exame = examinar(&exe);
        assert!(exame.faltam.is_empty(), "{exame:?}");
        assert!(exame.ausentes.is_empty(), "{exame:?}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn o_jogo_inteiro_e_examinado_menos_o_que_nao_e_jogo() {
        let pasta = std::env::temp_dir().join(format!("vitrine-runtimes-unreal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let win64 = pasta.join("Jogo").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::create_dir_all(pasta.join("_CommonRedist").join("DirectX")).unwrap();
        // O lançador da raiz (o atalho) não pede nada; o jogo de verdade, lá dentro, pede
        // o DirectX de 2010. O redistribuível e o desinstalador não são o jogo.
        let lancador = pasta.join("Jogo.exe");
        std::fs::write(&lancador, exe_que_importa(Bits::X64, &["KERNEL32.dll"], &[])).unwrap();
        std::fs::write(win64.join("Jogo-Win64-Shipping.exe"), exe_que_importa(Bits::X64, &["KERNEL32.dll", "XAPOFX1_97.dll"], &[])).unwrap();
        std::fs::write(pasta.join("_CommonRedist").join("DirectX").join("quem.exe"), exe_que_importa(Bits::X86, &["d3dx9_96.dll"], &[])).unwrap();
        std::fs::write(pasta.join("unins000.exe"), exe_que_importa(Bits::X86, &["d3dx9_95.dll"], &[])).unwrap();
        std::fs::write(pasta.join("vcredist_x86.exe"), exe_que_importa(Bits::X86, &["d3dx9_94.dll"], &[])).unwrap();
        assert!(examinar(&lancador).faltam.is_empty(), "só o lançador não acha nada");
        let exame = examinar_jogo(&pasta, Some(&lancador));
        assert_eq!(exame.faltam.keys().copied().collect::<Vec<_>>(), vec![Falta::new(Runtime::DirectX, Bits::X64)]);
        assert_eq!(exame.faltam[&Falta::new(Runtime::DirectX, Bits::X64)], vec![("xapofx1_97.dll".to_string(), Bits::X64)]);
        // A mesma DLL pedida por dois executáveis conta uma vez.
        std::fs::write(win64.join("Jogo-Win64-Test.exe"), exe_que_importa(Bits::X64, &["XAPOFX1_97.dll"], &[])).unwrap();
        let exame = examinar_jogo(&pasta, None);
        assert_eq!(exame.faltam[&Falta::new(Runtime::DirectX, Bits::X64)].len(), 1);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn instalador_que_veio_com_o_jogo_pelo_nome() {
        assert_eq!(bits_do_nome("vcredist_x64.exe"), Some(Bits::X64));
        assert_eq!(bits_do_nome("vc_redist.x86.exe"), Some(Bits::X86));
        assert_eq!(bits_do_nome("vcredist.exe"), None);
        assert!(codigo_bom(0) && codigo_bom(3010) && codigo_bom(1638) && codigo_bom(5100));
        assert!(!codigo_bom(1603) && !codigo_bom(1));
    }

    /// Grava um executável sintético para os testes ao vivo: `VITRINE_GERAR` é o caminho,
    /// `VITRINE_GERAR_DLLS` as DLLs (separadas por vírgula), `VITRINE_GERAR_BITS` 32 ou 64.
    #[test]
    #[ignore]
    fn gerar_executavel_de_teste() {
        let caminho = PathBuf::from(std::env::var("VITRINE_GERAR").expect("VITRINE_GERAR"));
        let dlls = std::env::var("VITRINE_GERAR_DLLS").expect("VITRINE_GERAR_DLLS");
        let bits = if std::env::var("VITRINE_GERAR_BITS").as_deref() == Ok("64") { Bits::X64 } else { Bits::X86 };
        let lista: Vec<&str> = dlls.split(',').filter(|d| !d.is_empty()).collect();
        std::fs::write(&caminho, exe_que_importa(bits, &lista, &[])).unwrap();
        println!("{caminho:?}: {:#?}", examinar(&caminho));
    }

    /// O que o jogo instalado em cada pasta de `VITRINE_PASTAS` (separadas por `;`) pede e o
    /// Windows não tem, sem instalar nada.
    #[test]
    #[ignore]
    fn exame_de_jogos_instalados() {
        for pasta in std::env::var("VITRINE_PASTAS").expect("VITRINE_PASTAS").split(';').filter(|p| !p.is_empty()) {
            let exame = examinar_jogo(Path::new(pasta), None);
            println!("{pasta}: faltam {:?} · ausentes {:?}", exame.faltam, exame.ausentes);
        }
    }

    /// Confere a assinatura de um arquivo de verdade (`VITRINE_ASSINADO`, `VITRINE_ASSINANTE`).
    #[test]
    #[ignore]
    fn assinatura_de_verdade() {
        let arquivo = PathBuf::from(std::env::var("VITRINE_ASSINADO").expect("VITRINE_ASSINADO"));
        let quem = std::env::var("VITRINE_ASSINANTE").unwrap_or_else(|_| "Microsoft Corporation".into());
        println!("signatário: {:?}", nome_do_signatario(&arquivo));
        assert!(assinado_por(&arquivo, &quem));
        assert!(!assinado_por(&arquivo, "Outra Empresa"));
    }

    /// O exame de um jogo de verdade (`VITRINE_JOGO`), e a instalação do que falta quando
    /// `VITRINE_INSTALAR_RUNTIMES=1` (instala de verdade neste PC).
    #[test]
    #[ignore]
    fn runtimes_de_um_jogo_de_verdade() {
        let exe = PathBuf::from(std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO"));
        let exame = examinar(&exe);
        println!("{exame:#?}");
        if std::env::var("VITRINE_INSTALAR_RUNTIMES").as_deref() == Ok("1") {
            let parar = AtomicBool::new(false);
            let onde = vec![exe.parent().unwrap().to_path_buf()];
            let r = instalar(&exame, &onde, &parar, &|texto, fracao| println!("{texto} {fracao:?}"));
            println!("{r:#?}");
            assert!(r.falharam.is_empty());
            assert!(examinar(&exe).faltam.is_empty());
        }
    }
}
