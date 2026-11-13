//! Atalhos dos jogos instalados: na biblioteca da Steam (com capa, capa deitada, arte de
//! fundo, logo e ícone) e na área de trabalho.
//!
//! QUAIS JOGOS: os que abrem por um executável no disco (baixados pelo Tungsten, repacks,
//! jogos achados nas pastas). Os da própria Steam já estão nela; os da conta Xbox só abrem
//! pela ponte do Tungsten, e um atalho direto não os abriria.
//!
//! UMA VEZ POR JOGO: o que já foi criado fica anotado (`atalhos.txt`, ao lado das
//! preferências). Se a pessoa apagar o atalho, ele não volta.
//!
//! A STEAM LÊ `userdata/<conta>/config/shortcuts.vdf` AO ABRIR e o regrava por cima
//! enquanto está aberta, então ele é editado com ela fechada: se estiver aberta e nenhum
//! jogo estiver rodando, ela é fechada do jeito normal (`-shutdown`), o arquivo é gravado e
//! ela volta em segundo plano (`-silent`), como o Tungsten já faz com o overlay. Com um
//! jogo aberto, espera.
//!
//! AS ARTES vêm da loja da Steam quando o jogo tem número lá (o mesmo de `steam_appid.txt`
//! ou da capa do catálogo): `library_600x900` (em pé), `header` (deitada), `library_hero`
//! (fundo), `logo.png` e o ícone da comunidade. Sem número, só a capa que o Tungsten usa.
//! Atalho de jogo de fora da Steam não tem campo de descrição: a Steam não mostra texto.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Um jogo que ganha atalho.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Jogo {
    pub nome: String,
    pub exe: PathBuf,
    /// O número do jogo na loja da Steam (0: não se sabe).
    pub appid: u32,
    /// A capa que o Tungsten usa, quando é um endereço (`https://…`).
    pub capa: String,
}

/* ------------------------------ shortcuts.vdf ------------------------------ */

/// Um valor do VDF binário da Steam: mapa (0), texto (1), inteiro de 32 bits (2) ou um
/// tipo que não interessa, guardado como veio (bytes, para regravar igual).
#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Mapa(Vec<(String, Valor)>),
    Texto(String),
    Int(u32),
    Bruto(u8, Vec<u8>),
}

fn ler_texto(d: &mut &[u8]) -> Option<String> {
    let fim = d.iter().position(|&b| b == 0)?;
    let t = String::from_utf8_lossy(&d[..fim]).into_owned();
    *d = &d[fim + 1..];
    Some(t)
}

fn ler_mapa(d: &mut &[u8], fundo: usize) -> Option<Vec<(String, Valor)>> {
    if fundo > 32 { return None; }
    let mut saida = Vec::new();
    loop {
        let (&tipo, resto) = d.split_first()?;
        *d = resto;
        if tipo == 8 { return Some(saida); }
        let chave = ler_texto(d)?;
        let valor = match tipo {
            0 => Valor::Mapa(ler_mapa(d, fundo + 1)?),
            1 => Valor::Texto(ler_texto(d)?),
            2 => { let v = u32::from_le_bytes(d.get(..4)?.try_into().ok()?); *d = &d[4..]; Valor::Int(v) }
            3 | 4 | 6 => { let v = d.get(..4)?.to_vec(); *d = &d[4..]; Valor::Bruto(tipo, v) }
            7 => { let v = d.get(..8)?.to_vec(); *d = &d[8..]; Valor::Bruto(tipo, v) }
            _ => return None,
        };
        saida.push((chave, valor));
    }
}

/// O arquivo inteiro: um mapa raiz (`shortcuts`). `None` se não for o formato esperado.
pub fn ler_vdf(bytes: &[u8]) -> Option<Vec<(String, Valor)>> {
    let mut d = bytes;
    let raiz = ler_mapa(&mut d, 0)?;
    Some(raiz)
}

