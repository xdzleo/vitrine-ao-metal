//! JOGOS SEMPRE EM TELA CHEIA, OCUPANDO A TELA INTEIRA.
//!
//! Três defeitos diferentes deixam um jogo cortado, pequeno ou numa janela, e
//! cada um tem o seu remédio. Nenhum deles depende de o jogo ser conhecido:
//!
//! 1. ESCALA DO WINDOWS. Com a tela em 125% ou 150%, um executável que não se
//!    declara ciente de DPI recebe coordenadas "virtuais" e a imagem sai na
//!    parte de cima à esquerda, cortada (Batman: Arkham Asylum em 2560×1440 a
//!    150%). A marca `HIGHDPIAWARE` nas camadas de compatibilidade do usuário
//!    — a mesma da aba Compatibilidade, "Substituir dimensionamento: Aplicativo"
//!    — desliga essa virtualização. Só vai para executáveis que NÃO declaram
//!    DPI no manifesto, e nunca por cima de uma escolha de DPI que já exista.
//!
//! 2. RESOLUÇÃO SALVA QUE NÃO É A DA TELA. O jogo guarda 1680×1050 (16:10) e o
//!    monitor é 2560×1440: em tela cheia exclusiva ele troca o modo do monitor
//!    e a imagem sai cortada ou com faixas. Antes de abrir, a resolução salva
//!    vira a nativa nos três motores que guardam isso em lugar conhecido:
//!    Unreal 3 (`<X>Game\Config\<X>Engine.ini` em Documentos), Unreal 4/5
//!    (`GameUserSettings.ini`) e Unity (registro do usuário). Modo janela vira
//!    tela cheia. Cada arquivo tocado ganha uma cópia `.vitrine.bak` uma vez.
//!
//! 3. JOGO EM JANELA COM BORDA. Depois que a janela do jogo aparece, se ela tem
//!    barra de título ou borda e não cobre o monitor, perde a borda e passa a
//!    ocupar o monitor inteiro (tela cheia sem bordas). Janela sem borda menor
//!    que a tela (abertura, splash) não é tocada; tela cheia exclusiva também não.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/// A opção "Jogos sempre em tela cheia". Lida pela sessão de jogo, escrita pela UI.
static LIGADA: AtomicBool = AtomicBool::new(true);

pub fn ligar(sim: bool) {
    LIGADA.store(sim, Ordering::Release);
}
pub fn ligada() -> bool {
    LIGADA.load(Ordering::Acquire)
}

fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine")
}

// ---------------------------------------------------------------- 1. DPI

const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
/// Qualquer escolha de DPI já feita (pela pessoa ou por nós) é respeitada.
const DPI: [&str; 3] = ["HIGHDPIAWARE", "DPIUNAWARE", "GDIDPISCALING"];

/// O valor novo das camadas com a marca de DPI, ou `None` se não precisa mudar.
fn com_dpi(atual: Option<&str>) -> Option<String> {
    let atual = atual.unwrap_or("").trim();
    if atual.split_whitespace().any(|t| DPI.iter().any(|d| t.eq_ignore_ascii_case(d))) {
        return None;
    }
    if atual.is_empty() {
        return Some("~ HIGHDPIAWARE".into());
    }
    Some(format!("{atual} HIGHDPIAWARE"))
}

/// O valor sem a nossa marca. Vazio (ou só o `~`) quer dizer apagar o valor.
fn sem_dpi(atual: &str) -> String {
    let resto: Vec<&str> = atual.split_whitespace().filter(|t| !t.eq_ignore_ascii_case("HIGHDPIAWARE")).collect();
    if resto.iter().all(|t| *t == "~") { String::new() } else { resto.join(" ") }
}

/// O manifesto declara que o programa cuida do DPI sozinho.
fn manifesto_ciente(texto: &str) -> bool {
    let t: String = texto.to_ascii_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let valor = |tag: &str| t.split(&format!("{tag}>")).skip(1).map(|v| v.split('<').next().unwrap_or("").to_string()).collect::<Vec<_>>();
    valor("dpiaware").iter().any(|v| v.starts_with("true") || v.starts_with("permonitor"))
        || valor("dpiawareness").iter().any(|v| v.contains("permonitor") || v.contains("system"))
}

