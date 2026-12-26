//! A ficha de um jogo do Matrix do jeito que a biblioteca da Steam monta a de um jogo dela.
//!
//! O ALVO É A FICHA NATIVA: os mesmos campos, nos mesmos tamanhos e no mesmo tom. O que a
//! Steam mostra de um jogo nativo é nome, descrição curta (até 300 letras), desenvolvedoras,
//! distribuidoras, franquia, lançamento e os selos das categorias. Aqui eles saem de três
//! lugares, nesta ordem: o que a pessoa escreveu, a loja da Steam (jogo que também existe lá)
//! e a base do LaunchBox (clássico, port, jogo tirado da loja).
//!
//! CAMPO SEM DADO FICA VAZIO, e a seção some, como some num nativo que não a tem. Nada é
//! inventado: sem data não há data; sem conquista não há conquista.
//!
//! SÓ FUNÇÕES PURAS: quem fala com a rede e com o disco é `cartuchos_preparo.rs` e
//! `cartuchos.rs`. É por isso que dá para comparar, em teste, a ficha de um nativo com a que
//! sai daqui.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// O tamanho máximo da descrição curta na loja da Steam.
pub const DESCRICAO_MAX: usize = 300;

/// Os selos que um jogo de fora pode mostrar e a pessoa pode ligar: (número da categoria na
/// Steam, nome na tela). Os que dependem dos serviços da Steam (nuvem, cartas, Oficina, Remote
/// Play, família) não entram: o jogo não os tem, e o plugin também não os mostra.
pub const CATEGORIAS: [(u32, &str); 9] = [
    (2, "Um jogador"),
    (1, "Multijogador"),
    (9, "Cooperativo"),
    (36, "Jogador contra jogador on-line"),
    (38, "Cooperativo on-line"),
    (24, "Tela dividida ou compartilhada"),
    (39, "Cooperativo em tela dividida"),
    (28, "Compatibilidade total com controle"),
    (18, "Compatibilidade parcial com controle"),
];

/// Todos os números que o plugin aceita mostrar num atalho (o resto dos da loja é cortado).
const PERMITIDAS: [u32; 18] = [1, 2, 9, 20, 24, 27, 36, 37, 38, 39, 49, 22, 18, 28, 55, 56, 57, 58];
/// O selo "Conquistas Steam".
pub const CONQUISTAS: u32 = 22;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ficha {
    pub nome: String,
    pub descricao: String,
    pub desenvolvedoras: Vec<String>,
    pub distribuidoras: Vec<String>,
    pub franquias: Vec<String>,
    /// Segundos desde 1970, ao meio-dia UTC quando só se sabe o dia. 0: não se sabe.
    pub lancamento: i64,
    /// A primeira vez que saiu (acesso antecipado), quando é outra data.
    pub lancamento_original: i64,
    pub generos: Vec<String>,
    pub categorias: Vec<u32>,
    /// O jogo correspondente na loja da Steam. 0: não há.
    pub steam: u32,
}

/* ------------------------------ nomes ------------------------------ */

/// O que vem depois de um travessão e é de quem empacotou, não do jogo.
const DE_REPACK: [&str; 26] = [
    "fitgirl", "dodi", "gog", "codex", "rune", "tenoke", "skidrow", "plaza", "flt", "empress", "elamigos", "razor1911",
    "tinyiso", "darksiders", "p2p", "reloaded", "cpy", "hoodlum", "goldberg", "repack", "portable", "build", "update",
    "multi", "crack", "steamrip",
];

fn e_versao(palavra: &str) -> bool {
    let p = palavra.trim_matches(['(', ')', ',']).to_ascii_lowercase();
    p.strip_prefix('v').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())) && !p.ends_with(':')
}

