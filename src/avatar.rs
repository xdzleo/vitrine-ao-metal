//! O avatar do Xbox 360 vivo no tema Metro: a aba social, a página do perfil e o editor.
//!
//! As peças (corpos, cabelos, roupas e animações) são da Microsoft e não vêm com o Tungsten: na
//! primeira vez que um avatar aparece, elas são baixadas da atualização do console que a própria
//! Microsoft publica (só o arquivo delas, 14 MB dos 116) e ficam em
//! `%LOCALAPPDATA%\Vitrine\avatar`. O que se comprou à parte vem do servidor de avatares dela.
//!
//! O desenho é feito no processador, em prioridade baixa, e só enquanto alguém
//! está olhando: `mostrar` diz o que a tela quer e `quadro` entrega a imagem pronta.
//!
//! O avatar mudado aqui fica neste PC (`meu.bin`, no mesmo formato do console): nada é gravado
//! no perfil do Xbox.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, Once},
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

use crate::{
    avatar_cena::{Ator, Gesto, Guarda},
    avatar_dados::{Animacao, Descricao, Pacote},
    avatar_figura::{Camera, Figura, Imagem},
};

/// O tamanho de todo quadro: em pé, com folga para os braços.
pub const L: usize = 600;
pub const A: usize = 800;
/// A largura do quadro para cada um de altura.
pub const ASPECTO: f32 = L as f32 / A as f32;

/// A atualização do console que a Microsoft publica, e onde o arquivo das peças está nela.
const ATUALIZACAO: &str = "https://download.microsoft.com/download/8/f/4/8f456817-e264-4207-9b95-6efc990fee98/SystemUpdate_17559_USB.zip";
const NO_ZIP: u64 = 34_428_520;
const APERTADO: usize = 14_039_543;
const INTEIRO: usize = 16_064_512;
const SHA256: &str = "9dcef5b4cc309eafee50c8ec2b0453e2d835d776f667269ecb2c4d11d93cd8d6";
/// Os nomes das peças em português do Brasil.
const PORTUGUES: usize = 9;

/// De onde ele é visto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vista {
    /// Na aba social: virado para dentro da página, com o espaço dos pulos.
    Festa,
    /// De corpo inteiro, no cartão do perfil e no editor.
    Corpo,
    Rosto,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pedido {
    /// Quanto o avatar está virado, em radianos.
    pub giro: f32,
    pub vista: Vista,
    /// Animado. Parado, só um quadro novo quando algo muda.
    pub vivo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fase { Comecando, Baixando(u8), Pronto, Falhou }

struct Estado {
    pedido: Option<Pedido>,
    fase: Fase,
    quadro: Option<Vec<u8>>,
    /// Um quadro já mostrado: a memória dele serve ao próximo.
    usado: Option<Vec<u8>>,
    guarda: Option<Arc<Guarda>>,
    /// Quem está em cena, e a conta de vezes que ele mudou.
    quem: Option<Descricao>,
    vez: u64,
    /// O da conta do Xbox, quando ela tem um.
    da_conta: Option<Descricao>,
    gesto: Option<Gesto>,
    de_novo: bool,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado { pedido: None, fase: Fase::Comecando, quadro: None, usado: None, guarda: None, quem: None, vez: 0, da_conta: None, gesto: None, de_novo: false });
static ACORDA: Condvar = Condvar::new();

fn estado() -> MutexGuard<'static, Estado> { ESTADO.lock().unwrap_or_else(|e| e.into_inner()) }

fn pasta() -> Option<PathBuf> { std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("avatar")) }

/* ------------------------------------------------------------------ */
/* Para a tela                                                        */
/* ------------------------------------------------------------------ */

/// O que a tela quer ver agora; `None` quando não há avatar à vista.
pub fn mostrar(pedido: Option<Pedido>) {
    static LINHA: Once = Once::new();
    if pedido.is_some() {
        LINHA.call_once(|| { let _ = std::thread::Builder::new().name("avatar".into()).spawn(linha); });
    }
    let mut e = estado();
    if e.pedido != pedido {
        e.pedido = pedido;
        if pedido.is_none() { e.quadro = None; }
        ACORDA.notify_all();
    }
}

