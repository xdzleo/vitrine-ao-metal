//! O DLSS 5 na ficha do jogo: pôr e tirar, sem outro programa.
//!
//! O que se põe é o GITC Uplift (github.com/ghostinthecamera/GITC-Uplift, licença MIT), um add-on do
//! ReShade que serve a quase todo jogo de DirectX 9 a 12, OpenGL e Vulkan, com DLSS ou sem. São quatro peças,
//! cada uma baixada de quem a publica e nenhuma embutida aqui: o ReShade (reshade.me), o Uplift, a
//! `nvngx_dlssnr.dll` da NVIDIA e, só em jogo sem DLSS, o Launchpad do iMMERSE, que calcula o
//! movimento da imagem (a licença dele não deixa redistribuir: vem sempre do repositório do autor).
//!
//! - Tudo é baixado e conferido ANTES de tocar na pasta do jogo.
//! - O que entrou fica anotado em `GITC-Uplift\matrix.txt`. Remover tira só o que está ali; um
//!   DLSS 5 posto por outro programa fica como está.
//! - Mod em jogo com anti-cheat bane a conta: quem tem um não recebe.

use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::dlss5::{self, Familia, AJUDANTE};
use crate::renodx::{self, rede::Cliente, Jogo};

/// O que a ficha mostra.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    /// O jogo consultado. Vazio: a resposta ainda não veio.
    pub alvo: String,
    /// O mod de DLSS 5 que está na pasta do jogo.
    pub instalado: Option<Familia>,
    /// Foi este programa que o pôs.
    pub nosso: bool,
    /// Por que não dá.
    pub aviso: String,
    /// O resultado do último pôr ou tirar.
    pub mensagem: String,
    exe: Option<PathBuf>,
}

/// O que apertar a linha faz agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faz { Nada, Instalar, Remover }

/// Quanto do download já veio, em %. `PARADO`: nada baixando.
static BAIXADO: AtomicU32 = AtomicU32::new(PARADO);
const PARADO: u32 = u32::MAX;

impl Estado {
    pub fn faz(&self) -> Faz {
        if self.alvo.is_empty() { return Faz::Nada; }
        match self.instalado {
            Some(_) if self.nosso => Faz::Remover,
            Some(_) => Faz::Nada,
            None if self.aviso.is_empty() && self.exe.is_some() => Faz::Instalar,
            None => Faz::Nada,
        }
    }

    /// O título e o detalhe da linha.
    pub fn linha(&self, ocupado: bool) -> (String, String) {
        let (t, d) = if self.alvo.is_empty() { ("DLSS 5", "Conferindo a pasta do jogo…".to_string()) }
            else if ocupado && self.instalado.is_some() { ("Removendo o DLSS 5…", "Tirando o mod da pasta do jogo".into()) }
            else if ocupado {
                let p = BAIXADO.load(Ordering::Relaxed);
                ("Instalando o DLSS 5…", if p == PARADO { "Pondo o mod na pasta do jogo".into() } else { format!("Baixando a parte da NVIDIA · {p}%") })
            }
            else if let Some(f) = self.instalado {
                if self.nosso { ("Remover DLSS 5", "Instalado · com o jogo aberto, ajuste no menu rápido".into()) }
                else { ("DLSS 5", format!("{} · posto por outro programa · com o jogo aberto, ajuste no menu rápido", f.nome())) }
            }
            else if !self.aviso.is_empty() { ("DLSS 5", self.aviso.clone()) }
            else { ("Instalar DLSS 5", "A imagem refeita pela IA da NVIDIA · só para um jogador · pesa na placa de vídeo".into()) };
        (t.into(), d)
    }
}

pub enum Comando { Consultar(Jogo), Instalar(Jogo), Remover(Jogo) }

pub struct Servico { tx: std::sync::mpsc::Sender<Comando>, rx: std::sync::mpsc::Receiver<Estado> }

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = std::sync::mpsc::channel::<Comando>();
        let (saida, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("matrix-dlss5-ficha".into()).spawn(move || for c in entrada {
            let estado = match c {
                Comando::Consultar(j) => consultar(&j),
                Comando::Instalar(j) => mexer(&j, Faz::Instalar),
                Comando::Remover(j) => mexer(&j, Faz::Remover),
            };
            if saida.send(estado).is_err() { break; }
            crate::wake::notify();
        });
        Self { tx, rx }
    }
    pub fn send(&self, c: Comando) { let _ = self.tx.send(c); }
    pub fn poll(&self) -> Option<Estado> { self.rx.try_recv().ok() }
}

fn consultar(j: &Jogo) -> Estado {
    let mut e = Estado { alvo: j.alvo.clone(), ..Default::default() };
    if j.loja_xbox { e.aviso = "Jogo da loja do Xbox: o pacote é fechado e não aceita o mod".into(); return e; }
    e.exe = j.pasta.as_deref().and_then(|p| renodx::executavel_do_jogo(p, &j.nome, j.exe.as_deref())).or_else(|| j.exe.clone().filter(|x| x.is_file()));
    let Some(dir) = e.exe.as_deref().and_then(Path::parent) else { e.aviso = "Não achei o executável do jogo".into(); return e };
    e.nosso = anotacao(dir).is_file();
    e.instalado = dlss5::achar(dir).map(|a| a.familia).or(e.nosso.then_some(Familia::Uplift));
    if e.instalado.is_none() {
        if let Some(nome) = anti_cheat(&[j.pasta.as_deref(), Some(dir)]) { e.aviso = format!("O jogo tem {nome}: um mod destes pode banir a sua conta"); }
        else if placa_rtx().is_none() { e.aviso = "Precisa de uma placa de vídeo NVIDIA RTX".into(); }
    }
    e
}

