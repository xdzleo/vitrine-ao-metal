//! QUICK RESUME (experimental): ao trocar de jogo, o anterior vai inteiro para o SSD (RAM e memória
//! da placa) e volta de onde parou.
//!
//! O trabalho é de duas peças de `native/retomar`: uma que mora no jogo e um condutor de fora. Aqui
//! ficam as decisões: em que jogo a peça entra, quais estão guardados, e o que fazer quando dá errado.
//!
//! O PROCESSO DO JOGO CONTINUA ABERTO, parado e quase sem ocupar RAM. Por isso o jogo guardado não
//! sobrevive a desligar o PC, e quem desliga pelo Matrix é avisado antes.
use crate::{bridge_model::Target, session_store::Active};
use serde::{Deserialize, Serialize};
use std::{io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Mutex}, time::{Duration, Instant}};
use windows::{core::PCWSTR, Win32::{Foundation::*, System::{Memory::*, SystemInformation::*, Threading::*}}};

#[path = "../native/retomar/src/ponte.rs"]
mod ponte;

static LIGADO: AtomicBool = AtomicBool::new(true);
pub fn ligar(sim: bool) { LIGADO.store(sim, Release); }
pub fn ligado() -> bool { LIGADO.load(Acquire) }

/// Os números de `erro`, em `native/retomar/src/condutor/main.rs`.
const PERDIDO: i32 = 20;
fn porque(codigo: i32) -> &'static str {
    match codigo {
        10 => "falta memória RAM livre",
        11 => "falta espaço no disco",
        12 => "por enquanto só funciona com placa NVIDIA",
        31 => "ele não está desenhando nada agora",
        32 => "a placa de vídeo não parou de trabalhar para ele",
        33 | 34 => "este jogo não deixa",
        _ => "ele não respondeu",
    }
}
/// Quanto o Windows ainda precisa poder prometer de memória para abrir outro jogo: a de cada
/// guardado continua reservada, mesmo com o conteúdo no SSD.
const RESERVA: u64 = 16 << 30;

