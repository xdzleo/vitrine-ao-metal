//! Levar os jogos do Matrix à Steam, e desfazer: que arquivos mudam, e para quê.
//!
//! PLANO E EXECUÇÃO SEPARADOS. `planejar` só lê e devolve a lista do que mudaria; `executar`
//! grava. O plano é refeito com a Steam já fechada, porque ela regrava o `shortcuts.vdf` ao
//! fechar. Desfazer é o mesmo plano, sem jogo nenhum.
//!
//! O QUE É NOSSO fica no livro (`cartuchos.json`, na pasta do Matrix): cada atalho, cada campo
//! dele, cada arte e cada registro do plugin que o Matrix gravou. SÓ SE MEXE NO QUE AINDA ESTÁ
//! COMO O MATRIX DEIXOU: um nome trocado na Steam, uma arte escolhida pela pessoa ou uma ficha
//! editada no plugin deixam de ser nossos e ficam, inclusive ao desfazer. Atalho apagado na
//! Steam não volta enquanto a opção estiver ligada.
//!
//! OS ATALHOS QUE JÁ EXISTEM:
//! - criado pelo próprio Matrix (a marca "Tungsten"): passa a ser este, com a ficha completa, e
//!   volta a ser o de antes ao desfazer;
//! - da pessoa, para o mesmo jogo: não muda, e não ganha um segundo. Só o que nele está vazio
//!   (arte, ficha) é preenchido.
//!
//! QUEDA NO MEIO: o livro é gravado antes, com o antigo e o novo valendo, e de novo no fim.

use crate::atalhos::Valor;
use crate::cartuchos_ficha as ficha;
use crate::cartuchos_plugin as plugin;
use crate::cartuchos_preparo::{pasta_do_jogo, soma, Jogo, Posicao, Preparado};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Um jogo pronto para ir, e as vagas de arte que a pessoa escolheu no Matrix.
#[derive(Clone, Debug)]
pub struct Pronto { pub jogo: Jogo, pub ficha: Arc<Preparado>, pub escolhidas: BTreeSet<String> }

/* ------------------------------ o livro ------------------------------ */

/// O que o Matrix gravou. Cada valor é uma lista: normalmente um só, e dois (o antigo e o
/// novo) enquanto uma gravação está no meio.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Livro {
    pub em_andamento: bool,
    pub contas: BTreeMap<String, Conta>,
    /// Arquivo do plugin → número do atalho → o que foi gravado.
    pub plugin: BTreeMap<String, BTreeMap<String, Vec<Value>>>,
    /// Arquivo de `packs/` → soma.
    pub pacotes: BTreeMap<String, Vec<String>>,
    /// Arquivos do plugin que não existiam antes de nós.
    pub criados: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conta {
    /// Pelo número do jogo no Matrix.
    pub atalhos: BTreeMap<String, Atalho>,
    /// Arquivo da pasta `grid` → soma.
    pub grid: BTreeMap<String, Vec<String>>,
    /// Artes que já estavam lá e foram trocadas: a cópia volta ao desfazer.
    pub guardadas: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Atalho {
    pub appid: u32,
    pub campos: BTreeMap<String, Vec<String>>,
    /// O atalho antigo do Matrix, como era: volta ao desfazer.
    pub antes: Option<BTreeMap<String, String>>,
    /// A pessoa apagou na Steam: não volta.
    pub dispensado: bool,
    /// O atalho é da pessoa: só o vazio é preenchido.
    pub da_pessoa: bool,
}

impl Livro {
    pub fn ler(raiz: &Path) -> Self {
        std::fs::read(raiz.join("cartuchos.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn vazio(&self) -> bool {
        self.pacotes.is_empty() && self.plugin.values().all(BTreeMap::is_empty)
            && self.contas.values().all(|c| c.atalhos.is_empty() && c.grid.is_empty() && c.guardadas.is_empty())
    }

    /// Como o atalho antigo do Matrix para este jogo se chamava.
    pub fn nome_antigo(&self, id: &str) -> Option<String> {
        self.contas.values().find_map(|c| c.atalhos.get(id)?.antes.as_ref()?.get("AppName").filter(|n| !n.is_empty()).cloned())
    }

    /// Os dois valendo: o que se grava antes de começar.
    fn junto(antigo: &Livro, novo: &Livro) -> Livro {
        fn soma_listas<T: Clone + PartialEq>(de: &BTreeMap<String, Vec<T>>, para: &mut BTreeMap<String, Vec<T>>) {
            for (k, v) in de {
                let lista = para.entry(k.clone()).or_default();
                for x in v { if !lista.contains(x) { lista.push(x.clone()); } }
            }
        }
        let mut l = novo.clone();
        l.em_andamento = true;
        for (nome, c) in &antigo.contas {
            let para = l.contas.entry(nome.clone()).or_default();
            soma_listas(&c.grid, &mut para.grid);
            para.guardadas.extend(c.guardadas.iter().cloned());
            for (id, a) in &c.atalhos {
                match para.atalhos.get_mut(id) { Some(n) => soma_listas(&a.campos, &mut n.campos), None => { para.atalhos.insert(id.clone(), a.clone()); } }
            }
        }
        for (arquivo, m) in &antigo.plugin { soma_listas(m, l.plugin.entry(arquivo.clone()).or_default()); }
        soma_listas(&antigo.pacotes, &mut l.pacotes);
        l.criados.extend(antigo.criados.iter().cloned());
        l
    }
}

/* ------------------------------ o plano ------------------------------ */

#[derive(Clone, Debug, PartialEq)]
pub enum De { Bytes(Vec<u8>), Arquivo(PathBuf) }

#[derive(Clone, Debug, Default)]
pub struct Plano {
    pub gravar: Vec<(PathBuf, De)>,
    pub apagar: Vec<PathBuf>,
    /// Artes que vão ser trocadas: a cópia é feita antes de qualquer gravação.
    pub guardar: Vec<(PathBuf, PathBuf)>,
    pub livro: Livro,
    pub problemas: Vec<String>,
    /// Os jogos com algo novo (fora o tempo de jogo).
    pub mudaram: BTreeSet<String>,
    /// Jogos com atalho na Steam depois deste plano, e os que a pessoa apagou lá.
    pub levados: BTreeSet<String>,
    pub dispensados: BTreeSet<String>,
}

impl Plano {
    pub fn nada(&self, atual: &Livro) -> bool { self.gravar.is_empty() && self.apagar.is_empty() && self.livro == *atual }
}

/// A soma dos arquivos, guardada enquanto eles não mudam: o plano é refeito muitas vezes e as
/// artes têm megabytes.
#[derive(Default)]
pub struct Somas(HashMap<PathBuf, (u64, Option<SystemTime>, String)>);

impl Somas {
    fn de(&mut self, p: &Path) -> Option<String> {
        let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
        let (tamanho, quando) = (m.len(), m.modified().ok());
        if let Some((t, q, s)) = self.0.get(p) { if *t == tamanho && *q == quando { return Some(s.clone()); } }
        let s = soma(&std::fs::read(p).ok()?);
        self.0.insert(p.to_path_buf(), (tamanho, quando, s.clone()));
        Some(s)
    }
}

/// Onde tudo fica. `raiz` é a pasta do Matrix.
pub struct Lugar<'a> { pub steam: &'a Path, pub raiz: &'a Path, pub shell: &'a Path }

const CAMPOS: [&str; 5] = ["AppName", "Exe", "StartDir", "icon", "LaunchOptions"];
const EXTENSOES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
/// A posição que o serviço de atalhos antigo gravava (ver `atalhos::gravar_artes`).
fn posicao_padrao() -> Value { json_da_posicao(&Posicao::default()) }

fn json_da_posicao(p: &Posicao) -> Value {
    json!({ "nVersion": 1, "logoPosition": { "pinnedPosition": p.onde, "nWidthPct": p.largura, "nHeightPct": p.altura, "nVersion": 1 } })
}

fn campo<'a>(e: &'a [(String, Valor)], nome: &str) -> Option<&'a Valor> { e.iter().find(|(k, _)| k.eq_ignore_ascii_case(nome)).map(|(_, v)| v) }
fn texto<'a>(e: &'a [(String, Valor)], nome: &str) -> &'a str { match campo(e, nome) { Some(Valor::Texto(t)) => t, _ => "" } }
fn inteiro(e: &[(String, Valor)], nome: &str) -> u32 { match campo(e, nome) { Some(Valor::Int(n)) => *n, _ => 0 } }
fn por(e: &mut Vec<(String, Valor)>, nome: &str, v: Valor) {
    match e.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(nome)) { Some(x) => x.1 = v, None => e.push((nome.into(), v)) }
}

