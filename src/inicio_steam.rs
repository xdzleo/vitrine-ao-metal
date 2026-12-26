//! COMO O JOGO DA STEAM COMEÇA. Alguns jogos têm mais de um jeito de abrir (o Dying Light e o "Custom
//! Game" dele, o Black Myth e o modo de compatibilidade, o Hades em DirectX ou Vulkan), e a Steam
//! pergunta qual numa janela dela, no meio da sala. Aqui a pergunta é da tela do Matrix, pelo
//! controle, antes de a Steam saber do pedido; e ela já recebe o jogo com a resposta.
//!
//! DE ONDE VÊM OS JEITOS: das fichas que a Steam guarda no disco (`appcache\appinfo`), as mesmas que
//! ela lê para montar a pergunta. O formato foi conferido em 26/12/2026 com 1.785 fichas, e o filtro
//! contra o registro da própria Steam: nos jogos abertos em dois PCs, ele diz "mais de um" só para os
//! que ela perguntou.
//!
//! NA DÚVIDA, O CAMINHO DE SEMPRE. Ficha que não se lê, um jeito só, a Steam sem a função: o jogo
//! abre por `steam://rungameid`, como antes, e se ela perguntar o `pergunta_steam` mostra a janela.
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Um jeito de abrir. `numero` é o que a Steam entende.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opcao { pub numero: u32, pub nome: String }

/* ------------------------------------------------------------------------ */
/* As fichas da Steam                                                        */
/* ------------------------------------------------------------------------ */

const MAGIA: u32 = 0x0756_442A;
const CABECALHO: usize = 0x2C;
const LINHA: usize = 80;
/// Antes dos dados de cada ficha vem o resumo (hash) deles.
const RESUMO: usize = 20;
/// O maior arquivo de verdade tem alguns megas; daí para cima é lixo.
const MAIOR: u64 = 256 * 1024 * 1024;

#[derive(Debug, PartialEq)]
enum Valor { Texto(String), Numero(u64), Grupo(Vec<(String, Valor)>) }

impl Valor {
    /// A Steam não liga para maiúsculas nas chaves ("BetaKey", "betakey").
    fn em(&self, chave: &str) -> Option<&Valor> {
        match self { Valor::Grupo(g) => g.iter().find(|(k, _)| k.eq_ignore_ascii_case(chave)).map(|(_, v)| v), _ => None }
    }
    fn texto(&self) -> String {
        match self { Valor::Texto(t) => t.trim().to_string(), Valor::Numero(n) => n.to_string(), Valor::Grupo(_) => String::new() }
    }
    fn dito(&self, chave: &str) -> String { self.em(chave).map(Valor::texto).unwrap_or_default() }
}

fn u32_em(d: &[u8], p: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(p..p.checked_add(4)?)?.try_into().ok()?)) }

fn ate_zero(d: &[u8], p: usize) -> Option<&[u8]> {
    let r = d.get(p..)?;
    r.iter().position(|b| *b == 0).map(|n| &r[..n])
}

/// Um grupo de chaves e valores. As chaves são números na tabela de textos do arquivo.
fn grupo(d: &[u8], p: &mut usize, chaves: &[&[u8]], fundo: u32) -> Option<Valor> {
    if fundo > 32 { return None; }
    let mut g = Vec::new();
    loop {
        let Some(&tipo) = d.get(*p) else { return (fundo == 0).then_some(Valor::Grupo(g)) };
        *p += 1;
        if tipo == 8 { return Some(Valor::Grupo(g)); }
        let chave = String::from_utf8_lossy(chaves.get(u32_em(d, *p)? as usize)?).into_owned();
        *p += 4;
        let v = match tipo {
            0 => grupo(d, p, chaves, fundo + 1)?,
            1 => { let t = ate_zero(d, *p)?; *p += t.len() + 1; Valor::Texto(String::from_utf8_lossy(t).into_owned()) }
            2 => { let n = u32_em(d, *p)?; *p += 4; Valor::Numero(n as u64) }
            7 => { let n = u64::from_le_bytes(d.get(*p..*p + 8)?.try_into().ok()?); *p += 8; Valor::Numero(n) }
            _ => return None,
        };
        g.push((chave, v));
    }
}