/// Só foi provado nas placas NVIDIA: sem uma no PC, a peça nem entra nos jogos.
fn placa_serve() -> bool {
    use windows::Win32::Graphics::Dxgi::*;
    static SERVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SERVE.get_or_init(|| std::env::var_os("MATRIX_RETOMAR_TESTE").is_some() || unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.is_ok_and(|f|
        (0..).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok()).any(|a| unsafe { a.GetDesc1() }.is_ok_and(|d| d.VendorId == 0x10DE))))
}
/// Por que este jogo não tem a peça, para quem pediu para guardá-lo.
pub fn sem_peca() -> &'static str {
    if !ligado() { "O quick resume está desligado nas Configurações." }
    else if !placa_serve() { "Por enquanto o quick resume só funciona com placa NVIDIA." }
    else { "O quick resume só entra em jogos de 64 bits, sem proteção contra trapaça, abertos pelo Matrix." }
}
fn pasta() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Vitrine").join("guardados")) }
fn condutor() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.join("media/retomar/matrix_retomar_host.exe")).filter(|p| p.is_file())
}
/// A peça que os jogos carregam: uma cópia com o conteúdo no nome, fora da instalação. Um jogo
/// guardado a segura por horas, e a atualização do Matrix não conseguiria trocar a original.
fn peca() -> Option<&'static Path> {
    use sha2::Digest;
    static PECA: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PECA.get_or_init(|| {
        let dados = std::fs::read(condutor()?.with_file_name("matrix_retomar.dll")).ok()?;
        let nome: String = sha2::Sha256::digest(&dados).iter().take(8).map(|b| format!("{b:02x}")).collect();
        let (dir, alvo) = (pasta()?, pasta()?.join(format!("peca-{nome}.dll")));
        if alvo.metadata().map(|m| m.len()).ok() != Some(dados.len() as u64) {
            std::fs::create_dir_all(&dir).ok()?;
            let parcial = alvo.with_extension("parcial");
            std::fs::write(&parcial, &dados).ok()?;
            std::fs::rename(&parcial, &alvo).ok()?;
        }
        // As de outras versões: a que um jogo ainda usa o Windows não deixa apagar, e fica.
        for a in std::fs::read_dir(&dir).ok()?.flatten().map(|a| a.path()) {
            if a != alvo && a.file_name().is_some_and(|n| n.to_string_lossy().starts_with("peca-")) { let _ = std::fs::remove_file(a); }
        }
        Some(alvo)
    }).as_deref()
}
/// Um arquivo por jogo: o da próxima vez aproveita o que não mudou.
fn arquivo(alvo: &str) -> Option<PathBuf> {
    let h = alvo.to_lowercase().bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3));
    Some(pasta()?.join(format!("{h:016x}.mem")))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Guardado {
    pub jogo: Active,
    /// O processo que tem a peça: os outros da sessão ficam abertos como estão.
    pub pid: u32,
    pub nasceu: u64,
    /// MB que ele tinha, e quando foi guardado (segundos desde 1970).
    pub mb: u64,
    pub quando: u64,
}
static LISTA: Mutex<Vec<Guardado>> = Mutex::new(Vec::new());
/// A tela pergunta a cada quadro: sem jogo guardado, nem pega a tranca.
static QUANTOS: AtomicUsize = AtomicUsize::new(0);
fn com_lista<T>(f: impl FnOnce(&mut Vec<Guardado>) -> T) -> T {
    let mut l = LISTA.lock().unwrap_or_else(|e| e.into_inner());
    let r = f(&mut l);
    QUANTOS.store(l.len(), Release);
    r
}
pub fn quantos() -> usize { QUANTOS.load(Acquire) }
/// Do mais novo para o mais antigo.
pub fn lista() -> Vec<Guardado> {
    if quantos() == 0 { return Vec::new(); }
    com_lista(|l| l.iter().rev().cloned().collect())
}
pub fn guardado(alvo: &str) -> bool { quantos() != 0 && com_lista(|l| l.iter().any(|g| g.jogo.target.eq_ignore_ascii_case(alvo))) }
/// O processo é de um jogo guardado: a sessão não o adota.
pub fn e_guardado(pid: u32) -> bool { quantos() != 0 && com_lista(|l| l.iter().any(|g| g.jogo.processes.iter().any(|p| p.pid == pid))) }

fn salvar() {
    let Some(p) = pasta() else { return };
    let texto = com_lista(|l| serde_json::to_vec(&*l)).unwrap_or_default();
    let _ = std::fs::create_dir_all(&p);
    let novo = p.join("guardados.json.novo");
    if std::fs::write(&novo, texto).is_ok() { let _ = std::fs::rename(novo, p.join("guardados.json")); }
}
/// Ao abrir o Matrix: os que continuam parados na memória voltam para a lista; o resto é lixo.
pub fn carregar() {
    let Some(p) = pasta() else { return };
    let mut l: Vec<Guardado> = std::fs::read(p.join("guardados.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    l.retain(|g| ponte_de(g.pid, g.nasceu, |p| p.parado.load(Acquire) != 0) == Some(true));
    let usados: Vec<_> = l.iter().filter_map(|g| arquivo(&g.jogo.target)).collect();
    com_lista(|v| *v = l);
    for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
        let e = e.path();
        if e.extension().is_some_and(|x| x == "mem" || x == "log") && !usados.contains(&e) { let _ = std::fs::remove_file(e); }
    }
}
/// Lê a memória que a peça divide com o Matrix. `None`: ela não está nesse processo, ou ele acabou.
fn ponte_de<T>(pid: u32, nasceu: u64, f: impl FnOnce(&ponte::Ponte) -> T) -> Option<T> {
    if !vivo(pid, nasceu) { return None; }
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ.0, false, PCWSTR(ponte::nome(pid, nasceu, "").as_ptr())).ok()?;
        let v = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        let r = (!v.Value.is_null()).then(|| f(&*(v.Value as *const ponte::Ponte)));
        if !v.Value.is_null() { let _ = UnmapViewOfFile(v); }
        let _ = CloseHandle(h);
        r
    }
}
fn com_processo<T>(pid: u32, nasceu: u64, acesso: PROCESS_ACCESS_RIGHTS, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    unsafe {
        let h = OpenProcess(acesso | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid).ok()?;
        let e_ele = ponte::nasceu(h.0) == nasceu && WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        let r = e_ele.then(|| f(h));
        let _ = CloseHandle(h);
        r
    }
}
fn vivo(pid: u32, nasceu: u64) -> bool { com_processo(pid, nasceu, PROCESS_ACCESS_RIGHTS(0), |_| ()).is_some() }
fn matar(jogo: &Active) {
    for p in &jogo.processes {
        com_processo(p.pid, p.created, PROCESS_TERMINATE, |h| unsafe { let _ = TerminateProcess(h, 0); WaitForSingleObject(h, 5000); });
    }
}

