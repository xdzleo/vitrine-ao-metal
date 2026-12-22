//! Os ajustes de cada port (resolução, taxa de quadros, tela cheia…), mudados pelo controle.
//!
//! PORTADO DO RECOMPLAUNCHER (github.com/elripalda/RecompLauncher, GPL-3.0-or-later):
//! `profile.rs`, a parte dos arquivos de ajustes (`File`, `same`, `printf`, `fill`) e o formato
//! `config` + `settings` de `docs/DEVELOPERS.md`. O catálogo traz isto no perfil de 306 ports.
//!
//! COMO FUNCIONA: `config` diz onde fica o arquivo de ajustes do jogo (TOML, INI ou JSON) e
//! `settings` lista as linhas: cada uma com as escolhas e as chaves que cada escolha grava. O
//! arquivo é editado LINHA A LINHA: comentários, ordem e chaves que ninguém aqui conhece ficam
//! como estavam. A escolha mostrada é a primeira cujas chaves todas batem com o arquivo; o que
//! o arquivo ainda não tem é lido de `defaults`. Ajuste de linha de comando (`"in": "args"`)
//! não toca arquivo: a escolha fica guardada e os argumentos vão no Jogar.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Lugar {
    pub path: String,
    /// Só vale quando este caminho existe (`portable.txt` ao lado do jogo).
    #[serde(rename = "if")]
    pub se: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub id: String,
    pub format: String,
    pub file: Vec<Lugar>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Escolha {
    pub label: String,
    pub set: BTreeMap<String, String>,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Deslizante {
    pub key: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub format: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ajuste {
    pub id: String,
    pub label: String,
    pub help: String,
    /// O arquivo (`config.id`) em que grava, ou "args".
    #[serde(rename = "in")]
    pub em: String,
    pub config: String,
    pub group: String,
    pub choices: Vec<Escolha>,
    pub defaults: BTreeMap<String, String>,
    pub when: BTreeMap<String, String>,
    pub slider: Option<Deslizante>,
}

impl Ajuste {
    fn onde(&self) -> &str {
        if !self.em.is_empty() { &self.em } else if !self.config.is_empty() { &self.config } else { "main" }
    }
    fn por_args(&self) -> bool {
        self.onde() == "args"
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Perfil {
    pub config: Vec<Config>,
    pub settings: Vec<Ajuste>,
    /// O jogo cria o arquivo de ajustes na primeira abertura: antes disso não há o que editar.
    pub made_on_first_start: bool,
}

pub fn ler(v: &Value) -> Option<Perfil> {
    let mut p: Perfil = serde_json::from_value(v.clone()).ok()?;
    for c in &mut p.config {
        if c.id.is_empty() {
            c.id = "main".into();
        }
    }
    p.settings.retain(|a| !a.label.is_empty() && (!a.choices.is_empty() || a.slider.is_some()));
    (!p.settings.is_empty()).then_some(p)
}

fn pasta_do_usuario() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

/// Troca `{install}`, `{local}`, `{config}`… num caminho do perfil.
pub fn preencher(t: &str, install: &Path) -> String {
    if !t.contains('{') {
        return t.to_string();
    }
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let home = pasta_do_usuario();
    t.replace("{install}", &install.to_string_lossy())
        .replace("{documents}", &home.join("Documents").to_string_lossy())
        .replace("{appdata}", &var("APPDATA"))
        .replace("{local}", &var("LOCALAPPDATA"))
        .replace("{config}", &var("APPDATA"))
        .replace("{home}", &home.to_string_lossy())
}

/// O primeiro lugar que vale.
fn lugar(lista: &[Lugar], install: &Path) -> Option<PathBuf> {
    lista.iter().find(|l| l.se.is_empty() || Path::new(&preencher(&l.se, install)).exists()).map(|l| PathBuf::from(preencher(&l.path, install).replace('/', "\\")))
}

/* ------------------------------------------------------------ o arquivo */

/// Um arquivo de ajustes, editado linha a linha.
pub struct Arquivo {
    path: PathBuf,
    format: String,
    lines: Vec<String>,
    json: serde_json::Map<String, Value>,
    pub existia: bool,
    /// Existe, mas não deu para ler ou entender (aberto pelo jogo sem partilha, JSON com
    /// comentários): gravar faria um arquivo novo só com a chave mudada e o resto sumiria.
    pub ilegivel: bool,
    crlf: bool,
    cod: Codificacao,
}

/// Como o arquivo estava escrito: ele volta para o disco do mesmo jeito.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Codificacao {
    Utf8 { bom: bool },
    /// A página do Windows (`WritePrivateProfileString` grava o INI assim: `C:\Users\João`
    /// não é UTF-8). Byte a byte, ida e volta sem perder nada.
    Pagina,
    /// UTF-16 com a marca `FF FE` (o INI que o Windows grava em Unicode).
    Utf16,
}

fn decodificar(b: &[u8]) -> (String, Codificacao) {
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        let u: Vec<u16> = r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return (String::from_utf16_lossy(&u), Codificacao::Utf16);
    }
    let (r, bom) = match b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        Some(r) => (r, true),
        None => (b, false),
    };
    match std::str::from_utf8(r) {
        Ok(t) => (t.to_string(), Codificacao::Utf8 { bom }),
        Err(_) => (r.iter().map(|&c| c as char).collect(), Codificacao::Pagina),
    }
}

fn codificar(t: &str, cod: Codificacao) -> Vec<u8> {
    match cod {
        Codificacao::Utf8 { bom } => [if bom { &[0xEF, 0xBB, 0xBF][..] } else { &[] }, t.as_bytes()].concat(),
        Codificacao::Pagina => t.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect(),
        Codificacao::Utf16 => [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
    }
}

/// `chave = valor  # comentário` → (até o `=` com os espaços, valor, resto). `None` quando a
/// linha não é desta chave.
fn partes<'a>(format: &str, key: &str, l: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
    let dentro = l.trim_start();
    let resto = dentro.strip_prefix(key)?;
    let depois = resto.trim_start().strip_prefix('=')?;
    let valor_em = l.len() - depois.trim_start().len();
    let v = &l[valor_em..];
    let fim = if format == "ini" {
        // Até o comentário, sem os espaços antes dele.
        let corte = v.find([';', '#']).unwrap_or(v.len());
        v[..corte].trim_end().len()
    } else {
        // TOML: cadeias entre aspas inteiras, ou o que vier até o espaço ou o `#`.
        let mut i = 0;
        let b = v.as_bytes();
        while i < b.len() {
            if b[i] == b'"' {
                match v[i + 1..].find('"') {
                    Some(j) => i += j + 2,
                    None => break,
                }
            } else if b[i] == b'#' || b[i].is_ascii_whitespace() {
                break;
            } else {
                i += 1;
            }
        }
        i
    };
    Some((&l[..valor_em], &v[..fim], &v[fim..]))
}

impl Arquivo {
    pub fn abrir(path: PathBuf, format: &str) -> Arquivo {
        let lido = std::fs::read(&path);
        // Só "não existe" é não existir: o arquivo preso pelo jogo existe, e não pode ser trocado.
        let existia = !matches!(&lido, Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        let mut ilegivel = existia && lido.is_err();
        let (text, cod) = lido.as_deref().map(decodificar).unwrap_or((String::new(), Codificacao::Utf8 { bom: false }));
        let json = if format != "json" {
            Default::default()
        } else {
            match serde_json::from_str::<Value>(&text).ok().and_then(|v| v.as_object().cloned()) {
                Some(m) => m,
                None => {
                    ilegivel |= !text.trim().is_empty();
                    Default::default()
                }
            }
        };
        let crlf = text.contains("\r\n");
        Arquivo { path, crlf, format: format.into(), lines: text.lines().map(|l| l.trim_end_matches('\r').to_string()).collect(), json, existia, ilegivel, cod }
    }

    /// `Graphics/Fullscreen` é `Fullscreen` em `[Graphics]`. Chave sem seção vale no arquivo todo.
    fn split<'a>(&self, key: &'a str) -> (Option<&'a str>, &'a str) {
        match key.split_once('/') {
            Some((sec, k)) if self.format != "json" && !sec.trim().is_empty() && !k.trim().is_empty() => (Some(sec.trim()), k.trim()),
            _ => (None, key),
        }
    }

    fn cabecalho(l: &str) -> Option<&str> {
        let t = l.trim();
        (t.starts_with('[') && !t.starts_with("[[") && t.contains(']')).then(|| t[1..t.find(']').unwrap_or(1)].trim())
    }

    fn faixa(&self, sec: Option<&str>) -> Option<(usize, usize)> {
        let Some(sec) = sec else { return Some((0, self.lines.len())) };
        let ini = self.format == "ini";
        let start = self.lines.iter().position(|l| Self::cabecalho(l).map(|h| if ini { h.eq_ignore_ascii_case(sec) } else { h == sec }).unwrap_or(false))? + 1;
        let end = self.lines[start..].iter().position(|l| l.trim().starts_with('[')).map(|i| start + i).unwrap_or(self.lines.len());
        Some((start, end))
    }

    /// O valor como está escrito (cadeias com as aspas).
    pub fn get(&self, key: &str) -> Option<String> {
        if self.format == "json" {
            let mut parts = key.split('/');
            let mut v = self.json.get(parts.next()?)?;
            for p in parts {
                v = v.get(p)?;
            }
            return Some(v.to_string());
        }
        let (sec, k) = self.split(key);
        let (a, b) = self.faixa(sec)?;
        self.lines[a..b].iter().find_map(|l| partes(&self.format, k, l).map(|c| c.1.to_string()))
    }

    pub fn set(&mut self, key: &str, value: &str) {
        if self.format == "json" {
            let v = serde_json::from_str::<Value>(value).unwrap_or(Value::String(value.into()));
            let parts: Vec<&str> = key.split('/').collect();
            let Some((last, path)) = parts.split_last() else { return };
            let mut obj = &mut self.json;
            for p in path {
                let e = obj.entry(p.to_string()).or_insert_with(|| Value::Object(Default::default()));
                if !e.is_object() {
                    *e = Value::Object(Default::default());
                }
                let Some(o) = e.as_object_mut() else { return };
                obj = o;
            }
            obj.insert(last.to_string(), v);
            return;
        }
        let (sec, k) = self.split(key);
        let formato = self.format.clone();
        if let Some((a, b)) = self.faixa(sec) {
            for l in self.lines[a..b].iter_mut() {
                let novo = partes(&formato, k, l).map(|(antes, _, depois)| format!("{antes}{value}{depois}"));
                if let Some(novo) = novo {
                    *l = novo;
                    return;
                }
            }
            // Escrita mas comentada (`;VH_SCALE=2`, `# vsync = true`): aquela linha, ligada.
            let comentada = |l: &str| {
                let t = l.trim_start();
                let sem = t.trim_start_matches([';', '#']);
                (sem.len() != t.len()).then(|| sem.trim_start()).filter(|r| r.strip_prefix(k).is_some_and(|x| x.trim_start().starts_with('=')))
                    .map(|r| { let eq = r.find('=').unwrap_or(0); let ate = eq + 1 + (r[eq + 1..].len() - r[eq + 1..].trim_start().len()); r[..ate].to_string() })
            };
            if let Some((i, lead)) = (a..b).find_map(|i| comentada(&self.lines[i]).map(|l| (i, l))) {
                self.lines[i] = format!("{lead}{value}");
                return;
            }
            // Ainda não está: no fim da seção; chave solta de TOML, antes da primeira tabela.
            let at = if sec.is_none() && self.format == "toml" {
                self.lines.iter().position(|l| l.trim().starts_with('[')).unwrap_or(self.lines.len())
            } else {
                b
            };
            let at = (a..at).rev().find(|i| !self.lines[*i].trim().is_empty()).map(|i| i + 1).unwrap_or(a);
            let eq = self.igual();
            self.lines.insert(at, format!("{k}{eq}{value}"));
            return;
        }
        if self.lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
            self.lines.push(String::new());
        }
        let eq = self.igual();
        self.lines.push(format!("[{}]", sec.unwrap_or_default()));
        self.lines.push(format!("{k}{eq}{value}"));
    }

    /// Como o arquivo escreve o `=`: `chave=valor` ou `chave = valor` (há jogo que não tira os espaços).
    fn igual(&self) -> &'static str {
        let colado = self.lines.iter().find_map(|l| {
            let t = l.trim_start();
            if t.starts_with(['[', ';', '#']) { return None }
            let i = t.find('=')?;
            (i > 0 && i + 1 < t.len()).then(|| !t[..i].ends_with(' ') && !t[i + 1..].starts_with(' '))
        });
        if colado == Some(true) { "=" } else { " = " }
    }

    pub fn salvar(&self) -> std::io::Result<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = if self.format == "json" {
            serde_json::to_string_pretty(&self.json).unwrap_or_default() + "\n"
        } else {
            // O fim de linha do Windows fica como estava.
            let fim = if self.crlf { "\r\n" } else { "\n" };
            self.lines.iter().map(|l| format!("{l}{fim}")).collect()
        };
        let tmp = self.path.with_extension("vitrine-tmp");
        std::fs::write(&tmp, codificar(&text, self.cod))?;
        std::fs::rename(&tmp, &self.path)
    }
}