/// A ficha deste jogo dentro de um arquivo, ou `None` se ela não mora nele.
///
/// Lê a tabela primeiro (poucos KB) e só o arquivo certo inteiro: são 256.
fn no_arquivo(arquivo: &Path, appid: u32) -> Option<Valor> {
    let mut f = std::fs::File::open(arquivo).ok()?;
    let tamanho = f.metadata().ok()?.len();
    if tamanho > MAIOR { return None; }
    let mut cab = [0u8; CABECALHO];
    f.read_exact(&mut cab).ok()?;
    let c = |n: usize| u32_em(&cab, n * 4).unwrap_or(0) as usize;
    if c(0) as u32 != MAGIA || c(1) != 1 || c(5) != c(4).checked_mul(LINHA)? || (CABECALHO + c(5) + c(7)) as u64 > tamanho { return None; }
    let mut tabela = vec![0u8; c(5)];
    f.read_exact(&mut tabela).ok()?;
    let linha = tabela.chunks_exact(LINHA).find(|l| u32_em(l, 0) == Some(appid))?;
    let (onde, quanto) = (u32_em(linha, 4)? as usize, u32_em(linha, 8)? as usize);
    let mut textos = vec![0u8; c(7)];
    f.read_exact(&mut textos).ok()?;
    let chaves: Vec<&[u8]> = textos.split(|b| *b == 0).collect();
    let de = (CABECALHO + c(5) + c(7)).checked_add(onde)?;
    if de.checked_add(quanto)? as u64 > tamanho || quanto < RESUMO { return None; }
    f.seek(SeekFrom::Start((de + RESUMO) as u64)).ok()?;
    let mut dados = vec![0u8; quanto - RESUMO];
    f.read_exact(&mut dados).ok()?;
    grupo(&dados, &mut 0, &chaves, 0)
}

fn ficha(steam: &Path, appid: u32) -> Option<Valor> {
    let pasta = steam.join("appcache").join("appinfo");
    std::fs::read_dir(pasta).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "vdf"))
        .find_map(|p| no_arquivo(&p, appid))
}

/* ------------------------------------------------------------------------ */
/* Os jeitos de abrir                                                        */
/* ------------------------------------------------------------------------ */

/// O nome do jeito, na língua da pessoa quando o jogo a tem.
fn nome_da_opcao(o: &Valor, jogo: &str) -> String {
    let na_lingua = o.em("description_loc");
    let dito = ["brazilian", "portuguese"].iter().filter_map(|l| na_lingua.map(|n| n.dito(l))).find(|t| !t.is_empty());
    let em_ingles = || na_lingua.map(|n| n.dito("english")).filter(|t| !t.is_empty()).or_else(|| Some(o.dito("description")).filter(|t| !t.is_empty()));
    if let Some(t) = dito { return t; }
    match o.dito("type").to_ascii_lowercase().as_str() {
        // O de sempre: a Steam também o chama de "Jogar" e o nome, diga o que disser a ficha.
        "default" => format!("Jogar {jogo}"),
        "safemode" => format!("Jogar {jogo} em modo de segurança"),
        "multiplayer" => format!("Jogar {jogo} no multijogador"),
        "config" => em_ingles().unwrap_or_else(|| "Abrir as configurações".into()),
        "server" => em_ingles().unwrap_or_else(|| "Abrir o servidor dedicado".into()),
        "editor" => em_ingles().unwrap_or_else(|| "Abrir o editor".into()),
        "manual" => em_ingles().unwrap_or_else(|| "Ver o manual".into()),
        "benchmark" => em_ingles().unwrap_or_else(|| "Rodar o teste de desempenho".into()),
        _ => em_ingles().unwrap_or_else(|| format!("Jogar {jogo}")),
    }
}

