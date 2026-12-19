//! O PREÇO DOS JOGOS do Catálogo na Steam, em reais.
//!
//! Preço muda com promoção, e o catálogo tem mais de cinquenta mil jogos: em vez de guardar
//! todos e mostrar número velho, só o que está na tela (e perto dela) é perguntado, em lotes,
//! e cada resposta vale seis horas ou até a promoção acabar. Vencida, some e é pedida de novo.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

const VALE: u64 = 6 * 3600;
const POR_LOTE: usize = 60;

/// O que a tela escreve, já pronto. Tudo vazio: a loja não vende o jogo sozinho (saiu dela,
/// ainda não saiu, ou só existe em pacote).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preco {
    /// "R$ 74,95" ou "Grátis".
    pub agora: String,
    /// O preço cheio, só em promoção.
    pub antes: String,
    /// "-50%", só em promoção.
    pub desconto: String,
    /// Até quando vale (segundos desde 1970).
    pub ate: u64,
}

pub type Precos = HashMap<u32, Preco>;

/// O preço deste jogo que a tela pode mostrar: só o que ainda vale.
///
/// A TELA MOSTRAVA O VENCIDO: a promoção que acabou continuava com "-50%" no cartão até a
/// resposta nova chegar, e sem rede ficava lá para sempre. Vencido, some (como o topo do
/// arquivo promete) e volta quando a loja responder de novo.
pub fn valendo(precos: &Precos, appid: u32) -> Option<&Preco> {
    precos.get(&appid).filter(|p| p.ate > agora())
}

pub struct Servico {
    pedidos: mpsc::Sender<Vec<u32>>,
    prontos: mpsc::Receiver<Precos>,
}

impl Servico {
    /// `raiz`: a pasta de dados do Tungsten.
    pub fn start(raiz: PathBuf) -> Servico {
        let (pedidos, recebe) = mpsc::channel();
        let (manda, prontos) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-precos".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(rodar(raiz.join("listas"), recebe, manda));
        });
        Servico { pedidos, prontos }
    }

    /// Os jogos que a tela mostra, na ordem da pressa. Só o último pedido vale.
    pub fn pedir(&self, appids: Vec<u32>) {
        if !appids.is_empty() {
            let _ = self.pedidos.send(appids);
        }
    }

    pub fn novos(&self) -> Option<Precos> {
        self.prontos.try_iter().reduce(|mut a, b| {
            a.extend(b);
            a
        })
    }
}

async fn rodar(pasta: PathBuf, recebe: mpsc::Receiver<Vec<u32>>, manda: mpsc::Sender<Precos>) {
    let _ = std::fs::create_dir_all(&pasta);
    let arquivo = pasta.join("precos.tsv");
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(20)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let mut sei = ler(&std::fs::read_to_string(&arquivo).unwrap_or_default(), agora());
    if !sei.is_empty() && manda.send(sei.clone()).is_ok() {
        crate::wake::notify();
    }
    let mut querem: Vec<u32> = Vec::new();
    loop {
        // Parado, confere de vez em quando se algum preço da tela venceu.
        match recebe.recv_timeout(Duration::from_secs(60)) {
            Ok(novo) => querem = recebe.try_iter().last().unwrap_or(novo),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        let mut gravar = false;
        loop {
            let hora = agora();
            let lote: Vec<u32> = querem.iter().copied().filter(|a| *a > 0 && sei.get(a).is_none_or(|p| p.ate <= hora)).take(POR_LOTE).collect();
            if lote.is_empty() { break; }
            // Sem resposta: tenta de novo no próximo pedido ou daqui a um minuto.
            let Some(mut lidos) = buscar(&cliente, &lote, hora).await else { break };
            // O que a loja não conhece fica anotado em branco, para não ser pedido sempre.
            for a in &lote {
                lidos.entry(*a).or_insert_with(|| Preco { ate: hora + VALE, ..Default::default() });
            }
            sei.extend(lidos.iter().map(|(a, p)| (*a, p.clone())));
            gravar = true;
            if manda.send(lidos).is_err() { return; }
            crate::wake::notify();
            tokio::time::sleep(Duration::from_millis(300)).await;
            // Quem rola depressa já está em outro lugar da grade.
            if let Some(novo) = recebe.try_iter().last() { querem = novo; }
        }
        if gravar { salvar(&arquivo, &sei); }
    }
}

async fn buscar(cliente: &reqwest::Client, appids: &[u32], hora: u64) -> Option<Precos> {
    let ids: Vec<_> = appids.iter().map(|id| serde_json::json!({ "appid": id })).collect();
    let pedido = serde_json::json!({
        "ids": ids,
        "context": { "language": "brazilian", "country_code": "BR" },
        "data_request": { "include_all_purchase_options": true }
    });
    let r = cliente.get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/").query(&[("input_json", pedido.to_string())]).send().await.ok()?;
    if !r.status().is_success() { return None; }
    ler_lote(&r.bytes().await.ok()?, hora)
}

fn ler_lote(corpo: &[u8], hora: u64) -> Option<Precos> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let itens = raiz["response"]["store_items"].as_array()?;
    Some(itens.iter().filter(|i| i["success"].as_u64() == Some(1)).filter_map(|i| Some((i["appid"].as_u64()? as u32, do_item(i, hora)))).collect())
}

