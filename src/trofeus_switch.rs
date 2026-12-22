//! AS CONQUISTAS DOS JOGOS DE SWITCH, pelo TrophyNX.
//!
//! O Switch não tem conquistas. O TrophyNX (https://github.com/Imp3r1us/TrophyNX, GPL) as
//! cria: uma lista por jogo, com regras que leem o SAVE. No console, quem as aplica é um
//! módulo do Atmosphère, que não roda em emulador. Mas o Ryujinx e o Lichii guardam os
//! saves abertos, em pastas comuns, então o mesmo motor de regras lê dali:
//!
//! - `media/trophynx/trophynx_host.exe` é o motor original, num programa à parte (ver
//!   `native/trophynx`): lê a lista e a pasta do save e responde em JSON. Só lê;
//! - as listas vêm junto e são atualizadas uma vez por dia do canal do próprio TrophyNX,
//!   cada uma conferida pelo SHA-256 do índice;
//! - o que foi ganho fica em `conquistas-dados/switch/`: apagar o save não tira a conquista.
//!
//! Nada sai deste PC: o save é lido aqui, e a rede só baixa as listas.
use crate::achievement_watch::Earned;
use crate::emulators::System;
use crate::layout::AchievementRow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CANAL: &str = "https://raw.githubusercontent.com/Imp3r1us/TrophyNX/builds";
/// A versão do motor que vai junto: lista que pede uma mais nova fica de fora.
const MOTOR: [u32; 3] = [0, 35, 1];

/* ------------------------------------------------------------------ */
/* Os saves                                                           */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Save {
    /// O ID do título, 16 algarismos hexadecimais maiúsculos.
    pub titulo: String,
    pub pasta: PathBuf,
}

fn pastas(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}

fn nome(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Onde o Ryujinx guarda tudo: a pasta `portable` ao lado do executável (o que o Tungsten
/// instala) ou, sem ela, `%APPDATA%\Ryujinx`, a do Ryujinx que a pessoa instalou por conta
/// própria (`AppDataManager` do Ryujinx). Antes só a `portable` era olhada, e os saves desse
/// Ryujinx nunca davam conquista.
pub(crate) fn raiz_ryujinx(dir: &Path) -> PathBuf {
    let portatil = dir.join("portable");
    if portatil.is_dir() {
        return portatil;
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Ryujinx")).filter(|p| p.is_dir()).unwrap_or(portatil)
}

/// Os saves que este emulador guarda. `dir`: a pasta do executável.
pub fn saves(system: System, dir: &Path) -> Vec<Save> {
    match system {
        /* RYUJINX: `save/<número>/0` é o save gravado, e `1` o que está sendo escrito. De
         * que jogo é, só o `ExtraData` ao lado diz: o ID são os 8 primeiros bytes. */
        System::Switch => pastas(&raiz_ryujinx(dir).join("bis/user/save"))
            .filter_map(|p| {
                let id = ["ExtraData0", "ExtraData1", "ExtraData_"].iter().find_map(|n| {
                    let b = crate::update_store::read_bounded(&p.join(n), 64 * 1024).ok()?;
                    Some(u64::from_le_bytes(b.get(..8)?.try_into().ok()?)).filter(|id| *id != 0)
                })?;
                let pasta = [p.join("0"), p.join("1")].into_iter().find(|d| d.is_dir())?;
                Some(Save { titulo: format!("{id:016X}"), pasta })
            })
            .collect(),
        // LICHII (família do yuzu): `save/0000000000000000/<pessoa>/<ID do título>`.
        System::Switch2 => pastas(&dir.join("user/nand/user/save/0000000000000000"))
            .flat_map(|pessoa| pastas(&pessoa).collect::<Vec<_>>())
            .filter(|p| nome(p).len() == 16 && nome(p).bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|pasta| Save { titulo: nome(&pasta).to_uppercase(), pasta })
            .collect(),
        _ => Vec::new(),
    }
}

/// O retrato de uma pasta de save: mudou, vale ler de novo.
fn retrato(pasta: &Path) -> Option<(usize, u64, SystemTime)> {
    let (mut quantos, mut bytes, mut data) = (0, 0, UNIX_EPOCH);
    let mut fila = vec![pasta.to_path_buf()];
    while let Some(p) = fila.pop() {
        for e in std::fs::read_dir(p).ok()?.flatten() {
            let m = e.metadata().ok()?;
            if m.is_dir() {
                fila.push(e.path());
            } else {
                quantos += 1;
                bytes += m.len();
                data = data.max(m.modified().ok()?);
            }
            if quantos > 4000 {
                return None;
            }
        }
    }
    (quantos > 0).then_some((quantos, bytes, data))
}

/* ------------------------------------------------------------------ */
/* As listas                                                          */
/* ------------------------------------------------------------------ */

fn de_fabrica() -> PathBuf {
    let ao_lado = std::env::current_exe().unwrap_or_default().with_file_name("media").join("trophynx");
    // Rodando de `cargo test`, o executável mora em `deps`.
    if ao_lado.is_dir() {
        return ao_lado;
    }
    std::env::current_exe().unwrap_or_default().ancestors().nth(2).unwrap_or(Path::new(".")).join("media/trophynx")
}

fn baixadas() -> PathBuf {
    crate::emulators::directory().join("conquistas-dados").join("trophynx")
}

fn titulo_valido(t: &str) -> bool {
    t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit())
}

/// As listas que vieram com o Tungsten: título → texto.
fn que_vieram() -> &'static BTreeMap<String, String> {
    static L: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let pacote = crate::update_store::read_bounded(&de_fabrica().join("listas.json"), 16 * 1024 * 1024).unwrap_or_default();
        let pacote: serde_json::Value = serde_json::from_slice(&pacote).unwrap_or_default();
        pacote["files"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(a, t)| Some((a.strip_suffix(".json").filter(|t| titulo_valido(t))?.to_string(), t.as_str()?.to_string())))
            .collect()
    })
}