/// O que a Steam ofereceria neste PC. `existe`: o arquivo está na pasta do jogo.
fn filtrar(ficha: &Valor, jogo: &str, existe: impl Fn(&str) -> bool) -> Vec<Opcao> {
    let raiz = ficha.em("appinfo").unwrap_or(ficha);
    let Some(Valor::Grupo(todas)) = raiz.em("config").and_then(|c| c.em("launch")) else { return Vec::new() };
    let mut serve: Vec<(u32, &Valor, String)> = Vec::new();
    for (chave, o) in todas {
        let Ok(numero) = chave.parse::<u32>() else { continue };
        let c = |k: &str| o.em("config").map(|c| c.dito(k).to_ascii_lowercase()).unwrap_or_default();
        let sistema = c("oslist");
        if !sistema.is_empty() && !sistema.split(',').any(|s| s.trim() == "windows") { continue; }
        // Os de teste dos estúdios, os do Steam Deck e os da Steam da China.
        if !c("betakey").is_empty() || c("steamdeck") == "1" || c("realm") == "steamchina" { continue; }
        let tipo = o.dito("type").to_ascii_lowercase();
        if matches!(tipo.as_str(), "vr" | "othervr" | "osvr" | "openxr" | "openvroverlay") { continue; }
        // De um conteúdo extra: só quem o tem o tem no disco.
        if !c("ownsdlc").is_empty() && !existe(&o.dito("executable")) { continue; }
        serve.push((numero, o, c("osarch")));
    }
    // O de 32 bits só conta quando é o único que há.
    if serve.iter().any(|s| s.2 != "32") { serve.retain(|s| s.2 != "32"); }
    let mut v: Vec<Opcao> = serve.iter().map(|(n, o, _)| Opcao { numero: *n, nome: nome_da_opcao(o, jogo) }).collect();
    // Dois com o mesmo nome não se escolhem: o arquivo de cada um os separa.
    for i in 0..v.len() {
        if serve.iter().enumerate().any(|(j, s)| j != i && nome_da_opcao(s.1, jogo) == nome_da_opcao(serve[i].1, jogo)) {
            let arquivo = serve[i].1.dito("executable").replace('\\', "/");
            let resto = serve[i].1.dito("arguments");
            v[i].nome = format!("{} ({}{}{})", v[i].nome, arquivo.rsplit('/').next().unwrap_or_default(), if resto.is_empty() { "" } else { " " }, resto);
        }
    }
    v
}

/// O número do jogo num alvo da Steam.
pub fn appid(alvo: &str) -> Option<u32> { alvo.strip_prefix("steam://rungameid/")?.trim_end_matches('/').parse().ok() }

/// Os jeitos de abrir este jogo, quando há mais de um. Lê o disco: nunca no laço da tela.
pub fn opcoes(appid: u32, jogo: &str) -> Vec<Opcao> {
    let Some(steam) = crate::installed::steam_root() else { return Vec::new() };
    let Some(ficha) = ficha(&steam, appid) else { return Vec::new() };
    let pasta = std::cell::OnceCell::new();
    let v = filtrar(&ficha, jogo, |exe| {
        pasta.get_or_init(|| crate::installed::steam_games().into_iter().find(|g| g.app_id == appid).map(|g| g.install_dir))
            // Pela rede, a resposta demorava segundos (visto com o Elden Ring): o extra fica de fora.
            .as_ref().filter(|p| !crate::jogos_no_disco::em_outro_pc(p)).is_some_and(|p| p.join(exe.replace('/', "\\")).is_file())
    });
    if v.len() > 1 { v } else { Vec::new() }
}

/* ------------------------------------------------------------------------ */
/* A resposta guardada                                                       */
/* ------------------------------------------------------------------------ */

