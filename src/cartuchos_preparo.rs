//! Junta tudo o que a ficha de um jogo na Steam precisa, antes de a Steam ser tocada: o texto,
//! as artes, a posição do logo e as conquistas. O resultado fica guardado por jogo em
//! `cartuchos/<número>/`, e só é refeito quando algo dele muda.
//!
//! DE ONDE VEM CADA COISA:
//! - jogo que também está na loja da Steam: a ficha e as artes da própria loja, na língua do
//!   cliente da pessoa. O casamento é `cartuchos_ficha::casar`, que na dúvida não casa;
//! - o resto: a base do LaunchBox que o Matrix já tem no disco, no console certo;
//! - o que a pessoa editou ganha dos dois;
//! - conquistas: as que o Matrix já lê (repack, RetroAchievements, emulador).
//!
//! NENHUMA CHAVE, NENHUMA CONTA: só endereços públicos da loja e das imagens.

use crate::cartuchos_arte::{self as arte, Arte};
use crate::cartuchos_ficha::{self as ficha, Candidato, Edicao, Ficha};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Sobe quando o jeito de montar muda: tudo é refeito uma vez.
const VERSAO: u32 = 7;
/// Uma ficha guardada vale um mês (a loja muda pouco), e uma que saiu pela metade, uma hora.
const VALE: u64 = 30 * 86_400;
const VALE_PARCIAL: u64 = 3600;
const BASE_ARTES: &str = "https://shared.cloudflare.steamstatic.com/store_item_assets/";

/// Um jogo da biblioteca do Matrix, com o que a tela já sabe dele.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jogo {
    /// `cartuchos_abrir::id_do_alvo(alvo)`.
    pub id: String,
    pub alvo: String,
    pub titulo: String,
    /// O console, como a Biblioteca escreve ("PlayStation 2"); vazio nos de PC.
    pub plataforma: String,
    /// A capa que o Matrix usa, quando é um endereço.
    pub capa: String,
    /// O número na Steam que o catálogo deu (0: não se sabe).
    pub appid: u32,
    pub minutos: u32,
    /// Quando foi jogado pela última vez (segundos desde 1970).
    pub ultimo: u64,
    pub vezes: u64,
    /// Port por recompilação: o jogo de mesmo nome na Steam é outra versão.
    pub port: bool,
    /// Está na Steam por um atalho antigo do Matrix e não está mais na biblioteca (a pasta dele não
    /// é mais uma das nossas): ganha a página, e o atalho continua abrindo o jogo direto.
    pub so_ficha: bool,
}

impl Jogo {
    /// De console: roda em emulador, e nunca casa sozinho com a versão de PC.
    fn console(&self) -> bool { !self.plataforma.is_empty() }
    pub fn exe(&self) -> Option<&Path> {
        let p = Path::new(&self.alvo);
        (p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).then_some(p)
    }
}

/// O port com o nome do jogo e o console que ele refaz: "Burst Limit Recompiled" é o Dragon Ball Z:
/// Burst Limit de Xbox 360, e é por aí que se acham a ficha, a caixa e as conquistas.
pub fn com_o_jogo_do_port(mut j: Jogo) -> Jogo {
    let Some((nome, plataforma, capa)) = j.exe().filter(|_| j.port || j.so_ficha).and_then(|_| crate::recomp::do_executavel(&j.alvo)) else { return j };
    j.port = true;
    if !nome.is_empty() { j.titulo = nome; }
    if j.plataforma.is_empty() { j.plataforma = plataforma; }
    if j.capa.is_empty() { j.capa = capa; }
    j
}

/// Uma conquista de verdade do jogo, no formato que o pacote do plugin leva.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conquista {
    pub id: String,
    pub nome: String,
    pub descricao: String,
    pub secreta: bool,
    pub raridade: Option<f32>,
    /// `Some(0)`: obtida, sem saber quando.
    pub obtida: Option<u64>,
    /// De onde vem o ícone (para baixar uma vez só).
    pub icone: String,
}

/// Onde o logo fica sobre a arte de fundo, como a Steam guarda.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Posicao { pub onde: String, pub largura: f32, pub altura: f32 }

impl Default for Posicao {
    /// O padrão do cliente quando o jogo não diz.
    fn default() -> Self { Self { onde: "BottomLeft".into(), largura: 50.0, altura: 50.0 } }
}

/// O jogo pronto para ir à Steam.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preparado {
    versao: u32,
    /// O jogo como era quando isto foi montado: é o que se usa quando o disco dele está fora.
    pub jogo: Jogo,
    assinatura: String,
    quando: u64,
    /// A rede faltou em alguma parte: tenta de novo em uma hora.
    pub parcial: bool,
    pub ficha: Ficha,
    /// A ficha não segue a loja: o plugin não pode trocá-la por uma busca dele.
    pub fixa: bool,
    /// Foi a pessoa que escolheu o jogo da Steam.
    pub escolhido: bool,
    /// Havia mais de um jogo com este nome: a pessoa pode escolher na ficha.
    pub duvida: bool,
    /// `em_pe`, `deitada`… → nome do arquivo na pasta do jogo.
    pub artes: BTreeMap<String, String>,
    pub posicao: Posicao,
    /// O jogo da loja não tem logo, com certeza (não é a rede que faltou): a Steam escreve o nome.
    pub sem_logo: bool,
    pub conquistas: Vec<Conquista>,
    conquistas_de: (u64, u32),
}

/// O que a rodada inteira usa: a rede e os índices do LaunchBox, lidos uma vez só.
pub struct Fontes<'a> {
    pub baixar: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// Onde ficam os arquivos do LaunchBox e as fichas do Matrix.
    pub raiz: PathBuf,
    pub indice: Option<crate::launchbox_fichas::Indice>,
    pub artes: Option<crate::launchbox::Artes>,
    pub capas: Option<crate::launchbox::Index>,
    pub consoles: Option<crate::launchbox::Consoles>,
    /// A língua do cliente da Steam ("brazilian") e o país da loja.
    pub lingua: String,
    pub pais: String,
    /// O logo dos jogos que a Steam deste PC já conhece (ver `logos_do_cliente`).
    pub logos: HashMap<u32, Logo>,
    /// Ler o que está fora do Matrix (a pasta do jogo, as conquistas): desligado nos testes.
    pub do_disco: bool,
}

impl<'a> Fontes<'a> {
    /// Sem índice nenhum: o que basta quando toda ficha guardada ainda vale.
    pub fn leve(raiz: &Path, baixar: &'a dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        let lingua = lingua_do_cliente();
        Self {
            baixar, indice: None, artes: None, capas: None, consoles: None, logos: HashMap::new(), do_disco: true,
            pais: if lingua == "brazilian" { "BR".into() } else { "US".into() }, lingua, raiz: raiz.to_path_buf(),
        }
    }

    pub fn abrir(raiz: &Path, steam: Option<&Path>, baixar: &'a dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        Self {
            indice: crate::launchbox_fichas::Indice::load(raiz),
            artes: crate::launchbox::Artes::load(raiz),
            capas: crate::launchbox::Index::load(raiz),
            consoles: crate::launchbox::Consoles::load(raiz),
            logos: steam.map(logos_do_cliente).unwrap_or_default(),
            ..Self::leve(raiz, baixar)
        }
    }

    /// Os itens da loja destes números, na língua pedida.
    fn itens(&self, ids: &[u32], lingua: &str) -> Option<(Vec<u8>, Vec<Value>)> {
        let pedido = serde_json::json!({
            "ids": ids.iter().map(|i| serde_json::json!({ "appid": i })).collect::<Vec<_>>(),
            "context": { "language": lingua, "country_code": self.pais },
            "data_request": { "include_assets": true, "include_basic_info": true, "include_release": true }
        });
        let url = format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", crate::conquistas_extra::percent(&pedido.to_string()));
        let corpo = (self.baixar)(&url)?;
        let v: Value = serde_json::from_slice(&corpo).ok()?;
        let itens = v["response"]["store_items"].as_array()?.clone();
        Some((corpo, itens))
    }

    /// A ficha que a loja dá a um jogo dela: é com esta que a prova compara a nossa.
    #[cfg(test)]
    pub fn nativa(&self, appid: u32) -> Option<Ficha> { self.itens(&[appid], &self.lingua)?.1.iter().find_map(ficha::da_loja) }

    /// Os jogos da loja que podem ser este pelo nome. `None`: a loja não respondeu.
    pub fn procurar(&self, nome: &str, estrito: bool) -> Option<Vec<(u32, String)>> {
        let termo = if estrito { crate::steam::candidatos(nome).pop().unwrap_or_else(|| nome.to_string()) } else { nome.to_string() };
        let url = format!("https://store.steampowered.com/api/storesearch/?l=english&cc=US&term={}", crate::conquistas_extra::percent(&termo));
        Some(crate::steam::todos_na_busca(&(self.baixar)(&url)?, if estrito { nome } else { "" }))
    }

    /// Os jogos da loja que a pessoa pode escolher: pelo nome, pelo número ou pelo endereço da
    /// página. `None`: a loja não respondeu.
    pub fn achados(&self, texto: &str) -> Option<Vec<Achado>> {
        let numero = texto.trim().parse::<u32>().ok().or_else(|| texto.split("/app/").nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
        // Só algarismos também pode ser o nome ("1942"): as duas perguntas valem.
        let mut ids: Vec<u32> = numero.into_iter().collect();
        if !texto.contains("/app/") { ids.extend(self.procurar(texto, false)?.into_iter().map(|(id, _)| id)); }
        ids.dedup();
        ids.truncate(16);
        if ids.is_empty() { return Some(Vec::new()); }
        let (_, itens) = self.itens(&ids, "english")?;
        let fichas: Vec<Ficha> = itens.iter().filter_map(ficha::da_loja).collect();
        // Na ordem da loja, e só jogos (DLC, trilha e demo não têm ficha).
        Some(ids.iter().filter_map(|id| fichas.iter().find(|f| f.steam == *id)).take(6)
            .map(|f| Achado { appid: f.steam, nome: f.nome.clone(), ano: ano_da_data(f.lancamento) }).collect())
    }

    fn ficha_lb(&self, id: u32) -> Option<crate::launchbox_fichas::FichaLb> { crate::launchbox_fichas::ficha(&self.raiz, id) }
}

