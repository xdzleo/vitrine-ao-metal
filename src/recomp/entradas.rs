//! O perfil de um port (`recomplauncher.json`, e o campo `launcher` do catálogo) no formato de
//! hoje: quais arquivos a pessoa dá (`inputs`), o preparo, o começo, os arquivos de ajustes e
//! os jogos de um port que traz vários.
//!
//! POR QUE ISTO EXISTE: em dezembro de 2026 o catálogo do RecompLauncher tirou o perfil antigo
//! (`boot`) de todos os ports. O que o Tungsten sabia sobre como cada um recebe a cópia veio
//! junto, e o que entrou no lugar (`inputs`, `{input:game}`, `{data}`) não era lido: centenas de
//! ports recebiam o texto `{input:game}` no lugar do caminho da cópia e o preparo parava.
//!
//! LIDO CAMPO A CAMPO, e não com um `derive`: o catálogo vem da internet e cada projeto escreve
//! o seu. Um campo de um tipo inesperado perde só ele, nunca o perfil inteiro.
//!
//! As regras (quem conta como pedido, o que cada marca vira) são as do RecompLauncher
//! (github.com/elripalda/RecompLauncher, GPL-3.0-or-later): `inputs.rs` e `profile.rs`.
use super::{ajustes, disco};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Os arquivos da pessoa: o `id` da entrada → onde está.
pub type Copias = BTreeMap<String, PathBuf>;

/// Um jeito em que um arquivo pedido pode vir.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Formato {
    pub pasta: bool,
    /// Sem o ponto, em minúsculas. Vazio: qualquer arquivo.
    pub extensoes: Vec<String>,
    /// As outras entradas que só este jeito pede (o .nsp pede as chaves; o .nup, não).
    pub pede: Vec<String>,
}

/// Como saber que é o jogo certo.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Confere {
    /// Um arquivo que a pasta tem.
    pub arquivo: String,
    /// Um arquivo que a imagem tem, na raiz.
    pub iso9660: String,
    pub xdvdfs: String,
    /// Os códigos do disco ou do cartucho (BLUS31197, GZ2E01).
    pub ids: Vec<String>,
}

/// Um arquivo que o port pede à pessoa.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entrada {
    pub id: String,
    pub rotulo: String,
    /// "game", "update", "dlc", "disc", "key", "other".
    pub papel: String,
    pub opcional: bool,
    pub formatos: Vec<Formato>,
    pub confere: Confere,
    /// A pasta do port em que o arquivo entra ("." é a própria), e o nome que ele ganha.
    pub em: String,
    pub nome: String,
    /// O lugar exato dentro da pasta do port.
    pub destino: String,
    /// "xdvdfs" ou "iso9660": a imagem é aberta antes do preparo.
    pub extrair: String,
    pub contem: Vec<String>,
    pub sha256: String,
}

/// Um programa do port: o que abre o jogo (`start`) ou o que o prepara (`prepare`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Inicio {
    pub program: Vec<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub label: String,
    /// O que o preparo deixa pronto quando termina bem.
    pub feito: Vec<String>,
    /// O preparo roda de novo sem a cópia, a partir do que guardou.
    pub guarda_copia: bool,
    /// O que o preparo instala só com o aceite da pessoa ("Compilador da Microsoft (licença…)").
    pub aceites: Vec<String>,
}

