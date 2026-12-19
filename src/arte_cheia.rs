//! A ARTE EM TELA CHEIA DO INÍCIO (LB e RB): a arte larga da Steam no tamanho grande
//! (3840×1240), recortada em 16:9 e entregue em 2560×1440.
//!
//! A arte que a Home já tem na placa (1536×496) entra primeiro, na hora; esta chega por cima
//! dela quando termina de baixar e decodificar. Só o último pedido vale: quem passa depressa
//! por cinco jogos não espera os quatro do meio. Parada, a thread adianta os vizinhos para o
//! disco, e a próxima troca não depende da rede.
//!
//! NO TEMA PS5ISH O FUNDO VEM DE ONDE O PLAYNITE O BUSCA para o tema, na mesma ordem do
//! `BackgroundSource.Image` (o padrão do plugin da Steam, `SteamShared/MetadataProvider.cs`):
//! o `page.bg.jpg` da página da loja, depois o `page_bg_generated.jpg` (os dois só abaixo de
//! 10 MB), e só então a arte larga. Cobre a tela centrado na largura e preso no alto, como o
//! `PART_ImageBackground` do tema (`HorizontalAlignment="Center" VerticalAlignment="Top"`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub const W: u32 = 2560;
pub const H: u32 = 1440;
/// De onde sai o recorte: as artes da Steam deixam a esquerda livre para o logotipo.
const FOCO_X: f32 = 0.66;
const LIMITE: usize = 24 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedido {
    pub appid: u32,
    /// A primeira captura da loja, para o jogo que não tem arte larga.
    pub captura: Option<String>,
    /// Os jogos ao lado, para adiantar.
    pub vizinhos: Vec<u32>,
    /// O fundo do PS5ish, como o Playnite o busca (ver o topo do arquivo).
    pub playnite: bool,
}

pub struct Servico {
    tx: mpsc::Sender<Pedido>,
    rx: mpsc::Receiver<(u32, Vec<u8>)>,
    atual: u32,
    playnite: bool,
    com_captura: bool,
    entregue: std::cell::Cell<bool>,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-arte".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx, atual: 0, playnite: false, com_captura: false, entregue: Default::default() }
    }

    pub fn pedir(&mut self, pedido: Pedido) {
        // A ficha pode chegar depois do pedido, e com ela a captura: vale pedir de novo.
        let chegou_captura = pedido.captura.is_some() && !self.com_captura && !self.entregue.get();
        if pedido.appid != 0 && (pedido.appid != self.atual || pedido.playnite != self.playnite || chegou_captura) {
            self.atual = pedido.appid;
            self.playnite = pedido.playnite;
            self.com_captura = pedido.captura.is_some();
            self.entregue.set(false);
            let _ = self.tx.send(pedido);
        }
    }

    /// Saiu da tela cheia: voltar ao mesmo jogo pede de novo.
    pub fn esquecer(&mut self) {
        self.atual = 0;
    }

    /// A imagem pronta do jogo pedido: (appid, BGRA de W×H).
    pub fn pronta(&self) -> Option<(u32, Vec<u8>)> {
        let pronta = self.rx.try_iter().filter(|(a, _)| *a == self.atual).last();
        if pronta.is_some() { self.entregue.set(true); }
        pronta
    }
}

/// Os endereços, na ordem em que valem, e o maior tamanho aceito de cada um.
fn enderecos(appid: u32, playnite: bool) -> Vec<(String, usize)> {
    if playnite {
        // Os mesmos do Playnite, letra por letra.
        let base = format!("https://steamcdn-a.akamaihd.net/steam/apps/{appid}");
        return vec![
            (format!("{base}/page.bg.jpg"), PAGINA_ATE),
            (format!("{base}/page_bg_generated.jpg"), PAGINA_ATE),
            (format!("{base}/library_hero.jpg"), LIMITE),
        ];
    }
    let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    vec![(format!("{base}/library_hero_2x.jpg"), LIMITE), (format!("{base}/library_hero.jpg"), LIMITE)]
}

