//! AS LISTAS: em que ordem o Catálogo aparece e o que a prateleira do Início mostra.
//!
//! Uma thread à parte junta três fontes e guarda em `listas/`, para abrir já ordenado:
//!
//! - a loja da Steam (`GetItems`, 150 jogos por pedido): quantas avaliações cada jogo do
//!   catálogo tem, quantas são positivas e quando saiu;
//! - o Metacritic (a lista de jogos de PC com nota, 100 por pedido), casada pelo nome;
//! - os 100 jogos com mais gente jogando agora na Steam.
//!
//! O laço de desenho só recebe o retrato pronto (`Arc<Dados>`): nada aqui toca a rede nem o
//! disco no meio de um quadro.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// A ordem do Catálogo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ordem {
    /// Quantas avaliações o jogo tem na Steam: o retrato mais estável de quanta gente o comprou.
    #[default]
    Populares,
    Jogados,
    Metacritic,
    Avaliacoes,
    Lancamentos,
    Alfabetica,
}

impl Ordem {
    pub const TODAS: [Ordem; 6] = [Ordem::Populares, Ordem::Jogados, Ordem::Metacritic, Ordem::Avaliacoes, Ordem::Lancamentos, Ordem::Alfabetica];

    pub fn nome(self) -> &'static str {
        match self {
            Ordem::Populares => "Mais populares",
            Ordem::Jogados => "Mais jogados agora",
            Ordem::Metacritic => "Nota do Metacritic",
            Ordem::Avaliacoes => "Avaliação na Steam",
            Ordem::Lancamentos => "Lançamentos",
            Ordem::Alfabetica => "Ordem alfabética",
        }
    }

    /// O que a ordem olha, em poucas palavras, ao lado do nome na lista.
    pub fn explica(self) -> &'static str {
        match self {
            Ordem::Populares => "mais avaliados na Steam",
            Ordem::Jogados => "jogadores neste momento",
            Ordem::Metacritic => "nota da crítica",
            Ordem::Avaliacoes => "% de positivas",
            Ordem::Lancamentos => "do mais novo ao mais antigo",
            Ordem::Alfabetica => "de A a Z",
        }
    }

    pub fn chave(self) -> &'static str {
        match self {
            Ordem::Populares => "populares",
            Ordem::Jogados => "jogados",
            Ordem::Metacritic => "metacritic",
            Ordem::Avaliacoes => "avaliacoes",
            Ordem::Lancamentos => "lancamentos",
            Ordem::Alfabetica => "alfabetica",
        }
    }

    pub fn de_chave(chave: &str) -> Ordem {
        Ordem::TODAS.into_iter().find(|o| o.chave() == chave.trim()).unwrap_or_default()
    }
}

/// O que a prateleira do Início mostra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prateleira {
    #[default]
    Recentes,
    Jogados,
    Lancamentos,
    Melhores,
}

impl Prateleira {
    pub const TODAS: [Prateleira; 4] = [Prateleira::Recentes, Prateleira::Jogados, Prateleira::Lancamentos, Prateleira::Melhores];

    pub fn nome(self) -> &'static str {
        match self {
            Prateleira::Recentes => "Jogados recentemente",
            Prateleira::Jogados => "Mais jogados",
            Prateleira::Lancamentos => "Recém-lançados",
            Prateleira::Melhores => "Melhores notas",
        }
    }

    /// A vizinha, dando a volta nas pontas.
    pub fn andar(self, passo: i32) -> Prateleira {
        let n = Self::TODAS.len() as i32;
        let aqui = Self::TODAS.iter().position(|p| *p == self).unwrap_or(0) as i32;
        Self::TODAS[(aqui + passo).rem_euclid(n) as usize]
    }
}

/// O que se sabe de um jogo. `data` é AAAAMMDD; zero é "não sei" em todos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nota {
    pub total: u32,
    pub pct: u8,
    pub meta: u8,
    pub data: u32,
    /// Conteúdo sexual explícito, segundo a loja: fica no Catálogo, mas não sobe ao Início.
    pub adulto: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Dados {
    pub notas: HashMap<u32, Nota>,
    /// O lugar na lista dos mais jogados do momento, a partir de 1.
    jogando: HashMap<u32, u32>,
    /// As listas do Início, em ordem. Só o que está no catálogo ou na biblioteca aparece.
    jogados: Vec<u32>,
    lancamentos: Vec<u32>,
    melhores: Vec<u32>,
}