/// A lista deste jogo num arquivo, para o motor ler: a baixada, ou a que veio junto.
fn lista(titulo: &str) -> Option<PathBuf> {
    if !titulo_valido(titulo) {
        return None;
    }
    let arquivo = baixadas().join(format!("{titulo}.json"));
    if !arquivo.is_file() {
        let texto = que_vieram().get(titulo)?;
        std::fs::create_dir_all(baixadas()).ok()?;
        crate::update_store::atomic(&arquivo, texto.as_bytes()).ok()?;
    }
    Some(arquivo)
}

/// Os jogos com lista: nome → título.
fn jogos() -> Vec<(String, String)> {
    let nome = |b: &[u8]| serde_json::from_slice::<serde_json::Value>(b).ok()?["name"].as_str().map(str::to_string);
    let mut achados: BTreeMap<String, String> = que_vieram().iter().filter_map(|(t, texto)| Some((t.clone(), nome(texto.as_bytes())?))).collect();
    for e in std::fs::read_dir(baixadas()).into_iter().flatten().flatten() {
        let titulo = e.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if !titulo_valido(&titulo) || achados.contains_key(&titulo) {
            continue;
        }
        if let Some(n) = crate::update_store::read_bounded(&e.path(), 4 * 1024 * 1024).ok().and_then(|b| nome(&b)) {
            achados.insert(titulo, n);
        }
    }
    achados.into_iter().map(|(t, n)| (n, t)).collect()
}

/// O título do jogo com este nome, se há lista para ele.
pub fn titulo_pelo_nome(nomes: &[String]) -> Option<String> {
    let jogos = jogos();
    let indice: HashMap<u32, String> = jogos.iter().enumerate().map(|(n, (nome, _))| (n as u32, nome.clone())).collect();
    crate::conquistas_retro::achar(&indice, nomes).map(|n| jogos[n as usize].1.clone())
}

fn versao_serve(minima: &str) -> bool {
    let mut v = [0u32; 3];
    for (n, p) in minima.trim().split('.').take(3).enumerate() {
        v[n] = p.parse().unwrap_or(if minima.trim().is_empty() { 0 } else { u32::MAX });
    }
    v <= MOTOR
}