/// O nome que uma loja escreveria: sem número de arquivo, versão, região, idioma, grupo que
/// empacotou, nome do port ou do emulador.
///
/// "[06d508e5] Hollow Knight (v1.5.78, MULTi9) [FitGirl Repack]" → "Hollow Knight".
/// "Legend of Zelda, The - Ocarina of Time (USA) (Rev 2)" → "The Legend of Zelda: Ocarina of Time".
pub fn limpar_nome(titulo: &str) -> String {
    let mut t = String::with_capacity(titulo.len());
    // Tudo entre colchetes, parênteses e chaves: região, versão, idioma, grupo, número.
    let mut fundo = 0u32;
    for c in titulo.chars() {
        match c {
            '[' | '(' | '{' => { fundo += 1; t.push(' '); }
            ']' | ')' | '}' => fundo = fundo.saturating_sub(1),
            _ if fundo == 0 => t.push(c),
            _ => {}
        }
    }
    // Um colchete que nunca fechou não pode levar o nome inteiro embora.
    if t.trim().is_empty() { t = titulo.chars().map(|c| if "[](){}".contains(c) { ' ' } else { c }).collect(); }
    // "Hollow.Knight.v1.5-CODEX", "god_of_war": pontuação de nome de arquivo. "F.E.A.R." não é.
    if !t.trim().contains(' ') && t.split('.').filter(|p| p.chars().count() > 1).count() >= 2 { t = t.replace('.', " "); }
    let t = t.replace('_', " ");
    let palavras: Vec<&str> = t.split_whitespace().collect();
    let mut fim = palavras.len();
    for (i, p) in palavras.iter().enumerate().skip(1) {
        let so = p.trim_matches([',', '.', '-', '–', '—', '+']).to_ascii_lowercase();
        let numero_depois = || palavras.get(i + 1).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()));
        let tira = e_versao(p.trim_start_matches(['-', '–']))
            || matches!(so.as_str(), "repack" | "multi" | "fitgirl" | "dodi" | "preinstalled" | "pre-installed")
            || so.strip_prefix("multi").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
            || (matches!(so.as_str(), "build" | "update" | "rev" | "patch") && numero_depois())
            || (so == "free" && palavras.get(i + 1).is_some_and(|n| n.eq_ignore_ascii_case("download")))
            || *p == "+";
        // " - FitGirl", " – GOG": o travessão seguido de quem empacotou.
        let traco = matches!(*p, "-" | "–" | "—")
            && palavras.get(i + 1).is_some_and(|n| DE_REPACK.iter().any(|d| n.eq_ignore_ascii_case(d)) || e_versao(n));
        if tira || traco { fim = i; break; }
    }
    let mut nome = palavras[..fim].join(" ");
    // O grupo grudado: "Hades-TiNYiSO". Só grupos conhecidos: "Spider-Man" fica inteiro.
    if let Some((antes, depois)) = nome.rsplit_once('-') {
        if !antes.trim().is_empty() && DE_REPACK.iter().any(|g| depois.trim().eq_ignore_ascii_case(g)) { nome = antes.trim().to_string(); }
    }
    // As listas de clássicos põem o artigo no fim e o subtítulo depois de um hífen.
    for artigo in ["The", "An", "A", "Os", "O", "As", "Le", "La", "Les", "Der", "Die", "Das"] {
        let (meio, ponta) = (format!(", {artigo} - "), format!(", {artigo}"));
        if let Some(i) = nome.find(&meio) {
            nome = format!("{artigo} {}: {}", &nome[..i], &nome[i + meio.len()..]);
            break;
        }
        if nome.ends_with(&ponta) { nome = format!("{artigo} {}", &nome[..nome.len() - ponta.len()]); break; }
    }
    let nome = nome.trim().trim_end_matches(['-', '–', '—', ':', ',', '+']).trim().to_string();
    if nome.is_empty() { titulo.trim().to_string() } else { nome }
}

/// O que ainda denuncia o nome como de fora, ou `None` se ele passa por nome de loja.
pub fn nome_sujo(nome: &str) -> Option<&'static str> {
    let m = nome.to_lowercase();
    let palavras: Vec<&str> = m.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    if nome.trim().is_empty() { return Some("vazio"); }
    if nome.contains(['[', ']', '{', '}', '_']) { return Some("colchetes"); }
    if ["repack", "fitgirl", "dodi", "steamrip", "elamigos", "tungsten", "vitrine", "retroarch", "pcsx2", "rpcs3", "duckstation", "ppsspp", "xenia"]
        .iter().any(|p| palavras.contains(p)) { return Some("repack ou emulador"); }
    if ["(usa", "(europe", "(japan", "(world", "(brazil", "(rev ", "(en,"].iter().any(|r| m.contains(r)) { return Some("região"); }
    if nome.split_whitespace().skip(1).any(e_versao) { return Some("versão"); }
    if [".exe", ".iso", ".rom", ".zip", ".chd"].iter().any(|e| m.ends_with(e)) { return Some("arquivo"); }
    None
}

/* ------------------------------ textos e datas ------------------------------ */