/// O quadro novo, se há um.
pub fn quadro() -> Option<Vec<u8>> { estado().quadro.take() }
/// A tela já copiou este quadro.
pub fn devolve(q: Vec<u8>) { estado().usado = Some(q); }
pub fn tem_quadro() -> bool { estado().quadro.is_some() }
pub fn fase() -> Fase { estado().fase }
pub fn guarda() -> Option<Arc<Guarda>> { estado().guarda.clone() }
pub fn quem() -> Option<Descricao> { estado().quem.clone() }
pub fn da_conta() -> Option<Descricao> { estado().da_conta.clone() }

pub fn faz(g: Gesto) {
    estado().gesto = Some(g);
    ACORDA.notify_all();
}

/// Tenta baixar outra vez depois de uma falha.
pub fn de_novo() {
    let mut e = estado();
    if e.fase == Fase::Falhou { (e.de_novo, e.fase) = (true, Fase::Baixando(0)); }
    ACORDA.notify_all();
}

/// Troca o avatar em cena, sem guardar (a prova de uma roupa).
pub fn vestir(d: Descricao) {
    let mut e = estado();
    if e.quem.as_ref() == Some(&d) { return; }
    e.quem = Some(d);
    e.vez += 1;
    ACORDA.notify_all();
}

/// Guarda o avatar deste PC. `None` esquece o daqui e volta ao da conta.
pub fn guardar(d: Option<&Descricao>) {
    let Some(p) = pasta().map(|p| p.join("meu.bin")) else { return };
    match d {
        Some(d) => if let Err(e) = grava(&p, d.bytes()) { eprintln!("avatar: {e}"); },
        None => { let _ = std::fs::remove_file(p); }
    }
}

/// O avatar em cena é um mudado aqui.
pub fn mudado_aqui() -> bool { pasta().is_some_and(|p| p.join("meu.bin").exists()) }

/* ------------------------------------------------------------------ */
/* O disco e a rede                                                   */
/* ------------------------------------------------------------------ */

/// Grava de uma vez: quem ler no meio encontra o arquivo de antes.
fn grava(p: &Path, b: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    let t = p.with_extension("parte");
    std::fs::write(&t, b)?;
    std::fs::rename(&t, p)
}

fn cliente() -> Option<reqwest::Client> {
    reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(40)).user_agent("Vitrine").build().ok()
}

/// O arquivo comprimido que começa neste cabeçalho de zip, já aberto.
fn do_zip(b: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    if b.get(..4)? != b"PK\x03\x04" { return None; }
    let dois = |p: usize| Some(u16::from_le_bytes(b.get(p..p + 2)?.try_into().ok()?) as usize);
    let de = 30 + dois(26)? + dois(28)?;
    let mut v = Vec::with_capacity(INTEIRO);
    flate2::read::DeflateDecoder::new(b.get(de..)?).take(INTEIRO as u64 + 1).read_to_end(&mut v).ok()?;
    (v.len() == INTEIRO && format!("{:x}", Sha256::digest(&v)) == SHA256).then_some(v)
}

/// Baixa do servidor da Microsoft só o pedaço da atualização onde estão as peças.
async fn baixa_pacote(http: &reqwest::Client, para: &Path) -> Result<(), String> {
    // O cabeçalho do arquivo dentro do zip ocupa um pouco antes dele.
    let fim = NO_ZIP + APERTADO as u64 + 1024;
    let mut r = http.get(ATUALIZACAO).header("range", format!("bytes={NO_ZIP}-{fim}")).send().await.map_err(|e| format!("rede: {e}"))?;
    if r.status().as_u16() != 206 { return Err(format!("o servidor respondeu {}", r.status())); }
    let mut v: Vec<u8> = Vec::with_capacity(APERTADO + 1025);
    let mut dito = 0;
    while let Some(c) = r.chunk().await.map_err(|e| format!("rede: {e}"))? {
        v.extend_from_slice(&c);
        if v.len() > APERTADO + 4096 { return Err("veio mais do que o pedido".into()); }
        let pct = (v.len() * 100 / APERTADO).min(99) as u8;
        if pct > dito {
            dito = pct;
            estado().fase = Fase::Baixando(pct);
            crate::wake::notify();
        }
    }
    let v = do_zip(&v).ok_or("o arquivo das peças não confere")?;
    grava(para, &v).map_err(|e| format!("não deu para guardar: {e}"))
}