/// A língua em que a Steam deste PC está.
fn lingua_do_cliente() -> String {
    crate::installed::registry_string("Software\\Valve\\Steam", "Language").filter(|l| l.bytes().all(|b| b.is_ascii_lowercase()) && !l.is_empty()).unwrap_or_else(|| "brazilian".into())
}

/// Um jogo da loja oferecido na ficha.
#[derive(Clone, Debug, PartialEq)]
pub struct Achado { pub appid: u32, pub nome: String, pub ano: i64 }

pub fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Os 16 primeiros algarismos do SHA-256.
pub fn soma(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn assinatura(j: &Jogo, e: &Edicao, lingua: &str) -> String {
    // A imagem que a pessoa escolheu do disco também conta: trocada no lugar, a ficha é refeita.
    let locais: Vec<String> = e.artes.values().filter(|v| !v.starts_with("http"))
        .map(|v| std::fs::metadata(v).ok().map(|m| format!("{}{:?}", m.len(), m.modified().ok())).unwrap_or_default()).collect();
    soma(format!("{VERSAO}|{}|{}|{}|{}|{lingua}|{}|{locais:?}", j.titulo, j.plataforma, j.capa, j.appid, serde_json::to_string(e).unwrap_or_default()).as_bytes())
}

pub fn pasta_do_jogo(raiz: &Path, id: &str) -> PathBuf { raiz.join("cartuchos").join(id) }

pub fn ler(raiz: &Path, id: &str) -> Option<Preparado> {
    let p: Preparado = serde_json::from_slice(&std::fs::read(pasta_do_jogo(raiz, id).join("ficha.json")).ok()?).ok()?;
    (p.versao == VERSAO).then_some(p)
}

fn ainda_vale(p: &Preparado, assinatura: &str, pasta: &Path) -> bool {
    p.assinatura == assinatura && agora().saturating_sub(p.quando) < if p.parcial { VALE_PARCIAL } else { VALE } && p.artes.values().all(|a| pasta.join(a).is_file())
}

/// A ficha guardada deste jogo ainda serve? Se todas servem, os índices nem são abertos.
pub fn em_dia(raiz: &Path, j: &Jogo, e: &Edicao) -> bool {
    ler(raiz, &j.id).is_some_and(|p| ainda_vale(&p, &assinatura(j, e, &lingua_do_cliente()), &pasta_do_jogo(raiz, &j.id)))
}

/// O jogo pronto: o guardado, se ainda vale, ou um novo. As conquistas são relidas quando o
/// jogo foi jogado desde a última vez.
pub fn preparar(j: &Jogo, e: &Edicao, f: &Fontes) -> Preparado {
    let pasta = pasta_do_jogo(&f.raiz, &j.id);
    let assinatura = assinatura(j, e, &f.lingua);
    let guardado = ler(&f.raiz, &j.id);
    let vale = guardado.as_ref().is_some_and(|p| ainda_vale(p, &assinatura, &pasta));
    let mut p = match guardado {
        Some(p) if vale => p,
        antigo => {
            let novo = montar(j, e, f, &pasta, assinatura.clone());
            match antigo {
                /* SEM REDE, O QUE JÁ HAVIA: uma ficha completa não pode virar uma pela metade só
                 * porque a internet caiu na hora de renovar. */
                Some(a) if novo.parcial && !a.parcial && a.assinatura == assinatura => a,
                a => Preparado { conquistas: a.map(|a| a.conquistas).unwrap_or_default(), ..novo },
            }
        }
    };
    p.jogo = j.clone();
    let de = (j.ultimo.max(1), j.minutos);
    if f.do_disco && p.conquistas_de != de {
        if let Some(lista) = conquistas(j, &p, f) {
            p.conquistas = lista;
            p.conquistas_de = de;
        }
    }
    let _ = std::fs::create_dir_all(&pasta);
    let texto = serde_json::to_vec_pretty(&p).unwrap_or_default();
    if std::fs::read(pasta.join("ficha.json")).ok().as_deref() != Some(&texto[..]) { let _ = std::fs::write(pasta.join("ficha.json"), texto); }
    p
}

/// O que falta para a página ficar completa, em palavras. Vazio: completa.
pub fn falta(p: &Preparado) -> Vec<&'static str> {
    let mut v = ficha::falta(&p.ficha);
    // Sem logo a Steam escreve o nome, como num nativo que não tem.
    for (vaga, nome) in ficha::ARTES { if vaga != "logo" && !p.artes.contains_key(vaga) { v.push(nome); } }
    v
}

/* ------------------------------ o texto ------------------------------ */

fn ano_da_data(s: i64) -> i64 { if s > 0 { crate::sources::dia_civil(s.div_euclid(86_400)).0 } else { 0 } }

/// O jogo da loja que é este. (número, havia dúvida, a loja respondeu).
fn achar_na_loja(j: &Jogo, f: &Fontes) -> (u32, bool, bool) {
    let limpo = ficha::limpar_nome(&j.titulo);
    // O número que o próprio jogo traz (lê a pasta dele: só nesta thread).
    let do_jogo = j.exe().filter(|_| f.do_disco).and_then(|exe| {
        crate::conquistas_extra::appid_do_repack(exe)
            .or_else(|| crate::saves::appid_da_pasta(&crate::saves::raiz_do_jogo(exe.parent()?)))
    }).unwrap_or(0);
    let mut respondeu = true;
    let mut ids: Vec<u32> = Vec::new();
    if do_jogo > 0 && do_jogo != 480 { ids.push(do_jogo); }
    /* JOGO DE CONSOLE E PORT SÓ PELO NÚMERO QUE ELES MESMOS TRAZEM: o de mesmo nome na loja é
     * outra versão (o Chrono Trigger de Super Nintendo não é o de PC), com outra data, outra
     * arte e outras conquistas. A pessoa pode escolher à mão. */
    if !j.console() && !j.port {
        if j.appid > 0 { ids.push(j.appid); }
        match f.procurar(&limpo, true) { Some(v) => ids.extend(v.into_iter().map(|(id, _)| id)), None => respondeu = false }
    }
    ids.dedup();
    ids.truncate(12);
    if ids.is_empty() { return (0, false, respondeu); }
    let Some((_, itens)) = f.itens(&ids, "english") else { return (0, false, false) };
    let de_pc: Vec<_> = f.indice.as_ref().map(|i| i.todos(&limpo, "Windows")).unwrap_or_default().into_iter().filter_map(|id| f.ficha_lb(id)).collect();
    let estudios: Vec<String> = de_pc.iter().flat_map(|l| [&l.desenvolvedora, &l.publicadora]).flat_map(|t| ficha::lista_de_nomes(t)).collect();
    let candidatos: Vec<Candidato> = itens.iter().filter_map(ficha::da_loja).map(|x| Candidato {
        appid: x.steam,
        // Acesso antecipado: a primeira data é a que as bases de fora guardam.
        ano: ano_da_data(if x.lancamento_original > 0 { x.lancamento_original } else { x.lancamento }),
        do_jogo: x.steam == do_jogo,
        mesmo_estudio: ficha::mesmo_estudio(&estudios, x.desenvolvedoras.iter().chain(&x.distribuidoras)),
        nome: x.nome,
    }).collect();
    let mut anos: Vec<i64> = de_pc.iter().map(|l| ano_da_data(ficha::data_iso(&l.lancamento))).filter(|a| *a > 0).collect();
    anos.sort_unstable();
    anos.dedup();
    let varias_versoes = anos.first().zip(anos.last()).is_some_and(|(a, b)| b - a > 1);
    if varias_versoes {
        // Dois jogos de PC com este nome: só o número que o jogo traz resolve.
        let certos: Vec<Candidato> = candidatos.iter().filter(|c| c.do_jogo).cloned().collect();
        let achado = ficha::casar(&j.titulo, 0, &certos).unwrap_or(0);
        return (achado, achado == 0 && !candidatos.is_empty(), respondeu);
    }
    let achado = ficha::casar(&j.titulo, anos.first().copied().unwrap_or(0), &candidatos).unwrap_or(0);
    let parecidos = candidatos.iter().filter(|c| crate::steam::mesmo_jogo(&limpo, &c.nome)).count();
    (achado, achado == 0 && parecidos > 0, respondeu)
}

