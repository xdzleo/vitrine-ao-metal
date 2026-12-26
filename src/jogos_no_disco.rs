//! OS JOGOS QUE OCUPAM O DISCO, E COMO TIRAR CADA UM.
//!
//! A página Armazenamento mostrava só as unidades: para saber o que enchia o disco, e para
//! apagar um jogo, era preciso sair do Matrix. Aqui fica a lista de tudo o que está instalado
//! (o que o Matrix baixou, os clássicos, as recompilações, a Steam e as outras lojas), com o
//! tamanho, e o jeito certo de remover cada um:
//! * o que o Matrix pôs no disco, ele mesmo apaga;
//! * o que uma loja instalou, sai pelo desinstalador dela, senão a loja continua achando que
//!   o jogo está lá.
//!
//! APAGAR É SEM VOLTA, então as travas são estas (ver `recusa`): só uma pasta filha direta de uma
//! pasta de jogos conhecida; nunca um atalho de pasta; nunca uma que tenha dentro outro jogo, a
//! pasta de jogos, o Windows ou o próprio Matrix. A pasta muda de nome antes: com o jogo aberto o
//! Windows recusa, e nada foi tocado ainda. E os saves de dentro dela são copiados primeiro.
//!
//! O QUE ESTÁ EM OUTRO PC aparece e não sai (`em_outro_pc`): uma biblioteca da Steam pode ser um
//! atalho para o disco de outra máquina da rede, e apagar aqui apagaria o jogo de quem joga lá.

use crate::installed::Game;
use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Como este jogo sai do disco.
#[derive(Clone, Debug, PartialEq)]
pub enum Como {
    /// A pasta inteira. Guarda a pasta de jogos em que ela está.
    Pasta(PathBuf),
    /// Só estes arquivos: uma ROM numa pasta com outras.
    Arquivos(Vec<PathBuf>),
    /// Uma recompilação: a pasta de jogos em que ela está, e o nome do estado guardado.
    Recomp(PathBuf, String),
    /// Pela Steam. Guarda o manifesto, que some quando ela termina.
    Steam(u32, PathBuf),
    /// Pelo desinstalador registrado no Windows: a chave e o comando.
    Loja(String, String),
    /// A Epic não registra um desinstalador: abre a biblioteca dela.
    Epic,
    /// Um pacote da Loja do Windows, pelo nome completo.
    Windows(String),
    /// Daqui não dá, e o motivo.
    Nao(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Jogo {
    pub nome: String,
    /// O que os cartões da biblioteca abrem deste jogo.
    pub alvos: Vec<String>,
    /// A pasta (ou o arquivo) que ele ocupa.
    pub onde: PathBuf,
    pub origem: String,
    pub como: Como,
    pub tamanho: Option<u64>,
    /// De onde foi baixado: a linha dele em Downloads sai junto.
    pub uri: String,
    /// O endereço da capa que a loja ou o marcador dizem. A do cartão da biblioteca manda.
    pub capa: String,
}

impl Jogo {
    pub fn chave(&self) -> String { format!("jogo:{}", normal(&self.onde)) }

    /// "62,3 GB · Steam · D:\Jogos\Hades".
    pub fn detalhe(&self) -> String {
        let tamanho = self.tamanho.map_or("Medindo…".into(), crate::queue::tamanho);
        let motivo = if let Como::Nao(m) = &self.como { format!(" · {m}") } else { String::new() };
        format!("{tamanho} · {}{motivo} · {}", self.origem, self.onde.display())
    }

    /// Está no disco de outro PC: não ocupa este, e não sai por aqui.
    pub fn de_outro_pc(&self) -> bool { matches!(&self.como, Como::Nao(m) if m == OUTRO_PC) }

    /// Quem apaga é o Matrix, e não a loja.
    pub fn e_nosso(&self) -> bool { matches!(self.como, Como::Pasta(_) | Como::Arquivos(_) | Como::Recomp(..)) }

    /// A pergunta antes de apagar: o título, o que acontece (até duas linhas) e o botão.
    pub fn pergunta(&self) -> (String, String, &'static str) {
        let curto: String = if self.nome.chars().count() > 44 { self.nome.chars().take(43).chain(['…']).collect() } else { self.nome.clone() };
        let libera = self.tamanho.filter(|t| *t > 0).map_or(String::new(), |t| format!(" e libera {}", crate::queue::tamanho(t)));
        if self.e_nosso() {
            let saves = if matches!(self.como, Como::Arquivos(_)) { "" } else { "\nSe houver saves dentro da pasta do jogo, eles são copiados antes." };
            (format!("Apagar {curto}?"), format!("Sai do disco{libera}. Para jogar de novo é preciso baixar outra vez.{saves}"), "Apagar")
        } else {
            let quem = match &self.como {
                Como::Epic => "A Epic abre, e você desinstala por ela".to_string(),
                Como::Steam(..) => format!("A Steam desinstala{libera}"),
                Como::Windows(_) => format!("O Windows desinstala{libera}"),
                _ => "O desinstalador dele abre, e você segue por ele".to_string(),
            };
            (format!("Desinstalar {curto}?"), format!("{quem}.\nPara jogar de novo é preciso instalar outra vez."), "Desinstalar")
        }
    }
}

const OUTRO_PC: &str = "Está em outro PC da rede";

/// O caminho leva a outro PC? Por escrito (`\\pc\jogos`), por uma unidade de rede ou por um atalho de
/// pasta no meio dele. Não toca na rede: para no atalho, e o outro PC pode estar desligado.
pub(crate) fn em_outro_pc(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    fn ver(p: &Path, fundo: u32) -> bool {
        match p.components().next() {
            Some(Component::Prefix(x)) => match x.kind() {
                Prefix::UNC(..) | Prefix::VerbatimUNC(..) => return true,
                Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                    let raiz = [d as u16, b':' as u16, b'\\' as u16, 0];
                    if unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(windows::core::PCWSTR(raiz.as_ptr())) } == 4 { return true; }
                }
                _ => {}
            },
            _ => return false,
        }
        let mut ate = PathBuf::new();
        for c in p.components() {
            ate.push(c);
            if !matches!(c, Component::Normal(_)) { continue; }
            // Um atalho que não se deixa ler, ou em roda: na dúvida, não é daqui.
            if let Ok(alvo) = std::fs::read_link(&ate) {
                let alvo = if alvo.is_absolute() { alvo } else { ate.parent().unwrap_or(p).join(alvo) };
                return fundo == 0 || ver(&alvo.join(p.strip_prefix(&ate).unwrap_or(Path::new(""))), fundo - 1);
            }
        }
        false
    }
    ver(p, 8)
}

fn normal(p: &Path) -> String { p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase() }
fn dentro(pai: &Path, filho: &Path) -> bool { crate::instalador::dentro(pai, filho) }
fn filha_de(pasta: &Path, mae: &Path) -> bool { pasta.parent().is_some_and(|p| normal(p) == normal(mae)) }

/* ---------------- A lista ---------------- */