/// O nome de uma peça comprada, no servidor de avatares.
fn guid(id: &[u8; 16]) -> String {
    let h: String = id.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// As peças da descrição que não vieram com o console.
fn compradas(d: &Descricao) -> Vec<[u8; 16]> {
    d.itens().iter().map(|i| i.id).chain(d.tracos()).filter(|id| Descricao::do_pacote(id).is_none()).collect()
}

/// Onde a peça está no servidor: as dos jogos ficam na pasta do jogo, que é o fim do nome dela,
/// e as do próprio console na pasta dele.
fn enderecos(id: &[u8; 16]) -> [String; 4] {
    let g = guid(id);
    let jogo = &g[g.len() - 8..];
    ["avataritems/v2/", "avataritems/"].map(|m| format!("{jogo}/{m}")).into_iter().chain(["584d07d1/v2/", "584d07d1/"].map(String::from))
        .map(|p| format!("http://download.xboxlive.com/content/{p}{g}.bin")).collect::<Vec<_>>().try_into().unwrap_or_default()
}

/// O arquivo da peça, fora do envelope assinado em que ela vem.
fn sem_envelope(b: Vec<u8>) -> Option<Vec<u8>> {
    if b.starts_with(b"STRB") { return Some(b); }
    if !b.starts_with(b"YTGR") { return None; }
    let tam = u32::from_le_bytes(b.get(8..12)?.try_into().ok()?) as usize;
    let d = b.get(16usize.checked_add(tam)?..)?;
    d.starts_with(b"STRB").then(|| d.to_vec())
}

/// Uma peça comprada. O servidor só atende sem criptografia; o arquivo é lido com limites e só
/// vira desenho.
async fn baixa_peca(http: &reqwest::Client, id: &[u8; 16]) -> Option<Vec<u8>> {
    const LIMITE: usize = 8 << 20;
    for url in enderecos(id) {
        let Ok(mut r) = http.get(url).send().await else { continue };
        if !r.status().is_success() { continue; }
        let mut v = Vec::new();
        while let Ok(Some(c)) = r.chunk().await {
            v.extend_from_slice(&c);
            if v.len() > LIMITE { return None; }
        }
        if let Some(v) = sem_envelope(v) { return Some(v); }
    }
    None
}

/// O avatar dentro da resposta do Xbox: os bytes do console, em base64 (ou em hexadecimal).
fn da_resposta(b: &[u8]) -> Option<Descricao> {
    fn procura(v: &serde_json::Value) -> Option<Descricao> {
        match v {
            serde_json::Value::String(s) => do_hexa(s).or_else(|| do_base64(s)),
            serde_json::Value::Array(a) => a.iter().find_map(procura),
            serde_json::Value::Object(o) => o.values().find_map(procura),
            _ => None,
        }
    }
    match serde_json::from_slice(b) {
        Ok(v) => procura(&v),
        Err(_) => std::str::from_utf8(b).ok().and_then(do_hexa).or_else(|| Descricao::le(b)),
    }
}

fn do_base64(s: &str) -> Option<Descricao> {
    use base64::Engine;
    Descricao::le(&base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()?)
}

fn do_hexa(s: &str) -> Option<Descricao> {
    let s = s.trim();
    let s = s.strip_prefix("0x").unwrap_or(s).as_bytes();
    if s.len() < Descricao::TAMANHO * 2 { return None; }
    let um = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let v: Option<Vec<u8>> = s[..Descricao::TAMANHO * 2].chunks(2).map(|c| Some(um(c[0])? << 4 | um(c[1])?)).collect();
    Descricao::le(&v?)
}

/// O avatar da conta do Xbox: só leitura.
async fn da_rede(http: &reqwest::Client, xauth: &str) -> Result<Option<Descricao>, String> {
    let r = http.get("https://avatarservices.xboxlive.com/users/me/avatar/manifest").header("authorization", xauth).header("x-xbl-contract-version", "1")
        .header("accept", "application/json").send().await.map_err(|e| format!("rede: {e}"))?;
    match r.status().as_u16() {
        200 => {}
        404 | 204 => return Ok(None),
        s => return Err(format!("o Xbox respondeu {s}")),
    }
    let b = r.bytes().await.map_err(|e| format!("rede: {e}"))?;
    Ok(da_resposta(&b))
}

/* ------------------------------------------------------------------ */
/* A linha que desenha                                                */
/* ------------------------------------------------------------------ */

/// O avatar guardado neste PC: o mudado aqui, o do editor recompilado ou o da conta.
fn do_disco(p: &Path) -> Option<Descricao> {
    let le = |p: PathBuf| Descricao::le(&std::fs::read(p).ok()?);
    le(p.join("meu.bin"))
        .or_else(|| le(PathBuf::from(std::env::var_os("USERPROFILE")?).join(r"Documents\JMstudios\userdata\Avatar\Manifest\avatar_manifest.bin")))
        .or_else(|| le(p.join("conta.bin")))
}

fn camera(p: &Pedido, alto: f32) -> Camera {
    match p.vista {
        // Medida por cima do quadro do console, com um avatar de pé nos dois.
        Vista::Festa => Camera { giro: 0.36 + p.giro, centro: [0.0, 0.75, 0.0], longe: 6.0, abre: 0.188, sobe: 0.2 },
        Vista::Corpo => Camera { giro: p.giro, centro: [0.0, alto * 0.5 - 0.02, 0.0], longe: 7.0, abre: 0.145, sobe: 0.1 },
        Vista::Rosto => Camera { giro: p.giro, centro: [0.0, alto - 0.24, 0.0], longe: 4.0, abre: 0.118, sobe: 0.04 },
    }
}

struct Oficina { pacote: Pacote, http: Option<reqwest::Client>, rt: tokio::runtime::Runtime, pasta: PathBuf, sem: HashSet<[u8; 16]>, animacoes: HashMap<u16, Option<Arc<Animacao>>> }

impl Oficina {
    fn da_peca(&self, id: &[u8; 16]) -> PathBuf { self.pasta.join("pecas").join(guid(id)) }

    /// Traz as peças compradas que faltam. Uma que o servidor não tem não é pedida de novo.
    fn busca(&mut self, d: &Descricao) {
        let Some(http) = self.http.clone() else { return };
        for id in compradas(d) {
            if self.sem.contains(&id) || self.da_peca(&id).exists() { continue; }
            let feito = self.rt.block_on(baixa_peca(&http, &id)).is_some_and(|b| grava(&self.da_peca(&id), &b).is_ok());
            if !feito { self.sem.insert(id); }
        }
    }

    /// Um arquivo estragado não derruba o app: fica sem avatar.
    fn monta(&self, d: &Descricao) -> Option<Figura> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Figura::monta(&self.pacote, d, &|id| std::fs::read(self.da_peca(id)).ok()))).ok().flatten()
    }
}