fn manifesto(exe: &Path) -> Option<String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        let modulo = LoadLibraryExW(&HSTRING::from(exe.as_os_str()), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).ok()?;
        let mut texto = None;
        for id in [1usize, 2] {
            let recurso = FindResourceW(modulo, PCWSTR(id as *const u16), PCWSTR(24 as *const u16));
            if recurso.is_invalid() {
                continue;
            }
            let tamanho = SizeofResource(modulo, recurso) as usize;
            if let Ok(global) = LoadResource(modulo, recurso) {
                let p = LockResource(global) as *const u8;
                if !p.is_null() && tamanho > 0 {
                    texto = Some(String::from_utf8_lossy(std::slice::from_raw_parts(p, tamanho)).into_owned());
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::FreeLibrary(modulo);
        texto
    }
}

fn ler_layer(exe: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut buffer = vec![0u16; 1024];
        let mut bytes = (buffer.len() * 2) as u32;
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(LAYERS), &HSTRING::from(exe), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr() as *mut _), Some(&mut bytes))
            .ok()
            .ok()?;
        let fim = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..fim]))
    }
}

/// Grava (ou, com valor vazio, apaga) a camada de um executável.
fn gravar_layer(exe: &str, valor: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut chave = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(LAYERS), 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut chave, None).is_err() {
            return false;
        }
        let nome = HSTRING::from(exe);
        let certo = if valor.is_empty() {
            RegDeleteValueW(chave, &nome).is_ok()
        } else {
            let largo: Vec<u16> = valor.encode_utf16().chain(std::iter::once(0)).collect();
            let dados = std::slice::from_raw_parts(largo.as_ptr() as *const u8, largo.len() * 2);
            RegSetValueExW(chave, &nome, 0, REG_SZ, Some(dados)).is_ok()
        };
        let _ = RegCloseKey(chave);
        certo
    }
}

fn lista_marcados() -> PathBuf {
    pasta().join("tela-cheia-dpi.txt")
}

/// Marca um executável para o Windows não aplicar a escala nele. Devolve se marcou.
pub fn marcar_dpi(exe: &Path) -> bool {
    if !exe.is_file() {
        return false;
    }
    let caminho = exe.to_string_lossy().to_string();
    let Some(novo) = com_dpi(ler_layer(&caminho).as_deref()) else { return false };
    if manifesto(exe).is_some_and(|m| manifesto_ciente(&m)) {
        return false;
    }
    if !gravar_layer(&caminho, &novo) {
        return false;
    }
    // A lista é o que desfaz: desligar a opção tira só as marcas que a Vitrine pôs.
    /* ACRESCENTADA NO FIM, NUNCA REESCRITA: lida como vazia (arquivo preso por um
     * instante) e regravada, a lista perdia os outros executáveis, e desligar a opção
     * deixava a marca neles para sempre. Repetida não faz mal (`desmarcar_todos`). */
    let lista = lista_marcados();
    let _ = std::fs::create_dir_all(pasta());
    let ja_tem = std::fs::read(&lista).is_ok_and(|b| String::from_utf8_lossy(&b).lines().any(|l| l.trim().eq_ignore_ascii_case(&caminho)));
    if !ja_tem {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&lista) {
            let _ = writeln!(f, "{caminho}");
        }
    }
    eprintln!("tela cheia: escala do Windows desligada para {caminho}");
    true
}

/// Desligar a opção: as marcas de DPI que a Vitrine pôs saem.
pub fn desmarcar_todos() {
    let lista = lista_marcados();
    let Ok(texto) = std::fs::read_to_string(&lista) else { return };
    for exe in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(atual) = ler_layer(exe) {
            gravar_layer(exe, &sem_dpi(&atual));
        }
    }
    let _ = std::fs::remove_file(lista);
}

/// Nome de executável que não é o jogo: instaladores, launchers, relatórios de erro.
fn auxiliar(nome: &str) -> bool {
    const FORA: [&str; 21] = [
        "launcher", "setup", "unins", "redist", "crash", "report", "vcredist", "vc_", "dxsetup", "prereq", "easyanticheat", "battleye",
        "beservice", "dotnet", "helper", "updater", "cefprocess", "webhelper", "installer", "touchup", "shadercompile",
    ];
    let nome = nome.to_ascii_lowercase();
    FORA.iter().any(|f| nome.contains(f))
}

