//! Achar o jogo dentro de um pacote, e onde um instalador o pôs.
//!
//! PORTADO DO RECOMPLAUNCHER (github.com/elripalda/RecompLauncher, GPL-3.0-or-later), só a
//! parte de Windows: `install.rs` (as regras de `find_exe`, `looks_like_tool`,
//! `never_the_game`, `find_setup`), `installer.rs` (reconhecer Inno Setup e NSIS pelo
//! conteúdo), `own_setup.rs` (achar o jogo que um instalador pôs em outro lugar, pela lista
//! de programas do Windows e pelos arquivos novos) e `boot.rs` (`name_fits`). As regras e as
//! listas de palavras são as deles, na mesma ordem: assim um port abre aqui com o mesmo
//! programa que abre lá.
//!
//! POR QUE ISTO EXISTE: a regra antiga escolhia "o .exe de nome mais parecido". Ela pegava o
//! instalador, o desinstalador de outro nome, uma ferramenta de build ou o servidor dedicado, e
//! a aba dizia "Instalado" para um port que não abria jogo nenhum.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// As palavras de um nome, em minúsculas, com o CamelCase separado:
/// "Zelda64Recompiled" -> zelda64, recompiled.
pub fn tokens(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let cs: Vec<char> = s.chars().collect();
    for (i, &c) in cs.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if c.is_ascii_uppercase() && !cur.is_empty() && i > 0 {
            let prev = cs[i - 1];
            let next_lower = cs.get(i + 1).map(|n| n.is_ascii_lowercase()).unwrap_or(false);
            if prev.is_ascii_lowercase() || prev.is_ascii_digit() || (prev.is_ascii_uppercase() && next_lower) {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.push(c.to_ascii_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

const NOT_THE_GAME: [&str; 18] = ["unins", "uninstall", "setup", "install", "instal", "crash", "crashpad", "redist", "vcredist", "helper", "updater", "update", "dxsetup", "vc", "elevate", "report", "server", "dedicated"];
const LAUNCH_WORDS: [&str; 5] = ["launch", "launcher", "play", "start", "run"];
const NOT_A_LAUNCH: [&str; 11] = ["debug", "test", "safe", "sin", "without", "no", "build", "clean", "diagnostic", "diagnostics", "benchmark"];
const TAIL_WORDS: [&str; 10] = ["recomp", "recompiled", "decomp", "decompiled", "pc", "port", "native", "online", "edition", "windows"];
const SMALL_WORDS: [&str; 6] = ["of", "the", "a", "and", "in", "to"];
const OLD_WORDS: [&str; 4] = ["classic", "legacy", "old", "fallback"];
const QUICK_WORDS: [&str; 3] = ["play", "quick", "direct"];
const TOOL_WORDS: [&str; 29] = ["config", "configure", "settings", "setting", "options", "xlate", "translate", "translator", "shader", "shaders", "compiler", "compile", "deps", "patcher", "patch", "extractor", "extract", "converter", "convert", "dumper", "packer", "unpacker", "server", "dedicated", "benchmark", "configurator", "devtool", "bktr", "keygen"];
const BUILD_TOOLS: [&str; 66] = [
    "ninja", "cmake", "ctest", "cpack", "make", "mingw32-make", "nmake", "msbuild", "meson", "clang", "clang-cl", "clang++", "gcc", "g++", "cc", "c++",
    "tcc", "zig", "sccache", "ccache", "goalc",
    "ld", "lld", "lld-link", "ld.lld", "llvm-ar", "llvm-objcopy", "ar", "as", "nasm", "yasm", "rustc", "cargo", "python", "python3", "pythonw", "py",
    "node", "npm", "git", "7z", "7za", "7zr", "curl", "wget", "busybox", "unzip", "zstd", "xdelta3",
    "chd2gdi", "gdi2chd", "chdman", "maxcso", "extract-xiso", "xdvdfs", "hactool", "nsz",
    "nxlift", "xbe_recomp", "xenonrecomp", "xenonanalyse", "n64recomp", "ps2recomp", "ffmpeg", "ffprobe", "ffplay",
];
const TOOL_DIRS: [&str; 32] = ["scripts", "compiler", "compilers", "deps", "dependencies", "tools", "tool", "temp", "tmp", "sdk", "redist", "_commonredist", "shaders", "llvm", "llvm-mingw", "toolchain", "toolchains", "busybox", "mingw32", "mingw64", "msys64", "msys2", "cmake", "w64devkit", "ferramentas", "herramientas", "outils", "werkzeuge", "strumenti", "narzedzia", "narzędzia", "gereedschap"];
const RUNTIME_INSTALLERS: [&str; 17] = [
    "windowsdesktop-runtime", "dotnet-runtime", "dotnet-sdk", "aspnetcore-runtime", "dotnet-hosting", "vc_redist", "vcredist", "directx", "dxsetup", "dxwebsetup",
    "oalinst", "ue4prereq", "ue5prereq", "physx", "xnafx", "microsoftedgewebview2", "msedgewebview2",
];
const SETUP_WORDS: [&str; 9] = ["setup", "install", "installer", "unpack", "firstrun", "instalar", "instalador", "installation", "instalacja"];
const NOT_A_SETUP: [&str; 14] = ["unins", "uninstall", "uninstaller", "vc", "vcredist", "redist", "dxsetup", "directx", "dotnet", "netfx", "webview2", "vulkan", "driver", "runtime"];

fn stem(p: &Path) -> &str {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("")
}

/// "jogo (2).exe": o que o navegador baixou de novo, não o programa do jogo.
fn downloaded_copy(stem: &str) -> bool {
    let s = stem.trim_end();
    s.ends_with(')') && s.rfind(" (").map(|i| { let n = &s[i + 2..s.len() - 1]; (1..=2).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()) }).unwrap_or(false)
}

fn want_has_stem(low: &str, names: &[&str]) -> bool {
    names.iter().any(|n| tokens(n).iter().any(|t| t.len() > 3 && low == *t))
}

/// O programa (relativo à pasta do jogo) é uma ferramenta do jogo, não o jogo.
pub fn looks_like_tool(rel: &Path, names: &[&str]) -> bool {
    let low = stem(rel).to_lowercase();
    if RUNTIME_INSTALLERS.iter().any(|r| low.starts_with(r)) || downloaded_copy(&low) {
        return true;
    }
    let want: Vec<String> = names.iter().flat_map(|n| tokens(n)).collect();
    let whole = rel.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let whole = whole.strip_suffix(".exe").unwrap_or(&whole);
    if BUILD_TOOLS.contains(&whole) || whole.starts_with("python3.") || whole.starts_with("llvm-") || whole.contains("clang") || whole.ends_with("-gcc") || whole.ends_with("-g++") {
        return true;
    }
    let script = matches!(rel.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("sh" | "bash" | "ps1" | "bat" | "cmd" | "command") | None);
    if script && ["make", "build", "configure", "bootstrap", "compile", "setup_", "setup-", "install", "gen_", "generate", "fetch", "download", "extract", "patch"].iter().any(|p| low.starts_with(p)) && !want_has_stem(&low, names) {
        return true;
    }
    if tokens(stem(rel)).iter().any(|t| !want.contains(t) && (TOOL_WORDS.contains(&t.as_str()) || t == "tool" || t == "tools" || t.ends_with("bktr") || (t.len() > 4 && (t.ends_with("tool") || t.ends_with("tools"))))) {
        return true;
    }
    rel.parent()
        .map(|d| {
            d.components().any(|c| {
                let n = c.as_os_str().to_string_lossy().to_lowercase();
                (n.starts_with('.') && n != "." && n != "..") || TOOL_DIRS.contains(&n.as_str())
            })
        })
        .unwrap_or(false)
}

pub fn is_script(p: &Path) -> bool {
    let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    n.ends_with(".bat") || n.ends_with(".cmd")
}

pub fn is_msi(p: &Path) -> bool {
    p.extension().map(|e| e.eq_ignore_ascii_case("msi")).unwrap_or(false)
}

fn is_program(p: &Path) -> bool {
    p.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false)
}

/// O nome diz que é um instalador ou um setup de primeira vez.
pub fn looks_like_setup(p: &Path) -> bool {
    is_msi(p) || tokens(stem(p)).iter().any(|x| SETUP_WORDS.contains(&x.as_str()))
}

/// Vem com o jogo mas nunca é o jogo: desinstalador, instalador, relator de falhas, runtime ou
/// ferramenta. Palavra que está no próprio nome do jogo não conta (Crash Team Racing).
pub fn never_the_game(rel: &Path, names: &[&str]) -> bool {
    let want: Vec<String> = names.iter().flat_map(|n| tokens(n)).collect();
    looks_like_setup(rel)
        || looks_like_tool(rel, names)
        || tokens(stem(rel)).iter().any(|x| !want.contains(x) && NOT_THE_GAME.iter().any(|n| x == n || (n.len() >= 5 && x.starts_with(n))))
}

/// O programa que tem de rodar antes do jogo, relativo a `dir`. Sem programa de jogo (`game`
/// None) é o instalador do próprio pacote; ao lado de um, só o setup feito para ele.
pub fn find_setup(dir: &Path, game: Option<&Path>) -> Option<PathBuf> {
    let mut msi: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && is_msi(p) && !looks_like_tool(Path::new(p.file_name().unwrap_or_default()), &[])).collect();
    msi.sort();
    if let Some(p) = msi.into_iter().next().and_then(|p| p.strip_prefix(dir).ok().map(Path::to_path_buf)) {
        return Some(p);
    }
    let game_t: Vec<String> = game.map(|g| tokens(stem(g))).unwrap_or_default();
    let mut best: Option<(usize, PathBuf)> = None;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if e.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                continue;
            }
            if p.is_dir() {
                if depth < 1 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if !(is_program(&p) || is_script(&p)) {
                continue;
            }
            let t = tokens(stem(&p));
            if !t.iter().any(|x| SETUP_WORDS.contains(&x.as_str())) || t.iter().any(|x| NOT_A_SETUP.iter().any(|n| x == n || x.starts_with("unins"))) {
                continue;
            }
            if game.is_some() {
                let only_setup = t.iter().all(|x| SETUP_WORDS.contains(&x.as_str()));
                let for_it = t.iter().filter(|x| !SETUP_WORDS.contains(&x.as_str())).all(|x| game_t.contains(x));
                if !only_setup && !for_it {
                    continue;
                }
            }
            if best.as_ref().map(|(b, _)| depth < *b).unwrap_or(true) {
                best = Some((depth, p));
            }
        }
    }
    best.and_then(|(_, p)| p.strip_prefix(dir).ok().map(Path::to_path_buf))
}