/// A ficha do LaunchBox deste jogo, só se for a do console certo e sem dúvida.
fn achar_no_launchbox(j: &Jogo, f: &Fontes) -> Option<crate::launchbox_fichas::FichaLb> {
    let indice = f.indice.as_ref()?;
    let limpo = ficha::limpar_nome(&j.titulo);
    if j.console() {
        let plataforma = crate::launchbox_fichas::plataforma_do_codigo(&j.plataforma)?;
        let achada = [j.titulo.as_str(), limpo.as_str()].iter().find_map(|t| f.ficha_lb(indice.achar(t, Some(plataforma))?).filter(|l| {
            // O cartucho de um roda no outro: a base guarda o jogo num dos dois.
            l.plataforma == plataforma || matches!((plataforma, l.plataforma.as_str()),
                ("Nintendo Game Boy", "Nintendo Game Boy Color") | ("Nintendo Game Boy Color", "Nintendo Game Boy")
                | ("Nintendo Entertainment System", "Nintendo Famicom Disk System") | ("Nintendo Famicom Disk System", "Nintendo Entertainment System"))
        }));
        return achada;
    }
    let anos: Vec<i64> = indice.todos(&limpo, "Windows").into_iter().filter_map(|id| f.ficha_lb(id)).map(|l| ano_da_data(ficha::data_iso(&l.lancamento))).filter(|a| *a > 0).collect();
    if anos.iter().max().zip(anos.iter().min()).is_some_and(|(b, a)| b - a > 1) { return None; }
    f.ficha_lb(indice.achar(&limpo, None)?)
}

/// "24/fev./2017" → "2017-02-24": as fichas guardadas pelo Matrix têm a data por extenso.
fn iso_do_extenso(texto: &str) -> String {
    const MESES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    let p: Vec<&str> = texto.split('/').collect();
    let [d, m, a] = p[..] else { return String::new() };
    match MESES.iter().position(|x| m.trim_end_matches('.').eq_ignore_ascii_case(x)) { Some(i) => format!("{a}-{:02}-{d:0>2}", i + 1), None => String::new() }
}

/// O nome da pasta em que o jogo de console foi baixado ("Dragon Ball Z- Budokai HD Collection
/// [f19d2339]"), sem a marca do download.
fn nome_da_pasta(rom: &Path) -> Option<String> {
    rom.ancestors().skip(1).filter_map(|p| p.file_name()?.to_str()).find_map(|n| {
        let (nome, marca) = n.strip_suffix(']')?.rsplit_once(" [")?;
        (marca.len() == 8 && marca.bytes().all(|b| b.is_ascii_hexdigit()) && !nome.is_empty()).then(|| nome.to_string())
    })
}