/// Os executáveis de jogo de uma instalação, até quatro pastas abaixo.
fn executaveis(raiz: &Path) -> Vec<PathBuf> {
    let mut achados = Vec::new();
    let mut fila = vec![(raiz.to_path_buf(), 0u8)];
    while let Some((dir, nivel)) = fila.pop() {
        let Ok(itens) = std::fs::read_dir(&dir) else { continue };
        for item in itens.flatten() {
            let p = item.path();
            let Ok(tipo) = item.file_type() else { continue };
            let nome = item.file_name().to_string_lossy().to_string();
            if tipo.is_dir() {
                // Pastas de redistribuíveis e de anti-cheat não têm o jogo.
                if nivel < 4 && !auxiliar(&nome) && !nome.starts_with('_') && !nome.eq_ignore_ascii_case("redist") {
                    fila.push((p, nivel + 1));
                }
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && !auxiliar(&nome)
                && item.metadata().is_ok_and(|m| m.len() >= 1_000_000)
            {
                achados.push(p);
            }
        }
        if achados.len() >= 40 {
            break;
        }
    }
    achados
}

/// A pasta da instalação a partir do executável: sobe `Binaries\Win64` e afins.
pub fn raiz_do_exe(exe: &Path) -> PathBuf {
    let mut dir = exe.parent().unwrap_or(exe).to_path_buf();
    for _ in 0..3 {
        let nome = dir.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !matches!(nome.as_str(), "win64" | "win32" | "binaries" | "x64" | "x86" | "bin" | "bin64") {
            break;
        }
        let Some(pai) = dir.parent() else { break };
        dir = pai.to_path_buf();
    }
    dir
}

// ------------------------------------------------- 2. resolução salva

/// Lê um .ini guardando a codificação (UTF-16 com BOM, UTF-8 com BOM ou 8 bits).
fn ler_ini(p: &Path) -> Option<(String, &'static str)> {
    let b = std::fs::read(p).ok()?;
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some((String::from_utf16_lossy(&u), "utf16"));
    }
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some((String::from_utf8_lossy(&b[3..]).into_owned(), "utf8bom"));
    }
    match String::from_utf8(b.clone()) {
        Ok(s) => Some((s, "utf8")),
        Err(_) => Some((b.iter().map(|&c| c as char).collect(), "latin1")),
    }
}