/// O preço do JOGO SOZINHO: o do pacote com o nome dele, ou o de uma edição dele que esteja
/// mais barata (a Deluxe em promoção). Nem a "melhor opção" da Steam serve (no RDR2 ela é o
/// pacote com o RDR1), nem a mais barata: o "Friend's Pass" do It Takes Two custa zero e o
/// livro digital do Portal 2, R$ 4,49, e os dois dizem ter um jogo dentro.
fn do_item(item: &serde_json::Value, hora: u64) -> Preco {
    let vale = hora + VALE;
    if item["is_free"].as_bool() == Some(true) {
        return Preco { agora: "Grátis".into(), ate: vale, ..Default::default() };
    }
    let centavos = |v: &serde_json::Value| v.as_str().and_then(|t| t.parse::<u64>().ok()).or_else(|| v.as_u64());
    let letras = |v: &serde_json::Value| v.as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let jogo = letras(&item["name"]);
    // (preço, é do nome do jogo, é edição dele, a opção). Um programa (Wallpaper Engine) diz
    // que não tem jogo nenhum dentro: vale pelo nome.
    let opcoes: Vec<_> = item["purchase_options"].as_array().into_iter().flatten()
        .filter(|o| o["packageid"].as_u64().is_some_and(|p| p > 0))
        .filter_map(|o| {
            let nome = letras(&o["purchase_option_name"]);
            let (igual, preco) = (!jogo.is_empty() && nome == jogo, centavos(&o["final_price_in_cents"])?);
            let edicao = !jogo.is_empty() && preco > 0 && nome.starts_with(&jogo) && ["edition", "edição", "deluxe"].iter().any(|e| nome.contains(e));
            (igual || preco > 0 && o["included_game_count"].as_u64() == Some(1)).then_some((preco, igual || edicao, o))
        })
        .collect();
    let opcao = opcoes.iter().filter(|(_, dele, _)| *dele).min_by_key(|(c, ..)| *c).or(opcoes.first()).map(|&(c, _, o)| (c, o));
    let Some((final_, o)) = opcao else { return Preco { ate: vale, ..Default::default() } };
    let cheio = centavos(&o["original_price_in_cents"]).unwrap_or(0);
    let pct = o["discount_pct"].as_u64().unwrap_or(0);
    let promocao = cheio > final_ && pct > 0;
    let fim = o["active_discounts"].as_array().into_iter().flatten().filter_map(|d| d["discount_end_date"].as_u64()).filter(|f| *f > hora).min();
    Preco {
        agora: if final_ == 0 { "Grátis".into() } else { reais(final_) },
        antes: if promocao { reais(cheio) } else { String::new() },
        desconto: if promocao { format!("-{pct}%") } else { String::new() },
        ate: fim.map_or(vale, |f| f.min(vale)),
    }
}