/// Do pacote baixado, as listas que conferem com o índice: nome do arquivo e texto.
fn conferir(indice: &[u8], pacote: &[u8]) -> Option<Vec<(String, String)>> {
    use sha2::{Digest, Sha256};
    let indice: serde_json::Value = serde_json::from_slice(indice).ok()?;
    let pacote: serde_json::Value = serde_json::from_slice(pacote).ok()?;
    let textos = pacote["files"].as_object()?;
    let mut out = Vec::new();
    for (arquivo, dados) in indice["files"].as_object()? {
        let Some(titulo) = arquivo.strip_suffix(".json") else { continue };
        let Some(texto) = textos.get(arquivo).and_then(|t| t.as_str()) else { continue };
        let soma: String = Sha256::digest(texto.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        let confere = dados["sha256"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(&soma));
        if titulo_valido(titulo) && confere && versao_serve(dados["min_app"].as_str().unwrap_or_default()) {
            out.push((arquivo.clone(), texto.to_string()));
        }
    }
    Some(out)
}

/// Uma vez por dia, as listas novas do TrophyNX. Sem rede, valem as que já estão aqui.
pub fn atualizar_listas() {
    let dir = baixadas();
    let marca = dir.join("indice.json");
    let recente = marca.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|i| i.as_secs() < 86_400);
    if recente {
        return;
    }
    let Some(indice) = crate::conquistas_extra::http_get(&format!("{CANAL}/lists.json")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    if std::fs::read(&marca).ok().as_deref() != Some(&indice) {
        let Some(pacote) = crate::conquistas_extra::http_get(&format!("{CANAL}/lists_bundle.json")) else { return };
        // O índice e o pacote podem ser de envios diferentes por alguns minutos: amanhã acerta.
        let Some(listas) = conferir(&indice, &pacote).filter(|l| !l.is_empty()) else { return };
        for (arquivo, texto) in listas {
            if crate::update_store::atomic(&dir.join(&arquivo), texto.as_bytes()).is_err() {
                return;
            }
        }
    }
    let _ = crate::update_store::atomic(&marca, &indice);
}

/* ------------------------------------------------------------------ */
/* O motor                                                            */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Conquista {
    id: String,
    name: String,
    desc: String,
    points: u32,
    tier: String,
    hidden: bool,
    kind: String,
    target: f64,
    value: f64,
    met: bool,
}

impl Conquista {
    fn metal(&self) -> &'static str {
        match (self.tier.as_str(), self.points) {
            ("platinum", _) => "Platina",
            ("gold", _) => "Ouro",
            ("silver", _) => "Prata",
            ("bronze", _) => "Bronze",
            // Sem medalha na lista, sai dos pontos, como no próprio TrophyNX.
            (_, 0..=10) => "Bronze",
            (_, 11..=25) => "Prata",
            (_, 26..=50) => "Ouro",
            _ => "Platina",
        }
    }
    /// Já cumprida com este save e este tempo de jogo?
    fn cumprida(&self, tempo: Tempo) -> bool {
        match self.kind.as_str() {
            "hours" => self.target > 0.0 && tempo.horas >= self.target,
            "launches" => self.target > 0.0 && tempo.vezes as f64 >= self.target,
            _ => self.met,
        }
    }
    fn vale(&self) -> bool {
        matches!(self.kind.as_str(), "save" | "hours" | "launches")
    }
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Leitura {
    status: String,
    achievements: Vec<Conquista>,
}

/// O tempo que o Tungsten contou neste jogo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tempo {
    pub horas: f64,
    pub vezes: u64,
}

fn rodar(lista: &Path, save: Option<&Path>) -> Option<Leitura> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    let mut comando = std::process::Command::new(de_fabrica().join("trophynx_host.exe"));
    comando.arg(lista);
    if let Some(s) = save {
        // As senhas de saves cifrados são da pessoa, e ficam onde o TrophyNX as procura.
        comando.arg(s).arg(baixadas().join("keys"));
    }
    let mut filho = comando
        .creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut saida = filho.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = saida.by_ref().take(16 * 1024 * 1024).read_to_end(&mut b);
        let _ = tx.send(b);
    });
    // Um save que trave o leitor não pode segurar o vigia.
    let lido = rx.recv_timeout(Duration::from_secs(20));
    if lido.is_err() {
        let _ = filho.kill();
    }
    let terminou = filho.wait().is_ok_and(|s| s.success());
    let leitura: Leitura = serde_json::from_slice(&lido.ok().filter(|_| terminou)?).ok()?;
    Some(leitura)
}

/* ------------------------------------------------------------------ */
/* O que já foi ganho                                                 */
/* ------------------------------------------------------------------ */

/// Conquista → quando (segundos desde 1970).
type Ganhas = BTreeMap<String, u64>;