fn gravar_ini(p: &Path, texto: &str, cod: &str) -> bool {
    let bytes = match cod {
        "utf16" => [0xFF, 0xFE].into_iter().chain(texto.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        "utf8bom" => [0xEF, 0xBB, 0xBF].into_iter().chain(texto.bytes()).collect(),
        "latin1" => texto.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect(),
        _ => texto.as_bytes().to_vec(),
    };
    let copia = p.with_extension(format!("{}.vitrine.bak", p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()));
    if !copia.exists() {
        let _ = std::fs::copy(p, &copia);
    }
    std::fs::write(p, bytes).is_ok()
}

/// Troca valores de chaves de um .ini. `secao` vazia vale para o arquivo todo.
/// `regra` recebe a chave e o valor atual e devolve o novo, se mudar.
fn editar_ini(texto: &str, secao: &str, regra: impl Fn(&str, &str) -> Option<String>) -> Option<String> {
    let eol = if texto.contains("\r\n") { "\r\n" } else { "\n" };
    let mut dentro = secao.is_empty();
    let mut mudou = false;
    let linhas: Vec<String> = texto
        .split(eol)
        .map(|linha| {
            let t = linha.trim();
            if t.starts_with('[') {
                dentro = secao.is_empty() || t.eq_ignore_ascii_case(secao);
                return linha.to_string();
            }
            if dentro {
                if let Some((k, v)) = linha.split_once('=') {
                    if let Some(novo) = regra(k.trim(), v.trim()) {
                        if novo != v.trim() {
                            mudou = true;
                            return format!("{}={novo}", k.trim());
                        }
                    }
                }
            }
            linha.to_string()
        })
        .collect();
    mudou.then(|| linhas.join(eol))
}

/// Unreal 3: `[SystemSettings]` com ResX/ResY e Fullscreen.
fn regra_ue3(w: u32, h: u32) -> impl Fn(&str, &str) -> Option<String> {
    move |k, v| match k.to_ascii_lowercase().as_str() {
        "resx" => Some(w.to_string()),
        "resy" => Some(h.to_string()),
        "fullscreen" if v.eq_ignore_ascii_case("false") => Some("True".into()),
        _ => None,
    }
}

/// Unreal 4/5: GameUserSettings. Modo 2 (janela) vira 1 (tela cheia sem bordas).
fn regra_ue4(w: u32, h: u32) -> impl Fn(&str, &str) -> Option<String> {
    move |k, v| match k.to_ascii_lowercase().as_str() {
        "resolutionsizex" | "lastuserconfirmedresolutionsizex" | "desiredscreenwidth" => Some(w.to_string()),
        "resolutionsizey" | "lastuserconfirmedresolutionsizey" | "desiredscreenheight" => Some(h.to_string()),
        "fullscreenmode" | "lastconfirmedfullscreenmode" | "preferredfullscreenmode" if v == "2" => Some("1".into()),
        _ => None,
    }
}

fn aplicar_ini(p: &Path, secao: &str, regra: impl Fn(&str, &str) -> Option<String>, feito: &mut Vec<String>) {
    let Some((texto, cod)) = ler_ini(p) else { return };
    if let Some(novo) = editar_ini(&texto, secao, regra) {
        if gravar_ini(p, &novo, cod) {
            feito.push(p.display().to_string());
        }
    }
}

fn documentos() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents"))
}

/// Pastas com esse nome em Documentos, até três níveis (Editora\Jogo\XGame).
fn achar_em_documentos(nome: &str) -> Vec<PathBuf> {
    let Some(docs) = documentos() else { return Vec::new() };
    let mut achados = Vec::new();
    let mut fila = vec![(docs, 0u8)];
    while let Some((dir, nivel)) = fila.pop() {
        let Ok(itens) = std::fs::read_dir(&dir) else { continue };
        for item in itens.flatten() {
            if !item.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let p = item.path();
            if item.file_name().to_string_lossy().eq_ignore_ascii_case(nome) && p.join("Config").is_dir() {
                achados.push(p);
            } else if nivel < 3 {
                fila.push((p, nivel + 1));
            }
        }
    }
    achados
}

fn unreal3(raiz: &Path, w: u32, h: u32, feito: &mut Vec<String>) {
    let Ok(itens) = std::fs::read_dir(raiz) else { return };
    for item in itens.flatten() {
        let nome = item.file_name().to_string_lossy().to_string();
        let baixo = nome.to_ascii_lowercase();
        if !(baixo.ends_with("game") && baixo.len() > 4 && item.path().join("Config").is_dir()) {
            continue;
        }
        for dir in achar_em_documentos(&nome) {
            let Ok(cfgs) = std::fs::read_dir(dir.join("Config")) else { continue };
            for cfg in cfgs.flatten() {
                let n = cfg.file_name().to_string_lossy().to_ascii_lowercase();
                if n.ends_with("engine.ini") && !n.starts_with("default") {
                    aplicar_ini(&cfg.path(), "[SystemSettings]", regra_ue3(w, h), feito);
                }
            }
        }
    }
}

/// O nome do projeto Unreal 4/5: `Projeto-Win64-Shipping.exe` ou a pasta com Binaries.
fn projetos_unreal(raiz: &Path, exes: &[PathBuf]) -> Vec<String> {
    let mut nomes: Vec<String> = exes
        .iter()
        .filter_map(|e| {
            let n = e.file_stem()?.to_string_lossy().to_string();
            let i = n.to_ascii_lowercase().find("-win64-")?;
            Some(n[..i].to_string())
        })
        .collect();
    if let Ok(itens) = std::fs::read_dir(raiz) {
        for item in itens.flatten() {
            if item.path().join("Binaries").is_dir() && item.path().join("Content").is_dir() {
                nomes.push(item.file_name().to_string_lossy().to_string());
            }
        }
    }
    nomes.sort();
    nomes.dedup();
    nomes
}