/// O programa de jogar, relativo a `dir`: o de nome mais parecido com o do jogo, perto do topo
/// e grande (o jogo costuma ser o maior programa da pasta). Nunca uma ferramenta: quando só
/// sobram ferramentas, `None`, e a pessoa é avisada em vez de uma ferramenta ser aberta.
pub fn find_exe(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    let mut want: Vec<String> = names.iter().flat_map(|n| tokens(n)).filter(|t| t.len() > 2 && t != "recomp" && t != "the").collect();
    // As iniciais também: VCSLauncher.exe é o de Vice City Stories.
    for n in names {
        let mut w = tokens(n);
        while w.last().map(|x| TAIL_WORDS.contains(&x.as_str())).unwrap_or(false) {
            w.pop();
        }
        if w.len() >= 2 {
            for skip_small in [false, true] {
                let a: String = w.iter().filter(|x| !(skip_small && SMALL_WORDS.contains(&x.as_str()))).filter_map(|x| x.chars().next()).collect();
                if a.len() >= 3 {
                    want.push(a);
                }
            }
        }
    }
    want.sort();
    want.dedup();
    let mut best: Option<(i64, PathBuf)> = None;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        // Em ordem: com a mesma nota, o resultado não muda de uma abertura para outra.
        let mut entries: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if e.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                continue;
            }
            if p.is_dir() {
                if depth < 4 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            let script = is_script(&p);
            if !script && !is_program(&p) {
                continue;
            }
            let st = stem(&p);
            let t = tokens(st);
            if t.iter().any(|x| !want.contains(x) && NOT_THE_GAME.iter().any(|n| x == n || (n.len() >= 5 && x.starts_with(n)))) {
                continue;
            }
            let squashed: String = st.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
            let named = want.iter().filter(|w| t.iter().any(|x| x == *w || (x.len() > 3 && w.starts_with(x.as_str())) || (w.len() > 3 && x.starts_with(w.as_str()))) || (w.len() >= 4 && squashed.contains(w.as_str()))).count() as i64;
            let launch = t.iter().any(|x| LAUNCH_WORDS.contains(&x.as_str()));
            let mut s;
            if script {
                if named == 0 || !launch || t.iter().any(|x| NOT_A_LAUNCH.contains(&x.as_str())) {
                    continue;
                }
                s = 44 - depth as i64 * 12 + named * 30 + 40;
            } else {
                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                s = (size.max(1) as f64).log2() as i64 * 2 - depth as i64 * 12 + named * 30;
                if named > 0 && t.iter().any(|x| x == "launcher" || x == "launch") {
                    s += 40;
                }
                if t.iter().any(|x| OLD_WORDS.contains(&x.as_str())) {
                    s -= 15;
                }
                if t.first().map(|x| QUICK_WORDS.contains(&x.as_str())).unwrap_or(false) {
                    s -= 10;
                }
                if t.last().map(|x| x == "cli" || x == "cmd" || x == "console").unwrap_or(false) {
                    s -= 25;
                }
            }
            if t.iter().any(|x| x == "recompiled" || x == "recomp") {
                s += 10;
            }
            if p.strip_prefix(dir).map(|r| looks_like_tool(r, names)).unwrap_or(false) {
                s -= 1000;
            }
            if best.as_ref().map(|(b, _)| s > *b).unwrap_or(true) {
                best = Some((s, p));
            }
        }
    }
    best.and_then(|(_, p)| p.strip_prefix(dir).ok().map(Path::to_path_buf)).filter(|r| !looks_like_tool(r, names))
}