/// O atalho que o serviço antigo do Matrix criava para um executável.
fn do_matrix_antigo(e: &[(String, Valor)]) -> bool {
    let marca = matches!(campo(e, "tags"), Some(Valor::Mapa(t)) if t.iter().any(|(_, v)| matches!(v, Valor::Texto(t) if t == "Tungsten")));
    marca && texto(e, "LaunchOptions").is_empty()
}

/// Os jogos que estão na Steam por um atalho antigo do Matrix, como a pasta deles diz: o nome é o
/// que o atalho tinha antes de a ficha o limpar. Só os que ainda existem no disco.
pub fn dos_atalhos_antigos(steam: &Path, livro: &Livro) -> Vec<Jogo> {
    let mut v: BTreeMap<String, Jogo> = BTreeMap::new();
    for config in crate::atalhos::contas(steam) {
        let Some(raiz) = std::fs::read(config.join("shortcuts.vdf")).ok().and_then(|b| crate::atalhos::ler_vdf(&b)) else { continue };
        let nossos = config.parent().and_then(Path::file_name).and_then(|n| livro.contas.get(n.to_str()?));
        for (_, lista) in raiz.iter().filter(|(k, _)| k.eq_ignore_ascii_case("shortcuts")) {
            let Valor::Mapa(lista) = lista else { continue };
            for (_, e) in lista {
                let Valor::Mapa(e) = e else { continue };
                let alvo = texto(e, "Exe").trim_matches('"').to_string();
                if !do_matrix_antigo(e) || !crate::installed::is_playable_local_target(&alvo) { continue; }
                let antes = nossos.and_then(|c| c.atalhos.values().find(|a| a.appid == inteiro(e, "appid"))?.antes.as_ref()?.get("AppName").cloned());
                let j = Jogo { id: crate::cartuchos_abrir::id_do_alvo(&alvo), titulo: antes.unwrap_or_else(|| texto(e, "AppName").to_string()), alvo, so_ficha: true, ..Default::default() };
                v.entry(j.id.clone()).or_insert(j);
            }
        }
    }
    v.into_values().collect()
}

fn opcoes(id: &str) -> String { format!("{} {id}", crate::cartuchos_abrir::OPCAO) }

/// O número do atalho novo: vem do número do jogo, então é o mesmo se a opção for desligada e
/// ligada de novo (as coleções da pessoa continuam valendo).
fn numero_novo(id: &str, usados: &HashSet<u32>) -> u32 {
    let mut n = crate::atalhos::crc32(format!("matrix:{id}").as_bytes()) | 0x8000_0000;
    while usados.contains(&n) { n = n.wrapping_add(1) | 0x8000_0000; }
    n
}

/// O nome do pacote de conquistas de um jogo.
fn pacote(id: &str) -> String { format!("m{id}") }
/// Onde o Matrix diz ao plugin o que já foi obtido.
pub fn obtidas(raiz: &Path, id: &str) -> PathBuf { pasta_do_jogo(raiz, id).join("obtidas.json") }

/// O que falta gravar para a Steam ficar com estes jogos. Sem jogos, desfaz tudo.
///
/// `desligar`: a opção está saindo, então até a lembrança do que a pessoa apagou vai embora.
pub fn planejar(l: &Lugar, prontos: &[Pronto], livro: &Livro, somas: &mut Somas, desligar: bool) -> Plano {
    let mut p = Plano::default();
    // Número do atalho → o jogo, e se o atalho é da pessoa. É do que os dados do plugin tratam.
    let mut na_steam: BTreeMap<u32, (&Pronto, bool)> = BTreeMap::new();
    let contas = crate::atalhos::contas(l.steam);
    for config in &contas {
        let nome = config.parent().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let antes = livro.contas.get(&nome).cloned().unwrap_or_default();
        match planejar_conta(l, config, &nome, prontos, &antes, livro.em_andamento, somas, desligar, &mut p, &mut na_steam) {
            Ok(c) => { p.livro.contas.insert(nome, c); }
            Err(e) => { p.problemas.push(e); p.livro.contas.insert(nome, antes); }
        }
    }
    // Uma conta que não está mais no disco continua no livro: ela pode voltar.
    for (nome, c) in &livro.contas { if !p.livro.contas.contains_key(nome) && !desligar { p.livro.contas.insert(nome.clone(), c.clone()); } }
    p.livro.contas.retain(|_, c| *c != Conta::default());
    planejar_plugin(l, &na_steam, livro, somas, desligar, &mut p);
    p
}

/* ------------------------------ a conta ------------------------------ */