/// O que cada lugar do PC sabe dos jogos instalados. Separado de `montar` para os testes darem
/// pastas deles.
#[derive(Default)]
pub struct Fontes {
    pub raizes: Vec<PathBuf>,
    pub steam: Vec<Game>,
    pub lojas: Vec<Game>,
    /// O jogo, a ROM e o console.
    pub classicos: Vec<(Game, PathBuf, &'static str)>,
    /// As pastas de ROMs que a pessoa escolheu.
    pub pastas_de_roms: Vec<PathBuf>,
    /// O GTA VI do VODKA, que mora onde o launcher dele diz.
    pub gta: Option<Game>,
    /// O estado guardado, o nome, a pasta e o que se abre.
    pub recomps: Vec<(String, String, PathBuf, Vec<String>)>,
    /// O pacote, o nome e a pasta.
    pub pacotes: Vec<(String, String, PathBuf)>,
}

pub fn fontes() -> Fontes {
    let raizes = crate::emulators::downloads_roots();
    Fontes {
        steam: crate::installed::steam_games(),
        lojas: crate::lojas_pc::jogos(),
        classicos: crate::emulators::com_as_roms(),
        pastas_de_roms: crate::emulators::Config::load().setups.into_iter().flat_map(|s| s.roots).collect(),
        gta: crate::conquistas_gta6::jogo_instalado(),
        recomps: crate::recomp::no_disco(&raizes),
        pacotes: pacotes(),
        raizes,
    }
}

const MARCADOR: &str = "vitrine.jogo";

pub fn montar(f: &Fontes) -> Vec<Jogo> {
    let mut v: Vec<Jogo> = Vec::new();
    for raiz in &f.raizes {
        for pasta in std::fs::read_dir(raiz).into_iter().flatten().flatten().map(|e| e.path()) {
            v.extend(da_pasta(raiz, pasta, f));
        }
    }
    for (g, rom, console) in &f.classicos {
        if v.iter().any(|j| j.alvos.contains(&g.target)) { continue; }
        let (onde, como) = da_rom(rom, f);
        v.push(Jogo { nome: g.name.clone(), alvos: vec![g.target.clone()], onde, origem: (*console).into(), como, tamanho: None, uri: String::new(), capa: g.cover_url.clone() });
    }
    for (id, nome, pasta, jogar) in &f.recomps {
        let mae = f.raizes.iter().map(|r| r.join("Recomp")).find(|m| filha_de(pasta, m));
        let como = match (mae, crate::lojas_pc::desinstalador_da_pasta(pasta)) {
            (Some(m), _) => Como::Recomp(m, id.clone()),
            (None, Some((chave, comando))) => Como::Loja(chave, comando),
            _ => Como::Nao("Instalado fora da pasta de jogos".into()),
        };
        v.push(Jogo { nome: nome.clone(), alvos: jogar.clone(), onde: pasta.clone(), origem: "Recompilação".into(), como, tamanho: None, uri: String::new(), capa: String::new() });
    }
    if let Some(g) = &f.gta {
        // A pasta é a que o launcher aponta, conferida pela configuração do jogo.
        let como = g.install_dir.parent().filter(|_| g.install_dir.components().count() > 2).map_or(Como::Nao("Na raiz do disco".into()), |m| Como::Pasta(m.into()));
        v.push(Jogo { nome: g.name.clone(), alvos: vec![g.target.clone()], onde: g.install_dir.clone(), origem: "VODKA".into(), como, tamanho: None, uri: String::new(), capa: g.cover_url.clone() });
    }
    for (pacote, nome, pasta) in &f.pacotes {
        v.push(Jogo { nome: nome.clone(), alvos: Vec::new(), onde: pasta.clone(), origem: "Loja do Windows".into(), como: Como::Windows(pacote.clone()), tamanho: None, uri: String::new(), capa: String::new() });
    }
    for g in &f.steam {
        let como = crate::installed::manifesto_da_steam(g).map_or(Como::Nao("Sem o manifesto da Steam".into()), |m| Como::Steam(g.app_id, m));
        v.push(Jogo { nome: g.name.clone(), alvos: vec![g.target.clone()], onde: g.install_dir.clone(), origem: "Steam".into(), como, tamanho: crate::installed::tamanho_da_steam(g), uri: String::new(), capa: g.cover_url.clone() });
    }
    for g in &f.lojas {
        let loja = crate::lojas_pc::loja(&g.target);
        let como = if crate::lojas_pc::da_epic(&g.target) { Como::Epic } else {
            crate::lojas_pc::desinstalador(g).map_or(Como::Nao(format!("Remova por {loja}")), |(chave, comando)| Como::Loja(chave, comando))
        };
        v.push(Jogo { nome: g.name.clone(), alvos: vec![g.target.clone()], onde: g.install_dir.clone(), origem: loja.into(), como, tamanho: None, uri: String::new(), capa: g.cover_url.clone() });
    }
    // Um jogo em dois lugares fica uma vez; o primeiro é o que sabe mais.
    let mut vistos: HashMap<String, usize> = HashMap::new();
    let mut unicos: Vec<Jogo> = Vec::new();
    for j in v {
        match vistos.get(&normal(&j.onde)) {
            Some(&i) => for a in j.alvos { if !unicos[i].alvos.contains(&a) { unicos[i].alvos.push(a); } },
            None => { vistos.insert(normal(&j.onde), unicos.len()); unicos.push(j); }
        }
    }
    // Uma pasta com outro jogo dentro não sai inteira.
    let onde: Vec<PathBuf> = unicos.iter().map(|j| j.onde.clone()).collect();
    for (i, j) in unicos.iter_mut().enumerate() {
        if matches!(j.como, Como::Pasta(_) | Como::Recomp(..)) && onde.iter().enumerate().any(|(k, o)| k != i && dentro(&j.onde, o)) {
            j.como = Como::Nao("Há outro jogo nesta pasta".into());
        }
    }
    let mut la: HashSet<u32> = HashSet::new();
    for j in &mut unicos {
        let arquivos_la = matches!(&j.como, Como::Arquivos(v) if v.iter().any(|p| em_outro_pc(p)));
        if !arquivos_la && !em_outro_pc(&j.onde) { continue; }
        if let Como::Steam(id, _) = j.como { la.insert(id); }
        j.como = Como::Nao(OUTRO_PC.into());
    }
    // O mesmo jogo aqui e lá: a Steam desinstala pelo número, e pode escolher o de lá.
    for j in &mut unicos {
        if matches!(j.como, Como::Steam(id, _) if la.contains(&id)) { j.como = Como::Nao("A Steam também o tem em outro PC: desinstale por ela".into()); }
    }
    unicos
}

/// O que o Matrix baixou: uma pasta com o marcador dele, ou com o pacote da loja do Xbox.
fn da_pasta(raiz: &Path, pasta: PathBuf, f: &Fontes) -> Option<Jogo> {
    let nome_da_pasta = pasta.file_name()?.to_string_lossy().into_owned();
    if nome_da_pasta.starts_with(DE_SAIDA) { return None; }
    let texto = std::fs::read(pasta.join(MARCADOR)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    let do_xbox = pasta.join(crate::xbox_loja::PACOTE).is_file();
    if texto.is_none() && !do_xbox { return None; }
    let texto = texto.unwrap_or_default();
    let valor = |c: &str| texto.lines().find_map(|l| l.trim().strip_prefix(c)?.strip_prefix('=')).unwrap_or("").trim().to_string();
    let (titulo, alvo, estado) = (valor("titulo"), valor("alvo"), valor("estado"));
    let das_roms: Vec<_> = f.classicos.iter().filter(|(_, rom, _)| dentro(&pasta, rom)).collect();
    // Várias ROMs na mesma pasta: cada uma é uma linha, e sai sozinha.
    if das_roms.len() > 1 { return None; }
    let origem = match (das_roms.first(), estado.as_str()) {
        (Some((_, _, console)), _) => console,
        _ if do_xbox => "Microsoft Store",
        (_, "instalar") => "Instalador baixado",
        (_, "arquivos") => "Arquivos baixados",
        _ => "Baixado pelo Matrix",
    };
    let mut jogo = Jogo {
        nome: if titulo.is_empty() { nome_da_pasta } else { titulo },
        alvos: das_roms.iter().map(|(g, ..)| g.target.clone()).chain((!alvo.is_empty()).then(|| alvo.clone())).collect(),
        onde: pasta.clone(), origem: origem.into(), como: Como::Pasta(raiz.into()), tamanho: None, uri: valor("uri"),
        capa: Some(valor("capa")).filter(|c| !c.is_empty()).or_else(|| das_roms.first().map(|(g, ..)| g.cover_url.clone())).unwrap_or_default(),
    };
    let exe = Path::new(&alvo);
    if pasta.join(crate::download::BILHETE).exists() || crate::hatch::tem_diario(&pasta) {
        jogo.como = Como::Nao("Instalando agora".into());
    } else if exe.is_file() && !dentro(&pasta, exe) {
        // O instalador pôs o jogo em outro lugar: quem sabe tirá-lo é o desinstalador dele.
        let casa = exe.parent().unwrap_or(&pasta).to_path_buf();
        jogo.como = crate::lojas_pc::desinstalador_da_pasta(&casa).map_or(Como::Nao("Instalado fora da pasta de jogos".into()), |(chave, comando)| Como::Loja(chave, comando));
        (jogo.onde, jogo.origem) = (casa, "Instalado pelo Matrix".into());
    }
    Some(jogo)
}

/// O maior primeiro; os que ainda não foram medidos, no fim; e depois os que não ocupam este PC.
pub fn ordenar(v: &mut [Jogo]) {
    v.sort_by(|a, b| a.de_outro_pc().cmp(&b.de_outro_pc()).then_with(|| b.tamanho.cmp(&a.tamanho)).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
}

/// O que apagar de uma ROM: o arquivo e os que andam com ele, ou a pasta do jogo quando ele é uma
/// pasta inteira (PS3, Xbox extraído).
fn da_rom(rom: &Path, f: &Fontes) -> (PathBuf, Como) {
    let nome = rom.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    if nome != "default" && nome != "eboot" { return (rom.into(), Como::Arquivos(com_os_dela(rom))); }
    let nao = || Como::Nao("Apague pelo Explorador".into());
    let mut pasta = rom.parent();
    while pasta.and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("USRDIR") || n.eq_ignore_ascii_case("PS3_GAME")) { pasta = pasta.and_then(Path::parent); }
    let Some(pasta) = pasta else { return (rom.into(), nao()) };
    let mae = f.pastas_de_roms.iter().chain(&f.raizes).find(|r| filha_de(pasta, r));
    (pasta.into(), mae.map_or_else(nao, |m| Como::Pasta(m.clone())))
}

/// A ROM e os arquivos que só existem por causa dela: as faixas de um `.cue`, os discos de um
/// `.m3u`, a pasta `.data` do Xbox 360.
fn com_os_dela(rom: &Path) -> Vec<PathBuf> {
    fn juntar(rom: &Path, v: &mut Vec<PathBuf>, fundo: u32) {
        if v.iter().any(|p| normal(p) == normal(rom)) { return; }
        v.push(rom.into());
        let Some(pasta) = rom.parent() else { return };
        let ext = rom.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let mut citados: Vec<PathBuf> = Vec::new();
        match ext.as_str() {
            "cue" | "gdi" | "m3u" => {
                let texto = crate::update_store::read_bounded(rom, 256 * 1024).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                for l in texto.lines().map(str::trim) {
                    // Só um arquivo da mesma pasta: um caminho escrito ali não leva a outro lugar.
                    if let Some(n) = citado(&ext, l).filter(|n| !n.is_empty() && !n.contains(['\\', '/', ':'])) { citados.push(pasta.join(n)); }
                }
            }
            "ccd" => citados.extend(["img", "sub"].map(|e| rom.with_extension(e))),
            "mds" => citados.push(rom.with_extension("mdf")),
            "" => {
                let dados = pasta.join(format!("{}.data", rom.file_name().unwrap_or_default().to_string_lossy()));
                if dados.is_dir() { v.push(dados); }
            }
            _ => {}
        }
        for c in citados.into_iter().filter(|c| c.is_file()) { if fundo > 0 { juntar(&c, v, fundo - 1); } }
    }
    let mut v = Vec::new();
    juntar(rom, &mut v, 2);
    v
}

/// O arquivo que esta linha de um `.cue`, `.gdi` ou `.m3u` cita.
fn citado<'a>(ext: &str, l: &'a str) -> Option<&'a str> {
    if ext == "m3u" { return (!l.starts_with('#')).then_some(l); }
    if ext == "cue" && !l.get(..5).is_some_and(|c| c.eq_ignore_ascii_case("FILE ")) { return None; }
    if let Some((_, resto)) = l.split_once('"') { return resto.split_once('"').map(|(n, _)| n); }
    // Sem aspas: `FILE jogo.bin BINARY`, `1 0 4 2352 track01.bin 0`.
    if ext == "cue" { l[5..].rsplit_once(' ').map(|(n, _)| n.trim()) } else { l.split_whitespace().nth(4) }
}