/// O nome de um arquivo contra o nome que o perfil dá (sem distinguir caixa). `*` vale por
/// qualquer texto, para nomes que levam a versão ("Play Pokopia *.cmd").
pub fn name_fits(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.to_lowercase(), name.to_lowercase());
    if !p.contains('*') {
        return p == n;
    }
    let parts: Vec<&str> = p.split('*').collect();
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !n.starts_with(first) || n.len() < first.len() + last.len() || !n.ends_with(last) {
        return false;
    }
    let mut rest = &n[first.len()..n.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// Que instalador é, pelos nomes que o Inno Setup e o NSIS deixam no programa: "inno", "nsis",
/// ou "" para qualquer outra coisa (o próprio jogo, inclusive).
pub fn kind(exe: &Path) -> &'static str {
    use std::io::Read;
    let mut buf = vec![];
    if let Ok(f) = std::fs::File::open(exe) {
        let _ = f.take(24 << 20).read_to_end(&mut buf);
    }
    kind_of(&buf)
}

pub fn kind_of(bytes: &[u8]) -> &'static str {
    let has = |n: &[u8]| bytes.windows(n.len()).any(|w| w == n);
    if has(b"Inno Setup") {
        "inno"
    } else if has(b"Nullsoft Install") || has(b"NullsoftInst") {
        "nsis"
    } else {
        ""
    }
}