#[allow(clippy::too_many_arguments)]
fn planejar_conta<'p>(
    l: &Lugar, config: &Path, nome: &str, prontos: &'p [Pronto], antes: &Conta, no_meio: bool, somas: &mut Somas,
    desligar: bool, p: &mut Plano, na_steam: &mut BTreeMap<u32, (&'p Pronto, bool)>,
) -> Result<Conta, String> {
    let arquivo = config.join("shortcuts.vdf");
    let bytes = match std::fs::read(&arquivo) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("não consegui ler os atalhos da Steam ({e})")),
    };
    let mut raiz = if bytes.is_empty() { Vec::new() } else {
        /* SÓ SE A VOLTA FOR IDÊNTICA: um arquivo que não se sabe regravar byte a byte pode ter
         * algo que este leitor não conhece, e gravar por cima o perderia. */
        crate::atalhos::ler_vdf(&bytes).filter(|r| crate::atalhos::gravar_vdf(r) == bytes)
            .ok_or("o arquivo de atalhos da Steam tem um formato desconhecido, e o Matrix não mexeu nele")?
    };
    if !raiz.iter().any(|(k, v)| k.eq_ignore_ascii_case("shortcuts") && matches!(v, Valor::Mapa(_))) {
        if !bytes.is_empty() && !raiz.is_empty() { return Err("o arquivo de atalhos da Steam tem um formato desconhecido, e o Matrix não mexeu nele".into()); }
        raiz.push(("shortcuts".into(), Valor::Mapa(Vec::new())));
    }
    let Some((_, Valor::Mapa(lista))) = raiz.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("shortcuts")) else { return Ok(Conta::default()) };
    let grid = config.join("grid");
    let mut conta = Conta { guardadas: antes.guardadas.clone(), ..Default::default() };
    let mut mudou = false;
    let mut tirados = false;
    let mut usados: HashSet<u32> = lista.iter().filter_map(|(_, v)| match v { Valor::Mapa(e) => Some(inteiro(e, "appid")), _ => None }).collect();
    usados.extend(antes.atalhos.values().map(|a| a.appid));
    let achar = |lista: &[(String, Valor)], f: &dyn Fn(&[(String, Valor)]) -> bool| lista.iter().position(|(_, v)| matches!(v, Valor::Mapa(e) if f(e)));
    let arquivos: HashMap<String, SystemTime> = std::fs::read_dir(&grid).into_iter().flatten().flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.modified().ok()?))).collect();

    /* OS QUE SAEM PRIMEIRO, para um jogo que mudou de lugar no disco achar o atalho livre. */
    let ficam: HashSet<&str> = prontos.iter().map(|x| x.jogo.id.as_str()).collect();
    for (id, a) in antes.atalhos.iter().filter(|(id, _)| !ficam.contains(id.as_str())) {
        if a.dispensado {
            if !desligar { conta.atalhos.insert(id.clone(), a.clone()); }
            continue;
        }
        if a.da_pessoa { continue; }
        let Some(i) = achar(lista, &|e| inteiro(e, "appid") == a.appid) else { continue };
        p.mudaram.insert(id.clone());
        match &a.antes {
            Some(original) => {
                let Valor::Mapa(e) = &mut lista[i].1 else { continue };
                for (c, valor) in original {
                    let nosso = a.campos.get(c).is_some_and(|v| v.iter().any(|v| v == texto(e, c)));
                    if nosso && texto(e, c) != valor { por(e, c, Valor::Texto(valor.clone())); mudou = true; }
                }
            }
            None => { lista.remove(i); tirados = true; mudou = true; }
        }
    }

    for x in prontos {
        let id = &x.jogo.id;
        let opcoes = opcoes(id);
        let exe_do_jogo = x.jogo.exe().map(|e| e.display().to_string().to_lowercase());
        let mut a = antes.atalhos.get(id).cloned().unwrap_or_default();
        let conhecido = a.appid != 0;
        let mut posicao = if conhecido { achar(lista, &|e| inteiro(e, "appid") == a.appid) } else { None };
        if conhecido && posicao.is_none() && !(no_meio && !a.dispensado && !a.da_pessoa) { a.dispensado = true; }
        // Restaurado pela pessoa: volta a valer.
        if a.dispensado && posicao.is_some() { a.dispensado = false; }
        if a.dispensado {
            p.dispensados.insert(id.clone());
            conta.atalhos.insert(id.clone(), a);
            continue;
        }
        if !conhecido {
            // O livro se perdeu, mas o atalho é nosso: o número do jogo está nele.
            posicao = achar(lista, &|e| texto(e, "LaunchOptions") == opcoes && texto(e, "Exe").to_lowercase().contains("vitrine_shell"));
            if let Some(i) = posicao {
                if let Valor::Mapa(e) = &lista[i].1 {
                    a.campos = CAMPOS.iter().map(|c| (c.to_string(), vec![texto(e, c).to_string()])).collect();
                    a.appid = inteiro(e, "appid");
                }
            } else if let Some(i) = exe_do_jogo.as_ref().and_then(|exe| achar(lista, &|e| texto(e, "Exe").trim_matches('"').to_lowercase() == *exe)) {
                let Valor::Mapa(e) = &lista[i].1 else { continue };
                a.appid = inteiro(e, "appid");
                if a.appid & 0x8000_0000 == 0 { continue; }
                posicao = Some(i);
                if do_matrix_antigo(e) {
                    let original: BTreeMap<String, String> = CAMPOS.iter().map(|c| (c.to_string(), texto(e, c).to_string())).collect();
                    a.campos = original.iter().map(|(k, v)| (k.clone(), vec![v.clone()])).collect();
                    a.antes = Some(original);
                } else {
                    a.da_pessoa = true;
                }
            }
        }
        // Sem o atalho antigo não há o que abrir: um novo passaria pela biblioteca, e ele não está nela.
        if x.jogo.so_ficha && posicao.is_none() { continue; }
        if a.appid == 0 { a.appid = numero_novo(id, &usados); }
        usados.insert(a.appid);
        // Dois jogos do Matrix no mesmo atalho não existem; se acontecer, vale o primeiro.
        if na_steam.get(&a.appid).is_some_and(|(outro, _)| outro.jogo.id != *id) { continue; }

        /* ------------ as artes ------------ */
        let antigas = if a.antes.is_some() && !antes.atalhos.contains_key(id) { do_mesmo_lote(&arquivos, a.appid) } else { HashSet::new() };
        let icone = planejar_artes(l, &grid, nome, x, &a, antes, no_meio, &antigas, &arquivos, somas, &mut conta, p);

        /* ------------ o atalho ------------ */
        if !a.da_pessoa {
            let novo: BTreeMap<&str, String> = [
                ("AppName", x.ficha.ficha.nome.clone()),
                ("Exe", format!("\"{}\"", l.shell.display())),
                ("StartDir", l.shell.parent().map(|d| format!("\"{}\\\"", d.display())).unwrap_or_default()),
                ("icon", icone.unwrap_or_default()),
                ("LaunchOptions", opcoes),
            ].into();
            let mut novo = novo;
            if x.jogo.so_ficha {
                // O que abre o jogo volta a ser (ou continua sendo) o de antes.
                for c in ["Exe", "StartDir", "LaunchOptions"] {
                    let atual = posicao.and_then(|i| match &lista[i].1 { Valor::Mapa(e) => Some(texto(e, c)), _ => None });
                    let era = a.antes.as_ref().and_then(|m| m.get(c)).map(String::as_str).or(atual).unwrap_or_default().to_string();
                    novo.insert(c, era);
                }
            }
            let ultimo = x.jogo.ultimo.min(u32::MAX as u64) as u32;
            let i = posicao.unwrap_or_else(|| {
                let proximo = lista.iter().filter_map(|(k, _)| k.parse::<usize>().ok()).max().map_or(0, |n| n + 1);
                lista.push((proximo.to_string(), Valor::Mapa(entrada_nova(a.appid))));
                a.campos = CAMPOS.iter().map(|c| (c.to_string(), vec![String::new()])).collect();
                mudou = true;
                p.mudaram.insert(id.clone());
                lista.len() - 1
            });
            let Valor::Mapa(e) = &mut lista[i].1 else { continue };
            for c in CAMPOS {
                let valor = &novo[c];
                let nosso = a.campos.get(c).is_none_or(|v| v.iter().any(|v| v == texto(e, c)));
                if !nosso { continue; }
                if texto(e, c) != valor { por(e, c, Valor::Texto(valor.clone())); mudou = true; p.mudaram.insert(id.clone()); }
                a.campos.insert(c.into(), vec![valor.clone()]);
            }
            if inteiro(e, "LastPlayTime") < ultimo { por(e, "LastPlayTime", Valor::Int(ultimo)); mudou = true; }
        }
        na_steam.insert(a.appid, (x, a.da_pessoa));
        p.levados.insert(id.clone());
        conta.atalhos.insert(id.clone(), a);
    }

    /* ------------ as artes de quem saiu ------------ */
    for (arte, somas_nossas) in &antes.grid {
        if conta.grid.contains_key(arte) { continue; }
        let caminho = grid.join(arte);
        if somas.de(&caminho).is_some_and(|s| somas_nossas.contains(&s)) { p.apagar.push(caminho); }
    }
    let vivos: HashSet<u32> = conta.atalhos.values().filter(|a| !a.dispensado).map(|a| a.appid).collect();
    for arte in antes.guardadas.iter().filter(|g| numero_da_arte(g).is_none_or(|n| !vivos.contains(&n))) {
        conta.guardadas.remove(arte);
        let (copia, lugar) = (original(l.raiz, nome, arte), grid.join(arte));
        // Só volta se a vaga ficou livre: uma arte que a pessoa pôs depois ganha.
        let vaga = |f: &str| f.rsplit_once('.').map(|(v, e)| (v.to_string(), e == "json"));
        let ocupada = arquivos.keys().any(|f| vaga(f) == vaga(arte) && !p.apagar.contains(&grid.join(f)));
        if copia.is_file() && !ocupada {
            p.apagar.retain(|a| *a != lugar);
            p.gravar.push((lugar, De::Arquivo(copia)));
        }
    }

    if mudou {
        if tirados { for (n, (k, _)) in lista.iter_mut().enumerate() { *k = n.to_string(); } }
        p.gravar.push((arquivo, De::Bytes(crate::atalhos::gravar_vdf(&raiz))));
    }
    Ok(conta)
}