fn arquivo_das_ganhas(titulo: &str) -> PathBuf {
    crate::emulators::directory().join("conquistas-dados").join("switch").join(format!("{titulo}.json"))
}

/// As ganhas guardadas. `None`: o arquivo existe e não deu para ler (preso, estragado):
/// quem grava não pode trocá-lo por uma lista nova.
fn ler_ganhas(arquivo: &Path) -> Option<Ganhas> {
    match std::fs::read(arquivo) {
        Ok(b) => serde_json::from_slice(&b).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Ganhas::new()),
        Err(_) => None,
    }
}

fn ganhas(titulo: &str) -> Ganhas {
    ler_ganhas(&arquivo_das_ganhas(titulo)).unwrap_or_default()
}

fn guardar(titulo: &str, novas: impl IntoIterator<Item = String>) {
    guardar_em(&arquivo_das_ganhas(titulo), novas);
}

/* NUNCA POR CIMA DO QUE NÃO SE LEU: lido como vazio (preso por um instante, ou estragado),
 * a conquista nova regravava o arquivo só com ela, e as ganhas de antes sumiam, até as de
 * saves já apagados, que é justamente o que este arquivo guarda. */
fn guardar_em(arquivo: &Path, novas: impl IntoIterator<Item = String>) {
    let Some(mut g) = ler_ganhas(arquivo) else { return };
    let antes = g.len();
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    for id in novas {
        g.entry(id).or_insert(agora);
    }
    if g.len() == antes {
        return;
    }
    if let Some(p) = arquivo.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(b) = serde_json::to_vec(&g) {
        let _ = crate::update_store::atomic(arquivo, &b);
    }
}

/* ------------------------------------------------------------------ */
/* O vigia                                                            */
/* ------------------------------------------------------------------ */

/// Um jogo de Switch aberto: diz o que acabou de ser ganho a cada volta.
pub struct Vigia {
    system: System,
    dir: PathBuf,
    /// O jogo aberto, pelo nome ou pelo primeiro save que mudar: é dele o tempo de jogo.
    titulo: Option<String>,
    tempo: Tempo,
    desde: std::time::Instant,
    saves: HashMap<Save, Olhado>,
    ja: HashMap<String, HashSet<String>>,
    minuto: u64,
}

#[derive(Default)]
struct Olhado {
    lido: Option<(usize, u64, SystemTime)>,
    /// O retrato da volta anterior: só se lê um save que parou de mudar.
    visto: Option<(usize, u64, SystemTime)>,
    /// Existia na abertura e não deu para ler: a primeira leitura boa é a linha de base.
    sem_base: bool,
    /// Leituras que falharam com o retrato de agora.
    falhas: u8,
}

impl Vigia {
    /// Guarda, sem avisar, o que já estava cumprido: conquista antiga não é novidade.
    /// `tempo`: o contado até agora, com esta abertura.
    pub fn abrir(system: System, dir: PathBuf, nomes: &[String], tempo: Tempo) -> Self {
        let mut v = Self {
            system,
            dir,
            titulo: titulo_pelo_nome(nomes),
            tempo,
            desde: std::time::Instant::now(),
            saves: HashMap::new(),
            ja: HashMap::new(),
            minuto: u64::MAX,
        };
        for s in saves(system, &v.dir) {
            let agora = retrato(&s.pasta);
            let Some(lista) = lista(&s.titulo) else { continue };
            match rodar(&lista, Some(&s.pasta)).filter(|l| l.status != "unreadable") {
                Some(l) => {
                    v.novas(&s.titulo, &l, Tempo::default());
                    v.saves.insert(s, Olhado { lido: agora, visto: agora, ..Default::default() });
                }
                /* NÃO DEU PARA LER NA ABERTURA (o jogo gravando, o motor que falhou): o save
                 * entrava como se tivesse surgido agora, e na primeira leitura boa TODA
                 * conquista que ele já cumpria saía na tela como recém-ganha. */
                None => {
                    v.saves.insert(s, Olhado { visto: agora, sem_base: true, ..Default::default() });
                }
            }
        }
        // O tempo de antes desta abertura também não é novidade; "abra pela primeira vez", é.
        if let Some((titulo, l)) = v.titulo.clone().and_then(|t| Some((t.clone(), rodar(&lista(&t)?, None)?))) {
            v.novas(&titulo, &l, Tempo { vezes: tempo.vezes.saturating_sub(1), ..tempo });
        }
        v
    }