fn montar(j: &Jogo, e: &Edicao, f: &Fontes, pasta: &Path, assinatura: String) -> Preparado {
    /* O NOME QUE O JOGO DE CONSOLE TRAZ PODE SER ABREVIADO ("DBZ Budokai HD") e não estar em base
     * nenhuma. Se o da pasta do download está, é ele. */
    let do_download = Some(j).filter(|j| j.console() && achar_no_launchbox(j, f).is_none())
        .and_then(|j| Some(Jogo { titulo: nome_da_pasta(&crate::emulators::rom_of(&j.alvo)?)?, ..j.clone() })).filter(|j| achar_no_launchbox(j, f).is_some());
    let j = do_download.as_ref().unwrap_or(j);
    let mut p = Preparado { versao: VERSAO, assinatura, quando: agora(), ..Default::default() };
    let (numero, duvida, respondeu) = match e.steam {
        Some(n) => { p.escolhido = n > 0; (n, false, true) }
        None => achar_na_loja(j, f),
    };
    p.duvida = duvida;
    p.parcial = !respondeu;
    let loja = (numero > 0).then(|| f.itens(&[numero], &f.lingua)).flatten();
    let oficial = loja.as_ref().and_then(|(_, itens)| itens.iter().find_map(ficha::da_loja)).filter(|x| x.steam == numero);
    if numero > 0 && loja.is_none() { p.parcial = true; }
    let lb = if oficial.is_some() { None } else { achar_no_launchbox(j, f) };
    let mut base = match &oficial {
        Some(o) => o.clone(),
        None => ficha::do_launchbox(&j.titulo, lb.as_ref(), j.console()),
    };
    // O GTA VI do VODKA: a ficha que o Matrix já tem da loja da Microsoft, em português.
    let gta6 = oficial.is_none() && crate::conquistas_gta6::e_entrada_gta6(&j.titulo, &j.alvo);
    let guardada = if gta6 && f.do_disco { crate::sources::ficha_guardada(crate::launchbox_fichas::FICHA_GTA6) } else { None };
    if let Some(g) = &guardada {
        base.nome = ficha::limpar_nome(&g.name);
        if !g.description.is_empty() { base.descricao = ficha::descricao_de_loja(&g.description); }
        if !g.developers.is_empty() { base.desenvolvedoras = ficha::lista_de_nomes(&g.developers); }
        if !g.publishers.is_empty() { base.distribuidoras = ficha::lista_de_nomes(&g.publishers); }
        let data = ficha::data_iso(&iso_do_extenso(&g.release));
        if data > 0 { base.lancamento = data; }
    }
    p.ficha = e.aplicar(base);
    p.fixa = oficial.is_none() || e.mexe_no_texto();

    /* ------------ as artes ------------ */
    let baixar = |u: &str| (f.baixar)(u).filter(|b| b.len() > 256);
    let mut prontas: BTreeMap<&str, Arte> = BTreeMap::new();
    let mut capa: Option<Vec<u8>> = None;
    let mut cenario: Option<(Vec<u8>, bool)> = None;
    if let (Some((corpo, itens)), true) = (&loja, oficial.is_some()) {
        let chaves = ["library_capsule_2x", "library_capsule", "header_2x", "header", "library_hero_2x", "library_hero"];
        let urls = crate::steam::artes_da_loja(corpo, &chaves).remove(&numero).unwrap_or_else(|| vec![None; chaves.len()]);
        let primeira = |de: std::ops::Range<usize>| urls[de].iter().flatten().find_map(|u| baixar(u)).and_then(arte::como_veio);
        if let Some(a) = primeira(0..2) { capa = Some(a.bytes.clone()); prontas.insert("em_pe", a); }
        if let Some(a) = primeira(2..4) { cenario = Some((a.bytes.clone(), true)); prontas.insert("deitada", a); }
        if let Some(a) = primeira(4..6) { prontas.insert("fundo", a); }
        /* O LOGO NÃO VEM NA RESPOSTA DA LOJA: quem sabe o arquivo e o lugar dele na tela é o
         * cliente, e o deste PC só conhece os jogos que já viu. Dos outros, a mesma informação
         * está numa cópia pública da base da Steam (só o número do jogo vai no pedido). */
        let publico = if f.logos.contains_key(&numero) { None } else { baixar(&format!("https://api.steamcmd.net/v1/info/{numero}")).and_then(|b| logo_publico(&b, numero)) };
        let conhecido = f.logos.get(&numero).or(publico.as_ref());
        let arquivos = conhecido.map(|l| l.arquivos.clone()).unwrap_or_default().into_iter().chain(["logo_2x.png".to_string(), "logo.png".to_string()]);
        if let Some(a) = arquivos.take(4).find_map(|a| baixar(&format!("{BASE_ARTES}steam/apps/{numero}/{a}"))).and_then(arte::como_veio) { prontas.insert("logo", a); }
        p.sem_logo = conhecido.is_some_and(|l| l.arquivos.is_empty()) && !prontas.contains_key("logo");
        if let Some(l) = conhecido { p.posicao = l.posicao.clone(); }
        let icone = itens.iter().find(|i| i["appid"].as_u64() == Some(numero as u64)).and_then(|i| i["assets"]["community_icon"].as_str()).filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(a) = icone.and_then(|h| baixar(&format!("https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{numero}/{h}.jpg"))).and_then(arte::como_veio) { prontas.insert("icone", a); }
    } else {
        let limpo = ficha::limpar_nome(&j.titulo);
        let da_base = f.artes.as_ref().filter(|_| !j.console()).and_then(|a| a.de(&limpo));
        let console = f.consoles.as_ref().filter(|_| j.console()).and_then(|c| c.cover(&j.titulo, &j.plataforma));
        let caixa = console.or_else(|| f.capas.as_ref().filter(|_| !j.console()).and_then(|c| c.cover(&limpo)));
        // A capa que o catálogo dá a um port é a do port; a da caixa do jogo ganha dela.
        let mut capas = [j.capa.starts_with("https://").then(|| j.capa.clone()), caixa];
        if j.port { capas.reverse(); }
        capa = capas.into_iter().flatten().find_map(|u| baixar(&u));
        let de_lb = lb.as_ref().map(|l| (l.fundo.clone(), l.logo.clone(), l.capturas.clone())).unwrap_or_default();
        let fundos = guardada.iter().map(|g| g.fundo.clone()).chain([de_lb.0]).chain(da_base.iter().filter_map(|a| a.fundo.clone())).chain(de_lb.2.into_iter().take(1));
        cenario = fundos.filter(|u| u.starts_with("https://")).find_map(|u| baixar(&u)).map(|b| (b, false));
        let logos = [de_lb.1].into_iter().chain(da_base.and_then(|a| a.logo)).filter(|u| u.starts_with("https://"));
        if let Some(a) = logos.map(|u| baixar(&u)).find_map(|b| arte::logo(&b?)) { prontas.insert("logo", a); }
    }
    // O que a pessoa escolheu, no lugar do automático; no tamanho certo, se não vier nele.
    for (vaga, de) in &e.artes {
        let bytes = if de.starts_with("https://") { baixar(de) } else { std::fs::read(de).ok().filter(|b| b.len() < 32 * 1024 * 1024) };
        let Some(b) = bytes else { p.parcial = true; continue };
        let a = match vaga.as_str() {
            "em_pe" => { capa = Some(b.clone()); arte::em_pe(&b) }
            "deitada" => arte::deitada(&b, None, None),
            "fundo" => { cenario = Some((b.clone(), false)); arte::fundo(&b, false) }
            "logo" => arte::logo(&b),
            "icone" => arte::quadrado(&b, 64, 0.5),
            _ => None,
        };
        if let (Some(a), Some((vaga, _))) = (a, ficha::ARTES.iter().find(|(v, _)| v == vaga)) { prontas.insert(vaga, a); }
    }
    // O que ainda falta é montado das artes que há: nenhuma vaga fica cinza.
    if !prontas.contains_key("em_pe") {
        let de = capa.as_deref().or(cenario.as_ref().map(|c| c.0.as_slice()));
        if let Some(a) = de.and_then(arte::em_pe) { prontas.insert("em_pe", a); }
    }
    if !prontas.contains_key("fundo") {
        let a = match (&cenario, &capa) { (Some((b, texto)), _) => arte::fundo(b, *texto), (None, Some(c)) => arte::fundo(c, true), _ => None };
        if let Some(a) = a { prontas.insert("fundo", a); }
    }
    if !prontas.contains_key("deitada") {
        let logo = prontas.get("logo").map(|l| l.bytes.clone());
        let de = cenario.as_ref().map(|c| c.0.as_slice()).or(capa.as_deref());
        if let Some(a) = de.and_then(|d| arte::deitada(d, logo.as_deref(), capa.as_deref())) { prontas.insert("deitada", a); }
    }
    if !prontas.contains_key("icone") {
        // Sem capa, o ícone do próprio programa; sem ele, um pedaço da arte de fundo.
        let do_programa = || j.exe().filter(|_| f.do_disco).and_then(|e| crate::alternar::icone_do_programa(&e.display().to_string())).and_then(|(lado, rgba)| arte::quadrado(&arte::png(lado, lado, &rgba), 64, 0.5));
        if let Some(a) = capa.as_deref().and_then(arte::icone).or_else(do_programa).or_else(|| arte::icone(&cenario.as_ref()?.0)) { prontas.insert("icone", a); }
    }
    let _ = std::fs::create_dir_all(pasta);
    for (vaga, a) in prontas {
        let nome = format!("{vaga}.{}", a.ext);
        // A outra extensão, de uma vez anterior, não fica para trás.
        let _ = std::fs::remove_file(pasta.join(format!("{vaga}.{}", if a.ext == "png" { "jpg" } else { "png" })));
        if std::fs::write(pasta.join(&nome), &a.bytes).is_ok() { p.artes.insert(vaga.to_string(), nome); }
    }
    p
}

/* ------------------------------ as conquistas ------------------------------ */

/// O nome interno no pacote: letras e algarismos, começando por letra (o plugin trata número
/// puro como posição na lista).
fn id_da_conquista(chave: &str) -> String { format!("c{}", &soma(chave.as_bytes())[..12]) }

/// O número do título de um jogo de Xbox 360, lido do arquivo dele.
///
/// O port não tem esse arquivo: vale o do jogo de mesmo nome no perfil do Xbox da pessoa.
fn numero_do_360(j: &Jogo, nome: &str) -> Option<u32> {
    if j.port { return Some(()).filter(|_| j.plataforma == "Xbox 360").and_then(|_| crate::perfil::numero_do_360(nome)); }
    crate::emulators::system_of(&j.alvo).filter(|s| *s == crate::emulators::System::Xbox360)?;
    crate::classic_art::title_id(&crate::emulators::rom_of(&j.alvo)?)
}

/// A lista do jogo de console que um port refaz, pelo nome. Só a do RetroAchievements: as dos
/// emuladores deste PC são o andamento de outra cópia.
fn lista_do_port(j: &Jogo, nome: &str, tempo: crate::trofeus_switch::Tempo) -> Result<Vec<crate::layout::AchievementRow>, String> {
    use crate::conquistas_retro::{buscar, fonte, Estado};
    if fonte(&j.plataforma) != "RetroAchievements" { return Err("sem lista".into()); }
    let r = buscar(&crate::emulators::directory(), String::new(), &j.plataforma, &[nome.to_string()], tempo);
    match r.estado { Estado::Pronto => Ok(r.linhas), Estado::SemConquistas => Err("sem lista".into()), _ => Err("agora não".into()) }
}

/// Como este jogo se chama no Xbox, para o tempo de jogo de lá. Os de outros consoles não têm par:
/// a versão de PlayStation e a de Xbox são partidas diferentes.
fn no_xbox(j: &Jogo, nome: &str) -> Option<crate::xbox::NoXbox> {
    use crate::xbox::NoXbox::*;
    if crate::conquistas_gta6::e_entrada_gta6(&j.titulo, &j.alvo) || crate::conquistas_gta6::arquivo_de(&j.alvo).is_some() { return Some(Numero(crate::conquistas_gta6::TITULO_XBOX)); }
    if let Some(n) = numero_do_360(j, nome) { return Some(Numero(n as u64)); }
    (!j.console() && !j.port).then(|| Nome(nome.to_string()))
}

/// O TEMPO DE JOGO COM O DO XBOX: o maior dos dois, nunca a soma (o Matrix avisa o Xbox enquanto
/// se joga, então os mesmos minutos podem estar nos dois). O do Xbox fica guardado por uma hora.
pub fn com_tempo_do_xbox(raiz: &Path, jogos: &mut [(&mut Jogo, String)]) {
    tempo_com(&raiz.join("cartuchos").join("minutos-xbox.json"), jogos, |pedidos| {
        let (quais, nomes): (Vec<usize>, Vec<_>) = pedidos.iter().enumerate().filter_map(|(n, (j, nome))| Some((n, no_xbox(j, nome)?))).unzip();
        let mut v = vec![0; pedidos.len()];
        if nomes.is_empty() { return Some(v); }
        for (n, m) in quais.into_iter().zip(crate::xbox::minutos_da_conta(&nomes)?) { v[n] = m; }
        Some(v)
    });
}