/// Os jogos da Loja do Windows e do app Xbox: os pacotes deste usuário com a configuração de jogo
/// da Microsoft na raiz.
fn pacotes() -> Vec<(String, String, PathBuf)> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER as HKCU;
    const ONDE: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
    crate::instalado_onde::filhas(HKCU, ONDE).into_iter().filter_map(|pacote| {
        // Os serviços do Xbox trazem a mesma configuração e não são jogos.
        if ["Microsoft.Gaming", "Microsoft.Xbox"].iter().any(|p| pacote.starts_with(p)) { return None; }
        let ler = |c: &str| crate::instalado_onde::ler_texto(HKCU, &format!("{ONDE}\\{pacote}"), c).map(|s| s.trim().to_string()).unwrap_or_default();
        let pasta = PathBuf::from(ler("PackageRootFolder"));
        if !pasta.is_absolute() { return None; }
        let config = crate::update_store::read_bounded(&pasta.join("MicrosoftGame.Config"), 1024 * 1024).ok()?;
        let nome = Some(ler("DisplayName")).filter(|n| !n.is_empty() && !n.starts_with('@') && !n.starts_with("ms-resource:"))
            .or_else(|| nome_na_configuracao(&String::from_utf8_lossy(&config)))
            .unwrap_or_else(|| pacote.split('_').next().unwrap_or_default().to_string());
        Some((pacote, nome, pasta))
    }).collect()
}

/// `DefaultDisplayName="Forza Horizon 5"` do `MicrosoftGame.Config`.
fn nome_na_configuracao(xml: &str) -> Option<String> {
    let nome = xml.split_once("DefaultDisplayName=\"")?.1.split('"').next()?.trim();
    (!nome.is_empty() && !nome.starts_with("ms-resource:")).then(|| nome.replace("&amp;", "&").replace("&apos;", "'"))
}

/* ---------------- O tamanho ---------------- */

/// O que já foi medido nesta abertura: a página volta com os números na hora, e mede de novo.
static MEDIDOS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

fn medidos<T>(f: impl FnOnce(&mut HashMap<String, u64>) -> T) -> T { f(MEDIDOS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new)) }

