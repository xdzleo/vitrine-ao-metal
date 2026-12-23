//! A CAPA QUADRADA DO TEMA PS5ISH: a arte larga do jogo com o logotipo no meio.
//!
//! O DEFEITO: no Playnite o tema mostra a faixa do Início com capas quadradas, porque quem
//! usa o PS5ish troca as capas pelas quadradas (as do SteamGridDB), feitas como os ícones do
//! PS5: a arte do jogo e o nome por cima. Aqui a faixa recortava o meio da capa em pé da
//! Steam, e o nome, que fica no alto ou no pé dela, sumia (Balatro, Batman, Wukong...).
//!
//! A SAÍDA: o ícone do próprio PS5. A PlayStation Store dá, sem login, a imagem quadrada
//! oficial de cada jogo (a busca é pelo nome, e só vale nome igual: ver `escolher`). O jogo
//! que não saiu no PlayStation ganha uma montada do mesmo jeito com o que a Steam dá: o
//! `library_hero` (a arte larga, sem texto) cobre o quadrado, e o `logo.png` entra centrado
//! um pouco abaixo do meio, sobre uma sombra suave no pé. Sem nada disso, fica a capa de
//! sempre.
//!
//! A capa sai no formato das outras (512×768, BC7, no mesmo cache), com o quadrado no meio
//! da altura: o `UniformToFill` da faixa recorta exatamente ele, e a placa não sabe que ela
//! é diferente. Feita uma vez por jogo, numa thread de fundo.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

const W: usize = crate::covers::COVER_WIDTH as usize;
const H: usize = crate::covers::COVER_HEIGHT as usize;
/// O lado do quadrado e onde ele começa na altura.
const LADO: usize = W;
const TOPO: usize = (H - LADO) / 2;
/// Muda quando a receita muda: as capas velhas deixam de ser pedidas.
const VERSAO: &str = "ps5-quadrada-2";
/// A caixa do logotipo, em frações do lado, e a altura do centro dele.
const LOGO_LARGURA: f32 = 0.80;
const LOGO_ALTURA: f32 = 0.36;
const LOGO_CENTRO: f32 = 0.60;
/// De onde sai o recorte da arte larga: a Steam deixa a esquerda livre para o nome, e o
/// assunto costuma estar à direita do meio (ver `arte_cheia::FOCO_X`).
const FOCO_X: f32 = 0.6;

/// Quanto tempo vale a resposta "a loja não tem este jogo".
const SEM_CAPA: Duration = Duration::from_secs(14 * 24 * 3600);
/// Um ícone da loja tem de 1 a 3 MB.
const LIMITE: usize = 16 * 1024 * 1024;

pub fn chave(nome: &str) -> String {
    format!("{VERSAO}:{}", crate::steam::chave(nome))
}

/// A chave da arte quadrada que já vem pronta de um endereço.
pub fn chave_da_arte(url: &str) -> String {
    format!("{VERSAO}:arte:{url}")
}

/// Um jogo à vista: o nome, e o número da Steam (0 sem ele).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jogo {
    pub nome: String,
    pub appid: u32,
    /// O endereço da arte quadrada, quando já se sabe qual é: nada mais é procurado.
    pub arte: String,
}

pub struct Servico {
    tx: mpsc::Sender<Vec<Jogo>>,
    rx: mpsc::Receiver<()>,
}