/// O anti-cheat do jogo, pelos nomes na pasta dele e nas de dentro.
fn anti_cheat(pastas: &[Option<&Path>]) -> Option<&'static str> {
    fn marca(n: &str) -> Option<&'static str> {
        let m = crate::jogo_sem_foco::PROTECTED.lines().map(str::trim).find(|m| !m.is_empty() && !m.starts_with('#') && n.contains(m))?;
        Some(match m { "easyanticheat" | "easy_anti_cheat" | "start_protected_game" => "Easy Anti-Cheat", "battleye" | "beservice" | "beclient" => "BattlEye", _ => "anti-cheat" })
    }
    fn olha(p: &Path, fundo: u32) -> Option<&'static str> {
        let mut dentro = Vec::new();
        for e in std::fs::read_dir(p).ok()?.flatten() {
            if let Some(nome) = marca(&e.file_name().to_string_lossy().to_lowercase()) { return Some(nome); }
            if fundo > 0 && e.file_type().is_ok_and(|t| t.is_dir()) { dentro.push(e.path()); }
        }
        dentro.iter().find_map(|d| olha(d, fundo - 1))
    }
    pastas.iter().flatten().find_map(|p| olha(p, 1))
}

/// A melhor placa RTX do PC, pela geração (50, 40…). 0: RTX de nome que não se conhece.
fn placa_rtx() -> Option<u32> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let fabrica = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    (0..16).map_while(|n| unsafe { fabrica.EnumAdapters1(n) }.ok()).filter_map(|p| unsafe { p.GetDesc1() }.ok()).filter(|d| d.VendorId == 0x10de)
        .filter_map(|d| geracao(&String::from_utf16_lossy(&d.Description))).max()
}

fn geracao(nome: &str) -> Option<u32> {
    let resto = nome.split("RTX").nth(1)?;
    let numero: String = resto.trim_start().chars().take_while(char::is_ascii_digit).collect();
    // As de trabalho ("RTX 6000 Ada", "RTX PRO 6000") não seguem a conta das GeForce.
    Some(if nome.contains("GeForce") { numero.parse::<u32>().map_or(0, |n| n / 100) } else { 0 })
}

/* ------------------------------------------------------------------ */
/* As peças                                                            */
/* ------------------------------------------------------------------ */

const ADDON64: &str = "gitc-uplift.addon64";
const ADDON32: &str = "gitc-uplift.addon32";
const DO_UPLIFT: [&str; 5] = [ADDON64, ADDON32, AJUDANTE, "Uplift.fx", "UpliftMask.fx"];
/// Os nomes das versões antigas: dois add-ons do mesmo mod brigam.
const ANTIGOS: [&str; 3] = ["uplift.addon64", "uplift.addon32", "uplift-helper64.exe"];
/// Onde o Uplift procura a DLL da NVIDIA (e não ao lado do executável).
const PASTA: &str = "GITC-Uplift";
const NR: &str = "nvngx_dlssnr.dll";

/// Uma versão conhecida e conferida, para quando o GitHub não disser qual é a mais nova.
const UPLIFT_CERTO: (&str, &str, &str) = ("2.1.0", "https://github.com/ghostinthecamera/GITC-Uplift/releases/download/v2.1.0/GITC-Uplift-2.1.0.zip", "f10f4a6d5f6c1b41b19971172d5b69d26cad5ad70afa1e2c2d433097672d73e9");
const UPLIFT_NOVO: &str = "https://api.github.com/repos/ghostinthecamera/GITC-Uplift/releases/latest";
const LAUNCHPAD: &str = "https://github.com/martymcmodding/iMMERSE/archive/refs/heads/main.zip";

struct DllNr { pasta: &'static str, url: &'static str, tamanho: u64, sha: &'static str }
/// A original, assinada pela NVIDIA: para as RTX 50.
const NR_50: DllNr = DllNr { pasta: "310.9.16-nvidia", url: "https://github.com/RankFTW/rhi-repo/releases/download/dlssnr-310.9.16-nvidia/nvngx_dlssnr_310.9.16-nvidia.zip", tamanho: 266_424_944, sha: "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f" };
/// A mesma, adaptada pela comunidade (sem assinatura) para as RTX 20, 30 e 40.
const NR_TODAS: DllNr = DllNr { pasta: "310.9.16-todas", url: "https://github.com/RankFTW/rhi-repo/releases/download/dlssnr-310.9.16/nvngx_dlssnr_310.9.16.zip", tamanho: 276_162_560, sha: "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed" };

fn local() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir) }
fn guardados() -> PathBuf { local().join("Vitrine").join("dlss5") }