fn gravar_mapa(saida: &mut Vec<u8>, mapa: &[(String, Valor)]) {
    for (chave, valor) in mapa {
        let tipo = match valor { Valor::Mapa(_) => 0, Valor::Texto(_) => 1, Valor::Int(_) => 2, Valor::Bruto(t, _) => *t };
        saida.push(tipo);
        saida.extend_from_slice(chave.as_bytes());
        saida.push(0);
        match valor {
            Valor::Mapa(m) => gravar_mapa(saida, m),
            Valor::Texto(t) => { saida.extend_from_slice(t.as_bytes()); saida.push(0); }
            Valor::Int(v) => saida.extend_from_slice(&v.to_le_bytes()),
            Valor::Bruto(_, b) => saida.extend_from_slice(b),
        }
    }
    saida.push(8);
}

pub fn gravar_vdf(raiz: &[(String, Valor)]) -> Vec<u8> {
    let mut saida = Vec::new();
    gravar_mapa(&mut saida, raiz);
    saida
}

/// CRC-32 (IEEE), o que a Steam usa no número dos atalhos.
fn crc32(dados: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in dados {
        crc ^= b as u32;
        for _ in 0..8 { crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 }; }
    }
    !crc
}

fn entre_aspas(p: &Path) -> String {
    format!("\"{}\"", p.display())
}

/// O número do atalho, do jeito que a Steam calcula: CRC-32 do executável (entre aspas)
/// mais o nome, com o bit de cima ligado. As artes da pasta `grid` levam este número.
pub fn numero_do_atalho(exe: &Path, nome: &str) -> u32 {
    crc32(format!("{}{nome}", entre_aspas(exe)).as_bytes()) | 0x8000_0000
}

fn texto(v: &str) -> Valor { Valor::Texto(v.to_string()) }

/// A entrada de um atalho, com os campos que o cliente grava.
fn entrada(j: &Jogo, numero: u32, icone: &str) -> Valor {
    let pasta = j.exe.parent().map(|p| format!("\"{}\\\"", p.display())).unwrap_or_default();
    Valor::Mapa(vec![
        ("appid".into(), Valor::Int(numero)),
        ("AppName".into(), texto(&j.nome)),
        ("Exe".into(), texto(&entre_aspas(&j.exe))),
        ("StartDir".into(), texto(&pasta)),
        ("icon".into(), texto(icone)),
        ("ShortcutPath".into(), texto("")),
        ("LaunchOptions".into(), texto("")),
        ("IsHidden".into(), Valor::Int(0)),
        ("AllowDesktopConfig".into(), Valor::Int(1)),
        ("AllowOverlay".into(), Valor::Int(1)),
        ("OpenVR".into(), Valor::Int(0)),
        ("Devkit".into(), Valor::Int(0)),
        ("DevkitGameID".into(), texto("")),
        ("DevkitOverrideAppID".into(), Valor::Int(0)),
        ("LastPlayTime".into(), Valor::Int(0)),
        ("FlatpakAppID".into(), texto("")),
        ("tags".into(), Valor::Mapa(vec![("0".into(), texto("Tungsten"))])),
    ])
}

/// Põe os jogos no `shortcuts.vdf` (os que já estão, pelo executável, ficam como estão).
/// Devolve os que entraram.
pub fn acrescentar(raiz: &mut Vec<(String, Valor)>, jogos: &[(Jogo, u32, String)]) -> Vec<u32> {
    if !raiz.iter().any(|(k, _)| k.eq_ignore_ascii_case("shortcuts")) {
        raiz.push(("shortcuts".into(), Valor::Mapa(Vec::new())));
    }
    let Some((_, Valor::Mapa(lista))) = raiz.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("shortcuts")) else { return Vec::new() };
    let exe_de = |v: &Valor| match v {
        Valor::Mapa(m) => m.iter().find(|(k, _)| k.eq_ignore_ascii_case("exe")).and_then(|(_, v)| if let Valor::Texto(t) = v { Some(t.trim_matches('"').to_ascii_lowercase()) } else { None }),
        _ => None,
    };
    let ja: HashSet<String> = lista.iter().filter_map(|(_, v)| exe_de(v)).collect();
    let mut proximo = lista.iter().filter_map(|(k, _)| k.parse::<usize>().ok()).max().map_or(0, |n| n + 1);
    let mut entraram = Vec::new();
    for (j, numero, icone) in jogos {
        if ja.contains(&j.exe.display().to_string().to_ascii_lowercase()) { continue; }
        lista.push((proximo.to_string(), entrada(j, *numero, icone)));
        proximo += 1;
        entraram.push(*numero);
    }
    entraram
}