    /// As que apareceram agora, já guardadas.
    fn novas(&mut self, titulo: &str, leitura: &Leitura, tempo: Tempo) -> Vec<Conquista> {
        let ja = self.ja.entry(titulo.to_string()).or_insert_with(|| ganhas(titulo).into_keys().collect());
        let novas: Vec<Conquista> = leitura
            .achievements
            .iter()
            .filter(|c| c.vale() && c.cumprida(tempo) && !ja.contains(&c.id))
            .cloned()
            .collect();
        ja.extend(novas.iter().map(|c| c.id.clone()));
        guardar(titulo, novas.iter().map(|c| c.id.clone()));
        novas
    }

    pub fn volta(&mut self) -> Vec<Earned> {
        let mut out = Vec::new();
        for s in saves(self.system, &self.dir) {
            let agora = retrato(&s.pasta);
            let olhado = self.saves.entry(s.clone()).or_default();
            let parou = agora.is_some() && olhado.visto == agora;
            if olhado.visto != agora {
                olhado.falhas = 0;
            }
            olhado.visto = agora;
            if !parou || olhado.lido == agora {
                continue;
            }
            let Some(lista) = lista(&s.titulo) else {
                olhado.lido = agora;
                continue;
            };
            /* Não deu para ler (o jogo gravando por cima): a próxima volta tenta de novo.
             * MAS NÃO PARA SEMPRE: o save parado que o motor não lê (de outro formato, lista que
             * não é para ele) rodava o motor a cada 2 s pelo resto da sessão. Três tentativas
             * com o mesmo retrato; mudou o save, tenta de novo. */
            let Some(l) = rodar(&lista, Some(&s.pasta)).filter(|l| l.status != "unreadable") else {
                olhado.falhas += 1;
                if olhado.falhas >= 3 {
                    olhado.lido = agora;
                }
                continue;
            };
            // Mudou no meio da leitura: o que saiu pode ser metade de cada.
            if retrato(&s.pasta) != agora {
                continue;
            }
            olhado.lido = agora;
            let linha_de_base = std::mem::take(&mut olhado.sem_base);
            self.titulo.get_or_insert_with(|| s.titulo.clone());
            let novas = self.novas(&s.titulo, &l, Tempo::default());
            if linha_de_base {
                continue;
            }
            for c in novas {
                out.push(aviso(&s.titulo, &c));
            }
        }
        // As de tempo e de aberturas, uma vez por minuto.
        let minuto = self.desde.elapsed().as_secs() / 60;
        if minuto != self.minuto {
            self.minuto = minuto;
            if let Some((titulo, lista)) = self.titulo.clone().and_then(|t| Some((t.clone(), lista(&t)?))) {
                let tempo = Tempo { horas: self.tempo.horas + self.desde.elapsed().as_secs_f64() / 3600.0, ..self.tempo };
                if let Some(l) = rodar(&lista, None) {
                    for c in self.novas(&titulo, &l, tempo) {
                        out.push(aviso(&titulo, &c));
                    }
                }
            }
        }
        out
    }
}

fn aviso(titulo: &str, c: &Conquista) -> Earned {
    Earned {
        key: format!("switch:{titulo}:{}", c.id),
        title: c.name.clone(),
        description: if c.desc.is_empty() { c.metal().into() } else { format!("{} · {}", c.metal(), c.desc) },
        icon_url: String::new(),
        xbox_title: None,
        xbox_account: String::new(),
        xbox_confirmed: false,
        gamerscore: 0,
    }
}

/* ------------------------------------------------------------------ */
/* A ficha                                                            */
/* ------------------------------------------------------------------ */