fn sha256(arquivo: &Path) -> Option<String> {
    use sha2::Digest;
    let mut f = std::fs::File::open(arquivo).ok()?;
    let (mut soma, mut b) = (sha2::Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut b).ok()?;
        if n == 0 { break; }
        soma.update(&b[..n]);
    }
    Some(soma.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Baixa um zip, confere, tira dele os arquivos conhecidos e só então a pasta passa a existir.
/// `quais` diz onde cada um fica; o que ela não conhece não sai do zip.
fn zip_para(url: &str, sha: Option<&str>, fim: &Path, quais: impl Fn(&str) -> Option<PathBuf>, passo: impl FnMut(u64, u64)) -> Result<(), String> {
    let grava = |e: std::io::Error| format!("gravar o download: {e}");
    let mut tmp = fim.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(grava)?;
    let r = (|| {
        let arquivo = tmp.join("baixado.zip");
        let veio = Cliente::novo().ok_or("sem rede")?.baixar(url, &arquivo, passo)?;
        if sha.is_some_and(|s| !s.eq_ignore_ascii_case(&veio)) { return Err("o download não é o que o autor publicou".to_string()); }
        let mut z = zip::ZipArchive::new(std::fs::File::open(&arquivo).map_err(grava)?).map_err(|_| "o download veio estragado".to_string())?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|_| "o download veio estragado".to_string())?;
            let Some(para) = quais(&f.name().replace('\\', "/")).map(|p| tmp.join(p)) else { continue };
            if let Some(d) = para.parent() { std::fs::create_dir_all(d).map_err(grava)?; }
            std::io::copy(&mut f, &mut std::fs::File::create(&para).map_err(grava)?).map_err(grava)?;
        }
        drop(z);
        std::fs::remove_file(&arquivo).map_err(grava)?;
        let _ = std::fs::remove_dir_all(fim);
        std::fs::rename(&tmp, fim).map_err(grava)
    })();
    if r.is_err() { let _ = std::fs::remove_dir_all(&tmp); }
    r
}

/// O endereço, a versão e a soma do Uplift mais novo, pela resposta do GitHub.
fn mais_novo(json: &str) -> Option<(String, String, String)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let versao = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if !versao.starts_with(|c: char| c.is_ascii_digit()) || !versao.chars().all(|c| c.is_ascii_digit() || c == '.') { return None; }
    v["assets"].as_array()?.iter().find_map(|a| {
        let (nome, url) = (a["name"].as_str()?, a["browser_download_url"].as_str()?);
        if !nome.starts_with("GITC-Uplift") || !nome.ends_with(".zip") || !url.starts_with("https://github.com/ghostinthecamera/") { return None; }
        Some((versao.clone(), url.to_string(), a["digest"].as_str()?.strip_prefix("sha256:")?.to_string()))
    })
}

/// A pasta com o Uplift pronto para copiar, e a versão dele.
fn uplift_pronto() -> Result<(PathBuf, String), String> {
    let raiz = guardados().join("uplift");
    let inteira = |d: &Path| DO_UPLIFT.iter().all(|f| d.join(f).is_file());
    let numero = |v: &str| v.split('.').filter_map(|x| x.parse().ok()).collect::<Vec<u32>>();
    let novo = Cliente::novo().and_then(|c| c.texto(UPLIFT_NOVO, None)).and_then(|t| mais_novo(&t));
    let guardada = || std::fs::read_dir(&raiz).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| inteira(d))
        .filter_map(|d| { let v = d.file_name()?.to_string_lossy().into_owned(); Some((numero(&v), d, v)) }).max().map(|(_, d, v)| (d, v));
    if novo.is_none() { if let Some(g) = guardada() { return Ok(g); } }
    let (versao, url, sha) = novo.unwrap_or_else(|| (UPLIFT_CERTO.0.into(), UPLIFT_CERTO.1.into(), UPLIFT_CERTO.2.into()));
    let fim = raiz.join(&versao);
    if inteira(&fim) { return Ok((fim, versao)); }
    let r = zip_para(&url, Some(&sha), &fim, |n| { let n = n.rsplit('/').next()?; DO_UPLIFT.iter().find(|f| f.eq_ignore_ascii_case(n)).map(PathBuf::from) }, |_, _| {});
    if r.is_ok() {
        if inteira(&fim) { return Ok((fim, versao)); }
        let _ = std::fs::remove_dir_all(&fim);
    }
    // A internet falhou, ou o autor mudou os nomes de dentro: serve a que já se tinha.
    guardada().ok_or_else(|| r.err().unwrap_or_else(|| "a versão nova do Uplift mudou por dentro".into()))
}

/// A DLL da NVIDIA para esta placa. Uma cópia igual, de outro programa daqui, poupa o download.
fn nr_pronta(geracao: u32) -> Result<PathBuf, String> {
    let qual = if geracao >= 50 { &NR_50 } else { &NR_TODAS };
    let fim = guardados().join("nvidia").join(qual.pasta);
    let dll = fim.join(NR);
    let igual = |p: &Path| p.metadata().is_ok_and(|m| m.len() == qual.tamanho) && sha256(p).as_deref() == Some(qual.sha);
    if igual(&dll) { return Ok(dll); }
    let dos_outros = std::fs::read_dir(local().join("RHI").join("DLSS-NR")).into_iter().flatten().flatten().map(|e| e.path().join(NR)).chain([local().join("RenoDXLauncher").join("neural").join(NR)]);
    for p in dos_outros { if igual(&p) { return Ok(p); } }
    BAIXADO.store(0, Ordering::Relaxed);
    let r = zip_para(qual.url, None, &fim, |n| n.rsplit('/').next().filter(|n| n.eq_ignore_ascii_case(NR)).map(|_| NR.into()), |veio, total| {
        let p = (veio * 100).checked_div(total).unwrap_or(0) as u32;
        if BAIXADO.swap(p, Ordering::Relaxed) != p { crate::wake::notify(); }
    });
    BAIXADO.store(PARADO, Ordering::Relaxed);
    r?;
    if !igual(&dll) { let _ = std::fs::remove_dir_all(&fim); return Err("a DLL da NVIDIA que veio não é a esperada".into()); }
    Ok(dll)
}