/// Quantos dias um jogo conta como recém-lançado.
const NOVO_DIAS: i64 = 60;
/// Quantos lançamentos disputam as vagas do Início: os mais comentados do período.
const NOVOS: usize = 16;
/// Abaixo disto, um lançamento ainda não disse nada: vai depois dos outros.
const COMENTADO: u32 = 10;

impl Dados {
    fn montar(notas: HashMap<u32, Nota>, jogando: &[u32], hoje: i64) -> Dados {
        let dia_de_hoje = aaaammdd(hoje);
        let desde = aaaammdd(hoje - NOVO_DIAS);
        let mostra = |id: &u32| notas.get(id).is_none_or(|n| !n.adulto);
        let jogados: Vec<u32> = jogando.iter().copied().filter(mostra).collect();

        let mut novos: Vec<(u32, Nota)> = notas.iter().filter(|(_, n)| !n.adulto && n.total >= COMENTADO && n.data >= desde && n.data <= dia_de_hoje).map(|(a, n)| (*a, *n)).collect();
        novos.sort_by_key(|(a, n)| (std::cmp::Reverse(n.total), *a));
        novos.truncate(NOVOS);
        novos.sort_by_key(|(a, n)| (std::cmp::Reverse(n.data), std::cmp::Reverse(n.total), *a));

        let mut melhores: Vec<(u32, Nota)> = notas.iter().filter(|(_, n)| !n.adulto && n.meta >= 85 && n.total >= 500).map(|(a, n)| (*a, *n)).collect();
        melhores.sort_by_key(|(a, n)| (std::cmp::Reverse((n.meta, n.total)), *a));
        melhores.truncate(40);

        Dados {
            jogando: jogando.iter().enumerate().map(|(i, a)| (*a, i as u32 + 1)).collect(),
            jogados,
            lancamentos: novos.into_iter().map(|(a, _)| a).collect(),
            melhores: melhores.into_iter().map(|(a, _)| a).collect(),
            notas,
        }
    }

    #[cfg(test)]
    pub fn de_teste(jogados: &[u32], melhores: &[u32]) -> Dados {
        Dados { jogados: jogados.to_vec(), melhores: melhores.to_vec(), ..Default::default() }
    }

    pub fn da_prateleira(&self, qual: Prateleira) -> &[u32] {
        match qual {
            Prateleira::Recentes => &[],
            Prateleira::Jogados => &self.jogados,
            Prateleira::Lancamentos => &self.lancamentos,
            Prateleira::Melhores => &self.melhores,
        }
    }

    /// O valor que ordena o Catálogo: o maior vem primeiro, e empate fica em ordem
    /// alfabética. Zero é "sem esse dado": vai para o fim.
    pub fn valor(&self, ordem: Ordem, appid: u32, hoje: u32) -> u32 {
        let nota = self.notas.get(&appid).copied().unwrap_or_default();
        match ordem {
            Ordem::Alfabetica => 0,
            Ordem::Populares => nota.total,
            // Quem não está entre os cem vem depois, do mais popular para o menos.
            Ordem::Jogados => self.jogando.get(&appid).map_or(nota.total.min(u32::MAX / 2), |lugar| u32::MAX - lugar),
            Ordem::Metacritic if nota.meta == 0 => 0,
            Ordem::Metacritic => (nota.meta as u32) << 24 | nota.total.min(0xff_ffff),
            Ordem::Avaliacoes => confianca(nota.pct, nota.total),
            Ordem::Lancamentos if nota.data == 0 || nota.data > hoje => 0,
            Ordem::Lancamentos => nota.data + if nota.total >= COMENTADO { 100_000_000 } else { 0 },
        }
    }

    /// O número que a capa mostra nesta ordem; zero quando ela não mostra nenhum.
    pub fn selo(&self, ordem: Ordem, appid: u32) -> u8 {
        let nota = self.notas.get(&appid).copied().unwrap_or_default();
        match ordem {
            Ordem::Metacritic => nota.meta,
            Ordem::Avaliacoes => nota.pct,
            _ => 0,
        }
    }
}