/// Os que fecharam por conta própria (ou pelo Gerenciador de Tarefas) saem da lista.
pub fn podar() {
    if quantos() == 0 { return; }
    let mortos = com_lista(|l| { let (v, m): (Vec<_>, Vec<_>) = std::mem::take(l).into_iter().partition(|g| vivo(g.pid, g.nasceu)); *l = v; m });
    if mortos.is_empty() { return; }
    for g in mortos { esquecer(&g.jogo.target); }
    salvar();
}
/// O jogo acabou: o arquivo dele não serve mais.
pub fn esquecer(alvo: &str) {
    if guardado(alvo) { return; }
    if let Some(a) = arquivo(alvo) { let _ = std::fs::remove_file(a); }
}
fn tirar(alvo: &str) -> Option<Guardado> { com_lista(|l| { let i = l.iter().position(|g| g.jogo.target.eq_ignore_ascii_case(alvo))?; Some(l.remove(i)) }) }
/// Fecha um jogo guardado. O que não foi salvo nele se perde.
pub fn descartar(alvo: &str) {
    if let Some(g) = tirar(alvo) { matar(&g.jogo); esquecer(alvo); salvar(); }
}
/// O PC vai desligar. Parados, eles não respondem ao pedido de fechar, e o Windows ficaria esperando.
pub fn encerrar_todos() {
    let todos = com_lista(std::mem::take);
    if todos.is_empty() { return; }
    for g in &todos { matar(&g.jogo); esquecer(&g.jogo.target); }
    salvar();
}
/// O que a confirmação de desligar diz a mais.
pub fn aviso_ao_desligar() -> Option<String> {
    let l = lista();
    match &l[..] {
        [] => None,
        [g] => Some(format!("{} está guardado no quick resume e vai fechar.", g.jogo.name)),
        _ => Some(format!("{} jogos guardados no quick resume vão fechar.", l.len())),
    }
}

/// O texto da confirmação de desligar ou reiniciar.
pub fn nota_ao_desligar() -> String {
    let base = "Salve seu progresso. Os aplicativos receberão o pedido de encerramento.";
    aviso_ao_desligar().map_or_else(|| base.into(), |a| format!("{a} O que não foi salvo se perde."))
}

/* ---------------- a página dele no menu rápido ---------------- */