/// Abre o pacote das peças; na primeira vez, baixa. Fica tentando só quando pedem de novo.
fn abre_pacote(rt: &tokio::runtime::Runtime, http: Option<&reqwest::Client>, pasta: &Path) -> Pacote {
    let arq = pasta.join("pecas-17559.bin");
    loop {
        if std::fs::metadata(&arq).is_ok_and(|m| m.len() == INTEIRO as u64) {
            if let Some(p) = Pacote::abre(&arq, PORTUGUES) { return p; }
        }
        estado().fase = Fase::Baixando(0);
        crate::wake::notify();
        let feito = http.ok_or("sem rede".to_string()).and_then(|h| rt.block_on(baixa_pacote(h, &arq)));
        if feito.is_ok() { if let Some(p) = Pacote::abre(&arq, PORTUGUES) { return p; } }
        if let Err(e) = feito { eprintln!("avatar: {e}"); }
        let mut e = estado();
        (e.fase, e.de_novo) = (Fase::Falhou, false);
        crate::wake::notify();
        while !e.de_novo { e = ACORDA.wait(e).unwrap_or_else(|e| e.into_inner()); }
    }
}

/// O avatar da conta, pedido uma vez por vez que o app abre.
fn pergunta_a_conta(tx: std::sync::mpsc::Sender<Descricao>, pasta: PathBuf) {
    let _ = std::thread::Builder::new().name("avatar-conta".into()).spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        let Some(http) = cliente() else { return };
        let achado = rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.map_err(|e| e.to_string())?;
            let Some(xauth) = xauth else { return Ok(None) };
            da_rede(&http, &xauth).await
        });
        match achado {
            Ok(Some(d)) => {
                let _ = grava(&pasta.join("conta.bin"), d.bytes());
                let _ = tx.send(d);
                ACORDA.notify_all();
            }
            Ok(None) => {}
            Err(e) => eprintln!("avatar: {e}"),
        }
    });
}