fn original(raiz: &Path, conta: &str, arte: &str) -> PathBuf { raiz.join("cartuchos").join("originais").join(conta).join(arte) }

fn numero_da_arte(arquivo: &str) -> Option<u32> { arquivo.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok() }

fn entrada_nova(appid: u32) -> Vec<(String, Valor)> {
    let t = || Valor::Texto(String::new());
    [
        ("appid", Valor::Int(appid)), ("AppName", t()), ("Exe", t()), ("StartDir", t()), ("icon", t()), ("ShortcutPath", t()), ("LaunchOptions", t()),
        ("IsHidden", Valor::Int(0)), ("AllowDesktopConfig", Valor::Int(1)), ("AllowOverlay", Valor::Int(1)), ("OpenVR", Valor::Int(0)),
        ("Devkit", Valor::Int(0)), ("DevkitGameID", t()), ("DevkitOverrideAppID", Valor::Int(0)), ("LastPlayTime", Valor::Int(0)),
        ("FlatpakAppID", t()), ("tags", Valor::Mapa(Vec::new())),
    ].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// As artes de um atalho antigo do Matrix que o próprio Matrix gravou: ele grava todas as de um
/// jogo de uma vez, então são as que têm a mesma hora (dois minutos) que a maioria. Uma que a
/// pessoa trocou tem outra hora e fica de fora.
fn do_mesmo_lote(arquivos: &HashMap<String, SystemTime>, appid: u32) -> HashSet<String> {
    let deste: Vec<(&String, SystemTime)> = arquivos.iter().filter(|(n, _)| numero_da_arte(n) == Some(appid)).map(|(n, t)| (n, *t)).collect();
    let perto = |a: SystemTime, b: SystemTime| a.duration_since(b).or_else(|_| b.duration_since(a)).is_ok_and(|d| d.as_secs() <= 120);
    let lote = deste.iter().map(|(_, t)| deste.iter().filter(|(_, o)| perto(*t, *o)).map(|(n, _)| (*n).clone()).collect::<HashSet<String>>())
        .max_by_key(|l| l.len()).unwrap_or_default();
    if lote.len() >= 3 && lote.len() * 2 > deste.len() { lote } else { HashSet::new() }
}

/// As artes de um atalho na pasta `grid`. Devolve o caminho do ícone.
#[allow(clippy::too_many_arguments)]
fn planejar_artes(
    l: &Lugar, grid: &Path, nome: &str, x: &Pronto, a: &Atalho, antes: &Conta, no_meio: bool, antigas: &HashSet<String>,
    arquivos: &HashMap<String, SystemTime>, somas: &mut Somas, conta: &mut Conta, p: &mut Plano,
) -> Option<String> {
    let pasta = pasta_do_jogo(l.raiz, &x.jogo.id);
    let mut icone = None;
    for (vaga, sufixo) in [("em_pe", "p"), ("deitada", ""), ("fundo", "_hero"), ("logo", "_logo"), ("icone", "_icon"), ("posicao", "")] {
        let base = format!("{}{sufixo}", a.appid);
        let e_posicao = vaga == "posicao";
        let nomes: Vec<String> = if e_posicao { vec![format!("{base}.json")] } else { EXTENSOES.iter().map(|e| format!("{base}.{e}")).collect() };
        let ja: Vec<&String> = nomes.iter().filter(|n| arquivos.contains_key(*n)).collect();
        let nosso = |n: &String, somas: &mut Somas| {
            antigas.contains(n) || somas.de(&grid.join(n)).is_some_and(|s| antes.grid.get(n).is_some_and(|v| v.contains(&s)))
                || (e_posicao && std::fs::read(grid.join(n)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| contem(&v, &posicao_padrao())))
        };
        let gravadas: Vec<&String> = nomes.iter().filter(|n| antes.grid.contains_key(*n)).collect();
        let novo: Option<(String, De, String)> = if e_posicao {
            // O logo de um atalho fica em branco enquanto este arquivo não existe.
            x.ficha.artes.contains_key("logo").then(|| {
                let b = serde_json::to_vec_pretty(&json_da_posicao(&x.ficha.posicao)).unwrap_or_default();
                let s = soma(&b);
                (nomes[0].clone(), De::Bytes(b), s)
            })
        } else {
            x.ficha.artes.get(vaga).and_then(|arq| {
                let de = pasta.join(arq);
                let s = somas.de(&de)?;
                Some((format!("{base}.{}", arq.rsplit('.').next().unwrap_or("png")), De::Arquivo(de), s))
            })
        };
        let vazia = ja.is_empty();
        let (minhas, de_outro): (Vec<&String>, Vec<&String>) = ja.into_iter().partition(|n| nosso(n, somas));
        /* A PESSOA ESCOLHEU ESTA ARTE NO MATRIX depois de já haver uma na Steam: a escolha vale, e
         * a que estava lá volta ao desfazer. Se ela trocou NA STEAM depois disso, fica a da Steam. */
        let nova = novo.as_ref().is_some_and(|(_, _, s)| !gravadas.iter().any(|n| antes.grid[*n].contains(s)));
        let escolheu = nova && x.escolhidas.contains(vaga) && !a.da_pessoa;
        let ocupada = !de_outro.is_empty() && !escolheu;
        // Apagada na Steam: a vaga fica vazia, como a pessoa deixou.
        let tirada = vazia && !gravadas.is_empty() && !no_meio && !escolheu;
        let icone_de = |n: &str| Some(grid.join(n).display().to_string());
        if ocupada || tirada {
            for n in gravadas { conta.grid.insert(n.clone(), antes.grid[n].clone()); }
            if vaga == "icone" { icone = de_outro.first().and_then(|n| icone_de(n)); }
            continue;
        }
        let Some((arq, de, s)) = novo else {
            /* O NATIVO NÃO TEM LOGO, e a Steam escreve o nome dele: o logo que o Matrix pôs antes
             * sai (guardado, para voltar ao desfazer). */
            if vaga == "logo" && x.ficha.sem_logo {
                for n in &minhas {
                    if !antes.grid.contains_key(*n) { p.guardar.push((grid.join(n), original(l.raiz, nome, n))); conta.guardadas.insert((*n).clone()); }
                    p.apagar.push(grid.join(n));
                    p.mudaram.insert(x.jogo.id.clone());
                }
                continue;
            }
            /* SEM UMA NOVA, A QUE HÁ FICA (a loja pode não ter respondido hoje). */
            for n in &minhas { if let Some(s) = somas.de(&grid.join(n)) { if antes.grid.contains_key(*n) { conta.grid.insert((*n).clone(), vec![s]); } } }
            if vaga == "icone" { icone = minhas.first().and_then(|n| icone_de(n)); }
            continue;
        };
        if vaga == "icone" { icone = icone_de(&arq); }
        for n in minhas.iter().chain(&de_outro) {
            // O que não veio deste livro (arte antiga ou da pessoa) é guardado para voltar.
            if (de_outro.contains(n) || !antes.grid.contains_key(*n)) && somas.de(&grid.join(n)).as_ref() != Some(&s) {
                p.guardar.push((grid.join(n), original(l.raiz, nome, n)));
                conta.guardadas.insert((*n).clone());
            }
            if **n != arq { p.apagar.push(grid.join(n)); p.mudaram.insert(x.jogo.id.clone()); }
        }
        if somas.de(&grid.join(&arq)).as_ref() != Some(&s) { p.gravar.push((grid.join(&arq), de)); p.mudaram.insert(x.jogo.id.clone()); }
        else if !antes.grid.contains_key(&arq) {
            // Já era igual e não foi este livro que pôs: ao desfazer, continua lá.
            continue;
        }
        conta.grid.insert(arq, vec![s]);
    }
    icone
}

/* ------------------------------ os dados do plugin ------------------------------ */

/// `atual` tem tudo o que há em `parte`? Lista vazia e mapa vazio são iguais (o Lua não os
/// distingue), e número inteiro é igual ao mesmo com vírgula.
fn contem(atual: &Value, parte: &Value) -> bool {
    let vazio = |v: &Value| v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(Map::is_empty);
    match (atual, parte) {
        (Value::Object(a), Value::Object(b)) => b.iter().all(|(k, v)| match a.get(k) { Some(x) => contem(x, v), None => v.is_null() }),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| contem(x, y)),
        (Value::Number(a), Value::Number(b)) => a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| (x - y).abs() < 1e-4),
        _ => atual == parte || (vazio(atual) && vazio(parte)),
    }
}