/// A `chave` da linha que guarda o jogo aberto.
pub const O_ABERTO: &str = "+";
/// Há o que mostrar: está ligado e a placa serve, ou ficou jogo guardado de antes.
pub fn na_tela() -> bool { quantos() > 0 || ligado() && placa_serve() }
/// "2 guardados", para o item do menu. Vazio: nenhum.
pub fn resumo() -> String { match quantos() { 0 => String::new(), 1 => "1 guardado".into(), n => format!("{n} guardados") } }
fn ha_quanto(quando: u64) -> String {
    match crate::session_store::now().saturating_sub(quando) / 60 { 0 => "agora".into(), m if m < 60 => format!("há {m} min"), m if m < 48 * 60 => format!("há {} h", m / 60), m => format!("há {} dias", m / 1440) }
}
/// As linhas da página. `armado`: a linha com o "Fechar?" à espera do A.
pub fn vista(aberto: Option<&str>, armado: Option<usize>, recado: &str) -> crate::dlss5::Vista { montar(&lista(), aberto, armado, recado) }
fn montar(guardados: &[Guardado], aberto: Option<&str>, armado: Option<usize>, recado: &str) -> crate::dlss5::Vista {
    use crate::dlss5::{Linha, Textos, Vista};
    let mut linhas = Vec::new();
    if let Some(nome) = aberto {
        linhas.push(Linha::de_fora("Aberto agora".into(), Textos { nome: nome.into(), no_a: "Guardar no SSD", chave: O_ABERTO.into(), no_x: "",
            explica: "Para o jogo onde ele está e leva tudo para o SSD. A placa de vídeo e a memória ficam livres para outro jogo.".into() }));
    }
    for g in guardados {
        let fechar = armado == Some(linhas.len());
        let tamanho = if g.mb >= 1024 { format!(" Eram {} GB de memória.", (g.mb + 512) / 1024) } else { String::new() };
        linhas.push(Linha::de_fora(if fechar { "Fechar?".into() } else { ha_quanto(g.quando) }, Textos {
            nome: g.jogo.name.clone(), chave: g.jogo.target.clone(),
            no_a: if fechar { "Fechar o jogo" } else { "Voltar ao jogo" }, no_x: if fechar { "" } else { "Fechar o jogo" },
            explica: if fechar { "O jogo fecha, e o que não foi salvo nele se perde. O B desiste.".into() } else { format!("Guardado no SSD.{tamanho} Ele volta de onde parou.") },
        }));
    }
    // A linha do jogo aberto não se fecha por aqui.
    if linhas.is_empty() {
        linhas.push(Linha::de_fora(String::new(), Textos { nome: "Nenhum jogo guardado".into(),
            explica: "Com um jogo aberto, abra outro: o primeiro vem para cá em vez de fechar, e volta de onde parou.".into(), ..Default::default() }));
    }
    let aviso = if recado.is_empty() { "Experimental: salve antes. Desligar ou reiniciar o PC fecha os jogos guardados." } else { recado };
    Vista { linhas, aviso: aviso.into() }
}
/// Para as fotos e os testes da tela.
pub fn exemplo() -> crate::dlss5::Vista {
    let g = |nome: &str, mb, ha| Guardado { jogo: Active { target: nome.into(), name: nome.into(), steam_id: 0, xbox_id: None, processes: Vec::new(), checkpoint: 0 }, pid: 0, nasceu: 0, mb, quando: crate::session_store::now() - ha };
    montar(&[g("Cyberpunk 2077", 19_400, 720), g("The Witcher 3: Wild Hunt - Game of the Year Edition", 9_100, 14_500), g("Hollow Knight", 900, 90_000)], Some("Sekiro: Shadows Die Twice"), None, "")
}