/// Os arquivos do Launchpad: onde está cada um e onde fica dentro de `reshade-shaders`.
fn launchpad_pronto() -> Result<Vec<(PathBuf, PathBuf)>, String> {
    const FX: &str = "Shaders/MartysMods_LAUNCHPAD.fx";
    let quais = |n: &str| {
        let (_, n) = n.split_once('/')?;
        let cabecalho = n.strip_prefix("Shaders/MartysMods/").is_some_and(|f| f.ends_with(".fxh") && !f.contains('/') && !f.contains(".."));
        (n == FX || n == "Textures/iMMERSE_bluenoise_opt.png" || cabecalho).then(|| PathBuf::from(n))
    };
    let fim = guardados().join("launchpad");
    // O autor não numera as versões: uma por mês basta.
    let velho = fim.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 30 * 86400));
    if !fim.join(FX).is_file() || velho {
        let r = zip_para(LAUNCHPAD, None, &fim, quais, |_, _| {});
        if !fim.join(FX).is_file() { return Err(r.err().unwrap_or_else(|| "o Launchpad mudou por dentro".into())); }
    }
    let mut v = Vec::new();
    for d in ["Shaders", "Shaders/MartysMods", "Textures"] {
        let para: PathBuf = d.split('/').collect();
        for e in std::fs::read_dir(fim.join(d)).into_iter().flatten().flatten().filter(|e| e.path().is_file()) { v.push((e.path(), para.join(e.file_name()))); }
    }
    Ok(v)
}

/// O jogo traz o DLSS? Dele sai o movimento da imagem de que o Uplift precisa. `None`: é arquivo
/// demais para olhar tudo, e não se achou.
fn tem_dlss(pasta: &Path) -> Option<bool> {
    let mut fila = std::collections::VecDeque::from([(pasta.to_path_buf(), 0)]);
    let mut vistos = 0;
    while let Some((d, fundo)) = fila.pop_front() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            vistos += 1;
            // Há jogo com centenas de milhares de arquivos de cache.
            if vistos > 60_000 { return None; }
            let n = e.file_name().to_string_lossy().to_lowercase();
            if matches!(n.as_str(), "nvngx_dlss.dll" | "sl.dlss.dll" | "nvngx_dlssd.dll") { return Some(true); }
            if fundo < 9 && e.file_type().is_ok_and(|t| t.is_dir()) { fila.push_back((e.path(), fundo + 1)); }
        }
    }
    Some(false)
}

/* ------------------------------------------------------------------ */
/* A lista de efeitos do ReShade                                       */
/* ------------------------------------------------------------------ */

const TECNICAS: [&str; 2] = ["MartysMods_Launchpad@MartysMods_LAUNCHPAD.fx", "Uplift@Uplift.fx"];

/// O texto do preset com o Launchpad e o Uplift ligados, nesta ordem e antes dos outros efeitos; e
/// quais não estavam ligados.
fn preset_com(texto: &str) -> (String, Vec<&'static str>) {
    let mut novas: Vec<&'static str> = TECNICAS.to_vec();
    let mut falta = vec!["Techniques", "TechniqueSorting"];
    let mut linhas: Vec<String> = texto.lines().map(str::to_string).collect();
    for l in &mut linhas {
        if l.starts_with('[') { break; }
        let Some((chave, valor)) = l.split_once('=') else { continue };
        let Some(i) = falta.iter().position(|c| *c == chave.trim()) else { continue };
        let resto: Vec<&str> = valor.split(',').map(str::trim).filter(|t| !t.is_empty()).collect();
        if falta[i] == "Techniques" { novas.retain(|t| !resto.contains(t)); }
        let todas: Vec<&str> = TECNICAS.into_iter().chain(resto.into_iter().filter(|t| !TECNICAS.contains(t))).collect();
        *l = format!("{}={}", falta.remove(i), todas.join(","));
    }
    // As chaves soltas vêm antes da primeira seção.
    for c in falta.into_iter().rev() { linhas.insert(0, format!("{c}={}", TECNICAS.join(","))); }
    (linhas.join("\r\n") + "\r\n", novas)
}

fn preset_sem(texto: &str, tira: &[String]) -> String {
    let mut linhas: Vec<String> = texto.lines().map(str::to_string).collect();
    for l in &mut linhas {
        if l.starts_with('[') { break; }
        let Some((chave, valor)) = l.split_once('=').filter(|(c, _)| matches!(c.trim(), "Techniques" | "TechniqueSorting")) else { continue };
        let ficam: Vec<&str> = valor.split(',').filter(|t| !tira.iter().any(|x| x == t.trim())).collect();
        *l = format!("{chave}={}", ficam.join(","));
    }
    linhas.join("\r\n") + "\r\n"
}

fn preset(dir: &Path) -> PathBuf {
    let texto = String::from_utf8_lossy(&std::fs::read(dir.join("ReShade.ini")).unwrap_or_default()).into_owned();
    dir.join(dlss5::ini_ler(&texto, "GENERAL", "PresetPath").filter(|v| !v.is_empty()).unwrap_or("ReShadePreset.ini"))
}