#[derive(Debug, PartialEq)]
enum Fusao { Fica, Grava(Value), Apaga }

/// O registro de um jogo num arquivo do plugin: o que está lá, o que gravamos da última vez e o
/// que deveria estar. O que alguém mudou depois de nós fica como está.
fn fundir(atual: Option<&Value>, antes: &[Value], novo: Option<&Value>) -> Fusao {
    let Some(atual) = atual else { return novo.map_or(Fusao::Fica, |n| Fusao::Grava(n.clone())) };
    if !antes.iter().any(|a| contem(atual, a)) { return Fusao::Fica; }
    let Some(novo) = novo else { return Fusao::Apaga };
    let mut saida = atual.clone();
    if let (Some(s), Some(n)) = (saida.as_object_mut(), novo.as_object()) {
        // O que o plugin acrescentou fica; o que era nosso e não vale mais sai.
        s.retain(|k, _| n.contains_key(k) || !antes.iter().any(|a| a.get(k).is_some()));
        for (k, v) in n { if s.get(k).is_none_or(|x| !contem(x, v) || !contem(v, x)) { s.insert(k.clone(), v.clone()); } }
    } else {
        saida = novo.clone();
    }
    if saida == *atual { Fusao::Fica } else { Fusao::Grava(saida) }
}

/// Um arquivo do plugin aberto: o conteúdo inteiro e a tabela dos jogos dentro dele.
struct Tabela { nome: &'static str, chave: Option<&'static str>, inteiro: Value, havia: bool, mudou: bool }

impl Tabela {
    /// `None`: existe e não é o que se espera; não se mexe.
    fn abrir(dados: &Path, nome: &'static str, chave: Option<&'static str>, vazio: Value) -> Option<Self> {
        let lido = std::fs::read(dados.join(nome));
        let havia = lido.is_ok();
        let mut inteiro = match lido {
            Ok(b) if b.iter().any(|c| !c.is_ascii_whitespace()) => serde_json::from_slice(&b).ok()?,
            Ok(_) => vazio,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vazio,
            Err(_) => return None,
        };
        let lista_vazia = |v: &Value| v.as_array().is_some_and(Vec::is_empty) || v.is_null();
        if lista_vazia(&inteiro) { inteiro = json!({}); }
        if let Some(c) = chave { let m = inteiro.as_object_mut()?; if m.get(c).is_none_or(lista_vazia) { m.insert(c.into(), json!({})); } }
        let mut t = Self { nome, chave, inteiro, havia, mudou: false };
        t.jogos().map(|_| ())?;
        Some(t)
    }
    fn jogos(&mut self) -> Option<&mut Map<String, Value>> {
        match self.chave { Some(c) => self.inteiro.get_mut(c)?.as_object_mut(), None => self.inteiro.as_object_mut() }
    }
}