pub fn lembrar_tamanhos(v: &mut [Jogo]) {
    medidos(|m| for j in v.iter_mut().filter(|j| j.tamanho.is_none()) { j.tamanho = m.get(&j.chave()).copied(); });
}

fn medir(j: &Jogo) -> u64 {
    let peso = |p: &PathBuf| if p.is_dir() { crate::download::ocupado_em(p) } else { std::fs::metadata(p).map_or(0, |m| m.len()) };
    match &j.como { Como::Arquivos(v) => v.iter().map(peso).sum(), _ => peso(&j.onde) }
}

/// Mede os que a loja não diz. Devolve `false` quando a página já pediu outra lista.
pub fn medir_todos(v: &mut [Jogo], ainda: &(dyn Fn() -> bool + Sync)) -> bool {
    let tamanhos = crate::installed::em_paralelo(v, |j| {
        let a_steam_disse = matches!(j.como, Como::Steam(..)) && j.tamanho.is_some();
        if a_steam_disse || !ainda() { j.tamanho } else { Some(medir(j)) }
    });
    if !ainda() { return false; }
    for (j, t) in v.iter_mut().zip(tamanhos) { j.tamanho = t; }
    medidos(|m| for j in v.iter() { if let Some(t) = j.tamanho { m.insert(j.chave(), t); } });
    true
}

/* ---------------- Tirar do disco ---------------- */

/// O que está saindo agora: a linha dele fica apagada até terminar.
static SAINDO: Mutex<Option<HashSet<String>>> = Mutex::new(None);
fn saindo<T>(f: impl FnOnce(&mut HashSet<String>) -> T) -> T { f(SAINDO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new)) }

/// O nome que a pasta ganha enquanto é apagada.
const DE_SAIDA: &str = ".matrix-apagando-";

/// Por que NÃO apagar esta pasta. Na dúvida, não.
fn recusa(pasta: &Path, mae: &Path) -> Option<&'static str> {
    use std::path::Component::{CurDir, ParentDir};
    if em_outro_pc(pasta) { return Some("ela está em outro PC"); }
    if !pasta.is_absolute() || pasta.components().any(|c| matches!(c, ParentDir | CurDir)) { return Some("o caminho não é seguro"); }
    if pasta.file_name().is_none() || !filha_de(pasta, mae) { return Some("ela não está na pasta de jogos"); }
    match std::fs::symlink_metadata(pasta) {
        Err(_) => return Some("ela não existe mais"),
        Ok(m) if m.file_type().is_symlink() => return Some("ela é um atalho para outro lugar"),
        Ok(m) if !m.is_dir() => return Some("não é uma pasta"),
        _ => {}
    }
    let protegidas = ["SystemRoot", "USERPROFILE", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "LOCALAPPDATA", "APPDATA"].into_iter()
        .filter_map(std::env::var_os).map(PathBuf::from)
        .chain(std::env::current_exe()).chain(crate::emulators::downloads_roots()).chain([mae.to_path_buf()]);
    for p in protegidas { if !p.as_os_str().is_empty() && dentro(pasta, &p) { return Some("ela tem dentro uma pasta que não é do jogo"); } }
    None
}

/// Muda o nome (com o jogo aberto o Windows recusa, e nada foi apagado) e apaga.
fn apagar_pasta(pasta: &Path, mae: &Path) -> Result<(), String> {
    if let Some(motivo) = recusa(pasta, mae) { return Err(format!("A pasta não foi apagada: {motivo}.")); }
    let nome = pasta.file_name().unwrap_or_default().to_string_lossy();
    let saindo = (0..100).map(|n| mae.join(format!("{DE_SAIDA}{n}-{nome}"))).find(|p| !p.exists()).ok_or("A pasta não foi apagada: há restos demais de outras.")?;
    std::fs::rename(pasta, &saindo).map_err(|e| match e.raw_os_error() {
        Some(5 | 32) => "Nada foi apagado: algum arquivo está em uso. Feche o jogo (e o download dele, se houver) e tente de novo.".to_string(),
        _ => format!("Nada foi apagado: {e}"),
    })?;
    std::fs::remove_dir_all(&saindo).map_err(|e| format!("Uma parte ficou no disco e sai na próxima vez: {e}"))
}

/// O que uma queda de energia deixou pela metade. Só o que tem o nome que `apagar_pasta` dá, e
/// nunca com outra remoção andando.
pub fn limpar_restos(raizes: &[PathBuf]) {
    if saindo(|s| !s.is_empty()) { return; }
    for mae in raizes.iter().cloned().chain(raizes.iter().map(|r| r.join("Recomp"))) {
        for p in std::fs::read_dir(&mae).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(DE_SAIDA)) && recusa(&p, &mae).is_none() { let _ = std::fs::remove_dir_all(&p); }
        }
    }
}

/// Copia os saves de dentro da pasta do jogo. Devolve onde ficaram, se havia algum.
fn guardar_saves(pasta: &Path, base: &Path) -> Result<Option<PathBuf>, String> {
    fn copiar(de: &Path, para: &Path) -> std::io::Result<()> {
        if !de.is_dir() {
            if let Some(p) = para.parent() { std::fs::create_dir_all(p)?; }
            return std::fs::copy(de, para).map(|_| ());
        }
        std::fs::create_dir_all(para)?;
        for e in std::fs::read_dir(de)? { let e = e?; copiar(&e.path(), &para.join(e.file_name()))?; }
        Ok(())
    }
    let saves = crate::saves::dentro_da_pasta(pasta);
    if saves.is_empty() { return Ok(None); }
    let nome = pasta.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let destino = std::iter::once(nome.clone()).chain((2..1000).map(|n| format!("{nome} ({n})"))).map(|n| base.join(n)).find(|p| !p.exists())
        .ok_or("Nada foi apagado: não há onde guardar os saves.")?;
    for s in saves {
        if let Err(e) = copiar(&s, &destino.join(s.strip_prefix(pasta).unwrap_or(&s))) {
            let _ = std::fs::remove_dir_all(&destino);
            return Err(format!("Nada foi apagado: não consegui copiar os saves ({e})."));
        }
    }
    Ok(Some(destino))
}

/// O fim de uma remoção.
#[derive(Clone, Debug, PartialEq)]
pub struct Fim {
    /// O jogo saiu mesmo do disco.
    pub saiu: bool,
    pub recado: String,
}

/// Tira o jogo do disco. `diz` recebe o andamento: um desinstalador de loja pede a confirmação dela.
pub fn tirar(j: &Jogo, diz: &dyn Fn(String)) -> Fim {
    if !saindo(|s| s.insert(j.chave())) { return Fim { saiu: false, recado: format!("{} já está saindo.", j.nome) }; }
    let fim = tirar_agora(j, diz, &crate::emulators::directory().join("saves-guardados"));
    saindo(|s| s.remove(&j.chave()));
    if fim.saiu { medidos(|m| m.remove(&j.chave())); }
    fim
}