pub enum Falha {
    /// O jogo continua aberto, como estava.
    Fica(String),
    /// O jogo fechou no caminho.
    Fechou(String),
}
/// Roda o condutor até o fim. `Err`: o código dele.
fn conduzir(args: &[String]) -> Result<String, i32> {
    let diario = || pasta().and_then(|p| { std::fs::create_dir_all(&p).ok()?; std::fs::OpenOptions::new().create(true).append(true).open(p.join("condutor.log")).ok() });
    let mut filho = Command::new(condutor().ok_or(-1)?).args(args).creation_flags(0x0800_0000)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(diario().map_or_else(Stdio::null, Stdio::from)).spawn().map_err(|_| -1)?;
    let inicio = Instant::now();
    let codigo = loop {
        match filho.try_wait() {
            Ok(Some(c)) => break c.code().unwrap_or(-1),
            // Sem ele, a peça solta o jogo sozinha.
            Ok(None) if inicio.elapsed() > Duration::from_secs(180) => { let _ = filho.kill(); let _ = filho.wait(); break -1; }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => break -1,
        }
    };
    let mut dito = String::new();
    if let Some(mut s) = filho.stdout.take() { let _ = s.read_to_string(&mut dito); }
    eprintln!("quick resume: {} {} -> {codigo} em {:.2} s: {}", args[0], args[1], inicio.elapsed().as_secs_f32(), dito.trim());
    if codigo == 0 { Ok(dito) } else { Err(codigo) }
}
fn valor(dito: &str, chave: &str) -> u64 {
    dito.split_whitespace().find_map(|p| p.strip_prefix(chave)?.strip_prefix('=')?.split('.').next()?.parse().ok()).unwrap_or(0)
}

/// Leva o jogo para o SSD. Só volta quando ele está parado, com a placa e a RAM livres.
pub fn guardar(jogo: Active, pid: u32, nasceu: u64) -> Result<(), Falha> {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() && m.ullAvailPageFile < RESERVA {
        return Err(Falha::Fica(if quantos() == 0 { "falta memória no Windows para mais um jogo".into() } else { "já há jogos guardados demais: feche um deles".into() }));
    }
    let Some(arq) = arquivo(&jogo.target) else { return Err(Falha::Fica("sem a pasta dos jogos guardados".into())) };
    /* A ANOTAÇÃO VAI ANTES. Se o Matrix cair no meio, o condutor termina sozinho, e o jogo parado
     * ainda tem quem saiba dele: ver `carregar`. */
    let alvo = jogo.target.clone();
    com_lista(|l| { l.retain(|g| !g.jogo.target.eq_ignore_ascii_case(&alvo)); l.push(Guardado { jogo, pid, nasceu, mb: 0, quando: crate::session_store::now() }); });
    salvar();
    match conduzir(&["guardar".into(), pid.to_string(), nasceu.to_string(), arq.to_string_lossy().into_owned()]) {
        Ok(dito) => {
            com_lista(|l| if let Some(g) = l.last_mut() { g.mb = valor(&dito, "jogo"); });
            salvar();
            Ok(())
        }
        Err(c) => {
            tirar(&alvo);
            salvar();
            if c == PERDIDO || !vivo(pid, nasceu) { esquecer(&alvo); return Err(Falha::Fechou(porque(c).into())); }
            Err(Falha::Fica(porque(c).into()))
        }
    }
}
/// Traz o jogo de volta, andando. `None`: não voltou, e os processos dele foram encerrados.
pub fn voltar(alvo: &str) -> Option<Guardado> {
    let g = tirar(alvo)?;
    let r = arquivo(&g.jogo.target).ok_or(-1)
        .and_then(|a| conduzir(&["voltar".into(), g.pid.to_string(), g.nasceu.to_string(), a.to_string_lossy().into_owned()]));
    if r.is_err() { matar(&g.jogo); esquecer(&g.jogo.target); }
    salvar();
    r.is_ok().then_some(g)
}

/* A PEÇA ENTRA CEDO OU NÃO ENTRA: ela precisa ver o jogo criar tudo na placa. Um jogo aberto há mais
 * que isto já criou, e guardá-lo não daria certo. */