/// Dois valores como o mesmo ajuste: sem aspas, números pelo valor, palavras em qualquer caixa.
pub fn igual(a: &str, b: &str) -> bool {
    let un = |x: &str| x.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_string();
    let (a, b) = (un(a), un(b));
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() < 1e-6,
        _ => a.eq_ignore_ascii_case(&b),
    }
}

/// O `%g` do C: `sig` algarismos significativos, sem os zeros do fim.
fn gfmt(v: f64, sig: usize) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v.is_finite() { "0".into() } else { format!("{v}") };
    }
    let exp = v.abs().log10().floor() as i32;
    let decimals = (sig as i32 - 1 - exp).max(0) as usize;
    let s = format!("{:.*}", decimals, v);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// Um número no formato printf do perfil: `%d`, `%.2f`, `%g` (o padrão).
pub fn printf(fmt: &str, v: f64) -> String {
    let Some(i) = fmt.find('%') else { return gfmt(v, 6) };
    let resto = &fmt[i + 1..];
    let (prec, depois) = match resto.strip_prefix('.') {
        Some(r) => {
            let n = r.chars().take_while(|c| c.is_ascii_digit()).count();
            (r[..n].parse::<usize>().ok(), &r[n..])
        }
        None => (None, resto),
    };
    let Some(tipo) = depois.chars().next() else { return gfmt(v, 6) };
    let corpo = match tipo {
        'd' | 'i' => format!("{}", v.round() as i64),
        'f' | 'F' => format!("{:.*}", prec.unwrap_or(6).min(12), v),
        _ => gfmt(v, prec.unwrap_or(6).clamp(1, 17)),
    };
    format!("{}{}{}", &fmt[..i], corpo, &depois[tipo.len_utf8()..])
}