/* ------------------------------ artes ------------------------------ */

/// As artes de um jogo, já baixadas: em pé, deitada, fundo, logo e ícone.
#[derive(Default)]
struct Artes { em_pe: Option<Vec<u8>>, deitada: Option<Vec<u8>>, fundo: Option<Vec<u8>>, logo: Option<Vec<u8>>, icone: Option<Vec<u8>> }

async fn baixar(cliente: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let r = cliente.get(url).send().await.ok()?;
    if !r.status().is_success() { return None; }
    let b = r.bytes().await.ok()?;
    (b.len() > 512).then(|| b.to_vec())
}

async fn artes(cliente: &reqwest::Client, j: &Jogo) -> Artes {
    let mut a = Artes::default();
    if j.appid != 0 {
        const BASE: &str = "https://shared.cloudflare.steamstatic.com/store_item_assets/";
        let pedido = serde_json::json!({ "ids": [{ "appid": j.appid }], "context": { "language": "brazilian", "country_code": "BR" }, "data_request": { "include_assets": true } });
        let assets = async {
            let r = cliente.get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/").query(&[("input_json", pedido.to_string())]).send().await.ok()?;
            let v: serde_json::Value = r.json().await.ok()?;
            Some(v["response"]["store_items"][0]["assets"].clone())
        }.await.unwrap_or_default();
        let formato = assets["asset_url_format"].as_str().map(|f| f.split('?').next().unwrap_or(f).to_string())
            .unwrap_or_else(|| format!("steam/apps/{}/${{FILENAME}}", j.appid));
        let url = |arquivo: &str| format!("{BASE}{}", formato.replace("${FILENAME}", arquivo));
        let escolha = |chaves: &[&str]| chaves.iter().find_map(|k| assets[*k].as_str().map(|s| s.to_string()));
        if let Some(f) = escolha(&["library_capsule_2x", "library_capsule"]) { a.em_pe = baixar(cliente, &url(&f)).await; }
        if let Some(f) = escolha(&["header"]) { a.deitada = baixar(cliente, &url(&f)).await; }
        if let Some(f) = escolha(&["library_hero_2x", "library_hero"]) { a.fundo = baixar(cliente, &url(&f)).await; }
        a.logo = baixar(cliente, &url("logo.png")).await;
        if a.logo.is_none() {
            a.logo = baixar(cliente, &format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{}/logo.png", j.appid)).await;
        }
        if let Some(h) = assets["community_icon"].as_str().filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
            a.icone = baixar(cliente, &format!("https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{}/{h}.jpg", j.appid)).await;
        }
    }
    if a.em_pe.is_none() && j.capa.starts_with("https://") {
        a.em_pe = baixar(cliente, &j.capa).await;
    }
    a
}

/// A extensão certa para os bytes (a Steam lê pela extensão).
fn extensao(b: &[u8]) -> &'static str {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else { "jpg" }
}

/// Grava as artes na pasta `grid` da conta. Devolve o caminho do ícone, se houver.
fn gravar_artes(grid: &Path, numero: u32, a: &Artes) -> Option<String> {
    let _ = std::fs::create_dir_all(grid);
    let gravar = |nome: String, b: &Option<Vec<u8>>| -> Option<PathBuf> {
        let b = b.as_ref()?;
        let p = grid.join(format!("{nome}.{}", extensao(b)));
        std::fs::write(&p, b).ok().map(|_| p)
    };
    gravar(format!("{numero}p"), &a.em_pe);
    gravar(format!("{numero}"), &a.deitada);
    gravar(format!("{numero}_hero"), &a.fundo);
    gravar(format!("{numero}_logo"), &a.logo);
    gravar(format!("{numero}_icon"), &a.icone).map(|p| p.display().to_string())
}

