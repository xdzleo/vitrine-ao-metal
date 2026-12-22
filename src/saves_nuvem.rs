//! Os saves na nuvem da pessoa (Google Drive e os outros de `nuvem.rs`): o que sobe, o que desce
//! e quando.
//!
//! UMA PASTA POR JOGO, UM ZIP POR VERSÃO. Cada vez que o save muda, uma versão nova sobe, e as
//! dez últimas ficam. Tudo o que é preciso para decidir está no NOME do arquivo (quando, de que
//! PC, o resumo do conteúdo): saber se há save novo é listar uma pasta, sem baixar nada.
//!
//! QUEM DECIDE NÃO É A DATA. O relógio de um PC pode estar errado, e abrir um jogo já muda a data
//! dos arquivos. Aqui fica anotado o resumo dos dois lados na última vez em que estiveram iguais:
//! - só este PC mudou: sobe;
//! - só a nuvem mudou: desce;
//! - os dois mudaram, ou nunca estiveram iguais: ninguém troca nada, e a pessoa escolhe na ficha.
//!
//! O QUE VAI NO ZIP: os saves do PC e os dos emuladores de Steam dos repacks, ou o save do
//! emulador de console (ver `saves_emuladores.rs`). Os caminhos são por lugar (`documentos/…`,
//! `appdata/…`), e cada PC resolve os dele.
//!
//! O QUE DESCE É CONFERIDO: nenhum arquivo sai dos lugares onde aquele jogo grava save, programa
//! nenhum é aceito, o conteúdo tem de bater com o resumo, e o save que estava no PC vai antes
//! para `saves-backup`.

use super::saves_emuladores as emu;
use super::*;
use crate::nuvem::{self, Destino};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Quantas versões de cada jogo ficam na nuvem.
const VERSOES: usize = 10;
/// Um save deste tamanho (o Baldur's Gate 3 passa de 1 GB) encheria a conta: ficam menos versões.
const GRANDE: u64 = 200 * 1024 * 1024;
const VERSOES_GRANDE: usize = 3;
/// Daqui para cima o save só sobe quando a pessoa pede, e ficam duas versões: a conta grátis do
/// Google tem 15 GB, e mandar 1,6 GB a cada partida a encheria em poucos dias.
const ENORME: u64 = 1024 * 1024 * 1024;
const VERSOES_ENORME: usize = 2;
const SO_A_MAO: &str = "o save passa de 1 GB: ele só sobe quando você pede, nos Ajustes do jogo";
/// O maior save que sobe, somado: acima disso é pasta de jogo achada por engano. Abaixo de 4 GB
/// também porque é o que o zip comum leva.
const MAIOR: u64 = 3 * 1024 * 1024 * 1024;
const MUITOS: usize = 20_000;
/// Quanto o jogo espera a nuvem responder antes de abrir.
const ESPERA_ABRIR: Duration = Duration::from_secs(12);
const ESPERA: Duration = Duration::from_secs(60);
/// Conferida há menos que isto, a nuvem não é consultada de novo antes de abrir o jogo.
const CONFERIDA: Duration = Duration::from_secs(90);

fn trava<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Um erro, e se vale tentar de novo sozinho mais tarde (a rede caiu, o arquivo está em uso).
#[derive(Debug)]
pub(super) struct Falha {
    pub motivo: String,
    pub passa: bool,
}
fn passa(motivo: impl Into<String>) -> Falha {
    Falha { motivo: motivo.into(), passa: true }
}
fn fica(motivo: impl Into<String>) -> Falha {
    Falha { motivo: motivo.into(), passa: false }
}

/* ------------------------------------------------------------------ */
/* O save de um jogo neste PC                                          */
/* ------------------------------------------------------------------ */

/// Onde um arquivo que vem da nuvem pode ser escrito.
#[derive(Clone, Debug, Default)]
pub(super) enum Regra {
    /// Em qualquer canto dos lugares da unidade: são só pastas de save do emulador.
    #[default]
    Livre,
    /// Só onde o jogo grava: os caminhos do Ludusavi já resolvidos neste PC.
    Padroes(Vec<String>),
}

/// O que sobe e desce junto: o save de um jogo, ou o cartão de memória que vários dividem.
#[derive(Clone, Debug, Default)]
pub(super) struct Unidade {
    /// O nome da pasta na nuvem: o mesmo em todos os PCs.
    pub chave: String,
    pub nome: String,
    /// De onde é ("RPCS3", "PC"), para a ficha.
    pub origem: String,
    /// Os lugares deste PC: nome e pasta.
    pub bases: Vec<(String, PathBuf)>,
    /// `lugar/resto` e o arquivo.
    pub arquivos: Vec<(String, PathBuf)>,
    pub regra: Regra,
    /// O nome da ROM, no lugar de `{rom}`.
    pub rom: String,
    /// O que falta neste PC para receber o save (vazio: nada).
    pub falta: String,
}

/// Programa nunca é save: um zip trocado na nuvem não pode pôr nada que rode neste PC.
const PROGRAMAS: &[&str] = &["exe", "dll", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "msi", "msp", "scr", "com", "pif", "reg", "cpl", "sys", "ocx", "asi", "jar", "inf", "scf", "application"];
/// O que muda a cada abertura e não guarda progresso.
const RUIDO: &[&str] = &["log", "tmp", "dmp", "mdmp", "lock", "tungsten-novo"];
/// O registro que o Unity grava ao lado dos saves.
const RUIDO_NOMES: &[&str] = &["output_log.txt"];