fn tirar_agora(j: &Jogo, diz: &dyn Fn(String), saves: &Path) -> Fim {
    // De novo aqui: a lista pode ser de antes de a pasta virar um atalho.
    if em_outro_pc(&j.onde) { return Fim { saiu: false, recado: format!("{}: {OUTRO_PC}", j.nome) }; }
    let liberou = j.tamanho.filter(|t| *t > 0).map_or(String::new(), |t| format!(" · {} liberados", crate::queue::tamanho(t)));
    let nao = |recado: String| Fim { saiu: false, recado };
    let saiu_pela_loja = |saiu: bool| Fim { saiu, recado: if saiu { format!("{} desinstalado{liberou}", j.nome) } else { format!("{} continua instalado", j.nome) } };
    match &j.como {
        Como::Pasta(mae) | Como::Recomp(mae, _) => {
            if let Some(motivo) = recusa(&j.onde, mae) { return nao(format!("A pasta não foi apagada: {motivo}.")); }
            let guardados = match guardar_saves(&j.onde, saves) { Ok(g) => g, Err(e) => return nao(e) };
            let feito = apagar_pasta(&j.onde, mae);
            if j.onde.exists() {
                // Com a pasta no lugar, a cópia dos saves não serve para nada.
                if let Some(g) = &guardados { let _ = std::fs::remove_dir_all(g); }
                return nao(feito.err().unwrap_or_else(|| format!("{} continua no disco", j.nome)));
            }
            if let Como::Recomp(_, id) = &j.como { crate::recomp::saiu_do_disco(id); }
            let nota = guardados.map_or(String::new(), |g| format!(" · saves guardados em {}", g.display()));
            Fim { saiu: true, recado: match feito { Ok(()) => format!("{} apagado{liberou}{nota}", j.nome), Err(e) => format!("{e}{nota}") } }
        }
        Como::Arquivos(v) => {
            // A ROM por último: se um dos outros está em uso, o jogo continua na lista.
            for p in v.iter().rev() {
                let r = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                match r {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => return nao(format!("{} está em uso. Feche o jogo e tente de novo.", j.nome)),
                    Err(e) => return nao(format!("Não consegui apagar {}: {e}", j.nome)),
                    Ok(()) => {}
                }
            }
            Fim { saiu: true, recado: format!("{} apagado{liberou}", j.nome) }
        }
        Como::Steam(appid, manifesto) => {
            if pela_steam(*appid) {
                diz(format!("A Steam está desinstalando {}…", j.nome));
                if esperar(120, || !manifesto.exists()) { return saiu_pela_loja(true); }
            }
            // Sem a Steam aberta, ou com ela recusando: a janela dela, que pede a confirmação.
            crate::launch::hand_to_system(&format!("steam://uninstall/{appid}"));
            diz(format!("Confirme na janela da Steam para desinstalar {}", j.nome));
            saiu_pela_loja(esperar(600, || !manifesto.exists()))
        }
        Como::Loja(chave, comando) => {
            if !rodar(comando) { return nao(format!("O desinstalador de {} não abriu", j.nome)); }
            diz(format!("O desinstalador de {} abriu: siga por ele", j.nome));
            saiu_pela_loja(esperar(900, || !crate::lojas_pc::tem_desinstalador(chave)))
        }
        Como::Epic => {
            crate::launch::hand_to_system("com.epicgames.launcher://store/library");
            diz(format!("Na Epic, abra os três pontos de {} e escolha Desinstalar", j.nome));
            saiu_pela_loja(esperar(900, || !crate::lojas_pc::jogos().iter().any(|g| j.alvos.contains(&g.target))))
        }
        Como::Windows(pacote) => {
            diz(format!("O Windows está desinstalando {}…", j.nome));
            // O nome vai pelo ambiente, e não na linha do comando.
            let saida = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop'; Remove-AppxPackage -Package $env:MATRIX_PACOTE"])
                .env("MATRIX_PACOTE", pacote).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).output();
            if saida.is_ok_and(|s| s.status.success()) { saiu_pela_loja(true) } else { nao(format!("O Windows não desinstalou {}. Feche o jogo e tente de novo.", j.nome)) }
        }
        Como::Nao(motivo) => nao(format!("{}: {motivo}", j.nome)),
    }
}

fn esperar(segundos: u64, pronto: impl Fn() -> bool) -> bool {
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(segundos);
    loop {
        if pronto() { return true; }
        if std::time::Instant::now() >= fim { return false; }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// Pede ao cliente da Steam, sem abrir janela. `false`: ela não aceitou (ou está fechada).
fn pela_steam(appid: u32) -> bool {
    let (Some(steam), Ok(exe)) = (crate::installed::steam_root(), std::env::current_exe()) else { return false };
    let Some(aux) = ["steam_achievements.exe", "media/steam_achievements.exe"].map(|n| exe.with_file_name(n)).into_iter().find(|p| p.is_file()) else { return false };
    let saida = std::process::Command::new(aux).arg(steam).args([&appid.to_string(), "uninstall"])
        .creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    let Ok(saida) = saida else { return false };
    let texto = String::from_utf8_lossy(&saida.stdout).into_owned();
    texto.lines().last().and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()).is_some_and(|v| v["status"] == "app" && v["result"] == 0)
}

/// O programa e os parâmetros de um comando de desinstalar do registro.
fn partir(comando: &str) -> Option<(String, String)> {
    let c = comando.trim();
    if let Some(resto) = c.strip_prefix('"') {
        let (exe, p) = resto.split_once('"')?;
        return Some((exe.into(), p.trim().into()));
    }
    let fim = c.to_ascii_lowercase().find(".exe")? + 4;
    let (exe, p) = (c.get(..fim)?, c.get(fim..)?.trim());
    // O instalador do Windows registra "/I", que abre a escolha entre reparar e remover.
    let p = if exe.to_ascii_lowercase().ends_with("msiexec.exe") { p.replace("/I{", "/X{").replace("/i{", "/X{") } else { p.to_string() };
    Some((exe.into(), p))
}

fn rodar(comando: &str) -> bool {
    use windows::{core::HSTRING, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};
    let Some((exe, parametros)) = partir(comando) else { return false };
    crate::foco_trava::liberar();
    let pasta = Path::new(&exe).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // Pelo Shell: um desinstalador costuma pedir administrador, e o Windows pergunta.
    unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(exe), &HSTRING::from(parametros), &HSTRING::from(pasta), SW_SHOWNORMAL).0 as isize > 32 }
}

/* ---------------- Na biblioteca ---------------- */

/// A biblioteca sem o que saiu do disco: o jogo que tem opção de download volta a oferecê-la, e o
/// resto sai da grade. `do_catalogo`: o endereço do jogo com este título nas fontes, se há.
pub fn tirar_da_biblioteca(lib: &crate::library::Library, alvos: &[String], do_catalogo: impl Fn(&str) -> Option<String>) -> crate::library::Library {
    use crate::library::{Library, Source, SEM_DOWNLOAD};
    let mut nova = Library::default();
    for i in 0..lib.len() {
        let saiu = !lib.target(i).is_empty() && alvos.iter().any(|a| a.eq_ignore_ascii_case(lib.target(i)));
        if !saiu { lib.copy_entry(i, &mut nova); continue; }
        if lib.source[i] != Source::Local { continue; }
        // Já há um cartão do catálogo com o nome dele: este só sai.
        if (0..lib.len()).any(|k| lib.source[k] == Source::Catalogue && lib.title(k).eq_ignore_ascii_case(lib.title(i))) { continue; }
        if let Some(uri) = do_catalogo(lib.title(i)) {
            let n = nova.len();
            lib.copy_entry(i, &mut nova);
            nova.source[n] = Source::Catalogue;
            nova.baixando[n] = SEM_DOWNLOAD;
            nova.set_target(n, &uri);
        }
    }
    nova
}

/* ---------------- Na tela ---------------- */