impl Servico {
    pub fn start() -> Servico {
        let (tx, pedidos) = mpsc::channel();
        let (manda, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-capa-ps5".into()).spawn(move || rodar(pedidos, manda));
        Servico { tx, rx }
    }

    /// Os jogos à vista, na ordem em que aparecem.
    pub fn pedir(&self, jogos: Vec<Jogo>) {
        let _ = self.tx.send(jogos);
    }

    /// Alguma capa ficou pronta no disco desde a última pergunta?
    pub fn chegou(&self) -> bool {
        self.rx.try_iter().count() > 0
    }
}

fn rodar(pedidos: mpsc::Receiver<Vec<Jogo>>, manda: mpsc::Sender<()>) {
    crate::prioridade::abaixo_da_tela();
    crate::covers::init_com();
    let cache = crate::covers::Cache::open();
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|r| PathBuf::from(r).join("Vitrine").join("midia")) else { return };
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(25)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    // Quem já foi tentado nesta abertura (pronto ou sem arte) não é tentado de novo.
    let mut vistos = std::collections::HashSet::new();
    let mut proxima = None;
    while let Some(lista) = proxima.take().or_else(|| pedidos.recv().ok()) {
        let lista = pedidos.try_iter().last().unwrap_or(lista);
        for jogo in lista {
            crate::prioridade::ceder();
            let key = if jogo.arte.is_empty() { chave(&jogo.nome) } else { chave_da_arte(&jogo.arte) };
            if !vistos.insert(key.clone()) || cache.get_exists(&key) {
                continue;
            }
            let marca = pasta.join(format!("{}.semcapa", crate::covers::Cache::file_name(&key)));
            let ha_pouco = marca.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t < SEM_CAPA);
            if ha_pouco {
                continue;
            }
            let rgba = if !jogo.arte.is_empty() { rt.block_on(baixar(&cliente, &jogo.arte)).and_then(|b| quadrar(&b)) } else { match rt.block_on(da_playstation(&cliente, &jogo.nome)) {
                Ok(Some(icone)) => quadrar(&icone),
                // Não saiu no PlayStation (ou a loja não respondeu): a montada da Steam. Com a
                // loja fora do ar nada é gravado, e a próxima abertura tenta de novo.
                Ok(None) => {
                    let (montada, certeza) = montar(jogo.appid, |appid| {
                        let arte = rt.block_on(crate::arte_cheia::arte(&cliente, &pasta, appid, None, false));
                        let logo = arte.as_ref().and_then(|_| rt.block_on(crate::logo_jogo::logo(&cliente, &pasta, appid)));
                        (arte, logo)
                    }, &pasta);
                    // Só a resposta da loja marca "sem capa" por duas semanas. A rede caída
                    // no meio da montada não: a próxima abertura tenta de novo.
                    if montada.is_none() && certeza {
                        crate::covers::marcar_falta(&marca);
                    }
                    montada
                }
                Err(()) => None,
            } };
            if let Some(rgba) = rgba {
                if cache.put(&key, &crate::bc7::encode(&rgba, W, H)).is_ok() {
                    if manda.send(()).is_err() {
                        return;
                    }
                    crate::wake::notify();
                }
            }
            // Chegou outra lista: ela vem antes do resto desta.
            proxima = pedidos.try_iter().last();
            if proxima.is_some() {
                break;
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* O ícone da PlayStation Store                                       */
/* ------------------------------------------------------------------ */

/// O nome da loja sem o console pendurado: "ELDEN RING PS4 & PS5", "Grand Theft Auto V
/// (PlayStation®5)", "Cyberpunk 2077: Ultimate Edition (PS5)".
fn sem_console(nome: &str) -> String {
    let limpo: String = nome.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    let mut palavras: Vec<&str> = limpo.split_whitespace().collect();
    let e_console = |p: &str| matches!(p.trim_matches(['(', ')', ',']).to_ascii_lowercase().as_str(),
        "ps4" | "ps5" | "playstation4" | "playstation5" | "&" | "and" | "for" | "version" | "playstation" | "4" | "5");
    // Só corta se o rabo fala mesmo de um PlayStation: "Persona 5" e "FOR HONOR 4" ficam.
    let rabo = palavras.iter().rev().take_while(|p| e_console(p)).count();
    let inicio = palavras.len() - rabo;
    if let Some(k) = palavras[inicio..].iter().position(|p| p.trim_start_matches('(').to_ascii_lowercase().starts_with("ps") || p.trim_start_matches('(').to_ascii_lowercase().starts_with("playstation")) {
        let mut corte = inicio + k;
        if corte > 1 && palavras[corte - 1].trim_start_matches('(').eq_ignore_ascii_case("for") { corte -= 1; }
        if corte > 0 { palavras.truncate(corte); }
    }
    palavras.join(" ")
}

/// Na resposta da busca, o endereço do ícone do jogo com este nome exato. Havendo vários, o
/// de PS5 antes do de PS4, o jogo antes do pacote e o de hoje antes do relançamento clássico.
fn escolher(resposta: &serde_json::Value, nome: &str) -> Option<String> {
    let querido = crate::steam::chave(nome);
    if querido.is_empty() {
        return None;
    }
    let texto = |v: &serde_json::Value, c: &str| v.get(c).and_then(serde_json::Value::as_str).unwrap_or("").to_string();
    let mut melhor: Option<(i32, String)> = None;
    for item in resposta.get("links")?.as_array()? {
        let titulo = sem_console(&texto(item, "name"));
        if crate::steam::chave(&titulo) != querido {
            continue;
        }
        let consoles = item.get("playable_platform").map(|p| p.to_string()).unwrap_or_default();
        let mut nota = if consoles.contains("PS5") { 8 } else if consoles.contains("PS4") { 4 } else { continue };
        let id = texto(item, "id").to_ascii_uppercase();
        if texto(item, "game_contentType") == "Full Game" { nota += 2; }
        if id.contains("CLASSIC") { nota -= 6; }
        if id.contains("BUND") { nota -= 3; }
        if titulo.to_ascii_lowercase().contains("edition") { nota -= 3; }
        let imagens = item.get("images").and_then(serde_json::Value::as_array);
        // O tipo 10 é o ícone; 12 e 13 são as artes largas.
        let Some(url) = imagens.and_then(|l| l.iter().find(|i| i.get("type").and_then(serde_json::Value::as_u64) == Some(10)).or(l.first()))
            .map(|i| texto(i, "url")).filter(|u| u.starts_with("https://")) else { continue };
        if melhor.as_ref().is_none_or(|(n, _)| nota > *n) {
            melhor = Some((nota, url));
        }
    }
    melhor.map(|(_, url)| url)
}

async fn baixar(cliente: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let b = cliente.get(url).send().await.ok()?.error_for_status().ok()?.bytes().await.ok()?;
    (b.len() <= LIMITE).then(|| b.to_vec())
}

/// O ícone oficial. `Ok(None)`: a loja respondeu e não tem o jogo. `Err`: não deu para saber.
async fn da_playstation(cliente: &reqwest::Client, nome: &str) -> Result<Option<Vec<u8>>, ()> {
    // O nome inteiro primeiro; depois as formas mais curtas ("Attack on Titan 2 - A.O.T.2").
    let mut nomes = vec![nome.to_string()];
    for n in crate::steam::candidatos(nome) {
        if !nomes.iter().any(|m| crate::steam::chave(m) == crate::steam::chave(&n)) {
            nomes.push(n);
        }
    }
    for nome in nomes.iter().take(3) {
        // A busca se perde com pontuação: só letras, números, espaço e apóstrofo.
        let termo: String = nome.chars().filter(|c| !matches!(c, '™' | '®' | '©')).map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
        let termo = termo.split_whitespace().collect::<Vec<_>>().join(" ");
        if termo.is_empty() {
            continue;
        }
        for (modo, opcoes) in [("tumbler", "suggested_size=40&mode=game"), ("search", "size=60")] {
            let mut url = reqwest::Url::parse(&format!("https://store.playstation.com/store/api/chihiro/00_09_000/{modo}/US/en/999/?{opcoes}")).map_err(|_| ())?;
            url.path_segments_mut()?.pop_if_empty().push(&termo);
            let r = cliente.get(url).send().await.map_err(|_| ())?;
            if !r.status().is_success() {
                return Err(());
            }
            let corpo: serde_json::Value = r.json().await.map_err(|_| ())?;
            if let Some(url) = escolher(&corpo, nome) {
                let r = cliente.get(url).send().await.map_err(|_| ())?;
                let b = r.error_for_status().map_err(|_| ())?.bytes().await.map_err(|_| ())?;
                return if b.len() <= LIMITE { Ok(Some(b.to_vec())) } else { Ok(None) };
            }
        }
    }
    Ok(None)
}

/// O ícone no meio da altura da capa, com as bordas dele esticadas nas sobras.
fn quadrar(icone: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = crate::covers::image_size(icone).ok().filter(|(w, h)| *w >= 200 && *h >= 200 && *w <= 4096 && *h <= 4096)?;
    // Os ícones são quadrados; a arte que não for não serve.
    if w.abs_diff(h) * 20 > w.max(h) {
        return None;
    }
    let px = crate::covers::decode_to_rgba(icone, LADO as u32, LADO as u32).ok()?;
    let mut out = vec![0u8; W * H * 4];
    for y in 0..H {
        let sy = y.saturating_sub(TOPO).min(LADO - 1);
        out[y * W * 4..(y + 1) * W * 4].copy_from_slice(&px[sy * LADO * 4..(sy + 1) * LADO * 4]);
    }
    for p in out.chunks_exact_mut(4) {
        p[3] = 255;
    }
    Some(out)
}

/* ------------------------------------------------------------------ */
/* A montada com a arte da Steam                                      */
/* ------------------------------------------------------------------ */

/// A montada do jogo que não saiu no PlayStation, e se a falta dela é CERTA.
///
/// `buscar` traz a arte larga e o logotipo (do disco ou da rede). Faltando um dos dois, só é
/// certo que não há capa quando a loja respondeu que não tem: a marca no disco (ver
/// `arte_cheia::no_disco`). ANTES, qualquer falha valia como resposta, e um tropeço da rede
/// deixava o jogo sem a capa quadrada por quatorze dias.
fn montar(appid: u32, buscar: impl FnOnce(u32) -> (Option<Vec<u8>>, Option<Vec<u8>>), pasta: &std::path::Path) -> (Option<Vec<u8>>, bool) {
    if appid == 0 {
        return (None, true);
    }
    match buscar(appid) {
        (Some(arte), Some(logo)) => {
            let capa = compor(&arte, &logo);
            let certeza = capa.is_none();
            (capa, certeza)
        }
        _ => {
            // A marca vencida não conta: se a loja não foi perguntada de novo agora, não se sabe.
            let a_loja_disse = [format!("arte-{appid}.jpg"), format!("logo-{appid}.png")]
                .iter()
                .any(|nome| crate::arte_cheia::no_disco(&pasta.join(nome)) == crate::arte_cheia::NoDisco::Falta);
            (None, a_loja_disse)
        }
    }
}

/// A arte larga cobrindo o quadrado (e esticada nas sobras de cima e de baixo, que a faixa
/// não mostra), a sombra no pé e o logotipo. RGBA de W×H.
pub fn compor(arte: &[u8], logo: &[u8]) -> Option<Vec<u8>> {
    let (aw, ah) = crate::covers::image_size(arte).ok().filter(|(w, h)| *w > 0 && *h > 0 && *w <= 8192 && *h <= 8192)?;
    // A altura do quadrado; a largura, o que der (a arte é mais larga que alta).
    let k = (LADO as f32 / ah as f32).max(LADO as f32 / aw as f32);
    let (tw, th) = (((aw as f32 * k).round() as usize).max(LADO), ((ah as f32 * k).round() as usize).max(LADO));
    let fundo = crate::covers::decode_to_rgba(arte, tw as u32, th as u32).ok()?;
    let (x0, y0) = (((tw - LADO) as f32 * FOCO_X) as usize, (th - LADO) / 2);
    let mut out = vec![0u8; W * H * 4];
    for y in 0..H {
        let sy = y0 + y.saturating_sub(TOPO).min(LADO - 1);
        let de = (sy * tw + x0) * 4;
        out[y * W * 4..(y + 1) * W * 4].copy_from_slice(&fundo[de..de + W * 4]);
    }
    // A sombra: nada até 45% do lado, 40% mais escuro no pé, para o nome ler sobre qualquer arte.
    for y in 0..H {
        let v = (y as f32 - TOPO as f32) / LADO as f32;
        let t = ((v - 0.45) / 0.55).clamp(0.0, 1.0);
        let escuro = 1.0 - 0.4 * t * t * (3.0 - 2.0 * t);
        for p in out[y * W * 4..(y + 1) * W * 4].chunks_exact_mut(4) {
            for c in &mut p[..3] {
                *c = (*c as f32 * escuro) as u8;
            }
            p[3] = 255;
        }
    }
    assentar_logo(&mut out, logo)?;
    Some(out)
}

fn assentar_logo(out: &mut [u8], logo: &[u8]) -> Option<()> {
    let (lw, lh) = crate::covers::image_size(logo).ok().filter(|(w, h)| *w > 0 && *h > 0 && *w <= 8192 && *h <= 8192)?;
    let cru = crate::covers::decode_to_rgba(logo, lw, lh).ok()?;
    let (mx, my, mw, mh) = crate::logo_jogo::miolo(&cru, lw as usize, lh as usize)?;
    let (cw, ch) = (LADO as f32 * LOGO_LARGURA, LADO as f32 * LOGO_ALTURA);
    let k = (cw / mw as f32).min(ch / mh as f32).min(2.0);
    let (tw, th) = (((lw as f32 * k).round() as u32).max(1), ((lh as f32 * k).round() as u32).max(1));
    let px = crate::covers::decode_to_rgba(logo, tw, th).ok()?;
    let (bx, by) = ((mx as f32 * k) as usize, (my as f32 * k) as usize);
    let (bw, bh) = (((mw as f32 * k).round() as usize).min(tw as usize - bx), ((mh as f32 * k).round() as usize).min(th as usize - by));
    let ox = (W - bw.min(W)) / 2;
    let centro = TOPO as f32 + LADO as f32 * LOGO_CENTRO;
    let oy = (centro - bh as f32 * 0.5).max(TOPO as f32) as usize;
    for y in 0..bh {
        let dy = oy + y;
        if dy >= TOPO + LADO {
            break;
        }
        for x in 0..bw.min(W) {
            let s = ((by + y) * tw as usize + bx + x) * 4;
            let a = px[s + 3] as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            let d = (dy * W + ox + x) * 4;
            for c in 0..3 {
                out[d + c] = (px[s + c] as f32 * a + out[d + c] as f32 * (1.0 - a)).round() as u8;
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Um PNG RGBA sem compressão (blocos "stored" do deflate), só para o teste.
    fn png(w: u32, h: u32, cor: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        fn crc(d: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in d {
                c ^= b as u32;
                for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
            }
            !c
        }
        fn pedaco(out: &mut Vec<u8>, tipo: &[u8], d: &[u8]) {
            out.extend((d.len() as u32).to_be_bytes());
            let mut t = tipo.to_vec();
            t.extend(d);
            out.extend(&t);
            out.extend(crc(&t).to_be_bytes());
        }
        let mut cru = Vec::new();
        for y in 0..h {
            cru.push(0);
            for x in 0..w { cru.extend(cor(x, y)); }
        }
        let mut z = vec![0x78, 0x01];
        let blocos: Vec<&[u8]> = cru.chunks(65535).collect();
        for (i, b) in blocos.iter().enumerate() {
            z.push((i + 1 == blocos.len()) as u8);
            z.extend((b.len() as u16).to_le_bytes());
            z.extend((!(b.len() as u16)).to_le_bytes());
            z.extend(*b);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &cru { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
        z.extend(((b << 16) | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend(w.to_be_bytes());
        ihdr.extend(h.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        pedaco(&mut out, b"IHDR", &ihdr);
        pedaco(&mut out, b"IDAT", &z);
        pedaco(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn so_vale_o_jogo_de_mesmo_nome() {
        for (loja, limpo) in [("ELDEN RING PS4 & PS5", "ELDEN RING"), ("Grand Theft Auto V (PlayStation®5)", "Grand Theft Auto V"), ("Persona 5", "Persona 5"), ("Grand Theft Auto V (PS4™ & PS5™)", "Grand Theft Auto V"), ("Battlefield™ 4", "Battlefield 4")] {
            assert_eq!(sem_console(loja), limpo);
        }
        let item = |nome: &str, id: &str, console: &str, url: &str| serde_json::json!({"name": nome, "id": id, "playable_platform": [console], "game_contentType": "Full Game", "images": [{"type": 12, "url": "https://x/larga"}, {"type": 10, "url": url}]});
        let r = serde_json::json!({"links": [
            item("Resident Evil 6", "A", "PS5", "https://x/6"),
            item("Resident Evil 2", "UP-CLASSICRE2000001", "PS5", "https://x/classico"),
            item("RESIDENT EVIL 2", "UP-B", "PS4™", "https://x/ps4"),
            item("Resident Evil 2", "UP-C", "PS3™", "https://x/ps3"),
        ]});
        assert_eq!(escolher(&r, "Resident Evil 2").as_deref(), Some("https://x/ps4"));
        assert_eq!(escolher(&r, "Resident Evil 4"), None);
    }

    /// A loja de verdade, sem abrir janela: `-- --ignored loja_de_verdade --nocapture`.
    #[test]
    #[ignore = "usa a rede"]
    fn loja_de_verdade() {
        crate::covers::init_com();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let cliente = reqwest::Client::builder().timeout(Duration::from_secs(25)).build().unwrap();
        let nomes = std::env::var("JOGOS").unwrap_or("Elden Ring|Attack on Titan 2 - A.O.T.2|Resident Evil 2|Grand Theft Auto V".into());
        for nome in nomes.split('|') {
            let r = rt.block_on(da_playstation(&cliente, nome));
            let capa = r.as_ref().ok().and_then(|o| o.as_deref()).and_then(quadrar);
            println!("{nome}: {} bytes, capa {}", r.as_ref().map(|o| o.as_ref().map_or(0, Vec::len)).map_or("ERRO".into(), |n| n.to_string()), capa.is_some());
            if let (Ok(Some(b)), Some(dir)) = (r, std::env::var_os("SAIDA")) {
                let _ = std::fs::write(PathBuf::from(dir).join(format!("{}.png", crate::steam::chave(nome))), b);
            }
        }
    }

    #[test]
    fn so_a_resposta_da_loja_marca_sem_capa() {
        crate::covers::init_com();
        let pasta = std::env::temp_dir().join(format!("vitrine-teste-ps5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let nada = |_: u32| (None, None);
        // Sem número da Steam não há montada: certo.
        assert_eq!(montar(0, nada, &pasta), (None, true));
        // A rede caiu (nenhuma marca no disco): não se sabe, nada é marcado.
        assert_eq!(montar(7, nada, &pasta), (None, false));
        // A marca vazia das versões antigas não vale: elas não perguntavam à loja pelo
        // endereço com hash.
        std::fs::write(pasta.join("logo-7.png"), b"").unwrap();
        assert_eq!(montar(7, nada, &pasta), (None, false));
        // A loja respondeu que não tem o logotipo: agora é certo.
        crate::covers::marcar_falta(&pasta.join("logo-7.png"));
        assert_eq!(montar(7, nada, &pasta), (None, true));
        // A marca vencida não conta como resposta.
        let velha = std::time::SystemTime::now() - crate::arte_cheia::SEM_ARTE_VALE - Duration::from_secs(60);
        std::fs::File::options().write(true).open(pasta.join("logo-7.png")).unwrap().set_modified(velha).unwrap();
        assert_eq!(montar(7, nada, &pasta), (None, false));
        // As duas chegaram: a montada sai, e arte estragada é falta certa.
        let arte = png(1920, 620, |_, _| [40, 80, 160, 255]);
        let logo = png(80, 40, |x, _| if x > 10 { [255, 255, 255, 255] } else { [0, 0, 0, 0] });
        let (capa, certeza) = montar(8, |_| (Some(arte.clone()), Some(logo.clone())), &pasta);
        assert!(capa.is_some_and(|c| c.len() == W * H * 4) && !certeza);
        assert_eq!(montar(8, |_| (Some(b"lixo".to_vec()), Some(logo.clone())), &pasta), (None, true));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn logo_fica_no_meio_do_quadrado() {
        crate::covers::init_com();
        let arte = png(1920, 620, |_, _| [40, 80, 160, 255]);
        // Um logotipo branco com margem transparente em volta.
        let logo = png(800, 400, |x, y| if (200..600).contains(&x) && (150..250).contains(&y) { [255, 255, 255, 255] } else { [0, 0, 0, 0] });
        let c = compor(&arte, &logo).expect("compõe");
        assert_eq!(c.len(), W * H * 4);
        let px = |x: usize, y: usize| &c[(y * W + x) * 4..(y * W + x) * 4 + 4];
        let meio_logo = TOPO + (LADO as f32 * LOGO_CENTRO) as usize;
        assert!(px(W / 2, meio_logo)[0] > 240, "branco no meio do logotipo");
        // O alto do quadrado é a arte sem sombra.
        assert_eq!(&px(W / 2, TOPO + 10)[..3], &[40, 80, 160]);
        // O logotipo ocupa no máximo 80% da largura.
        let linha: Vec<bool> = (0..W).map(|x| px(x, meio_logo)[0] > 200).collect();
        let largura = linha.iter().filter(|b| **b).count();
        assert!(largura as f32 <= LADO as f32 * LOGO_LARGURA + 2.0 && largura > LADO / 2, "{largura}");
    }
}