fn tempo_com(arquivo: &Path, jogos: &mut [(&mut Jogo, String)], buscar: impl FnOnce(&[(Jogo, String)]) -> Option<Vec<u32>>) {
    let antes: BTreeMap<String, u32> = std::fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let novo = std::fs::metadata(arquivo).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|i| i.as_secs() < 3600);
    let mut mapa = antes.clone();
    if !novo || jogos.iter().any(|(j, _)| !antes.contains_key(&j.id)) {
        let pedidos: Vec<(Jogo, String)> = jogos.iter().map(|(j, n)| ((**j).clone(), n.clone())).collect();
        if let Some(v) = buscar(&pedidos) {
            for ((j, _), m) in pedidos.iter().zip(v) { let x = mapa.entry(j.id.clone()).or_default(); *x = m.max(*x); }
            if let Some(p) = arquivo.parent() { let _ = std::fs::create_dir_all(p); }
            let _ = std::fs::write(arquivo, serde_json::to_vec(&mapa).unwrap_or_default());
        }
    }
    for (j, _) in jogos { j.minutos = j.minutos.max(mapa.get(&j.id).copied().unwrap_or(0)); }
}

/// A descrição sem o que o Matrix junta para a tela dele: a medalha na frente ("Ouro · "), os
/// pontos ("· 5 pontos") e o andamento ("· 3 de 10") no fim. Num nativo da Steam nada disso
/// aparece, e o andamento mudaria o número da conquista a cada partida.
fn so_a_descricao(texto: &str) -> &str {
    let medalha = |t: &str| ["Platina", "Ouro", "Prata", "Bronze"].contains(&t);
    let numero = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.');
    let conta = |t: &str| t.strip_suffix(" pontos").is_some_and(numero) || t.split_once(" de ").is_some_and(|(a, b)| numero(a) && numero(b));
    let mut t = texto.trim();
    if medalha(t) { return ""; }
    if let Some((_, resto)) = t.split_once(" · ").filter(|(m, _)| medalha(m)) { t = resto; }
    while let Some((antes, _)) = t.rsplit_once(" · ").filter(|(_, fim)| conta(fim)) { t = antes; }
    if conta(t) { "" } else { t.trim() }
}

/// A loja diz que este jogo tem conquistas (categoria 22)?
fn tem_lista_na_loja(ficha: &Ficha) -> bool { ficha.steam != 0 && ficha.categorias.contains(&ficha::CONQUISTAS) }

/// As conquistas de verdade do jogo, as que o Matrix já mostra. Vazio: não tem. `None`: não deu
/// para saber agora (fica a lista de antes).
fn conquistas(j: &Jogo, p: &Preparado, f: &Fontes) -> Option<Vec<Conquista>> {
    let mut lista: Vec<Conquista> = Vec::new();
    let repack = j.exe().filter(|_| !(j.port && j.console()) && crate::conquistas_gta6::arquivo_de(&j.alvo).is_none());
    if let Some(exe) = repack {
        // As de outro jogo (o 480 emprestado) não são deste.
        let do_emulador = crate::conquistas_extra::repack_com_hora(exe).filter(|(n, l)| *n != 480 && !l.is_empty() && (p.ficha.steam == 0 || p.ficha.steam == *n));
        let (appid, linhas) = match do_emulador {
            Some(x) => x,
            /* SEM EMULADOR DA STEAM NA PASTA (a cópia veio de outra loja): a lista oficial do jogo,
             * toda por alcançar, que é o que o nativo mostra a quem não ganhou nenhuma. */
            None if tem_lista_na_loja(&p.ficha) && f.do_disco => {
                let mut oficial: Vec<_> = crate::conquistas_extra::steam_schema(p.ficha.steam).into_iter().map(|(api, i)| (api, i, None)).collect();
                if oficial.is_empty() { return None; }
                oficial.sort_by(|a, b| a.0.cmp(&b.0));
                (p.ficha.steam, oficial)
            }
            None => return Some(lista),
        };
        let raridade = raridades(appid, f);
        for (api, i, obtida) in linhas {
            let quanto = raridade.get(&api.to_ascii_lowercase()).copied();
            lista.push(Conquista { id: id_da_conquista(&api), nome: i.title, descricao: i.description, secreta: i.hidden, raridade: quanto, obtida, icone: i.icon });
        }
    } else if let Some(arquivo) = crate::conquistas_gta6::arquivo_de(&j.alvo) {
        /* PELO NÚMERO, QUE É O DO PRÓPRIO XBOX: a imagem e a raridade vêm de lá. A lista do menu
         * rápido não serve: ela escreve o progresso na descrição, "(4%)", que nenhum nativo tem. */
        let xbox = crate::conquistas_gta6::do_xbox();
        for (n, c, obtida) in crate::conquistas_gta6::com_hora(&arquivo) {
            let x = xbox.get(&n).cloned().unwrap_or_default();
            lista.push(Conquista { id: id_da_conquista(&format!("gta6:{n}")), nome: c.nome, descricao: c.descricao, secreta: c.secreta, raridade: x.raridade, obtida, icone: x.imagem });
        }
    } else {
        let tempo = crate::trofeus_switch::Tempo { horas: j.minutos as f64 / 60.0, vezes: j.vezes };
        // Pelo nome certo do jogo; o do arquivo ("DBZ Budokai HD") é a segunda tentativa.
        let pelo = |nome: &str| if j.port { lista_do_port(j, nome, tempo) } else { crate::conquistas_extra::lista_do_aberto(&j.alvo, nome, tempo) };
        let achada = pelo(&p.ficha.nome).or_else(|e| if p.ficha.nome == j.titulo { Err(e) } else { pelo(&j.titulo) });
        let linhas = match achada {
            Ok(l) => l,
            Err(motivo) if motivo.contains("agora") => return None,
            /* XBOX 360 QUE AINDA NÃO ABRIU NO EMULADOR: o Xenia só cria a lista ao abrir o jogo. A
             * oficial vem do Xbox, pelo número que está no arquivo, e nenhuma foi ganha ainda. */
            Err(_) => match numero_do_360(j, &p.ficha.nome).filter(|_| f.do_disco) {
                Some(n) => {
                    for a in crate::xbox::lista_do_360(n)? {
                        lista.push(Conquista { id: id_da_conquista(&format!("{}\u{1}{}", a.nome, a.descricao)), nome: a.nome, descricao: a.descricao, secreta: a.secreta, raridade: a.raridade, obtida: None, icone: a.imagem });
                    }
                    Vec::new()
                }
                None => return Some(lista),
            },
        };
        for l in linhas {
            let descricao = so_a_descricao(&l.description).to_string();
            lista.push(Conquista {
                id: id_da_conquista(&format!("{}\u{1}{descricao}", l.name)), nome: l.name, descricao, secreta: l.secret,
                raridade: l.raridade, obtida: l.unlocked.then_some(0), icone: l.icon_url,
            });
        }
        /* SEMPRE NA MESMA ORDEM: a lista do Matrix põe as obtidas primeiro, e o plugin veria uma
         * lista "nova" a cada conquista. */
        lista.sort_by(|a, b| a.id.cmp(&b.id));
    }
    lista.retain(|c| !c.nome.trim().is_empty());
    let mut vistos = std::collections::HashSet::new();
    lista.retain(|c| vistos.insert(c.id.clone()));
    lista.truncate(1000);
    /* SEM IMAGEM, A DO XBOX: o mesmo jogo quase sempre tem as mesmas conquistas lá, e lá toda
     * conquista tem imagem. Só entra a de mesmo nome, com as duas listas batendo. */
    if f.do_disco && lista.iter().any(|c| c.icone.is_empty()) {
        let ingles = if p.ficha.steam != 0 { crate::conquistas_extra::steam_schema_lang(p.ficha.steam, "english") } else { HashMap::new() };
        let ingles: HashMap<String, String> = ingles.into_iter().map(|(api, i)| (id_da_conquista(&api), i.title)).collect();
        let nomes: Vec<(String, String)> = lista.iter().map(|c| (c.nome.clone(), ingles.get(&c.id).cloned().unwrap_or_default())).collect();
        for (c, imagem) in lista.iter_mut().zip(crate::xbox::imagens_para(&p.ficha.nome, &nomes)) {
            if let Some(u) = imagem.filter(|_| c.icone.is_empty()) { c.icone = u; }
        }
    }
    let pasta = pasta_do_jogo(&f.raiz, &j.id).join("conquistas");
    let _ = std::fs::create_dir_all(&pasta);
    // As imagens de uma lista de antes, que nenhuma conquista usa mais.
    let usados: std::collections::HashSet<&str> = lista.iter().map(|c| c.id.as_str()).collect();
    for e in std::fs::read_dir(&pasta).into_iter().flatten().flatten() {
        if !lista.is_empty() && !e.path().file_stem().and_then(|n| n.to_str()).is_some_and(|n| usados.contains(n)) { let _ = std::fs::remove_file(e.path()); }
    }
    let do_jogo = p.artes.get("icone").and_then(|a| std::fs::read(pasta.with_file_name(a)).ok());
    for c in &lista {
        let arquivo = pasta.join(format!("{}.png", c.id));
        // `.emprestado`: o que está lá é o ícone do jogo, até o da conquista chegar.
        let emprestado = arquivo.with_extension("emprestado");
        if arquivo.is_file() && (c.icone.is_empty() || !emprestado.is_file()) { continue; }
        /* CONQUISTA SEM ÍCONE (as do GTA VI sem a conta do Xbox): o do jogo. Sem arquivo nenhum o plugin põe a
         * capa em cor até nas bloqueadas, e a Steam as mostra em cinza. */
        let dela = || match crate::conquistas_emu::do_disco(&c.icone) { Some(local) => local, None => (f.baixar)(&c.icone) };
        let dela = if c.icone.is_empty() { None } else { dela().and_then(|b| arte::quadrado(&b, 64, 0.5)) };
        if let Some(a) = dela {
            if std::fs::write(&arquivo, a.bytes).is_ok() { let _ = std::fs::remove_file(&emprestado); }
        } else if let Some(a) = do_jogo.as_ref().filter(|_| !arquivo.is_file()).and_then(|b| arte::quadrado(b, 64, 0.5)) {
            if std::fs::write(&arquivo, a.bytes).is_ok() { let _ = std::fs::write(&emprestado, b""); }
        }
    }
    Some(lista)
}