/// O piso do intervalo de confiança das avaliações (Wilson, 95%): um jogo com 3 de 3
/// positivas não passa na frente de um com 97% de duzentas mil.
fn confianca(pct: u8, total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    let (n, p, z) = (total as f64, pct as f64 / 100.0, 1.96f64);
    let piso = (p + z * z / (2.0 * n) - z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt()) / (1.0 + z * z / n);
    // Nunca zero: zero é "sem avaliação nenhuma".
    (piso.max(0.0) * 1_000_000.0) as u32 + 1
}

fn aaaammdd(dias: i64) -> u32 {
    let (ano, mes, dia) = crate::sources::dia_civil(dias);
    (ano * 10_000 + mes * 100 + dia).max(0) as u32
}

fn dias_de_hoje() -> i64 {
    agora() as i64 / 86_400
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Hoje, em AAAAMMDD.
pub fn hoje() -> u32 {
    aaaammdd(dias_de_hoje())
}

/* ------------------------------------------------------------------ */
/* O Metacritic                                                       */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, PartialEq)]
struct Critica {
    nome: String,
    nota: u8,
    ano: u32,
}

/// Uma página da lista do Metacritic: (quantos jogos a lista toda tem, os desta página).
fn ler_metacritic(corpo: &[u8]) -> Option<(usize, Vec<Critica>)> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let dados = &raiz["data"];
    let itens = dados["items"].as_array()?;
    let lidos = itens
        .iter()
        .filter_map(|i| {
            let nota = i["criticScoreSummary"]["score"].as_u64().filter(|n| (1..=100).contains(n))? as u8;
            let ano = i["premiereYear"].as_u64().unwrap_or(0) as u32;
            Some(Critica { nome: i["title"].as_str()?.replace(['\t', '\n', '\r'], " "), nota, ano })
        })
        .collect();
    Some((dados["totalResults"].as_u64().unwrap_or(0) as usize, lidos))
}

/// As notas do Metacritic pelo nome. O MESMO NOME PODE SER OUTRO JOGO (o Prey de 2006 e o de
/// 2017): entre os de mesmo nome vale o de ano mais perto, e só até três anos de distância,
/// que é a folga entre a estreia num console e a chegada à Steam.
struct PorNome(HashMap<String, Vec<(u32, u8)>>);

impl PorNome {
    fn novo(criticas: &[Critica]) -> PorNome {
        let mut mapa: HashMap<String, Vec<(u32, u8)>> = HashMap::new();
        for c in criticas {
            let chave = crate::steam::normalize(&c.nome);
            if !chave.is_empty() {
                mapa.entry(chave).or_default().push((c.ano, c.nota));
            }
        }
        PorNome(mapa)
    }

    fn nota(&self, titulo: &str, data: u32) -> u8 {
        let ano = data / 10_000;
        let Some(achados) = self.0.get(&crate::steam::normalize(titulo)) else { return 0 };
        achados
            .iter()
            .map(|&(a, nota)| (if a == 0 || ano == 0 { 0 } else { a.abs_diff(ano) }, nota))
            .filter(|(longe, _)| *longe <= 3)
            .min_by_key(|(longe, _)| *longe)
            .map_or(0, |(_, nota)| nota)
    }
}

/* ------------------------------------------------------------------ */
/* A Steam                                                            */
/* ------------------------------------------------------------------ */

fn ler_lote(corpo: &[u8]) -> Option<Vec<(u32, Nota)>> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let itens = raiz["response"]["store_items"].as_array()?;
    Some(
        itens
            .iter()
            .filter(|i| i["success"].as_u64() == Some(1))
            .filter_map(|i| {
                let resumo = &i["reviews"]["summary_filtered"];
                // 3 e 4 são "só para adultos" e "nudez ou conteúdo sexual frequente".
                let adulto = i["content_descriptorids"].as_array().into_iter().flatten().any(|d| matches!(d.as_u64(), Some(3 | 4)));
                Some((
                    i["appid"].as_u64()? as u32,
                    Nota {
                        total: resumo["review_count"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32,
                        pct: resumo["percent_positive"].as_u64().unwrap_or(0).min(100) as u8,
                        meta: 0,
                        data: i["release"]["steam_release_date"].as_i64().filter(|s| *s > 0).map_or(0, |s| aaaammdd(s.div_euclid(86_400))),
                        adulto,
                    },
                ))
            })
            .collect(),
    )
}