fn extensao(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

impl Unidade {
    pub(super) fn compartilhada(&mut self, chave: &str, nome: &str) {
        self.chave = chave.into();
        self.nome = nome.into();
    }

    /// Onde o arquivo `lugar/resto` fica neste PC. `Err`: por que não dá.
    pub(super) fn onde(&self, modelo: &str) -> Result<PathBuf, String> {
        if let Some((_, p)) = self.arquivos.iter().find(|(m, _)| m.eq_ignore_ascii_case(modelo)) { return Ok(p.clone()); }
        let (lugar, resto) = modelo.split_once('/').ok_or("caminho sem lugar")?;
        let Some((_, base)) = self.bases.iter().find(|(l, _)| l == lugar) else {
            return Err(if self.falta.is_empty() { "este PC não tem a pasta desse save".into() } else { self.falta.clone() });
        };
        let mut p = base.clone();
        for parte in resto.split('/') {
            let parte = parte.replace("{rom}", &self.rom);
            let reservado = matches!(parte.split('.').next().unwrap_or("").trim().to_ascii_lowercase().as_str(), "con" | "prn" | "aux" | "nul")
                || parte.len() >= 4 && matches!(parte.get(..3).map(str::to_ascii_lowercase).as_deref(), Some("com" | "lpt")) && parte[3..].split('.').next().is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
            // `:` abre outro disco ou um fluxo escondido do arquivo; ponto no fim o Windows ignora.
            if parte.is_empty() || parte.ends_with(['.', ' ']) || reservado || parte.chars().any(|c| "<>:\"|?*\\".contains(c) || c.is_control()) {
                return Err("caminho estranho".into());
            }
            p.push(parte);
        }
        if PROGRAMAS.contains(&extensao(&p).as_str()) { return Err("programa não é save".into()); }
        if let Regra::Padroes(v) = &self.regra {
            if !v.iter().any(|padrao| cabe(padrao, &p)) { return Err("fora das pastas de save deste jogo".into()); }
        }
        Ok(p)
    }

    fn limpar(&mut self) {
        self.arquivos.retain(|(_, p)| { let e = extensao(p); !PROGRAMAS.contains(&e.as_str()) && !RUIDO.contains(&e.as_str()) && !RUIDO_NOMES.contains(&nome(p).to_lowercase().as_str()) });
        self.arquivos.sort();
        self.arquivos.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    }

    fn quando(&self) -> Option<SystemTime> {
        self.arquivos.iter().filter_map(|(_, f)| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max()
    }
}

/// O caminho está num lugar que o padrão (com `*` e `**`) alcança, ou dentro dele?
fn cabe(padrao: &str, caminho: &Path) -> bool {
    fn ir(p: &[&str], c: &[&str]) -> bool {
        match (p.first(), c.first()) {
            // O padrão acabou: é a própria pasta (ou arquivo), e tudo o que há dentro serve.
            (None, _) => true,
            (Some(&"**"), _) => ir(&p[1..], c) || (!c.is_empty() && ir(p, &c[1..])),
            (Some(a), Some(b)) => casa(a, b) && ir(&p[1..], &c[1..]),
            (Some(_), None) => false,
        }
    }
    let texto = caminho.to_string_lossy().replace('/', "\\");
    let p: Vec<&str> = padrao.split('\\').filter(|x| !x.is_empty()).collect();
    let c: Vec<&str> = texto.split('\\').filter(|x| !x.is_empty()).collect();
    // Um padrão curto demais (`C:\*`) não diz nada sobre save.
    p.len() >= 3 && ir(&p, &c)
}

/// A conta da Steam usada por último neste PC (`userdata/<número>`).
fn conta_steam() -> Option<PathBuf> {
    std::fs::read_dir(steam_raiz()?.join("userdata")).ok()?.flatten().map(|e| e.path())
        .filter(|p| nome(p).parse::<u64>().is_ok_and(|n| n != 0))
        .max_by_key(|p| std::fs::metadata(p.join("config/localconfig.vdf")).and_then(|m| m.modified()).ok())
}

/// Os lugares do Windows, os mais fundos primeiro: o arquivo fica com o mais específico.
fn lugares_do_pc(base: Option<&Path>) -> Vec<(String, PathBuf)> {
    let env = |v: &str| std::env::var_os(v).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut v: Vec<(&str, Option<PathBuf>)> = vec![
        ("jogo", base.map(Path::to_path_buf)),
        ("steam-usuario", conta_steam()),
        ("documentos", crate::conquistas_emu::documentos()),
        ("localappdata", env("LOCALAPPDATA")),
        ("localappdatalow", env("USERPROFILE").map(|u| u.join("AppData").join("LocalLow"))),
        ("appdata", env("APPDATA")),
        ("publico", env("PUBLIC")),
        ("programdata", env("PROGRAMDATA")),
        ("usuario", env("USERPROFILE")),
    ];
    // A pasta do jogo, a da Steam e as de emulador ganham da genérica que as contém.
    v.sort_by_key(|(n, p)| (*n != "jogo", std::cmp::Reverse(p.as_ref().map_or(0, |p| p.components().count()))));
    v.into_iter().filter_map(|(n, p)| Some((n.to_string(), p?))).collect()
}

fn sem_caixa(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// O que vem depois de `base`, sem ligar para maiúsculas (o Windows não liga).
fn relativo(base: &Path, f: &Path) -> Option<String> {
    let (b, c) = (sem_caixa(base), sem_caixa(f));
    let resto = c.strip_prefix(b.trim_end_matches('\\'))?;
    if !resto.starts_with('\\') { return None; }
    // Pelas partes: a minúscula de uma letra pode ter outro tamanho.
    let n = base.components().count();
    Some(f.components().skip(n).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
}

/* A STEAM CLOUD JÁ TRAZ O SAVE ANTES DE ABRIR O JOGO. Pôr o da nuvem por cima, na mesma hora,
 * faria a Steam ver "mudou aqui e mudou lá" e parar o jogo para perguntar. Nos jogos em que ela
 * trabalha, a nuvem da pessoa recebe o save de cada partida, e só desce quando ela manda. */
fn pela_steam(jogo: &Jogo) -> bool {
    if jogo.steam_id == 0 || !jogo.alvo.to_lowercase().starts_with("steam:") { return false; }
    let Some(conta) = conta_steam().filter(|c| c.join(jogo.steam_id.to_string()).join("remotecache.vdf").is_file()) else { return false };
    let Ok(t) = std::fs::read(conta.join("config/localconfig.vdf")) else { return false };
    steam_sincroniza(&String::from_utf8_lossy(&t), jogo.steam_id)
}

/// `apps/<id>/cloud/last_sync_state` diz que a Steam sincroniza este jogo.
fn steam_sincroniza(localconfig: &str, id: u32) -> bool {
    let id = id.to_string();
    let mut blocos: Vec<String> = Vec::new();
    for p in crate::installed::parse_vdf(localconfig) {
        blocos.truncate(p.depth);
        let chave = p.key.to_lowercase();
        if p.value.is_empty() { blocos.push(chave); continue; }
        if chave == "last_sync_state" && blocos.ends_with(&["apps".into(), id.clone(), "cloud".into()]) {
            return matches!(p.value.as_str(), "synchronized" | "changesincloud" | "changeslocally" | "syncing" | "pending" | "conflict");
        }
    }
    false
}

const HYDRA: &str = "emulador-steam";

/// O save deste jogo neste PC. `Err`: por que ele não vai para a nuvem.
pub(super) fn unidade(jogo: &Jogo, man: &Manifesto, reg: &Registro) -> Result<Unidade, String> {
    let aprendidos = reg.aprendidos.get(&jogo.alvo).cloned().unwrap_or_default();
    if emu::e_emulador(&jogo.alvo) {
        let mut u = emu::unidade(&jogo.alvo, &aprendidos)?;
        if let Some(par) = reg.pares.get(&u.chave).filter(|p| !p.arquivos.is_empty()) {
            u = emu::unidade(&jogo.alvo, &[aprendidos, par.arquivos.clone()].concat())?;
        }
        com_os_conhecidos(&mut u, reg);
        return Ok(u);
    }
    let alvo = jogo.alvo.to_lowercase();
    if alvo.starts_with(crate::xbox_loja::JOGAR) || alvo.starts_with(crate::xbox_loja::PREFIXO) {
        return Err("a nuvem do Xbox já guarda o save desta versão".into());
    }
    let j = com_pasta_e_appid(jogo);
    let entrada_do_jogo = entrada(man, &j);
    let no_pc = origens_do_pc(&j, man);
    if man.jogos.is_empty() && no_pc.hydra.is_none() && perfil(&j.nome).is_none() {
        return Err("a lista de onde cada jogo grava ainda não foi baixada; ela vem sozinha com a internet".into());
    }
    let id = if j.steam_id != 0 && j.steam_id != 480 { j.steam_id } else { entrada_do_jogo.map_or(0, |e| e.steam) };
    let mut u = Unidade {
        chave: if id != 0 { format!("steam-{id}") } else { format!("pc-{}", emu::apelido(&crate::steam::strip_repack_noise(&j.nome))) },
        nome: jogo.nome.clone(),
        origem: "PC".into(),
        bases: lugares_do_pc(no_pc.pasta.as_deref()),
        ..Default::default()
    };
    // A pasta inteira do jogo não é save, e o cache da versão da loja é do Xbox.
    let do_jogo = no_pc.pasta.as_deref().map(sem_caixa).unwrap_or_default();
    let mut padroes: Vec<String> = no_pc.padroes.into_iter()
        .filter(|p| { let p = p.trim_end_matches(['\\', '*']).to_lowercase(); p != do_jogo && !p.contains("\\appdata\\local\\packages\\") }).collect();
    if let Some(h) = &no_pc.hydra {
        if let Some(raiz) = h.raizes.first().or(h.pasta_nova.as_ref()) {
            padroes.push(raiz.to_string_lossy().into_owned());
            u.bases.insert(0, (HYDRA.into(), raiz.clone()));
        }
    }
    if padroes.is_empty() { return Err("não se sabe onde este jogo grava o save".into()); }
    let outra_conta = |f: &Path| {
        let c = sem_caixa(f);
        c.contains("\\userdata\\") && !u.bases.iter().any(|(l, b)| l == "steam-usuario" && relativo(b, f).is_some())
    };
    for f in [Some(&no_pc.pc), Some(&no_pc.steam), no_pc.hydra.as_ref()].into_iter().flatten().flat_map(|f| &f.pc_arquivos) {
        // O save de outra pessoa que usa a Steam neste PC não é desta.
        if outra_conta(f) || !padroes.iter().any(|p| cabe(p, f)) { continue; }
        if let Some((lugar, rel)) = u.bases.iter().find_map(|(l, b)| Some((l, relativo(b, f)?))) { u.arquivos.push((format!("{lugar}/{rel}"), f.clone())); }
    }
    u.regra = Regra::Padroes(padroes);
    if no_pc.pasta.is_none() { u.falta = "instale o jogo neste PC antes: o save fica na pasta dele".into(); }
    com_os_conhecidos(&mut u, reg);
    Ok(u)
}

/// Os arquivos que vieram da nuvem contam como deste jogo, mesmo que a busca não os ache.
fn com_os_conhecidos(u: &mut Unidade, reg: &Registro) {
    for m in reg.pares.get(&u.chave).map(|p| p.arquivos.clone()).unwrap_or_default() {
        if u.arquivos.iter().any(|(x, _)| x.eq_ignore_ascii_case(&m)) { continue; }
        if let Some(p) = u.onde(&m).ok().filter(|p| p.is_file()) { u.arquivos.push((m, p)); }
    }
    u.limpar();
}

/// O resumo de um arquivo, lembrado enquanto o tamanho e a data não mudam.
fn resumo_do_arquivo(p: &Path) -> std::io::Result<(String, u64)> {
    type Lembrados = HashMap<PathBuf, (u64, SystemTime, String)>;
    static LEMBRADOS: Mutex<Option<Lembrados>> = Mutex::new(None);
    let m = std::fs::metadata(p)?;
    let (tamanho, data) = (m.len(), m.modified()?);
    if let Some((_, _, h)) = trava(&LEMBRADOS).get_or_insert_with(HashMap::new).get(p).filter(|(t, d, _)| *t == tamanho && *d == data) { return Ok((h.clone(), tamanho)); }
    let h = resumir(&mut std::fs::File::open(p)?, &mut std::io::sink())?.0;
    // Gravado agora mesmo, ainda pode mudar sem a data mudar: não se lembra.
    if data.elapsed().is_ok_and(|e| e > Duration::from_secs(3)) {
        trava(&LEMBRADOS).get_or_insert_with(HashMap::new).insert(p.to_path_buf(), (tamanho, data, h.clone()));
    }
    Ok((h, tamanho))
}

/// Copia e resume ao mesmo tempo: (sha256, bytes).
fn resumir(de: &mut impl Read, para: &mut impl Write) -> std::io::Result<(String, u64)> {
    use sha2::Digest;
    let (mut h, mut total, mut b) = (sha2::Sha256::new(), 0u64, vec![0u8; 256 * 1024]);
    loop {
        let n = de.read(&mut b)?;
        if n == 0 { break; }
        h.update(&b[..n]);
        para.write_all(&b[..n])?;
        total += n as u64;
    }
    Ok((h.finalize().iter().map(|b| format!("{b:02x}")).collect(), total))
}

/// A identidade de um save: os nomes e o conteúdo, sem data nem caminho deste PC.
fn identidade<'a>(itens: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    resumo(itens.map(|(m, h)| format!("{}|{h}", m.to_lowercase())).collect())[..].chars().take(16).collect()
}

/// Quanto o save ocupa na nuvem: o mesmo conteúdo em dois lugares conta uma vez só.
fn peso(u: &Unidade) -> u64 {
    let mut vistos = std::collections::HashSet::new();
    u.arquivos.iter().filter_map(|(_, f)| resumo_do_arquivo(f).ok()).filter(|(h, _)| vistos.insert(h.clone())).map(|(_, t)| t).sum()
}

/// O resumo do save deste PC. `None`: não há save.
fn estado_local(u: &Unidade) -> Result<Option<String>, Falha> {
    if u.arquivos.is_empty() { return Ok(None); }
    if u.arquivos.len() > MUITOS { return Err(fica(format!("a pasta do save tem {} arquivos, mais do que a nuvem aceita", u.arquivos.len()))); }
    let mut itens = Vec::new();
    let mut total = 0;
    let mut vistos = std::collections::HashSet::new();
    for (m, f) in &u.arquivos {
        let (h, t) = resumo_do_arquivo(f).map_err(|e| passa(format!("{}: {e}", nome(f))))?;
        if vistos.insert(h.clone()) { total += t; }
        if total > MAIOR { return Err(fica("o save passa de 3 GB, mais do que a nuvem aceita")); }
        itens.push((m.as_str(), h));
    }
    Ok(Some(identidade(itens.iter().map(|(m, h)| (*m, h.as_str())))))
}

/* ------------------------------------------------------------------ */
/* As versões na nuvem                                                 */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Versao {
    /// Quando subiu. Sempre maior que o da anterior: é a ordem das versões.
    enviado: u64,
    /// A data do save.
    pub quando: u64,
    pub arquivos: usize,
    pub id: String,
    pub pc: String,
    nome: String,
}

fn so_de_nome(s: &str, maximo: usize) -> String {
    let s: String = s.chars().map(|c| if "<>:\"/\\|?*()[]{}%#&$!@`'".contains(c) || c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(maximo).collect::<String>().trim().trim_matches('.').to_string()
}

/// `Celeste - 22-12-2026 14h30 - SALA (1798000000-1797999990-3-0123456789abcdef).zip`
fn nome_da_versao(jogo: &str, pc: &str, enviado: u64, quando: u64, n: usize, id: &str) -> String {
    let dia = crate::perfil::dia_br(quando).replace('/', "-");
    let pc = so_de_nome(&pc.replace(" - ", " "), 24);
    format!("{} - {dia} - {} ({enviado}-{quando}-{n}-{id}).zip", so_de_nome(jogo, 60), if pc.is_empty() { "PC" } else { &pc })
}

fn ler_versao(nome: &str) -> Option<Versao> {
    let (frente, dados) = nome.strip_suffix(").zip")?.rsplit_once(" (")?;
    let v: Vec<&str> = dados.split('-').collect();
    let [enviado, quando, n, id] = v[..] else { return None };
    if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    Some(Versao { enviado: enviado.parse().ok()?, quando: quando.parse().ok()?, arquivos: n.parse().ok()?, id: id.into(),
        pc: frente.rsplit(" - ").next().unwrap_or_default().into(), nome: nome.into() })
}

/// As versões de um jogo, a última primeiro. O que não for nosso na pasta é ignorado.
fn versoes(nomes: &[String]) -> Vec<Versao> {
    let mut v: Vec<Versao> = nomes.iter().filter_map(|n| ler_versao(n)).collect();
    v.sort_by(|a, b| b.enviado.cmp(&a.enviado).then_with(|| b.id.cmp(&a.id)));
    v
}

/* ------------------------------------------------------------------ */
/* O registro                                                          */
/* ------------------------------------------------------------------ */

/// Como os dois lados estavam na última vez em que foram o mesmo save.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Par {
    local: String,
    nuvem: String,
    #[serde(default)]
    pub arquivos: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Pendente {
    jogo: Jogo,
    vistos: Vistos,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Registro {
    /// Por unidade. Valem para uma conta: trocar de nuvem os esquece.
    #[serde(default)]
    pub pares: HashMap<String, Par>,
    /// Por jogo: os saves que uma partida mostrou serem dele.
    #[serde(default)]
    pub aprendidos: HashMap<String, Vec<String>>,
    /// O que ainda não subiu (sem internet, por exemplo).
    #[serde(default)]
    fila: Vec<Pendente>,
}

static REGISTRO: Mutex<()> = Mutex::new(());

impl Registro {
    fn ler(dir: &Path) -> Self {
        std::fs::read(dir.join("estado.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn mudar(dir: &Path, f: impl FnOnce(&mut Self)) {
        let _um = trava(&REGISTRO);
        let mut r = Self::ler(dir);
        f(&mut r);
        let _ = std::fs::create_dir_all(dir);
        if let Ok(json) = serde_json::to_vec(&r) { let _ = crate::update_store::atomic(&dir.join("estado.json"), &json); }
    }
}

/// Outra conta: o que se sabia da anterior não diz nada sobre esta.
pub(super) fn trocou() {
    Registro::mudar(&nuvem::pasta_local(), |r| { r.pares.clear(); r.fila.clear(); });
    trava(&CONFERIDOS).clear();
}

/* ------------------------------------------------------------------ */
/* A decisão                                                           */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decisao {
    /// Não há save em lado nenhum.
    Nada,
    Iguais,
    Subir,
    Descer,
    /// Os dois mudaram: quem escolhe é a pessoa.
    Conflito,
}

fn decidir(local: Option<&str>, nuvem: Option<&str>, par: Option<&Par>) -> Decisao {
    match (local, nuvem) {
        (None, None) => Decisao::Nada,
        (Some(_), None) => Decisao::Subir,
        (None, Some(_)) => Decisao::Descer,
        (Some(l), Some(n)) if l == n => Decisao::Iguais,
        (Some(l), Some(n)) => match par {
            None => Decisao::Conflito,
            Some(p) => match (p.local != l, p.nuvem != n) {
                (false, false) => Decisao::Iguais,
                (true, false) => Decisao::Subir,
                (false, true) => Decisao::Descer,
                (true, true) => Decisao::Conflito,
            },
        },
    }
}

/// A nuvem e a pasta deste PC onde o registro mora. Nos testes, outra de cada.
pub(super) struct Contexto {
    destino: Destino,
    dir: PathBuf,
    pc: String,
}

impl Contexto {
    pub(super) fn atual() -> Result<Self, String> {
        Ok(Self { destino: nuvem::destino()?, dir: nuvem::pasta_local(), pc: std::env::var("COMPUTERNAME").unwrap_or_default() })
    }
}

pub(super) struct Exame {
    pub unidade: Unidade,
    local: Option<String>,
    versoes: Vec<Versao>,
    pub decisao: Decisao,
    /// A Steam Cloud cuida deste jogo (ver `pela_steam`).
    pela_steam: bool,
}

impl Exame {
    pub(super) fn topo(&self) -> Option<&Versao> {
        self.versoes.first()
    }
}

/// Compara o save deste PC com o da nuvem.
fn examinar(c: &Contexto, jogo: &Jogo, man: &Manifesto, limite: Duration) -> Result<Exame, Falha> {
    let u = unidade(jogo, man, &Registro::ler(&c.dir)).map_err(fica)?;
    comparar(c, jogo, u, None, limite)
}

/// `nomes`: a lista da pasta na nuvem, quando já se tem.
fn comparar(c: &Contexto, jogo: &Jogo, unidade: Unidade, nomes: Option<&[String]>, limite: Duration) -> Result<Exame, Falha> {
    let reg = Registro::ler(&c.dir);
    let local = estado_local(&unidade)?;
    let versoes = match nomes {
        Some(n) => versoes(n),
        None => versoes(&c.destino.listar(&unidade.chave, limite).map_err(passa)?),
    };
    let decisao = decidir(local.as_deref(), versoes.first().map(|v| v.id.as_str()), reg.pares.get(&unidade.chave));
    let e = Exame { unidade, local, versoes, decisao, pela_steam: pela_steam(jogo) };
    // Iguais sem nunca terem sido ligados (o mesmo save copiado à mão): agora estão.
    if e.decisao == Decisao::Iguais && !reg.pares.contains_key(&e.unidade.chave) { anotar(c, &e, e.local.clone(), e.topo().map(|v| v.id.clone())); }
    Ok(e)
}

fn anotar(c: &Contexto, e: &Exame, local: Option<String>, nuvem: Option<String>) {
    let (Some(local), Some(nuvem)) = (local, nuvem) else { return };
    let arquivos = e.unidade.arquivos.iter().map(|a| a.0.clone()).collect();
    Registro::mudar(&c.dir, |r| { r.pares.insert(e.unidade.chave.clone(), Par { local, nuvem, arquivos }); });
}

/* ------------------------------------------------------------------ */
/* Subir                                                               */
/* ------------------------------------------------------------------ */

#[derive(serde::Serialize, serde::Deserialize)]
struct Item {
    /// `lugar/resto`, e o nome dentro do zip.
    m: String,
    sha256: String,
    bytes: u64,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Indice {
    versao: u32,
    jogo: String,
    chave: String,
    arquivos: Vec<Item>,
}
const INDICE: &str = "tungsten.json";

/// Uma pasta de trabalho que some no fim, dê certo ou não.
struct Oficina(PathBuf);
impl Oficina {
    fn nova(dir: &Path) -> Result<Self, Falha> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let p = dir.join("trabalho").join(format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).map_err(|e| passa(e.to_string()))?;
        Ok(Self(p))
    }
}
impl Drop for Oficina {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn subir(c: &Contexto, e: &Exame) -> Result<String, Falha> {
    let oficina = Oficina::nova(&c.dir)?;
    let pacote = oficina.0.join("save.zip");
    let erro = |e: std::io::Error| passa(format!("não deu para ler o save: {e}"));
    let u = &e.unidade;
    let (mut itens, mut postos, mut peso) = (Vec::new(), std::collections::HashSet::new(), 0u64);
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&pacote).map_err(erro)?);
        let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (m, f) in &u.arquivos {
            // A Steam guarda uma cópia do que o jogo grava na pasta dele: o índice traz os dois
            // lugares, e o zip leva o conteúdo uma vez só.
            let (sha256, bytes) = resumo_do_arquivo(f).map_err(erro)?;
            if postos.contains(&sha256) { itens.push(Item { m: m.clone(), sha256, bytes }); continue; }
            z.start_file(m.as_str(), opcoes).map_err(|e| passa(e.to_string()))?;
            let (sha256, bytes) = resumir(&mut std::fs::File::open(f).map_err(erro)?, &mut z).map_err(erro)?;
            if postos.insert(sha256.clone()) { peso += bytes; }
            itens.push(Item { m: m.clone(), sha256, bytes });
        }
        z.start_file(INDICE, opcoes).map_err(|e| passa(e.to_string()))?;
        let id = Indice { versao: 1, jogo: u.nome.clone(), chave: u.chave.clone(), arquivos: itens };
        z.write_all(&serde_json::to_vec_pretty(&id).unwrap_or_default()).map_err(erro)?;
        z.finish().map_err(|e| passa(e.to_string()))?;
        itens = id.arquivos;
    }
    // A identidade é a do que foi para o zip, e não a de antes: o jogo pode ter gravado no meio.
    let id = identidade(itens.iter().map(|i| (i.m.as_str(), i.sha256.as_str())));
    let quando = u.quando().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or_else(agora_s, |d| d.as_secs());
    // Um relógio atrasado não deixa a versão nova atrás da que já está lá.
    let enviado = agora_s().max(e.topo().map_or(0, |v| v.enviado + 1));
    let nome = nome_da_versao(&u.nome, &c.pc, enviado, quando, itens.len(), &id);
    c.destino.enviar(&pacote, &u.chave, &nome).map_err(passa)?;
    anotar(c, e, Some(id.clone()), Some(id));
    // As mais velhas saem. Uma que não saiu agora sai na próxima.
    let guardar = if peso > ENORME { VERSOES_ENORME } else if peso > GRANDE { VERSOES_GRANDE } else { VERSOES };
    for v in e.versoes.iter().skip(guardar - 1) { let _ = c.destino.apagar(&u.chave, &v.nome); }
    Ok(format!("{} na nuvem", quantos(itens.len())))
}

fn quantos(n: usize) -> String {
    if n == 1 { "1 arquivo".into() } else { format!("{n} arquivos") }
}

/* ------------------------------------------------------------------ */
/* Descer                                                              */
/* ------------------------------------------------------------------ */

fn descer(c: &Contexto, e: &Exame, jogo: &Jogo) -> Result<String, Falha> {
    let v = e.topo().ok_or_else(|| fica("não há save na nuvem"))?;
    let u = &e.unidade;
    if u.bases.is_empty() { return Err(fica(if u.falta.is_empty() { "este PC não tem onde pôr esse save".to_string() } else { u.falta.clone() })); }
    let oficina = Oficina::nova(&c.dir)?;
    let pacote = oficina.0.join("save.zip");
    c.destino.baixar(&u.chave, &v.nome, &pacote).map_err(passa)?;
    let itens = abrir(&pacote, &oficina.0.join("arquivos"), v)?;

    let (mut pares, mut fora) = (Vec::new(), String::new());
    for (m, f) in &itens {
        match u.onde(m) {
            Ok(p) => pares.push((f.clone(), p)),
            Err(motivo) => if fora.is_empty() { fora = motivo },
        }
    }
    if pares.is_empty() { return Err(fica(fora)); }
    let postos: Vec<PathBuf> = pares.iter().map(|(_, p)| p.clone()).collect();
    pares.retain(|(de, para)| !iguais(de, para));
    if !pares.is_empty() {
        // Tudo o que este PC tinha do jogo, e não só o que vai ser trocado.
        let mut antes: Vec<PathBuf> = u.arquivos.iter().map(|a| a.1.clone()).collect();
        antes.extend(postos.iter().filter(|p| p.is_file()).cloned());
        antes.sort();
        antes.dedup();
        if !antes.is_empty() {
            let raizes: Vec<PathBuf> = u.bases.iter().map(|b| b.1.clone()).collect();
            copiar_para_backup(&antes, &raizes, &pasta_backup(jogo, Origem::Pc)).map_err(|e| passa(format!("backup: {e}")))?;
        }
        gravar(&pares).map_err(passa)?;
    }
    // O estado deste PC agora: o que desceu e o que só havia aqui.
    let mut novo = Exame { unidade: u.clone(), local: None, versoes: Vec::new(), decisao: Decisao::Iguais, pela_steam: false };
    for ((m, _), p) in itens.iter().filter(|(m, _)| u.onde(m).is_ok()).zip(postos) {
        if !novo.unidade.arquivos.iter().any(|(x, _)| x.eq_ignore_ascii_case(m)) { novo.unidade.arquivos.push((m.clone(), p)); }
    }
    novo.unidade.limpar();
    let local = estado_local(&novo.unidade)?;
    anotar(c, &novo, local, Some(v.id.clone()));
    Ok(format!("{} da nuvem ({})", quantos(itens.len()), de_quando(v)))
}

fn de_quando(v: &Versao) -> String {
    format!("{}, de {}", data_curta(UNIX_EPOCH + Duration::from_secs(v.quando)), v.pc)
}

/// Abre o zip numa pasta nossa, com nomes nossos, conferindo cada arquivo com o índice e o
/// conjunto com o que o nome da versão promete.
fn abrir(pacote: &Path, para: &Path, v: &Versao) -> Result<Vec<(String, PathBuf)>, Falha> {
    let ruim = || fica("o arquivo da nuvem está estragado ou foi mexido; nada foi trocado");
    std::fs::create_dir_all(para).map_err(|e| passa(e.to_string()))?;
    let mut z = zip::ZipArchive::new(std::fs::File::open(pacote).map_err(|e| passa(e.to_string()))?).map_err(|_| ruim())?;
    let mut texto = Vec::new();
    z.by_name(INDICE).map_err(|_| ruim())?.take(16 * 1024 * 1024).read_to_end(&mut texto).map_err(|_| ruim())?;
    let id: Indice = serde_json::from_slice(&texto).map_err(|_| ruim())?;
    if id.versao != 1 { return Err(fica("esse save foi guardado por um Tungsten mais novo: atualize este")); }
    if id.arquivos.is_empty() || id.arquivos.len() > MUITOS { return Err(ruim()); }
    if identidade(id.arquivos.iter().map(|i| (i.m.as_str(), i.sha256.as_str()))) != v.id { return Err(ruim()); }
    let mut out = Vec::new();
    let (mut saiu, mut total) = (HashMap::<&str, (PathBuf, u64)>::new(), 0u64);
    for (n, i) in id.arquivos.iter().enumerate() {
        // O conteúdo que já saiu, noutro lugar.
        if let Some((f, bytes)) = saiu.get(i.sha256.as_str()) {
            if *bytes != i.bytes { return Err(ruim()); }
            out.push((i.m.clone(), f.clone()));
            continue;
        }
        total = total.saturating_add(i.bytes);
        if total > MAIOR { return Err(ruim()); }
        let f = para.join(n.to_string());
        let mut dentro = z.by_name(&i.m).map_err(|_| ruim())?.take(i.bytes + 1);
        let mut saida = std::fs::File::create(&f).map_err(|e| passa(e.to_string()))?;
        let (h, bytes) = resumir(&mut dentro, &mut saida).map_err(|_| ruim())?;
        if h != i.sha256 || bytes != i.bytes { return Err(ruim()); }
        saiu.insert(&i.sha256, (f.clone(), bytes));
        out.push((i.m.clone(), f));
    }
    Ok(out)
}

/* ------------------------------------------------------------------ */
/* Os momentos                                                         */
/* ------------------------------------------------------------------ */

/// Uma troca por vez: o jogo que fecha e a sincronização de todos mexem nos mesmos arquivos.
static UMA: Mutex<()> = Mutex::new(());
/// Os jogos cuja nuvem acabou de ser consultada, sem nada para descer.
static CONFERIDOS: Mutex<Vec<(String, std::time::Instant)>> = Mutex::new(Vec::new());
/// Há jogo aberto: a fila espera.
static JOGANDO: Mutex<Option<(String, SystemTime)>> = Mutex::new(None);

pub(super) fn abriu(alvo: &str) {
    let mut j = trava(&JOGANDO);
    if j.as_ref().is_none_or(|(a, _)| a != alvo) { *j = Some((alvo.to_string(), SystemTime::now())); }
}
pub(super) fn fechou() {
    if let Some((alvo, inicio)) = trava(&JOGANDO).take() {
        *trava(&ULTIMA) = Some((alvo, inicio));
    }
}
static ULTIMA: Mutex<Option<(String, SystemTime)>> = Mutex::new(None);

fn conferido(alvo: &str) {
    let mut v = trava(&CONFERIDOS);
    v.retain(|(a, t)| a != alvo && t.elapsed() < CONFERIDA);
    v.push((alvo.to_string(), std::time::Instant::now()));
}
fn esquecer_conferido(alvo: &str) {
    trava(&CONFERIDOS).retain(|(a, _)| a != alvo);
}

const DOIS_SAVES: &str = "na nuvem há outro save, diferente do deste PC: escolha qual vale nos Ajustes do jogo";

/// Antes de o jogo abrir: desce o save da nuvem quando só ela mudou. A mensagem diz o que houve;
/// nada aqui impede o jogo de abrir.
pub(super) fn antes_de_abrir(jogo: &Jogo) -> String {
    if !nuvem::automatica() { return String::new(); }
    let inicio = std::time::Instant::now();
    if trava(&CONFERIDOS).iter().any(|(a, t)| *a == jogo.alvo && t.elapsed() < CONFERIDA) { return String::new(); }
    // Outro save grande subindo agora não segura o jogo.
    let _uma = loop {
        match UMA.try_lock() {
            Ok(g) => break g,
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(_) if inicio.elapsed() > ESPERA_ABRIR => return "a nuvem está ocupada com outro save; abrindo com o deste PC".into(),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let r = Contexto::atual().map_err(passa).and_then(|c| antes_com(&c, jogo, &manifesto(false)));
    match r {
        Ok(m) => m,
        Err(f) if f.passa => format!("a nuvem não entregou o save ({}); abrindo com o deste PC", f.motivo),
        Err(_) => String::new(),
    }
}

fn antes_com(c: &Contexto, jogo: &Jogo, man: &Manifesto) -> Result<String, Falha> {
    let e = examinar(c, jogo, man, ESPERA_ABRIR)?;
    if e.pela_steam { return Ok(String::new()); }
    match e.decisao {
        Decisao::Descer => descer(c, &e, jogo).or_else(|f| if f.passa { Err(f) } else { Ok(format!("o save da nuvem não desceu: {}", f.motivo)) }),
        Decisao::Conflito => Ok(DOIS_SAVES.into()),
        _ => Ok(String::new()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Motivo {
    /// O jogo acabou de fechar.
    Jogou,
    /// "Sincronizar todos".
    Todos,
    /// A pessoa mandou, na ficha, com esta linha marcada.
    Pediu(Option<Origem>),
}

/// Leva o save para o lado que ficou para trás.
/// `vistos`: ver `sincronizar`. Com o save da nuvem à vista e outro marcado, o deste PC vale.
fn acertar(c: &Contexto, e: &Exame, jogo: &Jogo, vistos: &Vistos, motivo: Motivo) -> Result<(Decisao, String), Falha> {
    let visto = e.topo().is_some_and(|v| vistos.iter().any(|(o, m)| *o == Origem::Nuvem && *m == v.id));
    let decisao = match (e.decisao, motivo) {
        // A pessoa marcou o da nuvem, e é ele que está lá.
        (Decisao::Conflito | Decisao::Subir, Motivo::Pediu(Some(Origem::Nuvem))) if visto => Decisao::Descer,
        (Decisao::Conflito | Decisao::Descer, Motivo::Pediu(Some(_))) if visto && e.local.is_some() => Decisao::Subir,
        (Decisao::Conflito, Motivo::Jogou | Motivo::Todos) if visto => Decisao::Subir,
        // A Steam pôs aqui o save mais novo antes de abrir, e a partida continuou dele.
        (Decisao::Conflito, Motivo::Jogou) if e.pela_steam => Decisao::Subir,
        (Decisao::Conflito | Decisao::Descer, Motivo::Todos | Motivo::Jogou) if e.pela_steam => Decisao::Iguais,
        // Comprado e não instalado: o save espera na nuvem até o jogo estar neste PC.
        (Decisao::Descer, Motivo::Todos) if jogo.steam_id != 0 && crate::installed::steam_game_by_id(jogo.steam_id).is_none() => Decisao::Nada,
        (d, _) => d,
    };
    let m = match decisao {
        Decisao::Nada | Decisao::Iguais => String::new(),
        Decisao::Conflito => DOIS_SAVES.to_string(),
        Decisao::Subir if matches!(motivo, Motivo::Jogou | Motivo::Todos) && peso(&e.unidade) > ENORME => {
            // Depois de cada partida seria aviso demais, e o que a Steam já guarda não faz falta.
            let calado = e.pela_steam || matches!(motivo, Motivo::Jogou);
            return Ok((Decisao::Nada, if calado { String::new() } else { SO_A_MAO.to_string() }));
        }
        Decisao::Subir => subir(c, e)?,
        Decisao::Descer => descer(c, e, jogo)?,
    };
    Ok((decisao, m))
}

/// O jogo fechou: o save dele sobe. Sem internet, vai para a fila e sobe depois.
pub(super) fn depois_de_jogar(jogo: &Jogo, vistos: &Vistos) -> Result<String, String> {
    esquecer_conferido(&jogo.alvo);
    if !nuvem::automatica() { return Ok(String::new()); }
    let dir = nuvem::pasta_local();
    if let Some((_, inicio)) = trava(&ULTIMA).take().filter(|(a, _)| *a == jogo.alvo) {
        let novos = emu::aprender(&jogo.alvo, inicio);
        if !novos.is_empty() {
            Registro::mudar(&dir, |r| { let v = r.aprendidos.entry(jogo.alvo.clone()).or_default(); v.extend(novos); v.sort(); v.dedup(); });
        }
    }
    // Na fila ANTES de tentar: desligar o PC no meio do envio não perde a vez deste save.
    Registro::mudar(&dir, |r| { r.fila.retain(|p| p.jogo.alvo != jogo.alvo); r.fila.push(Pendente { jogo: jogo.clone(), vistos: vistos.clone() }); });
    enviar_da_fila(jogo, vistos)
}

/// O fim de uma partida, agora ou quando a internet voltou.
fn enviar_da_fila(jogo: &Jogo, vistos: &Vistos) -> Result<String, String> {
    let _uma = trava(&UMA);
    let r = Contexto::atual().map_err(passa).and_then(|c| {
        let e = examinar(&c, jogo, &manifesto(false), ESPERA)?;
        acertar(&c, &e, jogo, vistos, Motivo::Jogou)
    });
    if r.as_ref().map_or_else(|f| !f.passa, |_| true) {
        Registro::mudar(&nuvem::pasta_local(), |r| r.fila.retain(|p| p.jogo.alvo != jogo.alvo));
    }
    match r {
        Ok((_, m)) => Ok(m),
        Err(f) if f.passa => Err(format!("o save ainda não subiu ({}); vai de novo sozinho", f.motivo)),
        // Jogo que não se sabe onde grava, ou o save grande demais: não é assunto a cada partida.
        Err(_) => Ok(String::new()),
    }
}

/// O que não subiu tenta de novo: ao abrir o Tungsten, ao conectar a conta e a cada dez minutos.
pub(super) fn vigiar_fila() {
    std::thread::sleep(Duration::from_secs(20));
    loop {
        if nuvem::automatica() {
            for p in Registro::ler(&nuvem::pasta_local()).fila {
                if trava(&JOGANDO).is_some() || enviar_da_fila(&p.jogo, &p.vistos).is_err() { break; }
            }
        }
        std::thread::sleep(Duration::from_secs(600));
    }
}

/// O A em "Sincronizar com a nuvem agora", na ficha.
pub(super) fn agora(jogo: &Jogo, vistos: &Vistos, quero: Option<Origem>) -> Result<String, String> {
    esquecer_conferido(&jogo.alvo);
    let _uma = trava(&UMA);
    let c = Contexto::atual()?;
    let (d, m) = examinar(&c, jogo, &manifesto(true), ESPERA).and_then(|e| acertar(&c, &e, jogo, vistos, Motivo::Pediu(quero))).map_err(|f| f.motivo)?;
    Ok(match d {
        Decisao::Nada => "este jogo ainda não tem save, nem aqui nem na nuvem".into(),
        Decisao::Iguais => "a nuvem já tem o save deste PC".into(),
        _ => m,
    })
}

/// Desce o save da nuvem, escolhido na ficha.
pub(super) fn trazer(jogo: &Jogo) -> Result<String, String> {
    let _uma = trava(&UMA);
    let c = Contexto::atual()?;
    let e = examinar(&c, jogo, &manifesto(false), ESPERA).map_err(|f| f.motivo)?;
    if e.decisao == Decisao::Iguais { return Ok(String::new()); }
    descer(&c, &e, jogo).map_err(|f| f.motivo)
}

/* ------------------------------------------------------------------ */
/* A ficha                                                             */
/* ------------------------------------------------------------------ */

/// O levantamento de um jogo de emulador: o save dele neste PC.
pub(super) fn de_emulador(jogo: &Jogo, parcial: bool) -> Levantamento {
    let mut lev = Levantamento { jogo: jogo.clone(), destino: Some(Origem::Pc), parcial: parcial && nuvem::ligada(), ..Default::default() };
    match unidade(jogo, &Manifesto::default(), &Registro::ler(&nuvem::pasta_local())) {
        Ok(u) if !u.arquivos.is_empty() => {
            let quando = u.quando();
            lev.fontes.push(Fonte {
                origem: Origem::Pc,
                rotulo: format!("{} · {}", u.origem, quando.map_or("sem data".into(), data_curta)),
                quando,
                arquivos: u.arquivos.len(),
                raizes: Vec::new(),
                pc_arquivos: u.arquivos.into_iter().map(|a| a.1).collect(),
                pasta_nova: None,
                marca: String::new(),
            });
        }
        Ok(_) => {}
        Err(e) => lev.nuvem = e,
    }
    lev
}

/// Põe o save da nuvem na lista da ficha e diz em que pé ele está.
pub(super) fn juntar(lev: &mut Levantamento) {
    if !nuvem::ligada() || lev.parcial { return; }
    let r = Contexto::atual().map_err(passa).and_then(|c| examinar(&c, &lev.jogo, &manifesto(false), ESPERA));
    juntar_com(lev, r, nuvem::automatica());
}

fn juntar_com(lev: &mut Levantamento, r: Result<Exame, Falha>, automatico: bool) {
    let e = match r {
        Ok(e) => e,
        Err(f) => { lev.nuvem = f.motivo; return; }
    };
    if e.decisao != Decisao::Descer { conferido(&lev.jogo.alvo); }
    let Some(v) = e.topo() else {
        lev.nuvem = if e.local.is_some() { "o save deste PC ainda não está na nuvem".into() } else { "ainda não há save para guardar".into() };
        return;
    };
    let marcada = lev.fontes.get(lev.sugestao).map(|f| f.origem);
    let quando = UNIX_EPOCH + Duration::from_secs(v.quando);
    lev.fontes.push(Fonte {
        origem: Origem::Nuvem, rotulo: format!("Nuvem · {} · {}", data_curta(quando), v.pc), quando: Some(quando), arquivos: v.arquivos,
        raizes: Vec::new(), pc_arquivos: Vec::new(), pasta_nova: None, marca: v.id.clone(),
    });
    lev.fontes.sort_by(|a, b| b.quando.cmp(&a.quando));
    let em = |lev: &Levantamento, o: Origem| lev.fontes.iter().position(|f| f.origem == o);
    let destino = lev.destino.unwrap_or(Origem::Pc);
    // A lista mudou de ordem: a marca continua na mesma origem.
    lev.sugestao = marcada.and_then(|o| em(lev, o)).unwrap_or(0);
    lev.nuvem = match e.decisao {
        Decisao::Descer if e.pela_steam => format!("há outro save na nuvem ({}); neste jogo, quem traz o save é a Steam", de_quando(v)),
        Decisao::Conflito if e.pela_steam => "o da nuvem é diferente; neste jogo, quem traz o save é a Steam, e o daqui sobe ao fechar".into(),
        Decisao::Descer => {
            // Só o save deste PC dá lugar sozinho: o do Xbox mais novo, já marcado, continua.
            if automatico && marcada.is_none_or(|o| o == destino) { lev.sugestao = em(lev, Origem::Nuvem).unwrap_or(0); }
            format!("há um save mais novo na nuvem ({})", de_quando(v))
        }
        Decisao::Conflito => {
            lev.conflito = true;
            lev.sugestao = em(lev, destino).unwrap_or(lev.sugestao);
            "o da nuvem é diferente do deste PC: marque qual vale".into()
        }
        Decisao::Subir => "o save deste PC mudou e ainda não subiu".into(),
        _ => format!("em dia: {}", de_quando(v)),
    };
}

/* ------------------------------------------------------------------ */
/* Todos os jogos                                                      */
/* ------------------------------------------------------------------ */

/// O andamento de "Sincronizar todos os jogos".
#[derive(Clone, Debug, Default)]
pub struct LoteNuvem {
    pub total: usize,
    pub feitos: usize,
    pub subiram: usize,
    pub desceram: usize,
    pub iguais: usize,
    /// Os jogos com saves diferentes dos dois lados: esperam a escolha da pessoa.
    pub conflitos: Vec<String>,
    pub falhas: usize,
    /// Os saves de mais de 1 GB, que só sobem a pedido.
    pub grandes: Vec<String>,
    pub atual: String,
    pub erro: String,
    pub terminou: bool,
}

/// Passa por todos os jogos da biblioteca, quantos forem. A nuvem é listada uma vez só.
pub(super) fn todos(jogos: Vec<Jogo>) {
    static RODANDO: AtomicBool = AtomicBool::new(false);
    if RODANDO.swap(true, Ordering::SeqCst) { return; }
    let avisar = |l: &LoteNuvem| { let l = l.clone(); nuvem::mudar(|e| e.lote = Some(l)); };
    avisar(&LoteNuvem { total: jogos.len(), ..Default::default() });
    let fim = match Contexto::atual() {
        Ok(c) => todos_com(&c, jogos, &manifesto(true), &avisar),
        Err(erro) => LoteNuvem { erro, terminou: true, ..Default::default() },
    };
    RODANDO.store(false, Ordering::SeqCst);
    avisar(&fim);
}

fn todos_com(c: &Contexto, jogos: Vec<Jogo>, man: &Manifesto, avisar: &dyn Fn(&LoteNuvem)) -> LoteNuvem {
    let mut l = LoteNuvem { total: jogos.len(), ..Default::default() };
    let na_nuvem = match c.destino.listar_tudo() {
        Ok(m) => m,
        Err(erro) => return LoteNuvem { erro, terminou: true, ..l },
    };
    let mut vistas = std::collections::HashSet::new();
    let mut ultimo = std::time::Instant::now();
    for jogo in jogos {
        l.feitos += 1;
        l.atual = jogo.nome.clone();
        if ultimo.elapsed() > Duration::from_millis(120) { avisar(&l); ultimo = std::time::Instant::now(); }
        // O jogo aberto agora está no meio de uma gravação: ele sobe ao fechar.
        if trava(&JOGANDO).as_ref().is_some_and(|(a, _)| *a == jogo.alvo) { continue; }
        let Ok(u) = unidade(&jogo, man, &Registro::ler(&c.dir)) else { continue };
        // O cartão que vários jogos dividem, ou o mesmo jogo em duas lojas: uma vez só.
        if !vistas.insert(u.chave.clone()) { continue; }
        let _uma = trava(&UMA);
        esquecer_conferido(&jogo.alvo);
        let nomes = na_nuvem.get(&u.chave).cloned().unwrap_or_default();
        match comparar(c, &jogo, u, Some(&nomes), ESPERA).and_then(|e| acertar(c, &e, &jogo, &Vec::new(), Motivo::Todos)) {
            Ok((Decisao::Subir, _)) => l.subiram += 1,
            Ok((Decisao::Descer, _)) => l.desceram += 1,
            Ok((Decisao::Iguais, _)) => l.iguais += 1,
            Ok((Decisao::Conflito, _)) => l.conflitos.push(jogo.nome.clone()),
            Ok((Decisao::Nada, m)) => if !m.is_empty() { l.grandes.push(jogo.nome.clone()) },
            Err(f) => { eprintln!("nuvem: {}: {}", jogo.nome, f.motivo); l.falhas += 1; }
        }
    }
    l.atual.clear();
    l.terminou = true;
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-saves-nuvem-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn escrever(p: &Path, texto: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, texto).unwrap();
    }
    fn ler(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    #[test]
    fn a_decisao_em_cada_caso() {
        let par = Par { local: "a".into(), nuvem: "b".into(), arquivos: Vec::new() };
        let casos = [
            (None, None, None, Decisao::Nada),
            (Some("a"), None, None, Decisao::Subir),
            (None, Some("b"), None, Decisao::Descer),
            (Some("a"), Some("a"), None, Decisao::Iguais),
            (Some("a"), Some("b"), None, Decisao::Conflito),
            (Some("a"), Some("b"), Some(&par), Decisao::Iguais),
            (Some("x"), Some("b"), Some(&par), Decisao::Subir),
            (Some("a"), Some("y"), Some(&par), Decisao::Descer),
            (Some("x"), Some("y"), Some(&par), Decisao::Conflito),
        ];
        for (l, n, p, certo) in casos { assert_eq!(decidir(l, n, p), certo, "{l:?} {n:?}"); }
    }

    #[test]
    fn o_nome_da_versao_vai_e_volta() {
        let n = nome_da_versao("Ratchet & Clank: Rift/Apart (2023)", "SALA - TV", 200, 100, 3, "0123456789abcdef");
        assert!(!n.contains(['/', ':', '&']), "{n}");
        let v = ler_versao(&n).unwrap();
        assert_eq!((v.enviado, v.quando, v.arquivos, v.id.as_str(), v.pc.as_str()), (200, 100, 3, "0123456789abcdef", "SALA TV"));
        for ruim in ["foto.jpg", "x (1-2-3).zip", "x (1-2-3-curto).zip", "x (a-2-3-0123456789abcdef).zip", ""] { assert!(ler_versao(ruim).is_none(), "{ruim}"); }
        let v = versoes(&[nome_da_versao("a", "p", 1, 1, 1, "0123456789abcdef"), "leia-me.txt".into(), n]);
        assert_eq!(v.iter().map(|v| v.enviado).collect::<Vec<_>>(), [200, 1], "a última primeiro, sem o que não é nosso");
    }

    #[test]
    fn nada_sai_das_pastas_do_save() {
        let u = Unidade {
            bases: vec![("appdata".into(), PathBuf::from(r"C:\Users\x\AppData\Roaming"))],
            regra: Regra::Padroes(vec![r"C:\Users\x\AppData\Roaming\Jogo\*\save*".into(), r"C:\Users\x\AppData\Roaming\Outro".into()]),
            ..Default::default()
        };
        assert_eq!(u.onde("appdata/Jogo/76561/save1.dat").unwrap(), PathBuf::from(r"C:\Users\x\AppData\Roaming\Jogo\76561\save1.dat"));
        assert!(u.onde("appdata/outro/a/b/c.sav").is_ok(), "dentro da pasta vale tudo");
        for ruim in ["appdata/Jogo/76561/config.ini", "appdata/Microsoft/Windows/Start Menu/Programs/Startup/a.txt", "appdata/Outro/../../x.sav",
            "appdata/Outro/a:b", "appdata/Outro//x", "appdata/Outro/x.exe", "appdata/Outro/x.LNK", "appdata/Outro/x.dll.", "appdata/Outro/nul.txt", "appdata/Outro/com1",
            "appdata/C:/Windows/x", "windows/x", "sozinho", "appdata/Outro/a\\..\\..\\b"] {
            assert!(u.onde(ruim).is_err(), "{ruim}");
        }
    }

    /// Dois PCs de mentira, uma nuvem de mentira (uma pasta), e o RetroArch de cada um.
    struct Pc { c: Contexto, u: Box<dyn Fn() -> Unidade>, save: PathBuf }

    fn exame(pc: &Pc) -> Exame {
        let mut u = (pc.u)();
        let reg = Registro::ler(&pc.c.dir);
        com_os_conhecidos(&mut u, &reg);
        let local = estado_local(&u).unwrap();
        let versoes = versoes(&pc.c.destino.listar(&u.chave, ESPERA).unwrap());
        let decisao = decidir(local.as_deref(), versoes.first().map(|v| v.id.as_str()), reg.pares.get(&u.chave));
        Exame { unidade: u, local, versoes, decisao, pela_steam: false }
    }
    fn acerta(pc: &Pc) -> Decisao {
        let e = exame(pc);
        let jogo = Jogo { nome: "Teste nuvem".into(), ..Default::default() };
        match e.decisao { Decisao::Subir => { subir(&pc.c, &e).unwrap(); } Decisao::Descer => { descer(&pc.c, &e, &jogo).unwrap(); } _ => {} }
        e.decisao
    }

    #[test]
    fn dois_pcs_e_uma_nuvem() {
        let base = pasta("dois");
        let nuvem = base.join("nuvem");
        let pc = |n: &'static str| {
            let raiz = base.join(n).join("AppData").join("Jogo");
            let r = raiz.clone();
            Pc {
                c: Contexto { destino: Destino::Pasta(nuvem.clone()), dir: base.join(n).join("estado"), pc: n.into() },
                u: Box::new(move || {
                    let mut u = Unidade { chave: "steam-1".into(), nome: "Teste nuvem".into(), bases: vec![("appdata".into(), r.parent().unwrap().to_path_buf())],
                        regra: Regra::Padroes(vec![r.display().to_string()]), ..Default::default() };
                    u.arquivos = arquivos_de(&r).into_iter().map(|f| (format!("appdata/{}", relativo(r.parent().unwrap(), &f).unwrap()), f)).collect();
                    u.limpar();
                    u
                }),
                save: raiz.join("Slot1").join("save.dat"),
            }
        };
        let (sala, quarto) = (pc("SALA"), pc("QUARTO"));
        assert_eq!(acerta(&sala), Decisao::Nada);
        escrever(&sala.save, "fase 1");
        escrever(&sala.save.with_file_name("jogo.log"), "ruído");
        assert_eq!(acerta(&sala), Decisao::Subir);
        assert_eq!(acerta(&sala), Decisao::Iguais);

        // O outro PC, vazio, recebe; joga; e o primeiro recebe de volta.
        assert_eq!(acerta(&quarto), Decisao::Descer);
        assert_eq!(ler(&quarto.save), "fase 1");
        assert!(!quarto.save.with_file_name("jogo.log").exists());
        assert_eq!(acerta(&quarto), Decisao::Iguais);
        escrever(&quarto.save, "fase 2");
        assert_eq!(acerta(&quarto), Decisao::Subir);
        assert_eq!(acerta(&sala), Decisao::Descer);
        assert_eq!(ler(&sala.save), "fase 2");
        let backup = raiz_vitrine().join("saves-backup").join("Teste nuvem");
        assert!(arquivos_de(&backup).iter().any(|f| ler(f) == "fase 1"), "o que havia no PC foi para o backup");

        // Um arquivo que só existe aqui não faz o save parecer mudado depois de descer.
        escrever(&sala.save.with_file_name("extra.dat"), "só da sala");
        assert_eq!(acerta(&sala), Decisao::Subir);
        std::fs::remove_file(sala.save.with_file_name("extra.dat")).unwrap();
        escrever(&sala.save, "fase 3");
        assert_eq!(acerta(&sala), Decisao::Subir);
        assert_eq!(acerta(&quarto), Decisao::Descer);
        assert_eq!(acerta(&quarto), Decisao::Iguais);

        // Os dois jogam sem internet: ninguém passa por cima de ninguém.
        escrever(&sala.save, "sala 4");
        escrever(&quarto.save, "quarto 4");
        assert_eq!(acerta(&sala), Decisao::Subir);
        assert_eq!(acerta(&quarto), Decisao::Conflito);
        assert_eq!((ler(&sala.save), ler(&quarto.save)), ("sala 4".into(), "quarto 4".into()));

        // Só as dez últimas ficam.
        for n in 0..14 { escrever(&sala.save, &format!("volta {n}")); assert_eq!(acerta(&sala), Decisao::Subir); }
        assert_eq!(exame(&sala).versoes.len(), VERSOES);
        assert_eq!(exame(&sala).topo().unwrap().pc, "SALA");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&backup);
    }

    #[test]
    fn o_mesmo_conteudo_em_dois_lugares_vai_uma_vez() {
        let base = pasta("dobro");
        let unidade = |raiz: &Path| {
            let (jogo, steam) = (raiz.join("jogo"), raiz.join("steam"));
            let mut arquivos = Vec::new();
            for (l, r) in [("jogo", &jogo), ("steam", &steam)] {
                for f in arquivos_de(r) { arquivos.push((format!("{l}/{}", relativo(r, &f).unwrap()), f)); }
            }
            Unidade { chave: "x".into(), nome: "X".into(), bases: vec![("jogo".into(), jogo), ("steam".into(), steam)], arquivos, ..Default::default() }
        };
        // Conteúdo que não comprime, como o save do Baldur's Gate 3.
        let mut n = 7u32;
        let grande: String = (0..200_000).map(|_| { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); char::from(33 + (n >> 24) as u8 % 90) }).collect();
        let (a, b) = (base.join("a"), base.join("b"));
        for l in ["jogo", "steam"] { escrever(&a.join(l).join("s.sav"), &grande); }
        escrever(&a.join("steam").join("outro.sav"), "só na steam");
        for l in ["jogo", "steam"] { std::fs::create_dir_all(b.join(l)).unwrap(); }
        let c = |pc: &str| Contexto { destino: Destino::Pasta(base.join("nuvem")), dir: base.join(pc).join("estado"), pc: pc.into() };
        let u = unidade(&a);
        assert_eq!(peso(&u), grande.len() as u64 + "só na steam".len() as u64);
        let e = Exame { local: estado_local(&u).unwrap(), unidade: u, versoes: Vec::new(), decisao: Decisao::Subir, pela_steam: false };
        subir(&c("a"), &e).unwrap();
        let nome = c("a").destino.listar("x", ESPERA).unwrap().remove(0);
        assert!(std::fs::metadata(base.join("nuvem/x").join(&nome)).unwrap().len() < grande.len() as u64 + 4096);
        let e = Exame { unidade: unidade(&b), local: None, versoes: versoes(&[nome]), decisao: Decisao::Descer, pela_steam: false };
        descer(&c("b"), &e, &Jogo { nome: "X".into(), ..Default::default() }).unwrap();
        for l in ["jogo", "steam"] { assert_eq!(ler(&b.join(l).join("s.sav")), grande); }
        assert_eq!(ler(&b.join("steam").join("outro.sav")), "só na steam");
        assert_eq!(estado_local(&unidade(&b)).unwrap(), e.topo().map(|v| v.id.clone()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn zip_mexido_nao_troca_nada() {
        let base = pasta("mexido");
        let r = base.join("saves");
        escrever(&r.join("a.sav"), "bom");
        let u = Unidade { chave: "x".into(), nome: "X".into(), bases: vec![("lugar".into(), r.clone())], arquivos: vec![("lugar/a.sav".into(), r.join("a.sav"))], ..Default::default() };
        let c = Contexto { destino: Destino::Pasta(base.join("nuvem")), dir: base.join("estado"), pc: "A".into() };
        let e = Exame { local: estado_local(&u).unwrap(), unidade: u.clone(), versoes: Vec::new(), decisao: Decisao::Subir, pela_steam: false };
        subir(&c, &e).unwrap();
        let nome = c.destino.listar("x", ESPERA).unwrap().remove(0);
        let arquivo = base.join("nuvem/x").join(&nome);
        // O mesmo nome, outro conteúdo.
        let mut z = zip::ZipWriter::new(std::fs::File::create(&arquivo).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("lugar/a.sav", o).unwrap();
        z.write_all(b"ruim").unwrap();
        z.start_file(INDICE, o).unwrap();
        z.write_all(&serde_json::to_vec(&Indice { versao: 1, jogo: "X".into(), chave: "x".into(), arquivos: vec![Item { m: "lugar/a.sav".into(), sha256: "0".repeat(64), bytes: 4 }] }).unwrap()).unwrap();
        z.finish().unwrap();
        let e = Exame { versoes: versoes(&[nome]), ..e };
        let f = descer(&c, &e, &Jogo { nome: "X".into(), ..Default::default() }).unwrap_err();
        assert!(!f.passa && f.motivo.contains("mexido"), "{}", f.motivo);
        assert_eq!(ler(&r.join("a.sav")), "bom");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_ficha_marca_o_da_nuvem_so_quando_e_seguro() {
        let v = |id: &str| versoes(&[nome_da_versao("X", "QUARTO", 9, agora_s(), 1, id)]);
        let fonte = |o, marca: &str| Fonte { origem: o, rotulo: String::new(), quando: Some(UNIX_EPOCH), arquivos: 1, raizes: Vec::new(), pc_arquivos: Vec::new(), pasta_nova: None, marca: marca.into() };
        let caso = |decisao, automatico, fontes: Vec<Fonte>| {
            let mut l = Levantamento { destino: Some(Origem::Pc), fontes, ..Default::default() };
            juntar_com(&mut l, Ok(Exame { unidade: Unidade::default(), local: Some("a".into()), versoes: v("0123456789abcdef"), decisao, pela_steam: false }), automatico);
            (l.fontes[l.sugerida()].origem, l.conflito)
        };
        let pc = || vec![fonte(Origem::Pc, "m")];
        assert_eq!(caso(Decisao::Descer, true, pc()), (Origem::Nuvem, false));
        assert_eq!(caso(Decisao::Descer, false, pc()), (Origem::Pc, false), "no manual, quem marca é a pessoa");
        assert_eq!(caso(Decisao::Conflito, true, pc()), (Origem::Pc, true));
        assert_eq!(caso(Decisao::Subir, true, pc()), (Origem::Pc, false));
        assert_eq!(caso(Decisao::Descer, true, vec![fonte(Origem::Xbox, "x"), fonte(Origem::Pc, "m")]), (Origem::Xbox, false), "o do Xbox já marcado continua");
        assert_eq!(caso(Decisao::Descer, true, Vec::new()).0, Origem::Nuvem);
    }

    #[test]
    fn a_steam_cuida_dos_jogos_dela() {
        let t = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"apps\"\n\t\t{\n\t\t\t\"620\"\n\t\t\t{\n\t\t\t\t\"LastPlayed\"\t\t\"1\"\n\t\t\t\t\"cloud\"\n\t\t\t\t{\n\t\t\t\t\t\"last_sync_state\"\t\t\"synchronized\"\n\t\t\t\t}\n\t\t\t}\n\t\t\t\"70\"\n\t\t\t{\n\t\t\t\t\"cloud\"\n\t\t\t\t{\n\t\t\t\t\t\"last_sync_state\"\t\t\"disabled\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        assert!(steam_sincroniza(t, 620));
        assert!(!steam_sincroniza(t, 70));
        assert!(!steam_sincroniza(t, 6));

        let base = pasta("steam");
        let r = base.join("saves");
        escrever(&r.join("a.sav"), "da partida");
        let u = Unidade { chave: "steam-620".into(), nome: "X".into(), bases: vec![("lugar".into(), r.clone())], arquivos: vec![("lugar/a.sav".into(), r.join("a.sav"))], ..Default::default() };
        let c = Contexto { destino: Destino::Pasta(base.join("nuvem")), dir: base.join("estado"), pc: "A".into() };
        let v = versoes(&[nome_da_versao("X", "B", 9, 9, 1, "0123456789abcdef")]);
        let exame = |decisao, pela_steam| Exame { local: estado_local(&u).unwrap(), unidade: u.clone(), versoes: v.clone(), decisao, pela_steam };
        let vai = |e: Exame, m| acertar(&c, &e, &Jogo::default(), &Vec::new(), m).unwrap().0;
        assert_eq!(vai(exame(Decisao::Conflito, false), Motivo::Jogou), Decisao::Conflito);
        assert_eq!(vai(exame(Decisao::Conflito, true), Motivo::Todos), Decisao::Iguais);
        assert_eq!(vai(exame(Decisao::Descer, true), Motivo::Todos), Decisao::Iguais);
        assert_eq!(vai(exame(Decisao::Conflito, true), Motivo::Jogou), Decisao::Subir);
        assert_eq!(c.destino.listar("steam-620", ESPERA).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Os jogos deste PC numa nuvem de mentira: só lê os saves, tudo o que escreve é em %TEMP%.
    #[test]
    #[ignore = "lê os saves dos jogos instalados neste PC"]
    fn a_biblioteca_deste_pc() {
        let base = pasta("biblioteca");
        let c = Contexto { destino: Destino::Pasta(base.join("nuvem")), dir: base.join("estado"), pc: "A".into() };
        let pastas = [PathBuf::from("C:\\Vitrine"), raiz_vitrine().join("Jogos")];
        let jogos: Vec<Jogo> = crate::installed::scan_com(&pastas).into_iter().map(|g| Jogo {
            nome: g.name, steam_id: g.app_id, xbox_title: None, pasta: (g.app_id == 0 && Path::new(&g.target).is_file()).then(|| g.install_dir), alvo: g.target,
        }).collect();
        let man = manifesto(true);
        for j in &jogos {
            let inicio = std::time::Instant::now();
            match unidade(j, &man, &Registro::default()) {
                Ok(u) => {
                    println!("{} [{}] {} arquivos, {} ms, pela Steam: {}", j.nome, u.chave, u.arquivos.len(), inicio.elapsed().as_millis(), pela_steam(j));
                    for (m, f) in u.arquivos.iter().take(4) { println!("    {m}"); assert_eq!(&u.onde(m).unwrap(), f); }
                    // Num PC que ainda não tem o arquivo, ele desce para o mesmo lugar.
                    let vazio = Unidade { arquivos: Vec::new(), ..u.clone() };
                    for (m, f) in &u.arquivos { assert_eq!(vazio.onde(m).map(|p| sem_caixa(&p)), Ok(sem_caixa(f)), "{m}"); }
                }
                Err(e) => println!("{}: {e}", j.nome),
            }
        }
        for _ in 0..2 {
            let l = todos_com(&c, jogos.clone(), &man, &|_| {});
            println!("{l:?}");
            assert_eq!((l.desceram, l.falhas), (0, 0));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn todos_os_jogos_sem_limite() {
        let base = pasta("todos");
        let c = Contexto { destino: Destino::Pasta(base.join("nuvem")), dir: base.join("estado"), pc: "A".into() };
        // Jogos de repack com o save dentro da pasta (Goldberg com `local_save.txt`).
        let jogos: Vec<Jogo> = (1..=300).map(|n| {
            let raiz = base.join("jogos").join(format!("J{n}"));
            escrever(&raiz.join("vitrine.jogo"), "x");
            escrever(&raiz.join("steam_appid.txt"), &format!("{}", 9_000_000 + n));
            escrever(&raiz.join("local_save.txt"), "SAVE");
            escrever(&raiz.join("SAVE").join(format!("{}", 9_000_000 + n)).join("remote").join("s.sav"), &format!("save {n}"));
            Jogo { nome: format!("Jogo {n}"), alvo: raiz.join("j.exe").display().to_string(), pasta: Some(raiz), ..Default::default() }
        }).collect();
        let man = Manifesto::default();
        let l = todos_com(&c, jogos.clone(), &man, &|_| {});
        assert_eq!((l.total, l.feitos, l.subiram, l.falhas, l.erro.as_str()), (300, 300, 300, 0, ""));
        let l = todos_com(&c, jogos.clone(), &man, &|_| {});
        assert_eq!((l.subiram, l.desceram, l.iguais), (0, 0, 300));
        // Sumiu daqui: volta da nuvem.
        std::fs::remove_dir_all(base.join("jogos/J7/SAVE/9000007")).unwrap();
        let l = todos_com(&c, jogos, &man, &|_| {});
        assert_eq!((l.desceram, l.iguais, ler(&base.join("jogos/J7/SAVE/9000007/remote/s.sav")).as_str()), (1, 299, "save 7"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