/* ------------------------------------------------------------- a tela */

/// Uma linha da folha de ajustes, pronta para desenhar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linha {
    pub rotulo: String,
    pub valor: String,
    pub ajuda: String,
    pub grupo: String,
    /// Falso: o `when` não bate (Tamanho da janela com a tela cheia ligada).
    pub ativo: bool,
}

/// Os ajustes de um port abertos na tela.
pub struct Folha {
    pub titulo: String,
    pub linhas: Vec<Linha>,
    pub sel: usize,
    /// Por que não dá para mudar nada (o jogo ainda não criou o arquivo), ou o erro da gravação.
    pub aviso: String,
    perfil: Perfil,
    install: PathBuf,
    /// As escolhas dos ajustes de linha de comando: id → índice.
    args: BTreeMap<String, usize>,
    args_em: PathBuf,
    /// Onde os argumentos já resolvidos ficam, para o Jogar somar sem reler o catálogo.
    pub resolvidos_em: Option<PathBuf>,
}

impl Folha {
    /// Só nas capturas (`--recomp-ajustes-exemplo`): os ajustes de um port que não está aqui.
    pub fn de_exemplo() -> Folha {
        let l = |grupo: &str, rotulo: &str, valor: &str, ativo| Linha { rotulo: rotulo.into(), valor: valor.into(), ajuda: "Vale na próxima vez que o jogo abrir.".into(), grupo: grupo.into(), ativo };
        let linhas = vec![l("Vídeo", "Tela cheia", "Ligado", true), l("Vídeo", "Tamanho da janela", "1920x1080", false), l("Vídeo", "Resolução interna", "4x", true), l("Vídeo", "Quadros por segundo", "120", true),
            l("Som", "Volume da música", "80%", true), l("Som", "Volume dos efeitos", "100%", true), l("Jogo", "Idioma", "Português", true), l("Jogo", "Vibração", "Desligado", true), l("", "Mostrar o console", "Não", true)];
        Folha { titulo: "Port de exemplo".into(), linhas, sel: 2, aviso: String::new(), perfil: Default::default(), install: Default::default(), args: Default::default(), args_em: Default::default(), resolvidos_em: None }
    }
    pub fn abrir(titulo: &str, perfil: Perfil, install: &Path, args_em: PathBuf) -> Folha {
        let args = std::fs::read(&args_em).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut f = Folha { titulo: titulo.into(), linhas: Vec::new(), sel: 0, aviso: String::new(), perfil, install: install.into(), args, args_em, resolvidos_em: None };
        f.reler();
        f
    }