/// A linha da página.
pub fn linha(j: &Jogo) -> crate::system_panel::Row {
    let saindo = saindo(|s| s.contains(&j.chave()));
    crate::system_panel::Row {
        key: j.chave(),
        label: j.nome.clone(),
        detail: if saindo { format!("Apagando… · {}", j.origem) } else { j.detalhe() },
        enabled: !saindo && !matches!(j.como, Como::Nao(_)),
        action: crate::system_panel::Action::Apagar(Box::new(j.clone())),
    }
}

/// O número desta linha, para a capa dela (ver `capas_da_fila`).
pub fn id_da_linha(chave: &str) -> u64 { chave.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }

/// O que uma linha da página mostra além do nome.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peso<'a> {
    pub jogo: Option<&'a Jogo>,
    /// 0 a 1: numa unidade, o quanto está cheia; num jogo, o peso dele perto do maior.
    pub parte: f32,
}

pub fn peso<'a>(s: &'a crate::system_panel::Snapshot, i: usize) -> Peso<'a> {
    if let Some(&(livre, total)) = s.discos.get(i) { return Peso { jogo: None, parte: if total > 0 { 1.0 - livre as f32 / total as f32 } else { 0.0 } }; }
    let do_jogo = |r: &'a crate::system_panel::Row| match &r.action { crate::system_panel::Action::Apagar(j) => Some(&**j), _ => None };
    let Some(jogo) = s.rows.get(i).and_then(do_jogo) else { return Peso::default() };
    // Do maior para o menor: o primeiro já medido é a barra cheia.
    let maior = s.rows.iter().skip(s.discos.len()).filter_map(do_jogo).filter(|j| !j.de_outro_pc() || jogo.de_outro_pc()).filter_map(|j| j.tamanho).max().unwrap_or(0);
    Peso { jogo: Some(jogo), parte: if maior > 0 { jogo.tamanho.unwrap_or(0) as f32 / maior as f32 } else { 0.0 } }
}

/// As linhas dos jogos como a procura de capas as entende: o cartão da biblioteca pelo alvo ou
/// pelo nome.
pub fn para_as_capas(s: &crate::system_panel::Snapshot) -> Vec<(crate::layout::DownloadRow, String)> {
    s.rows.iter().filter_map(|r| {
        let crate::system_panel::Action::Apagar(j) = &r.action else { return None };
        Some((crate::layout::DownloadRow { id: id_da_linha(&r.key), titulo: j.nome.clone(), alvo: j.alvos.first().cloned().unwrap_or_default(), ..Default::default() }, j.capa.clone()))
    }).collect()
}

/// "14 jogos · 812,4 GB", e à parte os que estão em outro PC: não são espaço deste.
pub fn resumo(v: &[Jogo]) -> String {
    let (la, v): (Vec<&Jogo>, Vec<&Jogo>) = v.iter().partition(|j| j.de_outro_pc());
    let fora = if la.is_empty() { String::new() } else { format!(" · mais {} em outro PC", la.len()) };
    let total = crate::queue::tamanho(v.iter().filter_map(|j| j.tamanho).sum());
    let mais = if v.iter().any(|j| j.tamanho.is_none()) { " · medindo os outros…" } else { "" };
    match v.len() { 0 => format!("Nenhum jogo instalado{fora}"), 1 => format!("1 jogo · {total}{mais}{fora}"), n => format!("{n} jogos · {total}{mais}{fora}") }
}