/// A descrição no tamanho e no tom da curta da loja: um parágrafo só, até 300 letras, cortado
/// no fim de uma frase.
pub fn descricao_de_loja(texto: &str) -> String {
    let limpo = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    if limpo.chars().count() <= DESCRICAO_MAX { return limpo; }
    let corte: String = limpo.chars().take(DESCRICAO_MAX).collect();
    let frase = |c: char| matches!(c, '.' | '!' | '?');
    if limpo[corte.len()..].starts_with(' ') && corte.ends_with(frase) { return corte; }
    // O último fim de frase que deixa um texto de tamanho decente.
    let fim = corte.char_indices().filter(|(i, c)| frase(*c) && corte[i + c.len_utf8()..].starts_with(' '))
        .map(|(i, c)| i + c.len_utf8()).filter(|&i| i >= 60).last();
    if let Some(i) = fim { return corte[..i].to_string(); }
    let palavra = corte.rfind(' ').unwrap_or(corte.len());
    format!("{}…", corte[..palavra].trim_end_matches([',', ';', ':', '-', ' ']))
}

/// Dias desde 1970 (o inverso de `sources::dia_civil`).
fn dias_civis(ano: i64, mes: i64, dia: i64) -> i64 {
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if mes > 2 { mes - 3 } else { mes + 9 }) + 2) / 5 + dia - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// "2007-03-13" → segundos desde 1970, ao MEIO-DIA UTC: a Steam mostra a data na hora local,
/// e à meia-noite UTC um lançamento do dia 13 aparecia como dia 12 no Brasil.
/// Só o ano não vira data: a loja mostra dia e mês, e inventá-los seria mentira.
pub fn data_iso(iso: &str) -> i64 {
    let mut p = iso.trim().get(..10).unwrap_or("").split('-').map(|n| n.parse::<i64>().ok());
    let (Some(Some(a)), Some(Some(m)), Some(Some(d)), None) = (p.next(), p.next(), p.next(), p.next()) else { return 0 };
    let dias_do_mes = match m { 2 => if (a % 4 == 0 && a % 100 != 0) || a % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 };
    if !(1971..=2100).contains(&a) || !(1..=12).contains(&m) || !(1..=dias_do_mes).contains(&d) { return 0; }
    dias_civis(a, m, d) * 86_400 + 43_200
}

/// A data que a pessoa digita: "13/03/2007", "2007-03-13" ou "13.03.2007".
pub fn data_digitada(texto: &str) -> Option<String> {
    let p: Vec<&str> = texto.trim().split(['/', '-', '.', ' ']).filter(|p| !p.is_empty()).collect();
    let [a, b, c] = p[..] else { return None };
    let iso = if a.len() == 4 { format!("{a}-{b:0>2}-{c:0>2}") } else { format!("{c}-{b:0>2}-{a:0>2}") };
    (data_iso(&iso) != 0).then_some(iso)
}

/// Segundos → "2007-03-13".
pub fn iso_da_data(s: i64) -> String {
    if s <= 0 { return String::new(); }
    let (a, m, d) = crate::sources::dia_civil(s.div_euclid(86_400));
    format!("{a:04}-{m:02}-{d:02}")
}

/// Uma lista de estúdios como ficha nativa: separa "A; B" e tira repetidos.
/// VÍRGULA NÃO SEPARA: "FromSoftware, Inc." e "Rockstar Games, Inc." são um nome só.
pub fn lista_de_nomes(texto: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in texto.split([';', '\n']).map(str::trim).filter(|p| !p.is_empty()) {
        if !v.iter().any(|x| x.eq_ignore_ascii_case(p)) { v.push(p.to_string()); }
    }
    v
}

/* ------------------------------ de onde vem ------------------------------ */

/// A ficha de um item da loja da Steam (`IStoreBrowseService/GetItems`): é dele que a própria
/// biblioteca tira o "Informações do jogo". `None`: não é um jogo publicado.
pub fn da_loja(item: &Value) -> Option<Ficha> {
    let appid = item["appid"].as_u64().filter(|&a| a > 0)? as u32;
    // `type` 0 é jogo; demo, DLC, trilha e programa são outros números.
    if item["success"].as_u64() != Some(1) || item["type"].as_u64().unwrap_or(0) != 0 { return None; }
    let basico = &item["basic_info"];
    let nomes = |v: &Value| v.as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let mut categorias: Vec<u32> = Vec::new();
    for grupo in ["supported_player_categoryids", "feature_categoryids", "controller_categoryids"] {
        categorias.extend(item["categories"][grupo].as_array().into_iter().flatten().filter_map(|c| c.as_u64()).map(|c| c as u32));
    }
    categorias.sort_unstable();
    categorias.dedup();
    let data = item["release"]["steam_release_date"].as_i64().unwrap_or(0);
    let primeira = item["release"]["original_steam_release_date"].as_i64().unwrap_or(0);
    Some(Ficha {
        nome: item["name"].as_str()?.trim().to_string(),
        descricao: basico["short_description"].as_str().unwrap_or("").to_string(),
        desenvolvedoras: nomes(&basico["developers"]),
        distribuidoras: nomes(&basico["publishers"]),
        franquias: nomes(&basico["franchises"]),
        lancamento: if data > 0 { data } else { primeira },
        lancamento_original: if primeira > 0 && primeira != data { primeira } else { 0 },
        generos: Vec::new(),
        categorias,
        steam: appid,
    })
}