/// O Playnite só fica com o fundo da página abaixo disto (`Content-Length < 10000000`).
const PAGINA_ATE: usize = 10_000_000 - 1;

fn rodar(pedidos: mpsc::Receiver<Pedido>, manda: mpsc::Sender<(u32, Vec<u8>)>) {
    crate::covers::init_com();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let mut proximo = None;
    while let Some(pedido) = proximo.take().or_else(|| pedidos.recv().ok()) {
        let pedido: Pedido = pedidos.try_iter().last().unwrap_or(pedido);
        let bytes = rt.block_on(arte(&cliente, &pasta, pedido.appid, pedido.captura.as_deref(), pedido.playnite));
        let (fx, fy) = if pedido.playnite { (0.5, 0.0) } else { (FOCO_X, 1.0 / 3.0) };
        if let Some(bgra) = bytes.and_then(|b| recortar(&b, fx, fy)) {
            if manda.send((pedido.appid, bgra)).is_err() {
                return;
            }
            crate::wake::notify();
        }
        for vizinho in &pedido.vizinhos {
            // Chegou outro pedido: ele vem antes.
            proximo = pedidos.try_iter().last();
            if proximo.is_some() {
                break;
            }
            let _ = rt.block_on(arte(&cliente, &pasta, *vizinho, None, pedido.playnite));
        }
    }
}

/// Quanto vale a marca "a loja não tem esta arte" (ver `covers::marcar_falta`).
///
/// ELA VALIA PARA SEMPRE: o jogo visto antes de a loja ter a arte larga ou o logotipo (o
/// lançamento novo, que ganha a arte perto da estreia) ficava sem ela de vez, porque nada
/// apagava a marca. Vencida, a loja é perguntada de novo, uma vez por semana no máximo.
pub(crate) const SEM_ARTE_VALE: Duration = Duration::from_secs(7 * 24 * 3600);

/// A marca de "não tem" deste arquivo ainda vale? Relógio para trás conta como vencida.
pub(crate) fn marca_valendo(arquivo: &Path) -> bool {
    std::fs::metadata(arquivo).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|idade| idade < SEM_ARTE_VALE)
}

/// O que `midia` guarda de uma arte (a larga, o fundo, o logotipo).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoDisco {
    Arte(Vec<u8>),
    /// A loja respondeu há menos de `SEM_ARTE_VALE` que não tem.
    Falta,
    /// Nada guardado, a marca vencida, ou a vazia das versões antigas: as que só perguntavam
    /// pelos endereços fixos, e marcavam sem arte o jogo novo (o do caminho com hash) que tem.
    Perguntar,
}

pub(crate) fn no_disco(arquivo: &Path) -> NoDisco {
    match std::fs::read(arquivo) {
        Ok(b) if crate::covers::e_marca_de_falta(&b) => if marca_valendo(arquivo) { NoDisco::Falta } else { NoDisco::Perguntar },
        Ok(b) if !b.is_empty() => NoDisco::Arte(b),
        _ => NoDisco::Perguntar,
    }
}

/// Os bytes da arte, do disco ou da rede. A que a loja não tem fica marcada (ver
/// `covers::marcar_falta`), para não ser pedida a cada passada (por `SEM_ARTE_VALE`).
pub(crate) async fn arte(cliente: &reqwest::Client, pasta: &Path, appid: u32, captura: Option<&str>, playnite: bool) -> Option<Vec<u8>> {
    let arquivo = pasta.join(format!("{}-{appid}.jpg", if playnite { "fundo" } else { "arte" }));
    match no_disco(&arquivo) {
        NoDisco::Arte(b) => return Some(b),
        // A loja disse há pouco que não tem: direto para a captura.
        NoDisco::Falta => {}
        NoDisco::Perguntar => match buscar(cliente, appid, playnite).await {
            Busca::Achou(b) => {
                let parcial = arquivo.with_extension("parcial");
                if std::fs::write(&parcial, &b).is_ok() {
                    let _ = std::fs::rename(&parcial, &arquivo);
                }
                return Some(b);
            }
            Busca::NaoTem => crate::covers::marcar_falta(&arquivo),
            // A rede falhou: não quer dizer que a arte não existe.
            Busca::SemResposta => return None,
        },
    }
    baixar(cliente, captura?, LIMITE).await.ok()
}