/// Só nas capturas e nos testes da tela: nenhum deles existe.
pub fn de_exemplo() -> Vec<Jogo> {
    let capa = |nome: &str| match nome {
        "Grand Theft Auto VI" => crate::conquistas_gta6::CAPA.into(),
        "Forza Horizon 5" => crate::steam::cover_url(1551360),
        "Cyberpunk 2077" => crate::steam::cover_url(1091500),
        "Hades II" => crate::steam::cover_url(1145350),
        _ => String::new(),
    };
    let j = |nome: &str, origem: &str, onde: &str, como: Como, gb: f64| Jogo {
        capa: capa(nome),
        nome: nome.into(), alvos: Vec::new(), onde: onde.into(), origem: origem.into(), como,
        tamanho: (gb > 0.0).then_some((gb * (1u64 << 30) as f64) as u64), uri: String::new(),
    };
    let mae = || PathBuf::from(r"Z:\MatrixGames");
    vec![
        j("Grand Theft Auto VI", "VODKA", r"Z:\Jogos\GTA VI", Como::Pasta(r"Z:\Jogos".into()), 186.4),
        j("Forza Horizon 5", "Loja do Windows", r"Z:\XboxGames\Forza Horizon 5", Como::Windows("Exemplo".into()), 142.8),
        j("Cyberpunk 2077", "Steam", r"Z:\SteamLibrary\steamapps\common\Cyberpunk 2077", Como::Steam(0, r"Z:\nada.acf".into()), 92.1),
        j("Hades II", "Baixado pelo Matrix", r"Z:\MatrixGames\Hades II", Como::Pasta(mae()), 11.6),
        j("Dragon Ball Z: Budokai HD Collection", "PlayStation 3", r"Z:\MatrixGames\Dragon Ball Z", Como::Pasta(mae()), 7.9),
        j("Zelda: Ocarina of Time", "Recompilação", r"Z:\MatrixGames\Recomp\Ocarina", Como::Recomp(mae(), "exemplo".into()), 0.4),
        j("Um jogo sendo instalado", "Baixado pelo Matrix", r"Z:\MatrixGames\Um jogo", Como::Nao("Instalando agora".into()), 0.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installed::Store;

    struct Casa(PathBuf);
    impl Casa {
        fn nova(nome: &str) -> Self {
            let d = std::env::temp_dir().join(format!("matrix-disco-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("Jogos")).unwrap();
            Casa(d)
        }
        fn raiz(&self) -> PathBuf { self.0.join("Jogos") }
        fn por(&self, caminho: &str, corpo: &[u8]) -> PathBuf {
            let p = self.0.join(caminho);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, corpo).unwrap();
            p
        }
        /// Um jogo baixado: o executável de `n` bytes e o marcador.
        fn jogo(&self, nome: &str, n: usize) -> PathBuf {
            let exe = self.por(&format!("Jogos\\{nome}\\bin\\jogo.exe"), &vec![7; n]);
            self.por(&format!("Jogos\\{nome}\\{MARCADOR}"), format!("titulo={nome}\nalvo={}\nestado=jogavel\n", exe.display()).as_bytes());
            exe
        }
        fn rom(&self, caminho: &str, corpo: &[u8]) -> (Game, PathBuf, &'static str) {
            let p = self.por(caminho, corpo);
            (Game { name: p.file_stem().unwrap().to_string_lossy().into(), target: format!("vitrine-emu:{}", p.display()), store: Store::Classics, ..Default::default() }, p, "PlayStation")
        }
        fn lista(&self) -> Vec<Jogo> { montar(&Fontes { raizes: vec![self.raiz()], ..Default::default() }) }
        fn tira(&self, j: &Jogo) -> Fim { tirar_agora(j, &|_| {}, &self.0.join("saves")) }
        fn atalho(&self, de: &Path, para: &Path) {
            let s = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(de).arg(para).output().unwrap();
            assert!(s.status.success());
        }
    }
    impl Drop for Casa { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    fn acha<'a>(v: &'a [Jogo], nome: &str) -> &'a Jogo { v.iter().find(|j| j.nome == nome).unwrap_or_else(|| panic!("{nome} fora de {v:#?}")) }

    #[test]
    fn a_lista_tem_o_que_foi_baixado_do_maior_para_o_menor() {
        let c = Casa::nova("lista");
        c.jogo("Pequeno", 5_000);
        c.jogo("Grande", 900_000);
        // Uma pasta qualquer, sem o marcador, não é jogo do Matrix.
        c.por("Jogos\\Fotos\\praia.jpg", b"x");
        let mut v = c.lista();
        assert!(!medir_todos(&mut v, &|| false) && v.iter().all(|j| j.tamanho.is_none()));
        assert!(medir_todos(&mut v, &|| true));
        ordenar(&mut v);
        assert_eq!(v.iter().map(|j| j.nome.as_str()).collect::<Vec<_>>(), ["Grande", "Pequeno"]);
        assert!(v[0].tamanho.unwrap() >= 900_000 && v[0].detalhe().contains("Baixado pelo Matrix"));
    }

    #[test]
    fn a_barra_do_jogo_e_perto_do_maior_e_a_da_unidade_e_o_que_esta_cheio() {
        let s = crate::system_panel::Snapshot { rows: vec![linha(&de_exemplo()[0]); 2].into_iter().chain(de_exemplo().iter().map(linha)).collect(), discos: vec![(25, 100), (0, 0)], ..Default::default() };
        assert_eq!((peso(&s, 0).parte, peso(&s, 1).parte), (0.75, 0.0));
        assert!(peso(&s, 0).jogo.is_none());
        assert_eq!(peso(&s, 2).parte, 1.0);
        let p: Vec<f32> = (2..s.rows.len()).map(|i| peso(&s, i).parte).collect();
        assert!(p.windows(2).all(|p| p[0] >= p[1]) && p.last() == Some(&0.0), "{p:?}");
        assert_eq!(peso(&s, 99), Peso::default());
    }

    #[test]
    fn apagar_tira_a_pasta_do_jogo_e_so_ela() {
        let c = Casa::nova("apagar");
        c.jogo("Sai", 10);
        c.jogo("Fica", 10);
        let v = c.lista();
        let fim = c.tira(acha(&v, "Sai"));
        assert!(fim.saiu, "{fim:?}");
        assert!(c.raiz().join("Fica\\bin\\jogo.exe").is_file());
        assert_eq!(std::fs::read_dir(c.raiz()).unwrap().count(), 1, "sobrou resto da remoção");
        assert!(!c.0.join("saves").exists());
        // Outra vez: a pasta não está mais lá, e nada acontece.
        assert!(!c.tira(acha(&v, "Sai")).saiu);
    }

    #[test]
    fn com_o_jogo_aberto_nada_e_apagado() {
        use std::os::windows::fs::OpenOptionsExt;
        let c = Casa::nova("aberto");
        let exe = c.jogo("Aberto", 10);
        c.por("Jogos\\Aberto\\dados.pak", b"dados");
        c.por("Jogos\\Aberto\\saves\\1.sav", b"progresso");
        let v = c.lista();
        let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        let fim = c.tira(&v[0]);
        assert!(!fim.saiu && fim.recado.contains("Feche o jogo"), "{fim:?}");
        assert!(exe.is_file() && c.raiz().join("Aberto\\dados.pak").is_file());
        assert!(!c.0.join("saves\\Aberto").exists(), "a cópia dos saves ficou sem motivo");
        drop(preso);
        assert!(c.tira(&v[0]).saiu && !c.raiz().join("Aberto").exists());
    }

    #[test]
    fn os_saves_de_dentro_da_pasta_ficam() {
        let c = Casa::nova("saves");
        c.jogo("Com Save", 10);
        c.por("Jogos\\Com Save\\bin\\saves\\slot1\\a.dat", b"progresso");
        c.por("Jogos\\Com Save\\memoria.srm", b"cartucho");
        let fim = c.tira(&c.lista()[0]);
        assert!(fim.saiu && fim.recado.contains("saves guardados"), "{fim:?}");
        assert_eq!(std::fs::read(c.0.join("saves\\Com Save\\bin\\saves\\slot1\\a.dat")).unwrap(), b"progresso");
        assert_eq!(std::fs::read(c.0.join("saves\\Com Save\\memoria.srm")).unwrap(), b"cartucho");
    }

    #[test]
    fn as_travas_seguram_o_que_nao_e_a_pasta_de_um_jogo() {
        let c = Casa::nova("travas");
        c.jogo("Jogo", 10);
        let (raiz, fora) = (c.raiz(), c.0.join("Documentos"));
        c.por("Documentos\\carta.txt", b"x");
        assert!(recusa(&raiz.join("Jogo"), &raiz).is_none());
        for p in [raiz.clone(), fora.clone(), raiz.join("Jogo\\.."), raiz.join("Jogo\\..\\..\\Documentos"), raiz.join("Jogo\\bin"), raiz.join("Nada"), raiz.join("Jogo").join(MARCADOR)] {
            assert!(recusa(&p, &raiz).is_some(), "{p:?}");
        }
        assert!(recusa(Path::new(r"C:\"), Path::new(r"C:\")).is_some());
        for sistema in ["SystemRoot", "USERPROFILE", "ProgramFiles"] {
            let p = PathBuf::from(std::env::var_os(sistema).unwrap());
            assert!(recusa(&p, p.parent().unwrap()).is_some(), "{sistema}");
        }
        // Um atalho de pasta com cara de jogo: o que ele aponta não é tocado.
        c.atalho(&raiz.join("Atalho"), &fora);
        assert_eq!(recusa(&raiz.join("Atalho"), &raiz), Some("ela é um atalho para outro lugar"));
        // E um atalho dentro do jogo sai sem levar o que ele aponta.
        c.atalho(&raiz.join("Jogo\\link"), &fora);
        assert!(apagar_pasta(&raiz.join("Jogo"), &raiz).is_ok());
        assert!(!raiz.join("Jogo").exists() && fora.join("carta.txt").is_file());
        std::fs::remove_dir(raiz.join("Atalho")).unwrap();
    }

    #[test]
    fn o_jogo_de_outro_pc_aparece_e_nao_sai() {
        let c = Casa::nova("outro-pc");
        c.jogo("Daqui", 10);
        assert!(!em_outro_pc(&c.raiz().join("Daqui")) && !em_outro_pc(&c.0.join("nada\\ainda")));
        assert!(em_outro_pc(Path::new(r"\\192.0.2.1\jogos\Hades")) && em_outro_pc(Path::new(r"\\?\UNC\192.0.2.1\jogos\Hades")));
        let steam = |id: u32, nome: &str, pasta: &str| Game { name: nome.into(), target: format!("steam://rungameid/{id}"), app_id: id, install_dir: pasta.into(), ..Default::default() };
        let mut v = montar(&Fontes { raizes: vec![c.raiz()], steam: vec![steam(7, "Longe", r"\\192.0.2.1\s\common\Longe")], ..Default::default() });
        for j in &mut v { j.tamanho = Some(if j.nome == "Longe" { 9_000_000_000 } else { 1_000_000_000 }); }
        ordenar(&mut v);
        assert_eq!(v.iter().map(|j| j.nome.as_str()).collect::<Vec<_>>(), ["Daqui", "Longe"]);
        let l = acha(&v, "Longe");
        assert!(l.de_outro_pc() && !linha(l).enabled && !c.tira(l).saiu);
        // Mesmo com a lista antiga dizendo que sai.
        let velho = Jogo { como: Como::Steam(7, "x".into()), ..l.clone() };
        assert!(!c.tira(&velho).saiu);
        assert!(resumo(&v).starts_with("1 jogo · ") && resumo(&v).ends_with(" · mais 1 em outro PC"), "{}", resumo(&v));
    }

    #[test]
    fn uma_pasta_com_outro_jogo_dentro_nao_sai() {
        let c = Casa::nova("dentro");
        let exe = c.jogo("Pacote", 10);
        let outro = Game { name: "Outro".into(), target: "steam://rungameid/1".into(), app_id: 1, install_dir: exe.parent().unwrap().into(), ..Default::default() };
        let v = montar(&Fontes { raizes: vec![c.raiz()], steam: vec![outro], ..Default::default() });
        assert!(!c.tira(acha(&v, "Pacote")).saiu && exe.is_file(), "{v:#?}");
    }

    #[test]
    fn a_rom_sai_com_os_arquivos_dela_e_deixa_as_vizinhas() {
        let c = Casa::nova("roms");
        let cue = c.rom("ROMs\\Crash.cue", b"FILE \"Crash (1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\nFILE \"..\\Fora.bin\" BINARY\r\n");
        c.por("ROMs\\Crash (1).bin", b"faixa");
        let fora = c.por("Fora.bin", b"nao e dela");
        let outra = c.rom("ROMs\\Spyro.chd", b"outro");
        let ps3 = c.rom("ROMs\\Jogo PS3\\PS3_GAME\\USRDIR\\EBOOT.BIN", b"x");
        let v = montar(&Fontes { raizes: vec![c.raiz()], pastas_de_roms: vec![c.0.join("ROMs")], classicos: vec![cue.clone(), outra.clone(), ps3], ..Default::default() });
        assert_eq!(v.len(), 3);
        assert!(c.tira(acha(&v, "Crash")).saiu);
        assert!(!cue.1.exists() && !c.0.join("ROMs\\Crash (1).bin").exists());
        assert!(outra.1.is_file() && fora.is_file());
        let ps3 = acha(&v, "EBOOT");
        assert_eq!(ps3.onde, c.0.join("ROMs\\Jogo PS3"));
        assert!(c.tira(ps3).saiu && !ps3.onde.exists() && outra.1.is_file());
    }

    #[test]
    fn o_classico_baixado_e_uma_linha_com_o_nome_dele() {
        let c = Casa::nova("classico");
        let um = c.rom("Jogos\\God of War PSP\\god.iso", b"iso");
        c.por(&format!("Jogos\\God of War PSP\\{MARCADOR}"), b"titulo=God of War\nestado=classico\n");
        let (a, b) = (c.rom("Jogos\\Dois\\a.sfc", b"a"), c.rom("Jogos\\Dois\\b.sfc", b"b"));
        c.por(&format!("Jogos\\Dois\\{MARCADOR}"), b"titulo=Dois\nestado=classico\n");
        let v = montar(&Fontes { raizes: vec![c.raiz()], classicos: vec![um.clone(), a.clone(), b.clone()], ..Default::default() });
        assert_eq!(v.len(), 3, "{v:#?}");
        let gow = acha(&v, "God of War");
        assert_eq!((gow.origem.as_str(), gow.alvos[0].as_str()), ("PlayStation", um.0.target.as_str()));
        assert!(c.tira(gow).saiu && !c.raiz().join("God of War PSP").exists());
        // Duas na mesma pasta: sai uma, a outra fica.
        assert!(c.tira(acha(&v, "a")).saiu && !a.1.exists() && b.1.is_file());
    }

    #[test]
    fn o_que_esta_sendo_instalado_espera() {
        let c = Casa::nova("instalando");
        c.jogo("Repack", 10);
        c.por(&format!("Jogos\\Repack\\{}", crate::download::BILHETE), b"titulo=Repack");
        let v = c.lista();
        assert!(!linha(&v[0]).enabled && !c.tira(&v[0]).saiu && c.raiz().join("Repack").is_dir());
    }

    #[test]
    fn os_restos_de_uma_queda_saem_e_so_eles() {
        let c = Casa::nova("restos");
        c.por(&format!("Jogos\\{DE_SAIDA}0-Velho\\a.pak"), b"x");
        c.jogo("Fica", 10);
        limpar_restos(&[c.raiz()]);
        assert_eq!(std::fs::read_dir(c.raiz()).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>(), ["Fica"]);
    }

    #[test]
    fn o_comando_do_registro_vira_programa_e_parametros() {
        let p = |c: &str| partir(c).unwrap();
        assert_eq!(p(r#""C:\Jogos\GOG\unins000.exe" /x "#), (r"C:\Jogos\GOG\unins000.exe".into(), "/x".into()));
        assert_eq!(p(r"C:\Program Files (x86)\Ubisoft\Launcher.exe uplay://uninstall/1"), (r"C:\Program Files (x86)\Ubisoft\Launcher.exe".into(), "uplay://uninstall/1".into()));
        assert_eq!(p("MsiExec.exe /I{ABC}"), ("MsiExec.exe".into(), "/X{ABC}".into()));
        assert_eq!(partir("rundll32"), None);
    }

    #[test]
    fn o_nome_do_pacote_vem_da_configuracao() {
        assert_eq!(nome_na_configuracao(r#"<ShellVisuals DefaultDisplayName="Sea &amp; Thieves" />"#).as_deref(), Some("Sea & Thieves"));
        assert_eq!(nome_na_configuracao(r#"DefaultDisplayName="ms-resource:Nome""#), None);
    }

    #[test]
    fn o_cartao_volta_a_oferecer_o_download() {
        use crate::library::{Library, Source};
        let mut lib = Library::default();
        for (nome, fonte, alvo) in [("Hades", Source::Local, r"D:\Jogos\Hades\h.exe"), ("So Meu", Source::Local, r"D:\Jogos\Meu\m.exe"), ("Celeste", Source::Local, r"D:\Jogos\Celeste\c.exe"), ("Portal", Source::Steam, "steam://rungameid/400")] {
            let i = lib.push(nome, fonte, 0, 0);
            lib.set_target(i, alvo);
        }
        let alvos = [r"d:\jogos\hades\H.EXE".to_string(), r"D:\Jogos\Meu\m.exe".into(), "steam://rungameid/400".into()];
        let nova = tirar_da_biblioteca(&lib, &alvos, |t| (t == "Hades").then(|| "magnet:hades".into()));
        let tem: Vec<_> = (0..nova.len()).map(|i| (nova.title(i), nova.source[i] == Source::Catalogue, nova.target(i))).collect();
        assert_eq!(tem, [("Hades", true, "magnet:hades"), ("Celeste", false, r"D:\Jogos\Celeste\c.exe")]);
    }

    /// Só lê: imprime a lista deste PC, com o tamanho e como cada um sairia.
    #[test]
    #[ignore = "lê os jogos deste PC"]
    fn os_jogos_deste_pc() {
        let t = std::time::Instant::now();
        let mut v = montar(&fontes());
        println!("lista em {:?}", t.elapsed());
        medir_todos(&mut v, &|| true);
        println!("medidos em {:?}", t.elapsed());
        ordenar(&mut v);
        for j in &v {
            let como = match &j.como {
                Como::Pasta(m) | Como::Recomp(m, _) => format!("pasta, trava {:?}", recusa(&j.onde, m)),
                Como::Arquivos(a) => format!("{} arquivos", a.len()),
                outro => format!("{outro:?}"),
            };
            println!("{} | {} | {como}", j.nome, j.detalhe());
        }
        println!("{}", resumo(&v));
    }
}
