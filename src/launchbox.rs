//! Capas de quem a Steam não tem: a base pública do LaunchBox.
//!
//! POR QUE ELA: os jogos do catálogo que não casam com a Steam são, medido em
//! 2026-11-08, jogos de Nintendo, tirados da loja ou exclusivos de outra loja.
//! A base do LaunchBox é pública, não pede chave, tem a caixa de quase todos, e
//! é um dos endereços em que o Hydra também confia. Casando o nome exato, ela
//! cobriu 389 dos 833 sem capa.
//!
//! O CUSTO É UM DOWNLOAD GRANDE, UMA VEZ: o `Metadata.zip` tem ~110 MB (519 MB
//! de XML dentro). Ele só é baixado se houver jogo sem capa, vira um índice de
//! nome para arquivo de poucos MB e é apagado. Refaz a cada 30 dias.
//!
//! O ÍNDICE NÃO FICA NA MEMÓRIA: é lido quando o catálogo é montado e solto em
//! seguida. São centenas de milhares de nomes para usar algumas centenas.
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

const METADATA: &str = "https://gamesdb.launchbox-app.com/Metadata.zip";
const IMAGES: &str = "https://images.launchbox-app.com/";
const MAX_ZIP: u64 = 600 << 20;
/// Menos que isto e a base mudou de formato: o índice velho vale mais.
const MINIMO: usize = if cfg!(test) { 1 } else { 1000 };
const VALIDADE: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

pub fn index_path(root: &Path) -> PathBuf { root.join("launchbox-capas.tsv") }
/// O fundo ("Fanart - Background"), o logo ("Clear Logo") e o banner ("Steam Banner", senão
/// "Banner") de cada jogo: as artes dos atalhos na Steam (`atalhos.rs`).
pub fn artes_path(root: &Path) -> PathBuf { root.join("launchbox-artes.tsv") }
/// Só as caixas de Switch 2: o nome sozinho casa com o jogo antigo de mesmo nome.
pub fn switch2_path(root: &Path) -> PathBuf { root.join("launchbox-switch2.tsv") }

/// As caixas dos consoles, cada uma com o console dela (`plataforma \t nome \t arquivo`).
pub fn consoles_path(root: &Path) -> PathBuf { root.join("launchbox-consoles.tsv") }

/// Precisa (re)construir? Sem índice, com um de mais de 30 dias, ou de antes dos
/// índices das caixas de Switch 2 e dos consoles.
pub fn stale(root: &Path) -> bool {
    !switch2_path(root).is_file() || !consoles_path(root).is_file() || !artes_path(root).is_file() || !crate::launchbox_fichas::path(root).is_file()
        || std::fs::metadata(index_path(root)).and_then(|m| m.modified()).ok()
            .and_then(|t| t.elapsed().ok()).is_none_or(|age| age > VALIDADE)
}

fn ler_tsv(path: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| l.split_once('\t'))
        .filter(|(_, f)| arquivo_valido(f)).map(|(k, f)| (k.to_owned(), f.to_owned())).collect()
}

/// As caixas de Switch 2 do LaunchBox, pelo nome.
pub struct Switch2(HashMap<String, String>);
impl Switch2 {
    pub fn load(root: &Path) -> Self { Self(ler_tsv(&switch2_path(root))) }
    pub fn cover(&self, titulo: &str) -> Option<String> {
        crate::steam::candidatos(titulo).iter().map(|c| crate::steam::chave(c))
            .find_map(|k| self.0.get(&k)).map(|f| format!("{IMAGES}{f}"))
    }
}