/// 123456 → "R$ 1.234,56".
fn reais(centavos: u64) -> String {
    let inteiro = (centavos / 100).to_string();
    let mut com_ponto = String::new();
    for (n, c) in inteiro.chars().enumerate() {
        if n > 0 && (inteiro.len() - n) % 3 == 0 { com_ponto.push('.'); }
        com_ponto.push(c);
    }
    format!("R$ {com_ponto},{:02}", centavos % 100)
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn salvar(caminho: &Path, sei: &Precos) {
    let hora = agora();
    let texto: String = sei.iter().filter(|(_, p)| p.ate > hora).map(|(a, p)| format!("{a}\t{}\t{}\t{}\t{}\n", p.ate, p.agora, p.antes, p.desconto)).collect();
    let parcial = caminho.with_extension("parcial");
    if std::fs::write(&parcial, texto).is_ok() { let _ = std::fs::rename(&parcial, caminho); }
}

/// Só o que ainda vale. O prazo maior que o possível (relógio do PC mexido) também não vale.
fn ler(texto: &str, hora: u64) -> Precos {
    texto.lines().filter_map(|l| {
        let mut c = l.split('\t');
        let appid = c.next()?.parse().ok()?;
        let ate: u64 = c.next()?.parse().ok()?;
        let p = Preco { ate, agora: c.next()?.into(), antes: c.next()?.into(), desconto: c.next()?.into() };
        (ate > hora && ate <= hora + VALE).then_some((appid, p))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_preco_e_o_do_jogo_sozinho() {
        let corpo = br#"{"response":{"store_items":[
            {"success":1,"appid":1174180,"name":"Red Dead Redemption 2","purchase_options":[
                {"bundleid":45752,"final_price_in_cents":"17587","original_price_in_cents":"24174","discount_pct":27,"included_game_count":2},
                {"packageid":412454,"purchase_option_name":"Red Dead Redemption 2: Ultimate Edition","final_price_in_cents":"49990","included_game_count":1},
                {"packageid":402134,"purchase_option_name":"Red Dead Redemption 2","final_price_in_cents":"29990","included_game_count":1}]},
            {"success":1,"appid":3240220,"name":"Grand Theft Auto V Enhanced","purchase_options":[
                {"packageid":1148516,"purchase_option_name":"Grand Theft Auto V Enhanced","final_price_in_cents":"7495","original_price_in_cents":"14990","discount_pct":50,"included_game_count":1,"active_discounts":[{"discount_end_date":1500}]},
                {"packageid":1229928,"purchase_option_name":"GTA+","final_price_in_cents":"4290","included_game_count":0}]},
            {"success":1,"appid":730,"is_free":true,"purchase_options":[{"packageid":54029,"final_price_in_cents":"7499","included_game_count":1}]},
            {"success":1,"appid":271590},
            {"success":1,"appid":620,"name":"Portal 2","purchase_options":[
                {"packageid":7877,"purchase_option_name":"Portal 2","final_price_in_cents":"3399","included_game_count":1},
                {"packageid":8187,"purchase_option_name":"Portal 2 - The Final Hours","final_price_in_cents":"449","included_game_count":1}]},
            {"success":1,"appid":1426210,"name":"It Takes Two","purchase_options":[
                {"packageid":2,"purchase_option_name":"It Takes Two - Friend's Pass","final_price_in_cents":"0","included_game_count":1},
                {"packageid":1,"purchase_option_name":"It Takes Two","final_price_in_cents":"19900","included_game_count":1}]},
            {"success":1,"appid":678960,"name":"CODE VEIN","purchase_options":[
                {"packageid":4,"purchase_option_name":"CODE VEIN","final_price_in_cents":"14999","included_game_count":1},
                {"packageid":3,"purchase_option_name":"CODE VEIN Deluxe Edition","final_price_in_cents":"1999","included_game_count":1}]},
            {"success":1,"appid":431960,"name":"Wallpaper Engine","purchase_options":[
                {"packageid":89783,"purchase_option_name":"Wallpaper Engine","final_price_in_cents":"1949","included_game_count":0}]},
            {"success":8,"appid":5}]}}"#;
        let p = ler_lote(corpo, 1000).unwrap();
        assert_eq!(p[&1174180], Preco { agora: "R$ 299,90".into(), ate: 1000 + VALE, ..Default::default() });
        assert_eq!(p[&3240220], Preco { agora: "R$ 74,95".into(), antes: "R$ 149,90".into(), desconto: "-50%".into(), ate: 1500 });
        assert_eq!(p[&730].agora, "Grátis");
        assert_eq!([620, 1426210, 678960, 431960].map(|a| p[&a].agora.as_str()), ["R$ 33,99", "R$ 199,00", "R$ 19,99", "R$ 19,49"]);
        assert_eq!(p[&271590], Preco { ate: 1000 + VALE, ..Default::default() });
        assert!(!p.contains_key(&5));
        assert!(ler_lote(b"<html>", 0).is_none());
        assert_eq!((reais(99), reais(123_456), reais(100_000_000)), ("R$ 0,99".into(), "R$ 1.234,56".into(), "R$ 1.000.000,00".into()));
    }

    #[test]
    fn a_tela_nao_mostra_o_preco_vencido() {
        let hora = agora();
        let mut precos = Precos::new();
        precos.insert(1, Preco { agora: "R$ 74,95".into(), antes: "R$ 149,90".into(), desconto: "-50%".into(), ate: hora - 1 });
        precos.insert(2, Preco { agora: "R$ 10,00".into(), ate: hora + 600, ..Default::default() });
        assert_eq!(valendo(&precos, 1), None, "a promoção acabou: some até a loja responder de novo");
        assert_eq!(valendo(&precos, 2).map(|p| p.agora.as_str()), Some("R$ 10,00"));
        assert_eq!(valendo(&precos, 3), None);
    }

    #[test]
    fn o_vencido_nao_volta_do_disco() {
        let lidos = ler("1\t1500\tR$ 1,00\t\t\n2\t900\tR$ 2,00\t\t\n3\t99999999\tR$ 3,00\t\t\nlixo\n", 1000);
        assert_eq!(lidos.keys().copied().collect::<Vec<_>>(), vec![1]);
    }
}
