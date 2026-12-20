//! O instalador com opções dos mods (FOMOD): o `fomod/ModuleConfig.xml` que o autor põe
//! no pacote dizendo quais arquivos vão sempre, quais dependem do que a pessoa escolher
//! e em que pasta cada um cai. Aqui só a leitura e a conta; quem pergunta é a tela
//! (`mods_screen.rs`) e quem copia é o `nexus.rs`.
//!
//! O FORMATO, em uma frase: passos, cada passo com grupos, cada grupo com opções; uma
//! opção traz arquivos e acende "flags"; passos e instalações condicionais olham as
//! flags (e se um arquivo já existe no jogo) para decidir se valem.

use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Arquivo {
    pub origem: String,
    /// `None`: o mesmo caminho da origem.
    pub destino: Option<String>,
    pub pasta: bool,
    pub prioridade: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    Sempre,
    Flag(String, String),
    /// (arquivo, estado): "Active", "Inactive" ou "Missing".
    Arquivo(String, String),
    Todos(Vec<Cond>),
    Algum(Vec<Cond>),
}

impl Cond {
    pub fn vale(&self, flags: &HashMap<String, String>, existe: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Cond::Sempre => true,
            Cond::Flag(nome, valor) => flags.get(nome).map(String::as_str).unwrap_or("") == valor,
            Cond::Arquivo(arquivo, estado) => {
                let ha = existe(arquivo);
                if estado.eq_ignore_ascii_case("Missing") { !ha } else if estado.eq_ignore_ascii_case("Inactive") { ha } else { ha }
            }
            Cond::Todos(l) => l.iter().all(|c| c.vale(flags, existe)),
            Cond::Algum(l) => l.is_empty() || l.iter().any(|c| c.vale(flags, existe)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    ExatamenteUm,
    NoMaximoUm,
    PeloMenosUm,
    Qualquer,
    Todos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Padrao {
    Obrigatoria,
    Recomendada,
    Opcional,
    Indisponivel,
}

fn padrao(nome: &str) -> Padrao {
    match nome {
        "Required" => Padrao::Obrigatoria,
        "Recommended" => Padrao::Recomendada,
        "NotUsable" => Padrao::Indisponivel,
        _ => Padrao::Opcional,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opcao {
    pub nome: String,
    pub descricao: String,
    pub arquivos: Vec<Arquivo>,
    pub flags: Vec<(String, String)>,
    pub padrao: Padrao,
    /// O tipo que depende das flags: o primeiro padrão que vale ganha do `padrao`.
    pub padroes: Vec<(Cond, Padrao)>,
}

impl Opcao {
    pub fn tipo(&self, flags: &HashMap<String, String>, existe: &dyn Fn(&str) -> bool) -> Padrao {
        self.padroes.iter().find(|(c, _)| c.vale(flags, existe)).map(|(_, p)| *p).unwrap_or(self.padrao)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grupo {
    pub nome: String,
    pub tipo: Tipo,
    pub opcoes: Vec<Opcao>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Passo {
    pub nome: String,
    pub visivel: Cond,
    pub grupos: Vec<Grupo>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub nome: String,
    pub obrigatorios: Vec<Arquivo>,
    pub passos: Vec<Passo>,
    pub condicionais: Vec<(Cond, Vec<Arquivo>)>,
}

/// O texto do XML: muitos vêm em UTF-16 (com a marca de ordem), o resto em UTF-8.
fn texto(bytes: &[u8]) -> String {
    let u16s = |le: bool| -> String {
        let v: Vec<u16> = bytes[2..].chunks_exact(2).map(|p| if le { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) }).collect();
        String::from_utf16_lossy(&v)
    };
    match bytes {
        [0xFF, 0xFE, ..] => u16s(true),
        [0xFE, 0xFF, ..] => u16s(false),
        [0xEF, 0xBB, 0xBF, resto @ ..] => String::from_utf8_lossy(resto).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn filhos<'a>(n: roxmltree::Node<'a, 'a>, nome: &'static str) -> impl Iterator<Item = roxmltree::Node<'a, 'a>> {
    n.children().filter(move |c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(nome))
}

fn filho<'a>(n: roxmltree::Node<'a, 'a>, nome: &'static str) -> Option<roxmltree::Node<'a, 'a>> {
    filhos(n, nome).next()
}

fn arquivos(n: Option<roxmltree::Node>) -> Vec<Arquivo> {
    let Some(n) = n else { return Vec::new() };
    n.children().filter(|c| c.is_element()).filter_map(|c| {
        let pasta = match c.tag_name().name().to_ascii_lowercase().as_str() { "file" => false, "folder" => true, _ => return None };
        Some(Arquivo {
            origem: c.attribute("source")?.replace('\\', "/").trim_matches('/').to_string(),
            destino: c.attribute("destination").map(|d| d.replace('\\', "/")),
            pasta,
            prioridade: c.attribute("priority").and_then(|p| p.trim().parse().ok()).unwrap_or(0),
        })
    }).collect()
}

/// As dependências de um nó `<dependencies operator="And|Or">` (ou de um `<visible>`).
fn cond(n: roxmltree::Node) -> Cond {
    let mut lista = Vec::new();
    for c in n.children().filter(|c| c.is_element()) {
        match c.tag_name().name().to_ascii_lowercase().as_str() {
            "flagdependency" => lista.push(Cond::Flag(c.attribute("flag").unwrap_or("").to_string(), c.attribute("value").unwrap_or("").to_string())),
            "filedependency" => lista.push(Cond::Arquivo(c.attribute("file").unwrap_or("").replace('\\', "/"), c.attribute("state").unwrap_or("Active").to_string())),
            "dependencies" => lista.push(cond(c)),
            // A versão do jogo e do extensor de scripts: não há como medir daqui; valem.
            _ => {}
        }
    }
    if n.attribute("operator").is_some_and(|o| o.eq_ignore_ascii_case("Or")) { Cond::Algum(lista) } else { Cond::Todos(lista) }
}

pub fn ler(bytes: &[u8]) -> Result<Config, String> {
    let xml = texto(bytes);
    // A declaração pode dizer "UTF-16" num texto que já foi convertido: sai.
    let corpo = match xml.find("?>") { Some(i) if xml.trim_start().starts_with("<?xml") => &xml[i + 2..], _ => xml.as_str() };
    let doc = roxmltree::Document::parse_with_options(corpo, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() })
        .map_err(|e| format!("O instalador do mod (FOMOD) está malformado: {e}"))?;
    let raiz = doc.root_element();
    let mut config = Config {
        nome: filho(raiz, "moduleName").and_then(|n| n.text()).unwrap_or("").trim().to_string(),
        obrigatorios: arquivos(filho(raiz, "requiredInstallFiles")),
        ..Default::default()
    };
    for passo in filho(raiz, "installSteps").into_iter().flat_map(|n| filhos(n, "installStep")) {
        let mut grupos = Vec::new();
        for grupo in filho(passo, "optionalFileGroups").into_iter().flat_map(|n| filhos(n, "group")) {
            let tipo = match grupo.attribute("type").unwrap_or("") {
                "SelectExactlyOne" => Tipo::ExatamenteUm,
                "SelectAtMostOne" => Tipo::NoMaximoUm,
                "SelectAtLeastOne" => Tipo::PeloMenosUm,
                "SelectAll" => Tipo::Todos,
                _ => Tipo::Qualquer,
            };
            let opcoes = filho(grupo, "plugins").into_iter().flat_map(|n| filhos(n, "plugin")).map(|p| {
                let descritor = filho(p, "typeDescriptor");
                let simples = descritor.and_then(|d| filho(d, "type")).and_then(|t| t.attribute("name"));
                let dependente = descritor.and_then(|d| filho(d, "dependencyType"));
                Opcao {
                    nome: p.attribute("name").unwrap_or("").trim().to_string(),
                    descricao: filho(p, "description").and_then(|d| d.text()).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "),
                    arquivos: arquivos(filho(p, "files")),
                    flags: filho(p, "conditionFlags").into_iter().flat_map(|n| filhos(n, "flag"))
                        .map(|f| (f.attribute("name").unwrap_or("").to_string(), f.text().unwrap_or("").trim().to_string())).collect(),
                    padrao: padrao(simples.or_else(|| dependente.and_then(|d| filho(d, "defaultType")).and_then(|t| t.attribute("name"))).unwrap_or("Optional")),
                    padroes: dependente.and_then(|d| filho(d, "patterns")).into_iter().flat_map(|n| filhos(n, "pattern")).filter_map(|pt| {
                        Some((cond(filho(pt, "dependencies")?), padrao(filho(pt, "type")?.attribute("name")?)))
                    }).collect(),
                }
            }).collect();
            grupos.push(Grupo { nome: grupo.attribute("name").unwrap_or("").trim().to_string(), tipo, opcoes });
        }
        config.passos.push(Passo {
            nome: passo.attribute("name").unwrap_or("").trim().to_string(),
            visivel: filho(passo, "visible").map(cond).unwrap_or(Cond::Sempre),
            grupos,
        });
    }
    for padrao in filho(raiz, "conditionalFileInstalls").and_then(|n| filho(n, "patterns")).into_iter().flat_map(|n| filhos(n, "pattern")) {
        let c = filho(padrao, "dependencies").map(cond).unwrap_or(Cond::Sempre);
        config.condicionais.push((c, arquivos(filho(padrao, "files"))));
    }
    Ok(config)
}

/// O que vem marcado num grupo, antes de a pessoa mexer: (marcada, travada) por opção.
pub fn marcas_padrao(g: &Grupo, flags: &HashMap<String, String>, existe: &dyn Fn(&str) -> bool) -> Vec<(bool, bool)> {
    let tipos: Vec<Padrao> = g.opcoes.iter().map(|o| o.tipo(flags, existe)).collect();
    let mut m: Vec<(bool, bool)> = tipos.iter().map(|t| match (g.tipo, t) {
        (Tipo::Todos, _) | (_, Padrao::Obrigatoria) => (true, true),
        (_, Padrao::Indisponivel) => (false, true),
        (_, Padrao::Recomendada) => (true, false),
        _ => (false, false),
    }).collect();
    let marcadas = m.iter().filter(|x| x.0).count();
    match g.tipo {
        Tipo::ExatamenteUm | Tipo::NoMaximoUm if marcadas > 1 => {
            // Só uma cabe: fica a primeira marcada.
            let mut vista = false;
            for x in m.iter_mut() {
                if x.0 && vista { x.0 = false; }
                vista |= x.0;
            }
        }
        Tipo::ExatamenteUm | Tipo::PeloMenosUm if marcadas == 0 => {
            if let Some(x) = m.iter_mut().find(|x| !x.1) { x.0 = true; }
        }
        _ => {}
    }
    m
}

impl Config {
    /// As flags acesas pelas escolhas feitas até aqui: (passo, marcas por grupo).
    pub fn flags(&self, escolhas: &[(usize, Vec<Vec<bool>>)]) -> HashMap<String, String> {
        let mut flags = HashMap::new();
        for (o, _) in self.escolhidas(escolhas) {
            for (nome, valor) in &o.flags {
                flags.insert(nome.clone(), valor.clone());
            }
        }
        flags
    }

    fn escolhidas<'a>(&'a self, escolhas: &'a [(usize, Vec<Vec<bool>>)]) -> impl Iterator<Item = (&'a Opcao, usize)> + 'a {
        escolhas.iter().flat_map(move |(p, marcas)| {
            self.passos.get(*p).into_iter().flat_map(move |passo| passo.grupos.iter().zip(marcas.iter()).flat_map(move |(g, m)| {
                g.opcoes.iter().zip(m.iter()).filter(|(_, marcada)| **marcada).map(move |(o, _)| (o, *p))
            }))
        })
    }

    /// Tudo o que vai ser instalado, na ordem em que deve ser posto (o de depois ganha).
    pub fn arquivos(&self, escolhas: &[(usize, Vec<Vec<bool>>)], existe: &dyn Fn(&str) -> bool) -> Vec<Arquivo> {
        let flags = self.flags(escolhas);
        let mut v: Vec<Arquivo> = self.obrigatorios.clone();
        v.extend(self.escolhidas(escolhas).flat_map(|(o, _)| o.arquivos.iter().cloned()));
        for (c, lista) in &self.condicionais {
            if c.vale(&flags, existe) {
                v.extend(lista.iter().cloned());
            }
        }
        v.sort_by_key(|a| a.prioridade);
        v
    }
}

/// O caminho como está no disco, sem diferenciar maiúsculas (o XML é escrito no Windows).
fn achar(raiz: &Path, caminho: &str) -> Option<std::path::PathBuf> {
    let mut atual = raiz.to_path_buf();
    for parte in caminho.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if parte == ".." {
            return None;
        }
        let real = std::fs::read_dir(&atual).ok()?.flatten().map(|e| e.file_name()).find(|n| n.to_string_lossy().eq_ignore_ascii_case(parte))?;
        atual.push(real);
    }
    Some(atual)
}

fn descer(pasta: &Path, prefixo: &str, saida: &mut Vec<(std::path::PathBuf, String)>) {
    let Ok(entradas) = std::fs::read_dir(pasta) else { return };
    for e in entradas.flatten() {
        let nome = e.file_name().to_string_lossy().into_owned();
        let destino = if prefixo.is_empty() { nome } else { format!("{prefixo}/{nome}") };
        if e.path().is_dir() { descer(&e.path(), &destino, saida) } else { saida.push((e.path(), destino)) }
    }
}

/// Os arquivos de verdade: (onde está no pacote extraído, para onde vai, com `/`). O
/// destino é relativo à pasta de mods do jogo; quem decide qual é ela é o `nexus.rs`.
pub fn expandir(lista: &[Arquivo], raiz: &Path) -> Vec<(std::path::PathBuf, String)> {
    let mut por_destino: Vec<(std::path::PathBuf, String)> = Vec::new();
    // O índice pelo destino em minúsculas: um `retain` a cada arquivo era quadrático, e um
    // pacote de texturas com 20 mil arquivos fazia centenas de milhões de comparações.
    let mut indice: HashMap<String, usize> = HashMap::new();
    for a in lista {
        let Some(origem) = achar(raiz, &a.origem) else { continue };
        let nome = a.origem.rsplit('/').next().unwrap_or("").to_string();
        let mut novos = Vec::new();
        if a.pasta && origem.is_dir() {
            let prefixo = a.destino.clone().unwrap_or_else(|| a.origem.clone());
            descer(&origem, prefixo.trim_matches('/'), &mut novos);
        } else if origem.is_file() {
            let destino = match a.destino.as_deref() {
                None => a.origem.clone(),
                Some(d) if d.is_empty() || d.ends_with('/') => format!("{d}{nome}"),
                Some(d) => d.to_string(),
            };
            novos.push((origem, destino.trim_matches('/').to_string()));
        }
        for (de, para) in novos {
            // O mesmo destino de novo: o de depois (maior prioridade) ganha.
            match indice.entry(para.to_ascii_lowercase()) {
                std::collections::hash_map::Entry::Occupied(e) => por_destino[*e.get()] = (de, para),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(por_destino.len());
                    por_destino.push((de, para));
                }
            }
        }
    }
    por_destino
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <moduleName>Mod de teste</moduleName>
  <requiredInstallFiles><folder source="Core" destination=""/></requiredInstallFiles>
  <installSteps order="Explicit">
    <installStep name="Textura">
      <optionalFileGroups>
        <group name="Resolução" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="2K">
              <description>  Leve.
                Para placas modestas. </description>
              <files><folder source="2K\textures" destination="textures" priority="1"/></files>
              <conditionFlags><flag name="res">2k</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor>
            </plugin>
            <plugin name="4K">
              <description>Pesado.</description>
              <files><folder source="4K\textures" destination="textures"/></files>
              <conditionFlags><flag name="res">4k</flag></conditionFlags>
              <typeDescriptor><type name="Recommended"/></typeDescriptor>
            </plugin>
          </plugins>
        </group>
        <group name="Extras" type="SelectAny">
          <plugins>
            <plugin name="Patch"><files><file source="Patch\patch.esp" destination=""/></files>
              <typeDescriptor><dependencyType><defaultType name="Optional"/><patterns><pattern>
                <dependencies><fileDependency file="Outro.esp" state="Active"/></dependencies><type name="Recommended"/>
              </pattern></patterns></dependencyType></typeDescriptor></plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
    <installStep name="Só no 4K">
      <visible><flagDependency flag="res" value="4k"/></visible>
      <optionalFileGroups><group name="G" type="SelectAll"><plugins><plugin name="X"/></plugins></group></optionalFileGroups>
    </installStep>
  </installSteps>
  <conditionalFileInstalls><patterns><pattern>
    <dependencies operator="And"><flagDependency flag="res" value="4k"/></dependencies>
    <files><file source="4K\extra.ini" destination="config\extra.ini"/></files>
  </pattern></patterns></conditionalFileInstalls>
</config>"#;

    #[test]
    fn o_instalador_com_opcoes_e_lido_e_resolvido() {
        // Em UTF-16 com a marca de ordem, como a maioria vem.
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(XML.encode_utf16().flat_map(u16::to_le_bytes));
        let c = ler(&bytes).unwrap();
        assert_eq!(c, ler(XML.as_bytes()).unwrap());
        assert_eq!((c.nome.as_str(), c.passos.len(), c.obrigatorios.len(), c.condicionais.len()), ("Mod de teste", 2, 1, 1));
        let g = &c.passos[0].grupos[0];
        assert_eq!((g.tipo, g.opcoes[0].descricao.as_str()), (Tipo::ExatamenteUm, "Leve. Para placas modestas."));

        let nada = HashMap::new();
        // A recomendada vem marcada; a que depende de um arquivo, só quando ele existe.
        assert_eq!(marcas_padrao(g, &nada, &|_| false), vec![(false, false), (true, false)]);
        assert_eq!(marcas_padrao(&c.passos[0].grupos[1], &nada, &|_| false), vec![(false, false)]);
        assert_eq!(marcas_padrao(&c.passos[0].grupos[1], &nada, &|a| a == "Outro.esp"), vec![(true, false)]);
        assert_eq!(marcas_padrao(&c.passos[1].grupos[0], &nada, &|_| false), vec![(true, true)]);

        // 2K: o segundo passo não aparece e o condicional não entra.
        let dois = vec![(0usize, vec![vec![true, false], vec![true]])];
        let flags = c.flags(&dois);
        assert!(!c.passos[1].visivel.vale(&flags, &|_| false));
        let origens: Vec<String> = c.arquivos(&dois, &|_| false).iter().map(|a| a.origem.clone()).collect();
        assert_eq!(origens, vec!["Core", "Patch/patch.esp", "2K/textures"], "a prioridade maior vai por ultimo");
        // 4K: aparece, e o condicional entra.
        let quatro = vec![(0usize, vec![vec![false, true], vec![false]])];
        assert!(c.passos[1].visivel.vale(&c.flags(&quatro), &|_| false));
        assert!(c.arquivos(&quatro, &|_| false).iter().any(|a| a.origem == "4K/extra.ini"));
    }

    #[test]
    fn os_arquivos_escolhidos_viram_origem_e_destino() {
        let raiz = std::env::temp_dir().join(format!("vitrine-fomod-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        for (pasta, arquivo) in [("core", "a.dll"), ("2K/Textures/pedra", "p.dds"), ("Patch", "patch.esp")] {
            std::fs::create_dir_all(raiz.join(pasta)).unwrap();
            std::fs::write(raiz.join(pasta).join(arquivo), b"x").unwrap();
        }
        let c = ler(XML.as_bytes()).unwrap();
        let lista = c.arquivos(&[(0, vec![vec![true, false], vec![true]])], &|_| false);
        let mut destinos: Vec<String> = expandir(&lista, &raiz).into_iter().map(|(_, d)| d).collect();
        destinos.sort();
        assert_eq!(destinos, vec!["a.dll", "patch.esp", "textures/pedra/p.dds"]);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// O mesmo destino (com outra caixa) duas vezes: fica um só, o de depois.
    #[test]
    fn o_destino_repetido_fica_com_o_de_depois() {
        let raiz = std::env::temp_dir().join(format!("vitrine-fomod-repetido-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("b")).unwrap();
        std::fs::write(raiz.join("a.esp"), b"1").unwrap();
        std::fs::write(raiz.join("b/a.esp"), b"2").unwrap();
        let arq = |origem: &str, destino: &str| Arquivo { origem: origem.into(), destino: Some(destino.into()), pasta: false, prioridade: 0 };
        let saida = expandir(&[arq("a.esp", "Mod.esp"), arq("b/a.esp", "mod.ESP")], &raiz);
        assert_eq!(saida.len(), 1);
        assert_eq!(saida[0].0, raiz.join("b").join("a.esp"));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