#[derive(Debug, PartialEq, Eq)]
enum Busca {
    Achou(Vec<u8>),
    NaoTem,
    SemResposta,
}

/// O que perguntar à loja quando nenhum endereço fixo existe, na mesma ordem deles: no tema,
/// o fundo da página cru (o `page.bg.jpg` de hoje), o gerado e a arte larga.
fn na_loja(playnite: bool) -> &'static [(&'static str, usize)] {
    if playnite {
        &[("raw_page_background", PAGINA_ATE), ("page_background", PAGINA_ATE), ("library_hero", LIMITE)]
    } else {
        &[("library_hero_2x", LIMITE), ("library_hero", LIMITE)]
    }
}

/// Os endereços fixos primeiro, como sempre (no tema, os do Playnite letra por letra). SÓ
/// QUANDO TODOS RESPONDEM QUE NÃO EXISTE, os que a loja dá para o jogo: o lançamento novo
/// só tem arte no caminho com hash (ver `steam::artes_da_loja`), e o Playnite, que só
/// conhece os fixos, fica sem fundo nenhum nesse jogo.
async fn buscar(cliente: &reqwest::Client, appid: u32, playnite: bool) -> Busca {
    let pedidas = na_loja(playnite);
    let chaves: Vec<&str> = pedidas.iter().map(|(chave, _)| *chave).collect();
    buscar_em(cliente, &enderecos(appid, playnite), pedidas, || crate::steam::arte_na_loja(cliente, appid, &chaves)).await
}

/// O caminho de `buscar`, com os endereços fixos e a pergunta à loja vindos de fora.
async fn buscar_em<F, P>(cliente: &reqwest::Client, fixos: &[(String, usize)], pedidas: &[(&str, usize)], loja: F) -> Busca
where
    F: FnOnce() -> P,
    P: std::future::Future<Output = Result<Vec<Option<String>>, ()>>,
{
    for (url, ate) in fixos {
        match baixar(cliente, url, *ate).await {
            Ok(b) => return Busca::Achou(b),
            Err(true) => {}
            Err(false) => return Busca::SemResposta,
        }
    }
    let Ok(achadas) = loja().await else { return Busca::SemResposta };
    for (url, (_, ate)) in achadas.iter().zip(pedidas) {
        let Some(url) = url else { continue };
        match baixar(cliente, url, *ate).await {
            Ok(b) => return Busca::Achou(b),
            Err(true) => {}
            Err(false) => return Busca::SemResposta,
        }
    }
    Busca::NaoTem
}

/// `Err(true)`: a loja respondeu que não existe (ou passa de `ate`, que conta igual: vale o
/// próximo endereço).
async fn baixar(cliente: &reqwest::Client, url: &str, ate: usize) -> Result<Vec<u8>, bool> {
    let r = cliente.get(url).send().await.map_err(|_| false)?;
    if !r.status().is_success() {
        return Err(matches!(r.status().as_u16(), 403 | 404));
    }
    if r.content_length().is_some_and(|n| n as usize > ate) {
        return Err(true);
    }
    let b = r.bytes().await.map_err(|_| false)?;
    if b.len() > ate {
        return Err(true);
    }
    (!b.is_empty()).then(|| b.to_vec()).ok_or(false)
}

/// O tamanho em que a imagem inteira cobre W×H sem deformar, e o canto do recorte: `fx` e
/// `fy` dizem que parte da sobra fica à esquerda e em cima.
fn cobrir(w: u32, h: u32, fx: f32, fy: f32) -> (u32, u32, u32, u32) {
    let k = (W as f64 / w as f64).max(H as f64 / h as f64);
    let (tw, th) = (((w as f64 * k).round() as u32).max(W), ((h as f64 * k).round() as u32).max(H));
    (tw, th, ((tw - W) as f32 * fx) as u32, ((th - H) as f32 * fy) as u32)
}