/// A lista deste jogo para a ficha, com as ganhas na frente. `None`: o TrophyNX não tem
/// lista para ele. Roda fora do laço da tela.
pub fn da_ficha(nomes: &[String], tempo: Tempo) -> Option<Vec<AchievementRow>> {
    let titulo = titulo_pelo_nome(nomes)?;
    let lista = lista(&titulo)?;
    let config = crate::emulators::Config::load();
    let mut todos: Vec<Save> = Vec::new();
    for s in config.setups.iter().filter(|s| matches!(s.system, System::Switch | System::Switch2)) {
        if let Some(dir) = s.executable.parent() {
            todos.extend(saves(s.system, dir).into_iter().filter(|s| s.titulo == titulo));
        }
    }
    // Um save por emulador e por pessoa: vale o que estiver mais adiantado em cada regra.
    let mut leitura = rodar(&lista, None)?;
    for s in &todos {
        let Some(l) = rodar(&lista, Some(&s.pasta)) else { continue };
        for (a, b) in leitura.achievements.iter_mut().zip(l.achievements) {
            a.met |= b.met;
            a.value = a.value.max(b.value);
        }
    }
    let cumpridas = leitura.achievements.iter().filter(|c| c.vale() && c.cumprida(tempo)).map(|c| c.id.clone());
    guardar(&titulo, cumpridas);
    Some(linhas(&leitura, &ganhas(&titulo)))
}