/// De quanto em quanto tempo sai um quadro. PARADA, A TELA SÓ SE REDESENHA QUANDO ELE CHEGA: a
/// vinte por segundo, a página inteira andava a vinte. Num processador que não dá conta, ele nunca
/// ocupa mais de metade do tempo.
fn compasso(levou: Duration) -> Duration { (levou * 2).max(Duration::from_micros(16_600)) }

fn linha() {
    crate::prioridade::abaixo_da_tela();
    let Some(pasta) = pasta() else { estado().fase = Fase::Falhou; return };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { estado().fase = Fase::Falhou; return };
    let http = cliente();
    let pacote = abre_pacote(&rt, http.as_ref(), &pasta);
    let guarda = Arc::new(Guarda::de(&pacote));
    let (tx, da_conta) = std::sync::mpsc::channel();
    let guardado = do_disco(&pasta);
    {
        let mut e = estado();
        e.da_conta = std::fs::read(pasta.join("conta.bin")).ok().and_then(|b| Descricao::le(&b));
        // Sem avatar nenhum, um do console: sempre o mesmo neste PC.
        let semente = std::env::var("USERNAME").unwrap_or_default().bytes().fold(7u64, |a, b| a.wrapping_mul(131).wrapping_add(b as u64));
        e.quem = Some(guardado.unwrap_or_else(|| guarda.padrao(semente & 1 == 1, semente, None)));
        (e.vez, e.guarda, e.fase) = (1, Some(guarda), Fase::Pronto);
    }
    pergunta_a_conta(tx, pasta.clone());
    let mut of = Oficina { pacote, http, rt, pasta, sem: HashSet::new(), animacoes: HashMap::new() };
    let mut img = Imagem::nova(L, A);
    let mut sobra: Vec<u8> = Vec::new();
    let mut ator: Option<Ator> = None;
    let (mut vestida, mut de_antes) = (0u64, None::<Pedido>);
    // O relógio da animação só anda enquanto ela está à vista.
    let (mut t, mut antes) = (0.0f32, Instant::now());
    loop {
        if let Ok(d) = da_conta.try_recv() {
            let mut e = estado();
            if !of.pasta.join("meu.bin").exists() && e.quem.as_ref() != Some(&d) { (e.quem, e.vez) = (Some(d.clone()), e.vez + 1); }
            e.da_conta = Some(d);
        }
        let (pedido, vez, quem, gesto) = {
            let mut e = estado();
            // Sem ninguém olhando, ou parado sem nada novo: dorme.
            if e.pedido.is_none() || !e.pedido.is_some_and(|p| p.vivo) && e.pedido == de_antes && e.vez == vestida {
                if e.pedido.is_none() { de_antes = None; }
                drop(ACORDA.wait_timeout(e, Duration::from_secs(5)));
                antes = Instant::now();
                continue;
            }
            let Some(p) = e.pedido else { continue };
            (p, e.vez, if e.vez != vestida { e.quem.clone() } else { None }, e.gesto.take())
        };
        if let Some(d) = quem {
            // Primeiro com o que há no disco; as peças que faltam chegam depois.
            let falta = compradas(&d).iter().any(|id| !of.sem.contains(id) && !of.da_peca(id).exists());
            if falta { of.busca(&d); }
            match (of.monta(&d), &mut ator) {
                (Some(f), Some(a)) => a.troca(f),
                (Some(f), None) => ator = Some(Ator::novo(f, 0x9E37 ^ std::process::id())),
                (None, _) => eprintln!("avatar: a descrição não abriu"),
            }
            vestida = vez;
        }
        let Some(a) = &mut ator else { de_antes = Some(pedido); continue };
        if let Some(g) = gesto { a.faz(g); } else if de_antes.is_none() && pedido.vista == Vista::Festa && pedido.vivo { a.chega(); }
        let agora = Instant::now();
        if pedido.vivo { t += (agora - antes).as_secs_f32().min(0.1); }
        antes = agora;
        let Oficina { pacote, animacoes, .. } = &mut of;
        let (pose, rosto) = a.em(t, &mut |n| animacoes.entry(n).or_insert_with(|| Animacao::abre(&pacote.arquivo(n as usize)?).map(Arc::new)).clone());
        img.limpa();
        a.figura.pinta(&pose, rosto, &camera(&pedido, a.figura.alto), if pedido.vista == Vista::Rosto { 0.0 } else { 0.35 }, &mut img);
        de_antes = Some(pedido);
        // A cópia é feita antes da trava, e o quadro que ninguém pegou volta para ser reusado: a tela
        // espera por ela a cada quadro, e esta linha tem menos prioridade do que a tela.
        sobra.clear();
        sobra.extend_from_slice(&img.px);
        {
            let mut e = estado();
            if e.pedido.is_some() { sobra = e.quadro.replace(std::mem::take(&mut sobra)).or(e.usado.take()).unwrap_or_default(); }
        }
        crate::wake::notify();
        std::thread::sleep(compasso(agora.elapsed()).saturating_sub(agora.elapsed()));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_resposta_do_xbox_vira_avatar() {
        let mut b = vec![0u8; Descricao::TAMANHO];
        // Uma peça vestida, no primeiro lugar das coisas.
        b[0x120..0x130].copy_from_slice(&[0, 0, 0, 2, 0, 1, 0, 2, 0xC1, 0xC8, 0xF1, 0x09, 0xA1, 0x9C, 0xB2, 0xE0]);
        b[0x131] = 2;
        let h: String = b.iter().map(|b| format!("{b:02X}")).collect();
        for r in [format!(r#"{{"titulo":"x","avatarManifest":"{h}"}}"#), format!(r#"{{"users":[{{"m":"0x{h}"}}]}}"#), h.clone()] {
            let d = da_resposta(r.as_bytes()).expect("o avatar");
            assert_eq!(d.bytes(), &b[..]);
            assert!(d.mulher() && compradas(&d).is_empty());
        }
        // Como a conta responde: em base64, com números soltos entre os traços.
        b[0x8C..0x90].copy_from_slice(&[0x3F, 0x80, 0, 0]);
        let b64 = { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(&b) };
        let d = da_resposta(format!(r#"{{"manifest":{{"manifest":"{b64}","xuid":"1","filtered":false}}}}"#).as_bytes()).expect("o avatar");
        assert_eq!(d.bytes(), &b[..]);
        assert!(d.tracos().is_empty() && compradas(&d).is_empty());
        for r in ["{}", r#"{"avatarManifest":""}"#, "", "<html>", &format!(r#"{{"m":"{}"}}"#, "zz".repeat(1000)), &format!(r#"{{"m":"{}"}}"#, "00".repeat(1000))] { assert!(da_resposta(r.as_bytes()).is_none(), "{r:.40}"); }
    }

    #[test]
    fn o_nome_da_peca_comprada_e_o_do_servidor() {
        let id = [0, 0, 0, 0x40, 0, 1, 0, 3, 0xC1, 0xC8, 0xF1, 0x09, 0xA1, 0x9C, 0xB2, 0xE1];
        assert_eq!(guid(&id), "00000040-0001-0003-c1c8-f109a19cb2e1");
        assert_eq!(enderecos(&id)[0], "http://download.xboxlive.com/content/a19cb2e1/avataritems/v2/00000040-0001-0003-c1c8-f109a19cb2e1.bin");
        assert!(enderecos(&id)[2].contains("/584d07d1/v2/"));
        let envelope = [b"YTGR\x01\0\0\0\x04\0\0\0\0\0\0\0abcdSTRBresto".as_slice()].concat();
        assert_eq!(sem_envelope(envelope).as_deref(), Some(b"STRBresto".as_slice()));
        for b in [b"YTGR".to_vec(), b"YTGR\x01\0\0\0\xff\xff\xff\xff\0\0\0\0".to_vec(), b"<html>".to_vec()] { assert!(sem_envelope(b).is_none()); }
    }

    #[test]
    fn sessenta_por_segundo_e_nunca_mais_de_metade_do_processador() {
        assert_eq!(compasso(Duration::from_millis(4)), Duration::from_micros(16_600));
        assert_eq!(compasso(Duration::from_millis(30)), Duration::from_millis(60));
    }

    #[test]
    fn um_pedaco_errado_do_zip_nao_passa() {
        assert!(do_zip(b"").is_none());
        assert!(do_zip(b"PK\x03\x04").is_none());
        assert!(do_zip(&[b"PK\x03\x04".as_slice(), &[0xFF; 400]].concat()).is_none());
    }

    #[test]
    #[ignore = "usa a rede e a conta guardada; so le"]
    fn o_avatar_da_conta() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let xauth = crate::xbox_windows::renovar().await.unwrap().expect("sem conta guardada");
            let http = cliente().unwrap();
            for versao in ["1", "2", "3", "4"] {
                let r = http.get("https://avatarservices.xboxlive.com/users/me/avatar/manifest").header("authorization", &xauth).header("x-xbl-contract-version", versao).header("accept", "application/json").send().await.unwrap();
                let (s, tipo) = (r.status(), r.headers().get("content-type").cloned());
                let b = r.bytes().await.unwrap();
                println!("contrato {versao}: {s} {tipo:?} {} bytes, começa com {:?}", b.len(), String::from_utf8_lossy(&b[..b.len().min(80)]));
                if let Some(d) = da_resposta(&b) {
                    println!("  avatar: {} itens, {} traços, comprados {:?}", d.itens().len(), d.tracos().len(), compradas(&d).iter().map(guid).collect::<Vec<_>>());
                    for id in compradas(&d) { println!("  {} -> {:?} bytes", guid(&id), baixa_peca(&http, &id).await.map(|b| b.len())); }
                    std::fs::write("E:/vtmp/avatar/conta.bin", d.bytes()).unwrap();
                    break;
                }
            }
        });
    }

    /// Quanto um quadro ocupa do processador, com o avatar e as peças deste PC. Só lê.
    #[test]
    #[ignore = "usa o avatar guardado neste PC"]
    fn quanto_custa_um_quadro() {
        let pasta = pasta().unwrap();
        let pacote = Pacote::abre(&pasta.join("pecas-17559.bin"), PORTUGUES).unwrap();
        let of = Oficina { pacote, http: None, rt: tokio::runtime::Builder::new_current_thread().build().unwrap(), sem: HashSet::new(), animacoes: HashMap::new(), pasta: pasta.clone() };
        let f = of.monta(&do_disco(&pasta).unwrap()).unwrap();
        println!("{} triângulos", f.triangulos());
        let (mut ator, mut img, mut animacoes) = (Ator::novo(f, 7), Imagem::nova(L, A), HashMap::new());
        for vista in [Vista::Festa, Vista::Corpo, Vista::Rosto] {
            let p = Pedido { giro: 0.0, vista, vivo: true };
            let mut v: Vec<[f32; 2]> = (0..240).map(|k| {
                let (pose, rosto) = ator.em(k as f32 / 60.0, &mut |n: u16| animacoes.entry(n).or_insert_with(|| Animacao::abre(&of.pacote.arquivo(n as usize)?).map(Arc::new)).clone());
                let t = Instant::now();
                img.limpa();
                ator.figura.pinta(&pose, rosto, &camera(&p, ator.figura.alto), if vista == Vista::Rosto { 0.0 } else { 0.35 }, &mut img);
                let pintou = t.elapsed().as_secs_f32() * 1000.0;
                let t = Instant::now();
                std::hint::black_box(img.px.clone());
                let copiou = t.elapsed().as_secs_f32() * 1000.0;
                // Em faixas ou de uma vez só, a imagem é a mesma.
                if k % 40 == 0 {
                    let mut inteira = Imagem::nova(L, A);
                    ator.figura.pinta_em(A, &pose, rosto, &camera(&p, ator.figura.alto), if vista == Vista::Rosto { 0.0 } else { 0.35 }, &mut inteira);
                    assert!(inteira.px == img.px, "{vista:?} {k}");
                    if let Some(d) = std::env::var_os("AVATAR_FOTOS") { std::fs::write(Path::new(&d).join(format!("{vista:?}-{k}.raw")), &img.px).unwrap(); }
                }
                [pintou, copiou]
            }).collect();
            v.sort_by(|a, b| a[0].total_cmp(&b[0]));
            println!("{vista:?}: meio {:.2} ms, 95% {:.2} ms, pior {:.2} ms; cópia {:.2} ms", v[120][0], v[228][0], v[239][0], v.iter().map(|x| x[1]).sum::<f32>() / 240.0);
        }
    }

    #[test]
    #[ignore = "baixa 14 MB da Microsoft"]
    fn o_pacote_vem_da_microsoft() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let p = std::env::temp_dir().join(format!("tungsten-avatar-{}", std::process::id())).join("p.bin");
        rt.block_on(baixa_pacote(&cliente().unwrap(), &p)).unwrap();
        assert!(Pacote::abre(&p, PORTUGUES).unwrap().pecas.len() > 1200);
        std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