fn planejar_plugin(l: &Lugar, na_steam: &BTreeMap<u32, (&Pronto, bool)>, livro: &Livro, somas: &mut Somas, desligar: bool, p: &mut Plano) {
    let dados = plugin::pasta_dos_dados(l.steam);
    let instalado = plugin::pasta_do_plugin(l.steam).join("plugin.json").is_file();
    if !instalado && !desligar {
        // Sem o plugin não há quem leia: o que já foi gravado espera ele voltar.
        p.livro.plugin = livro.plugin.clone();
        p.livro.pacotes = livro.pacotes.clone();
        p.livro.criados = livro.criados.clone();
        return;
    }
    p.livro.criados = livro.criados.clone();
    let agora = crate::cartuchos_preparo::agora();
    let nenhum = BTreeMap::new();
    let nada: Vec<Value> = Vec::new();

    let ligacoes = Tabela::abrir(&dados, "steam_store.json", Some("mappings"), json!({ "version": 1, "mappings": {}, "suggestions": {}, "rejected": {}, "applied_artwork": {}, "applied_icon": {}, "negative": {} }));
    // A pessoa disse no plugin que não é este jogo: a ficha fica, sem a ligação.
    let recusados: HashSet<(String, u64)> = ligacoes.iter().flat_map(|t| t.inteiro["rejected"].as_object().into_iter().flatten())
        .flat_map(|(k, v)| v.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| (k.clone(), n))).collect();
    let ligado = |appid: u32, f: &Preparado| f.ficha.steam != 0 && (f.escolhido || !recusados.contains(&(appid.to_string(), f.ficha.steam as u64)));

    let escolhas = Tabela::abrir(&dados, "game_choices.json", None, json!({}));
    /* A PESSOA JÁ PASSOU POR ESTE JOGO NO PLUGIN (aprovou uma ficha ou mandou pular): a escolha é
     * dela, e só o que estiver vazio é preenchido. */
    let decididos: HashSet<u32> = na_steam.keys().copied().filter(|n| {
        let k = n.to_string();
        let nosso = livro.plugin.get("game_choices.json").is_some_and(|m| m.contains_key(&k));
        !nosso && escolhas.as_ref().is_some_and(|t| matches!(t.inteiro[&k]["kind"].as_str(), Some("validated" | "skipped")))
    }).collect();
    let na_steam: BTreeMap<u32, (&Pronto, bool)> = na_steam.iter().map(|(n, (x, dela))| (*n, (*x, *dela || decididos.contains(n)))).collect();
    let na_steam = &na_steam;

    type Montar<'m> = Box<dyn Fn(u32, &Pronto) -> Option<Value> + 'm>;
    let tabelas: Vec<(Option<Tabela>, &'static str, Montar)> = vec![
        (Tabela::abrir(&dados, "library_metadata.json", None, json!({})), "library_metadata.json", Box::new(|appid, x| {
            let f = &x.ficha;
            let mut ficha = f.ficha.clone();
            if !ligado(appid, f) { ficha.steam = 0; }
            /* COM CONQUISTAS A FICHA TAMBÉM FICA FIXA: ao abrir a página, o plugin troca a que não é
             * fixa pela que ele tira da loja, e essa vem sem a linha "Conquistas" que o nativo tem. */
            let fixa = f.fixa || ficha.steam == 0 || !f.conquistas.is_empty();
            Some(ficha::registro(&ficha, appid, fixa, !f.conquistas.is_empty()))
        })),
        (ligacoes, "steam_store.json", Box::new(|appid, x| ligado(appid, &x.ficha).then(|| json!({
            "steam_appid": x.ficha.ficha.steam, "name": x.ficha.ficha.nome, "source": if x.ficha.escolhido { "manual" } else { "search" }
        })))),
        (escolhas, "game_choices.json", Box::new(|appid, x| {
            let mut v = json!({ "kind": "validated" });
            if ligado(appid, &x.ficha) { v["steam_appid"] = x.ficha.ficha.steam.into(); }
            Some(v)
        })),
        (Tabela::abrir(&dados, "pack_choices.json", None, json!({})), "pack_choices.json", Box::new(|_, x| tem_pacote(l, x).then(|| pacote(&x.jogo.id).into()))),
    ];
    for (tabela, nome, montar) in tabelas {
        let antes = livro.plugin.get(nome).unwrap_or(&nenhum);
        let Some(mut t) = tabela else {
            if !antes.is_empty() || !na_steam.is_empty() { p.problemas.push(format!("o arquivo {nome} do plugin não pôde ser lido, e ficou como está")); }
            if !antes.is_empty() { p.livro.plugin.insert(nome.into(), antes.clone()); }
            continue;
        };
        let mut gravados: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut mudou = false;
        let mut mexidos = BTreeSet::new();
        let Some(jogos) = t.jogos() else { continue };
        for (appid, (x, da_pessoa)) in na_steam {
            let k = appid.to_string();
            let mut novo = montar(*appid, x);
            let nossos = antes.get(&k).unwrap_or(&nada);
            let atual = jogos.get(&k);
            // Uma ficha que já havia e que ninguém fixou é palpite automático do plugin: a nossa a troca.
            let palpite = nossos.is_empty() && !da_pessoa && atual.is_some_and(|a| match nome {
                "library_metadata.json" => a["custom_override"] != true && a["linked"] != true,
                "steam_store.json" => a["source"] != "manual",
                "game_choices.json" => true,
                _ => false,
            });
            let igual = novo.as_ref().zip(atual).is_some_and(|(n, a)| contem(a, n));
            let fusao = if palpite && !igual { novo.clone().map_or(Fusao::Fica, Fusao::Grava) } else { fundir(atual, nossos, novo.as_ref()) };
            let seu = !nossos.is_empty() || palpite || atual.is_none();
            match fusao {
                Fusao::Fica => {}
                Fusao::Grava(mut v) => {
                    // A hora só entra na criação: mudá-la sempre faria um plano novo a cada volta.
                    if nome != "library_metadata.json" && v.is_object() && v.get("at").is_none() { v["at"] = agora.into(); }
                    jogos.insert(k.clone(), v);
                    mudou = true;
                    mexidos.insert(x.jogo.id.clone());
                }
                Fusao::Apaga => { jogos.remove(&k); mudou = true; mexidos.insert(x.jogo.id.clone()); }
            }
            if let (Some(n), true) = (novo.take(), seu) { gravados.insert(k, vec![n]); }
        }
        for (k, nossos) in antes.iter().filter(|(k, _)| !k.parse::<u32>().is_ok_and(|n| na_steam.contains_key(&n))) {
            if fundir(jogos.get(k), nossos, None) == Fusao::Apaga { jogos.remove(k); mudou = true; }
        }
        t.mudou = mudou;
        p.mudaram.extend(mexidos);
        fechar_tabela(&dados, t, gravados, p);
    }
    planejar_tempo(&dados, na_steam, livro, p);
    planejar_pacotes(l, &dados, na_steam, livro, somas, p);
}

fn fechar_tabela(dados: &Path, mut t: Tabela, gravados: BTreeMap<String, Vec<Value>>, p: &mut Plano) {
    let caminho = dados.join(t.nome);
    let vazia = t.jogos().is_none_or(|j| j.is_empty());
    let so_ela = t.inteiro.as_object().is_some_and(|m| m.iter().all(|(k, v)| k == "version" || contem(v, &json!({})) && v.as_object().is_none_or(Map::is_empty)));
    if t.mudou {
        // O arquivo que nós criamos e ficou sem nada vai embora junto.
        if vazia && so_ela && p.livro.criados.contains(t.nome) { p.apagar.push(caminho); p.livro.criados.remove(t.nome); }
        else {
            if !t.havia { p.livro.criados.insert(t.nome.into()); }
            p.gravar.push((caminho, De::Bytes(serde_json::to_vec(&t.inteiro).unwrap_or_default())));
        }
    } else if !t.havia { p.livro.criados.remove(t.nome); }
    if !gravados.is_empty() { p.livro.plugin.insert(t.nome.into(), gravados); }
}