/// A ficha de quem a loja não tem, pela base do LaunchBox. `console`: o jogo roda num
/// emulador, e aí o controle funciona por inteiro (é com ele que o Matrix o abre).
pub fn do_launchbox(titulo: &str, f: Option<&crate::launchbox_fichas::FichaLb>, console: bool) -> Ficha {
    let mut ficha = Ficha { nome: limpar_nome(titulo), ..Default::default() };
    if let Some(f) = f {
        // O nome da base é o oficial (acentos, dois-pontos, algarismos), menos quando ela o suja.
        let oficial = limpar_nome(&f.nome);
        if nome_sujo(&oficial).is_none() { ficha.nome = oficial; }
        ficha.descricao = descricao_de_loja(&f.resumo);
        ficha.desenvolvedoras = lista_de_nomes(&f.desenvolvedora);
        ficha.distribuidoras = lista_de_nomes(&f.publicadora);
        ficha.lancamento = data_iso(&f.lancamento);
        ficha.generos = lista_de_nomes(&f.generos);
        // "1-2", "2", "1": quantos jogam. Sem o número, nenhum selo.
        let numeros: Vec<u32> = f.jogadores.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
        if let (Some(&de), Some(&ate)) = (numeros.first(), numeros.last()) {
            if de == 1 { ficha.categorias.push(2); }
            if ate > 1 { ficha.categorias.push(1); }
        }
    }
    if console { ficha.categorias.push(28); }
    ficha.categorias.sort_unstable();
    ficha
}

/* ------------------------------ o que a pessoa editou ------------------------------ */

/// As artes que a ficha leva, com o nome delas na tela.
pub const ARTES: [(&str, &str); 5] = [
    ("em_pe", "Capa em pé"),
    ("deitada", "Capa deitada"),
    ("fundo", "Arte de fundo"),
    ("logo", "Logo"),
    ("icone", "Ícone"),
];

/// O que a pessoa escreveu na ficha de um jogo. `None` é "automático". O que está aqui ganha
/// de qualquer fonte e nunca é trocado por uma atualização.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edicao {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descricao: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desenvolvedora: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distribuidora: Option<String>,
    /// "2007-03-13".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lancamento: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categorias: Option<Vec<u32>>,
    /// `em_pe`, `deitada`… → caminho deste PC ou endereço `https://`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub artes: BTreeMap<String, String>,
    /// O jogo na loja da Steam. `Some(0)`: a pessoa disse que ele não está lá.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam: Option<u32>,
}

impl Edicao {
    pub fn vazia(&self) -> bool { *self == Self::default() }

    /// Mexeu no texto da ficha (e não só na arte ou no jogo correspondente)?
    pub fn mexe_no_texto(&self) -> bool {
        self.nome.is_some() || self.descricao.is_some() || self.desenvolvedora.is_some() || self.distribuidora.is_some()
            || self.lancamento.is_some() || self.categorias.is_some()
    }

    pub fn aplicar(&self, mut f: Ficha) -> Ficha {
        if let Some(v) = &self.nome { f.nome = v.trim().to_string(); }
        if let Some(v) = &self.descricao { f.descricao = v.trim().to_string(); }
        if let Some(v) = &self.desenvolvedora { f.desenvolvedoras = lista_de_nomes(v); }
        if let Some(v) = &self.distribuidora { f.distribuidoras = lista_de_nomes(v); }
        if let Some(v) = &self.lancamento { f.lancamento = data_iso(v); f.lancamento_original = 0; }
        if let Some(v) = &self.categorias {
            // Só as que a tela oferece mudam; as outras do jogo na loja (PlayStation, MMO…) ficam.
            f.categorias.retain(|c| !CATEGORIAS.iter().any(|(n, _)| n == c));
            f.categorias.extend(v.iter().copied());
            f.categorias.sort_unstable();
            f.categorias.dedup();
        }
        f
    }
}

/* ------------------------------ o casamento com a loja ------------------------------ */

/// Um jogo da loja que pode ser o nosso, e de onde veio a pista.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidato {
    pub appid: u32,
    pub nome: String,
    /// O ano em que saiu (0: não se sabe).
    pub ano: i64,
    /// O próprio jogo diz este número (`steam_appid.txt`, o `.ini` do emulador da Steam).
    pub do_jogo: bool,
    /// Quem fez ou distribui na loja é quem fez ou distribui o jogo que se conhece.
    pub mesmo_estudio: bool,
}