fn unreal4(raiz: &Path, exes: &[PathBuf], w: u32, h: u32, feito: &mut Vec<String>) {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let jogos = documentos().map(|d| d.join("My Games"));
    for projeto in projetos_unreal(raiz, exes) {
        for base in [local.clone(), jogos.clone()].into_iter().flatten() {
            for plataforma in ["Windows", "WindowsNoEditor", "WinGDK"] {
                let p = base.join(&projeto).join("Saved").join("Config").join(plataforma).join("GameUserSettings.ini");
                if p.is_file() {
                    aplicar_ini(&p, "", regra_ue4(w, h), feito);
                }
            }
        }
    }
}

/// Unity: `<Jogo>_Data\app.info` diz a empresa e o produto; a tela fica em
/// `HKCU\Software\<empresa>\<produto>`, em valores com um sufixo de hash.
fn unity(raiz: &Path, exes: &[PathBuf], w: u32, h: u32, feito: &mut Vec<String>) {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Registry::*;
    let mut infos: Vec<PathBuf> = exes
        .iter()
        .filter_map(|e| Some(e.parent()?.join(format!("{}_Data", e.file_stem()?.to_string_lossy())).join("app.info")))
        .filter(|p| p.is_file())
        .collect();
    if let Ok(itens) = std::fs::read_dir(raiz) {
        infos.extend(itens.flatten().map(|i| i.path().join("app.info")).filter(|p| p.is_file()));
    }
    infos.sort();
    infos.dedup();
    for info in infos {
        let Ok(texto) = std::fs::read_to_string(&info) else { continue };
        let mut l = texto.lines().map(str::trim);
        let (Some(empresa), Some(produto)) = (l.next(), l.next()) else { continue };
        if empresa.is_empty() || produto.is_empty() {
            continue;
        }
        let sub = format!(r"Software\{empresa}\{produto}");
        unsafe {
            let mut chave = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(sub.as_str()), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut chave).is_err() {
                continue;
            }
            let mut mudou = false;
            let mut i = 0;
            loop {
                let mut nome = vec![0u16; 512];
                let mut n = nome.len() as u32;
                let mut tipo = 0u32;
                let mut valor = 0u32;
                let mut tamanho = 4u32;
                let r = RegEnumValueW(chave, i, PWSTR(nome.as_mut_ptr()), &mut n, None, Some(&mut tipo), Some(&mut valor as *mut u32 as *mut u8), Some(&mut tamanho));
                i += 1;
                if r == windows::Win32::Foundation::ERROR_NO_MORE_ITEMS {
                    break;
                }
                if r.is_err() || tipo != REG_DWORD.0 {
                    continue;
                }
                let nome = String::from_utf16_lossy(&nome[..n as usize]);
                let baixo = nome.to_ascii_lowercase();
                let novo = if baixo.starts_with("screenmanager resolution width") {
                    Some(w)
                } else if baixo.starts_with("screenmanager resolution height") {
                    Some(h)
                } else if baixo.starts_with("screenmanager fullscreen mode") && valor == 3 {
                    Some(1) // janela → tela cheia em janela, a que ocupa o monitor
                } else if baixo.starts_with("screenmanager is fullscreen mode") && valor == 0 {
                    Some(1)
                } else {
                    None
                };
                if let Some(novo) = novo.filter(|&v| v != valor) {
                    if RegSetValueExW(chave, &HSTRING::from(nome.as_str()), 0, REG_DWORD, Some(&novo.to_le_bytes())).is_ok() {
                        mudou = true;
                    }
                }
            }
            let _ = RegCloseKey(chave);
            if mudou {
                feito.push(format!("HKCU\\{sub}"));
            }
        }
    }
}