/// Um dos jogos de um port que traz vários.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Edicao {
    pub id: String,
    pub nome: String,
    pub args: Vec<String>,
    pub entradas: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Lancador {
    pub start: Option<Inicio>,
    pub prepare: Option<Inicio>,
    pub entradas: Vec<Entrada>,
    pub edicoes: Vec<Edicao>,
    /// Os arquivos de ajustes que o port quer escritos antes de abrir.
    pub config: Vec<ajustes::Config>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// `"a"` ou `["a", "b"]`, sem os vazios.
fn um_ou_varios(v: &Value, k: &str) -> Vec<String> {
    match v.get(k) {
        Some(Value::String(t)) if !t.trim().is_empty() => vec![t.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).filter(|t| !t.is_empty()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn sim(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// As variáveis que um perfil pode dar ao programa. As que mudam de onde o Windows carrega
/// programas e bibliotecas, ou onde ele guarda as coisas, ficam de fora.
fn variavel_pode(nome: &str) -> bool {
    let n = nome.to_ascii_uppercase();
    !n.is_empty() && !n.contains(['=', '\0'])
        && !["PATH", "PATHEXT", "COMSPEC", "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "TEMP", "TMP", "TMPDIR", "APPDATA", "LOCALAPPDATA", "USERPROFILE", "HOME", "PROGRAMDATA",
            "PYTHONPATH", "PYTHONHOME", "PYTHONSTARTUP", "NODE_OPTIONS", "PSMODULEPATH"].contains(&n.as_str())
        && !["RECOMPLAUNCHER", "LD_", "DYLD_", "COR_", "CORECLR_", "DOTNET_STARTUP"].iter().any(|p| n.starts_with(p))
}

impl Inicio {
    fn ler(v: &Value) -> Option<Inicio> {
        v.is_object().then(|| {
            let mut i = Inicio {
                program: um_ou_varios(v, "program"),
                args: v.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
                env: v.get("env").and_then(Value::as_object).into_iter().flatten().filter(|(k, _)| variavel_pode(k))
                    .filter_map(|(k, x)| ajustes::texto_do_valor(x).map(|t| (k.clone(), t))).collect(),
                label: s(v, "label"),
                feito: um_ou_varios(v, "done"),
                guarda_copia: sim(v, "keeps_copy"),
                aceites: Vec::new(),
            };
            for o in v.get("options").and_then(Value::as_array).into_iter().flatten() {
                let os = um_ou_varios(o, "os");
                let obrigatoria = sim(o, "required");
                // As que valem no Windows, em qualquer placa de vídeo, e que já vêm marcadas ou
                // sem as quais o preparo não anda.
                if (!os.is_empty() && !os.iter().any(|x| x == "windows")) || !s(o, "gpu").is_empty() || !(obrigatoria || sim(o, "default")) {
                    continue;
                }
                i.args.extend(um_ou_varios(o, "args"));
                let licenca = o.get("license").map(|l| s(l, "name")).unwrap_or_default();
                if obrigatoria || !licenca.is_empty() {
                    i.aceites.push(if licenca.is_empty() { s(o, "label") } else { format!("{} ({licenca})", s(o, "label")) });
                }
            }
            i
        })
    }

    fn usa(&self, marca: &str) -> bool {
        self.args.iter().chain(self.env.values()).any(|a| a.contains(marca))
    }

    /// O programa, entre os nomes que o perfil dá: no Windows, primeiro o que é de Windows (o
    /// mesmo pacote pode trazer o binário de Linux ao lado, sem extensão).
    pub fn programa_em(&self, dir: &Path) -> Option<PathBuf> {
        let achados: Vec<PathBuf> = self.program.iter().filter_map(|p| super::rl::rel(p)).map(|r| dir.join(r)).filter(|p| p.is_file()).collect();
        achados.iter().find(|p| de_windows(p)).cloned()
    }

    /// Há nele um programa que o Windows abre (há perfis só com o do Mac ou o do Linux).
    pub fn tem_de_windows(&self) -> bool {
        self.program.iter().any(|p| de_windows(Path::new(p)))
    }
}

pub fn de_windows(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["exe", "cmd", "bat"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn id_ok(t: &str) -> bool {
    !t.is_empty() && t.len() <= 64 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

fn extensoes(v: &Value) -> Vec<String> {
    um_ou_varios(v, "extensions").iter().map(|e| e.trim().trim_start_matches(['*', '.']).to_ascii_lowercase()).filter(|e| !e.is_empty()).collect()
}

fn conferir(v: Option<&Value>) -> Confere {
    v.map(|c| Confere { arquivo: s(c, "file"), iso9660: s(c, "iso9660"), xdvdfs: s(c, "xdvdfs"), ids: um_ou_varios(c, "ids") }).unwrap_or_default()
}

/// As extensões que um rótulo cita ("Your ROM (.z64, .n64)"): o perfil antigo só as dizia ali.
fn extensoes_do_rotulo(rotulo: &str) -> Vec<String> {
    const TODAS: [&str; 26] = ["iso", "z64", "n64", "v64", "sfc", "smc", "gba", "gbc", "gb", "nes", "nds", "3ds", "cia", "nsp", "xci", "nup", "cue", "bin", "chd", "rvz", "gcm", "wbfs", "cdi", "gdi", "cso", "pkg"];
    let r = rotulo.to_ascii_lowercase();
    let mut v = Vec::new();
    for p in r.split('.').skip(1) {
        let palavra: String = p.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if TODAS.contains(&palavra.as_str()) && !v.contains(&palavra) {
            v.push(palavra);
        }
    }
    v
}

impl Entrada {
    /// `None`: uma entrada que não é da pessoa (o DLSS), ou opcional e que não entendemos.
    fn ler(v: &Value) -> Option<Entrada> {
        let id = s(v, "id");
        let (papel, partilhada) = (s(v, "role"), s(v, "shared"));
        if !id_ok(&id) || papel == "runtime" || partilhada.starts_with("nvidia.") {
            return None;
        }
        let chave = !partilhada.is_empty();
        let mut formatos: Vec<Formato> = v.get("formats").and_then(Value::as_array).into_iter().flatten().filter_map(|f| {
            let pasta = match s(f, "type").as_str() {
                "file" => false,
                "folder" | "directory" => true,
                _ => return None,
            };
            Some(Formato { pasta, extensoes: extensoes(f), pede: um_ou_varios(f, "requires") })
        }).collect();
        if formatos.is_empty() {
            formatos.push(Formato { extensoes: if partilhada.starts_with("switch.") { vec!["keys".into()] } else { Vec::new() }, ..Default::default() });
        }
        Some(Entrada {
            rotulo: { let r = s(v, "label"); if r.is_empty() { id.clone() } else { r } },
            papel: if chave { "key".into() } else if papel.is_empty() { "game".into() } else { papel },
            opcional: sim(v, "optional"),
            formatos,
            confere: conferir(v.get("check")),
            em: s(v, "into"),
            nome: s(v, "name"),
            destino: s(v, "destination"),
            extrair: s(v, "extract"),
            contem: um_ou_varios(v, "contains"),
            sha256: { let h = s(v, "sha256"); if h.is_empty() { v.get("check").map(|c| s(c, "sha256")).unwrap_or_default() } else { h } }.to_ascii_lowercase(),
            id,
        })
    }

    /// O `game` do formato de antes: uma cópia só, e às vezes a pasta da atualização.
    fn da_antiga(g: &Value) -> Vec<Entrada> {
        let kind = { let k = s(g, "kind"); if k.is_empty() { "iso".to_string() } else { k } };
        let rotulo = s(g, "label");
        let exts = { let e = extensoes(g); if e.is_empty() { extensoes_do_rotulo(&rotulo) } else { e } };
        let mut formatos = Vec::new();
        if kind != "folder" { formatos.push(Formato { extensoes: exts, ..Default::default() }) }
        if kind != "iso" { formatos.push(Formato { pasta: true, ..Default::default() }) }
        let mut v = vec![Entrada { id: "game".into(), rotulo, papel: "game".into(), formatos, confere: conferir(g.get("check")), em: s(g, "into"), nome: s(g, "name"),
            extrair: s(g, "extract"), contem: um_ou_varios(g, "contains"), ..Default::default() }];
        if let Some(u) = g.get("update").filter(|u| u.is_object()) {
            let aceita = s(u, "accepts");
            let mut formatos = Vec::new();
            if aceita != "folder" { formatos.push(Formato::default()) }
            if aceita != "file" { formatos.push(Formato { pasta: true, ..Default::default() }) }
            v.push(Entrada { id: "update".into(), rotulo: s(u, "label"), papel: "update".into(), opcional: sim(u, "optional"), formatos, em: s(u, "into"), nome: s(u, "name"), ..Default::default() });
        }
        v
    }

    pub fn aceita_arquivo(&self) -> bool {
        // A imagem que o Tungsten abre serve mesmo a quem só lê a pasta.
        self.formatos.iter().any(|f| !f.pasta) || !self.extrair.is_empty()
    }

    pub fn aceita_pasta(&self) -> bool {
        self.formatos.iter().any(|f| f.pasta)
    }

    fn formato_de(&self, p: &Path) -> Option<&Formato> {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if p.is_dir() {
            return self.formatos.iter().find(|f| f.pasta);
        }
        self.formatos.iter().find(|f| !f.pasta && (f.extensoes.is_empty() || f.extensoes.contains(&ext)))
    }

    pub fn extensoes(&self) -> Vec<&str> {
        self.formatos.iter().flat_map(|f| f.extensoes.iter().map(String::as_str)).collect()
    }

    /// O rótulo cita este tipo de arquivo (".cue", ou "cue" como palavra).
    fn cita(&self, ext: &str) -> bool {
        self.rotulo.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).any(|p| p == ext) || self.nome.to_ascii_lowercase().ends_with(&format!(".{ext}"))
    }

    /// Este arquivo (ou pasta) serve? O erro diz o que falta.
    pub fn serve(&self, p: &Path) -> Result<(), String> {
        if !p.exists() {
            return Err("Esse caminho não existe.".into());
        }
        if p.is_dir() {
            if !self.aceita_pasta() {
                return Err("Este port lê um arquivo (a ROM ou a imagem do disco), não uma pasta.".into());
            }
            let falta = std::iter::once(&self.confere.arquivo).chain(&self.contem).filter(|c| !c.is_empty() && !c.contains('*'))
                .find(|c| super::rl::rel(c).is_some_and(|r| !p.join(r).exists()));
            return match falta {
                Some(f) => Err(format!("Essa pasta não tem {f}, que o port procura.")),
                None if std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()) => Err("Essa pasta está vazia.".into()),
                None => Ok(()),
            };
        }
        if !self.aceita_arquivo() {
            return Err("Este port lê uma pasta com os arquivos do jogo, não um arquivo só.".into());
        }
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let so_pasta = !self.formatos.iter().any(|f| !f.pasta);
        if !so_pasta && self.formato_de(p).is_none() {
            let lista: Vec<String> = self.extensoes().iter().map(|e| format!(".{e}")).collect();
            return Err(format!("Este port lê {}, e esse arquivo é .{ext}.", lista.join(", ")));
        }
        if matches!(ext.as_str(), "zip" | "7z" | "rar") && !self.extensoes().contains(&ext.as_str()) && !self.cita(&ext) {
            return Err(format!("Esse arquivo está compactado (.{ext}): extraia-o primeiro e escolha o jogo que está dentro."));
        }
        if self.sha256.len() == 64 && std::fs::metadata(p).is_ok_and(|m| m.len() <= 256 << 20) && sha_de(p).is_some_and(|h| h != self.sha256) {
            return Err("Esse arquivo não é o que o port pede: o conteúdo é diferente (outra versão ou outro arquivo).".into());
        }
        for (tipo, quer) in [("xdvdfs", &self.confere.xdvdfs), ("iso9660", &self.confere.iso9660)] {
            // Uma imagem que não dá para ler (compactada, crua) não é recusada: quem diz é o port.
            if !quer.is_empty() && disco::tem(&dado_do_disco(p), tipo, quer) == Some(false) {
                return Err(format!("Essa imagem não tem {quer}, que o port procura: não parece ser o disco certo."));
            }
        }
        Ok(())
    }

    /// O arquivo que o jogo recebe no lugar da cópia: um .cue, .gdi ou .m3u vira a primeira faixa
    /// de dados, a menos que o port diga que lê o próprio .cue.
    pub fn entregue(&self, p: &Path) -> PathBuf {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "cue" | "gdi") || self.cita(&ext) { return p.to_path_buf() }
        dado_do_disco(p)
    }

    /// Onde este arquivo já está dentro da pasta do port, se ela já o tem.
    fn no_lugar(&self, dir: &Path) -> Option<PathBuf> {
        if self.em.is_empty() { return None }
        let d = pasta_de(dir, &self.em)?;
        if !self.nome.is_empty() {
            return super::rl::rel(&self.nome).map(|n| d.join(n)).filter(|p| p.is_file());
        }
        let nomes: Vec<&String> = self.contem.iter().filter(|c| !c.contains(['*', '/', '\\'])).collect();
        (!nomes.is_empty() && nomes.iter().all(|n| d.join(n).exists())).then_some(d)
    }
}

/// Uma pasta do perfil dentro da do port: "." é ela mesma.
pub fn pasta_de(dir: &Path, em: &str) -> Option<PathBuf> {
    let em = em.trim().trim_matches(['/', '\\']);
    if em.is_empty() || em == "." { Some(dir.to_path_buf()) } else { super::rl::rel(em).map(|r| dir.join(r)) }
}

fn sha_de(p: &Path) -> Option<String> {
    use sha2::Digest;
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = sha2::Sha256::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// A primeira faixa de dados de um .cue ou .gdi; outro arquivo é ele mesmo.
fn dado_do_disco(p: &Path) -> PathBuf {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !matches!(ext.as_str(), "cue" | "gdi") || std::fs::metadata(p).map_or(true, |m| m.len() > 1 << 20) { return p.to_path_buf() }
    let Ok(bytes) = std::fs::read(p) else { return p.to_path_buf() };
    let texto = String::from_utf8_lossy(&bytes);
    let dir = p.parent().unwrap_or(Path::new(""));
    let nome_em = |l: &str| -> Option<String> {
        match l.split_once('"') {
            Some((_, r)) => r.split_once('"').map(|(n, _)| n.to_string()),
            None => None,
        }
    };
    let mut arquivo: Option<String> = None;
    for l in texto.lines().map(str::trim) {
        if ext == "cue" {
            let alto = l.to_ascii_uppercase();
            if alto.starts_with("FILE ") {
                arquivo = nome_em(l).or_else(|| l.split_whitespace().nth(1).map(str::to_string));
            } else if alto.starts_with("TRACK ") && alto.contains("MODE") {
                if let Some(f) = arquivo.as_ref().map(|a| dir.join(a)).filter(|f| f.is_file()) { return f }
            }
        } else {
            // `3 45000 4 2352 "track03.bin" 0`: o tipo 4 é de dados. No GD-ROM, o jogo é a
            // área de alta densidade, da faixa 3 em diante.
            let c: Vec<&str> = l.split_whitespace().collect();
            if c.len() >= 5 && c[2] == "4" && c[0].parse::<u32>().is_ok_and(|n| n >= 3) {
                if let Some(f) = Some(dir.join(nome_em(l).unwrap_or_else(|| c[4].to_string()))).filter(|f| f.is_file()) { return f }
            }
        }
    }
    p.to_path_buf()
}

impl Lancador {
    pub fn ler(v: &Value) -> Option<Lancador> {
        if !v.is_object() { return None }
        let mut entradas: Vec<Entrada> = v.get("inputs").and_then(Value::as_array).into_iter().flatten().filter_map(Entrada::ler).collect();
        if let Some(g) = v.get("game").filter(|g| g.is_object() && entradas.is_empty()) {
            entradas = Entrada::da_antiga(g);
        }
        let edicoes = v.get("games").and_then(Value::as_array).into_iter().flatten().map(|g| Edicao {
            id: s(g, "id"), nome: s(g, "name"), entradas: um_ou_varios(g, "inputs"),
            args: g.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        }).filter(|e| !e.id.is_empty()).collect();
        let l = Lancador { start: v.get("start").and_then(Inicio::ler), prepare: v.get("prepare").and_then(Inicio::ler), entradas, edicoes, config: ajustes::ler_config(v) };
        (l != Lancador::default()).then_some(l)
    }

    /// Lê um `recomplauncher.json`.
    pub fn do_texto(json: &[u8]) -> Option<Lancador> {
        let json = json.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(json);
        serde_json::from_slice::<Value>(json).ok().as_ref().and_then(Lancador::ler)
    }

    /// A cópia do jogo: a primeira entrada de jogo; senão, a primeira que não é atualização nem chave.
    pub fn principal(&self) -> Option<&Entrada> {
        self.entradas.iter().find(|e| e.papel == "game").or_else(|| self.entradas.iter().find(|e| !matches!(e.papel.as_str(), "update" | "dlc" | "key")))
            .or(self.entradas.first())
    }

    fn e_principal(&self, e: &Entrada) -> bool {
        self.principal().is_some_and(|p| p.id == e.id)
    }

    /// O perfil dá a cópia a um programa, ou a põe na pasta do port.
    pub fn usa_copia(&self) -> bool {
        let algum = |i: &Option<Inicio>| i.as_ref().is_some_and(|i| i.usa("{game}") || i.usa("{input:"));
        !self.entradas.is_empty() && (algum(&self.start) || algum(&self.prepare) || self.edicoes.iter().any(|e| e.args.iter().any(|a| a.contains("{input:")))
            || self.entradas.iter().any(|e| !e.em.is_empty() || !e.destino.is_empty() || !e.extrair.is_empty()) || self.config.iter().any(|c| !c.game_path.is_empty()))
    }

    /// O jogo lê a cópia a cada abertura (e não só o preparo, que já a converteu).
    pub fn joga_com_copia(&self) -> bool {
        !self.entradas.is_empty() && (self.start.as_ref().is_some_and(|i| i.usa("{game}") || i.usa("{input:")) || self.config.iter().any(|c| !c.game_path.is_empty()))
    }

    /// Alguma marca das pastas de dados do port é usada (`{data}`).
    pub fn usa_dados(&self) -> bool {
        [&self.start, &self.prepare].into_iter().flatten().any(|i| i.usa("{data}")) || self.config.iter().any(|c| c.file.iter().any(|l| l.path.contains("{data}")))
    }

    /// As entradas que valem agora: as que ninguém nomeia em `requires`, e as que o formato do
    /// que já foi escolhido pede.
    fn contam(&self, tem: &Copias) -> Vec<&Entrada> {
        let nomeadas: BTreeSet<&str> = self.entradas.iter().flat_map(|e| &e.formatos).flat_map(|f| f.pede.iter().map(String::as_str)).collect();
        let mut conta: BTreeSet<&str> = self.entradas.iter().map(|e| e.id.as_str()).filter(|i| !nomeadas.contains(i)).collect();
        loop {
            let antes = conta.len();
            let pedidas: Vec<&str> = self.entradas.iter().filter(|e| conta.contains(e.id.as_str()))
                .filter_map(|e| tem.get(&e.id).and_then(|p| e.formato_de(p))).flat_map(|f| f.pede.iter().map(String::as_str)).collect();
            conta.extend(pedidas);
            if conta.len() == antes { break }
        }
        self.entradas.iter().filter(|e| conta.contains(e.id.as_str())).collect()
    }

    /// As entradas que ainda faltam para instalar em `dir`, na ordem do perfil (sem `dir`: o que
    /// o port pede a quem não tem nada).
    pub fn faltam(&self, tem: &Copias, dir: Option<&Path>) -> Vec<&Entrada> {
        let ha = |e: &Entrada| tem.get(&e.id).is_some_and(|p| p.exists()) || dir.is_some_and(|d| e.no_lugar(d).is_some());
        // O .nup traz a atualização e as DLCs dentro: o próprio port as lê dali.
        let nup = self.principal().and_then(|p| tem.get(&p.id)).is_some_and(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("nup")));
        let no_nup = |e: &Entrada| nup && matches!(e.papel.as_str(), "update" | "dlc") && e.em.is_empty() && e.destino.is_empty() && e.nome.is_empty() && e.sha256.is_empty();
        // Vários jogos num port só: basta um deles. O que cada jogo pede não é pedido por si.
        let de_edicao: BTreeSet<&str> = self.edicoes.iter().flat_map(|e| e.entradas.iter().map(String::as_str)).collect();
        let algum_jogo = self.edicoes.iter().any(|j| !j.entradas.is_empty() && j.entradas.iter().all(|i| self.entradas.iter().find(|e| &e.id == i).is_none_or(&ha)));
        let mut faltam: Vec<&Entrada> = self.contam(tem).into_iter()
            .filter(|e| !e.opcional && !ha(e) && !no_nup(e) && !(de_edicao.contains(e.id.as_str()) && (algum_jogo || self.edicoes.len() > 1))).collect();
        if faltam.is_empty() && !de_edicao.is_empty() && !algum_jogo && self.usa_copia() {
            // Do jogo que já tem alguma parte, o que lhe falta; senão, a primeira entrada.
            let comecado = self.edicoes.iter().find(|j| j.entradas.iter().any(|i| tem.contains_key(i))).or_else(|| self.edicoes.iter().find(|j| !j.entradas.is_empty()));
            faltam = comecado.into_iter().flat_map(|j| &j.entradas).filter_map(|i| self.entradas.iter().find(|e| &e.id == i)).filter(|e| !ha(e)).collect();
        }
        faltam
    }

    /// A pessoa apontou um arquivo: para qual das entradas ele é.
    pub fn recebe(&self, caminho: &Path, tem: &Copias, dir: Option<&Path>) -> Result<String, String> {
        let principal = self.principal().ok_or("Este port não pede nenhum arquivo.")?;
        if let Some((_, e)) = tem.iter().filter_map(|(i, p)| self.entradas.iter().find(|e| &e.id == i).map(|e| (p, e))).find(|(p, _)| p.as_path() == caminho) {
            // O mesmo arquivo de novo: com outro ainda faltando, foi engano (o disco 1 como disco 2).
            if self.faltam(tem, dir).first().is_some_and(|f| f.id != e.id) {
                return Err(format!("Esse arquivo já é usado aqui ({}). Falta outro: {}.", e.rotulo, self.faltam(tem, dir)[0].rotulo));
            }
            return e.serve(caminho).map(|()| e.id.clone());
        }
        let servem: Vec<&Entrada> = self.entradas.iter().filter(|e| e.serve(caminho).is_ok()).collect();
        // Entre as que servem: a que falta, a que o nome do arquivo diz (atualização, DLC), a do
        // jogo e a primeira vazia.
        let nome = caminho.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let fichas: Vec<&str> = nome.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
        let diz = |e: &Entrada| match e.papel.as_str() {
            "update" => fichas.iter().any(|t| matches!(*t, "update" | "upd" | "patch")),
            "dlc" => fichas.iter().any(|t| t.starts_with("dlc")),
            _ => false,
        };
        let faltam: Vec<&str> = self.faltam(tem, dir).iter().map(|e| e.id.as_str()).collect();
        // Num port de vários jogos com a mesma extensão, o nome do jogo no arquivo desempata.
        let pontos = |e: &Entrada| -> usize {
            let r = e.rotulo.to_lowercase();
            r.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() >= 3 && fichas.contains(t) && !e.extensoes().contains(t)).count()
        };
        let livres = |e: &&&Entrada| !tem.contains_key(&e.id);
        // Num port de vários jogos, o nome do jogo no arquivo vale mais que a ordem da lista.
        let do_jogo = (self.edicoes.len() > 1).then(|| servem.iter().filter(livres).filter(|e| pontos(e) > 0).max_by_key(|e| pontos(e)).copied()).flatten();
        let escolha = do_jogo.or_else(|| servem.iter().filter(|e| faltam.contains(&e.id.as_str())).max_by_key(|e| (pontos(e), std::cmp::Reverse(faltam.iter().position(|f| *f == e.id)))).copied())
            .or_else(|| servem.iter().find(|e| diz(e)).copied())
            .or_else(|| (self.edicoes.len() > 1).then(|| servem.iter().find(livres).copied()).flatten())
            .or_else(|| servem.iter().find(|e| self.e_principal(e)).copied())
            .or_else(|| servem.iter().find(livres).copied())
            .or(servem.first().copied());
        match escolha {
            Some(e) => Ok(e.id.clone()),
            None => {
                let alvo = faltam.first().and_then(|f| self.entradas.iter().find(|e| e.id == *f)).unwrap_or(principal);
                Err(alvo.serve(caminho).err().unwrap_or_else(|| "Esse arquivo não serve para este port.".into()))
            }
        }
    }

    /// O que cada marca `{input:…}` vira: só o que a pessoa deu e vale agora.
    pub fn valores(&self, tem: &Copias, dir: &Path) -> Copias {
        self.contam(tem).into_iter().filter_map(|e| {
            let p = tem.get(&e.id).filter(|p| p.exists()).map(|p| e.entregue(p)).or_else(|| e.no_lugar(dir))?;
            Some((e.id.clone(), p))
        }).collect()
    }

    /// Os argumentos do jogo escolhido, num port com vários: só quando um único tem tudo.
    pub fn args_da_edicao(&self, valores: &Copias) -> Vec<String> {
        let prontas: Vec<&Edicao> = self.edicoes.iter().filter(|j| !j.entradas.is_empty() && j.entradas.iter().all(|i| valores.contains_key(i) || !self.entradas.iter().any(|e| &e.id == i))).collect();
        match prontas.as_slice() {
            [uma] => uma.args.clone(),
            _ => Vec::new(),
        }
    }
}

/// As pastas que as marcas de um perfil viram.
pub struct Lugares<'a> {
    pub dir: &'a Path,
    pub valores: &'a Copias,
    /// `{game}`: a cópia principal.
    pub jogo: Option<&'a Path>,
}

/// A pasta de dados do port (`{data}`).
pub fn dados(dir: &Path) -> PathBuf {
    dir.join("recompdata")
}

/// Troca `{install}`, `{data}`, `{input:game}`… num argumento, num caminho ou num valor. `None`:
/// cita um arquivo que a pessoa não deu, e o argumento inteiro sai (mandar o texto `{input:dlc}`
/// ao programa é um caminho que não existe).
pub fn preencher(texto: &str, l: &Lugares) -> Option<String> {
    let mut cheio = texto.to_string();
    for (id, p) in l.valores {
        cheio = cheio.replace(&format!("{{input:{id}}}"), &p.to_string_lossy());
    }
    if cheio.contains("{input:") { return None }
    if cheio.contains("{game}") {
        cheio = cheio.replace("{game}", &l.jogo?.to_string_lossy());
    }
    let cheio = ajustes::preencher(&cheio, l.dir).replace("{pad}", "xbox");
    // Um caminho montado a partir de uma pasta daqui usa as barras do Windows.
    Some(if texto.starts_with('{') && cheio.as_bytes().get(1) == Some(&b':') { cheio.replace('/', "\\") } else { cheio })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-entradas-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn lancador(j: &str) -> Lancador { Lancador::do_texto(j.as_bytes()).expect("perfil") }
    fn ids(v: Vec<&Entrada>) -> Vec<&str> { v.iter().map(|e| e.id.as_str()).collect() }

    /// O perfil de hoje: `inputs`, `{input:…}` e `{data}`.
    #[test]
    fn a_marca_da_copia_vira_o_caminho_e_a_que_falta_sai() {
        let d = pasta("marcas");
        let iso = d.join("Drakengard 3.iso");
        std::fs::write(&iso, b"x").unwrap();
        let l = lancador(r#"{"inputs":[
            {"id":"game","label":"Your disc (.iso)","formats":[{"type":"file","extensions":["iso","pkg"]},{"type":"folder"}],"check":{"ids":["BLUS31197"]}},
            {"id":"update","label":"Update","role":"update","optional":true,"formats":[{"type":"file","extensions":["pkg"]}]},
            {"id":"dlss","label":"DLSS","role":"runtime","shared":"nvidia.dlss","optional":true,"destination":"x.dll"}],
          "prepare":{"program":["dod3.exe","dod3"],"args":["--prepare","--game={input:game}","--update={input:update}","--out={data}/x"],"done":"{install}/pronto.txt","keeps_copy":true,
            "env":{"PATH":"C:/mau","RSX_SCALE":2}},
          "start":{"program":"dod3.exe","args":["--rom","{input:game}"]}}"#);
        assert_eq!(l.entradas.len(), 2, "o DLSS não é da pessoa");
        assert!(l.usa_copia() && l.usa_dados());
        assert_eq!(ids(l.faltam(&Copias::new(), Some(&d))), ["game"]);
        let tem = Copias::from([("game".to_string(), iso.clone())]);
        assert!(l.faltam(&tem, Some(&d)).is_empty(), "a atualização é opcional");
        let v = l.valores(&tem, &d);
        let p = l.prepare.as_ref().unwrap();
        let lug = Lugares { dir: &d, valores: &v, jogo: Some(&iso) };
        let args: Vec<String> = p.args.iter().filter_map(|a| preencher(a, &lug)).collect();
        assert_eq!(args, ["--prepare".to_string(), format!("--game={}", iso.display()), format!("--out={}/x", d.join("recompdata").display())]);
        assert_eq!(preencher("{data}/a/b", &lug).unwrap(), d.join(r"recompdata\a\b").to_string_lossy());
        assert_eq!(p.env.keys().collect::<Vec<_>>(), ["RSX_SCALE"], "o PATH não é do perfil");
        assert_eq!((p.feito.len(), p.guarda_copia), (1, true));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// O .nsp pede as chaves, o .nup não; e o arquivo apontado vai para a entrada que o quer.
    #[test]
    fn cada_formato_pede_o_seu_e_o_arquivo_vai_para_a_entrada_certa() {
        let d = pasta("chaves");
        for n in ["jogo.nsp", "jogo.nup", "prod.keys", "jogo update v2.nsp", "foto.png"] { std::fs::write(d.join(n), b"x").unwrap(); }
        let l = lancador(r#"{"inputs":[
            {"id":"game","role":"game","label":"Your game","formats":[{"type":"file","extensions":["nup"]},{"type":"file","extensions":["nsp","xci"],"requires":["keys"]}]},
            {"id":"update","role":"update","label":"Your update","formats":[{"type":"file","extensions":["nsp"]}]},
            {"id":"keys","shared":"switch.prod-keys","label":"prod.keys"}],
          "prepare":{"program":["a.exe"],"args":["{input:game}","--u={input:update}","--k={input:keys}"]}}"#);
        assert_eq!(l.recebe(&d.join("jogo.nsp"), &Copias::new(), Some(&d)).unwrap(), "game");
        let mut tem = Copias::from([("game".to_string(), d.join("jogo.nup"))]);
        assert!(l.faltam(&tem, Some(&d)).is_empty(), "o .nup traz a atualização e dispensa as chaves");
        tem.insert("game".into(), d.join("jogo.nsp"));
        assert_eq!(ids(l.faltam(&tem, Some(&d))), ["update", "keys"]);
        assert_eq!(l.recebe(&d.join("prod.keys"), &tem, Some(&d)).unwrap(), "keys");
        assert_eq!(l.recebe(&d.join("jogo update v2.nsp"), &tem, Some(&d)).unwrap(), "update");
        assert!(l.recebe(&d.join("jogo.nsp"), &tem, Some(&d)).unwrap_err().contains("já é usado"));
        assert!(l.recebe(&d.join("foto.png"), &tem, Some(&d)).is_err());
        assert_eq!(l.recebe(&d.join("nada.nsp"), &tem, Some(&d)).unwrap_err(), "Esse caminho não existe.");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Um port com vários jogos: basta um, e ele é o que abre.
    #[test]
    fn num_port_de_varios_jogos_basta_um() {
        let d = pasta("jogos");
        for n in ["Big Bumpin (USA).iso", "Sneak King (USA).iso"] { std::fs::write(d.join(n), b"x").unwrap(); }
        let l = lancador(r#"{"inputs":[
            {"id":"disc1","role":"disc","label":"Your Sneak King disc image","formats":[{"type":"file","extensions":["iso"]}]},
            {"id":"disc2","role":"disc","label":"Your Big Bumpin disc image","formats":[{"type":"file","extensions":["iso"]}]}],
          "games":[{"id":"sneak","name":"Sneak King","args":["--game-id=sneak"],"inputs":["disc1"]},{"id":"big","name":"Big Bumpin","args":["--game-id=big"],"inputs":["disc2"]}],
          "prepare":{"program":["a.exe"],"args":["--a={input:disc1}","--b={input:disc2}"]},"start":{"program":["a.exe"]}}"#);
        assert_eq!(ids(l.faltam(&Copias::new(), Some(&d))), ["disc1"]);
        // O nome do arquivo diz qual dos jogos é, mesmo com o outro primeiro na lista.
        let id = l.recebe(&d.join("Big Bumpin (USA).iso"), &Copias::new(), Some(&d)).unwrap();
        assert_eq!(id, "disc2");
        let tem = Copias::from([("disc2".to_string(), d.join("Big Bumpin (USA).iso"))]);
        assert!(l.faltam(&tem, Some(&d)).is_empty());
        assert_eq!(l.args_da_edicao(&l.valores(&tem, &d)), ["--game-id=big"]);
        assert_eq!(l.recebe(&d.join("Sneak King (USA).iso"), &tem, Some(&d)).unwrap(), "disc1");
        let todos = Copias::from([("disc1".to_string(), d.join("Sneak King (USA).iso")), ("disc2".to_string(), d.join("Big Bumpin (USA).iso"))]);
        assert!(l.args_da_edicao(&l.valores(&todos, &d)).is_empty(), "com os dois, quem escolhe é o menu do port");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folha_do_disco_vira_a_faixa_de_dados() {
        let d = pasta("cue");
        std::fs::write(d.join("Jogo (Track 1).bin"), b"x").unwrap();
        std::fs::write(d.join("j.cue"), "FILE \"Jogo (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n    INDEX 01 00:00:00\r\n").unwrap();
        std::fs::write(d.join("track03.bin"), b"x").unwrap();
        std::fs::write(d.join("d.gdi"), "3\n1 0 4 2352 track01.bin 0\n2 600 0 2352 track02.raw 0\n3 45000 4 2352 track03.bin 0\n").unwrap();
        let e = Entrada { rotulo: "Your disc image (.bin)".into(), ..Default::default() };
        assert_eq!(e.entregue(&d.join("j.cue")), d.join("Jogo (Track 1).bin"));
        assert_eq!(e.entregue(&d.join("d.gdi")), d.join("track03.bin"));
        let le_cue = Entrada { rotulo: "Your disc (.cue with its .bin)".into(), ..Default::default() };
        assert_eq!(le_cue.entregue(&d.join("j.cue")), d.join("j.cue"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_formato_de_antes_ainda_vale_e_o_lixo_nao_derruba() {
        let l = lancador(r#"{"game":{"kind":"iso_or_folder","label":"Your disc image (.iso) or folder","check":{"file":"eboot.bin"},"update":{"into":"update","label":"Update folder","accepts":"folder","optional":true}},
          "prepare":{"program":"x.exe","args":["{game}"],"options":[
            {"id":"a","label":"Compilador","required":true,"os":["windows"],"args":["--aceito"],"license":{"name":"Licença M"}},
            {"id":"b","label":"Linux","default":true,"os":["linux"],"args":["--linux"]},{"id":"c","label":"DLSS","default":true,"gpu":"nvidia","args":["--dlss"]}]}}"#);
        let p = l.principal().unwrap();
        assert!(p.aceita_arquivo() && p.aceita_pasta() && p.extensoes() == ["iso"]);
        assert_eq!(l.entradas[1].papel, "update");
        let prep = l.prepare.unwrap();
        assert_eq!((prep.args.as_slice(), prep.aceites.as_slice()), (&["{game}".to_string(), "--aceito".into()][..], &["Compilador (Licença M)".to_string()][..]));
        // Tipos trocados: perde-se só o campo.
        let l = lancador(r#"{"inputs":[{"id":7},{"id":"game","label":3,"formats":"iso"},{"id":"../x","label":"y"}],"start":{"program":7,"args":["a",1]},"games":{"a":1},"config":3}"#);
        assert_eq!(ids(l.entradas.iter().collect()), ["game"]);
        assert!(Lancador::do_texto(b"[]").is_none() && Lancador::do_texto(b"{}").is_none());
    }
}