const RECEM_ABERTO: u64 = 60 * 10_000_000;
struct Entrada { pid: u32, nasceu: u64, exe: String, filho: Option<Child>, quando: Instant, pronta: bool, processo: Option<HANDLE> }
impl Drop for Entrada {
    fn drop(&mut self) {
        let Some(h) = self.processo.take() else { return };
        let mut codigo = 0;
        unsafe {
            if self.pronta && GetExitCodeProcess(h, &mut codigo).is_ok() && crate::jogo_sem_foco::caiu(codigo, self.quando.elapsed()) { anotar_queda(&self.exe); }
            let _ = CloseHandle(h);
        }
    }
}
fn arquivo_das_quedas() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Vitrine").join("jogos-quick-resume.txt")) }
/// O jogo caiu logo depois de a peça entrar: nele ela não entra mais.
fn anotar_queda(exe: &str) {
    use std::io::Write;
    eprintln!("quick resume: {exe} caiu logo depois de abrir; a peça não entra mais nele");
    if let Some(mut f) = arquivo_das_quedas().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()) { let _ = writeln!(f, "{exe}"); }
}
fn ja_caiu(exe: &str) -> bool {
    arquivo_das_quedas().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|t| crate::jogo_sem_foco::quedas_em(&t, exe) > 0)
}