    fn arquivo(&self, id: &str) -> Option<Arquivo> {
        let c = self.perfil.config.iter().find(|c| c.id == id)?;
        Some(Arquivo::abrir(lugar(&c.file, &self.install)?, &c.format))
    }

    /// O valor de uma chave: o do arquivo, senão o padrão que o perfil dá.
    fn valor(arq: Option<&Arquivo>, a: &Ajuste, chave: &str) -> Option<String> {
        arq.and_then(|f| f.get(chave)).or_else(|| a.defaults.get(chave).cloned())
    }

    /// A escolha em vigor: a primeira cujas chaves todas batem.
    fn escolha(&self, a: &Ajuste, arq: Option<&Arquivo>) -> Option<usize> {
        if a.por_args() {
            return Some(self.args.get(&a.id).copied().unwrap_or(0).min(a.choices.len().saturating_sub(1)));
        }
        a.choices.iter().position(|c| !c.set.is_empty() && c.set.iter().all(|(k, v)| Self::valor(arq, a, k).is_some_and(|tem| igual(&tem, v))))
    }

    fn reler(&mut self) {
        let mut abertos: BTreeMap<String, Option<Arquivo>> = BTreeMap::new();
        for a in &self.perfil.settings {
            if !a.por_args() {
                abertos.entry(a.onde().to_string()).or_insert_with(|| self.arquivo(a.onde()));
            }
        }
        let falta = self.perfil.made_on_first_start && abertos.values().any(|f| f.as_ref().is_some_and(|f| !f.existia));
        if falta && self.aviso.is_empty() {
            self.aviso = "O jogo cria o arquivo de ajustes na primeira abertura: abra o jogo uma vez e volte aqui.".into();
        }
        self.linhas = self.perfil.settings.iter().map(|a| {
            let arq = abertos.get(a.onde()).and_then(|f| f.as_ref());
            let valor = match &a.slider {
                Some(s) => Self::valor(arq, a, &s.key).map(|v| v.trim().trim_matches('"').to_string()).unwrap_or_else(|| "—".into()),
                None => match self.escolha(a, arq) {
                    Some(i) => a.choices[i].label.clone(),
                    None => "Do jogo".into(),
                },
            };
            let ativo = a.when.iter().all(|(k, v)| Self::valor(arq, a, k).is_some_and(|tem| igual(&tem, v)));
            Linha { rotulo: a.label.clone(), valor, ajuda: a.help.clone(), grupo: a.group.clone(), ativo }
        }).collect();
        self.sel = self.sel.min(self.linhas.len().saturating_sub(1));
    }