/// Quantos por cento dos jogadores têm cada conquista, como a Steam publica.
fn raridades(appid: u32, f: &Fontes) -> HashMap<String, f32> {
    let url = format!("https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v0002/?gameid={appid}&format=json");
    let v: Value = (f.baixar)(&url).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    ler_raridades(&v)
}

fn ler_raridades(v: &Value) -> HashMap<String, f32> {
    v["achievementpercentages"]["achievements"].as_array().into_iter().flatten().filter_map(|a| {
        // Hoje vem como texto ("81.7"); já veio como número.
        let quanto = a["percent"].as_f64().or_else(|| a["percent"].as_str()?.parse().ok())? as f32;
        Some((a["name"].as_str()?.to_ascii_lowercase(), quanto.clamp(0.0, 100.0)))
    }).collect()
}

/* ------------------------------ o que o cliente já sabe ------------------------------ */

/// O logo de um jogo da loja: onde fica e como se chama o arquivo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Logo { pub posicao: Posicao, pub arquivos: Vec<String> }

/// A posição do logo dos jogos que a Steam deste PC conhece (`appcache/appinfo/`, só leitura).
///
/// A LOJA NÃO DIZ A POSIÇÃO na API pública; o cliente a guarda aqui, junto do nome do arquivo.
/// Jogo que o cliente nunca viu fica no padrão dele.
///
/// O FORMATO (visto no cliente de dezembro de 2026): 256 arquivos pequenos. Um cabeçalho de 44
/// bytes, uma fila de 80 bytes por aplicativo (número, onde começam os dados), os nomes dos
/// campos e os dados em VDF binário, com 20 bytes de soma na frente. Um arquivo de outro
/// formato é pulado.
pub fn logos_do_cliente(steam: &Path) -> HashMap<u32, Logo> {
    let mut saida = HashMap::new();
    for a in std::fs::read_dir(steam.join("appcache").join("appinfo")).into_iter().flatten().flatten() {
        if a.metadata().is_ok_and(|m| m.len() > 64 * 1024 * 1024) { continue; }
        if let Ok(b) = std::fs::read(a.path()) { logos_do_arquivo(&b, &mut saida); }
    }
    saida
}

/// Um arquivo de imagem que pode entrar no endereço da CDN sem levar a outro lugar.
fn arquivo_de_logo(a: &str) -> bool { a.ends_with(".png") && !a.contains("..") && a.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)) }

/// A posição, se for uma das que o cliente tem; senão o padrão dele.
fn posicao_do_logo(onde: Option<String>, largura: Option<f32>, altura: Option<f32>) -> Posicao {
    match (onde, largura, altura) {
        (Some(onde), Some(largura), Some(altura)) if ["BottomLeft", "UpperLeft", "CenterCenter", "UpperCenter", "BottomCenter"].contains(&onde.as_str())
            && largura > 0.0 && altura > 0.0 && largura <= 100.0 && altura <= 100.0 => Posicao { onde, largura, altura },
        _ => Posicao::default(),
    }
}

/// O logo na cópia pública da base da Steam (`api.steamcmd.net`). Sem arquivo nenhum: o jogo não
/// tem logo. `None`: a resposta não serve, e nada se sabe.
fn logo_publico(corpo: &[u8], appid: u32) -> Option<Logo> {
    let v: Value = serde_json::from_slice(corpo).ok()?;
    let comum = v["data"][appid.to_string()]["common"].as_object()?;
    let nada = Value::Null;
    let l = &comum.get("library_assets_full").unwrap_or(&nada)["library_logo"];
    let arquivos: Vec<String> = ["image2x", "image"].iter().filter_map(|k| l[k]["english"].as_str()).filter(|a| arquivo_de_logo(a)).map(str::to_string).collect();
    let p = &l["logo_position"];
    let n = |k: &str| p[k].as_f64().map(|x| x as f32).or_else(|| p[k].as_str()?.parse().ok());
    Some(Logo { posicao: posicao_do_logo(p["pinned_position"].as_str().map(str::to_string), n("width_pct"), n("height_pct")), arquivos })
}

/// Um valor do VDF com os nomes numa tabela à parte.
enum Campo { Mapa(Vec<(u32, Campo)>), Texto(String), Numero(f32), Outro }

fn ler_campos(d: &mut &[u8], fundo: u8) -> Option<Vec<(u32, Campo)>> {
    let mut v = Vec::new();
    if fundo > 24 { return None; }
    loop {
        let (&tipo, resto) = d.split_first()?;
        *d = resto;
        if tipo == 8 { return Some(v); }
        let nome = u32::from_le_bytes(d.get(..4)?.try_into().ok()?);
        *d = &d[4..];
        let mut tira = |n: usize| -> Option<&[u8]> { let (a, b) = (d.get(..n)?, d.get(n..)?); *d = b; Some(a) };
        let campo = match tipo {
            0 => Campo::Mapa(ler_campos(d, fundo + 1)?),
            1 => { let n = d.iter().position(|&b| b == 0)?; let t = String::from_utf8_lossy(&d[..n]).into_owned(); *d = &d[n + 1..]; Campo::Texto(t) }
            2 => Campo::Numero(i32::from_le_bytes(tira(4)?.try_into().ok()?) as f32),
            3 => Campo::Numero(f32::from_le_bytes(tira(4)?.try_into().ok()?)),
            4 | 6 => { tira(4)?; Campo::Outro }
            7 | 10 => { tira(8)?; Campo::Outro }
            _ => return None,
        };
        v.push((nome, campo));
    }
}

fn logos_do_arquivo(b: &[u8], saida: &mut HashMap<u32, Logo>) -> Option<()> {
    let u = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    if u(0)? != 0x0756_442A { return None; }
    let (quantos, fila, nomes_n, nomes_t) = (u(16)?, u(20)?, u(24)?, u(28)?);
    if fila != quantos.checked_mul(80)? { return None; }
    let nomes: Vec<&[u8]> = b.get(44 + fila..44 + fila + nomes_t)?.split(|&c| c == 0).take(nomes_n).collect();
    let chave = |n: &str| nomes.iter().position(|x| *x == n.as_bytes()).map(|i| i as u32);
    let (Some(info), Some(comum), Some(full), Some(logo)) = (chave("appinfo"), chave("common"), chave("library_assets_full"), chave("library_logo")) else { return None };
    let (posicao, onde, largura, altura) = (chave("logo_position"), chave("pinned_position"), chave("width_pct"), chave("height_pct"));
    let (imagem, imagem2, ingles) = (chave("image"), chave("image2x"), chave("english"));
    let dados = 44 + fila + nomes_t;
    fn dentro<'a>(m: &'a [(u32, Campo)], k: Option<u32>) -> Option<&'a Campo> { let k = k?; m.iter().find(|c| c.0 == k).map(|c| &c.1) }
    fn mapa(c: Option<&Campo>) -> &[(u32, Campo)] { match c { Some(Campo::Mapa(m)) => m, _ => &[] } }
    let numero = |c: Option<&Campo>| match c { Some(Campo::Numero(n)) => Some(*n), Some(Campo::Texto(t)) => t.parse::<f32>().ok(), _ => None };
    for i in 0..quantos {
        let em = 44 + i * 80;
        let (Some(appid), Some(inicio)) = (u(em), u(em + 4)) else { break };
        let Some(mut d) = b.get(dados + inicio + 20..) else { continue };
        let Some(raiz) = ler_campos(&mut d, 0) else { continue };
        let l = mapa(dentro(mapa(dentro(mapa(dentro(mapa(dentro(&raiz, Some(info))), Some(comum))), Some(full))), Some(logo)));
        if l.is_empty() { continue; }
        let texto = |c: Option<&Campo>| match c { Some(Campo::Texto(t)) => Some(t.clone()), _ => None };
        let arquivos: Vec<String> = [imagem2, imagem].into_iter().filter_map(|k| texto(dentro(mapa(dentro(l, k)), ingles)))
            .filter(|a| arquivo_de_logo(a)).collect();
        let pos = mapa(dentro(l, posicao));
        let p = posicao_do_logo(texto(dentro(pos, onde)), numero(dentro(pos, largura)), numero(dentro(pos, altura)));
        saida.insert(appid as u32, Logo { posicao: p, arquivos });
    }
    Some(())
}