/// As opções que sugerem a pasta ao instalador: `/DIR="…"` do Inno, `/D=…` do NSIS (a última,
/// sem aspas). A pessoa ainda pode trocar na janela dele.
pub fn dir_args(kind: &str, dir: &Path) -> Vec<String> {
    match kind {
        "inno" => vec![format!("/DIR={}", dir.display())],
        "nsis" => vec![format!("/D={}", dir.display())],
        _ => Vec::new(),
    }
}

const GENERIC: [&str; 18] = ["recomp", "recompiled", "decomp", "decompiled", "port", "the", "launcher", "online", "edition", "native", "windows", "game", "x64", "x86", "bit", "version", "beta", "alpha"];

fn words(s: &str) -> Vec<String> {
    tokens(s).into_iter().filter(|t| (t.len() > 2 || (t.len() == 2 && t.chars().all(|c| c.is_ascii_digit()))) && !GENERIC.contains(&t.as_str())).collect()
}

/// O nome de um programa instalado é o deste jogo: todas as palavras dele estão nos nomes do
/// jogo, e em número bastante ("Madden NFL 08", não "Madden NFL 25").
fn is_ours(want: &[String], name: &str) -> bool {
    let have = words(name);
    if have.is_empty() || have.iter().any(|h| h.starts_with("unins")) {
        return false;
    }
    let hit = |h: &String| want.iter().any(|w| w == h || (h.len() > 3 && w.starts_with(h.as_str())) || (w.len() > 3 && h.starts_with(w.as_str())));
    let hits = have.iter().filter(|h| hit(h)).count();
    hits == have.len() && hits >= want.len().min(2)
}