    pub fn mover(&mut self, passo: isize) {
        let n = self.linhas.len() as isize;
        if n > 0 {
            self.sel = (self.sel as isize + passo).clamp(0, n - 1) as usize;
        }
    }

    /// Esquerda e direita: a escolha anterior ou a seguinte (o deslizante, um passo).
    pub fn mudar(&mut self, passo: isize) {
        let Some(a) = self.perfil.settings.get(self.sel).cloned() else { return };
        if !self.linhas.get(self.sel).is_some_and(|l| l.ativo) {
            return;
        }
        if a.por_args() {
            let n = a.choices.len() as isize;
            let agora = self.args.get(&a.id).copied().unwrap_or(0) as isize;
            self.args.insert(a.id.clone(), (agora + passo).rem_euclid(n.max(1)) as usize);
            if let Some(d) = self.args_em.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(j) = serde_json::to_vec(&self.args) {
                let _ = std::fs::write(&self.args_em, j);
            }
            if let Some(em) = &self.resolvidos_em {
                if let Ok(j) = serde_json::to_vec(&argumentos(&self.perfil, &self.args_em)) {
                    let _ = std::fs::write(em, j);
                }
            }
            self.reler();
            return;
        }
        let Some(mut arq) = self.arquivo(a.onde()) else {
            self.aviso = "O perfil deste port não diz onde fica o arquivo de ajustes.".into();
            return;
        };
        if self.perfil.made_on_first_start && !arq.existia {
            return;
        }
        if arq.ilegivel {
            self.aviso = "Não deu para ler o arquivo de ajustes do jogo (aberto pelo jogo, ou num formato que não entendo): nada foi mudado.".into();
            return;
        }
        match &a.slider {
            Some(s) => {
                let agora = Self::valor(Some(&arq), &a, &s.key).and_then(|v| v.trim().trim_matches('"').parse::<f64>().ok()).unwrap_or(s.min);
                let passo_de = if s.step > 0.0 { s.step } else { 1.0 };
                // Fora do passo (1,37 posto no menu do jogo): vai para o passo vizinho.
                let novo = ((agora / passo_de + passo as f64).round() * passo_de).clamp(s.min, s.max.max(s.min));
                arq.set(&s.key, &printf(if s.format.is_empty() { "%g" } else { &s.format }, novo));
            }
            None => {
                let n = a.choices.len() as isize;
                let novo = match self.escolha(&a, Some(&arq)) {
                    Some(i) => (i as isize + passo).rem_euclid(n.max(1)) as usize,
                    None => if passo > 0 { 0 } else { (n - 1).max(0) as usize },
                };
                for (k, v) in &a.choices[novo].set {
                    arq.set(k, v);
                }
            }
        }
        self.aviso = match arq.salvar() {
            Ok(()) => String::new(),
            Err(e) => format!("Não deu para gravar os ajustes ({e}). Feche o jogo e tente de novo."),
        };
        self.reler();
    }
}