/// As pastas de efeitos no `ReShade.ini`, sem tirar as que já estão lá.
fn efeitos_no_ini(texto: &str) -> String {
    [("EffectSearchPaths", "Shaders"), ("TextureSearchPaths", "Textures")].iter().fold(texto.to_string(), |t, (chave, sub)| {
        let nossa = format!(r".\reshade-shaders\{sub}\**");
        let valor = match dlss5::ini_ler(&t, "GENERAL", chave).filter(|v| !v.is_empty()) {
            None => nossa,
            Some(v) if v.to_lowercase().contains(&nossa.to_lowercase()) => return t,
            Some(v) => format!("{v},{nossa}"),
        };
        renodx::ini_com(&t, "GENERAL", chave, &valor)
    })
}

/* ------------------------------------------------------------------ */
/* Pôr e tirar                                                         */
/* ------------------------------------------------------------------ */

fn anotacao(dir: &Path) -> PathBuf { dlss5::pasta_dos_addons(dir).join(PASTA).join("matrix.txt") }

/// O que entrou na pasta do jogo. Os caminhos são a partir da pasta do executável ou da dos add-ons.
#[derive(Default, Debug, PartialEq)]
struct Entrou { versao: String, exe: String, jogo: Vec<PathBuf>, addons: Vec<PathBuf>, tecnicas: Vec<String> }

impl Entrou {
    fn texto(&self) -> String {
        let mut t = format!("O que o Matrix pôs neste jogo. Remover pela ficha tira só isto.\r\nversao={}\r\nexe={}\r\n", self.versao, self.exe);
        for (chave, lista) in [("jogo", &self.jogo), ("addons", &self.addons)] { for p in lista { t += &format!("{chave}={}\r\n", p.display()); } }
        for x in &self.tecnicas { t += &format!("tecnica={x}\r\n"); }
        t
    }
    fn ler(texto: &str) -> Self {
        let mut e = Self::default();
        // Um caminho que saia da pasta do jogo não é nosso.
        let dentro = |v: &str| Some(PathBuf::from(v)).filter(|p| !v.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_))));
        for (chave, valor) in texto.lines().filter_map(|l| l.split_once('=')) {
            match chave {
                "versao" => e.versao = valor.into(),
                "exe" => e.exe = dentro(valor).map(|p| p.display().to_string()).unwrap_or_default(),
                "jogo" => e.jogo.extend(dentro(valor)),
                "addons" => e.addons.extend(dentro(valor)),
                "tecnica" => e.tecnicas.push(valor.into()),
                _ => {}
            }
        }
        e
    }
}

fn erro(o_que: &Path, e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(5) => "sem permissão para escrever na pasta do jogo".into(),
        Some(112) => "o disco do jogo está cheio".into(),
        Some(32) => format!("{} está em uso; feche o jogo", o_que.file_name().unwrap_or_default().to_string_lossy()),
        _ => format!("gravar {}: {e}", o_que.display()),
    }
}

fn mexer(j: &Jogo, faz: Faz) -> Estado {
    let mut e = consultar(j);
    // O que estava na tela pode ter mudado enquanto isso.
    if e.faz() != faz { return e; }
    let Some(exe) = e.exe.clone() else { return e };
    let r = if faz == Faz::Instalar { instalar(j, &exe) } else { remover(&exe) };
    e = consultar(j);
    e.mensagem = r.unwrap_or_else(|m| format!("DLSS 5: {m}"));
    e
}

fn instalar(j: &Jogo, exe: &Path) -> Result<String, String> {
    let dir = exe.parent().ok_or("executável sem pasta")?;
    if renodx::jogo_aberto(dir) { return Err("feche o jogo antes de instalar".into()); }
    // O anti-cheat da Valve não deixa arquivo nenhum na pasta: quem diz é a loja da Steam.
    if j.steam_id != 0 {
        match crate::jogo_online::tem_vac(j.steam_id) {
            Some(true) => return Err("o jogo tem o anti-cheat da Valve: um mod destes pode banir a sua conta".into()),
            Some(false) => {}
            None => return Err("não deu para conferir na Steam se o jogo tem anti-cheat; tente de novo daqui a pouco".into()),
        }
    }
    let geracao = placa_rtx().ok_or("precisa de uma placa de vídeo NVIDIA RTX")?;
    let x64 = renodx::ler_pe(exe).ok_or("não deu para ler o executável do jogo")?.x64;

    // Primeiro tudo para cá; a pasta do jogo só se mexe com as peças na mão.
    let (uplift, versao) = uplift_pronto()?;
    let nvidia = nr_pronta(geracao)?;
    let dlss = tem_dlss(j.pasta.as_deref().unwrap_or(dir));
    let launchpad = if dlss == Some(true) { None } else { Some(launchpad_pronto()?) };

    let mut entrou = Entrou { versao, exe: exe.file_name().unwrap_or_default().to_string_lossy().into_owned(), ..Default::default() };
    if let Err(m) = copiar(exe, x64, &uplift, &nvidia, launchpad.as_deref(), &mut entrou) {
        desfazer(dir, &entrou);
        let _ = renodx::tirar_reshade(dir);
        return Err(m);
    }
    /* A NOSSA DLL LIGA O MOD quando o jogo já se arrumou: começando antes dele, o mod faz alguns
     * esconderem o DLSS do menu. Sem DLSS para atrapalhar, ou num de 32 bits (ele roda à parte), já
     * na abertura. */
    if !x64 || dlss == Some(false) { renodx::ini_definir(&dir.join("ReShade.ini"), "Uplift", "MatrixSemDlss", "1"); }
    dlss5::mudou_pela_ficha(dir);
    // Qual dos dois o jogo usa só se sabe quando ele abre (ver `acertar_o_lado`). Todo Unreal fala Vulkan, e quase nenhum o usa.
    let unreal = exe.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with("-shipping.exe"));
    let dois_lados = !unreal && renodx::na_pasta(dir).reshade.as_deref() != Some(crate::camada_vulkan::NOME) && renodx::fala_vulkan(exe);
    Ok(if dois_lados { "DLSS 5 instalado · se na primeira vez o jogo fechar ou o DLSS 5 não aparecer, abra de novo" } else { "DLSS 5 instalado · com o jogo aberto, ajuste no menu rápido" }.into())
}