fn arquivo_das_escolhas() -> PathBuf { crate::session_store::directory().join("inicio-steam.json") }
fn ler(arquivo: &Path) -> BTreeMap<u32, u32> {
    std::fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn por(arquivo: &Path, appid: u32, numero: Option<u32>) {
    let mut m = ler(arquivo);
    let antes = m.get(&appid).copied();
    if antes == numero { return; }
    match numero { Some(n) => { m.insert(appid, n); } None => { m.remove(&appid); } }
    if let Some(p) = arquivo.parent() { let _ = std::fs::create_dir_all(p); }
    if let Err(e) = serde_json::to_vec(&m).map_err(std::io::Error::from).and_then(|b| crate::session_store::atomic_write(arquivo, &b)) { eprintln!("inicio-steam: {e}"); }
}
/// O jeito que a pessoa mandou usar sempre.
pub fn guardada(appid: u32) -> Option<u32> { ler(&arquivo_das_escolhas()).get(&appid).copied() }
/// `None`: perguntar toda vez.
pub fn guardar(appid: u32, numero: Option<u32>) { por(&arquivo_das_escolhas(), appid, numero) }

/// O que fazer com um pedido de abrir.
#[derive(Debug, PartialEq)]
pub enum Resolve { Direto, Com(u32), Perguntar(Vec<Opcao>) }

/// Um jeito guardado que o jogo não tem mais volta a ser pergunta.
fn decidir(opcoes: Vec<Opcao>, guardada: Option<u32>) -> Resolve {
    match guardada.filter(|n| opcoes.iter().any(|o| o.numero == *n)) {
        _ if opcoes.is_empty() => Resolve::Direto,
        Some(n) => Resolve::Com(n),
        None => Resolve::Perguntar(opcoes),
    }
}
pub fn resolver(alvo: &str, jogo: &str) -> Resolve {
    let Some(id) = appid(alvo) else { return Resolve::Direto };
    decidir(opcoes(id, jogo), guardada(id))
}

/* ------------------------------------------------------------------------ */
/* Abrir com a resposta                                                      */
/* ------------------------------------------------------------------------ */

/// A Steam fechada abre e entra na conta neste tempo, ou o pedido vai pelo caminho de sempre.
const STEAM_ABRE: Duration = Duration::from_secs(60);
/// Depois de aceitar o pedido, ela anota o primeiro passo neste tempo.
const ANDA: Duration = Duration::from_secs(10);
static VEZ: AtomicU64 = AtomicU64::new(0);

/// O pedido que ainda espera a Steam abrir não vale mais: a pessoa fechou ou abriu outro.
pub fn desistir() { VEZ.fetch_add(1, Ordering::AcqRel); }

/// A Steam ainda não está pronta para receber pedidos (fechada, abrindo ou sem conta).
fn ainda_nao(erro: &str) -> bool { ["nao abriu o canal", "nao ha usuario", "nao esta logado"].iter().any(|t| erro.contains(t)) }

/// Pede o jogo à Steam com o jeito escolhido, sem janela dela. Volta na hora.
pub fn abrir(appid: u32, numero: u32) {
    let vez = VEZ.fetch_add(1, Ordering::AcqRel) + 1;
    let vale = move || VEZ.load(Ordering::Acquire) == vez;
    let feito = std::thread::Builder::new().name("matrix-inicio-steam".into()).spawn(move || {
        if let Err(e) = pedir(appid, numero, &vale) {
            eprintln!("inicio-steam: {e}; vai pelo endereço");
            if vale() { crate::launch::pelo_endereco(&format!("steam://rungameid/{appid}")); }
        }
    });
    if feito.is_err() { crate::launch::pelo_endereco(&format!("steam://rungameid/{appid}")); }
}

fn pedir(appid: u32, numero: u32, vale: &dyn Fn() -> bool) -> Result<(), String> {
    let steam = crate::installed::steam_root().ok_or("o cliente Steam não está instalado")?;
    let raiz = steam.to_string_lossy().into_owned();
    // Os parâmetros que pulam o launcher do jogo, como em `sem_launcher`.
    let extras = crate::sem_launcher::parametros_da_steam(appid).unwrap_or_default();
    let numero = numero.to_string();
    let limite = Instant::now() + STEAM_ABRE;
    let mut chamada = false;
    let mut registro = crate::pergunta_steam::Vigia::novo(appid, "", &steam);
    registro.daqui();
    loop {
        if !vale() { return Ok(()); }
        match crate::steam_loja::ordem(&raiz, appid, &["launch", &numero, extras]) {
            Ok(()) => break,
            Err(e) if ainda_nao(&e) && Instant::now() < limite => {
                if !chamada { chamada = true; crate::launch::abrir_steam(&steam); }
                std::thread::sleep(Duration::from_millis(700));
            }
            Err(e) => return Err(e),
        }
    }
    let limite = Instant::now() + ANDA;
    while Instant::now() < limite {
        if !vale() || registro.andou() { return Ok(()); }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err("a Steam aceitou o pedido e não andou".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escreve um arquivo de fichas como o da Steam.
    fn arquivo(fichas: &[(u32, Valor)]) -> Vec<u8> {
        let mut chaves: Vec<String> = Vec::new();
        fn escreve(v: &Valor, chaves: &mut Vec<String>, d: &mut Vec<u8>) {
            let Valor::Grupo(g) = v else { unreachable!() };
            for (k, v) in g {
                let n = chaves.iter().position(|c| c == k).unwrap_or_else(|| { chaves.push(k.clone()); chaves.len() - 1 });
                d.push(match v { Valor::Grupo(_) => 0, Valor::Texto(_) => 1, Valor::Numero(n) => if *n > u32::MAX as u64 { 7 } else { 2 } });
                d.extend((n as u32).to_le_bytes());
                match v {
                    Valor::Grupo(_) => escreve(v, chaves, d),
                    Valor::Texto(t) => { d.extend(t.as_bytes()); d.push(0); }
                    Valor::Numero(n) if *n > u32::MAX as u64 => d.extend(n.to_le_bytes()),
                    Valor::Numero(n) => d.extend((*n as u32).to_le_bytes()),
                }
            }
            d.push(8);
        }
        let (mut tabela, mut dados) = (Vec::new(), Vec::new());
        for (id, v) in fichas {
            let mut d = vec![0xAB; RESUMO];
            escreve(v, &mut chaves, &mut d);
            let mut l = vec![0u8; LINHA];
            l[..4].copy_from_slice(&id.to_le_bytes());
            l[4..8].copy_from_slice(&(dados.len() as u32).to_le_bytes());
            l[8..12].copy_from_slice(&(d.len() as u32).to_le_bytes());
            tabela.extend(l);
            dados.extend(d);
        }
        let textos: Vec<u8> = chaves.iter().flat_map(|c| c.bytes().chain([0])).collect();
        let mut a = Vec::new();
        for n in [MAGIA, 1, 10, 256, fichas.len() as u32, tabela.len() as u32, chaves.len() as u32, textos.len() as u32, dados.len() as u32, 0, 0] { a.extend(n.to_le_bytes()); }
        a.extend(tabela); a.extend(textos); a.extend(dados);
        a
    }
    fn t(s: &str) -> Valor { Valor::Texto(s.into()) }
    fn g(v: Vec<(&str, Valor)>) -> Valor { Valor::Grupo(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
    fn com(launch: Vec<(&str, Valor)>) -> Valor {
        g(vec![("appinfo", g(vec![("appid", Valor::Numero(239140)), ("longo", Valor::Numero(1 << 40)), ("config", g(vec![("launch", g(launch))]))]))])
    }
    fn dying_light() -> Valor {
        com(vec![
            ("0", g(vec![("executable", t("DyingLightGame.exe")), ("type", t("default")), ("config", g(vec![("oslist", t("windows")), ("osarch", t("64"))])), ("description", t("Launch Dying Light"))])),
            ("1", g(vec![("executable", t("DyingLightGame")), ("type", t("default")), ("config", g(vec![("oslist", t("linux")), ("osarch", Valor::Numero(64))]))])),
            ("6", g(vec![("executable", t("DevTools/DyingLightPlayer.exe")), ("description", t("Dying Light Custom Game")), ("type", t("option1")), ("config", g(vec![("oslist", t("windows"))]))])),
            ("8", g(vec![("executable", t("DyingLightGame_x64_rd.exe")), ("config", g(vec![("oslist", t("windows")), ("BetaKey", t("development"))]))])),
        ])
    }
    fn nomes(v: &[Opcao]) -> Vec<(u32, &str)> { v.iter().map(|o| (o.numero, o.nome.as_str())).collect() }

    #[test]
    fn le_a_ficha_da_steam_e_acha_os_dois_jeitos_do_dying_light() {
        let casa = std::env::temp_dir().join(format!("matrix-inicio-{}", std::process::id()));
        let pasta = casa.join("appcache").join("appinfo");
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("appinfo_00.vdf"), arquivo(&[(20, com(vec![]))])).unwrap();
        let bom = arquivo(&[(10, com(vec![])), (239140, dying_light())]);
        std::fs::write(pasta.join("appinfo_0a.vdf"), &bom).unwrap();
        let f = ficha(&casa, 239140).unwrap();
        assert_eq!(f, dying_light());
        assert_eq!(nomes(&filtrar(&f, "Dying Light", |_| false)), [(0, "Jogar Dying Light"), (6, "Dying Light Custom Game")]);
        assert!(ficha(&casa, 23914).is_none());
        // Cortado em qualquer ponto, ou com lixo, não derruba nem inventa.
        for n in (0..bom.len()).step_by(7) {
            std::fs::write(pasta.join("appinfo_0a.vdf"), &bom[..n]).unwrap();
            assert!(ficha(&casa, 239140).is_none(), "cortado em {n}");
        }
        for n in 0..bom.len() {
            let mut ruim = bom.clone();
            ruim[n] ^= 0xFF;
            std::fs::write(pasta.join("appinfo_0a.vdf"), &ruim).unwrap();
            if let Some(f) = ficha(&casa, 239140) { let _ = filtrar(&f, "x", |_| true); }
        }
        let _ = std::fs::remove_dir_all(&casa);
    }

    #[test]
    fn so_conta_o_que_a_steam_ofereceria_neste_pc() {
        let o = |exe: &str, tipo: &str, c: Vec<(&str, Valor)>| g(vec![("executable", t(exe)), ("type", t(tipo)), ("description", t(exe)), ("config", g(c))]);
        // O Sekiro sem o conteúdo extra não pergunta; com ele no disco, sim.
        let sekiro = com(vec![("0", g(vec![("executable", t("sekiro.exe")), ("type", t("none"))])), ("1", o("Artwork/a.exe", "option1", vec![("ownsdlc", t("1039230"))]))]);
        assert_eq!(filtrar(&sekiro, "Sekiro", |_| false).len(), 1);
        assert_eq!(filtrar(&sekiro, "Sekiro", |e| e == "Artwork/a.exe").len(), 2);
        // O Hades: sem o de 32 bits e sem os do Steam Deck.
        let hades = com(vec![
            ("0", o("dx", "option1", vec![("osarch", t("64"))])), ("1", o("x86", "default", vec![("osarch", t("32"))])),
            ("13", o("vk", "option2", vec![("osarch", t("64")), ("steamdeck", t("0"))])), ("15", o("deck", "option3", vec![("osarch", t("64")), ("steamdeck", t("1"))])),
        ]);
        assert_eq!(nomes(&filtrar(&hades, "Hades", |_| true)), [(0, "dx"), (13, "vk")]);
        // Só há o de 32: vale ele. E óculos de realidade virtual não entram.
        assert_eq!(filtrar(&com(vec![("0", o("a", "default", vec![("osarch", t("32"))])), ("1", o("b", "vr", vec![]))]), "A", |_| true).len(), 1);
        assert!(filtrar(&com(vec![("x", o("a", "default", vec![]))]), "A", |_| true).is_empty());
        assert!(filtrar(&g(vec![]), "A", |_| true).is_empty());
    }

    #[test]
    fn o_nome_e_o_da_lingua_da_pessoa_e_nunca_se_repete() {
        let f = com(vec![
            ("0", g(vec![("executable", t("b1.exe")), ("type", t("default"))])),
            ("1", g(vec![("executable", t("b1.exe")), ("description_loc", g(vec![("english", t("Compatibility Mode")), ("brazilian", t("Modo de compatibilidade"))]))])),
        ]);
        assert_eq!(nomes(&filtrar(&f, "Black Myth", |_| true)), [(0, "Jogar Black Myth"), (1, "Modo de compatibilidade")]);
        let iguais = com(vec![("0", g(vec![("executable", t("bin\\a.exe"))])), ("1", g(vec![("executable", t("bin/b.exe")), ("arguments", t("-dx12"))]))]);
        assert_eq!(nomes(&filtrar(&iguais, "A", |_| true)), [(0, "Jogar A (a.exe)"), (1, "Jogar A (b.exe -dx12)")]);
    }

    #[test]
    fn a_resposta_guardada_vale_ate_o_jogo_mudar() {
        let v = || vec![Opcao { numero: 0, nome: "a".into() }, Opcao { numero: 6, nome: "b".into() }];
        assert_eq!(decidir(Vec::new(), Some(6)), Resolve::Direto);
        assert_eq!(decidir(v(), Some(6)), Resolve::Com(6));
        assert_eq!(decidir(v(), Some(3)), Resolve::Perguntar(v()));
        assert_eq!(decidir(v(), None), Resolve::Perguntar(v()));
        let casa = std::env::temp_dir().join(format!("matrix-escolhas-{}", std::process::id()));
        let a = casa.join("e.json");
        por(&a, 10, Some(6));
        por(&a, 20, Some(0));
        assert_eq!(ler(&a), BTreeMap::from([(10, 6), (20, 0)]));
        por(&a, 10, None);
        assert_eq!(ler(&a), BTreeMap::from([(20, 0)]));
        std::fs::write(&a, "lixo").unwrap();
        assert!(ler(&a).is_empty());
        let _ = std::fs::remove_dir_all(&casa);
        assert_eq!((appid("steam://rungameid/239140"), appid("steam://rungameid/1/"), appid("C:\\jogo.exe")), (Some(239140), Some(1), None));
    }

    #[test]
    fn a_steam_fechada_e_espera_e_a_que_recusa_nao() {
        assert!(ainda_nao("o cliente Steam nao abriu o canal. Ele esta aberto e logado?") && ainda_nao("nao ha usuario logado no cliente Steam"));
        assert!(!ainda_nao("esta versao da Steam nao tem mais LaunchApp") && !ainda_nao("a Steam não respondeu"));
    }

    /// `cargo test ... inicio_steam -- --ignored --nocapture`: as fichas deste PC, só leitura.
    #[test]
    #[ignore]
    fn as_deste_pc() {
        let t0 = Instant::now();
        let jogos = crate::installed::steam_games();
        for j in &jogos {
            let quando = Instant::now();
            let v = opcoes(j.app_id, &j.name);
            println!("{:>8} {:<45} {:>4} ms {:?}", j.app_id, j.name, quando.elapsed().as_millis(), nomes(&v));
        }
        println!("{} jogos em {:?}", jogos.len(), t0.elapsed());
    }
}