fn ler_jogados(corpo: &[u8]) -> Option<Vec<u32>> {
    let raiz: serde_json::Value = serde_json::from_slice(corpo).ok()?;
    let lista: Vec<u32> = raiz["response"]["ranks"].as_array()?.iter().filter_map(|r| r["appid"].as_u64().map(|a| a as u32)).collect();
    (!lista.is_empty()).then_some(lista)
}

/* ------------------------------------------------------------------ */
/* O disco                                                            */
/* ------------------------------------------------------------------ */

/// Uma linha por jogo: appid, avaliações, positivas, data, adulto. Texto, como o resto da
/// pasta: cinquenta mil linhas leem em milésimos.
fn gravar_notas(pasta: &Path, notas: &HashMap<u32, Nota>) {
    use std::fmt::Write;
    let mut texto = String::with_capacity(notas.len() * 32);
    for (a, n) in notas {
        let _ = writeln!(texto, "{a}\t{}\t{}\t{}\t{}", n.total, n.pct, n.data, n.adulto as u8);
    }
    gravar(&pasta.join("steam.tsv"), &texto);
}

fn ler_notas(texto: &str) -> HashMap<u32, Nota> {
    texto
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let appid = c.next()?.parse().ok()?;
            let nota = Nota { total: c.next()?.parse().ok()?, pct: c.next()?.parse().ok()?, data: c.next()?.parse().ok()?, adulto: c.next()? == "1", meta: 0 };
            Some((appid, nota))
        })
        .collect()
}

fn gravar_criticas(pasta: &Path, criticas: &[Critica]) {
    let texto: String = criticas.iter().map(|c| format!("{}\t{}\t{}\n", c.nota, c.ano, c.nome)).collect();
    gravar(&pasta.join("metacritic.tsv"), &texto);
}

fn ler_criticas(texto: &str) -> Vec<Critica> {
    texto
        .lines()
        .filter_map(|l| {
            let mut c = l.splitn(3, '\t');
            Some(Critica { nota: c.next()?.parse().ok()?, ano: c.next()?.parse().ok()?, nome: c.next()?.to_string() })
        })
        .collect()
}

/// Em nome temporário e renomeado: um desligamento no meio não deixa arquivo pela metade.
fn gravar(caminho: &Path, texto: &str) {
    let parcial = caminho.with_extension("parcial");
    if std::fs::write(&parcial, texto).is_ok() {
        let _ = std::fs::rename(&parcial, caminho);
    }
}

/// O arquivo tem mais de `limite`? (Não existir conta como velho.)
fn velho(caminho: &Path, limite: Duration) -> bool {
    std::fs::metadata(caminho).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e > limite)
}

/* ------------------------------------------------------------------ */
/* A thread                                                           */
/* ------------------------------------------------------------------ */

const DIA: u64 = 86_400;
const POR_LOTE: usize = 150;

pub struct Servico {
    pedidos: mpsc::Sender<Vec<(u32, String)>>,
    prontos: mpsc::Receiver<Arc<Dados>>,
}

impl Servico {
    /// `raiz`: a pasta de dados do Tungsten.
    pub fn start(raiz: PathBuf) -> Servico {
        let (pedidos, recebe) = mpsc::channel();
        let (manda, prontos) = mpsc::channel();
        let _ = std::thread::Builder::new().name("vitrine-listas".into()).spawn(move || {
            crate::prioridade::abaixo_da_tela();
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(rodar(raiz.join("listas"), recebe, manda));
        });
        Servico { pedidos, prontos }
    }

    /// Os jogos do catálogo, com o nome (o Metacritic só conhece o nome).
    pub fn jogos(&self, jogos: Vec<(u32, String)>) {
        let _ = self.pedidos.send(jogos);
    }

    /// O retrato mais novo, se chegou algum.
    pub fn novo(&self) -> Option<Arc<Dados>> {
        self.prontos.try_iter().last()
    }
}

struct Trabalho {
    pasta: PathBuf,
    cliente: reqwest::Client,
    manda: mpsc::Sender<Arc<Dados>>,
    steam: HashMap<u32, Nota>,
    criticas: Vec<Critica>,
    jogados: Vec<u32>,
    jogos: Vec<(u32, String)>,
}