/// O tempo de jogo do Matrix. O plugin conta sozinho as sessões que a Steam abre, então o
/// Matrix só completa o que falta para o total bater. Tempo que a pessoa escreveu fica.
fn planejar_tempo(dados: &Path, na_steam: &BTreeMap<u32, (&Pronto, bool)>, livro: &Livro, p: &mut Plano) {
    let nome = "playtime.json";
    let nenhum = BTreeMap::new();
    let antes = livro.plugin.get(nome).unwrap_or(&nenhum);
    let Some(mut t) = Tabela::abrir(dados, nome, Some("games"), json!({ "version": 1, "games": {} })) else {
        if !antes.is_empty() { p.livro.plugin.insert(nome.into(), antes.clone()); }
        return;
    };
    let mut gravados = BTreeMap::new();
    let mut mudou = false;
    let Some(jogos) = t.jogos() else { return };
    for (appid, (x, da_pessoa)) in na_steam {
        let k = appid.to_string();
        let atual = jogos.get(&k);
        let nosso = atual.is_some_and(|a| a["source"] == "matrix");
        if atual.is_some_and(|a| a["source"] == "manual") || (*da_pessoa && atual.is_some() && !nosso) { continue; }
        if x.jogo.minutos == 0 && x.jogo.ultimo == 0 && atual.is_none() { continue; }
        let era = if nosso { Value::Null } else { atual.map(|a| a["source"].clone()).unwrap_or_default() };
        let mut v = atual.filter(|a| a.is_object()).cloned().unwrap_or_else(|| json!({ "base": 0, "sessions": [], "last": 0 }));
        let sessoes: u64 = v["sessions"].as_array().into_iter().flatten()
            .filter_map(|s| Some((s[0].as_f64()?, s[1].as_f64()?))).map(|(a, b)| (b - a).max(0.0) as u64).sum();
        let base = (x.jogo.minutos as u64).saturating_sub(sessoes / 60);
        // Nunca para menos: o plugin pode ter visto um tempo que o Matrix não viu.
        let base = base.max(v["base"].as_f64().unwrap_or(0.0).max(0.0) as u64);
        let ultimo = x.jogo.ultimo.max(v["last"].as_f64().unwrap_or(0.0).max(0.0) as u64);
        v["base"] = base.into();
        v["last"] = ultimo.into();
        v["source"] = "matrix".into();
        if atual.is_none_or(|a| !contem(a, &v)) { jogos.insert(k.clone(), v); mudou = true; }
        // De quem era a contagem antes: ao desfazer, ela volta a ser do plugin.
        let de_antes = match antes.get(&k).and_then(|v| v.first()) { Some(a) => a["antes"].clone(), None => era };
        gravados.insert(k, vec![json!({ "source": "matrix", "antes": de_antes })]);
    }
    for (k, v) in antes.iter().filter(|(k, _)| !k.parse::<u32>().is_ok_and(|n| na_steam.contains_key(&n))) {
        if jogos.get(k).is_none_or(|a| a["source"] != "matrix") { continue; }
        match v.first().map(|a| &a["antes"]).filter(|a| a.is_string()) { Some(era) => { jogos[k]["source"] = era.clone(); } None => { jogos.remove(k); } }
        mudou = true;
    }
    t.mudou = mudou;
    fechar_tabela(dados, t, gravados, p);
}

/// O plugin troca `%isto%`, `{isto}` e `*` nos caminhos: com um desses na pasta, sem pacote.
fn tem_pacote(l: &Lugar, x: &Pronto) -> bool {
    !x.ficha.conquistas.is_empty() && !obtidas(l.raiz, &x.jogo.id).to_string_lossy().contains(['{', '}', '%', '*', '~'])
}

/// As conquistas de cada jogo, como um pacote do plugin (o caminho que ele oferece para jogos
/// que não conhece), com os ícones.
fn planejar_pacotes(l: &Lugar, dados: &Path, na_steam: &BTreeMap<u32, (&Pronto, bool)>, livro: &Livro, somas: &mut Somas, p: &mut Plano) {
    let packs = dados.join("packs");
    let mut novos: BTreeMap<String, (De, String, &str)> = BTreeMap::new();
    let mut revisoes = BTreeMap::new();
    for (x, _) in na_steam.values().filter(|(x, _)| tem_pacote(l, x)) {
        let nome = pacote(&x.jogo.id);
        let lista: Vec<Value> = x.ficha.conquistas.iter().map(|c| {
            let mut v = json!({ "id": c.id, "name": c.nome, "description": c.descricao, "hidden": c.secreta });
            if let Some(r) = c.raridade { v["rarity"] = json!((r as f64 * 10.0).round() / 10.0); }
            v
        }).collect();
        let icones = pasta_do_jogo(l.raiz, &x.jogo.id).join("conquistas");
        let mut resumo = String::new();
        for (n, c) in x.ficha.conquistas.iter().enumerate() {
            let de = icones.join(format!("{}.png", c.id));
            if let Some(s) = somas.de(&de) {
                resumo.push_str(&format!("{n}{s}"));
                novos.insert(format!("{nome}/{n}.png"), (De::Arquivo(de), s, &x.jogo.id));
            }
        }
        /* O `exe` É UM NOME QUE NÃO EXISTE: o plugin casaria o pacote com todo atalho que abre
         * o programa citado, e os nossos abrem todos o mesmo. Quem liga é `pack_choices.json`. A SOMA DOS ÍCONES VAI NELE: o
         * plugin só relê o pacote quando o texto muda (um ícone que chegou depois nunca aparecia), e
         * recusa o pacote inteiro se vir um campo que não conhece. */
        let b = serde_json::to_vec(&json!({
            "id": nome, "exe": [format!("{nome}-{}.exe", soma(resumo.as_bytes()))],
            "files": [obtidas(l.raiz, &x.jogo.id).to_string_lossy().replace('\\', "/")],
            "achievements": lista,
        })).unwrap_or_default();
        let s = soma(&b);
        revisoes.insert(format!("pack_{nome}"), revisao(&b));
        novos.insert(format!("{nome}.json"), (De::Bytes(b), s, &x.jogo.id));
    }
    esquecer_listas_velhas(dados, &revisoes, livro, p);
    let nada: Vec<String> = Vec::new();
    for (rel, (de, s, id)) in novos {
        let lugar = packs.join(&rel);
        let nossas = livro.pacotes.get(&rel).unwrap_or(&nada);
        match somas.de(&lugar) {
            Some(atual) if atual == s => {}
            // A pessoa mexeu neste arquivo: é dela.
            Some(atual) if !nossas.contains(&atual) => { if !nossas.is_empty() { p.livro.pacotes.insert(rel, nossas.clone()); } continue; }
            _ => { p.gravar.push((lugar, de)); p.mudaram.insert(id.to_string()); }
        }
        p.livro.pacotes.insert(rel, vec![s]);
    }
    for (rel, nossas) in &livro.pacotes {
        if p.livro.pacotes.contains_key(rel) { continue; }
        let lugar = packs.join(rel);
        if somas.de(&lugar).is_some_and(|s| nossas.contains(&s)) { p.apagar.push(lugar); }
    }
}

/// A conta com que o plugin reconhece a versão de um pacote (djb2 do texto).
fn revisao(texto: &[u8]) -> String {
    format!("{:08x}", texto.iter().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(*b as u32)))
}