fn recortar(bytes: &[u8], fx: f32, fy: f32) -> Option<Vec<u8>> {
    let (w, h) = crate::covers::image_size(bytes).ok().filter(|(w, h)| *w > 0 && *h > 0)?;
    // Uma imagem comprida demais ampliaria para centenas de megabytes.
    if w / h > 6 || h / w > 3 {
        return None;
    }
    let (tw, th, x0, y0) = cobrir(w, h, fx, fy);
    let rgba = crate::covers::decode_to_rgba(bytes, tw, th).ok()?;
    let mut bgra = vec![255u8; (W * H * 4) as usize];
    for y in 0..H as usize {
        let de = ((y0 as usize + y) * tw as usize + x0 as usize) * 4;
        let linha = &rgba[de..de + W as usize * 4];
        for (d, s) in bgra[y * W as usize * 4..].chunks_exact_mut(4).zip(linha.chunks_exact(4)) {
            d[..3].copy_from_slice(&[s[2], s[1], s[0]]);
        }
    }
    Some(bgra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_recorte_cobre_a_tela_sem_deformar_nem_sair_da_imagem() {
        for (w, h) in [(3840, 1240), (1920, 620), (1920, 1080), (1280, 720), (2560, 1440), (600, 900), (1, 1), (3840, 2160)] {
            for (fx, fy) in [(FOCO_X, 1.0 / 3.0), (0.5, 0.0), (1.0, 1.0)] {
                let (tw, th, x, y) = cobrir(w, h, fx, fy);
                assert!(tw >= W && th >= H && x + W <= tw && y + H <= th, "{w}x{h}: {tw}x{th} em {x},{y}");
                let torto = (tw as f64 / th as f64) / (w as f64 / h as f64);
                assert!((torto - 1.0).abs() < 0.01, "{w}x{h} deformou {torto}");
            }
        }
        assert_eq!(cobrir(1920, 1080, FOCO_X, 1.0 / 3.0), (W, H, 0, 0));
        // O fundo da página (1438×810) cobre a tela inteira; mais alto que 16:9, fica preso no alto.
        assert_eq!(cobrir(1438, 810, 0.5, 0.0).2, 0);
        assert_eq!(cobrir(1920, 1200, 0.5, 0.0).3, 0);
    }

    #[test]
    fn a_marca_de_sem_arte_vence() {
        let dir = std::env::temp_dir().join(format!("vitrine-teste-marca-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let marca = dir.join("arte-1.jpg");
        assert!(!marca_valendo(&marca), "sem marca não há resposta guardada");
        crate::covers::marcar_falta(&marca);
        assert!(marca_valendo(&marca), "a resposta de agora vale");
        let velha = std::time::SystemTime::now() - SEM_ARTE_VALE - Duration::from_secs(60);
        std::fs::File::options().write(true).open(&marca).unwrap().set_modified(velha).unwrap();
        assert!(!marca_valendo(&marca), "a de mais de uma semana venceu: a loja é perguntada de novo");
        // A loja disse "não tem" outra vez: a marca gravada de novo renova o prazo. (Gravar
        // vazio por cima de vazio não mudava a data: ver `covers::marcar_falta`.)
        crate::covers::marcar_falta(&marca);
        assert!(marca_valendo(&marca));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_disco_separa_a_arte_da_marca_e_a_marca_velha() {
        let dir = std::env::temp_dir().join(format!("vitrine-teste-disco-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("arte-4115450.jpg");
        assert_eq!(no_disco(&f), NoDisco::Perguntar, "nada guardado");
        // A marca vazia de antes, como a do Phantom Blade Zero (16/12): gravada quando só os
        // endereços fixos eram perguntados. Não vale, nem novinha.
        std::fs::write(&f, b"").unwrap();
        assert_eq!(no_disco(&f), NoDisco::Perguntar);
        crate::covers::marcar_falta(&f);
        assert_eq!(no_disco(&f), NoDisco::Falta);
        let velha = std::time::SystemTime::now() - SEM_ARTE_VALE - Duration::from_secs(60);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(velha).unwrap();
        assert_eq!(no_disco(&f), NoDisco::Perguntar, "vencida");
        std::fs::write(&f, b"\xff\xd8\xff arte").unwrap();
        assert_eq!(no_disco(&f), NoDisco::Arte(b"\xff\xd8\xff arte".to_vec()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Um servidor de imagens de mentira: cada caminho com a sua resposta, o resto 404. Anota
    /// os caminhos pedidos, na ordem.
    fn servidor(rotas: Vec<(&'static str, u16, Vec<u8>)>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", ouvinte.local_addr().unwrap());
        let pedidos = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let anota = pedidos.clone();
        std::thread::spawn(move || {
            for conexao in ouvinte.incoming() {
                let Ok(mut c) = conexao else { continue };
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let caminho = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("").to_string();
                let (status, corpo) = rotas.iter().find(|(r, _, _)| *r == caminho).map_or((404, Vec::new()), |(_, s, c)| (*s, c.clone()));
                anota.lock().unwrap().push(caminho);
                let _ = c.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len()).as_bytes());
                let _ = c.write_all(&corpo);
            }
        });
        (base, pedidos)
    }

    /// A resposta da loja, já pronta.
    fn loja(r: Result<Vec<Option<String>>, ()>) -> impl FnOnce() -> std::future::Ready<Result<Vec<Option<String>>, ()>> {
        move || std::future::ready(r)
    }

    #[test]
    fn sem_endereco_fixo_a_arte_vem_de_onde_a_loja_diz() {
        let (base, pedidos) = servidor(vec![
            ("/1cd52ca8/library_hero.jpg", 200, b"arte com hash".to_vec()),
            ("/fixo-que-existe.jpg", 200, b"arte fixa".to_vec()),
            ("/grande.jpg", 200, vec![7u8; 64]),
            ("/quebrado.jpg", 500, Vec::new()),
        ]);
        let u = |c: &str| format!("{base}{c}");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let cliente = reqwest::Client::builder().no_proxy().build().unwrap();
        let buscar = |fixos: &[&str], resposta| {
            pedidos.lock().unwrap().clear();
            let fixos: Vec<(String, usize)> = fixos.iter().map(|c| (u(c), 32)).collect();
            rt.block_on(buscar_em(&cliente, &fixos, &[("library_hero_2x", 32), ("library_hero", 32)], loja(resposta)))
        };
        let caminhos = || pedidos.lock().unwrap().clone();

        // O Phantom Blade Zero: os fixos não existem, e a loja diz onde está.
        let achou = buscar(&["/page.bg.jpg", "/library_hero.jpg"], Ok(vec![Some(u("/1cd52ca8/library_hero_2x.jpg")), Some(u("/1cd52ca8/library_hero.jpg"))]));
        assert_eq!(achou, Busca::Achou(b"arte com hash".to_vec()));
        assert_eq!(caminhos(), ["/page.bg.jpg", "/library_hero.jpg", "/1cd52ca8/library_hero_2x.jpg", "/1cd52ca8/library_hero.jpg"], "os fixos primeiro, na ordem");

        // O fixo existe: a loja nem é perguntada (o tema fica com a do Playnite).
        let perguntou = std::cell::Cell::new(false);
        let achou = rt.block_on(buscar_em(&cliente, &[(u("/fixo-que-existe.jpg"), 32)], &[("library_hero", 32)], || {
            perguntou.set(true);
            std::future::ready(Ok(vec![None]))
        }));
        assert_eq!(achou, Busca::Achou(b"arte fixa".to_vec()));
        assert!(!perguntou.get());

        // A loja não tem nenhuma (ou só uma grande demais, que conta igual): aí sim, não tem.
        assert_eq!(buscar(&["/page.bg.jpg"], Ok(vec![None, None])), Busca::NaoTem);
        assert_eq!(buscar(&["/page.bg.jpg"], Ok(vec![Some(u("/grande.jpg")), None])), Busca::NaoTem);
        // Sem resposta da loja, ou um endereço quebrado, não se sabe: nada é marcado.
        assert_eq!(buscar(&["/page.bg.jpg"], Err(())), Busca::SemResposta);
        assert_eq!(buscar(&["/quebrado.jpg", "/fixo-que-existe.jpg"], Ok(vec![])), Busca::SemResposta);
        assert_eq!(caminhos(), ["/quebrado.jpg"]);
    }

    /// Com a marca valendo, a arte nem é pedida: vai direto para a captura. E a marca é sempre
    /// marca, nunca bytes de imagem.
    #[test]
    fn a_marca_valendo_pula_para_a_captura() {
        let (base, pedidos) = servidor(vec![("/captura.jpg", 200, b"captura".to_vec())]);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let cliente = reqwest::Client::builder().no_proxy().build().unwrap();
        let dir = std::env::temp_dir().join(format!("vitrine-teste-captura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::covers::marcar_falta(&dir.join("arte-7.jpg"));
        let captura = format!("{base}/captura.jpg");
        assert_eq!(rt.block_on(arte(&cliente, &dir, 7, Some(&captura), false)), Some(b"captura".to_vec()));
        assert_eq!(rt.block_on(arte(&cliente, &dir, 7, None, false)), None);
        assert_eq!(*pedidos.lock().unwrap(), ["/captura.jpg"]);
        // A arte guardada sai do disco, sem rede.
        std::fs::write(dir.join("fundo-7.jpg"), b"fundo guardado").unwrap();
        assert_eq!(rt.block_on(arte(&cliente, &dir, 7, Some(&captura), true)), Some(b"fundo guardado".to_vec()));
        assert_eq!(pedidos.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O Phantom Blade Zero, de verdade, com as marcas vazias que as versões antigas gravaram
    /// em 16/12: `cargo test phantom_blade_de_verdade -- --ignored`.
    #[test]
    #[ignore = "usa a rede"]
    fn phantom_blade_de_verdade() {
        crate::covers::init_com();
        let dir = std::env::temp_dir().join(format!("vitrine-teste-pbz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for nome in ["arte-4115450.jpg", "fundo-4115450.jpg"] {
            std::fs::write(dir.join(nome), b"").unwrap();
        }
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let cliente = reqwest::Client::builder().timeout(Duration::from_secs(25)).build().unwrap();
        for (playnite, nome, foco) in [(false, "arte-4115450.jpg", (FOCO_X, 1.0 / 3.0)), (true, "fundo-4115450.jpg", (0.5, 0.0))] {
            let bytes = rt.block_on(arte(&cliente, &dir, 4115450, None, playnite)).expect("a arte chegou");
            let (w, h) = crate::covers::image_size(&bytes).unwrap();
            println!("{nome}: {} bytes, {w}x{h}", bytes.len());
            assert_eq!(std::fs::read(dir.join(nome)).unwrap(), bytes, "guardada no lugar da marca velha");
            assert_eq!(recortar(&bytes, foco.0, foco.1).map(|b| b.len()), Some((W * H * 4) as usize));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_tema_o_fundo_segue_a_ordem_do_playnite() {
        let u = enderecos(292030, true);
        assert_eq!(u[0].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/page.bg.jpg");
        assert_eq!(u[1].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/page_bg_generated.jpg");
        assert_eq!(u[2].0, "https://steamcdn-a.akamaihd.net/steam/apps/292030/library_hero.jpg");
        assert!(u[0].1 < 10_000_000 && u[1].1 < 10_000_000);
        assert!(enderecos(292030, false)[0].0.ends_with("library_hero_2x.jpg"));
    }
}