/// Antes de abrir o jogo: marca os executáveis e corrige a resolução salva.
/// `raiz` é a pasta da instalação; `alvo`, o executável aberto, se for um.
pub fn preparar(raiz: &Path, alvo: Option<&Path>, nativa: (u32, u32)) {
    if !ligada() || !raiz.is_dir() {
        return;
    }
    let mut exes = executaveis(raiz);
    if let Some(a) = alvo {
        if !exes.iter().any(|e| e == a) {
            exes.push(a.to_path_buf());
        }
    }
    for exe in &exes {
        marcar_dpi(exe);
    }
    let (w, h) = nativa;
    if w < 640 || h < 480 {
        return;
    }
    let mut feito = Vec::new();
    unreal3(raiz, w, h, &mut feito);
    unreal4(raiz, &exes, w, h, &mut feito);
    unity(raiz, &exes, w, h, &mut feito);
    for f in feito {
        eprintln!("tela cheia: resolução salva corrigida para {w}×{h} em {f}");
    }
}

// --------------------------------------------- 3. janela com borda

#[derive(Debug, PartialEq, Eq)]
pub enum Ajuste {
    /// Já cobre o monitor (tela cheia exclusiva ou sem bordas).
    Cheia,
    /// Não é o caso de mexer agora (minimizada, sem borda, pequena demais).
    Ignorada,
    /// Perdeu a borda e passou a ocupar o monitor.
    Ajustou,
}

/// A tela do console, com "jogos sempre nesta tela": é nela que a janela com
/// borda vira tela cheia, mesmo que tenha aberto na outra. `None`: na tela onde
/// a janela está.
static TELA: std::sync::Mutex<Option<(i32, i32, i32, i32)>> = std::sync::Mutex::new(None);

pub fn definir_tela(tela: Option<windows::Win32::Foundation::RECT>) {
    if let Ok(mut t) = TELA.lock() {
        *t = tela.map(|r| (r.left, r.top, r.right, r.bottom));
    }
}

fn tela_do_console() -> Option<windows::Win32::Foundation::RECT> {
    let (left, top, right, bottom) = (*TELA.lock().ok()?)?;
    (right > left && bottom > top).then_some(windows::Win32::Foundation::RECT { left, top, right, bottom })
}

/// A resolução da tela onde o jogo vai abrir: a do console com "jogos sempre nesta tela"; sem
/// a opção, a principal do Windows, que é onde ele nasce. Com a TV 4K no console e o monitor
/// 1080p como principal, o jogo era gravado em 4K para abrir no monitor.
pub fn nativa() -> (u32, u32) {
    let modo = if tela_do_console().is_some() { crate::display_mode::current() } else { crate::display_mode::principal() };
    modo.map(|m| (m.width, m.height)).unwrap_or((0, 0))
}

/// Uma janela comum (com título ou borda) que não cobre o monitor. `cobre` vem
/// de `monitors::covers`: maximizada com a barra de título à vista não cobre.
fn precisa(janela: (i32, i32, i32, i32), cobre: bool, com_borda: bool) -> bool {
    let (l, t, r, b) = janela;
    com_borda && !cobre && r - l >= 480 && b - t >= 270
}

/// # Safety
/// `hwnd` pode ser de outro processo; nada aqui espera por ele.
pub unsafe fn ajustar(hwnd: windows::Win32::Foundation::HWND) -> Ajuste {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return Ajuste::Ignorada;
    }
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() || r.right <= r.left || r.bottom <= r.top {
        return Ajuste::Ignorada;
    }
    let estilo = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    if estilo & WS_CHILD.0 != 0 {
        return Ajuste::Ignorada;
    }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return Ajuste::Ignorada;
    }
    let m = info.rcMonitor;
    let com_borda = estilo & WS_CAPTION.0 == WS_CAPTION.0 || estilo & WS_THICKFRAME.0 != 0;
    let cobre = crate::monitors::covers(r, crate::monitors::client_on_screen(hwnd), m);
    if !precisa((r.left, r.top, r.right, r.bottom), cobre, com_borda) {
        return if cobre { Ajuste::Cheia } else { Ajuste::Ignorada };
    }
    // Maximizada, o Windows a prende na área de trabalho: restaura e volta no próximo passo.
    if IsZoomed(hwnd).as_bool() {
        let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        return Ajuste::Ajustou;
    }
    /* NA TELA DO CONSOLE: o jogo que abriu numa janela com borda na outra tela
     * vem para a do console já em tela cheia. (Cobrindo a outra tela ele fica:
     * pode ser exclusiva, ver `monitors::levar_jogo`.) */
    let m = tela_do_console().unwrap_or(m);
    let tirar = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
    SetWindowLongPtrW(hwnd, GWL_STYLE, (estilo & !tirar) as isize);
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let tirar_ex = WS_EX_DLGMODALFRAME.0 | WS_EX_CLIENTEDGE.0 | WS_EX_STATICEDGE.0 | WS_EX_WINDOWEDGE.0;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex & !tirar_ex) as isize);
    // Assíncrono: um jogo travado não pode travar a sessão.
    let _ = SetWindowPos(
        hwnd,
        HWND_TOP,
        m.left,
        m.top,
        m.right - m.left,
        m.bottom - m.top,
        SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
    );
    Ajuste::Ajustou
}