/// Algum destes nomes é o mesmo estúdio? "Criterion Games" e "Criterion", "EA" não: só o que
/// começa igual, e nunca por uma palavra que qualquer um usa.
pub fn mesmo_estudio<'a>(conhecidos: &[String], da_loja: impl Iterator<Item = &'a String>) -> bool {
    let chave = |n: &str| -> Vec<String> {
        n.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(|p| p.to_lowercase())
            .filter(|p| !["games", "game", "studio", "studios", "entertainment", "interactive", "software", "inc", "ltd", "llc", "co", "the", "team"].contains(&p.as_str())).collect()
    };
    let nossos: Vec<Vec<String>> = conhecidos.iter().map(|n| chave(n)).filter(|k| !k.is_empty()).collect();
    da_loja.map(|n| chave(n)).filter(|k| !k.is_empty()).any(|k| nossos.iter().any(|n| k.starts_with(n) || n.starts_with(&k)))
}

/// Qual candidato é o jogo, sem dúvida nenhuma. NA DÚVIDA, NENHUM: a ficha de outro jogo é
/// pior que uma ficha simples, e a pessoa pode escolher à mão.
///
/// - o nome tem de ser o mesmo (`steam::mesmo_jogo`), mesmo quando o número veio do jogo:
///   muitos repacks trazem o 480 (Spacewar) ou o número de outro jogo;
/// - dois jogos diferentes com o mesmo nome (Prey de 2006 e de 2017) só se separam pelo ano;
/// - o ano que se sabe do jogo não pode estar a mais de um ano do da loja, senão é outra versão;
/// - salvo quando é o ÚNICO com o nome idêntico, do mesmo estúdio, e chegou à loja depois (o
///   Burnout Paradise Remastered saiu em 2018 e só foi para a Steam em 2020). O contrário, a
///   loja ter antes, é sempre outro jogo.
pub fn casar(titulo: &str, ano: i64, candidatos: &[Candidato]) -> Option<u32> {
    let limpo = limpar_nome(titulo);
    let igual = |c: &Candidato| c.appid != 480 && (crate::steam::mesmo_jogo(titulo, &c.nome) || crate::steam::mesmo_jogo(&limpo, &c.nome));
    if let Some(c) = candidatos.iter().find(|c| c.do_jogo && igual(c)) { return Some(c.appid); }
    let mut bons: Vec<&Candidato> = candidatos.iter().filter(|c| igual(c)).collect();
    bons.sort_by_key(|c| c.appid);
    bons.dedup_by_key(|c| c.appid);
    if ano > 0 {
        let chave = crate::steam::chave(&limpo);
        let tardio = match bons[..] { [c] if c.mesmo_estudio && c.ano > ano && crate::steam::chave(&c.nome) == chave => Some(c.appid), _ => None };
        if tardio.is_some() { return tardio; }
        bons.retain(|c| c.ano == 0 || (c.ano - ano).abs() <= 1);
    }
    // Entre vários, o de nome idêntico letra por letra; dois idênticos são dúvida.
    if bons.len() > 1 {
        let chave = crate::steam::chave(&limpo);
        bons.retain(|c| crate::steam::chave(&c.nome) == chave);
    }
    match bons[..] { [c] => Some(c.appid), _ => None }
}

/* ------------------------------ o formato do plugin ------------------------------ */

/// O registro do jogo em `library_metadata.json`. `fixa`: a ficha não segue a loja (jogo de
/// fora da Steam ou texto escrito pela pessoa), e o plugin nunca a troca por uma busca dele.
pub fn registro(f: &Ficha, appid: u32, fixa: bool, conquistas: bool) -> Value {
    let mut ids: Vec<u32> = f.categorias.iter().copied().filter(|c| PERMITIDAS.contains(c) && *c != CONQUISTAS).collect();
    if conquistas { ids.push(CONQUISTAS); }
    ids.sort_unstable();
    let tem = |c: u32| ids.contains(&c);
    let mut v = json!({
        "appid": appid,
        "title": f.nome,
        "matched_title": f.nome,
        "description": f.descricao,
        "developers": f.desenvolvedoras,
        "publishers": f.distribuidoras,
        "franchises": f.franquias,
        "release_date": f.lancamento.max(0),
        "genres": f.generos,
        "platforms": [],
        "categories": {
            "single_player": tem(2),
            "multiplayer": tem(1),
            "coop": tem(9),
            "split_screen": tem(24),
            "full_controller": tem(28),
            "partial_controller": tem(18),
            "achievements": conquistas,
        },
        "store_category_ids": ids,
        "custom_override": fixa,
    });
    if f.lancamento_original > 0 { v["original_release_date"] = f.lancamento_original.into(); }
    if f.steam != 0 {
        v["source"] = "steam-store".into();
        v["steam_appid"] = f.steam.into();
    }
    v
}