/// As caixas de cada console, pelo nome do jogo NAQUELE console.
///
/// O ÍNDICE GERAL NÃO SERVE PARA ELES: prefere a caixa de PC e a de console atual, e o
/// "Sonic the Hedgehog" do Mega Drive vinha com a capa do de Xbox 360.
pub struct Consoles(HashMap<String, HashMap<String, String>>);
impl Consoles {
    pub fn load(root: &Path) -> Option<Self> {
        let texto = std::fs::read_to_string(consoles_path(root)).ok()?;
        let mut mapa: HashMap<String, HashMap<String, String>> = HashMap::new();
        for linha in texto.lines() {
            let mut p = linha.split('\t');
            let (Some(plataforma), Some(nome), Some(arquivo)) = (p.next(), p.next(), p.next()) else { continue };
            if !arquivo_valido(arquivo) { continue; }
            if !mapa.contains_key(plataforma) { mapa.insert(plataforma.to_owned(), HashMap::new()); }
            if let Some(m) = mapa.get_mut(plataforma) { m.insert(nome.to_owned(), arquivo.to_owned()); }
        }
        (!mapa.is_empty()).then_some(Self(mapa))
    }
    /// A caixa do jogo no console (código da fonte ou nome da Biblioteca). O console que
    /// roda o jogo do outro vale como segunda opção: o de Game Boy Color na caixa do Game
    /// Boy, o PS1 convertido para PSP.
    pub fn cover(&self, titulo: &str, console: &str) -> Option<String> {
        let plataforma = crate::launchbox_fichas::plataforma_do_codigo(console)?;
        let parente = match plataforma {
            "Nintendo Game Boy" => "Nintendo Game Boy Color",
            "Nintendo Game Boy Color" => "Nintendo Game Boy",
            "Nintendo Entertainment System" => "Nintendo Famicom Disk System",
            "Nintendo Famicom Disk System" => "Nintendo Entertainment System",
            "NEC TurboGrafx-16" => "NEC TurboGrafx-CD",
            "NEC TurboGrafx-CD" => "NEC TurboGrafx-16",
            "SNK Neo Geo Pocket" => "SNK Neo Geo Pocket Color",
            "SNK Neo Geo Pocket Color" => "SNK Neo Geo Pocket",
            "WonderSwan" => "WonderSwan Color",
            "WonderSwan Color" => "WonderSwan",
            _ => "",
        };
        let ordem = if console.trim().eq_ignore_ascii_case("psx_psp") { ["Sony Playstation", plataforma] } else { [plataforma, parente] };
        let mapas: Vec<_> = ordem.iter().filter_map(|p| self.0.get(*p)).collect();
        if mapas.is_empty() { return None; }
        let chaves: Vec<String> = crate::steam::candidatos_de_console(titulo).iter().map(|c| crate::steam::chave(c)).filter(|c| !c.is_empty()).collect();
        mapas.iter().find_map(|m| chaves.iter().find_map(|k| m.get(k))).map(|f| format!("{IMAGES}{f}"))
    }
}

/// O endereço da caixa de um título que a Steam não casou.
pub struct Index(HashMap<String, String>);
impl Index {
    pub fn load(root: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(index_path(root)).ok()?;
        let map: HashMap<String, String> = text.lines().filter_map(|l| l.split_once('\t'))
            .filter(|(_, f)| arquivo_valido(f)).map(|(k, f)| (k.to_owned(), f.to_owned())).collect();
        (!map.is_empty()).then_some(Self(map))
    }
    /// Um jogo de console que não tem caixa no console dele: a do mesmo nome noutro, sem
    /// cortar o subtítulo.
    pub fn cover_de_console(&self, titulo: &str) -> Option<String> {
        crate::steam::candidatos_de_console(titulo).iter().map(|c| crate::steam::chave(c))
            .find_map(|k| self.0.get(&k)).map(|f| format!("{IMAGES}{f}"))
    }
    /// Da forma mais fiel para a mais curta, como o casamento com a Steam.
    pub fn cover(&self, titulo: &str) -> Option<String> {
        crate::steam::candidatos(titulo).iter().map(|c| crate::steam::chave(c))
            .find_map(|k| self.0.get(&k)).map(|f| format!("{IMAGES}{f}"))
    }
}

/// O fundo, o logo e o banner de um jogo, pelo nome (endereços completos).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtesDoJogo { pub fundo: Option<String>, pub logo: Option<String>, pub banner: Option<String> }

pub struct Artes(HashMap<String, String>);
impl Artes {
    pub fn load(root: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(artes_path(root)).ok()?;
        let map: HashMap<String, String> = text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        (!map.is_empty()).then_some(Self(map))
    }
    pub fn de(&self, titulo: &str) -> Option<ArtesDoJogo> {
        let v = crate::steam::candidatos(titulo).iter().map(|c| crate::steam::chave(c)).find_map(|k| self.0.get(&k))?;
        let mut partes = v.split('\t').map(|f| arquivo_valido(f).then(|| format!("{IMAGES}{f}")));
        Some(ArtesDoJogo { fundo: partes.next().flatten(), logo: partes.next().flatten(), banner: partes.next().flatten() })
    }
}