/// Um `appinfo_XX.vdf` com um aplicativo só, para os testes.
#[cfg(test)]
pub(crate) fn appinfo_de_teste(appid: u32, onde: &str, largura: u32, altura: &str) -> Vec<u8> {
    let nomes = ["appinfo", "common", "library_assets_full", "library_logo", "logo_position", "pinned_position", "width_pct", "height_pct", "image", "image2x", "english"];
    let k = |n: &str| (nomes.iter().position(|x| *x == n).unwrap() as u32).to_le_bytes();
    let mut d = vec![0u8; 20];
    let abre = |d: &mut Vec<u8>, n: &str| { d.push(0); d.extend(k(n)); };
    let texto = |d: &mut Vec<u8>, n: &str, v: &str| { d.push(1); d.extend(k(n)); d.extend(v.as_bytes()); d.push(0); };
    for n in ["appinfo", "common", "library_assets_full", "library_logo"] { abre(&mut d, n); }
    abre(&mut d, "image"); texto(&mut d, "english", "abc/logo.png"); d.push(8);
    abre(&mut d, "image2x"); texto(&mut d, "english", "abc/logo_2x.png"); d.push(8);
    abre(&mut d, "logo_position");
    texto(&mut d, "pinned_position", onde);
    d.push(2); d.extend(k("width_pct")); d.extend(largura.to_le_bytes());
    texto(&mut d, "height_pct", altura);
    d.extend([8; 6]);
    let tabela: Vec<u8> = nomes.iter().flat_map(|n| n.bytes().chain([0])).collect();
    let mut b = Vec::new();
    for v in [0x0756_442Au32, 1, 0, 256, 1, 80, nomes.len() as u32, tabela.len() as u32, d.len() as u32, 0, 0] { b.extend(v.to_le_bytes()); }
    let mut fila = Vec::new();
    for v in [appid, 0, d.len() as u32, 64] { fila.extend(v.to_le_bytes()); }
    fila.resize(80, 0);
    b.extend(fila); b.extend(tabela); b.extend(d);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("matrix-preparo-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn imagem(w: u32, h: u32) -> Vec<u8> {
        arte::png(w, h, &(0..w * h).flat_map(|i| [(i % w * 255 / w) as u8, (i / w * 255 / h) as u8, 90, if i % 7 == 0 { 0 } else { 255 }]).collect::<Vec<u8>>())
    }

    fn hades() -> Value {
        json!({ "appid": 1145360, "success": 1, "type": 0, "name": "Hades",
            "categories": { "supported_player_categoryids": [2], "feature_categoryids": [22], "controller_categoryids": [28] },
            "basic_info": { "short_description": "Desafie o deus dos mortos.", "publishers": [{ "name": "Supergiant Games" }], "developers": [{ "name": "Supergiant Games" }] },
            "release": { "steam_release_date": 1600353507i64 },
            "assets": { "asset_url_format": "steam/apps/1145360/${FILENAME}?t=1", "library_capsule_2x": "capa.png", "header": "header.png", "library_hero_2x": "hero.png", "community_icon": "a".repeat(40) } })
    }

    fn fontes<'a>(raiz: &Path, baixar: &'a dyn Fn(&str) -> Option<Vec<u8>>) -> Fontes<'a> {
        Fontes { baixar, raiz: raiz.to_path_buf(), indice: None, artes: None, capas: None, consoles: None, lingua: "brazilian".into(), pais: "BR".into(), logos: HashMap::new(), do_disco: false }
    }

    fn jogo(titulo: &str) -> Jogo {
        let alvo = format!("D:\\Jogos\\{titulo}\\jogo.exe");
        Jogo { id: crate::cartuchos_abrir::id_do_alvo(&alvo), alvo, titulo: titulo.into(), ..Default::default() }
    }

    #[test]
    fn repack_sai_com_a_ficha_e_as_artes_da_loja() {
        let raiz = pasta("repack");
        let pedidos = RefCell::new(Vec::new());
        let baixar = |u: &str| -> Option<Vec<u8>> {
            pedidos.borrow_mut().push(u.to_string());
            if u.contains("storesearch") { return Some(json!({ "items": [{ "id": 1145360, "name": "Hades" }, { "id": 1145350, "name": "Hades II" }] }).to_string().into_bytes()); }
            if u.contains("GetItems") { return Some(json!({ "response": { "store_items": [hades()] } }).to_string().into_bytes()); }
            if u.ends_with("capa.png") { return Some(imagem(60, 90)); }
            if u.ends_with("header.png") { return Some(imagem(92, 43)); }
            if u.ends_with("hero.png") { return Some(imagem(192, 62)); }
            if u.ends_with("abc/logo_2x.png") { return Some(imagem(64, 36)); }
            if u.ends_with(&format!("{}.jpg", "a".repeat(40))) { return Some(imagem(32, 32)); }
            None
        };
        let mut f = fontes(&raiz, &baixar);
        logos_do_arquivo(&appinfo_de_teste(1145360, "CenterCenter", 59, "69.5"), &mut f.logos).unwrap();
        let j = jogo("[06d508e5] Hades v1.38 [FitGirl Repack]");
        let p = preparar(&j, &Edicao::default(), &f);
        assert_eq!((p.ficha.steam, p.ficha.nome.as_str(), p.fixa, p.parcial), (1145360, "Hades", false, false));
        assert_eq!(p.posicao, Posicao { onde: "CenterCenter".into(), largura: 59.0, altura: 69.5 });
        let dir = pasta_do_jogo(&raiz, &j.id);
        assert_eq!(std::fs::read(dir.join(&p.artes["em_pe"])).unwrap(), imagem(60, 90), "a arte da loja vai sem mudar um byte");
        assert_eq!(p.artes.len(), 5);
        assert!(pedidos.borrow().iter().any(|u| u.contains("brazilian")), "na língua do cliente");
        // Na segunda vez nada é pedido de novo.
        pedidos.borrow_mut().clear();
        assert_eq!(preparar(&j, &Edicao::default(), &f), p);
        assert!(pedidos.borrow().is_empty(), "{:?}", pedidos.borrow());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn sem_rede_nada_e_inventado_e_a_ficha_boa_fica() {
        let raiz = pasta("semrede");
        let nada = |_: &str| None;
        let j = jogo("Hades (USA)");
        let p = preparar(&j, &Edicao::default(), &fontes(&raiz, &nada));
        assert!(p.parcial && p.ficha.steam == 0 && p.artes.is_empty());
        assert_eq!(p.ficha.nome, "Hades");
        // Havia uma completa: a queda da internet não a troca por esta.
        let mut boa = p.clone();
        boa.parcial = false;
        boa.quando = 0;
        boa.ficha.descricao = "Completa.".into();
        std::fs::write(pasta_do_jogo(&raiz, &j.id).join("ficha.json"), serde_json::to_vec(&boa).unwrap()).unwrap();
        assert_eq!(preparar(&j, &Edicao::default(), &fontes(&raiz, &nada)).ficha.descricao, "Completa.");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn classico_nao_casa_sozinho_com_a_versao_de_pc() {
        let raiz = pasta("classico");
        let baixar = |u: &str| { assert!(!u.contains("storesearch"), "nem pergunta à loja"); u.ends_with("capa.jpg").then(|| imagem(70, 50)) };
        let mut j = jogo("Hades");
        j.plataforma = "Super Nintendo".into();
        j.capa = "https://exemplo/capa.jpg".into();
        let p = preparar(&j, &Edicao::default(), &fontes(&raiz, &baixar));
        assert_eq!((p.ficha.steam, p.fixa), (0, true));
        assert_eq!(p.artes.keys().map(String::as_str).collect::<Vec<_>>(), ["deitada", "em_pe", "fundo", "icone"], "sem logo, a Steam escreve o nome, como num nativo sem logo");
        // A pessoa disse qual é: aí vale.
        let loja = |u: &str| u.contains("GetItems").then(|| json!({ "response": { "store_items": [hades()] } }).to_string().into_bytes());
        let p = preparar(&j, &Edicao { steam: Some(1145360), ..Default::default() }, &fontes(&raiz, &loja));
        assert_eq!((p.ficha.steam, p.escolhido, p.fixa), (1145360, true, false));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn a_arte_e_o_texto_da_pessoa_ganham_da_loja() {
        let raiz = pasta("editada");
        let minha = raiz.join("minha.png");
        std::fs::write(&minha, imagem(300, 300)).unwrap();
        let baixar = |u: &str| -> Option<Vec<u8>> {
            if u.contains("storesearch") { return Some(json!({ "items": [{ "id": 1145360, "name": "Hades" }] }).to_string().into_bytes()); }
            if u.contains("GetItems") { return Some(json!({ "response": { "store_items": [hades()] } }).to_string().into_bytes()); }
            u.ends_with("capa.png").then(|| imagem(60, 90))
        };
        let mut e = Edicao { nome: Some("Meu Hades".into()), ..Default::default() };
        e.artes.insert("em_pe".into(), minha.display().to_string());
        let p = preparar(&jogo("Hades"), &e, &fontes(&raiz, &baixar));
        assert_eq!((p.ficha.nome.as_str(), p.ficha.steam, p.fixa), ("Meu Hades", 1145360, true));
        let b = std::fs::read(pasta_do_jogo(&raiz, &jogo("Hades").id).join(&p.artes["em_pe"])).unwrap();
        assert_eq!(crate::covers::image_size(&b).unwrap(), (600, 900));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn dois_jogos_com_o_mesmo_nome_ficam_para_a_pessoa() {
        let raiz = pasta("duvida");
        let mut outro = hades();
        outro["appid"] = 999.into();
        let baixar = |u: &str| -> Option<Vec<u8>> {
            if u.contains("storesearch") { return Some(json!({ "items": [{ "id": 1145360, "name": "Hades" }, { "id": 999, "name": "Hades" }] }).to_string().into_bytes()); }
            u.contains("GetItems").then(|| json!({ "response": { "store_items": [hades(), outro.clone()] } }).to_string().into_bytes())
        };
        let p = preparar(&jogo("Hades"), &Edicao::default(), &fontes(&raiz, &baixar));
        assert_eq!((p.ficha.steam, p.duvida), (0, true));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn appinfo_estranho_nao_derruba() {
        let mut m = HashMap::new();
        assert!(logos_do_arquivo(b"", &mut m).is_none());
        assert!(logos_do_arquivo(&[0x2A, 0x44, 0x56, 7, 1, 0, 0, 0], &mut m).is_none());
        let bom = appinfo_de_teste(620, "BottomLeft", 50, "50");
        for n in 0..bom.len() { let _ = logos_do_arquivo(&bom[..n], &mut m); }
        m.clear();
        logos_do_arquivo(&bom, &mut m).unwrap();
        assert_eq!(m[&620].arquivos, ["abc/logo_2x.png", "abc/logo.png"]);
        // Uma posição que o cliente não tem volta ao padrão.
        logos_do_arquivo(&appinfo_de_teste(7, "Nada", 500, "x"), &mut m).unwrap();
        assert_eq!(m[&7].posicao, Posicao::default());
    }

    #[test]
    fn logo_de_jogo_que_o_cliente_nunca_viu() {
        let com = |logo: Value| json!({ "data": { "4115450": { "common": { "library_assets_full": { "library_logo": logo } } } } }).to_string().into_bytes();
        let l = logo_publico(&com(json!({ "image": { "english": "31e7/logo.png" }, "image2x": { "english": "31e7/logo_2x.png" },
            "logo_position": { "pinned_position": "BottomLeft", "width_pct": "40.17", "height_pct": "100" } })), 4115450).unwrap();
        assert_eq!(l.arquivos, ["31e7/logo_2x.png", "31e7/logo.png"]);
        assert_eq!(l.posicao, Posicao { onde: "BottomLeft".into(), largura: 40.17, altura: 100.0 });
        assert!(logo_publico(&com(Value::Null), 4115450).unwrap().arquivos.is_empty(), "nativo sem logo: a Steam escreve o nome");
        assert!(logo_publico(&com(json!({ "image": { "english": "../../x.png" } })), 4115450).unwrap().arquivos.is_empty());
        assert!(logo_publico(&com(Value::Null), 7).is_none(), "resposta de outro jogo");
        assert!(logo_publico(b"<html>", 1).is_none());
    }

    #[test]
    fn a_pasta_do_download_diz_o_nome_inteiro() {
        assert_eq!(nome_da_pasta(Path::new(r"C:\J\Dragon Ball Z- Budokai HD Collection [f19d2339]\4E4D0856\00007000\85475918A997")).as_deref(), Some("Dragon Ball Z- Budokai HD Collection"));
        assert_eq!(nome_da_pasta(Path::new(r"D:\roms\Chrono Trigger [USA]\a.sfc")), None);
    }

    #[test]
    fn tempo_do_xbox_e_o_maior_dos_dois() {
        let raiz = pasta("tempo");
        let arq = raiz.join("minutos-xbox.json");
        let (mut a, mut b) = (Jogo { id: "a".into(), minutos: 90, ..Default::default() }, Jogo { id: "b".into(), minutos: 5, ..Default::default() });
        tempo_com(&arq, &mut [(&mut a, "A".into()), (&mut b, "B".into())], |p| { assert_eq!(p.len(), 2); Some(vec![30, 700]) });
        assert_eq!((a.minutos, b.minutos), (90, 700));
        // Dentro da hora não pergunta de novo; sem rede, vale o guardado.
        b.minutos = 5;
        tempo_com(&arq, &mut [(&mut b, "B".into())], |_| panic!("ainda vale"));
        assert_eq!(b.minutos, 700);
        let mut c = Jogo { id: "c".into(), minutos: 12, ..Default::default() };
        tempo_com(&arq, &mut [(&mut c, "C".into())], |_| None);
        assert_eq!(c.minutos, 12, "sem conta, o que o Matrix gravou");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn so_o_que_tem_par_no_xbox_pergunta() {
        use crate::xbox::NoXbox::*;
        let j = |plataforma: &str, port| Jogo { titulo: "Hades".into(), alvo: r"C:\nada\hades.exe".into(), plataforma: plataforma.into(), port, ..Default::default() };
        assert!(matches!(no_xbox(&j("", false), "Hades"), Some(Nome(n)) if n == "Hades"));
        assert!(no_xbox(&j("PlayStation 2", false), "Hades").is_none());
        assert!(no_xbox(&j("", true), "Hades").is_none());
    }

    #[test]
    fn descricao_como_a_de_um_nativo() {
        for (de, para) in [("Comece · 5 pontos", "Comece"), ("Ouro · Vença o chefe", "Vença o chefe"), ("Bronze", ""), ("Prata · 3 de 10", ""),
            ("Bronze · Ache as luas · 3 de 10", "Ache as luas"), ("Ganhe 5 de 5", "Ganhe 5 de 5"), ("Fale · e ouça", "Fale · e ouça"), ("", "")] {
            assert_eq!(so_a_descricao(de), para, "{de}");
        }
    }

    #[test]
    fn a_lista_oficial_so_quando_a_loja_diz_que_ha() {
        let f = |steam, categorias: &[u32]| Ficha { steam, categorias: categorias.to_vec(), ..Default::default() };
        assert!(tem_lista_na_loja(&f(1238080, &[1, 2, 22])));
        assert!(!tem_lista_na_loja(&f(380840, &[1, 27])), "jogo da loja sem conquistas");
        assert!(!tem_lista_na_loja(&f(0, &[22])), "jogo que não casou com a loja");
    }

    #[test]
    fn raridade_como_texto_e_como_numero() {
        let v = json!({ "achievementpercentages": { "achievements": [{ "name": "A", "percent": "81.7" }, { "name": "B", "percent": 3.5 }, { "name": "C" }] } });
        let r = ler_raridades(&v);
        assert_eq!((r["a"], r["b"], r.len()), (81.7, 3.5, 2));
    }

    #[test]
    fn data_por_extenso_volta() {
        assert_eq!(iso_do_extenso("24/fev./2017"), "2017-02-24");
        assert_eq!(iso_do_extenso("1/mai./2020"), "2020-05-01");
        assert_eq!(iso_do_extenso("2020"), "");
    }
}