/// A guarda da sessão: no máximo três ajustes por janela. Um jogo que insiste
/// em voltar para a janela (a pessoa escolheu isso no menu dele) ganha a disputa.
#[derive(Default)]
pub struct Guarda {
    vezes: HashMap<isize, u8>,
}

impl Guarda {
    pub fn conferir(&mut self, hwnd: windows::Win32::Foundation::HWND) {
        if !ligada() {
            return;
        }
        let vezes = self.vezes.entry(hwnd.0 as isize).or_default();
        if *vezes >= 3 {
            return;
        }
        if unsafe { ajustar(hwnd) } == Ajuste::Ajustou {
            *vezes += 1;
            eprintln!("tela cheia: janela do jogo sem borda, ocupando o monitor ({}ª vez)", vezes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marca_de_dpi_respeita_o_que_ja_existe() {
        assert_eq!(com_dpi(None).as_deref(), Some("~ HIGHDPIAWARE"));
        assert_eq!(com_dpi(Some("RUNASADMIN")).as_deref(), Some("RUNASADMIN HIGHDPIAWARE"));
        assert_eq!(com_dpi(Some("~ WIN7RTM")).as_deref(), Some("~ WIN7RTM HIGHDPIAWARE"));
        // Uma escolha de DPI feita pela pessoa fica.
        assert_eq!(com_dpi(Some("~ DPIUNAWARE")), None);
        assert_eq!(com_dpi(Some("~ GDIDPISCALING DPIUNAWARE")), None);
        assert_eq!(com_dpi(Some("HIGHDPIAWARE")), None);
    }

    #[test]
    fn desmarcar_tira_so_a_marca() {
        assert_eq!(sem_dpi("~ HIGHDPIAWARE"), "");
        assert_eq!(sem_dpi("RUNASADMIN HIGHDPIAWARE"), "RUNASADMIN");
        assert_eq!(sem_dpi("~ WIN7RTM HIGHDPIAWARE"), "~ WIN7RTM");
    }

    #[test]
    fn manifesto_que_cuida_do_dpi_nao_ganha_marca() {
        assert!(manifesto_ciente("<dpiAware>true</dpiAware>"));
        assert!(manifesto_ciente("<dpiAware xmlns=\"x\">True/PM</dpiAware>".replace(" xmlns=\"x\"", "").as_str()));
        assert!(manifesto_ciente("<dpiAwareness>PerMonitorV2, PerMonitor</dpiAwareness>"));
        assert!(!manifesto_ciente("<dpiAware>false</dpiAware>"));
        assert!(!manifesto_ciente("<dpiAwareness>unaware</dpiAwareness>"));
        assert!(!manifesto_ciente("<requestedExecutionLevel level=\"asInvoker\"/>"));
    }

    #[test]
    fn unreal3_corrige_so_a_secao_da_tela() {
        let ini = "[Engine.Engine]\r\nResX=1\r\n[SystemSettings]\r\nFullscreen=False\r\nResX=1680\r\nResY=1050\r\n[SystemSettingsEditor]\r\nResX=960\r\n";
        let novo = editar_ini(ini, "[SystemSettings]", regra_ue3(2560, 1440)).unwrap();
        assert_eq!(novo, "[Engine.Engine]\r\nResX=1\r\n[SystemSettings]\r\nFullscreen=True\r\nResX=2560\r\nResY=1440\r\n[SystemSettingsEditor]\r\nResX=960\r\n");
        // Já na nativa e em tela cheia: nada a gravar.
        assert!(editar_ini(&novo, "[SystemSettings]", regra_ue3(2560, 1440)).is_none());
    }

    #[test]
    fn unreal4_leva_a_janela_para_tela_cheia_e_mantem_a_exclusiva() {
        let ini = "[/Script/Engine.GameUserSettings]\nResolutionSizeX=1280\nResolutionSizeY=720\nFullscreenMode=2\nLastConfirmedFullscreenMode=0\nbUseVSync=False\n";
        let novo = editar_ini(ini, "", regra_ue4(3840, 2160)).unwrap();
        assert!(novo.contains("ResolutionSizeX=3840\nResolutionSizeY=2160\nFullscreenMode=1\nLastConfirmedFullscreenMode=0\nbUseVSync=False"));
    }

    #[test]
    fn so_janela_com_borda_que_nao_cobre_a_tela_e_ajustada() {
        use windows::Win32::Foundation::RECT;
        let r = |l, t, r, b| RECT { left: l, top: t, right: r, bottom: b };
        let tela = r(0, 0, 2560, 1440);
        let cobre = |j: (i32, i32, i32, i32), cliente: RECT| crate::monitors::covers(r(j.0, j.1, j.2, j.3), Some(cliente), tela);
        assert!(precisa((100, 100, 1380, 820), false, true));
        let cheia = (0, 0, 2560, 1440);
        assert!(!precisa(cheia, cobre(cheia, tela), true), "já cobre");
        let para_fora = (-8, -31, 2568, 1448);
        assert!(!precisa(para_fora, cobre(para_fora, tela), true), "borda para fora, cliente na tela inteira: cobre");
        // Maximizada num monitor sem barra de tarefas: a barra de título está à vista.
        let maximizada = (-8, -8, 2568, 1448);
        assert!(precisa(maximizada, cobre(maximizada, r(0, 23, 2560, 1440)), true), "maximizada com título não é tela cheia");
        assert!(!precisa((800, 500, 1760, 940), false, false), "abertura sem borda fica");
        assert!(!precisa((0, 0, 400, 200), false, true), "diálogo pequeno fica");
    }

    #[test]
    fn a_raiz_sobe_as_pastas_de_binarios() {
        assert_eq!(raiz_do_exe(Path::new(r"C:\J\Batman\Binaries\ShippingPC-BmGame.exe")), PathBuf::from(r"C:\J\Batman"));
        assert_eq!(raiz_do_exe(Path::new(r"C:\J\Jogo\Proj\Binaries\Win64\Proj-Win64-Shipping.exe")), PathBuf::from(r"C:\J\Jogo\Proj"));
        assert_eq!(raiz_do_exe(Path::new(r"C:\J\Hollow Knight\hollow_knight.exe")), PathBuf::from(r"C:\J\Hollow Knight"));
    }

    #[test]
    fn projeto_unreal_pelo_nome_do_exe() {
        let exes = [PathBuf::from(r"C:\x\RED\Binaries\Win64\RED-Win64-Shipping.exe")];
        assert_eq!(projetos_unreal(Path::new(r"C:\nao-existe"), &exes), vec!["RED".to_string()]);
    }

    #[test]
    fn instaladores_e_launchers_nao_sao_o_jogo() {
        assert!(auxiliar("BmLauncher.exe"));
        assert!(auxiliar("UnityCrashHandler64.exe"));
        assert!(auxiliar("unins000.exe"));
        assert!(!auxiliar("ShippingPC-BmGame.exe"));
        assert!(!auxiliar("hollow_knight.exe"));
    }
}

#[cfg(test)]
mod teste_real {
    /// Roda só à mão: `cargo test teste_real_batman -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn teste_real_batman() {
        let raiz = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Batman Arkham Asylum GOTY");
        let nativa = crate::display_mode::current().map(|m| (m.width, m.height)).unwrap_or((0, 0));
        eprintln!("nativa = {nativa:?}");
        super::preparar(raiz, None, nativa);
    }
}