/// Nome de arquivo como a base publica (`<guid>.jpg`): nada que mude o endereço.
fn arquivo_valido(f: &str) -> bool {
    !f.is_empty() && f.len() <= 128 && !f.starts_with('.')
        && f.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && [".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| f.to_ascii_lowercase().ends_with(e))
}

/// Caixa de PC primeiro; console atual antes de antigo. O cartão é de jogo de PC.
fn plataforma(p: &str) -> u8 {
    match p {
        "Windows" => 0,
        "Nintendo Switch" | "Nintendo Switch 2" | "Sony Playstation 4" | "Sony Playstation 5" | "Microsoft Xbox One" | "Microsoft Xbox Series X/S" => 1,
        "Microsoft Xbox 360" | "Sony Playstation 3" | "Nintendo Wii U" | "Nintendo 3DS" => 2,
        _ => 3,
    }
}
fn regiao(r: &str) -> u8 {
    match r { "" | "North America" | "World" | "United States" => 0, "Europe" | "United Kingdom" => 1, _ => 2 }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.to_owned(); }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else { out.push('&'); rest = &rest[1..]; continue };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch { Some(c) => { out.push(c); rest = &rest[end + 1..]; } None => { out.push('&'); rest = &rest[1..]; } }
    }
    out.push_str(rest);
    out
}

/// `<Tag>valor</Tag>` numa linha só. O texto vem escapado, então um `<Name>`
/// dentro de uma sinopse nunca parece um campo.
fn campo(linha: &str) -> Option<(&str, &str)> {
    let l = linha.trim();
    let resto = l.strip_prefix('<')?;
    let (tag, resto) = resto.split_once('>')?;
    if tag.starts_with('/') || tag.ends_with('/') || tag.contains(' ') { return None; }
    let valor = resto.strip_suffix('>')?.strip_suffix(tag)?.strip_suffix("</")?;
    Some((tag, valor))
}

/// Lê o `Metadata.xml` e devolve `chave → arquivo da caixa`, a melhor por chave.
pub fn build_from_xml(reader: impl BufRead) -> HashMap<String, String> {
    construir_tudo(reader).geral
}

/// O tipo de arte que vai para os atalhos: 0 fundo, 1 logo, 2 banner (o "Steam Banner",
/// do tamanho da capa deitada da Steam, vence o "Banner" comum).
fn tipo_de_arte(t: &str) -> Option<(usize, u8)> {
    match t { "Fanart - Background" => Some((0, 0)), "Clear Logo" => Some((1, 0)), "Steam Banner" => Some((2, 0)), "Banner" => Some((2, 1)), _ => None }
}

/// O índice geral e o das caixas de Switch 2.
#[cfg(test)]
fn construir(reader: impl BufRead) -> (HashMap<String, String>, HashMap<String, String>) {
    let t = construir_tudo(reader);
    (t.geral, t.switch2)
}

/// Os índices, nome → arquivo. No dos consoles, a chave é `plataforma \t nome`.
struct Indices { geral: HashMap<String, String>, switch2: HashMap<String, String>, artes: HashMap<String, String>, consoles: HashMap<String, String> }