/// Os argumentos que os ajustes de linha de comando somam ao Jogar.
pub fn argumentos(perfil: &Perfil, args_em: &Path) -> Vec<String> {
    let escolhas: BTreeMap<String, usize> = std::fs::read(args_em).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    perfil.settings.iter().filter(|a| a.por_args()).flat_map(|a| {
        let i = escolhas.get(&a.id).copied().unwrap_or(0);
        a.choices.get(i).map(|c| c.args.clone()).unwrap_or_default()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-ajustes-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn o_toml_muda_e_o_resto_fica() {
        let d = pasta("toml");
        let p = d.join("config.toml");
        std::fs::write(&p, "# ajustes do jogo\r\nlanguage = \"en\"  # idioma\r\n\r\n[Video]\r\nResolutionScale = 1.0 # escala\r\nFullscreen = true\r\n\r\n[Audio]\r\nVolume = 0.5\r\n").unwrap();
        let mut f = Arquivo::abrir(p.clone(), "toml");
        assert_eq!(f.get("Video/ResolutionScale").as_deref(), Some("1.0"));
        assert_eq!(f.get("language").as_deref(), Some("\"en\""));
        f.set("Video/ResolutionScale", "2");
        f.set("language", "\"pt\"");
        f.set("Video/VSync", "true");
        f.set("topo", "1");
        f.set("Novo/Chave", "x");
        f.salvar().unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("\r\n") && !t.replace("\r\n", "").contains('\n'), "o fim de linha do Windows fica");
        let t = t.replace("\r\n", "\n");
        assert!(t.contains("# ajustes do jogo\n") && t.contains("language = \"pt\"  # idioma\n"), "{t}");
        assert!(t.contains("ResolutionScale = 2 # escala\n"), "{t}");
        // A chave nova entra no fim da seção dela, não na seguinte.
        let (video, audio) = (t.find("[Video]").unwrap(), t.find("[Audio]").unwrap());
        let vsync = t.find("VSync = true").unwrap();
        assert!(video < vsync && vsync < audio, "{t}");
        // A chave solta entra antes da primeira tabela.
        assert!(t.find("topo = 1").unwrap() < video, "{t}");
        assert!(t.ends_with("[Novo]\nChave = x\n"), "{t}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_ini_respeita_secao_comentario_e_estilo() {
        let d = pasta("ini");
        let p = d.join("jogo.ini");
        std::fs::write(&p, "[Settings]\nresolution=720p ; a do console\n;frame_rate=60\n[Outros]\nresolution=1\n").unwrap();
        let mut f = Arquivo::abrir(p.clone(), "ini");
        assert_eq!(f.get("settings/resolution").as_deref(), Some("720p"), "a seção do INI não distingue caixa");
        f.set("Settings/resolution", "1440p");
        f.set("Settings/frame_rate", "auto");
        f.set("Settings/novo", "1");
        f.salvar().unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(t, "[Settings]\nresolution=1440p ; a do console\nframe_rate=auto\nnovo=1\n[Outros]\nresolution=1\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_json_entra_nos_objetos() {
        let d = pasta("json");
        let p = d.join("c.json");
        std::fs::write(&p, r#"{"CVars":{"gInternalResolution":1.0,"outro":"x"},"fora":true}"#).unwrap();
        let mut f = Arquivo::abrir(p.clone(), "json");
        assert_eq!(f.get("CVars/gInternalResolution").as_deref(), Some("1.0"));
        f.set("CVars/gInternalResolution", "2");
        f.set("CVars/gNome", "texto");
        f.salvar().unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["CVars"]["gInternalResolution"], 2);
        assert_eq!(v["CVars"]["gNome"], "texto");
        assert_eq!(v["CVars"]["outro"], "x");
        assert_eq!(v["fora"], true);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// O INI na página do Windows (`João` em ANSI), o UTF-8 com BOM e o UTF-16 voltam para o
    /// disco como estavam, só com a linha do ajuste trocada; antes o INI em ANSI era lido como
    /// "não existe" e a gravação deixava só a chave mudada.
    #[test]
    fn o_arquivo_volta_na_codificacao_dele() {
        let d = pasta("codificacao");
        let p = d.join("ansi.ini");
        std::fs::write(&p, b"[Settings]\r\nSavePath=C:\\Users\\Jo\xe3o\\Saves\r\nfullscreen=0\r\n").unwrap();
        let mut f = Arquivo::abrir(p.clone(), "ini");
        assert!(f.existia && !f.ilegivel);
        assert_eq!(f.get("Settings/fullscreen").as_deref(), Some("0"));
        f.set("Settings/fullscreen", "1");
        f.salvar().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"[Settings]\r\nSavePath=C:\\Users\\Jo\xe3o\\Saves\r\nfullscreen=1\r\n");

        let p = d.join("bom.toml");
        std::fs::write(&p, "\u{feff}nome = \"Ação\"\nescala = 1\n").unwrap();
        let mut f = Arquivo::abrir(p.clone(), "toml");
        f.set("escala", "2");
        f.salvar().unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "\u{feff}nome = \"Ação\"\nescala = 2\n", "o BOM fica");

        let p = d.join("unicode.ini");
        let utf16 = |t: &str| [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect::<Vec<u8>>();
        std::fs::write(&p, utf16("[Video]\r\nNome=Ação\r\nVSync=0\r\n")).unwrap();
        let mut f = Arquivo::abrir(p.clone(), "ini");
        f.set("Video/VSync", "1");
        f.salvar().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), utf16("[Video]\r\nNome=Ação\r\nVSync=1\r\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// O JSON que não deu para entender (com comentários) não é trocado por um só com a chave.
    #[test]
    fn json_que_nao_se_entende_nao_e_sobrescrito() {
        let d = pasta("json-ruim");
        let texto = "{\n  // do jogo\n  \"CVars\": {\"gEscala\": 1, \"gNome\": \"x\"}\n}\n";
        std::fs::write(d.join("c.json"), texto).unwrap();
        let perfil = ler(&serde_json::json!({
            "config": [{"format": "json", "file": [{"path": "{install}/c.json"}]}],
            "settings": [{"id": "e", "label": "Escala", "choices": [{"label": "1x", "set": {"CVars/gEscala": "1"}}, {"label": "2x", "set": {"CVars/gEscala": "2"}}]}]
        })).unwrap();
        let mut f = Folha::abrir("Jogo", perfil, &d, d.join("args.json"));
        f.mudar(1);
        assert!(!f.aviso.is_empty(), "a pessoa fica sabendo");
        assert_eq!(std::fs::read_to_string(d.join("c.json")).unwrap(), texto, "o arquivo do jogo fica como estava");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn numeros_no_formato_do_perfil() {
        assert_eq!(printf("%d", 79.6), "80");
        assert_eq!(printf("%.2f", 0.5), "0.50");
        assert_eq!(printf("%g", 1.5), "1.5");
        assert_eq!(printf("", 2.0), "2");
        assert!(igual("\"True\"", "true") && igual("1.0", "1") && !igual("720p", "1440p"));
    }

    /// A folha inteira, com o perfil no formato do catálogo: lê, muda, grava e relê.
    #[test]
    fn a_folha_le_muda_e_grava() {
        let d = pasta("folha");
        std::fs::write(d.join("jogo.ini"), "[Settings]\nresolution=720p\nfullscreen=1\n").unwrap();
        let perfil = ler(&serde_json::json!({
            "config": [{"format": "ini", "file": [{"path": "{install}/portatil.ini", "if": "{install}/portable.txt"}, {"path": "{install}/jogo.ini"}]}],
            "settings": [
                {"id": "resolution", "label": "Resolução", "help": "O que o jogo desenha.", "choices": [
                    {"label": "720p", "set": {"Settings/resolution": "720p"}}, {"label": "1440p", "set": {"Settings/resolution": "1440p"}}],
                 "defaults": {"Settings/resolution": "720p"}},
                {"id": "janela", "label": "Tamanho da janela", "choices": [{"label": "Pequena", "set": {"Settings/w": "640"}}, {"label": "Grande", "set": {"Settings/w": "1920"}}],
                 "defaults": {"Settings/w": "640"}, "when": {"Settings/fullscreen": "0"}},
                {"id": "volume", "label": "Volume", "slider": {"key": "Settings/volume", "min": 0, "max": 100, "step": 5, "format": "%d"}, "defaults": {"Settings/volume": "80"}},
                {"id": "escala", "label": "Escala", "in": "args", "choices": [{"label": "Do jogo", "args": []}, {"label": "2x", "args": ["--render-scale", "2"]}]}
            ]
        })).unwrap();
        let args_em = d.join("args.json");
        let mut f = Folha::abrir("Jogo", perfil.clone(), &d, args_em.clone());
        assert_eq!(f.linhas.iter().map(|l| l.valor.as_str()).collect::<Vec<_>>(), ["720p", "Pequena", "80", "Do jogo"]);
        assert!(!f.linhas[1].ativo, "tela cheia ligada: o tamanho da janela não vale");
        f.mudar(1);
        assert_eq!(f.linhas[0].valor, "1440p");
        f.mudar(1);
        assert_eq!(f.linhas[0].valor, "720p", "dá a volta");
        f.mudar(-1);
        f.mover(1);
        f.mudar(1);
        assert_eq!(f.linhas[1].valor, "Pequena", "desligado não muda");
        f.mover(1);
        f.mudar(-1);
        assert_eq!(f.linhas[2].valor, "75");
        f.mover(5);
        f.mudar(1);
        assert_eq!(f.linhas[3].valor, "2x");
        assert_eq!(std::fs::read_to_string(d.join("jogo.ini")).unwrap(), "[Settings]\nresolution=1440p\nfullscreen=1\nvolume=75\n");
        assert_eq!(argumentos(&perfil, &args_em), ["--render-scale", "2"]);
        // O valor posto pelo menu do jogo, fora das escolhas, aparece como "Do jogo".
        std::fs::write(d.join("jogo.ini"), "[Settings]\nresolution=900p\n").unwrap();
        let f = Folha::abrir("Jogo", perfil, &d, args_em);
        assert_eq!(f.linhas[0].valor, "Do jogo");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod de_verdade {
    use super::*;

    /// Contra o arquivo de ajustes de um port instalado (uma CÓPIA dele) e o perfil do catálogo
    /// guardado: `VITRINE_AJUSTES=<id>;<arquivo do jogo>;<nome do arquivo no perfil>`.
    #[test]
    #[ignore = "Usa o catálogo guardado e um port instalado nesta máquina"]
    fn o_arquivo_de_verdade_so_muda_na_linha_do_ajuste() {
        let v = std::env::var("VITRINE_AJUSTES").expect("VITRINE_AJUSTES");
        let mut p = v.split(';');
        let (id, real, nome) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
        let cat: Value = serde_json::from_slice(&std::fs::read(std::path::Path::new(&std::env::var("LOCALAPPDATA").unwrap()).join("Vitrine/recomp/recomplauncher.json")).unwrap()).unwrap();
        let port = cat["ports"].as_array().unwrap().iter().find(|x| x["id"] == id).expect("port no catálogo guardado");
        let perfil = ler(&port["ajustes"]).expect("perfil com ajustes");
        let d = std::env::temp_dir().join(format!("vitrine-ajustes-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(real, d.join(nome)).unwrap();
        let antes = std::fs::read_to_string(d.join(nome)).unwrap();
        let mut f = Folha::abrir("x", perfil, &d, d.join("args.json"));
        println!("antes: {:?}", f.linhas.iter().map(|l| (l.rotulo.clone(), l.valor.clone())).collect::<Vec<_>>());
        f.mudar(1);
        assert!(f.aviso.is_empty(), "{}", f.aviso);
        println!("depois: {:?}", f.linhas.iter().map(|l| (l.rotulo.clone(), l.valor.clone())).collect::<Vec<_>>());
        let depois = std::fs::read_to_string(d.join(nome)).unwrap();
        let (a, b): (Vec<&str>, Vec<&str>) = (antes.lines().collect(), depois.lines().collect());
        let mudadas: Vec<_> = a.iter().zip(&b).filter(|(x, y)| x != y).collect();
        println!("linhas: {} -> {}; mudadas: {mudadas:?}", a.len(), b.len());
        assert!(!mudadas.is_empty() && mudadas.len() <= 3 && b.len() >= a.len() && b.len() <= a.len() + 3);
        // E volta ao que era.
        f.mudar(-1);
        assert_eq!(std::fs::read_to_string(d.join(nome)).unwrap(), antes);
        let _ = std::fs::remove_dir_all(&d);
    }
}