/* ------------------------------ área de trabalho ------------------------------ */

fn limpo_para_arquivo(nome: &str) -> String {
    let n: String = nome.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = n.trim_end_matches('.').to_string();
    if n.is_empty() { "Jogo".into() } else { n }
}

fn area_de_trabalho() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// O `.lnk` do jogo na área de trabalho (não sobrescreve um que já exista com o nome).
fn atalho_na_area(j: &Jogo) -> Result<(), String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let area = area_de_trabalho().ok_or("não achei a área de trabalho")?;
    let arquivo = area.join(format!("{}.lnk", limpo_para_arquivo(&j.nome)));
    if arquivo.exists() { return Ok(()); }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(&HSTRING::from(j.exe.as_os_str())).map_err(|e| e.to_string())?;
        if let Some(pasta) = j.exe.parent() { let _ = link.SetWorkingDirectory(&HSTRING::from(pasta.as_os_str())); }
        let _ = link.SetIconLocation(&HSTRING::from(j.exe.as_os_str()), 0);
        let _ = link.SetDescription(&HSTRING::from(format!("{} (Tungsten)", j.nome)));
        let arquivo_com: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        arquivo_com.Save(&HSTRING::from(arquivo.as_os_str()), true).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/* ------------------------------ o que já foi feito ------------------------------ */

fn anotacoes() -> PathBuf {
    crate::settings::path().with_file_name("atalhos.txt")
}

/// `steam|<exe>` e `area|<exe>`, em minúsculas.
fn ler_anotacoes() -> HashSet<String> {
    std::fs::read_to_string(anotacoes()).map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()).unwrap_or_default()
}

fn anotar(novas: &[String]) {
    if novas.is_empty() { return; }
    use std::io::Write;
    let p = anotacoes();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let novo = !p.exists();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        if novo { let _ = writeln!(f, "# Atalhos que o Tungsten já criou (steam|exe, area|exe). Apagar uma linha cria de novo."); }
        for n in novas { let _ = writeln!(f, "{n}"); }
    }
}

fn chave(onde: &str, j: &Jogo) -> String {
    format!("{onde}|{}", j.exe.display().to_string().to_ascii_lowercase())
}

/* ------------------------------ o serviço ------------------------------ */

/// As contas da Steam neste PC (`userdata/<número>/config`).
fn contas(raiz: &Path) -> Vec<PathBuf> {
    let Ok(d) = std::fs::read_dir(raiz.join("userdata")) else { return Vec::new() };
    d.flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.parse::<u64>().is_ok_and(|v| v != 0)))
        .map(|e| e.path().join("config"))
        .filter(|p| p.is_dir())
        .collect()
}

pub struct Servico {
    tx: mpsc::Sender<(Vec<Jogo>, bool)>,
    /// O que aconteceu por último, para a linha de estado.
    pub aviso: Arc<Mutex<Option<String>>>,
}

impl Servico {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<(Vec<Jogo>, bool)>();
        let aviso = Arc::new(Mutex::new(None));
        let saida = aviso.clone();
        let _ = std::thread::Builder::new().name("vitrine-atalhos".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            let cliente = reqwest::Client::builder().timeout(Duration::from_secs(30)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().ok();
            let mut ultimo: Option<(Vec<Jogo>, bool)> = None;
            loop {
                // O pedido mais novo vale; sem pedido novo, tenta de novo o que ficou (a Steam
                // estava aberta com um jogo rodando).
                match rx.recv_timeout(Duration::from_secs(60)) {
                    Ok(p) => { ultimo = Some(p); while let Ok(p) = rx.try_recv() { ultimo = Some(p); } }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                let Some((jogos, em_jogo)) = ultimo.clone() else { continue };
                if let Some(frase) = rt.block_on(rodada(cliente.as_ref(), &jogos, em_jogo)) {
                    *saida.lock().unwrap_or_else(|e| e.into_inner()) = Some(frase);
                    crate::wake::notify();
                }
            }
        });
        Self { tx, aviso }
    }