/// A peça nos processos da sessão atual.
#[derive(Default)]
pub struct Pecas { v: Vec<Entrada>, recusados: Vec<(u32, u64)> }
impl Pecas {
    /// Ainda não entrou em ninguém: vale olhar o jogo mais vezes.
    pub fn com_pressa(&self) -> bool { ligado() && placa_serve() && self.recusados.is_empty() && self.v.iter().all(|e| e.filho.is_some()) }
    pub fn pronta(&self, pid: u32, nasceu: u64) -> bool { self.v.iter().any(|e| (e.pid, e.nasceu) == (pid, nasceu) && e.pronta) }
    /// Chamada enquanto o jogo abre, e depois a cada olhada na sessão.
    pub fn cuidar(&mut self, alvo: &Target, raiz: Option<&Path>, origem: &str, steam_id: u32) {
        for e in self.v.iter_mut() {
            let Some(c) = e.filho.as_mut() else { continue };
            match c.try_wait() {
                Ok(None) if e.quando.elapsed() < Duration::from_secs(20) => {}
                Ok(None) => { let _ = c.kill(); let _ = c.wait(); e.filho = None; }
                r => {
                    e.pronta = r.is_ok_and(|s| s.is_some_and(|s| s.success()));
                    eprintln!("quick resume: a peça {} em {} ({} ms)", if e.pronta { "entrou" } else { "não entrou" }, e.exe, e.quando.elapsed().as_millis());
                    e.filho = None;
                }
            }
        }
        let quem = (alvo.pid, alvo.born);
        if !ligado() || !placa_serve() || self.recusados.contains(&quem) || self.v.iter().any(|e| (e.pid, e.nasceu) == quem) { return; }
        match self.pode(alvo, origem, steam_id) {
            Some(false) => { self.recusados.push(quem); return; }
            None => return,
            Some(true) => {}
        }
        let exe = Path::new(&alvo.exe);
        let raiz = raiz.map_or_else(|| crate::tela_cheia::raiz_do_exe(exe), Path::to_path_buf);
        let filho = condutor().zip(peca()).and_then(|(c, peca)| Command::new(c).args(["entrar", &alvo.pid.to_string(), &alvo.born.to_string(), &alvo.exe]).arg(raiz).arg(peca)
            .creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok());
        if filho.is_none() { self.recusados.push(quem); return; }
        let processo = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, alvo.pid).ok() };
        self.v.push(Entrada { pid: alvo.pid, nasceu: alvo.born, exe: alvo.exe.clone(), filho, quando: Instant::now(), pronta: false, processo });
    }
    /// `None`: ainda não dá para saber (a loja não respondeu se o jogo é online).
    fn pode(&self, alvo: &Target, origem: &str, steam_id: u32) -> Option<bool> {
        use crate::{crack_hv::script_do_jogo, jogo_online::{de_loja, parecer, Parecer}, jogo_sem_foco::{arquitetura, protegido}};
        let agora = unsafe { let f = GetSystemTimeAsFileTime(); (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 };
        let ja_tem = ponte_de(alvo.pid, alvo.born, |p| p.pronta.load(Acquire) == 1) == Some(true);
        if !ja_tem && agora.saturating_sub(alvo.born) > RECEM_ABERTO { return Some(false); }
        let exe = Path::new(&alvo.exe);
        if arquitetura(exe) != Some("x64") || protegido(origem) || protegido(&alvo.exe) || ja_caiu(&alvo.exe) { return Some(false); }
        if script_do_jogo(Path::new(origem)).is_some() || script_do_jogo(exe).is_some() { return Some(false); }
        match parecer(steam_id, de_loja(origem) || de_loja(&alvo.exe)) { Parecer::Pode => Some(true), Parecer::NaoPode => Some(false), Parecer::Esperando => None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_lista_acha_o_jogo_e_avisa_ao_desligar() {
        let g = |alvo: &str, nome: &str, pid| Guardado {
            jogo: Active { target: alvo.into(), name: nome.into(), steam_id: 0, xbox_id: None, processes: vec![crate::session_store::Identity { pid, created: 1, exe: alvo.into() }], checkpoint: 0 },
            pid, nasceu: 1, mb: 0, quando: 0,
        };
        assert!(!guardado("C:\\A\\a.exe") && aviso_ao_desligar().is_none());
        com_lista(|l| l.push(g("C:\\A\\a.exe", "Alfa", 11)));
        assert!(guardado("c:\\a\\A.EXE") && !guardado("C:\\B\\b.exe") && e_guardado(11) && !e_guardado(12));
        assert_eq!(aviso_ao_desligar().unwrap(), "Alfa está guardado no quick resume e vai fechar.");
        com_lista(|l| l.push(g("C:\\B\\b.exe", "Beta", 12)));
        assert_eq!(lista().iter().map(|g| g.jogo.name.as_str()).collect::<Vec<_>>(), ["Beta", "Alfa"], "o mais novo primeiro");
        assert!(aviso_ao_desligar().unwrap().starts_with("2 jogos"));
        assert_eq!(tirar("c:\\b\\b.exe").unwrap().pid, 12);
        com_lista(|l| l.clear());
        assert!(!e_guardado(11));
    }
    #[test]
    fn a_pagina_guarda_o_aberto_volta_aos_guardados_e_pergunta_antes_de_fechar() {
        let v = exemplo();
        let t = |v: &crate::dlss5::Vista, i: usize| v.linhas[i].textos.clone().unwrap();
        assert_eq!((v.linhas.len(), t(&v, 0).chave.as_str(), t(&v, 0).no_x), (4, O_ABERTO, ""));
        assert_eq!((v.linhas[1].valor.as_str(), t(&v, 1).no_a, t(&v, 1).no_x), ("há 12 min", "Voltar ao jogo", "Fechar o jogo"));
        assert!(t(&v, 1).explica.contains("19 GB") && !t(&v, 3).explica.contains("GB de"));
        let g = Guardado { jogo: Active { target: "a".into(), name: "A".into(), steam_id: 0, xbox_id: None, processes: Vec::new(), checkpoint: 0 }, pid: 0, nasceu: 0, mb: 0, quando: 0 };
        let v = montar(&[g], None, Some(0), "recado");
        assert_eq!((v.linhas[0].valor.as_str(), t(&v, 0).no_a, v.aviso.as_str()), ("Fechar?", "Fechar o jogo", "recado"));
        let v = montar(&[], None, None, "");
        assert_eq!((v.linhas.len(), t(&v, 0).chave.as_str(), v.linhas[0].dicas().as_str()), (1, "", "[B] Voltar"));
    }
    #[test]
    fn o_que_o_condutor_diz() {
        let d = "OK jogo=17480 gravou=2661 arquivo=9000 total=5.72\n";
        assert_eq!((valor(d, "jogo"), valor(d, "total"), valor(d, "nada")), (17480, 5, 0));
        assert_ne!(arquivo("C:\\A\\a.exe"), arquivo("C:\\B\\a.exe"));
        assert_eq!(arquivo("C:\\A\\a.exe"), arquivo("c:\\a\\A.exe"));
    }
}