impl Trabalho {
    fn publicar(&self) {
        let por_nome = PorNome::novo(&self.criticas);
        let mut notas: HashMap<u32, Nota> = HashMap::with_capacity(self.jogos.len());
        for (appid, nome) in &self.jogos {
            let mut nota = self.steam.get(appid).copied().unwrap_or_default();
            nota.meta = por_nome.nota(nome, nota.data);
            if nota != Nota::default() {
                notas.insert(*appid, nota);
            }
        }
        if self.manda.send(Arc::new(Dados::montar(notas, &self.jogados, dias_de_hoje()))).is_ok() {
            crate::wake::notify();
        }
    }

    async fn pedir(&self, url: &str, busca: &[(&str, String)]) -> Option<Vec<u8>> {
        crate::prioridade::ceder_async().await;
        let r = self.cliente.get(url).query(busca).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.bytes().await.ok().map(|b| b.to_vec())
    }

    async fn buscar_jogados(&mut self) -> bool {
        let Some(corpo) = self.pedir("https://api.steampowered.com/ISteamChartsService/GetMostPlayedGames/v1/", &[]).await else { return false };
        let Some(lista) = ler_jogados(&corpo) else { return false };
        gravar(&self.pasta.join("jogados.txt"), &lista.iter().map(|a| format!("{a}\n")).collect::<String>());
        self.jogados = lista;
        true
    }