    /// Os jogos instalados agora e se há um jogo aberto (com jogo aberto a Steam não é fechada).
    pub fn conferir(&self, jogos: Vec<Jogo>, em_jogo: bool) {
        let _ = self.tx.send((jogos, em_jogo));
    }
}

/// Uma rodada: cria o que falta. Devolve uma frase quando algo foi criado.
async fn rodada(cliente: Option<&reqwest::Client>, jogos: &[Jogo], em_jogo: bool) -> Option<String> {
    let feitas = ler_anotacoes();
    let mut novas = Vec::new();
    // Área de trabalho: não depende da Steam.
    let mut na_area = 0;
    for j in jogos.iter().filter(|j| !feitas.contains(&chave("area", j))) {
        if atalho_na_area(j).is_ok() { na_area += 1; novas.push(chave("area", j)); }
    }
    let faltam: Vec<&Jogo> = jogos.iter().filter(|j| !feitas.contains(&chave("steam", j))).collect();
    let mut na_steam = 0;
    if let (false, Some(raiz), Some(cliente)) = (faltam.is_empty(), crate::installed::steam_root(), cliente) {
        let contas = contas(&raiz);
        if !contas.is_empty() {
            // As artes antes de mexer na Steam: ela fica fechada o mínimo possível.
            let mut prontos = Vec::new();
            for j in &faltam {
                let numero = numero_do_atalho(&j.exe, &j.nome);
                prontos.push(((*j).clone(), numero, artes(cliente, j).await));
            }
            let gravou = crate::steam_overlay::com_steam_fechada(!em_jogo, || {
                for conta in &contas {
                    let arquivo = conta.join("shortcuts.vdf");
                    let bytes = std::fs::read(&arquivo).unwrap_or_default();
                    let mut raiz_vdf = if bytes.is_empty() { Vec::new() } else {
                        match ler_vdf(&bytes) { Some(r) => r, None => continue }
                    };
                    let grid = conta.join("grid");
                    let lista: Vec<(Jogo, u32, String)> = prontos.iter().map(|(j, numero, a)| {
                        let icone = gravar_artes(&grid, *numero, a).unwrap_or_else(|| j.exe.display().to_string());
                        (j.clone(), *numero, icone)
                    }).collect();
                    if acrescentar(&mut raiz_vdf, &lista).is_empty() { continue; }
                    // Uma cópia do original, na primeira vez.
                    let copia = conta.join("shortcuts.vdf.antes-do-tungsten");
                    if arquivo.exists() && !copia.exists() { let _ = std::fs::copy(&arquivo, &copia); }
                    let temp = conta.join("shortcuts.vdf.tungsten");
                    if std::fs::write(&temp, gravar_vdf(&raiz_vdf)).and_then(|_| std::fs::rename(&temp, &arquivo)).is_err() { return false; }
                }
                true
            });
            if gravou == Some(true) {
                na_steam = prontos.len();
                novas.extend(prontos.iter().map(|(j, _, _)| chave("steam", j)));
            }
        }
    }
    anotar(&novas);
    match (na_steam, na_area) {
        (0, 0) => None,
        (s, a) => Some(format!("Atalhos criados: {s} na Steam, {a} na área de trabalho")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jogo(nome: &str, exe: &str) -> Jogo {
        Jogo { nome: nome.into(), exe: PathBuf::from(exe), appid: 0, capa: String::new() }
    }

    #[test]
    fn crc_e_numero_do_atalho() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926, "CRC-32 de referência");
        let n = numero_do_atalho(Path::new(r"D:\Jogos\Hades\Hades.exe"), "Hades");
        assert!(n & 0x8000_0000 != 0);
        assert_eq!(n, crc32(br#""D:\Jogos\Hades\Hades.exe"Hades"#) | 0x8000_0000);
    }

    #[test]
    fn vdf_ida_e_volta_mantendo_o_que_ja_existia() {
        // Um shortcuts.vdf com um atalho de outra pessoa e um campo de tipo desconhecido.
        let mut original = vec![("shortcuts".to_string(), Valor::Mapa(vec![
            ("0".into(), Valor::Mapa(vec![
                ("appid".into(), Valor::Int(0x8123_4567)),
                ("AppName".into(), texto("Emulador")),
                ("Exe".into(), texto("\"C:\\Emu\\emu.exe\"")),
                ("LastPlayTime".into(), Valor::Bruto(7, vec![1, 2, 3, 4, 5, 6, 7, 8])),
                ("tags".into(), Valor::Mapa(vec![])),
            ])),
        ]))];
        let bytes = gravar_vdf(&original);
        assert_eq!(ler_vdf(&bytes).as_ref(), Some(&original), "ler o que foi gravado dá o mesmo");
        let h = jogo("Hades", r"D:\Jogos\Hades\Hades.exe");
        let n = numero_do_atalho(&h.exe, &h.nome);
        let entraram = acrescentar(&mut original, &[(h.clone(), n, String::new()), (jogo("Emu", r"c:\emu\EMU.exe"), 1, String::new())]);
        assert_eq!(entraram, vec![n], "o executável que já estava (outra caixa) não entra de novo");
        let Valor::Mapa(lista) = &original[0].1 else { panic!() };
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[1].0, "1");
        let Valor::Mapa(e) = &lista[1].1 else { panic!() };
        assert!(e.contains(&("Exe".into(), texto("\"D:\\Jogos\\Hades\\Hades.exe\""))));
        assert!(e.contains(&("StartDir".into(), texto("\"D:\\Jogos\\Hades\\\""))));
        assert!(e.contains(&("appid".into(), Valor::Int(n))));
        // E o arquivo volta a ser lido.
        assert!(ler_vdf(&gravar_vdf(&original)).is_some());
    }

    #[test]
    fn vdf_vazio_ganha_a_raiz() {
        let mut raiz = Vec::new();
        let entraram = acrescentar(&mut raiz, &[(jogo("A", r"C:\a\a.exe"), 5, String::new())]);
        assert_eq!(entraram, vec![5]);
        assert_eq!(raiz[0].0, "shortcuts");
        assert_eq!(&gravar_vdf(&raiz)[..11], b"\x00shortcuts\x00");
    }

    #[test]
    fn vdf_estragado_nao_e_lido() {
        assert!(ler_vdf(b"\x00shortcuts\x00\x00").is_none());
        assert!(ler_vdf(b"\x09lixo").is_none());
    }

    /// Os `shortcuts.vdf` de verdade desta máquina: ler e regravar dá os mesmos bytes. SÓ LÊ.
    #[test]
    #[ignore = "lê os arquivos da Steam desta máquina"]
    fn vdf_de_verdade_volta_igual() {
        let raiz = crate::installed::steam_root().expect("sem Steam");
        let mut vistos = 0;
        for conta in contas(&raiz) {
            let Ok(bytes) = std::fs::read(conta.join("shortcuts.vdf")) else { continue };
            let lido = ler_vdf(&bytes).expect("formato");
            assert_eq!(gravar_vdf(&lido), bytes, "{}", conta.display());
            let Some((_, Valor::Mapa(lista))) = lido.first() else { panic!() };
            println!("{}: {} atalhos, {} bytes", conta.display(), lista.len(), bytes.len());
            vistos += 1;
        }
        println!("contas com shortcuts.vdf: {vistos}");
    }

    #[test]
    fn nome_de_arquivo() {
        assert_eq!(limpo_para_arquivo("Hades: Edição *Especial*?"), "Hades Edição Especial");
        assert_eq!(limpo_para_arquivo("..."), "Jogo");
    }
}