fn linhas(leitura: &Leitura, ganhas: &Ganhas) -> Vec<AchievementRow> {
    let mut out: Vec<AchievementRow> = leitura
        .achievements
        .iter()
        .filter(|c| c.vale())
        .map(|c| {
            let unlocked = ganhas.contains_key(&c.id);
            // Sem descrição, só a medalha: "Bronze · " sobrava com o separador no fim.
            let mut description = if c.desc.is_empty() { c.metal().to_string() } else { format!("{} · {}", c.metal(), c.desc) };
            if !unlocked && c.kind == "save" && c.target > 1.0 && c.value > 0.0 {
                description.push_str(&format!(" · {} de {}", c.value.floor(), c.target));
            }
            AchievementRow { name: c.name.clone(), description, unlocked, secret: c.hidden, icon: -1, ..Default::default() }
        })
        .collect();
    out.sort_by_key(|l| !l.unlocked);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-tnx-{nome}-João-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn acha_os_saves_dos_dois_emuladores() {
        let d = pasta("saves");
        let r = d.join("portable/bis/user/save");
        for (n, id, sub) in [("0000000000000001", 0x0100_7EF0_0011_E000u64, "0"), ("0000000000000002", 0x0100_0000_0001_0000, "1"), ("0000000000000003", 0, "0")] {
            std::fs::create_dir_all(r.join(n).join(sub)).unwrap();
            let mut extra = id.to_le_bytes().to_vec();
            extra.resize(0x200, 0);
            std::fs::write(r.join(n).join("ExtraData0"), extra).unwrap();
        }
        std::fs::create_dir_all(r.join("0000000000000004/0")).unwrap(); // sem ExtraData
        let mut achados = saves(System::Switch, &d);
        achados.sort_by(|a, b| a.titulo.cmp(&b.titulo));
        assert_eq!(achados.iter().map(|s| s.titulo.as_str()).collect::<Vec<_>>(), ["0100000000010000", "01007EF00011E000"]);
        assert!(achados[0].pasta.ends_with("1") && achados[1].pasta.ends_with("0"));
        let l = d.join("user/nand/user/save/0000000000000000/00000000000000000000000000000001");
        std::fs::create_dir_all(l.join("01007ef00011e000")).unwrap();
        std::fs::create_dir_all(l.join("outra coisa")).unwrap();
        assert_eq!(saves(System::Switch2, &d).iter().map(|s| s.titulo.as_str()).collect::<Vec<_>>(), ["01007EF00011E000"]);
        assert_eq!(raiz_ryujinx(&d), d.join("portable"), "o do Tungsten é portátil");
        std::fs::remove_dir_all(&d).unwrap();
        // Sem a pasta `portable`: a do Ryujinx instalado pela pessoa, quando existe.
        let appdata = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Ryujinx")).filter(|p| p.is_dir());
        assert_eq!(raiz_ryujinx(&d), appdata.unwrap_or_else(|| d.join("portable")));
    }

    #[test]
    fn so_entra_a_lista_que_confere_com_o_indice() {
        use sha2::{Digest, Sha256};
        let soma = |t: &str| Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>();
        let indice = serde_json::json!({ "files": {
            "01007EF00011E000.json": { "sha256": soma("boa"), "min_app": "" },
            "0100000000010000.json": { "sha256": soma("outra"), "min_app": "" },
            "0100152000022000.json": { "sha256": soma("boa"), "min_app": "9.0.0" },
            "../../fuga.json": { "sha256": soma("boa"), "min_app": "" },
        }});
        let pacote = serde_json::json!({ "files": {
            "01007EF00011E000.json": "boa", "0100000000010000.json": "trocada", "0100152000022000.json": "boa", "../../fuga.json": "boa",
        }});
        let l = conferir(indice.to_string().as_bytes(), pacote.to_string().as_bytes()).unwrap();
        assert_eq!(l, [("01007EF00011E000.json".to_string(), "boa".to_string())]);
        assert!(conferir(b"<html>", b"{}").is_none());
        assert!(versao_serve("") && versao_serve("0.35.1") && versao_serve("0.9") && !versao_serve("0.35.2") && !versao_serve("x"));
    }

    /// O motor de verdade, com a lista e um save pequeno do formato mais simples (JSON).
    #[test]
    fn o_motor_le_o_save() {
        assert!(de_fabrica().join("trophynx_host.exe").is_file(), "o motor sai da build: {}", de_fabrica().display());
        let d = pasta("motor");
        let def = d.join("0F00000000001000.json");
        std::fs::write(&def, r#"{"title_id":"0F00000000001000","name":"Teste","reader":"json","save_files":["salvo.json"],"achievements":[
            {"id":"rico","name":"Rico","desc":"Junte 1000","points":50,"rule":{"type":"flag","path":"ouro","target":1000}},
            {"id":"primeira","name":"Começo","desc":"Ganhe ouro","points":5,"rule":{"type":"flag","path":"ouro","target":1}},
            {"id":"dez","name":"Dez horas","desc":"","points":10,"rule":{"type":"playtime_hours","target":10}}]}"#).unwrap();
        let save = d.join("save");
        std::fs::create_dir_all(&save).unwrap();
        std::fs::write(save.join("salvo.json"), r#"{"ouro": 40}"#).unwrap();
        let l = rodar(&def, Some(&save)).unwrap();
        assert_eq!(l.status, "ok");
        let t = Tempo { horas: 12.0, vezes: 1 };
        assert_eq!(l.achievements.iter().map(|c| c.cumprida(t)).collect::<Vec<_>>(), [false, true, true]);
        let tela = linhas(&l, &BTreeMap::from([("primeira".to_string(), 1)]));
        assert_eq!((tela[0].name.as_str(), tela[0].unlocked), ("Começo", true));
        assert_eq!(tela[1].description, "Ouro · Junte 1000 · 40 de 1000");
        assert_eq!(tela[2].description, "Bronze", "sem descrição, sem separador sobrando");
        assert_eq!(rodar(&def, Some(&d.join("nao existe"))).unwrap().status, "no_save");
        assert!(rodar(&save.join("salvo.json"), None).is_none(), "não é uma lista");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn toda_lista_de_fabrica_abre_no_motor() {
        let d = pasta("fabrica");
        assert!(que_vieram().len() >= 70, "{}", que_vieram().len());
        for (titulo, texto) in que_vieram() {
            let p = d.join(format!("{titulo}.json"));
            std::fs::write(&p, texto).unwrap();
            let l = rodar(&p, None).unwrap_or_else(|| panic!("{titulo}"));
            assert!(!l.achievements.is_empty(), "{titulo}");
        }
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(titulo_pelo_nome(&["The Legend of Zelda: Breath of the Wild".into()]).as_deref(), Some("01007EF00011E000"));
        assert_eq!(titulo_pelo_nome(&["Um jogo que não existe".into()]), None);
    }

    /// O arquivo das ganhas que não se lê não é trocado por um com só a conquista nova.
    #[test]
    fn ganhas_ilegiveis_nao_sao_trocadas_pela_nova() {
        let d = pasta("ganhas");
        let arquivo = d.join("switch").join("0100000000010000.json");
        guardar_em(&arquivo, ["primeira".to_string()]);
        guardar_em(&arquivo, ["segunda".to_string(), "primeira".to_string()]);
        let g = ler_ganhas(&arquivo).unwrap();
        assert_eq!(g.keys().map(String::as_str).collect::<Vec<_>>(), ["primeira", "segunda"]);
        std::fs::write(&arquivo, b"{\"primeira\": 1, \"segun").unwrap();
        guardar_em(&arquivo, ["terceira".to_string()]);
        assert_eq!(std::fs::read(&arquivo).unwrap(), b"{\"primeira\": 1, \"segun", "estragado fica como está");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// O jogo aberto do começo ao fim, com LOCALAPPDATA descartável (grava lá as ganhas).
    #[test]
    #[ignore = "grava na pasta do app"]
    fn o_vigia_so_avisa_o_novo() {
        assert!(std::env::var_os("VITRINE_EMU_REAL").is_some(), "só com LOCALAPPDATA descartável");
        let (d, titulo) = (pasta("vigia"), "0F00000000001000");
        std::fs::create_dir_all(baixadas()).unwrap();
        let _ = std::fs::remove_file(arquivo_das_ganhas(titulo));
        let def = baixadas().join(format!("{titulo}.json"));
        std::fs::write(&def, r#"{"title_id":"0F00000000001000","name":"Jogo do Vigia","reader":"json","save_files":["salvo.json"],"achievements":[
            {"id":"primeira","name":"Começo","desc":"Ganhe ouro","points":5,"rule":{"type":"flag","path":"ouro","target":1}},
            {"id":"rico","name":"Rico","desc":"Junte 1000","points":50,"rule":{"type":"flag","path":"ouro","target":1000}},
            {"id":"vezes","name":"De novo","desc":"","points":5,"rule":{"type":"launches","target":2}}]}"#).unwrap();
        let save = d.join("portable/bis/user/save/0000000000000001");
        std::fs::create_dir_all(save.join("0")).unwrap();
        std::fs::write(save.join("ExtraData0"), 0x0F00_0000_0000_1000u64.to_le_bytes()).unwrap();
        std::fs::write(save.join("0/salvo.json"), r#"{"ouro": 40}"#).unwrap();
        let nomes = ["Jogo do Vigia".to_string()];
        let titulos = |v: Vec<Earned>| v.into_iter().map(|e| e.title).collect::<Vec<_>>();
        let mut v = Vigia::abrir(System::Switch, d.clone(), &nomes, Tempo { horas: 0.0, vezes: 2 });
        assert_eq!(titulos(v.volta()), ["De novo"], "a do save antigo não é novidade, a desta abertura é");
        assert!(v.volta().is_empty());
        std::fs::write(save.join("0/salvo.json"), r#"{"ouro": 1500}"#).unwrap();
        assert!(v.volta().is_empty(), "o save ainda pode estar sendo gravado");
        assert_eq!(titulos(v.volta()), ["Rico"]);
        assert!(v.volta().is_empty());
        // Outra abertura, com o save apagado: nada volta a avisar, e nada se perde.
        std::fs::remove_dir_all(&save).unwrap();
        let mut v = Vigia::abrir(System::Switch, d.clone(), &nomes, Tempo { horas: 1.0, vezes: 3 });
        assert!(v.volta().is_empty());
        assert_eq!(ganhas(titulo).len(), 3);
        assert_eq!(da_ficha(&nomes, Tempo::default()).unwrap().iter().filter(|l| l.unlocked).count(), 3);
        // O save ilegível na abertura (gravado pela metade): a primeira leitura boa é a linha de
        // base, e o que ele já cumpria não sai como recém-ganho.
        std::fs::remove_file(arquivo_das_ganhas(titulo)).unwrap();
        std::fs::create_dir_all(save.join("0")).unwrap();
        std::fs::write(save.join("ExtraData0"), 0x0F00_0000_0000_1000u64.to_le_bytes()).unwrap();
        std::fs::write(save.join("0/salvo.json"), r#"{"ouro": 15"#).unwrap();
        let mut v = Vigia::abrir(System::Switch, d.clone(), &nomes, Tempo { horas: 0.0, vezes: 1 });
        std::fs::write(save.join("0/salvo.json"), r#"{"ouro": 1500}"#).unwrap();
        assert!(v.volta().is_empty(), "o save mudou: espera parar");
        assert!(v.volta().is_empty(), "a primeira leitura boa é a linha de base");
        assert_eq!(ganhas(titulo).len(), 2, "guardadas sem aviso");
        std::fs::remove_file(def).unwrap();
        std::fs::remove_file(arquivo_das_ganhas(titulo)).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Com LOCALAPPDATA descartável.
    #[test]
    #[ignore = "rede"]
    fn listas_de_verdade() {
        atualizar_listas();
        let n = std::fs::read_dir(baixadas()).unwrap().count();
        println!("{n} arquivos em {}", baixadas().display());
        assert!(n > 70);
    }
}