    /// A lista inteira ou nada: pela metade, os jogos que faltam pareceriam sem nota.
    async fn buscar_metacritic(&mut self) -> bool {
        let mut todas = Vec::new();
        let mut total = 1;
        let mut de = 0;
        while de < total && de < 20_000 {
            let busca = [
                ("sortBy", "-metaScore".to_string()),
                ("productType", "games".into()),
                ("gamePlatformIds", "1500000019".into()),
                ("limit", "100".into()),
                ("offset", de.to_string()),
                ("apiKey", crate::sources::METACRITIC_CHAVE.into()),
            ];
            let Some(corpo) = self.pedir("https://backend.metacritic.com/finder/metacritic/web", &busca).await else { return false };
            let Some((quantos, pagina)) = ler_metacritic(&corpo) else { return false };
            total = quantos;
            todas.extend(pagina);
            de += 100;
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if todas.is_empty() {
            return false;
        }
        gravar_criticas(&self.pasta, &todas);
        self.criticas = todas;
        true
    }

    /// As avaliações destes jogos, em lotes. Publica no meio do caminho: num catálogo de
    /// cinquenta mil jogos a primeira vez leva minutos, e a grade não precisa esperar.
    async fn buscar_steam(&mut self, appids: &[u32]) -> bool {
        for (n, lote) in appids.chunks(POR_LOTE).enumerate() {
            let ids: Vec<_> = lote.iter().map(|id| serde_json::json!({ "appid": id })).collect();
            let pedido = serde_json::json!({
                "ids": ids,
                "context": { "language": "brazilian", "country_code": "BR" },
                "data_request": { "include_release": true, "include_reviews": true }
            });
            let lidos = match self.pedir("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/", &[("input_json", pedido.to_string())]).await {
                Some(corpo) => ler_lote(&corpo),
                None => None,
            };
            let Some(lidos) = lidos else {
                eprintln!("listas: a loja não respondeu o lote {n} de {}", appids.len().div_ceil(POR_LOTE));
                gravar_notas(&self.pasta, &self.steam);
                return false;
            };
            // O que a loja não conhece fica anotado em branco, para não ser pedido sempre.
            for id in lote {
                self.steam.entry(*id).or_default();
            }
            self.steam.extend(lidos);
            if n % 20 == 4 {
                // Guardado no caminho: fechar o app no meio não joga fora o que já chegou.
                gravar_notas(&self.pasta, &self.steam);
                self.publicar();
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        gravar_notas(&self.pasta, &self.steam);
        true
    }
}

async fn rodar(pasta: PathBuf, recebe: mpsc::Receiver<Vec<(u32, String)>>, manda: mpsc::Sender<Arc<Dados>>) {
    let _ = std::fs::create_dir_all(&pasta);
    let Ok(cliente) = reqwest::Client::builder().timeout(Duration::from_secs(30)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() else { return };
    let ler = |nome: &str| std::fs::read_to_string(pasta.join(nome)).unwrap_or_default();
    let mut t = Trabalho {
        steam: ler_notas(&ler("steam.tsv")),
        criticas: ler_criticas(&ler("metacritic.tsv")),
        jogados: ler("jogados.txt").lines().filter_map(|l| l.parse().ok()).collect(),
        jogos: Vec::new(),
        pasta,
        cliente,
        manda,
    };
    // Sem catálogo não há o que ordenar.
    loop {
        match recebe.recv_timeout(if t.jogos.is_empty() { Duration::from_secs(3600) } else { Duration::from_secs(600) }) {
            Ok(jogos) => {
                t.jogos = recebe.try_iter().last().unwrap_or(jogos);
                // O que o disco já sabia, na hora.
                t.publicar();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if t.jogos.is_empty() {
            continue;
        }
        let mut mudou = false;
        if velho(&t.pasta.join("jogados.txt"), Duration::from_secs(DIA / 4)) {
            mudou |= t.buscar_jogados().await;
        }
        if velho(&t.pasta.join("metacritic.tsv"), Duration::from_secs(7 * DIA)) {
            mudou |= t.buscar_metacritic().await;
        }
        if mudou {
            t.publicar();
        }

        /* QUEM PEDIR: os que faltam; por dia, os lançamentos (as avaliações deles mudam de
         * hora em hora); por mês, todos. Os conhecidos (mais jogados e com nota) na frente:
         * são os que aparecem no alto das listas. */
        let mensal = t.pasta.join("todos.txt");
        let diario = t.pasta.join("novos.txt");
        let todos = !t.steam.is_empty() && velho(&mensal, Duration::from_secs(30 * DIA));
        let novos = velho(&diario, Duration::from_secs(DIA));
        let desde = aaaammdd(dias_de_hoje() - 2 * NOVO_DIAS);
        let por_nome = PorNome::novo(&t.criticas);
        let jogados: HashSet<u32> = t.jogados.iter().copied().collect();
        let mut vistos = HashSet::new();
        let mut pedir: Vec<(bool, u32)> = t
            .jogos
            .iter()
            .filter(|(a, _)| todos || t.steam.get(a).is_none_or(|n| novos && n.data >= desde))
            .filter(|(a, _)| *a > 0 && vistos.insert(*a))
            .map(|(a, nome)| (!(jogados.contains(a) || por_nome.nota(nome, 0) > 0), *a))
            .collect();
        pedir.sort_by_key(|(desconhecido, _)| *desconhecido);
        let pedir: Vec<u32> = pedir.into_iter().map(|(_, a)| a).collect();
        if pedir.is_empty() || t.buscar_steam(&pedir).await {
            if novos {
                gravar(&diario, "");
            }
            if todos || !mensal.exists() {
                gravar(&mensal, "");
            }
        }
        if !pedir.is_empty() {
            t.publicar();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nota(total: u32, pct: u8, meta: u8, data: u32) -> Nota {
        Nota { total, pct, meta, data, adulto: false }
    }

    // 16/12/2026, em dias desde 1970.
    const HOJE: i64 = 20_803;

    fn dados() -> Dados {
        let notas = HashMap::from([
            (1, nota(900_000, 87, 86, 20_201_209)),
            (2, nota(3, 100, 0, 20_261_210)),
            (3, nota(200_000, 97, 93, 20_200_917)),
            (4, nota(5_000, 90, 0, 20_261_201)),
            (5, nota(0, 0, 0, 20_280_101)),
            (6, Nota { adulto: true, ..nota(50_000, 95, 90, 20_261_205) }),
        ]);
        Dados::montar(notas, &[4, 6, 99], HOJE)
    }

    fn ordem(d: &Dados, o: Ordem) -> Vec<u32> {
        let mut v: Vec<u32> = (1..=7).collect();
        v.sort_by_key(|a| std::cmp::Reverse(d.valor(o, *a, aaaammdd(HOJE))));
        v
    }

    #[test]
    fn cada_ordem_poe_o_certo_na_frente_e_o_sem_dado_no_fim() {
        let d = dados();
        assert_eq!(aaaammdd(HOJE), 20_261_216);
        assert_eq!(ordem(&d, Ordem::Populares)[..3], [1, 3, 6]);
        assert_eq!(ordem(&d, Ordem::Jogados)[..3], [4, 6, 1], "os do momento, e depois os populares");
        assert_eq!(ordem(&d, Ordem::Metacritic)[..4], [3, 6, 1, 2], "sem nota: fim, na ordem em que estavam");
        assert_eq!(ordem(&d, Ordem::Avaliacoes)[..2], [3, 6], "3 de 3 positivas não passam na frente de 97% de 200 mil");
        assert_eq!(ordem(&d, Ordem::Alfabetica), (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn lancamento_que_ainda_nao_saiu_vai_para_o_fim() {
        let d = dados();
        let o = ordem(&d, Ordem::Lancamentos);
        assert_eq!(o[..4], [6, 4, 1, 3]);
        // O recém-chegado sem avaliações vem depois dos comentados; o de 2028, por último.
        assert_eq!(o[4..], [2, 5, 7]);
    }

    #[test]
    fn o_inicio_so_mostra_o_que_presta_e_nada_adulto() {
        let d = dados();
        assert_eq!(d.da_prateleira(Prateleira::Jogados), [4, 99]);
        assert_eq!(d.da_prateleira(Prateleira::Lancamentos), [4]);
        assert_eq!(d.da_prateleira(Prateleira::Melhores), [3, 1]);
        assert!(d.da_prateleira(Prateleira::Recentes).is_empty());
    }

    #[test]
    fn a_nota_casa_pelo_nome_e_pelo_ano() {
        let c = |nome: &str, nota, ano| Critica { nome: nome.into(), nota, ano };
        let p = PorNome::novo(&[c("Prey", 83, 2006), c("Prey", 79, 2017), c("Hades", 93, 2020)]);
        assert_eq!(p.nota("Prey", 20_170_504), 79);
        assert_eq!(p.nota("Prey", 20_060_711), 83);
        assert_eq!(p.nota("HADES", 20_200_917), 93);
        assert_eq!(p.nota("Hades", 20_110_101), 0, "nove anos antes: é outro jogo");
        assert_eq!(p.nota("Hades II", 20_250_925), 0);
    }

    #[test]
    fn le_as_respostas_e_o_disco_devolve_igual() {
        let lote = br#"{"response":{"store_items":[
            {"success":1,"appid":10,"content_descriptorids":[2,5],"reviews":{"summary_filtered":{"review_count":289178,"percent_positive":97}},"release":{"steam_release_date":1600353507}},
            {"success":1,"appid":11,"content_descriptorids":[3],"release":{}},
            {"success":42,"appid":12}]}}"#;
        let lidos: HashMap<u32, Nota> = ler_lote(lote).unwrap().into_iter().collect();
        assert_eq!(lidos[&10], nota(289_178, 97, 0, 20_200_917));
        assert!(lidos[&11].adulto && lidos.len() == 2);
        let pasta = std::env::temp_dir().join(format!("tungsten-listas-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        gravar_notas(&pasta, &lidos);
        assert_eq!(ler_notas(&std::fs::read_to_string(pasta.join("steam.tsv")).unwrap()), lidos);
        let (total, criticas) = ler_metacritic(br#"{"data":{"totalResults":6722,"items":[
            {"title":"Disco Elysium: The Final Cut","premiereYear":2021,"criticScoreSummary":{"score":97}},
            {"title":"Sem nota","criticScoreSummary":{"score":null}}]}}"#).unwrap();
        assert_eq!((total, criticas.len(), criticas[0].nota), (6722, 1, 97));
        gravar_criticas(&pasta, &criticas);
        assert_eq!(ler_criticas(&std::fs::read_to_string(pasta.join("metacritic.tsv")).unwrap()), criticas);
        let _ = std::fs::remove_dir_all(&pasta);
        assert_eq!(ler_jogados(br#"{"response":{"ranks":[{"rank":1,"appid":730},{"rank":2,"appid":570}]}}"#), Some(vec![730, 570]));
        assert!(ler_lote(b"<html>").is_none() && ler_jogados(b"{}").is_none() && ler_metacritic(b"{}").is_none());
    }

    #[test]
    fn a_escolha_volta_do_arquivo_e_a_prateleira_da_a_volta() {
        for o in Ordem::TODAS {
            assert_eq!(Ordem::de_chave(o.chave()), o);
        }
        assert_eq!(Ordem::de_chave("lixo"), Ordem::Populares);
        assert_eq!(Prateleira::Recentes.andar(-1), Prateleira::Melhores);
        assert_eq!(Prateleira::Melhores.andar(1), Prateleira::Recentes);
    }
}