/// O plugin guarda a lista montada de cada pacote e a serve por um dia sem olhar o pacote de novo:
/// uma imagem que chegou depois demorava até lá para aparecer. A lista montada de um pacote NOSSO
/// que mudou, ou que saiu, é esquecida, e ele a monta outra vez ao abrir a Steam. Para isso a
/// ligação do jogo com a lista sai junto (com ela, ele acha que não há o que fazer, e a página fica
/// sem conquistas); o que já foi obtido, com a data em que ele viu, fica.
fn esquecer_listas_velhas(dados: &Path, revisoes: &BTreeMap<String, String>, livro: &Livro, p: &mut Plano) {
    let sairam: HashSet<String> = livro.pacotes.keys().filter_map(|r| r.strip_suffix(".json")).map(|n| format!("pack_{n}"))
        .filter(|n| !revisoes.contains_key(n)).collect();
    let Some(mut t) = Tabela::abrir(dados, "achievements.json", Some("schemas"), json!({ "version": 1, "schemas": {}, "shortcuts": {} })) else { return };
    if !t.havia { return; }
    let Some(listas) = t.jogos() else { return };
    let antes = listas.len();
    listas.retain(|k, v| !sairam.contains(k) && revisoes.get(k).is_none_or(|r| v["pack_rev"] == *r));
    let mut mudou = listas.len() != antes;
    let tem: HashSet<String> = listas.keys().cloned().collect();
    if let Some(m) = t.inteiro.get_mut("shortcuts").and_then(Value::as_object_mut) {
        let antes = m.len();
        let nossa = |v: &Value| v["schema_appid"].as_str().filter(|_| v["source"] == "pack").map(str::to_string);
        m.retain(|_, v| match nossa(v) {
            Some(s) if sairam.contains(&s) => false,
            Some(s) if revisoes.contains_key(&s) && !tem.contains(&s) => {
                if let Some(o) = v.as_object_mut() { o.remove("source"); o.remove("schema_appid"); }
                mudou = true;
                v["unlocks"].as_object().is_some_and(|u| !u.is_empty())
            }
            _ => true,
        });
        mudou |= m.len() != antes;
    }
    if mudou { p.gravar.push((dados.join(t.nome), De::Bytes(serde_json::to_vec(&t.inteiro).unwrap_or_default()))); }
}

/// O que já foi obtido, no arquivo que o plugin lê: pode mudar com a Steam aberta. Devolve se
/// mudou.
pub fn gravar_obtidas(raiz: &Path, x: &Pronto) -> bool {
    if x.ficha.conquistas.is_empty() { return false; }
    let mapa: Map<String, Value> = x.ficha.conquistas.iter()
        .filter_map(|c| Some((c.id.clone(), match c.obtida? { 0 => true.into(), t => t.into() }))).collect();
    let b = serde_json::to_vec(&json!({ "achievements": mapa })).unwrap_or_default();
    let p = obtidas(raiz, &x.jogo.id);
    if std::fs::read(&p).is_ok_and(|a| a == b) { return false; }
    trocar(&p, &De::Bytes(b)).is_ok()
}

/* ------------------------------ gravar ------------------------------ */

/// Troca o arquivo de uma vez só: ou o antigo, ou o novo inteiro.
fn trocar(lugar: &Path, de: &De) -> std::io::Result<()> {
    if let Some(d) = lugar.parent() { std::fs::create_dir_all(d)?; }
    let mut nome = lugar.file_name().unwrap_or_default().to_os_string();
    nome.push(".matrix-novo");
    let temp = lugar.with_file_name(nome);
    let r = (|| {
        use std::io::Write;
        let mut f = std::fs::File::create(&temp)?;
        match de { De::Bytes(b) => f.write_all(b)?, De::Arquivo(a) => { std::io::copy(&mut std::fs::File::open(a)?, &mut f)?; } }
        f.sync_all()?;
        drop(f);
        std::fs::rename(&temp, lugar)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&temp); }
    r
}

const COPIAS: usize = 10;

/// Grava o plano. A STEAM TEM DE ESTAR FECHADA: quem chama garante.
pub fn executar(raiz: &Path, plano: &Plano, antigo: &Livro) -> Result<(), String> {
    let livro = raiz.join("cartuchos.json");
    let em = |p: &Path| { let p = p.to_path_buf(); move |e: std::io::Error| format!("{}: {e}", p.display()) };
    let guardar_livro = |l: &Livro| trocar(&livro, &De::Bytes(serde_json::to_vec_pretty(l).unwrap_or_default())).map_err(em(&livro));

    /* AS CÓPIAS ANTES DE TUDO, e sem elas nada é gravado: os arquivos que têm coisa da pessoa
     * (os atalhos e os dados do plugin). As artes são refeitas quando preciso, e as que não
     * eram nossas têm a cópia delas em `originais`. */
    let copiar: Vec<&Path> = plano.gravar.iter().map(|(p, _)| p.as_path()).chain(plano.apagar.iter().map(PathBuf::as_path))
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "vdf" || e == "json") 
            && !p.ancestors().skip(1).take(2).any(|d| d.file_name().is_some_and(|n| n == "packs" || n == "grid"))).collect();
    if !copiar.is_empty() {
        let copias = raiz.join("cartuchos").join("copias");
        let mut pasta = copias.join(crate::cartuchos_preparo::agora().to_string());
        while pasta.exists() { pasta.as_mut_os_string().push("b"); }
        std::fs::create_dir_all(&pasta).map_err(em(&pasta))?;
        let mut lista = String::new();
        for (n, p) in copiar.iter().enumerate() {
            let nome = format!("{n}-{}", p.file_name().unwrap_or_default().to_string_lossy());
            std::fs::copy(p, pasta.join(&nome)).map_err(em(p))?;
            lista.push_str(&format!("{nome}\t{}\r\n", p.display()));
        }
        std::fs::write(pasta.join("de-onde-vieram.txt"), lista).map_err(em(&pasta))?;
        let mut velhas: Vec<PathBuf> = std::fs::read_dir(&copias).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        velhas.sort();
        for v in velhas.iter().take(velhas.len().saturating_sub(COPIAS)) { let _ = std::fs::remove_dir_all(v); }
    }
    for (de, para) in &plano.guardar { trocar(para, &De::Arquivo(de.clone())).map_err(em(de))?; }

    guardar_livro(&Livro::junto(antigo, &plano.livro))?;
    // Os atalhos por último: quando eles aparecem na Steam, a ficha e as artes já estão lá.
    let (atalhos, resto): (Vec<_>, Vec<_>) = plano.gravar.iter().partition(|(p, _)| p.extension().is_some_and(|e| e == "vdf"));
    for (p, de) in resto.into_iter().chain(atalhos) { trocar(p, de).map_err(em(p))?; }
    for p in &plano.apagar {
        match std::fs::remove_file(p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(em(p)(e)), _ => {} }
        // A pasta de um pacote que ficou vazia (nunca a `packs` nem a `grid`).
        if let Some(d) = p.parent().filter(|d| d.parent().and_then(Path::file_name).is_some_and(|n| n == "packs")) { let _ = std::fs::remove_dir(d); }
    }
    guardar_livro(&plano.livro)
}

#[cfg(test)]
#[path = "cartuchos_plano_testes.rs"]
mod testes;