/// Tudo numa passada só pelo XML.
fn construir_tudo(reader: impl BufRead) -> Indices {
    // Só os consoles que a Biblioteca conhece: o resto da base (Commodore 64, MS-DOS…) não
    // tem onde aparecer, e o índice é lido inteiro a cada catálogo montado.
    let mut conhecidas: HashMap<String, bool> = HashMap::new();
    let mut conhecida = |p: &str| *conhecidas.entry(p.to_owned()).or_insert_with(|| crate::launchbox_fichas::e_de_console(p));
    #[derive(Default)]
    struct Bloco { id: String, nome: String, plataforma: String, tipo: String, arquivo: String, regiao: String }
    let mut jogos: HashMap<String, (String, u8)> = HashMap::new();
    let mut de_console: HashMap<String, String> = HashMap::new();
    let mut de_switch2: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut nomes_extras: Vec<(String, String)> = Vec::new();
    let mut caixas: HashMap<String, (u8, String)> = HashMap::new();
    // Por jogo, a melhor de cada tipo: (preferência do tipo, região, arquivo).
    let mut artes: HashMap<String, [Option<(u8, u8, String)>; 3]> = HashMap::new();
    let mut atual: Option<(u8, Bloco)> = None;
    for linha in reader.split(b'\n') {
        crate::prioridade::ceder();
        let Ok(linha) = linha else { break };
        let linha = String::from_utf8_lossy(&linha);
        let t = linha.trim();
        match t {
            "<Game>" => { atual = Some((0, Bloco::default())); continue; }
            "<GameAlternateName>" => { atual = Some((1, Bloco::default())); continue; }
            "<GameImage>" => { atual = Some((2, Bloco::default())); continue; }
            "</Game>" | "</GameAlternateName>" | "</GameImage>" => {
                if let Some((tipo, b)) = atual.take() {
                    match tipo {
                        0 if !b.id.is_empty() && !b.nome.is_empty() => {
                            if b.plataforma == "Nintendo Switch 2" { de_switch2.insert(b.id.clone()); }
                            if conhecida(&b.plataforma) { de_console.insert(b.id.clone(), b.plataforma.clone()); }
                            jogos.insert(b.id, (b.nome, plataforma(&b.plataforma)));
                        }
                        1 if !b.id.is_empty() && !b.nome.is_empty() => nomes_extras.push((b.id, b.nome)),
                        2 if b.tipo == "Box - Front" && arquivo_valido(&b.arquivo) => {
                            let r = regiao(&b.regiao);
                            if caixas.get(&b.id).is_none_or(|(atual, _)| r < *atual) { caixas.insert(b.id, (r, b.arquivo)); }
                        }
                        2 if arquivo_valido(&b.arquivo) => {
                            if let Some((qual, pref)) = tipo_de_arte(&b.tipo) {
                                let r = regiao(&b.regiao);
                                let slot = &mut artes.entry(b.id).or_default()[qual];
                                if slot.as_ref().is_none_or(|(p, rr, _)| (pref, r) < (*p, *rr)) { *slot = Some((pref, r, b.arquivo)); }
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            _ => {}
        }
        let Some((_, b)) = atual.as_mut() else { continue };
        let Some((tag, valor)) = campo(t) else { continue };
        let valor = unescape(valor);
        match tag {
            "DatabaseID" => b.id = valor,
            "Name" | "AlternateName" => b.nome = valor,
            "Platform" => b.plataforma = valor,
            "Type" => b.tipo = valor,
            "FileName" => b.arquivo = valor,
            "Region" => b.regiao = valor,
            _ => {}
        }
    }
    let mut melhor: HashMap<String, (u8, u64, String)> = HashMap::new();
    let mut por = |nome: &str, id: &str, plat: u8| {
        let Some((_, arquivo)) = caixas.get(id) else { return };
        let chave = crate::steam::chave(nome);
        if chave.is_empty() { return; }
        let n = id.parse().unwrap_or(u64::MAX);
        let vence = melhor.get(&chave).is_none_or(|(p, m, _)| (plat, n) < (*p, *m));
        if vence { melhor.insert(chave, (plat, n, arquivo.clone())); }
    };
    for (id, (nome, plat)) in &jogos { por(nome, id, *plat); }
    for (id, nome) in &nomes_extras { if let Some((_, plat)) = jogos.get(id) { por(nome, id, *plat); } }
    let mut ns2: HashMap<String, (u64, String)> = HashMap::new();
    let mut por_ns2 = |nome: &str, id: &str| {
        let Some((_, arquivo)) = caixas.get(id) else { return };
        let chave = crate::steam::chave(nome);
        if chave.is_empty() { return; }
        let n = id.parse().unwrap_or(u64::MAX);
        if ns2.get(&chave).is_none_or(|(m, _)| n < *m) { ns2.insert(chave, (n, arquivo.clone())); }
    };
    for id in &de_switch2 { if let Some((nome, _)) = jogos.get(id) { por_ns2(nome, id); } }
    for (id, nome) in &nomes_extras { if de_switch2.contains(id) { por_ns2(nome, id); } }
    // As dos consoles: o nome oficial vence o alternativo, que pode ser o de outro jogo.
    let mut consoles: HashMap<String, (bool, u64, String)> = HashMap::new();
    let mut por_console = |nome: &str, id: &str, extra: bool| {
        let (Some((_, arquivo)), Some(plataforma)) = (caixas.get(id), de_console.get(id)) else { return };
        let chave = crate::steam::chave(nome);
        if chave.is_empty() { return; }
        let chave = format!("{plataforma}\t{chave}");
        let n = id.parse().unwrap_or(u64::MAX);
        if consoles.get(&chave).is_none_or(|(e, m, _)| (extra, n) < (*e, *m)) { consoles.insert(chave, (extra, n, arquivo.clone())); }
    };
    for (id, (nome, _)) in &jogos { por_console(nome, id, false); }
    for (id, nome) in &nomes_extras { por_console(nome, id, true); }
    // As artes: o jogo de PC primeiro, como a caixa; só quem tem fundo ou logo entra.
    let mut melhores_artes: HashMap<String, (u8, u64, String)> = HashMap::new();
    let mut por_arte = |nome: &str, id: &str, plat: u8| {
        let Some(a) = artes.get(id) else { return };
        if a[0].is_none() && a[1].is_none() { return; }
        let chave = crate::steam::chave(nome);
        if chave.is_empty() { return; }
        let n = id.parse().unwrap_or(u64::MAX);
        let linha = a.iter().map(|x| x.as_ref().map(|(_, _, f)| f.as_str()).unwrap_or("")).collect::<Vec<_>>().join("\t");
        if melhores_artes.get(&chave).is_none_or(|(p, m, _)| (plat, n) < (*p, *m)) { melhores_artes.insert(chave, (plat, n, linha)); }
    };
    for (id, (nome, plat)) in &jogos { por_arte(nome, id, *plat); }
    for (id, nome) in &nomes_extras { if let Some((_, plat)) = jogos.get(id) { por_arte(nome, id, *plat); } }
    Indices {
        geral: melhor.into_iter().map(|(k, (_, _, f))| (k, f)).collect(),
        switch2: ns2.into_iter().map(|(k, (_, f))| (k, f)).collect(),
        artes: melhores_artes.into_iter().map(|(k, (_, _, f))| (k, f)).collect(),
        consoles: consoles.into_iter().map(|(k, (_, _, f))| (k, f)).collect(),
    }
}

/// Baixa a base, monta o índice e apaga o zip. `true` se um índice novo ficou pronto.
pub async fn refresh(root: &Path, mut status: impl FnMut(String)) -> bool {
    // Um download por vez (as capas do catálogo e os atalhos podem pedir juntos).
    static UM_POR_VEZ: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_vez) = UM_POR_VEZ.try_lock() else { return false };
    let zip = root.join("launchbox-metadata.zip");
    /* A BASE QUE FICOU DA ÚLTIMA VEZ. O Tungsten fechado no meio do preparo deixava os
     * ~110 MB no disco para sempre, e o índice pela metade. Se ainda é recente, é dela que
     * sai o índice, sem baixar de novo; senão, sai do disco. */
    if let Ok(meta) = std::fs::metadata(&zip) {
        let recente = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|i| i < VALIDADE);
        if recente && zip_inteiro(&zip) {
            status("preparando capas do LaunchBox".into());
            if preparar(root, &zip).await { return true; }
        }
        let _ = std::fs::remove_file(&zip);
    }
    /* UMA TENTATIVA COMPLETA POR DIA. Se a base mudar de formato e não render o índice
     * (ou as fichas), `stale` continua verdadeiro, e cada abertura da Vitrine baixava
     * de novo os ~110 MB, sem fim. A marca é gravada só com o zip inteiro no disco: uma
     * queda ou um cancelamento no meio do download não conta como tentativa. */
    let tentativa = root.join("launchbox-tentativa");
    if std::fs::metadata(&tentativa).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok())
        .is_some_and(|idade| idade < std::time::Duration::from_secs(24 * 3600)) { return false; }
    let parcial = zip.with_extension("parcial");
    let Ok(client) = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(20 * 60)).https_only(true)
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return false };
    let Ok(mut resposta) = client.get(METADATA).send().await else { return false };
    if !resposta.status().is_success() { return false; }
    let total = resposta.content_length().unwrap_or(0);
    if total > MAX_ZIP { return false; }
    let Ok(mut arquivo) = std::fs::File::create(&parcial) else { return false };
    let mut feito = 0u64;
    let mut aviso = 0u64;
    loop {
        match resposta.chunk().await {
            Ok(Some(pedaco)) => {
                feito += pedaco.len() as u64;
                if feito > MAX_ZIP || arquivo.write_all(&pedaco).is_err() { let _ = std::fs::remove_file(&parcial); return false; }
                if feito - aviso >= 8 << 20 {
                    aviso = feito;
                    status(if total > 0 { format!("baixando capas do LaunchBox {}%", feito * 100 / total) } else { format!("baixando capas do LaunchBox {} MB", feito >> 20) });
                }
            }
            Ok(None) => break,
            Err(_) => { let _ = std::fs::remove_file(&parcial); return false; }
        }
    }
    drop(arquivo);
    if std::fs::rename(&parcial, &zip).is_err() { return false; }
    let _ = std::fs::write(&tentativa, b"");
    status("preparando capas do LaunchBox".into());
    preparar(root, &zip).await
}