/// Um programa instalado, como o Windows o lista em Configurações > Aplicativos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub nome: String,
    pub pasta: String,
    pub icone: String,
    pub desinstalar: String,
}

/// Os programas de uma chave de desinstalação (`colmeia\caminho\<cada um>`).
fn apps_em(colmeia: windows::Win32::System::Registry::HKEY, caminho: &str) -> Vec<App> {
    use crate::instalado_onde::{filhas, ler_texto};
    filhas(colmeia, caminho).into_iter().filter_map(|filha| {
        let chave = format!("{caminho}\\{filha}");
        let ler = |v: &str| ler_texto(colmeia, &chave, v).map(|s| s.trim().to_string()).unwrap_or_default();
        let app = App { nome: ler("DisplayName"), pasta: ler("InstallLocation"), icone: ler("DisplayIcon"), desinstalar: ler("UninstallString") };
        (!app.nome.is_empty()).then_some(app)
    }).collect()
}

/// DIRETO DO REGISTRO, em UTF-16: a saída do `reg query` vem na página do console (850 no
/// Windows em português), e as pastas com acento (`C:\Users\João\...`) chegavam estragadas
/// e nunca existiam.
fn installed_apps() -> Vec<App> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const CHAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const CHAVE_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    [(HKEY_CURRENT_USER, CHAVE), (HKEY_LOCAL_MACHINE, CHAVE), (HKEY_LOCAL_MACHINE, CHAVE_32)].into_iter().flat_map(|(c, k)| apps_em(c, k)).collect()
}

/// Onde um instalador pôs o jogo, pela lista de programas do Windows: a pasta que ele
/// registrou (ou a do ícone, ou a do desinstalador) e, nela, o `then_start` do perfil ou o
/// programa que as regras de `find_exe` escolhem. Nunca dentro de `ours` (a nossa pasta).
pub fn pick(list: &[App], names: &[&str], ours: &Path, then: Option<&Path>) -> Option<PathBuf> {
    let mut want: Vec<String> = names.iter().flat_map(|n| words(n)).collect();
    want.sort();
    want.dedup();
    let good = |p: &Path| {
        let low = p.to_string_lossy().to_lowercase();
        p.is_file() && (low.ends_with(".exe") || low.ends_with(".bat") || low.ends_with(".cmd")) && !p.starts_with(ours) && !looks_like_setup(p) && !stem(p).to_lowercase().starts_with("unins")
    };
    let from_path = |raw: &str| {
        let raw = raw.trim();
        let p = if let Some(r) = raw.strip_prefix('"') { r.split('"').next().unwrap_or("") } else { raw.split(',').next().unwrap_or("") };
        let p = PathBuf::from(p.trim());
        if p.is_file() { p.parent().map(Path::to_path_buf) } else { None }
    };
    for a in list.iter().filter(|a| is_ours(&want, &a.nome)) {
        let dir = Some(PathBuf::from(&a.pasta)).filter(|d| !d.as_os_str().is_empty() && d.is_dir()).or_else(|| from_path(&a.icone)).or_else(|| from_path(&a.desinstalar));
        let Some(dir) = dir else { continue };
        if dir.starts_with(ours) {
            continue;
        }
        if let Some(t) = then {
            if dir.join(t).is_file() {
                return Some(dir.join(t));
            }
        }
        if let Some(p) = find_exe(&dir, names).map(|r| dir.join(r)).filter(|p| good(p)) {
            return Some(p);
        }
    }
    None
}