/* ------------------------------ a prova: nativo x de fora ------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Veredito { Igual, Impossivel, Diferente }

#[derive(Clone, Debug, PartialEq)]
pub struct Campo { pub nome: &'static str, pub nativo: String, pub nosso: String, pub veredito: Veredito }

/// Compara, campo a campo, a ficha que a Steam monta para o nativo com o registro que sai daqui
/// para o mesmo jogo de fora. `Impossivel` são os selos dos serviços da Steam.
pub fn comparar(nativo: &Ficha, registro: &Value) -> Vec<Campo> {
    let texto = |k: &str| registro[k].as_str().unwrap_or("").to_string();
    let lista = |k: &str| registro[k].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("; ");
    let campo = |nome, nativo: String, nosso: String| {
        let veredito = if nativo == nosso { Veredito::Igual } else { Veredito::Diferente };
        Campo { nome, nativo, nosso, veredito }
    };
    let mut saida = vec![
        campo("nome", nativo.nome.clone(), texto("title")),
        campo("descrição", nativo.descricao.clone(), texto("description")),
        campo("desenvolvedora", nativo.desenvolvedoras.join("; "), lista("developers")),
        campo("distribuidora", nativo.distribuidoras.join("; "), lista("publishers")),
        campo("franquia", nativo.franquias.join("; "), lista("franchises")),
        campo("lançamento", iso_da_data(nativo.lancamento), iso_da_data(registro["release_date"].as_i64().unwrap_or(0))),
    ];
    let nossas: Vec<u32> = registro["store_category_ids"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).map(|v| v as u32).collect();
    for &c in &nativo.categorias {
        let tem = nossas.contains(&c);
        let veredito = if tem { Veredito::Igual } else if PERMITIDAS.contains(&c) { Veredito::Diferente } else { Veredito::Impossivel };
        saida.push(Campo { nome: "categoria", nativo: c.to_string(), nosso: if tem { c.to_string() } else { String::new() }, veredito });
    }
    saida
}

/// O que falta para a ficha ficar completa, em palavras. Vazio: completa.
pub fn falta(f: &Ficha) -> Vec<&'static str> {
    let mut v = Vec::new();
    if nome_sujo(&f.nome).is_some() { v.push("nome"); }
    if f.descricao.is_empty() { v.push("descrição"); }
    if f.desenvolvedoras.is_empty() { v.push("desenvolvedora"); }
    if f.distribuidoras.is_empty() { v.push("distribuidora"); }
    if f.lancamento <= 0 { v.push("lançamento"); }
    if f.categorias.is_empty() { v.push("categorias"); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_de_arquivo_viram_nomes_de_loja() {
        for (sujo, limpo) in [
            ("[06d508e5] Hollow Knight (v1.5.78, MULTi9) [FitGirl Repack]", "Hollow Knight"),
            ("Legend of Zelda, The - Ocarina of Time (USA) (Rev 2)", "The Legend of Zelda: Ocarina of Time"),
            ("The Legend of Zelda: Ocarina of Time (Hookshot)", "The Legend of Zelda: Ocarina of Time"),
            ("God of War II (USA)", "God of War II"),
            ("Hades-TiNYiSO", "Hades"),
            ("Marvel's Spider-Man Remastered", "Marvel's Spider-Man Remastered"),
            ("Hollow.Knight.v1.5.78-CODEX", "Hollow Knight"),
            ("Cyberpunk 2077 v2.13 + 3 DLCs", "Cyberpunk 2077"),
            ("Elden Ring – FitGirl Repack", "Elden Ring"),
            ("Monster Energy Supercross - The Official Videogame 4", "Monster Energy Supercross - The Official Videogame 4"),
            ("Stray Build 9184472", "Stray"),
            ("Danganronpa V3: Killing Harmony", "Danganronpa V3: Killing Harmony"),
            ("Portal 2", "Portal 2"),
            ("F.E.A.R.", "F.E.A.R."),
            ("[sem fim Celeste", "sem fim Celeste"),
        ] {
            assert_eq!(limpar_nome(sujo), limpo, "{sujo}");
            assert_eq!(nome_sujo(limpo), None, "{limpo}");
        }
        assert!(nome_sujo("Jogo [06d508e5]").is_some());
        assert!(nome_sujo("Hades Repack").is_some());
        assert!(nome_sujo("God of War (USA)").is_some());
        assert!(nome_sujo("Stray v1.2").is_some());
    }

    #[test]
    fn descricao_cabe_e_termina_numa_frase() {
        assert_eq!(descricao_de_loja("Uma  linha.\r\nOutra."), "Uma linha. Outra.");
        let d = descricao_de_loja(&"Uma frase com algumas palavras para encher o texto até passar do limite. ".repeat(12));
        assert!(d.chars().count() <= DESCRICAO_MAX && d.ends_with("limite."), "{d}");
        let sem_ponto = descricao_de_loja(&"palavra ".repeat(80));
        assert!(sem_ponto.ends_with('…') && sem_ponto.chars().count() <= DESCRICAO_MAX + 1);
        // Letras de mais de um byte bem no corte.
        assert!(descricao_de_loja(&"ação".repeat(200)).chars().count() <= DESCRICAO_MAX + 1);
    }

    #[test]
    fn datas_ao_meio_dia_e_sem_inventar() {
        let s = data_iso("2007-03-13");
        assert_eq!(s, 1_173_787_200);
        assert_eq!(iso_da_data(s - 3 * 3600), "2007-03-13", "no Brasil ainda é o mesmo dia");
        assert_eq!(iso_da_data(s + 11 * 3600), "2007-03-13");
        for ruim in ["", "2007", "2007-13-01", "2007-02-30", "abc", "1900-01-01"] { assert_eq!(data_iso(ruim), 0, "{ruim}"); }
        assert_eq!(data_digitada("13/03/2007").as_deref(), Some("2007-03-13"));
        assert_eq!(data_digitada("2007-3-13").as_deref(), Some("2007-03-13"));
        assert_eq!(data_digitada("ontem"), None);
        assert_eq!(data_digitada("31/02/2007"), None);
    }

    fn c(appid: u32, nome: &str, ano: i64, do_jogo: bool) -> Candidato { Candidato { appid, nome: nome.into(), ano, do_jogo, mesmo_estudio: false } }

    #[test]
    fn so_casa_sem_duvida() {
        assert_eq!(casar("Hades v1.38 [FitGirl Repack]", 0, &[c(1145360, "Hades", 2020, false), c(1145350, "Hades II", 2025, false)]), Some(1145360));
        // O número que o jogo diz vale, se o nome bater.
        assert_eq!(casar("Hades", 0, &[c(480, "Spacewar", 0, true), c(1145360, "Hades", 2020, true)]), Some(1145360));
        assert_eq!(casar("Hades", 0, &[c(480, "Spacewar", 0, true)]), None);
        assert_eq!(casar("Hades", 0, &[c(620, "Portal 2", 2011, true)]), None, "número de outro jogo");
        // Mesmo nome, dois jogos: só o ano separa.
        let prey = [c(3970, "Prey", 2006, false), c(480490, "Prey", 2017, false)];
        assert_eq!(casar("Prey", 0, &prey), None);
        assert_eq!(casar("Prey", 2017, &prey), Some(480490));
        // A versão antiga não ganha a ficha da nova.
        assert_eq!(casar("Need for Speed Most Wanted", 2005, &[c(1262560, "Need for Speed™ Most Wanted", 2012, false)]), None);
        assert_eq!(casar("DiRT Rally", 0, &[c(690790, "DiRT Rally 2.0", 2019, false)]), None);
        assert_eq!(casar("Qualquer", 0, &[]), None);
    }

    #[test]
    fn jogo_que_chegou_depois_a_steam_casa_pelo_estudio() {
        let nomes = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(mesmo_estudio(&nomes(&["Criterion Games", "Electronic Arts"]), nomes(&["Criterion"]).iter()));
        assert!(!mesmo_estudio(&nomes(&["Human Head Studios"]), nomes(&["Arkane Studios", "Bethesda Softworks"]).iter()));
        assert!(!mesmo_estudio(&nomes(&["Games", ""]), nomes(&["Games Inc"]).iter()), "palavra comum não é estúdio");
        let burnout = |ano, mesmo_estudio| Candidato { mesmo_estudio, ..c(1238080, "Burnout™ Paradise Remastered", ano, false) };
        assert_eq!(casar("Burnout Paradise Remastered", 2018, &[burnout(2020, true)]), Some(1238080));
        assert_eq!(casar("Burnout Paradise Remastered", 2018, &[burnout(2020, false)]), None, "outro estúdio");
        assert_eq!(casar("Burnout Paradise Remastered", 2018, &[burnout(2015, true)]), None, "a loja já tinha: é outro");
        assert_eq!(casar("Burnout Paradise Remastered", 2018, &[burnout(2020, true), c(2, "Burnout Paradise Remastered", 2022, false)]), None, "dois com o nome");
    }

    /// Um item como a loja responde, com os campos que a biblioteca usa.
    fn item_da_loja() -> Value {
        json!({ "appid": 1145360, "success": 1, "type": 0, "name": "Hades",
            "categories": { "supported_player_categoryids": [2], "feature_categoryids": [22, 29, 23, 62], "controller_categoryids": [28] },
            "basic_info": { "short_description": "Desafie o deus dos mortos.", "publishers": [{ "name": "Supergiant Games" }], "developers": [{ "name": "Supergiant Games" }], "franchises": [{ "name": "Hades" }] },
            "release": { "steam_release_date": 1600353507i64, "original_steam_release_date": 1575997560i64 } })
    }

    #[test]
    fn nativo_e_repack_do_mesmo_jogo_dao_a_mesma_ficha() {
        let nativo = da_loja(&item_da_loja()).unwrap();
        let reg = registro(&nativo, 0x9000_0001, false, true);
        let campos = comparar(&nativo, &reg);
        assert!(campos.iter().all(|c| c.veredito != Veredito::Diferente), "{campos:#?}");
        let impossiveis: Vec<&str> = campos.iter().filter(|c| c.veredito == Veredito::Impossivel).map(|c| c.nativo.as_str()).collect();
        assert_eq!(impossiveis, ["23", "29", "62"], "só a nuvem, as cartas e a família");
        assert_eq!(reg["steam_appid"], 1145360);
        assert_eq!(reg["original_release_date"], 1575997560i64);
        assert_eq!(reg["custom_override"], false);
        // Sem conquistas de verdade, o selo delas não aparece, e a comparação acusa.
        let sem = comparar(&nativo, &registro(&nativo, 1, false, false));
        assert_eq!(sem.iter().filter(|c| c.veredito == Veredito::Diferente).count(), 1);
    }

    #[test]
    fn dlc_demo_e_item_fora_do_ar_nao_viram_ficha() {
        let mut dlc = item_da_loja();
        dlc["type"] = 4.into();
        assert!(da_loja(&dlc).is_none());
        let mut fora = item_da_loja();
        fora["success"] = 15.into();
        assert!(da_loja(&fora).is_none());
    }

    #[test]
    fn classico_sai_do_launchbox_sem_inventar() {
        let lb = crate::launchbox_fichas::FichaLb {
            nome: "God of War II".into(), plataforma: "Sony Playstation 2".into(), resumo: "Kratos is back. He wants revenge.".into(),
            lancamento: "2007-03-13".into(), desenvolvedora: "SCE Santa Monica".into(), publicadora: "Sony Computer Entertainment, Inc.".into(),
            generos: "Action; Adventure".into(), jogadores: "1".into(), ..Default::default()
        };
        let f = do_launchbox("[x] God Of War 2 (USA)", Some(&lb), true);
        assert_eq!(f.nome, "God of War II");
        assert_eq!(f.distribuidoras, ["Sony Computer Entertainment, Inc."], "a vírgula é do nome");
        assert_eq!(f.categorias, [2, 28]);
        assert!(falta(&f).is_empty());
        let vazia = do_launchbox("Homebrew (World)", None, false);
        assert_eq!(vazia, Ficha { nome: "Homebrew".into(), ..Default::default() });
        assert_eq!(falta(&vazia), ["descrição", "desenvolvedora", "distribuidora", "lançamento", "categorias"]);
        let reg = registro(&vazia, 1, true, false);
        assert!(reg.get("source").is_none() && reg.get("steam_appid").is_none());
        assert_eq!(reg["release_date"], 0, "sem data, a seção some");
    }

    #[test]
    fn o_que_a_pessoa_editou_ganha() {
        let loja = da_loja(&item_da_loja()).unwrap();
        let e = Edicao { nome: Some(" Hades, meu ".into()), lancamento: Some("2020-01-02".into()), categorias: Some(vec![1]), ..Default::default() };
        let f = e.aplicar(loja.clone());
        assert_eq!((f.nome.as_str(), f.descricao.as_str()), ("Hades, meu", "Desafie o deus dos mortos."));
        assert_eq!(iso_da_data(f.lancamento), "2020-01-02");
        assert_eq!(f.categorias, [1, 22, 23, 29, 62], "as outras categorias da loja ficam");
        assert_eq!(Edicao::default().aplicar(loja.clone()), loja);
        let texto = serde_json::to_string(&e).unwrap();
        assert_eq!(serde_json::from_str::<Edicao>(&texto).unwrap(), e);
        assert!(!texto.contains("descricao"), "o que é automático não fica guardado");
    }
}