/// O zip abre e tem a base dentro (o índice de um zip fica no fim: cortado, não abre).
fn zip_inteiro(zip: &Path) -> bool {
    std::fs::File::open(zip).ok().and_then(|f| zip::ZipArchive::new(BufReader::new(f)).ok())
        .is_some_and(|mut z| z.by_name("Metadata.xml").is_ok())
}

/// Monta os índices e as fichas a partir do zip, e o apaga.
async fn preparar(root: &Path, zip: &Path) -> bool {
    let alvo = index_path(root);
    let zip_ = zip.to_path_buf();
    /* O ZIP SAI DENTRO DA TAREFA: se a linha das capas for interrompida no meio da
     * leitura (um comando novo cancela o futuro), a tarefa continua sozinha, e os
     * 110 MB ficavam no disco até a próxima renovação, dali a 30 dias. */
    let pronto = tokio::task::spawn_blocking(move || {
        // Uma thread só desta conta, que volta depois para a linha: a prioridade é devolvida no fim.
        crate::prioridade::abaixo_da_tela();
        let feito = (|| -> Option<usize> {
        let mut arquivo = zip::ZipArchive::new(std::fs::File::open(&zip_).ok()?).ok()?;
        let xml = arquivo.by_name("Metadata.xml").ok()?;
        let Indices { geral: mapa, switch2: ns2, artes, consoles } = construir_tudo(BufReader::with_capacity(1 << 20, xml));
        if mapa.len() < MINIMO { return None; }
        let escrever = |destino: &Path, m: &HashMap<String, String>| -> Option<()> {
            let mut texto = String::with_capacity(m.len() * 64);
            for (k, f) in m { texto.push_str(k); texto.push('\t'); texto.push_str(f); texto.push('\n'); }
            let temp = destino.with_extension("parcial");
            std::fs::write(&temp, texto).ok()?;
            std::fs::rename(&temp, destino).ok()
        };
        // Vazio também se grava: é o que diz "este índice já sabe do Switch 2".
        escrever(&alvo.with_file_name("launchbox-switch2.tsv"), &ns2)?;
        escrever(&alvo.with_file_name("launchbox-artes.tsv"), &artes)?;
        escrever(&alvo.with_file_name("launchbox-consoles.tsv"), &consoles)?;
        drop(arquivo);
        /* AS FICHAS (descrição, datas, imagens) de quem a Steam não tem: uma segunda
         * passada, porque a sinopse ocupa várias linhas (ver `launchbox_fichas`). */
        let mut arquivo = zip::ZipArchive::new(std::fs::File::open(&zip_).ok()?).ok()?;
        let xml = arquivo.by_name("Metadata.xml").ok()?;
        let (indice, fichas) = crate::launchbox_fichas::montar(BufReader::with_capacity(1 << 20, xml));
        if fichas.len() >= MINIMO {
            crate::launchbox_fichas::gravar(&crate::launchbox_fichas::path(alvo.parent()?), &indice, &fichas)?;
        }
        /* O ÍNDICE GERAL POR ÚLTIMO: a idade de tudo é a dele (`stale`). Gravado primeiro,
         * fechar o Tungsten no meio deixava as fichas velhas por mais 30 dias. */
        escrever(&alvo, &mapa)?;
        Some(mapa.len())
        })();
        let _ = std::fs::remove_file(&zip_);
        crate::prioridade::na_altura_de_sempre();
        feito
    }).await.ok().flatten();
    let _ = std::fs::remove_file(zip);
    pronto.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<?xml version="1.0" standalone="yes"?>
<LaunchBox>
  <Game>
    <Name>Metal Gear</Name>
    <Overview>Has &lt;Name&gt;Fake&lt;/Name&gt; inside
and a second line</Overview>
    <DatabaseID>10</DatabaseID>
    <Platform>Commodore 64</Platform>
  </Game>
  <Game>
    <Name>Metal Gear</Name>
    <DatabaseID>20</DatabaseID>
    <Platform>Windows</Platform>
  </Game>
  <Game>
    <Name>Star Fox</Name>
    <DatabaseID>40</DatabaseID>
    <Platform>Super Nintendo Entertainment System</Platform>
  </Game>
  <Game>
    <Name>Star Fox</Name>
    <DatabaseID>50</DatabaseID>
    <Platform>Nintendo Switch 2</Platform>
  </Game>
  <GameImage>
    <DatabaseID>40</DatabaseID>
    <FileName>snes.jpg</FileName>
    <Type>Box - Front</Type>
  </GameImage>
  <GameImage>
    <DatabaseID>50</DatabaseID>
    <FileName>ns2.jpg</FileName>
    <Type>Box - Front</Type>
  </GameImage>
  <Game>
    <Name>Yoshi&apos;s Crafted World</Name>
    <DatabaseID>30</DatabaseID>
    <Platform>Nintendo Switch</Platform>
  </Game>
  <GameAlternateName>
    <AlternateName>Yoshi Crafted</AlternateName>
    <DatabaseID>30</DatabaseID>
  </GameAlternateName>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>c64.jpg</FileName>
    <Type>Box - Front</Type>
  </GameImage>
  <GameImage>
    <DatabaseID>20</DatabaseID>
    <FileName>pc-eu.jpg</FileName>
    <Type>Box - Front</Type>
    <Region>Europe</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>20</DatabaseID>
    <FileName>pc-us.png</FileName>
    <Type>Box - Front</Type>
    <Region>North America</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>30</DatabaseID>
    <FileName>../evil.jpg</FileName>
    <Type>Box - Front</Type>
  </GameImage>
  <GameImage>
    <DatabaseID>30</DatabaseID>
    <FileName>shot.jpg</FileName>
    <Type>Screenshot - Gameplay</Type>
  </GameImage>
</LaunchBox>
"#;
    #[test]
    fn pc_box_wins_and_unsafe_names_never_become_urls() {
        let mapa = build_from_xml(XML.as_bytes());
        assert_eq!(mapa.get(&crate::steam::chave("Metal Gear")).map(String::as_str), Some("pc-us.png"));
        // Só tinha caixa com nome perigoso: fica sem capa, não com um endereço torto.
        assert!(!mapa.contains_key(&crate::steam::chave("Yoshi's Crafted World")));
        assert!(!mapa.values().any(|f| f.contains("..") || f.contains("shot")));
        let index = Index(mapa);
        assert_eq!(index.cover("Metal Gear - [DODI Repack]").as_deref(), Some("https://images.launchbox-app.com/pc-us.png"));
    }
    #[test]
    fn caixas_de_switch_2_ficam_a_parte() {
        let (_, ns2) = construir(XML.as_bytes());
        assert_eq!(ns2.get(&crate::steam::chave("Star Fox")).map(String::as_str), Some("ns2.jpg"));
        assert_eq!(ns2.len(), 1, "só o que é de Switch 2");
        let s = Switch2(ns2);
        assert_eq!(s.cover("Star Fox [NUP][ENG]").as_deref(), Some("https://images.launchbox-app.com/ns2.jpg"));
        assert_eq!(s.cover("Metal Gear"), None);
    }
    /// O mesmo nome em vários consoles: cada um com a caixa dele, e nunca a de outro.
    #[test]
    fn cada_console_tem_a_caixa_dele() {
        let dir = std::env::temp_dir().join(format!("vitrine-lb-consoles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = construir_tudo(XML.as_bytes());
        assert!(!t.consoles.keys().any(|k| k.starts_with("Commodore")), "só o que a Biblioteca mostra");
        let texto: String = t.consoles.iter().map(|(k, f)| format!("{k}\t{f}\n")).collect();
        std::fs::write(consoles_path(&dir), texto + "Nintendo Game Boy\ttetris\ttetris.jpg\nSony Playstation\tcrash\tcrash.png\nx\ty\t..\\mau.jpg\n").unwrap();
        let c = Consoles::load(&dir).unwrap();
        let url = |f: &str| Some(format!("{IMAGES}{f}"));
        assert_eq!(c.cover("Star Fox (USA)", "snes"), url("snes.jpg"));
        assert_eq!(c.cover("Star Fox (USA)", "Super Nintendo"), url("snes.jpg"), "o nome da Biblioteca também serve");
        assert_eq!(c.cover("Star Fox [NUP]", "ns2"), url("ns2.jpg"));
        assert_eq!(c.cover("Star Fox", "ps2"), None, "não existe no PS2: nada de capa de outro console");
        assert_eq!(c.cover("Tetris", "gbc"), url("tetris.jpg"), "o Game Boy Color roda o do Game Boy");
        assert_eq!(c.cover("Crash [FULL, ENG]", "psx_psp"), url("crash.png"), "o PS1 convertido para PSP");
        assert_eq!(c.cover("Star Fox", "Tiger Gizmondo"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O Tungsten fechado no meio do preparo: a base que ficou no disco vira o índice, sem
    /// rede, e sai do disco. Um zip cortado só sai.
    #[test]
    fn a_base_que_ficou_no_disco_vira_o_indice() {
        let dir = std::env::temp_dir().join(format!("vitrine-lb-sobra-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("launchbox-metadata.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        z.start_file("Metadata.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(XML.as_bytes()).unwrap();
        z.finish().unwrap();
        assert!(stale(&dir));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert!(rt.block_on(refresh(&dir, |_| {})));
        assert!(!zip.exists(), "os 110 MB saem do disco");
        assert!(!stale(&dir));
        assert_eq!(Consoles::load(&dir).unwrap().cover("Star Fox", "snes").as_deref(), Some("https://images.launchbox-app.com/snes.jpg"));
        // Cortado: não serve, e não fica. A marca de hoje evita a rede no teste.
        std::fs::write(&zip, b"PK\x03\x04 pela metade").unwrap();
        std::fs::write(dir.join("launchbox-tentativa"), b"").unwrap();
        assert!(!rt.block_on(refresh(&dir, |_| {})));
        assert!(!zip.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fields_and_entities() {
        assert_eq!(campo("  <Name>A &amp; B</Name>"), Some(("Name", "A &amp; B")));
        assert_eq!(campo("<Genres />"), None);
        assert_eq!(unescape("A &amp; B &apos;x&apos; &#233; &#x41; &bogus"), "A & B 'x' é A &bogus");
    }
}

/// A medida de verdade: `VITRINE_LAUNCHBOX_ZIP` (o Metadata.zip), `VITRINE_PERFIL`
/// (uma pasta da Vitrine) e `VITRINE_AUDITORIA` (uma linha por capa achada).
#[cfg(test)]
#[test]
#[ignore = "VITRINE_LAUNCHBOX_ZIP, VITRINE_PERFIL e VITRINE_AUDITORIA"]
fn auditoria_launchbox() {
    let zip = std::env::var_os("VITRINE_LAUNCHBOX_ZIP").unwrap();
    let perfil = PathBuf::from(std::env::var_os("VITRINE_PERFIL").unwrap());
    let inicio = std::time::Instant::now();
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    let mapa = build_from_xml(BufReader::with_capacity(1 << 20, z.by_name("Metadata.xml").unwrap()));
    let bytes: usize = mapa.iter().map(|(k, f)| k.len() + f.len() + 2).sum();
    println!("indice: {} nomes, {:.1} MB, {:.1}s", mapa.len(), bytes as f64 / 1e6, inicio.elapsed().as_secs_f64());
    let index = Index(mapa);
    let titles = crate::sources::auditoria_titulos(&perfil);
    let mut saida = std::fs::File::create(std::env::var_os("VITRINE_AUDITORIA").unwrap()).unwrap();
    let (mut sem, mut achou) = (0, 0);
    for t in titles.iter().filter(|t| t.cover_url.is_empty()) {
        sem += 1;
        if let Some(url) = t.options.first().and_then(|o| index.cover(&o.title)).or_else(|| index.cover(&t.title)) {
            achou += 1;
            writeln!(saida, "{}\t{}", t.title, url).unwrap();
        }
    }
    println!("sem capa da Steam: {sem}; LaunchBox achou: {achou}");
}

#[cfg(test)]
#[test]
#[ignore = "baixa ~110 MB; VITRINE_LAUNCHBOX_DIR é a pasta de destino"]
fn refresh_de_verdade() {
    let root = PathBuf::from(std::env::var_os("VITRINE_LAUNCHBOX_DIR").unwrap());
    std::fs::create_dir_all(&root).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let inicio = std::time::Instant::now();
    assert!(rt.block_on(refresh(&root, |m| println!("{m}"))));
    println!("pronto em {:.0}s", inicio.elapsed().as_secs_f64());
    assert!(!stale(&root));
    assert!(!root.join("launchbox-metadata.zip").exists() && !root.join("launchbox-metadata.parcial").exists());
    let index = Index::load(&root).unwrap();
    assert!(index.cover("Mario Kart 8 Deluxe [FitGirl Repack]").is_some_and(|u| u.starts_with(IMAGES)));
}

#[cfg(test)]
#[test]
#[ignore = "rede; VITRINE_LAUNCHBOX_DIR com o índice de refresh_de_verdade"]
fn caixa_vira_capa_no_cache() {
    let root = PathBuf::from(std::env::var_os("VITRINE_LAUNCHBOX_DIR").unwrap());
    let index = Index::load(&root).unwrap();
    let urls: Vec<String> = ["Mario Kart 8 Deluxe", "Fire Emblem: Three Houses", "Senua's Saga: Hellblade II"].iter().map(|t| index.cover(t).unwrap()).collect();
    let capas = root.join("capas");
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    crate::covers::init_com();
    let feitas = rt.block_on(crate::covers::fetch_and_store(&urls, capas.clone(), crate::covers::COVER_WIDTH, crate::covers::COVER_HEIGHT, |_, _| {}));
    assert_eq!(feitas, urls.len());
    let cache = crate::covers::Cache::at(capas);
    assert!(urls.iter().all(|u| cache.get(u).is_some()));
}