fn copiar(exe: &Path, x64: bool, uplift: &Path, nvidia: &Path, launchpad: Option<&[(PathBuf, PathBuf)]>, entrou: &mut Entrou) -> Result<(), String> {
    let dir = exe.parent().ok_or("executável sem pasta")?;
    renodx::por_reshade(exe, x64)?;
    let addons = dlss5::pasta_dos_addons(dir);
    let nota = anotacao(dir);
    std::fs::create_dir_all(addons.join(PASTA)).map_err(|e| erro(&nota, e))?;
    for a in ANTIGOS { let _ = std::fs::remove_file(addons.join(a)); }

    renodx::ini_mexer(&dir.join("ReShade.ini"), |t| Some(efeitos_no_ini(t)));
    let addon = if x64 { ADDON64 } else { ADDON32 };
    let mut vao: Vec<(bool, PathBuf, PathBuf)> = vec![(false, uplift.join(addon), addon.into()), (false, uplift.join(AJUDANTE), AJUDANTE.into()), (false, nvidia.into(), Path::new(PASTA).join(NR))];
    let efeitos = Path::new("reshade-shaders");
    for f in ["Uplift.fx", "UpliftMask.fx"] { vao.push((true, uplift.join(f), efeitos.join("Shaders").join(f))); }
    // Quem já usa o Launchpad fica com o dele, onde estiver.
    if let Some(l) = launchpad.filter(|_| !tem_arquivo(&dir.join(efeitos), "MartysMods_LAUNCHPAD.fx", 4)) { vao.extend(l.iter().map(|(de, para)| (true, de.clone(), efeitos.join(para)))); }

    for (no_jogo, de, para) in vao {
        let fim = if no_jogo { dir } else { addons.as_path() }.join(&para);
        // A DLL e os efeitos que a pessoa pôs ficam como estão. O que é do Uplift tem de ser da mesma versão.
        let do_uplift = de.starts_with(uplift);
        if fim.is_file() && !do_uplift { continue; }
        if let Some(d) = fim.parent() { std::fs::create_dir_all(d).map_err(|e| erro(d, e))?; }
        if no_jogo { entrou.jogo.push(para) } else { entrou.addons.push(para) }
        // Anota antes de copiar: se a luz cair no meio, ainda dá para tirar.
        std::fs::write(&nota, entrou.texto()).map_err(|e| erro(&nota, e))?;
        std::fs::copy(&de, &fim).map_err(|e| erro(&fim, e))?;
    }

    if launchpad.is_some() {
        let mut novas = Vec::new();
        renodx::ini_mexer(&preset(dir), |t| { let (t, n) = preset_com(t); novas = n; Some(t) });
        entrou.tecnicas = novas.into_iter().map(String::from).collect();
        std::fs::write(&nota, entrou.texto()).map_err(|e| erro(&nota, e))?;
    }
    Ok(())
}

fn tem_arquivo(d: &Path, nome: &str, fundo: u32) -> bool {
    std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(nome) || fundo > 0 && e.file_type().is_ok_and(|t| t.is_dir()) && tem_arquivo(&e.path(), nome, fundo - 1))
}

/// Tira da pasta o que foi anotado e as pastas que ficaram vazias. O nome do que não saiu, se algo
/// não saiu; aí a anotação fica, para tentar de novo.
fn desfazer(dir: &Path, entrou: &Entrou) -> Option<String> {
    let addons = dlss5::pasta_dos_addons(dir);
    if !entrou.tecnicas.is_empty() { renodx::ini_mexer(&preset(dir), |t| (!t.is_empty()).then(|| preset_sem(t, &entrou.tecnicas))); }
    let listas = [(dir, &entrou.jogo), (addons.as_path(), &entrou.addons)];
    let mut preso = None;
    for (raiz, lista) in listas {
        for p in lista {
            if let Err(e) = std::fs::remove_file(raiz.join(p)) { if e.kind() != std::io::ErrorKind::NotFound { preso = Some(p.display().to_string()); } }
        }
    }
    if preso.is_none() { let _ = std::fs::remove_file(anotacao(dir)); }
    // `remove_dir` só tira pasta vazia. Da mais funda para a de fora.
    for (raiz, lista) in listas {
        let mut pastas: Vec<&Path> = lista.iter().flat_map(|p| p.ancestors().skip(1)).filter(|p| !p.as_os_str().is_empty()).collect();
        pastas.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        for p in pastas { let _ = std::fs::remove_dir(raiz.join(p)); }
    }
    let _ = std::fs::remove_dir(addons.join(PASTA));
    preso
}

fn remover(exe: &Path) -> Result<String, String> {
    let dir = exe.parent().ok_or("executável sem pasta")?;
    if renodx::jogo_aberto(dir) { return Err("feche o jogo antes de remover".into()); }
    let entrou = Entrou::ler(&std::fs::read_to_string(anotacao(dir)).map_err(|_| "não achei a lista do que foi posto")?);
    if let Some(preso) = desfazer(dir, &entrou) { return Err(format!("{preso} está em uso; tente de novo daqui a pouco")); }
    renodx::ini_mexer(&dir.join("ReShade.ini"), |t| Some(["StartEnabled", "MatrixSemDlss"].iter().fold(t.to_string(), |t, c| dlss5::ini_sem(&t, "Uplift", c))));
    dlss5::mudou_pela_ficha(dir);
    let reshade = renodx::tirar_reshade(dir)?;
    Ok(format!("DLSS 5 removido{reshade}"))
}