pub fn installed_elsewhere(names: &[&str], ours: &Path, then: Option<&Path>) -> Option<PathBuf> {
    pick(&installed_apps(), names, ours, then)
}

fn search_into(name: &str) -> bool {
    !name.starts_with('.') && !TOOL_DIRS.contains(&name)
}

/// O programa que o instalador montou (o `then_start` do perfil), feito desde `since`, onde
/// quer que a pessoa tenha mandado instalar: nas pastas `near` e no topo de cada disco. Com
/// limite de tempo e de arquivos olhados.
pub fn find_built(file: &str, since: SystemTime, near: &[PathBuf]) -> Option<PathBuf> {
    let since = since.checked_sub(std::time::Duration::from_secs(120)).unwrap_or(since);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(12);
    let mut roots: Vec<(PathBuf, usize)> = near.iter().map(|p| (p.clone(), 4)).collect();
    let discos: Vec<PathBuf> = (b'C'..=b'Z').map(|l| PathBuf::from(format!("{}:\\", l as char))).filter(|d| d.is_dir()).collect();
    for d in &discos {
        for pf in ["Program Files", "Program Files (x86)"] {
            roots.push((d.join(pf), 2));
        }
    }
    for d in discos {
        roots.push((d, 3));
    }
    let skip = ["windows", "program files", "program files (x86)", "programdata", "$recycle.bin", "system volume information", "appdata", "node_modules", ".git"];
    let mut seen = std::collections::HashSet::new();
    let mut looked = 0usize;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for (root, depth) in roots {
        let mut stack = vec![(root, 0usize)];
        while let Some((dir, d)) = stack.pop() {
            if std::time::Instant::now() > until || looked > 400_000 {
                return best.map(|b| b.1);
            }
            if !seen.insert(dir.to_string_lossy().to_lowercase()) {
                continue;
            }
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                looked += 1;
                let name = e.file_name().to_string_lossy().to_lowercase();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    if d < depth && !skip.contains(&name.as_str()) && search_into(&name) {
                        stack.push((e.path(), d + 1));
                    }
                } else if name_fits(file, &name) {
                    let made = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                    if made >= since && best.as_ref().map(|b| made > b.0).unwrap_or(true) {
                        best = Some((made, e.path()));
                    }
                }
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-achar-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn por(d: &Path, rel: &str, bytes: usize) {
        let p = d.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn as_palavras_separam_o_camel_case() {
        assert_eq!(tokens("Zelda64Recompiled"), vec!["zelda64", "recompiled"]);
        assert_eq!(tokens("BotWRecomp"), vec!["bot", "w", "recomp"]);
        assert_eq!(tokens("MaddenNFL08-Setup"), vec!["madden", "nfl08", "setup"]);
    }

    /// O caso que fazia a aba dizer "Instalado": a regra antiga pegava o maior parecido.
    #[test]
    fn nem_instalador_nem_ferramenta_nem_servidor_sao_o_jogo() {
        let d = pasta("jogo");
        por(&d, "NightWatchSettings.exe", 900_000);
        por(&d, "NightWatch.exe", 400_000);
        por(&d, "NightWatch-Setup.exe", 5_000_000);
        por(&d, "unins000.exe", 3_000_000);
        por(&d, "NightWatchServer.exe", 2_000_000);
        por(&d, "tools/NightWatchPacker.exe", 9_000_000);
        por(&d, "redist/vc_redist.x64.exe", 25_000_000);
        assert_eq!(find_exe(&d, &["Night Watch Recomp"]).as_deref(), Some(Path::new("NightWatch.exe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn so_ferramentas_nao_da_jogo_nenhum() {
        let d = pasta("ferramentas");
        por(&d, "bin/ninja.exe", 600_000);
        por(&d, "bin/cmake.exe", 900_000);
        por(&d, "Jogo-Setup.exe", 4_000_000);
        assert_eq!(find_exe(&d, &["Jogo"]), None);
        // E o instalador do pacote é achado como setup, não como jogo.
        assert_eq!(find_setup(&d, None).as_deref(), Some(Path::new("Jogo-Setup.exe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_launcher_do_jogo_e_as_iniciais_ganham() {
        let d = pasta("launcher");
        por(&d, "engine.exe", 30_000_000);
        por(&d, "VCSLauncher.exe", 300_000);
        assert_eq!(find_exe(&d, &["Vice City Stories PC Port"]).as_deref(), Some(Path::new("VCSLauncher.exe")));
        // Palavra do próprio nome não desclassifica: Crash Team Racing não é relator de falhas.
        let d2 = pasta("crash");
        por(&d2, "CrashTeamRacing.exe", 1_000_000);
        por(&d2, "crashpad_handler.exe", 2_000_000);
        assert_eq!(find_exe(&d2, &["Crash Team Racing"]).as_deref(), Some(Path::new("CrashTeamRacing.exe")));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn o_setup_ao_lado_do_jogo_so_vale_se_for_dele() {
        let d = pasta("setup");
        por(&d, "Tenkaichi3Decomp.exe", 1_000_000);
        por(&d, "Tenkaichi3Decomp-setup.exe", 500_000);
        por(&d, "BotW-Native-Setup.exe", 500_000);
        por(&d, "vc_redist_setup.exe", 500_000);
        assert_eq!(find_setup(&d, Some(Path::new("Tenkaichi3Decomp.exe"))).as_deref(), Some(Path::new("Tenkaichi3Decomp-setup.exe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nomes_com_versao_casam() {
        assert!(name_fits("Play Pokopia *.cmd", "play pokopia 1.2.cmd"));
        assert!(name_fits("totk.exe", "TotK.exe"));
        assert!(!name_fits("Play Pokopia *.cmd", "Pokopia.cmd"));
    }

    #[test]
    fn o_instalador_e_reconhecido_pelo_conteudo() {
        assert_eq!(kind_of(b"MZ....Inno Setup Setup Data (6.2.0)...."), "inno");
        assert_eq!(kind_of(b"MZ....Nullsoft Install System v3.08...."), "nsis");
        assert_eq!(kind_of(b"MZ....um jogo qualquer...."), "");
    }

    #[test]
    fn o_jogo_instalado_em_outro_lugar_sai_da_lista_do_windows() {
        let d = pasta("instalado");
        por(&d, "MaddenNFL08.exe", 2_000_000);
        por(&d, "unins000.exe", 3_000_000);
        let lista = vec![
            App { nome: "Madden NFL 25".into(), pasta: std::env::temp_dir().to_string_lossy().into_owned(), ..Default::default() },
            App { nome: "Madden NFL 08".into(), pasta: d.to_string_lossy().into_owned(), ..Default::default() },
        ];
        let nomes = ["Madden NFL 08 Recompiled"];
        assert_eq!(pick(&lista, &nomes, Path::new(r"Z:\nossa"), None), Some(d.join("MaddenNFL08.exe")));
        // O que está na nossa própria pasta não conta como "instalado em outro lugar".
        assert_eq!(pick(&lista, &nomes, &d, None), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A lista do Windows lida direto do registro: a pasta com acento chega inteira (o
    /// `reg query` a entregava na página 850, estragada).
    #[test]
    fn a_lista_do_windows_guarda_os_acentos() {
        use windows::Win32::System::Registry::HKEY_CURRENT_USER;
        let raiz = format!(r"Software\VitrineTesteAchar{}", std::process::id());
        let chave = format!(r"HKCU\{raiz}\Jogo");
        let reg = |args: &[&str]| std::process::Command::new("reg").args(args).output().unwrap();
        assert!(reg(&["add", &chave, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Jogo da Ação", "/f"]).status.success());
        assert!(reg(&["add", &chave, "/v", "InstallLocation", "/t", "REG_SZ", "/d", r"C:\Users\João\Ação", "/f"]).status.success());
        reg(&["add", &format!(r"HKCU\{raiz}\SemNome"), "/f"]);
        let apps = apps_em(HKEY_CURRENT_USER, &raiz);
        reg(&["delete", &format!(r"HKCU\{raiz}"), "/f"]);
        assert_eq!(apps, [App { nome: "Jogo da Ação".into(), pasta: r"C:\Users\João\Ação".into(), ..Default::default() }]);
    }
}