/// O jogo fechou. Um que sabe DirectX e Vulkan recebeu o ReShade por um dos dois; se nesta partida ele
/// não pegou a imagem, o jogo usa o outro, e da próxima vez já entra pelo lado certo. Há placa em que
/// o jogo de Vulkan nem abre com o ReShade do DirectX na pasta: por isso vale também para a partida
/// que acabou logo.
pub fn acertar_o_lado(dir: &Path, desde: std::time::SystemTime) {
    let Ok(nota) = std::fs::read_to_string(anotacao(dir)) else { return };
    let exe = dir.join(Entrou::ler(&nota).exe);
    if !exe.is_file() || renodx::jogo_aberto(dir) || renodx::so_vulkan(&exe) || !renodx::fala_vulkan(&exe) { return; }
    // O aviso de que o jogo abriu chega uns segundos depois dele.
    let log = dir.join("ReShade.log");
    let desta = log.metadata().and_then(|m| m.modified()).is_ok_and(|t| t + std::time::Duration::from_secs(60) >= desde);
    let pegou = desta && String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).contains("| Running on ");
    let na_camada = renodx::na_pasta(dir).reshade.as_deref() == Some(crate::camada_vulkan::NOME);
    if !errou_o_lado(na_camada, desta, pegou, desde.elapsed().unwrap_or_default().as_secs()) { return; }
    let x64 = renodx::ler_pe(&exe).is_some_and(|p| p.x64);
    match renodx::trocar_de_lado(&exe, x64) {
        Ok(true) => eprintln!("dlss5: o jogo usa {}; o ReShade passou para lá", if na_camada { "DirectX" } else { "Vulkan" }),
        Ok(false) => {}
        Err(e) => eprintln!("dlss5: trocar o ReShade de lado: {e}"),
    }
}

/// Pela DLL do DirectX, o ReShade tem de ter entrado no jogo sem ver imagem. Pela camada do Vulkan
/// ele nem entra num jogo de DirectX: aí é preciso uma partida de verdade para saber.
fn errou_o_lado(na_camada: bool, entrou: bool, pegou: bool, segundos: u64) -> bool { !pegou && if na_camada { segundos >= 60 } else { entrou } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linha_diz_o_que_o_botao_faz() {
        let mut e = Estado::default();
        assert_eq!((e.faz(), e.linha(true).0.as_str()), (Faz::Nada, "DLSS 5"));
        e.alvo = "x".into();
        assert_eq!(e.faz(), Faz::Nada);
        e.exe = Some("C:/j/j.exe".into());
        assert_eq!((e.faz(), e.linha(false).0.as_str()), (Faz::Instalar, "Instalar DLSS 5"));
        e.instalado = Some(Familia::Uplift);
        assert_eq!((e.faz(), e.linha(false).0.as_str()), (Faz::Nada, "DLSS 5"));
        assert!(e.linha(false).1.contains("outro programa"));
        e.nosso = true;
        assert_eq!((e.faz(), e.linha(false).0.as_str()), (Faz::Remover, "Remover DLSS 5"));
        e.instalado = None;
        e.aviso = "O jogo tem BattlEye".into();
        assert_eq!((e.faz(), e.linha(false).1.as_str()), (Faz::Nada, "O jogo tem BattlEye"));
    }

    #[test]
    fn a_dll_da_nvidia_sai_da_placa() {
        assert_eq!(geracao("NVIDIA GeForce RTX 5090"), Some(50));
        assert_eq!(geracao("NVIDIA GeForce RTX 4070 Laptop GPU"), Some(40));
        assert_eq!(geracao("NVIDIA GeForce RTX 2060 SUPER"), Some(20));
        assert_eq!(geracao("NVIDIA RTX 6000 Ada Generation"), Some(0));
        assert_eq!(geracao("NVIDIA GeForce GTX 1080 Ti"), None);
    }

    #[test]
    fn a_versao_nova_so_vale_com_a_soma_do_autor() {
        let r = |soma: &str, tag: &str| mais_novo(&format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/ghostinthecamera/x"}},
            {{"name":"GITC-Uplift-2.2.0.zip","browser_download_url":"https://github.com/ghostinthecamera/GITC-Uplift/z.zip"{soma}}}]}}"#));
        assert_eq!(r(r#","digest":"sha256:ab""#, "v2.2.0"), Some(("2.2.0".into(), "https://github.com/ghostinthecamera/GITC-Uplift/z.zip".into(), "ab".into())));
        assert_eq!(r("", "v2.2.0"), None);
        assert_eq!(r(r#","digest":"sha256:ab""#, "../../x"), None);
        assert_eq!(r(r#","digest":"sha256:ab""#, ".."), None);
    }

    #[test]
    fn o_launchpad_entra_antes_e_so_sai_o_que_entrou() {
        let [lp, up] = TECNICAS;
        let (t, novas) = preset_com("");
        assert_eq!((t, novas.len()), (format!("Techniques={lp},{up}\r\nTechniqueSorting={lp},{up}\r\n"), 2));
        let meu = format!("Techniques=Bloom@b.fx,{lp}\r\nTechniqueSorting=Bloom@b.fx,{lp}\r\nPreprocessorDefinitions=X=1\r\n\r\n[b.fx]\r\nTechniques=nada\r\n");
        let (t, novas) = preset_com(&meu);
        assert!(t.starts_with(&format!("Techniques={lp},{up},Bloom@b.fx\r\nTechniqueSorting={lp},{up},Bloom@b.fx\r\nPre")) && t.ends_with("[b.fx]\r\nTechniques=nada\r\n"));
        assert_eq!(novas, [up]);
        assert!(preset_sem(&t, &[up.to_string()]).starts_with(&format!("Techniques={lp},Bloom@b.fx\r\n")));
        // O que já se tinha no ReShade.ini continua lá.
        let i = efeitos_no_ini("[GENERAL]\r\nEffectSearchPaths=D:\\fx\\**\r\nTextureSearchPaths=.\\reshade-shaders\\Textures\\**\r\n");
        assert_eq!(dlss5::ini_ler(&i, "GENERAL", "EffectSearchPaths"), Some(r"D:\fx\**,.\reshade-shaders\Shaders\**"));
        assert_eq!(dlss5::ini_ler(&i, "GENERAL", "TextureSearchPaths"), Some(r".\reshade-shaders\Textures\**"));
    }

    #[test]
    fn o_lado_so_muda_quando_se_sabe() {
        // Pela DLL do DirectX: não viu imagem, mesmo que o jogo tenha caído ao abrir.
        assert!(errou_o_lado(false, true, false, 5));
        assert!(!errou_o_lado(false, true, true, 5) && !errou_o_lado(false, false, false, 600));
        // Pela camada: uma partida curta não diz nada.
        assert!(!errou_o_lado(true, false, false, 20) && errou_o_lado(true, false, false, 600) && !errou_o_lado(true, true, true, 600));
    }

    #[test]
    fn a_anotacao_nao_aponta_para_fora_do_jogo() {
        let e = Entrou { versao: "2.1.0".into(), exe: "jogo.exe".into(), jogo: vec![r"reshade-shaders\Shaders\Uplift.fx".into()], addons: vec![ADDON64.into()], tecnicas: vec![TECNICAS[1].into()] };
        assert_eq!(Entrou::ler(&e.texto()), e);
        assert_eq!(Entrou::ler("exe=..\\jogo.exe\r\njogo=..\\outro.dll\r\naddons=C:\\Windows\\x.dll\r\njogo=\r\n"), Entrou::default());
    }

    #[test]
    fn jogo_com_anti_cheat_nao_recebe_o_mod() {
        let d = std::env::temp_dir().join(format!("matrix-dlss5-eac-{}", std::process::id()));
        std::fs::create_dir_all(d.join("bin/EasyAntiCheat")).unwrap();
        assert_eq!(anti_cheat(&[None, Some(&d)]), Some("Easy Anti-Cheat"));
        std::fs::remove_dir_all(d.join("bin")).unwrap();
        assert_eq!(anti_cheat(&[Some(&d)]), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn retrato(d: &Path, r: &mut std::collections::BTreeMap<PathBuf, u64>) {
        for p in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
            r.insert(p.clone(), if p.is_dir() { 0 } else { p.metadata().map_or(0, |m| m.len()) });
            if p.is_dir() { retrato(&p, r); }
        }
    }

    /// Põe e tira numa pasta de teste, com os downloads de verdade. `DLSS5_FICHA=<pasta com jogo.exe>`;
    /// `DLSS5_FAZ=por` ou `tirar` faz só uma das duas.
    #[test]
    #[ignore = "usa a rede e mexe numa pasta de jogo"]
    fn poe_e_tira_de_verdade() {
        let dir = PathBuf::from(std::env::var("DLSS5_FICHA").expect("DLSS5_FICHA"));
        let so = std::env::var("DLSS5_FAZ").unwrap_or_default();
        let j = Jogo { nome: "Jogo".into(), alvo: "teste".into(), pasta: Some(dir.clone()), exe: Some(dir.join("jogo.exe")), ..Default::default() };
        let (mut antes, mut depois) = (Default::default(), Default::default());
        retrato(&dir, &mut antes);
        if so != "tirar" {
            let e = mexer(&j, Faz::Instalar);
            println!("{e:?}\n{:?}", e.linha(false));
            retrato(&dir, &mut depois);
            for (p, n) in depois.iter().filter(|(p, n)| antes.get(*p) != Some(*n)) { println!("  + {} ({n})", p.strip_prefix(&dir).unwrap().display()); }
            assert_eq!((e.instalado, e.nosso, e.faz()), (Some(Familia::Uplift), true, Faz::Remover), "{}", e.mensagem);
            if so == "por" { return; }
        }
        let e = mexer(&j, Faz::Remover);
        println!("{e:?}\n{:?}", e.linha(false));
        assert_eq!((e.instalado, e.nosso), (None, false), "{}", e.mensagem);
        depois.clear();
        retrato(&dir, &mut depois);
        for p in depois.keys() { println!("  = {}", p.strip_prefix(&dir).unwrap().display()); }
        if so == "tirar" { return; }
        assert!(depois.keys().all(|p| antes.contains_key(p) || ["ReShade.ini", "ReShade.matrix.ini", "ReShadePreset.ini"].iter().any(|n| p.ends_with(n))), "ficou arquivo para trás");
        assert!(antes.keys().all(|p| depois.contains_key(p)), "saiu arquivo do jogo");
    }
}
