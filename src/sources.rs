//! Fontes de catálogo: listas de títulos publicadas como JSON.
//!
//! O FORMATO NÃO É INVENTADO AQUI. É o mesmo que o Hydra usa, lido do tipo dele
//! e não de suposição, para que qualquer endereço de fonte que já funcione lá
//! funcione aqui sem conversão:
//!
//! ```json
//! { "name": "...", "downloads": [
//!     { "title": "...", "uris": ["..."], "uploadDate": "...", "fileSize": "..." } ] }
//! ```
//!
//! POR QUE GUARDAR O JSON CRU EM DISCO: uma fonte grande tem dezenas de
//! milhares de títulos e alguns megabytes. Rebaixá-la a cada abertura seria
//! esperar a rede para mostrar uma tela que já poderia estar pronta. O arquivo
//! local é a resposta imediata; a rede é a atualização.
//!
//! POR QUE A LISTA DE FONTES É UM ARQUIVO DE TEXTO: um endereço por linha, que
//! a pessoa pode abrir no bloco de notas e editar. Um formato binário ou um
//! banco seria mais arrumado e transformaria "adicionar uma fonte" num problema
//! que precisa do programa aberto para resolver.

#![allow(dead_code)]

use std::path::PathBuf;

use serde::Deserialize;

/// Um título disponível numa fonte.
#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Download {
    pub title: String,
    /// Endereços de download. Podem ser magnético, torrent ou hospedagem
    /// direta; o que fazer com cada um é decisão de quem baixa, não daqui.
    pub uris: Vec<String>,
    pub upload_date: Option<String>,
    pub file_size: Option<String>,
    /// A plataforma, quando a fonte diz ("ps2", "ns", "x360"…; as de PC não dizem).
    pub platform: String,
}

/// Uma fonte inteira, como o arquivo dela descreve.
#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Source {
    pub name: String,
    pub downloads: Vec<Download>,
}

fn supported_uri(uri:&str)->bool{
    if uri.starts_with("magnet:"){return crate::queue::infohash_de_magnet(uri).is_some();}
    reqwest::Url::parse(uri).is_ok_and(|u|matches!(u.scheme(),"http"|"https")&&u.host_str().is_some())
}
impl Source {
    /// Interpreta o JSON de uma fonte.
    ///
    /// Tolerante de propósito: campos ausentes viram vazio em vez de erro. As
    /// fontes são publicadas por pessoas diferentes e nem todas preenchem tudo;
    /// recusar a lista inteira por causa de um campo faltando em um título
    /// seria perder milhares de entradas boas por uma ruim.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|error| error.to_string())
    }

    /// Só os títulos que dá para baixar. Entrada sem endereço é ruído.
    pub fn usable(&self) -> impl Iterator<Item = &Download> {
        self.downloads
            .iter()
            .filter(|download| !download.title.is_empty() && download.uris.iter().any(|u|supported_uri(u)))
    }
}

/// Um arquivo `.json` no disco usado como fonte: `D:\fontes\fitgirl.json` ou
/// `file:///D:/fontes/fitgirl.json`.
///
/// POR QUE EXISTE: parte das fontes mais usadas (as do `hydralinks.cloud`)
/// fica atrás da verificação anti-robô do Cloudflare, que responde 403 a
/// qualquer programa. O Hydra 4 não sente porque quem baixa é o servidor dele.
/// Aqui não se contorna a verificação: a pessoa abre o endereço no navegador,
/// salva o arquivo e cadastra o caminho. "Atualizar fontes" relê o arquivo.
pub fn local_path(url: &str) -> Option<PathBuf> {
    let url = url.trim();
    let raw = if let Some(rest) = url.strip_prefix("file:///") {
        rest.replace("%20", " ")
    } else {
        let bytes = url.as_bytes();
        let drive = bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        if !drive {
            return None;
        }
        url.to_string()
    };
    let path = PathBuf::from(raw);
    let is_json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    (is_json && path.is_file()).then_some(path)
}

/// A frase da verificação anti-robô. Também é a marca de "protegida".
const CHALLENGE: &str = "fonte protegida pela verificação anti-robô do Cloudflare: use Verificar fontes protegidas";

/// O nome que o navegador dá ao arquivo salvo: o último pedaço do endereço,
/// sem `.json`, em minúsculas (`.../sources/fitgirl.json` → `fitgirl`).
fn saved_stem(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("").replace("%20", " ");
    let lower = last.to_ascii_lowercase();
    lower.strip_suffix(".json").unwrap_or(&lower).to_string()
}

/// Qual fonte pendente este arquivo salvo é. O navegador acrescenta ` (1)`
/// quando o nome já existe; por isso o começo do nome, não o nome inteiro.
/// Dois endereços com o mesmo nome de arquivo: o primeiro pendente leva.
fn match_saved(pending: &[String], file_stem: &str) -> Option<usize> {
    let file = file_stem.to_ascii_lowercase();
    pending.iter().position(|url| {
        let stem = saved_stem(url);
        !stem.is_empty()
            && file.starts_with(&stem)
            && file[stem.len()..].trim().trim_start_matches('(').trim_end_matches(')').trim().chars().all(|c| c.is_ascii_digit())
    })
}

pub(crate) fn downloads_folder() -> Option<PathBuf> {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    unsafe {
        let value = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = value.to_string().ok();
        CoTaskMemFree(Some(value.0.cast()));
        path.map(PathBuf::from)
    }
}

/// Espera, por até quinze minutos, os `.json` que a pessoa salvar depois de
/// abrir as fontes no navegador. Cada arquivo é interpretado ANTES de virar a
/// cópia daquela fonte — um HTML salvo por engano não substitui nada.
async fn watch_downloads(
    shared: std::sync::Arc<Shared>,
    pending: Vec<String>,
    since: std::time::SystemTime,
    resend: tokio::sync::mpsc::UnboundedSender<Command>,
) {
    let Some(folder) = downloads_folder() else {
        shared.publish(|s| s.status = "não achei a pasta Downloads; adicione o caminho do arquivo salvo".into());
        return;
    };
    watch_folder(shared, pending, since, resend, folder, Catalogue::open()).await;
}

async fn watch_folder(
    shared: std::sync::Arc<Shared>,
    mut pending: Vec<String>,
    since: std::time::SystemTime,
    resend: tokio::sync::mpsc::UnboundedSender<Command>,
    folder: PathBuf,
    catalogue: Catalogue,
) {
    let mut tried = std::collections::HashSet::<(PathBuf, std::time::SystemTime)>::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15 * 60);
    let earliest = since - std::time::Duration::from_secs(2);
    while !pending.is_empty() && std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                continue;
            }
            let Some(modified) = entry.metadata().ok().and_then(|m| m.modified().ok()) else { continue };
            if modified < earliest || !tried.insert((path.clone(), modified)) {
                continue;
            }
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let Some(at) = match_saved(&pending, &stem) else { continue };
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let Ok(source) = Source::parse(&bytes) else {
                shared.publish(move |s| s.status = format!("{stem}.json não é uma fonte válida; salve de novo pelo navegador"));
                continue;
            };
            let count = source.usable().count();
            if count == 0 {
                continue;
            }
            let url = pending.remove(at);
            if catalogue.store(&url, &bytes).is_ok() {
                catalogue.record(&url, None);
                let name = source.name.clone();
                let done = url.clone();
                shared.publish(move |s| {
                    s.protected.retain(|u| *u != done);
                    s.status = format!("{name} importada: {count} títulos");
                });
                let _ = resend.send(Command::LoadCached);
            }
        }
    }
    if !pending.is_empty() {
        let left = pending.len();
        shared.publish(move |s| s.status = format!("{left} fonte(s) ainda sem arquivo salvo; tente Verificar fontes protegidas de novo"));
    }
}

/// A resposta é a página de verificação do Cloudflare, e não a fonte?
fn is_bot_challenge(status: u16, body: &[u8]) -> bool {
    matches!(status, 403 | 503)
        && body
            .windows(b"Just a moment".len())
            .take(64 * 1024)
            .any(|w| w == b"Just a moment")
}

/// Onde a lista de fontes e as cópias locais vivem.
pub struct Catalogue {
    root: PathBuf,
}

impl Catalogue {
    pub fn open() -> Self {
        let root = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Vitrine");
        let _ = std::fs::create_dir_all(root.join("fontes"));
        Self { root }
    }

    /// Um catálogo noutra raiz. Para testes, que não tocam o perfil real.
    #[cfg(test)]
    fn at(root: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(root.join("fontes"));
        Self { root }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// O arquivo com um endereço de fonte por linha.
    pub fn list_path(&self) -> PathBuf {
        self.root.join("fontes.txt")
    }

    /// Os endereços cadastrados.
    ///
    /// Linha vazia e linha começando com `#` são ignoradas, para a pessoa poder
    /// comentar e desligar uma fonte sem apagá-la.
    pub fn urls(&self) -> Vec<String> {
        std::fs::read(self.list_path())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_string)
            .collect()
    }

    /// A lista inteira, para reescrever. Ausente é vazia; o arquivo que existe e não deu
    /// para ler (aberto noutro programa, ou salvo no Bloco de Notas em ANSI com um acento
    /// num caminho) é erro: lido como vazio, adicionar ou remover uma fonte gravava a
    /// lista só com ela, e as outras fontes e os comentários sumiam.
    fn ler_lista(&self) -> std::io::Result<String> {
        match std::fs::read_to_string(self.list_path()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            r => r,
        }
    }

    /// Acrescenta um endereço, se ele ainda não estiver lá.
    ///
    /// Devolve `false` quando já existia — o chamador usa isso para dizer
    /// "essa fonte já está aqui" em vez de fingir que fez alguma coisa.
    pub fn add_url(&self, url: &str) -> std::io::Result<bool> {
        let url = url.trim();
        if !url.starts_with("http://") && !url.starts_with("https://") && local_path(url).is_none() {
            return Ok(false);
        }
        if self.urls().iter().any(|existing| existing == url) {
            return Ok(false);
        }

        let mut list = self.ler_lista()?;
        if !list.is_empty() && !list.ends_with('\n') {
            list.push('\n');
        }
        list.push_str(url);
        list.push('\n');
        std::fs::write(self.list_path(), list)?;
        Ok(true)
    }

    /// Tira um endereço da lista e apaga a cópia e o estado dele. Linhas de
    /// comentário e as outras fontes ficam exatamente como estavam.
    pub fn remove_url(&self, url: &str) -> std::io::Result<bool> {
        let url = url.trim();
        let list = self.ler_lista()?;
        let mut found = false;
        let kept: Vec<&str> = list
            .lines()
            .filter(|line| {
                let same = line.trim() == url;
                found |= same;
                !same
            })
            .collect();
        if !found {
            return Ok(false);
        }
        let mut text = kept.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        std::fs::write(self.list_path(), text)?;
        let _ = std::fs::remove_file(self.cache_path(url));
        let mut states = self.states();
        if states.remove(url).is_some() {
            let _ = self.write_states(&states);
        }
        Ok(true)
    }

    fn states_path(&self) -> PathBuf {
        self.root.join("fontes-estado.json")
    }

    /// Quando cada fonte foi atualizada e o que deu errado da última vez.
    pub fn states(&self) -> std::collections::BTreeMap<String, SourceState> {
        std::fs::read(self.states_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write_states(&self, states: &std::collections::BTreeMap<String, SourceState>) -> std::io::Result<()> {
        let path = self.states_path();
        let temporary = path.with_extension("parcial");
        std::fs::write(&temporary, serde_json::to_vec_pretty(states).unwrap_or_default())?;
        std::fs::rename(&temporary, &path)
    }

    /// Registra o resultado de uma busca. Sucesso carimba a hora e limpa o
    /// problema; falha guarda a frase e mantém a última hora boa.
    pub fn record(&self, url: &str, problem: Option<&str>) {
        let mut states = self.states();
        let entry = states.entry(url.to_string()).or_default();
        match problem {
            None => {
                entry.updated = now_label();
                entry.problem.clear();
            }
            Some(frase) => entry.problem = frase.to_string(),
        }
        let _ = self.write_states(&states);
    }

    fn cache_path(&self, url: &str) -> PathBuf {
        self.root
            .join("fontes")
            .join(format!("{}.json", crate::covers::Cache::file_name(url)))
    }

    /// A cópia local de uma fonte, se existir.
    pub fn cached(&self, url: &str) -> Option<Source> {
        let bytes = std::fs::read(self.cache_path(url)).ok()?;
        Source::parse(&bytes).ok()
    }

    /// De que arquivos o catálogo é feito, e de quando é cada um: igual, o catálogo também é.
    fn marca(&self) -> Vec<(PathBuf, Option<(u64, std::time::SystemTime)>)> {
        let mut arquivos = vec![self.list_path(), self.states_path(), caminho_das_buscas(&self.root), self.root.join("capas-switch2.json"),
            crate::launchbox::index_path(&self.root), crate::launchbox::artes_path(&self.root), crate::launchbox::switch2_path(&self.root), crate::launchbox::consoles_path(&self.root)];
        arquivos.extend(self.urls().iter().map(|url| self.cache_path(url)));
        arquivos.into_iter().map(|a| { let m = a.metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?))); (a, m) }).collect()
    }

    /// Guarda o JSON cru, não a estrutura interpretada.
    ///
    /// Guardar o cru é o que permite mudar a interpretação depois sem precisar
    /// rebaixar tudo — e é o que torna o arquivo inspecionável por qualquer um.
    /// A gravação é em nome temporário e renomeada, porque renomear é atômico e
    /// escrever não é.
    pub fn store(&self, url: &str, bytes: &[u8]) -> std::io::Result<()> {
        let path = self.cache_path(url);
        let temporary = path.with_extension("parcial");
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, &path)
    }

    /// Todas as fontes já baixadas, na ordem da lista.
    pub fn all_cached(&self) -> Vec<Source> {
        self.urls()
            .iter()
            .filter_map(|url| self.cached(url))
            .collect()
    }
}

/// O endereço que estiver na área de transferência, se for um.
///
/// POR QUE ISTO EXISTE: digitar um endereço de fonte com controle é sofrimento.
/// A pessoa copia do navegador e aperta uma tecla. É o caminho mais curto entre
/// ter o endereço e a fonte estar cadastrada, e não depende do teclado na tela,
/// que ainda não existe.
pub fn clipboard_url() -> Option<String> {
    let texto = clipboard_text()?;
    (texto.starts_with("http://") || texto.starts_with("https://")).then_some(texto)
}

/// Põe texto na área de transferência. `false` se o Windows recusar.
pub fn set_clipboard_text(text: &str) -> bool {
    // Um teste nunca mexe no que a pessoa copiou.
    #[cfg(test)]
    { COPIADO.with(|c| *c.borrow_mut() = text.to_string()); return true; }
    #[cfg(not(test))]
    escreve_copiado(text)
}

/// Aberta sem janela, a área de transferência não barra outra parte do próprio programa: uma
/// podia esvaziá-la enquanto a outra ainda lia.
static AREA_DE_TRANSFERENCIA: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(test)]
thread_local! { static COPIADO: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

#[cfg_attr(test, allow(dead_code))]
fn escreve_copiado(text: &str) -> bool {
    let _uma = AREA_DE_TRANSFERENCIA.lock().unwrap_or_else(|e| e.into_inner());
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        if OpenClipboard(HWND::default()).is_err() { return false; }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
            let pointer = GlobalLock(memory) as *mut u16;
            if pointer.is_null() { return None; }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
            let _ = GlobalUnlock(memory);
            SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(memory.0)).ok()
        })().is_some();
        let _ = CloseClipboard();
        ok
    }
}

/// O texto da área de transferência, seja ele o que for.
///
/// POR QUE GENERALIZADA: o token do Real-Debrid também é colado daqui, e ele
/// não é um endereço. Deixar a filtragem com quem chama é o que permite os dois
/// usos sem duas cópias da mesma dança com a API do Windows.
pub fn clipboard_text() -> Option<String> {
    #[cfg(test)]
    return Some(COPIADO.with(|c| c.borrow().trim().to_string())).filter(|t| !t.is_empty());
    #[cfg(not(test))]
    le_copiado()
}

#[cfg_attr(test, allow(dead_code))]
fn le_copiado() -> Option<String> {
    let _uma = AREA_DE_TRANSFERENCIA.lock().unwrap_or_else(|e| e.into_inner());
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }

        let text = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let pointer = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0 as *mut _))
                as *const u16;
            if pointer.is_null() {
                return None;
            }

            // A área de transferência entrega texto terminado em zero; o
            // comprimento não vem junto.
            let mut length = 0usize;
            while *pointer.add(length) != 0 && length < 8192 {
                length += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length));

            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0 as *mut _));
            Some(text)
        })();

        let _ = CloseClipboard();

        let text = text?.trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

/* ------------------------------------------------------------------ */
/* Serviço                                                            */
/* ------------------------------------------------------------------ */

/// Um título do catálogo, já reduzido ao que a tela mostra.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub title: String,
    pub source_name: String,
    pub file_size: String,
    /// Endereço da arte, quando o título casou com o catálogo da Steam. As
    /// fontes não trazem arte nenhuma; ver `steam.rs`.
    pub cover_url: String,
    /// O primeiro endereço de download. E o que o botao da ficha abre.
    pub uri: String,
    /// Todas as opções deste jogo, de todas as fontes — como a lista de
    /// "opções de download" do Hydra. A primeira é a de `uri`.
    pub options: Vec<DownloadOption>,
    /// O identificador da Steam quando o nome casou; zero quando não.
    pub appid: u32,
    /// A plataforma do cartão, como a fonte diz ("ps2"); vazia nos de PC. Todas as opções
    /// são dela.
    pub platform: String,
}

impl Entry {
    pub fn de_pc(&self) -> bool {
        self.console().is_empty()
    }
    /// O console do cartão, com o nome da Biblioteca; vazio nos de PC.
    pub fn console(&self) -> &'static str {
        crate::library::console_do_codigo(&self.platform)
    }
}

/// Uma opção de download de um jogo do catálogo.
#[derive(Clone, Debug, Default)]
pub struct DownloadOption {
    pub source_name: String,
    /// O nome do repack como a fonte publica ("Hollow Knight v1.5.78 [DODI]").
    pub title: String,
    pub file_size: String,
    pub upload_date: String,
    pub uri: String,
    /// A plataforma, como a fonte diz ("ps2"); vazia nas de PC.
    pub platform: String,
}

/// O melhor endereço de um repack, não o primeiro: a FitGirl publica a página
/// de paste ANTES do magnético, e pegar o primeiro mandava a pessoa ao
/// navegador com um torrent ali do lado. Ordem: torrent (sem conta), nativo,
/// direto, só com Real-Debrid, e por último o que só abre no navegador.
pub fn best_uri(uris: &[String]) -> Option<String> {
    use crate::queue::Route;
    let rank = |uri: &String| match crate::queue::route_of(uri) {
        Route::Torrent => 0,
        Route::Native => 1,
        Route::Direct => 2,
        Route::DebridOnly => 3,
        Route::Unsupported => 4,
    };
    uris.iter().filter(|u| supported_uri(u)).min_by_key(|u| rank(u)).cloned()
}

/// Agrupa os títulos das fontes por jogo, como o Hydra: o mesmo jogo em
/// várias fontes (ou várias vezes na mesma) vira UM cartão com várias opções.
/// A chave é o identificador da Steam quando o nome casa; sem casamento, o
/// nome limpo (sem versão, edição e etiqueta de repack).
///
/// E UM CARTÃO POR CONSOLE. Com todos num só, o "God of War" era um cartão "de PS5" com a
/// capa do jogo de 2018 e as versões de PS2, PS3, PS4 e PC misturadas nas opções: o filtro
/// do PS2 não o mostrava, e baixar pelo Catálogo podia trazer o de outro aparelho.
pub fn group_by_game(sources: &[Source], steam: Option<&crate::steam::Index>) -> Vec<Entry> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: std::collections::HashMap<String, Entry> = std::collections::HashMap::new();
    for source in sources {
        for download in source.usable() {
            let Some(uri) = best_uri(&download.uris) else { continue };
            /* O NOME DO CARTÃO SEM O QUE AS FONTES PÕEM NA FRENTE: "5749 - Solatorobo" virava
             * um cartão chamado "5749", e "[PS VR] Arca's Path VR" ficava com a etiqueta. */
            let sem_frente = crate::steam::sem_prefixo(&download.title);
            let cleaned = crate::steam::strip_repack_noise(sem_frente.as_deref().unwrap_or(&download.title));
            let cleaned = crate::steam::artigo_na_frente(cleaned.trim()).unwrap_or(cleaned);
            let console = crate::library::console_do_codigo(&download.platform);
            // "Outros consoles" são vários: cada código é um.
            let console = if console == "Outros consoles" { download.platform.trim() } else { console };
            /* NO CONSOLE, O SUBTÍTULO FAZ PARTE DO NOME ("Pokemon - Ruby Version"): cortado no
             * traço, a série inteira virava um cartão só, com o Ocarina e o Majora's Mask
             * dentro do mesmo "Legend of Zelda, The". */
            let cleaned = if console.is_empty() { cleaned } else { crate::steam::nome_de_console(&download.title) };
            let cleaned = cleaned.trim();
            /* O NÚMERO E O NOME DA STEAM só valem para PC e console de agora; e, com
             * subtítulo, só quando a Steam tem o nome inteiro. */
            let appid = steam.filter(|_| console.is_empty() || crate::library::console_de_agora(console)).and_then(|index| {
                let id = index.find(&download.title)?;
                let inteiro = console.is_empty() || !cleaned.contains(" - ")
                    || index.name(id).is_some_and(|n| crate::steam::chave(n) == crate::steam::chave(cleaned));
                inteiro.then_some(id)
            });
            let key = match appid {
                Some(id) => format!("{console}|steam:{id}"),
                None => format!("{console}|nome:{}", crate::steam::normalize(cleaned)),
            };
            let option = DownloadOption {
                source_name: source.name.clone(),
                title: download.title.clone(),
                file_size: download.file_size.clone().unwrap_or_default(),
                upload_date: download.upload_date.clone().unwrap_or_default(),
                uri: uri.clone(),
                platform: download.platform.clone(),
            };
            match groups.get_mut(&key) {
                Some(entry) => {
                    entry.options.push(option)
                }
                None => {
                    let title = appid
                        .and_then(|id| steam.and_then(|index| index.name(id)))
                        // Há nomes na Steam com espaço na ponta: o cartão ia para o alto da lista.
                        .map(|nome| nome.trim().to_string())
                        .unwrap_or_else(|| if cleaned.is_empty() { download.title.clone() } else { cleaned.to_string() });
                    groups.insert(
                        key.clone(),
                        Entry {
                            title,
                            source_name: source.name.clone(),
                            file_size: option.file_size.clone(),
                            cover_url: appid.map(crate::steam::cover_url).unwrap_or_default(),
                            uri,
                            platform: option.platform.clone(),
                            options: vec![option],
                            appid: appid.unwrap_or(0),
                        },
                    );
                    order.push(key);
                }
            }
        }
    }
    let mut titles: Vec<Entry> = order.into_iter().filter_map(|k| groups.remove(&k)).collect();
    titles.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    titles
}

/// O que se sabe de uma fonte entre uma abertura e outra.
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize)]
#[serde(default)]
pub struct SourceState {
    /// "20/10 14:32", na hora local da última busca bem-sucedida.
    pub updated: String,
    /// A frase da última falha; vazia quando a última busca deu certo.
    pub problem: String,
}

/// "20/10 14:32" na hora local.
fn now_label() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}/{:02} {:02}:{:02}", now.wDay, now.wMonth, now.wHour, now.wMinute)
}

/// Uma linha da lista de fontes, como as configuracoes mostram.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub url: String,
    pub name: String,
    pub titles: usize,
    /// Falso quando o endereco esta cadastrado mas a copia local nao existe —
    /// nunca baixou, ou o download falhou.
    pub cached: bool,
    /// Hora da última atualização bem-sucedida, ou vazio.
    pub updated: String,
    /// O que deu errado da última vez, ou vazio.
    pub problem: String,
    /// Espera a verificação anti-robô no navegador.
    pub protected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub working: bool,
    pub status: String,
    pub rows: Vec<Row>,
    /// Compartilhada: a tela pega o retrato a cada aviso, e copiar 5.000 títulos com as
    /// opções de download dentro travava o quadro em que isso caía.
    pub titles: std::sync::Arc<Vec<Entry>>,
    /// Os mesmos títulos, já como a tela os usa. A tela tira daqui e fica com eles.
    pub pronto: std::sync::Arc<crate::catalogo_pronto::Entrega>,
    /// Endereços que responderam com a verificação anti-robô do Cloudflare e
    /// esperam a pessoa passar por ela no navegador (`VerifyProtected`).
    pub protected: Vec<String>,
    /// As informações de loja do último jogo pedido (`Command::Details`).
    pub details: Option<GameInfo>,
    /// Nome de jogo → appid da Steam (0: a loja não tem), para a ficha de jogos que
    /// não vêm da Steam (os do Xbox e da Microsoft Store). Ver `Command::Resolver`.
    pub nomes_steam: std::collections::HashMap<String, u32>,
    /// Nome (e plataforma) → número da ficha do LaunchBox (`launchbox_fichas`), para os jogos
    /// que a Steam não tem. A chave é `chave_lb(nome, plataforma)`; 0 = não tem.
    pub nomes_lb: std::collections::HashMap<String, u32>,
}

/// O que a ficha aberta pede, numa linha própria (ver `Service::send`).
enum Ficha {
    Details(u32),
    /// O jogo em foco na grade: a ficha dele fica pronta antes de ser aberta.
    Prefetch(u32),
    Icons(Vec<String>),
}

pub enum Command {
    /// Achar no LaunchBox a ficha de jogos que a Steam não tem: (nome, plataforma da fonte).
    ResolverLb(Vec<(String, String)>),
    /// Acha o appid da Steam destes nomes (índice local, depois a busca da loja), para
    /// a ficha de um jogo do Xbox ter descrição, arte e galeria. Resposta em `nomes_steam`.
    /// `loja`: também procura na loja da Steam o que o índice não tem (um pedido por nome,
    /// com intervalo). O lote da biblioteca inteira vai sem; o jogo aberto, com.
    Resolver { nomes: Vec<String>, loja: bool },
    /// Cadastra um endereço e baixa a fonte dele.
    Add(String),
    /// Rebaixa tudo o que está cadastrado.
    RefreshAll,
    /// Só lê o que já está em disco. É o que roda na abertura.
    LoadCached,
    /// Baixa a arte destes endereços.
    ///
    /// POR QUE PELO SERVIÇO DE FONTES e não por um caminho próprio: ele já tem
    /// a thread, o runtime e o cache montados, e a arte dos jogos instalados
    /// vem do mesmo lugar e no mesmo formato da arte do catálogo. Um segundo
    /// caminho seria uma segunda thread de rede fazendo a mesma coisa.
    Covers(Vec<String>),
    /// Baixa arte pequena — icone de conquista, foto de perfil — no cache dos
    /// icones, que e o de 128 por 128.
    Icons(Vec<String>),
    /// Abre no navegador as fontes protegidas pelo Cloudflare e importa o
    /// `.json` que a pessoa salvar na pasta Downloads. A verificação é feita
    /// por gente, num navegador de verdade — que é para o que ela existe.
    VerifyProtected,
    /// Tira a fonte da lista, com a cópia e o estado dela.
    Remove(String),
    /// Rebaixa uma fonte só.
    Refresh(String),
    /// Informações de loja de um jogo da Steam: nota, ano, desenvolvedora…
    Details(u32),
    /// O mesmo, para o jogo em foco na grade, se o foco parar nele um instante.
    Prefetch(u32),
}

struct Shared {
    version: std::sync::atomic::AtomicU64,
    snapshot: std::sync::Mutex<Snapshot>,
}

impl Shared {
    /// Os títulos de agora, com o retrato trancado só pelo tempo de pegá-los: percorrer o
    /// catálogo com ele trancado parava a tela (46 ms, medido).
    fn titulos(&self) -> std::sync::Arc<Vec<Entry>> {
        self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).titles.clone()
    }

    fn publish(&self, mutate: impl FnOnce(&mut Snapshot)) {
        {
            let mut guard = self
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mutate(&mut guard);
        }
        self.version
            .fetch_add(1, std::sync::atomic::Ordering::Release);
        crate::wake::notify();
    }
}

/// A thread que fala com a rede pelo catálogo.
///
/// Separada da do Xbox de propósito: baixar uma fonte de vários megabytes não
/// pode atrasar a varredura de conquistas, e nenhuma das duas pode encostar no
/// laço de desenho.
pub struct Service {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    shared: std::sync::Arc<Shared>,
    details: tokio::sync::mpsc::UnboundedSender<Ficha>,
    /// Os jogos que estão na tela, para a busca ao fundo começar por eles.
    perto: std::sync::mpsc::Sender<Vec<u32>>,
    /// As fichas que a busca ao fundo acabou de trazer.
    aquecidas: std::sync::mpsc::Receiver<GameInfo>,
}

impl Service {
    pub fn start() -> Self {
        let (commands, mut inbox) = tokio::sync::mpsc::unbounded_channel();
        let shared = std::sync::Arc::new(Shared {
            version: std::sync::atomic::AtomicU64::new(0),
            snapshot: std::sync::Mutex::new(Snapshot::default()),
        });

        let worker = shared.clone();
        // O observador da pasta Downloads pede a republicação por aqui.
        let resend = commands.clone();
        std::thread::Builder::new()
            .name("vitrine-fontes".into())
            .spawn(move || {
                crate::prioridade::abaixo_da_tela();
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };

                runtime.block_on(async move {
                    let catalogue = Catalogue::open();
                    /* O índice da Steam é carregado uma vez e vive enquanto a
                     * thread viver. São dezenas de milhares de nomes; refazer o
                     * mapa a cada uso seria pagar de novo por algo que não
                     * muda. */
                    let mut steam: Option<crate::steam::Index> = None;
                    // O índice das fichas do LaunchBox, carregado no primeiro pedido.
                    let mut indice_lb: Option<crate::launchbox_fichas::Indice> = None;

                    /* AS CAPAS NÃO SEGURAM A FILA. Baixá-las leva minutos, e a linha faz
                     * um comando por vez: clicar em "Install" em várias fontes
                     * seguidas deixava cada uma esperando as capas da anterior,
                     * e a fonte confirmada demorava a aparecer. Agora um comando
                     * novo interrompe o download, que volta depois dele. Nada se
                     * perde: o que já está no cache não é baixado de novo, e a
                     * gravação de cada capa é atômica. */
                    let mut quer_capas = false;
                    // O disco de quando o `LoadCached` montou o catálogo pela última vez.
                    let mut montado = None;
                    // As fontes bloqueadas que já tiveram a tentativa desta abertura.
                    let mut tentadas: std::collections::HashSet<String> = Default::default();
                    loop {
                        let chegou = if quer_capas {
                            let mut capas = std::pin::pin!(capas_e_busca(&worker, &catalogue, &mut steam));
                            std::future::poll_fn(|cx| {
                                if let std::task::Poll::Ready(comando) = inbox.poll_recv(cx) {
                                    return std::task::Poll::Ready(Some(comando));
                                }
                                std::future::Future::poll(capas.as_mut(), cx).map(|()| None)
                            })
                            .await
                        } else {
                            Some(inbox.recv().await)
                        };
                        let Some(comando) = chegou else {
                            quer_capas = false;
                            continue;
                        };
                        let Some(command) = comando else { break };
                        // Montar o catálogo custa segundos de processador, e só serve à Biblioteca.
                        if matches!(command, Command::LoadCached) { crate::prioridade::ceder_async().await; }
                        match command {
                            Command::LoadCached => {
                                /* O CATÁLOGO DA STEAM SÓ BAIXA SE HOUVER FONTE
                                 * QUE PRECISE DELE, e isto conserta um
                                 * desperdício que estava em toda abertura.
                                 *
                                 * Aquele índice existe para uma coisa só: casar
                                 * o NOME de um título de catálogo com um appid,
                                 * para achar a capa. Jogo instalado já vem com
                                 * o appid do próprio manifesto e nunca precisou
                                 * dele.
                                 *
                                 * MEDIDO: são dez megabytes com dois minutos de
                                 * tolerância, e uma sessão curta termina antes
                                 * do download — então ele nunca chegava a ser
                                 * gravado e TODA abertura recomeçava do zero. O
                                 * peso em repouso, que é 0,31% de um núcleo,
                                 * media entre 1,09% e 3,11% com esse tráfego
                                 * por baixo. Sem fonte cadastrada, era rede
                                 * gasta para responder uma pergunta que ninguém
                                 * fez. */
                                /* O QUE JÁ ESTÁ NO DISCO APARECE PRIMEIRO, e a rede vem depois.
                                 * Ao contrário, sem internet (ou com ela lenta) o catálogo
                                 * inteiro ficava vazio enquanto cada pedido esperava o seu
                                 * limite, de um minuto por fonte. */
                                let com_fontes = !catalogue.urls().is_empty();
                                if com_fontes && steam.is_none() && !crate::steam::Index::cache_path(catalogue.root()).is_file() {
                                    publish_cached(&worker, &catalogue, None);
                                }
                                if com_fontes {
                                    ensure_steam(&worker, &catalogue, &mut steam).await;
                                }
                                /* As Configurações pedem a lista a cada entrada, e remontar o
                                 * catálogo custa segundos de um núcleo: se nada mudou no disco
                                 * desde a última vez, a lista que está na tela é a certa. */
                                let agora = Some((steam.is_some(), catalogue.marca()));
                                if montado == agora {
                                    // As capas que faltam são procuradas de novo, e o recado velho sai.
                                    worker.publish(|s| s.status = match s.titles.len() { 0 => String::new(), n => format!("{n} no catálogo") });
                                    quer_capas = true;
                                    continue;
                                }
                                montado = agora;
                                publish_cached(&worker, &catalogue, steam.as_ref());
                                quer_capas = true;
                                /* Fonte bloqueada que ficou sem jogos e agora tem para onde ir:
                                 * uma tentativa por abertura, e não a cada vez que os ajustes
                                 * pedem a lista. Remontar o catálogo só vale se veio alguma. */
                                let (mut veio, mut tentou) = (false, false);
                                for url in catalogue.urls() {
                                    if copia_publica(&url).is_some() && catalogue.cached(&url).is_none() && tentadas.insert(url.clone()) {
                                        fetch_one(&worker, &catalogue, &url).await;
                                        tentou = true;
                                        veio |= catalogue.cached(&url).is_some();
                                    }
                                }
                                if veio {
                                    publish_cached(&worker, &catalogue, steam.as_ref());
                                } else if tentou {
                                    // A falha fica na linha da fonte; o cabeçalho volta à contagem.
                                    worker.publish(|s| s.status = match s.titles.len() { 0 => String::new(), n => format!("{n} no catálogo") });
                                }
                            }
                            Command::Covers(urls) => {
                                fetch_named_covers(&worker, &catalogue, &urls).await;
                            }
                            Command::Icons(urls) => {
                                fetch_named_icons(&worker, &urls, true).await;
                            }
                            /* VALIDAR ANTES DE SALVAR, como o "Validar" do Hydra:
                             * endereço morto ou JSON que não é fonte não entra
                             * na lista. A exceção é a protegida pelo Cloudflare,
                             * que entra marcada para a verificação no navegador. */
                            Command::Add(url) => {
                                let url = url.trim().to_string();
                                if catalogue.urls().iter().any(|u| *u == url) {
                                    /* CADASTRADA, MAS VAZIA: clicar de novo é pedir
                                     * os jogos que ainda não vieram. */
                                    if catalogue.cached(&url).is_none() {
                                        fetch_one(&worker, &catalogue, &url).await;
                                        ensure_steam(&worker, &catalogue, &mut steam).await;
                                        publish_cached(&worker, &catalogue, steam.as_ref());
                                        quer_capas = true;
                                    } else {
                                        worker.publish(|s| s.status = "essa fonte já está cadastrada".into());
                                    }
                                    continue;
                                }
                                if !url.starts_with("http://") && !url.starts_with("https://") && local_path(&url).is_none() {
                                    worker.publish(|s| s.status = "endereço inválido: use https://... ou o caminho de um .json".into());
                                    continue;
                                }
                                worker.publish(|s| {
                                    s.working = true;
                                    s.status = "validando a fonte".into();
                                });
                                let added = add_validated(&worker, &catalogue, &url).await;
                                worker.publish(|s| s.working = false);
                                if added {
                                    ensure_steam(&worker, &catalogue, &mut steam).await;
                                    publish_cached(&worker, &catalogue, steam.as_ref());
                                    quer_capas = true;
                                }
                            }
                            Command::Remove(url) => {
                                match catalogue.remove_url(&url) {
                                    Ok(true) => {
                                        let name = short_name(&url);
                                        worker.publish(move |s| s.status = format!("{name} removida"));
                                    }
                                    Ok(false) => worker.publish(|s| s.status = "essa fonte já não estava na lista".into()),
                                    Err(error) => worker.publish(move |s| s.status = format!("não gravei a lista: {error}")),
                                }
                                publish_cached(&worker, &catalogue, steam.as_ref());
                            }
                            Command::Resolver { nomes, loja } => {
                                ensure_steam(&worker, &catalogue, &mut steam).await;
                                let mut buscas = ler_buscas(catalogue.root());
                                for nome in nomes {
                                    let mut appid = steam.as_ref().and_then(|i| i.find(&nome)).unwrap_or(0);
                                    if appid == 0 {
                                        // Já buscado antes: a resposta guardada vale.
                                        if let Some(v) = buscas.get(&nome) {
                                            appid = v[0].as_u64().unwrap_or(0) as u32;
                                        } else if !loja {
                                            // Sem a loja agora: fica sem resposta, e a ficha aberta pede de novo.
                                            continue;
                                        } else if let Some((id, achado)) = {
                                            tokio::time::sleep(INTERVALO_BUSCA).await;
                                            buscar_na_loja(&nome).await
                                        } {
                                            appid = id;
                                            if let Some(i) = steam.as_mut() { i.aprender(&nome, id, &achado); }
                                            buscas.insert(nome.clone(), serde_json::json!([id, achado]));
                                            gravar_buscas(catalogue.root(), &buscas);
                                        } else {
                                            buscas.insert(nome.clone(), serde_json::json!([0, ""]));
                                            gravar_buscas(catalogue.root(), &buscas);
                                        }
                                    }
                                    worker.publish(move |s| { s.nomes_steam.insert(nome, appid); });
                                }
                            }
                            Command::ResolverLb(pedidos) => {
                                /* O ÍNDICE DAS FICHAS vem do mesmo download das capas do
                                 * LaunchBox; sem ele (versão anterior), baixa uma vez. */
                                if indice_lb.is_none() {
                                    if !crate::launchbox_fichas::path(catalogue.root()).is_file() && crate::launchbox::stale(catalogue.root()) {
                                        let aviso = worker.clone();
                                        crate::launchbox::refresh(catalogue.root(), move |m| aviso.publish(move |s| s.status = m)).await;
                                        worker.publish(|s| s.status.clear());
                                    }
                                    let raiz = catalogue.root().to_path_buf();
                                    indice_lb = tokio::task::spawn_blocking(move || crate::launchbox_fichas::Indice::load(&raiz)).await.ok().flatten();
                                }
                                let mut achados: Vec<(String, u32)> = pedidos.iter().map(|(nome, plataforma)| {
                                    let id = indice_lb.as_ref()
                                        .and_then(|i| i.achar(nome, crate::launchbox_fichas::plataforma_do_codigo(plataforma)))
                                        .map_or(0, |id| crate::launchbox_fichas::PRIMEIRO_NUMERO + id);
                                    (chave_lb(nome, plataforma), id)
                                }).collect();
                                /* JOGO DE PC COM APELIDO NA STEAM: a ficha completa (arte, capturas,
                                 * conquistas) é a da loja, quando o nome lá é "Nome - Apelido" e o
                                 * apelido se confirma (ver `steam_pelo_apelido`). Uma busca por
                                 * jogo, guardada: a resposta, achada ou não, vale para sempre. */
                                if let Some(indice) = indice_lb.as_ref() {
                                    let mut buscas = ler_buscas(catalogue.root());
                                    for ((nome, plataforma), (_, id)) in pedidos.iter().zip(achados.iter_mut()) {
                                        let pc = plataforma.trim().is_empty() || crate::launchbox_fichas::plataforma_do_codigo(plataforma) == Some("Windows");
                                        if !pc || *id == 0 {
                                            continue;
                                        }
                                        let marca = format!("apelido:{nome}");
                                        if let Some(v) = buscas.get(&marca) {
                                            let guardado = v[0].as_u64().unwrap_or(0) as u32;
                                            if guardado != 0 { *id = guardado; }
                                            continue;
                                        }
                                        tokio::time::sleep(INTERVALO_BUSCA).await;
                                        match steam_pelo_apelido(nome, indice, catalogue.root()).await {
                                            Some((steam_id, achado)) => {
                                                *id = steam_id;
                                                if let Some(i) = steam.as_mut() { i.aprender(nome, steam_id, &achado); }
                                                buscas.insert(nome.clone(), serde_json::json!([steam_id, achado]));
                                                buscas.insert(marca, serde_json::json!([steam_id, achado]));
                                            }
                                            None => { buscas.insert(marca, serde_json::json!([0, ""])); }
                                        }
                                        gravar_buscas(catalogue.root(), &buscas);
                                    }
                                }
                                worker.publish(move |s| s.nomes_lb.extend(achados));
                            }
                            Command::Details(appid) | Command::Prefetch(appid) => {
                                let info = game_info(&catalogue, appid).await;
                                worker.publish(move |s| s.details = info);
                            }
                            Command::Refresh(url) => {
                                fetch_one(&worker, &catalogue, &url).await;
                                publish_cached(&worker, &catalogue, steam.as_ref());
                                quer_capas = true;
                            }
                            Command::VerifyProtected => {
                                let urls = worker
                                    .snapshot
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .protected
                                    .clone();
                                if urls.is_empty() {
                                    worker.publish(|s| {
                                        s.status = "nenhuma fonte pede verificação agora".into()
                                    });
                                    continue;
                                }
                                let since = std::time::SystemTime::now();
                                for url in &urls {
                                    crate::launch::hand_to_system(url);
                                }
                                let count = urls.len();
                                worker.publish(move |s| {
                                    s.status = format!(
                                        "abri {count} fonte(s) no navegador: salve cada uma com Ctrl+S na pasta Downloads e o Matrix importa sozinho"
                                    )
                                });
                                tokio::spawn(watch_downloads(
                                    worker.clone(),
                                    urls,
                                    since,
                                    resend.clone(),
                                ));
                            }
                            Command::RefreshAll => {
                                for url in catalogue.urls() {
                                    fetch_one(&worker, &catalogue, &url).await;
                                }
                                ensure_steam(&worker, &catalogue, &mut steam).await;
                                publish_cached(&worker, &catalogue, steam.as_ref());
                                quer_capas = true;
                            }
                        }
                    }
                });
            })
            .expect("não consegui criar a thread de fontes");

        /* UMA LINHA SÓ PARA A FICHA ABERTA: detalhes e ícones de conquistas.
         * A linha das fontes faz um comando por vez e passa minutos baixando
         * capas do catálogo; a nota, o lançamento e os ícones esperariam atrás
         * disso com a ficha aberta — os ícones ficavam na marca provisória. */
        let (details, mut asked) = tokio::sync::mpsc::unbounded_channel::<Ficha>();
        let worker = shared.clone();
        let _ = std::thread::Builder::new().name("vitrine-detalhes".into()).spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            // A arte passa pelo WIC, que exige COM nesta thread.
            crate::covers::init_com();
            runtime.block_on(async move {
                let catalogue = Catalogue::open();
                let mut adiado: Option<Ficha> = None;
                /* A REDE NÃO SEGURA A FILA: cada ficha busca à parte, e a do jogo
                 * anterior é cancelada quando outro é pedido. Antes o jogo clicado
                 * esperava o download inteiro (texto, cada ícone e a arte) do jogo por
                 * onde o foco tinha passado. */
                let mut em_curso: Option<tokio::task::JoinHandle<()>> = None;
                loop {
                    let first = match adiado.take() {
                        Some(f) => f,
                        None => match asked.recv().await {
                            Some(f) => f,
                            None => break,
                        },
                    };
                    // Se a pessoa já trocou de ficha, só a última importa; os
                    // ícones pedidos no caminho vão todos.
                    let (mut appid, mut icons, mut so_foco) = (None, Vec::new(), false);
                    let mut next = Some(first);
                    while let Some(now) = next.take() {
                        match now {
                            Ficha::Details(id) => (appid, so_foco) = (Some(id), false),
                            Ficha::Prefetch(id) => (appid, so_foco) = (Some(id), true),
                            Ficha::Icons(urls) => icons.extend(urls),
                        }
                        next = asked.try_recv().ok();
                    }
                    /* O FOCO SÓ PASSANDO não pede nada: rolando a grade, a loja da Steam
                     * receberia um pedido por capa e começaria a recusar. Parado um
                     * instante, a ficha é buscada e já está pronta quando abre. */
                    if so_foco && icons.is_empty() {
                        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                        if let Ok(outro) = asked.try_recv() {
                            adiado = Some(outro);
                            continue;
                        }
                    }
                    if appid.is_some() {
                        if let Some(antes) = em_curso.take() {
                            antes.abort();
                        }
                    }
                    let catalogue = Catalogue { root: catalogue.root().to_path_buf() };
                    let worker = worker.clone();
                    let tarefa = tokio::spawn(async move {
                    // Primeiro o texto (rápido), depois os ícones, por último
                    // a arte (mais pesada).
                    let info = match appid {
                        Some(id) => game_info(&catalogue, id).await,
                        None => None,
                    };
                    if appid.is_some() {
                        let shown = info.clone();
                        worker.publish(move |s| s.details = shown);
                    }
                    /* O FOCO TAMBÉM ADIANTA OS ÍCONES: os primeiros já estão no disco quando a
                     * ficha abre, e sobem para a placa no mesmo quadro. */
                    if so_foco {
                        if let Some(i) = info.as_ref() {
                            icons.extend(i.achievements.iter().take(12).map(|(_, url)| url.clone()));
                        }
                    }
                    if !icons.is_empty() {
                        fetch_named_icons(&worker, &icons, true).await;
                    }
                    /* A ARTE NÃO SEGURA A FILA: ela baixa à parte, e o próximo jogo pedido
                     * não espera o download da arte do anterior. */
                    if let (Some(id), Some(mut i)) = (appid, info) {
                        if ensure_hero(catalogue.root(), id, &i.fundo).await {
                            i.hero = true;
                            worker.publish(move |s| s.details = Some(i));
                        }
                    }
                    });
                    if appid.is_some() {
                        em_curso = Some(tarefa);
                    }
                }
            });
        });

        let (perto, perto_rx) = std::sync::mpsc::channel::<Vec<u32>>();
        let (pronta, aquecidas) = std::sync::mpsc::channel::<GameInfo>();
        let todos = shared.clone();
        let _ = std::thread::Builder::new()
            .name("vitrine-aquecer".into())
            .spawn(move || aquecer(todos, perto_rx, pronta));

        Self { commands, shared, details, perto, aquecidas }
    }

    pub fn send(&self, command: Command) {
        // O que a ficha aberta pede não espera atrás de um lote de capas.
        match command {
            Command::Details(appid) => {
                let _ = self.details.send(Ficha::Details(appid));
            }
            Command::Prefetch(appid) => {
                let _ = self.details.send(Ficha::Prefetch(appid));
            }
            Command::Icons(urls) => {
                let _ = self.details.send(Ficha::Icons(urls));
            }
            command => {
                let _ = self.commands.send(command);
            }
        }
    }

    /// Estes jogos estão na tela: as fichas deles vêm antes do resto do catálogo.
    pub fn perto(&self, appids: Vec<u32>) {
        if !appids.is_empty() {
            let _ = self.perto.send(appids);
        }
    }

    /// As fichas que a busca ao fundo trouxe desde a última vez.
    pub fn aquecidas(&self) -> impl Iterator<Item = GameInfo> + '_ {
        self.aquecidas.try_iter()
    }

    pub fn poll(&self, seen: &mut u64) -> Option<Snapshot> {
        let current = self
            .shared
            .version
            .load(std::sync::atomic::Ordering::Acquire);
        if current == *seen {
            return None;
        }
        *seen = current;
        Some(
            self.shared
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }
}

/// Busca os bytes de uma fonte (rede ou arquivo local), com o MOTIVO da falha
/// pronto para a tela: endereço morto, verificação anti-robô e rede caída
/// pedem coisas diferentes da pessoa.
/// A cópia pública de uma fonte do `hydralinks.cloud`, que responde 403 a todo
/// programa (verificação do Cloudflare). O Hydra não sofre com isso porque quem
/// baixa é o servidor dele; aqui, quando há cópia pública da mesma fonte, é ela
/// que vale. NÃO É CONTORNAR A VERIFICAÇÃO: é outro endereço, público.
fn copia_publica(url: &str) -> Option<String> {
    let nome = url.strip_prefix("https://hydralinks.cloud/sources/")?;
    let base = nome.strip_suffix(".json")?;
    (!base.is_empty() && base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        .then(|| format!("https://raw.githubusercontent.com/ArnamentGames/HydraLinks/refs/heads/main/{nome}"))
}

/// O aviso que fica na linha da fonte: a cópia não acompanha a original.
pub const AVISO_COPIA: &str ="usando a cópia pública do GitHub, parada desde fev/2025: pode estar desatualizada";

/// Baixa a fonte; bloqueada pelo Cloudflare, tenta a cópia pública. O segundo
/// valor diz se veio da cópia.
async fn baixar_fonte(url: &str) -> Result<(Vec<u8>, bool), String> {
    match get_source(url).await {
        Ok(bytes) => Ok((bytes, false)),
        Err(frase) if frase == CHALLENGE => {
            if let Some(copia) = copia_publica(url) {
                if let Ok(bytes) = get_source(&copia).await {
                    if Source::parse(&bytes).is_ok() {
                        return Ok((bytes, true));
                    }
                }
            }
            Err(frase)
        }
        Err(frase) => Err(frase),
    }
}

/// O maior arquivo de fonte aceito.
const FONTE_MAX: u64 = 256 << 20;

async fn get_source(url: &str) -> Result<Vec<u8>, String> {
    if let Some(path) = local_path(url) {
        return std::fs::read(&path).map_err(|e| format!("não li o arquivo da fonte: {e}"));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "não consegui preparar a conexão".to_string())?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "não consegui baixar a fonte: sem resposta do servidor".to_string())?;
    let status = response.status().as_u16();
    /* UM TETO. "Adicionar fonte" abre com o endereço copiado, e o copiado pode ser o
     * link direto de um jogo de dezenas de GB: ele vinha inteiro para a memória (60 s
     * de download, gigabytes numa rede rápida) e a falta de memória fecha o Tungsten.
     * A maior fonte conhecida tem dezenas de MB. */
    let grande = || format!("isso não é uma fonte: o endereço entrega um arquivo de mais de {} MB", FONTE_MAX >> 20);
    if response.content_length().is_some_and(|n| n > FONTE_MAX) {
        return Err(grande());
    }
    let mut response = response;
    let mut body = Vec::new();
    while let Some(pedaco) = response.chunk().await.map_err(|_| "a conexão caiu no meio da fonte".to_string())? {
        if (body.len() + pedaco.len()) as u64 > FONTE_MAX {
            return Err(grande());
        }
        body.extend_from_slice(&pedaco);
    }
    if (200..300).contains(&status) {
        Ok(body)
    } else if is_bot_challenge(status, &body) {
        Err(CHALLENGE.into())
    } else if status == 404 || status == 410 {
        Err(format!("a fonte não existe mais nesse endereço ({status})"))
    } else {
        Err(format!("o servidor da fonte recusou ({status})"))
    }
}

fn mark_protected(shared: &std::sync::Arc<Shared>, url: &str, challenged: bool) {
    let marked = url.to_string();
    shared.publish(move |s| {
        s.protected.retain(|u| *u != marked);
        if challenged {
            s.protected.push(marked);
        }
    });
}

/// Como o "Validar" e o "Importar" do Hydra num passo só. Devolve se a fonte
/// entrou na lista.
async fn add_validated(shared: &std::sync::Arc<Shared>, catalogue: &Catalogue, url: &str) -> bool {
    match baixar_fonte(url).await {
        Ok((bytes, da_copia)) => match Source::parse(&bytes) {
            Ok(source) => {
                let count = source.usable().count();
                if count == 0 {
                    shared.publish(|s| s.status = "a fonte não tem nenhum jogo baixável; não foi salva".into());
                    return false;
                }
                let name = source.name.clone();
                match catalogue.add_url(url).and_then(|_| catalogue.store(url, &bytes)) {
                    Ok(()) => {
                        catalogue.record(url, da_copia.then_some(AVISO_COPIA));
                        let copia = if da_copia { " (cópia pública do GitHub)" } else { "" };
                        shared.publish(move |s| s.status = format!("{name} adicionada: {count} jogos{copia}"));
                        true
                    }
                    Err(error) => {
                        shared.publish(move |s| s.status = format!("não gravei a fonte: {error}"));
                        false
                    }
                }
            }
            Err(error) => {
                let error: String = error.chars().take(80).collect();
                shared.publish(move |s| s.status = format!("não é uma fonte válida ({error}); não foi salva"));
                false
            }
        },
        Err(frase) if frase == CHALLENGE => {
            if catalogue.add_url(url).is_err() {
                shared.publish(|s| s.status = "não gravei a lista de fontes".into());
                return false;
            }
            catalogue.record(url, Some(CHALLENGE));
            mark_protected(shared, url, true);
            shared.publish(|s| {
                s.status = "fonte salva, mas o site pede verificação anti-robô: use Verificar fontes protegidas".into()
            });
            true
        }
        Err(frase) => {
            shared.publish(move |s| s.status = format!("{frase}; não foi salva"));
            false
        }
    }
}

async fn fetch_one(shared: &std::sync::Arc<Shared>, catalogue: &Catalogue, url: &str) {
    shared.publish(|s| {
        s.working = true;
        s.status = "baixando a fonte".into();
    });

    let result = baixar_fonte(url).await;
    let challenged = matches!(&result, Err(frase) if frase == CHALLENGE);
    mark_protected(shared, url, challenged);

    match result {
        Ok((bytes, da_copia)) => {
            /* Interpretar ANTES de guardar. Gravar um arquivo que depois não
             * abre trocaria uma falha visível agora por uma falha silenciosa
             * na próxima abertura. */
            match Source::parse(&bytes) {
                Ok(source) => {
                    let count = source.usable().count();
                    let name = source.name.clone();
                    if let Err(error) = catalogue.store(url, &bytes) {
                        shared.publish(move |s| s.status = format!("não gravei: {error}"));
                    } else {
                        catalogue.record(url, da_copia.then_some(AVISO_COPIA));
                        shared.publish(move |s| {
                            s.status = format!("{name}: {count} títulos")
                        });
                    }
                }
                Err(error) => {
                    let frase = format!("a fonte não é um JSON válido: {error}");
                    catalogue.record(url, Some(&frase));
                    shared.publish(move |s| s.status = frase);
                }
            }
        }
        // A cópia importada pelo navegador continua valendo; só não atualiza.
        Err(_) if challenged && catalogue.cached(url).is_some() => {
            catalogue.record(url, Some(CHALLENGE));
            let name = catalogue.cached(url).map(|s| s.name).unwrap_or_default();
            shared.publish(move |s| {
                s.status = format!("{name}: usando a cópia importada; o site pede verificação para atualizar")
            });
        }
        Err(frase) => {
            catalogue.record(url, Some(&frase));
            shared.publish(move |s| s.status = frase);
        }
    }

    shared.publish(|s| s.working = false);
}

fn publish_cached(
    shared: &std::sync::Arc<Shared>,
    catalogue: &Catalogue,
    steam: Option<&crate::steam::Index>,
) {
    /* Uma linha por endereço cadastrado, INCLUSIVE os que nunca baixaram. A
     * pessoa precisa ver que a fonte está lá e não veio; sem essa linha, a
     * única pista de um download que falhou seria a ausência de títulos, e
     * ausência não distingue "falhou" de "essa fonte é pequena". */
    let states = catalogue.states();
    // Cada fonte é lida uma vez só: são centenas de megabytes, e eram duas.
    let mut sources = Vec::new();
    let rows: Vec<Row> = catalogue
        .urls()
        .into_iter()
        .map(|url| {
            let state = states.get(&url).cloned().unwrap_or_default();
            let protected = state.problem == CHALLENGE;
            match catalogue.cached(&url) {
                Some(source) => {
                    let row = Row {
                        name: source.name.clone(),
                        titles: source.usable().count(),
                        cached: true,
                        updated: state.updated,
                        problem: state.problem,
                        protected,
                        url,
                    };
                    sources.push(source);
                    row
                }
                None => Row {
                    name: String::new(),
                    titles: 0,
                    cached: false,
                    updated: state.updated,
                    problem: state.problem,
                    protected,
                    url,
                },
            }
        })
        .collect();
    // A marca sobrevive a fechar e abrir: vem do estado gravado, não da memória.
    let protected: Vec<String> = rows.iter().filter(|r| r.protected).map(|r| r.url.clone()).collect();
    shared.publish(move |s| s.protected = protected);

    /* UM CARTÃO POR JOGO, com as opções de todas as fontes dentro — o mesmo
     * jogo aparece em várias fontes e às vezes várias vezes na mesma. A arte
     * vem do catálogo da Steam, casada pelo nome; sem casamento, degradê. */
    let mut titles = group_by_game(&sources, steam);
    drop(sources);
    por_as_capas(&mut titles, catalogue.root());

    let total = titles.len();
    let titles = std::sync::Arc::new(titles);
    // A tela já tem este (mesma assinatura, e ela tirou o último daqui): nada a preparar.
    let ja_tem = {
        let (antes, entrega) = {
            let s = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (s.titles.clone(), s.pronto.clone())
        };
        use crate::catalogo_pronto::assinatura;
        total > 0 && entrega.vazia() && assinatura(&antes) == assinatura(&titles)
    };
    let pronto = std::sync::Arc::new(if ja_tem { Default::default() } else { crate::catalogo_pronto::Entrega::com(crate::catalogo_pronto::Pronto::novo(titles.clone())) });
    // O catálogo velho é solto aqui, e não com o retrato trancado: a tela esperaria por isso.
    let mut velho = None;
    shared.publish(|s| {
        s.rows = rows;
        velho = Some((std::mem::replace(&mut s.titles, titles), std::mem::replace(&mut s.pronto, pronto)));
        s.status = if total == 0 {
            String::new()
        } else {
            format!("{total} no catálogo")
        };
    });
}

/// A capa de quem a Steam não casou, e a certa dos jogos de Switch 2.
fn por_as_capas(titles: &mut [Entry], raiz: &std::path::Path) {
    /* O JOGO DE CONSOLE, a caixa daquele console. Vem antes do índice geral, que casa só o
     * nome e prefere a versão de PC. */
    if titles.iter().any(|t| t.cover_url.is_empty() && !t.de_pc()) {
        if let Some(caixas) = crate::launchbox::Consoles::load(raiz) {
            for t in titles.iter_mut().filter(|t| t.cover_url.is_empty() && !t.de_pc()) {
                // As opções são o mesmo jogo escrito de jeitos diferentes; três bastam.
                let achada = std::iter::once(t.title.as_str()).chain(t.options.iter().take(3).map(|o| o.title.as_str()))
                    .find_map(|nome| caixas.cover(nome, &t.platform));
                if let Some(url) = achada { t.cover_url = url; }
            }
        }
    }
    // Quem a Steam não casou tenta a caixa do LaunchBox (ver launchbox.rs).
    if titles.iter().any(|t| t.cover_url.is_empty()) {
        if let Some(caixas) = crate::launchbox::Index::load(raiz) {
            for t in titles.iter_mut().filter(|t| t.cover_url.is_empty()) {
                let achada = if t.de_pc() { t.options.first().and_then(|o| caixas.cover(&o.title)).or_else(|| caixas.cover(&t.title)) } else { caixas.cover_de_console(&t.title) };
                if let Some(url) = achada {
                    t.cover_url = url;
                }
            }
        }
    }
    /* SWITCH 2: o nome sozinho casa com o jogo antigo de mesmo nome (o Ocarina
     * vinha com a arte do N64). A ordem: a caixa de Switch 2 do LaunchBox (em pé,
     * como o cartão), a imagem da Nintendo (quadrada) e só então o que o nome casou. */
    aplicar_capas_switch_2(titles, raiz);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tela_repetindo_a_lista_nao_enche_a_fila() {
        let (mut fila, mut da_tela) = (std::collections::VecDeque::from([(9, false)]), Default::default());
        for _ in 0..1000 {
            passar_na_frente(&mut fila, vec![1, 2, 3], &mut da_tela);
        }
        assert_eq!(fila, [(1, true), (2, true), (3, true), (9, false)]);
        // A rolagem traz mais um: só ele entra, na frente de todos.
        passar_na_frente(&mut fila, vec![2, 3, 4], &mut da_tela);
        assert_eq!(fila.front(), Some(&(4, true)));
        assert_eq!(fila.len(), 5);
    }

    const EXEMPLO: &str = r#"{
        "name": "Fonte de teste",
        "downloads": [
            { "title": "Jogo Um", "uris": ["magnet:?xt=urn:btih:0000000000000000000000000000000000000001"],
              "uploadDate": "2026-01-02T03:04:05", "fileSize": "12 GB" },
            { "title": "Jogo Dois", "uris": ["magnet:?xt=urn:btih:0000000000000000000000000000000000000002"] },
            { "title": "Sem endereço", "uris": [] },
            { "uris": ["magnet:?xt=sem-titulo"] }
        ]
    }"#;

    #[test]
    fn le_o_formato_do_hydra() {
        let source = Source::parse(EXEMPLO.as_bytes()).unwrap();
        assert_eq!(source.name, "Fonte de teste");
        assert_eq!(source.downloads.len(), 4);
        assert_eq!(source.downloads[0].file_size.as_deref(), Some("12 GB"));
    }

    #[test]
    fn campo_faltando_nao_derruba_a_lista_inteira() {
        // "Jogo Dois" nao tem data nem tamanho, e mesmo assim tem que entrar:
        // as fontes sao publicadas por pessoas diferentes e nem todas preenchem
        // tudo.
        let source = Source::parse(EXEMPLO.as_bytes()).unwrap();
        assert_eq!(source.downloads[1].title, "Jogo Dois");
        assert!(source.downloads[1].upload_date.is_none());
    }

    #[test]
    fn descarta_entrada_sem_titulo_ou_sem_endereco() {
        let source = Source::parse(EXEMPLO.as_bytes()).unwrap();
        let usable: Vec<&str> = source.usable().map(|d| d.title.as_str()).collect();
        assert_eq!(usable, vec!["Jogo Um", "Jogo Dois"]);
    }

    #[test]
    fn json_invalido_devolve_erro_e_nao_entra_em_panico() {
        assert!(Source::parse(b"{ isto nao e json").is_err());
        assert!(Source::parse(b"").is_err());
    }

    #[test]
    fn lista_de_fontes_ignora_comentario_e_linha_vazia() {
        let dir = std::env::temp_dir().join("vitrine-teste-fontes");
        let _ = std::fs::create_dir_all(dir.join("fontes"));
        let catalogue = Catalogue { root: dir.clone() };

        std::fs::write(
            catalogue.list_path(),
            "https://um.exemplo/fonte.json\n\n# desligada por enquanto\n#https://dois.exemplo/f.json\nhttps://tres.exemplo/f.json\n",
        )
        .unwrap();

        assert_eq!(
            catalogue.urls(),
            vec![
                "https://um.exemplo/fonte.json".to_string(),
                "https://tres.exemplo/f.json".to_string()
            ]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nao_cadastra_duas_vezes_nem_aceita_o_que_nao_e_endereco() {
        let dir = std::env::temp_dir().join("vitrine-teste-fontes-2");
        let _ = std::fs::create_dir_all(dir.join("fontes"));
        let catalogue = Catalogue { root: dir.clone() };

        assert!(catalogue.add_url("https://exemplo/fonte.json").unwrap());
        assert!(!catalogue.add_url("https://exemplo/fonte.json").unwrap());
        assert!(!catalogue.add_url("isto nao e um endereco").unwrap());
        assert_eq!(catalogue.urls().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `fontes.txt` salvo em ANSI (acento num caminho) era lido como vazio, e adicionar uma
    /// fonte gravava a lista só com ela.
    #[test]
    fn lista_em_ansi_nao_e_trocada_por_uma_fonte_so() {
        let dir = std::env::temp_dir().join(format!("vitrine-teste-fontes-ansi-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("fontes"));
        let catalogue = Catalogue { root: dir.clone() };
        let ansi = b"# minhas fontes\nhttps://exemplo/a.json\nD:\\Jogos\\A\xe7\xe3o\\b.json\n".to_vec();
        std::fs::write(catalogue.list_path(), &ansi).unwrap();
        assert!(catalogue.add_url("https://exemplo/c.json").is_err());
        assert!(catalogue.remove_url("https://exemplo/a.json").is_err());
        assert_eq!(std::fs::read(catalogue.list_path()).unwrap(), ansi);
        // A leitura continua: os endereços em ASCII seguem valendo.
        assert!(catalogue.urls().contains(&"https://exemplo/a.json".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

impl Service {
    /// Mudou algo desde `seen`, sem copiar o retrato. Ver a nota gêmea em
    /// `xbox::Service::changed`.
    pub fn changed(&self, seen: &mut u64) -> bool {
        let current = self
            .shared
            .version
            .load(std::sync::atomic::Ordering::Acquire);
        let changed = current != *seen;
        *seen = current;
        changed
    }
}

/// Garante que o índice da Steam está carregado, baixando-o se preciso.
///
/// A lista tem alguns megabytes e muda devagar — jogo novo entra, nada sai.
/// Baixar uma vez e guardar em disco é a diferença entre a segunda abertura
/// esperar a rede e não esperar.
async fn ensure_steam(
    shared: &std::sync::Arc<Shared>,
    catalogue: &Catalogue,
    index: &mut Option<crate::steam::Index>,
) {
    if index.is_some() {
        return;
    }
    carregar_lista_da_steam(shared, catalogue, index).await;
    if let Some(index) = index.as_mut() {
        aprender_buscas(index, catalogue.root());
    }
}

/// O que a busca da loja já respondeu: `{"chave do título": [appid, "nome"]}`, com
/// appid 0 para "não achou", para não perguntar de novo a cada abertura.
fn caminho_das_buscas(raiz: &std::path::Path) -> std::path::PathBuf {
    raiz.join("steam-busca.json")
}

fn ler_buscas(raiz: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read(caminho_das_buscas(raiz))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn gravar_buscas(raiz: &std::path::Path, buscas: &serde_json::Map<String, serde_json::Value>) {
    let caminho = caminho_das_buscas(raiz);
    let temporario = caminho.with_extension("parcial");
    if serde_json::to_vec(buscas).is_ok_and(|b| std::fs::write(&temporario, b).is_ok()) {
        let _ = std::fs::rename(&temporario, &caminho);
    }
}

fn aprender_buscas(index: &mut crate::steam::Index, raiz: &std::path::Path) {
    // A lista da Steam não traz o GTA V de 2015, e na loja ele virou "Legacy": a busca pelo
    // nome só acha o Enhanced, que é outro produto.
    index.aprender("Grand Theft Auto V", 271590, "Grand Theft Auto V");
    for (titulo, achado) in ler_buscas(raiz) {
        if let (Some(id), Some(nome)) = (achado[0].as_u64(), achado[1].as_str()) {
            if id != 0 {
                index.aprender(&titulo, id as u32, nome);
            }
        }
    }
}

/// A versão das formas de nome usadas na busca. Uma resposta "não achei" de versão
/// anterior é procurada de novo (as formas novas acham o que as antigas não achavam).
const BUSCA_VERSAO: u64 = 2;

/// Uma pergunta a cada 1,6 s: a busca da loja aceita cerca de 200 a cada 5 minutos.
const INTERVALO_BUSCA: std::time::Duration = std::time::Duration::from_millis(1600);

/* OS JOGOS QUE A LISTA NÃO TEM. A lista espelhada está incompleta (DiRT Rally, Blood
 * Bowl 3, Ravenlok, Trash Sailors): quem sobrou sem casar pergunta à busca pública da
 * loja, uma vez na vida. Só vale resposta com o MESMO nome: capa de outro jogo é pior
 * que nenhuma. Devolve quantos achou. */
async fn procurar_na_loja(
    shared: &std::sync::Arc<Shared>,
    catalogue: &Catalogue,
    steam: &mut Option<crate::steam::Index>,
) -> usize {
    let Some(index) = steam.as_mut() else { return 0 };
    let mut buscas = ler_buscas(catalogue.root());
    /* QUEM PROCURAR: só o cartão que ainda está SEM CAPA (o que já tem a do LaunchBox não
     * gasta pedido da loja, que tem limite), os de PC primeiro (é o que a Steam vende), e
     * também os que já deram "não achei" com as formas de nome antigas: a resposta
     * negativa sem a marca `BUSCA_VERSAO` é de antes e vale procurar de novo, uma vez. */
    let pendentes: Vec<String> = {
        let titulos = shared.titulos();
        let mut fila: Vec<(bool, String)> = titulos
            .iter()
            .filter(|e| e.appid == 0 && e.cover_url.is_empty())
            // Console de antes não se pergunta: a loja só tem o jogo de PC de mesmo nome. Eram
            // milhares de pedidos, um a cada 1,6 s, na frente dos que valem.
            .filter(|e| e.de_pc() || crate::library::console_de_agora(e.console()))
            .filter_map(|e| e.options.first().map(|o| (!e.de_pc(), o.title.clone())))
            .filter(|(_, t)| match buscas.get(t) {
                None => true,
                Some(v) => v[0].as_u64() == Some(0) && v.get(2).and_then(serde_json::Value::as_u64) != Some(BUSCA_VERSAO),
            })
            .collect();
        fila.sort_by_key(|(console, _)| *console);
        fila.dedup_by(|a, b| a.1 == b.1);
        fila.into_iter().map(|(_, t)| t).collect()
    };
    if pendentes.is_empty() {
        return 0;
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
    else {
        return 0;
    };
    let total = pendentes.len();
    let mut achados = 0;
    for (feitos, titulo) in pendentes.into_iter().enumerate() {
        // Cada aviso faz a tela reler a pasta de capas: de 25 em 25 basta.
        if feitos % 25 == 0 {
            shared.publish(move |s| s.status = format!("procurando capas na loja {feitos} de {total}"));
        }
        let termo = crate::steam::candidatos(&titulo).pop().unwrap_or_else(|| titulo.clone());
        let resposta = client
            .get("https://store.steampowered.com/api/storesearch/")
            .query(&[("l", "english"), ("cc", "US"), ("term", termo.as_str())])
            .send()
            .await;
        let Ok(resposta) = resposta else { break };
        // Limite da loja ou rede fora: para aqui, e a próxima abertura continua.
        if !resposta.status().is_success() {
            break;
        }
        let Ok(corpo) = resposta.bytes().await else { break };
        match crate::steam::achado_na_busca(&corpo, &titulo) {
            Some((id, nome)) => {
                index.aprender(&titulo, id, &nome);
                buscas.insert(titulo, serde_json::json!([id, nome]));
                achados += 1;
            }
            None => {
                buscas.insert(titulo, serde_json::json!([0, "", BUSCA_VERSAO]));
            }
        }
        if feitos % 10 == 9 {
            gravar_buscas(catalogue.root(), &buscas);
        }
        // Um lote achado já vira capa, em vez de esperar a lista inteira.
        if achados == 25 {
            break;
        }
        tokio::time::sleep(INTERVALO_BUSCA).await;
    }
    gravar_buscas(catalogue.root(), &buscas);
    shared.publish(|s| s.status.clear());
    achados
}

/// O número na Steam de um jogo de PC cujo nome na loja leva um apelido ("Attack on Titan 2
/// - A.O.T.2"), só com prova de que é o mesmo jogo:
///
/// 1. O APELIDO é um nome alternativo da mesma entrada de PC no LaunchBox ("A.O.T. 2"), ou
/// 2. a loja diz que é JOGO (não DLC, não vídeo) e o ANO de lançamento bate com o do
///    LaunchBox. O ano da loja às vezes é o de um relançamento: aí não casa, e a ficha
///    continua a do LaunchBox. Errar para o lado de não casar é o combinado.
///
/// "Attack on Titan - Episode 2" não passa por nenhuma das duas para "Attack on Titan".
pub(crate) async fn steam_pelo_apelido(titulo: &str, lb: &crate::launchbox_fichas::Indice, raiz: &std::path::Path) -> Option<(u32, String)> {
    let lb_id = lb.achar(titulo, Some("Windows"))?;
    let raiz = raiz.to_path_buf();
    let ficha = tokio::task::spawn_blocking(move || crate::launchbox_fichas::ficha(&raiz, lb_id)).await.ok().flatten()?;
    if ficha.plataforma != "Windows" {
        return None;
    }
    let ano = ficha.lancamento.get(..4).filter(|a| a.len() == 4 && a.bytes().all(|b| b.is_ascii_digit())).map(str::to_string);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let termo = crate::steam::candidatos(titulo).pop().unwrap_or_else(|| titulo.to_string());
    let resposta = client
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("l", "english"), ("cc", "US"), ("term", termo.as_str())])
        .send()
        .await
        .ok()?;
    if !resposta.status().is_success() {
        return None;
    }
    let corpo = resposta.bytes().await.ok()?;
    for (id, nome, apelido) in crate::steam::com_apelido_na_busca(&corpo, titulo) {
        if lb.e_o_mesmo(&apelido, lb_id) {
            return Some((id, nome));
        }
        let Some(ano) = ano.as_deref() else { continue };
        let detalhes = client
            .get("https://store.steampowered.com/api/appdetails")
            .query(&[("appids", id.to_string().as_str()), ("filters", "basic,release_date")])
            .send()
            .await
            .ok()?;
        let v: serde_json::Value = detalhes.json().await.ok()?;
        let d = &v[id.to_string()]["data"];
        if d["type"].as_str() == Some("game") && d["release_date"]["date"].as_str().is_some_and(|data| data.contains(ano)) {
            return Some((id, nome));
        }
    }
    None
}

/// Uma busca só na loja da Steam, pelo nome de um jogo.
pub(crate) async fn buscar_na_loja(titulo: &str) -> Option<(u32, String)> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let termo = crate::steam::candidatos(titulo).pop().unwrap_or_else(|| titulo.to_string());
    let resposta = client
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("l", "english"), ("cc", "US"), ("term", termo.as_str())])
        .send()
        .await
        .ok()?;
    if !resposta.status().is_success() {
        return None;
    }
    crate::steam::achado_na_busca(&resposta.bytes().await.ok()?, titulo)
}

/// As capas, e depois a busca dos que ficaram sem casar, até não achar mais nada.
/// A capa certa dos jogos de Switch 2 (ver a ordem em `publish_cached`).
fn aplicar_capas_switch_2(titles: &mut [Entry], raiz: &std::path::Path) {
    if !titles.iter().any(e_switch_2) {
        return;
    }
    let caixas_ns2 = crate::launchbox::Switch2::load(raiz);
    let nintendo = capas_switch_2(raiz);
    for t in titles.iter_mut().filter(|t| e_switch_2(t)) {
        let caixa = t.options.first().and_then(|o| caixas_ns2.cover(&o.title)).or_else(|| caixas_ns2.cover(&t.title));
        if let Some(url) = caixa.or_else(|| nintendo.get(&t.title).filter(|u| !u.is_empty()).cloned()) {
            t.cover_url = url;
        }
    }
}

/// Jogo de Switch 2 numa fonte: o pacote vem marcado `[NUP]`, o formato do console.
fn e_switch_2(t: &Entry) -> bool {
    t.console() == "Nintendo Switch 2" || t.options.iter().any(|o| o.title.to_ascii_uppercase().contains("[NUP]"))
}

/// Nome do jogo -> capa do Switch 2 na Nintendo ("" = a Nintendo não tem).
fn capas_switch_2(raiz: &std::path::Path) -> std::collections::HashMap<String, String> {
    std::fs::read(raiz.join("capas-switch2.json")).ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Pergunta à Nintendo a capa dos jogos de Switch 2 que ainda não têm resposta.
/// Quem a Nintendo não tem é perguntado de novo depois de um dia.
async fn buscar_capas_switch_2(shared: &std::sync::Arc<Shared>, catalogue: &Catalogue) -> bool {
    let arquivo = catalogue.root().join("capas-switch2.json");
    let velho = arquivo.metadata().and_then(|m| m.modified()).ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d > std::time::Duration::from_secs(24 * 60 * 60));
    let mut mapa = capas_switch_2(catalogue.root());
    let faltam: Vec<String> = {
        let titulos = shared.titulos();
        titulos.iter().filter(|t| e_switch_2(t))
            .filter(|t| match mapa.get(&t.title) { None => true, Some(u) => u.is_empty() && velho })
            .map(|t| t.title.clone()).collect()
    };
    if faltam.is_empty() {
        return false;
    }
    let mut mudou = false;
    for titulo in faltam.into_iter().take(200) {
        match crate::classic_art::capa_switch_2_por_nome(&titulo).await {
            Ok(url) => {
                mudou |= url.is_some();
                mapa.insert(titulo, url.unwrap_or_default());
            }
            Err(()) => break,
        }
    }
    if let Ok(bytes) = serde_json::to_vec(&mapa) {
        let _ = crate::update_store::atomic(&arquivo, &bytes);
    }
    mudou
}

async fn capas_e_busca(
    shared: &std::sync::Arc<Shared>,
    catalogue: &Catalogue,
    steam: &mut Option<crate::steam::Index>,
) {
    if buscar_capas_switch_2(shared, catalogue).await {
        publish_cached(shared, catalogue, steam.as_ref());
    }
    loop {
        fetch_catalogue_covers(shared, catalogue).await;
        if procurar_na_loja(shared, catalogue, steam).await == 0 {
            break;
        }
        publish_cached(shared, catalogue, steam.as_ref());
    }
    /* A Steam não tem mais nada: o LaunchBox, uma vez (e a cada 30 dias), só se
     * ainda houver cartão sem capa. */
    let faltam = {
        let titulos = shared.titulos();
        titulos.iter().any(|t| t.cover_url.is_empty())
            // O índice das caixas de console é novo: quem já tem o geral ainda não o tem.
            || (!crate::launchbox::consoles_path(catalogue.root()).is_file() && titulos.iter().any(|t| !t.de_pc()))
    };
    if faltam && crate::launchbox::stale(catalogue.root()) {
        shared.publish(|s| s.working = true);
        let aviso = shared.clone();
        let pronto = crate::launchbox::refresh(catalogue.root(), move |m| aviso.publish(move |s| s.status = m)).await;
        shared.publish(|s| { s.working = false; s.status.clear(); });
        if pronto {
            publish_cached(shared, catalogue, steam.as_ref());
            fetch_catalogue_covers(shared, catalogue).await;
        }
    }
}

async fn carregar_lista_da_steam(
    shared: &std::sync::Arc<Shared>,
    catalogue: &Catalogue,
    index: &mut Option<crate::steam::Index>,
) {

    let path = crate::steam::Index::cache_path(catalogue.root());

    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(parsed) = crate::steam::Index::parse(&bytes) {
            *index = Some(parsed);
            return;
        }
    }

    shared.publish(|s| {
        s.working = true;
        s.status = "baixando o catalogo da Steam".into();
    });

    // O primeiro endereço que responder com uma lista que interpreta, vence.
    let downloaded = async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
            .build()
            .ok()?;
        for url in crate::steam::APP_LIST_URLS {
            let Ok(response) = client.get(*url).send().await else { continue };
            if !response.status().is_success() {
                continue;
            }
            let Ok(bytes) = response.bytes().await else { continue };
            if crate::steam::Index::parse(&bytes).is_ok_and(|i| !i.is_empty()) {
                return Some(bytes.to_vec());
            }
        }
        None
    }
    .await;

    match downloaded {
        Some(bytes) => match crate::steam::Index::parse(&bytes) {
            Ok(parsed) => {
                // Interpretar antes de guardar: um arquivo que depois não abre
                // trocaria uma falha visível agora por uma silenciosa depois.
                let temporary = path.with_extension("parcial");
                if std::fs::write(&temporary, &bytes).is_ok() {
                    let _ = std::fs::rename(&temporary, &path);
                }
                let count = parsed.len();
                *index = Some(parsed);
                shared.publish(move |s| s.status = format!("{count} jogos no catálogo da Steam"));
            }
            Err(error) => shared.publish(move |s| {
                s.status = format!("o catálogo da Steam não abriu: {error}")
            }),
        },
        None => shared.publish(|s| s.status = "não consegui baixar o catálogo da Steam".into()),
    }

    shared.publish(|s| s.working = false);
}

/// Baixa a arte dos títulos de catálogo que já têm endereço.
async fn fetch_catalogue_covers(shared: &std::sync::Arc<Shared>, catalogue: &Catalogue) {
    let urls: Vec<String> = shared.titulos().iter().map(|entry| entry.cover_url.clone()).filter(|url| !url.is_empty()).collect();

    if urls.is_empty() {
        return;
    }

    shared.publish(|s| s.working = true);

    let cache = crate::covers::Cache::at(catalogue.root().join("capas"));
    let root = cache.root().to_path_buf();
    let progress = shared.clone();

    crate::covers::fetch_and_store(
        &urls,
        root,
        crate::covers::COVER_WIDTH,
        crate::covers::COVER_HEIGHT,
        move |done, total| {
            progress
                .publish(move |s| s.status = format!("capas do catalogo {done} de {total}"));
        },
    )
    .await;

    shared.publish(|s| {
        s.working = false;
        s.status.clear();
    });
}

/// Baixa a arte de uma lista de endereços, no cache das capas.
///
/// A PASTA É A DAS CAPAS, e não a do catálogo: os jogos instalados aparecem na
/// mesma grade que os do Xbox, e o vetor de texturas que a grade lê é um só.
/// Guardar noutro lugar seria ter a arte no disco e a grade sem ela.
async fn fetch_named_covers(
    shared: &std::sync::Arc<Shared>,
    _catalogue: &Catalogue,
    urls: &[String],
) {
    let (classic, pending): (Vec<String>, Vec<String>) = urls.iter()
        .filter(|url| !url.is_empty()).cloned().partition(|key| crate::classic_art::is_key(key));
    if !classic.is_empty() {
        shared.publish(|s| s.working = true);
        let progress = shared.clone();
        crate::classic_art::fetch(&classic, crate::covers::Cache::open().root().to_path_buf(), move |done, total| {
            progress.publish(|s| s.status = format!("capas dos Clássicos {done} de {total}"));
        }).await;
        shared.publish(|s| { s.working = false; s.status.clear(); });
    }
    if pending.is_empty() {
        return;
    }

    shared.publish(|s| s.working = true);

    let cache = crate::covers::Cache::open();
    let root = cache.root().to_path_buf();
    let progress = shared.clone();

    crate::covers::fetch_and_store(
        &pending,
        root,
        crate::covers::COVER_WIDTH,
        crate::covers::COVER_HEIGHT,
        move |done, total| {
            progress.publish(move |s| s.status = format!("capas {done} de {total}"));
        },
    )
    .await;

    shared.publish(|s| {
        s.working = false;
        s.status.clear();
    });
}

/// Baixa arte pequena no cache dos ícones.
///
/// A FOTO DE PERFIL E O ÍCONE DE CONQUISTA SÃO A MESMA COISA para este caminho:
/// imagem quadrada pequena, guardada em 128 por 128, lida pelo mesmo vetor de
/// texturas. Um caminho separado para a foto seria uma segunda cópia de tudo
/// isto para uma imagem.
/// `da_ficha`: a ficha aberta espera por eles, e é avisada mesmo que já estivessem no disco.
async fn fetch_named_icons(shared: &std::sync::Arc<Shared>, urls: &[String], da_ficha: bool) {
    let pending: Vec<String> = urls.iter().filter(|url| !url.is_empty()).cloned().collect();
    if pending.is_empty() {
        return;
    }

    let cache = crate::covers::Cache::icons();
    let root = cache.root().to_path_buf();

    let novos = crate::covers::fetch_and_store(
        &pending,
        root,
        crate::covers::ICON_SIDE,
        crate::covers::ICON_SIDE,
        |_, _| shared.publish(|_| {}),
    )
    .await;

    // Publicar mesmo sem mudar texto: é o pulso que faz o vetor de ícones
    // reler o diretório e achar o que acabou de chegar.
    if da_ficha || novos > 0 {
        shared.publish(|s| s.working = false);
    }
}

#[cfg(test)]
    #[test]
    #[ignore = "Read-only live snapshots downloaded by scripts/audit-sources.py"]
    fn audited_public_sources_use_the_production_parser(){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("artifacts/source-audit");
        for name in ["fitgirl","dodi","xatab","onlinefix","kaoskrew","gog","steamrip"]{
            let bytes=std::fs::read(root.join(format!("{name}.json"))).unwrap();let source=Source::parse(&bytes).unwrap();
            assert!(source.usable().count()>0);assert!(source.usable().all(|d|d.uris.iter().any(|u|supported_uri(u))));
            println!("source={name} total={} usable={}",source.downloads.len(),source.usable().count());
        }
    }

/// Auditoria das fontes reais da biblioteca do Hydra, com o parser de produção.
///
/// `VITRINE_SOURCE_AUDIT_DIR` aponta para uma pasta com os JSON baixados (nunca
/// os jogos). Para cada arquivo: se o parser aceita, quantos títulos são
/// baixáveis sem conta, só com Real-Debrid, ou por nenhum caminho nosso — a
/// mesma classificação que a fila usa (`queue::degraus_de`).
#[cfg(test)]
#[test]
#[ignore = "Lê JSON de fontes baixados à parte; não acessa a rede"]
fn hydra_library_sources_audit() {
    let Some(dir) = std::env::var_os("VITRINE_SOURCE_AUDIT_DIR") else { return };
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    files.sort();
    for path in files {
        let bytes = std::fs::read(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match Source::parse(&bytes) {
            Err(error) => println!("{name}\tERRO\t{}", error.chars().take(120).collect::<String>()),
            Ok(source) => {
                let (mut livre, mut so_rd, mut nenhum) = (0usize, 0usize, 0usize);
                let mut hosts = std::collections::BTreeMap::<String, usize>::new();
                for d in source.downloads.iter().filter(|d| !d.title.is_empty()) {
                    let mut melhor = 0u8; // 0 nenhum, 1 só RD, 2 sem conta
                    for uri in &d.uris {
                        let host = if uri.starts_with("magnet:") {
                            "magnet".to_string()
                        } else {
                            reqwest::Url::parse(uri).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "invalido".into())
                        };
                        *hosts.entry(host).or_default() += 1;
                        if !supported_uri(uri) {
                            continue;
                        }
                        let rota = crate::queue::route_of(uri);
                        use crate::queue::Route;
                        melhor = melhor.max(match rota {
                            Route::Torrent | Route::Direct | Route::Native => 2,
                            Route::DebridOnly => 1,
                            Route::Unsupported => 0,
                        });
                    }
                    match melhor { 2 => livre += 1, 1 => so_rd += 1, _ => nenhum += 1 }
                }
                let mut top: Vec<_> = hosts.into_iter().collect();
                top.sort_by(|a, b| b.1.cmp(&a.1));
                let top: Vec<String> = top.iter().take(6).map(|(h, n)| format!("{h}:{n}")).collect();
                println!("{name}\tOK\t{}\tlivre={livre}\tso_rd={so_rd}\tnenhum={nenhum}\t{}", source.name, top.join(","));
            }
        }
    }
}

#[cfg(test)]
#[test]
fn local_json_sources_and_cloudflare_challenge_are_recognized() {
    let dir = std::env::temp_dir().join("vitrine-fonte-local");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("fit girl.json");
    std::fs::write(&file, br#"{"name":"Local","downloads":[{"title":"Jogo","uris":["magnet:?xt=urn:btih:0123456789012345678901234567890123456789"]}]}"#).unwrap();
    let text = file.to_string_lossy().into_owned();
    assert_eq!(local_path(&text).as_deref(), Some(file.as_path()));
    let url = format!("file:///{}", text.replace('\\', "/").replace(' ', "%20"));
    assert_eq!(local_path(&url).map(|p| p.is_file()), Some(true));
    assert!(local_path(r"C:\nao\existe.json").is_none());
    assert!(local_path("https://x/a.json").is_none());
    assert!(local_path(&dir.join("x.txt").to_string_lossy()).is_none());
    // Corpo real devolvido pelo hydralinks.cloud em 20/10/2026, encurtado.
    let challenge = b"<!DOCTYPE html><html lang=\"en-US\"><head><title>Just a moment...</title>";
    assert!(is_bot_challenge(403, challenge));
    assert!(!is_bot_challenge(200, challenge));
    assert!(!is_bot_challenge(403, b"forbidden"));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(test)]
#[test]
fn saved_browser_files_match_the_protected_source() {
    let pending = vec![
        "https://hydralinks.cloud/sources/fitgirl.json".to_string(),
        "https://hydralinks.cloud/sources/atop-games.json".to_string(),
        "https://trash-xrl.github.io/Fonte%20teste.json".to_string(),
    ];
    assert_eq!(saved_stem(&pending[0]), "fitgirl");
    assert_eq!(match_saved(&pending, "fitgirl"), Some(0));
    assert_eq!(match_saved(&pending, "FitGirl (1)"), Some(0), "nome repetido no Downloads");
    assert_eq!(match_saved(&pending, "atop-games"), Some(1));
    assert_eq!(match_saved(&pending, "Fonte teste"), Some(2));
    assert_eq!(match_saved(&pending, "fitgirl-old"), None, "outro arquivo com o mesmo começo");
    assert_eq!(match_saved(&pending, "dodi"), None);
}

/// Só o endereço exato de uma fonte vira cópia: um link forjado não aponta a
/// busca para outro caminho do repositório.
#[cfg(test)]
#[test]
fn copia_publica_so_do_endereco_exato() {
    assert_eq!(
        copia_publica("https://hydralinks.cloud/sources/fitgirl.json").as_deref(),
        Some("https://raw.githubusercontent.com/ArnamentGames/HydraLinks/refs/heads/main/fitgirl.json")
    );
    assert!(copia_publica("https://hydralinks.cloud/sources/atop-games.json").is_some());
    for url in [
        "https://hydralinks.cloud/sources/../x.json",
        "https://hydralinks.cloud/sources/a/b.json",
        "https://hydralinks.cloud/sources/.json",
        "https://hydralinks.cloud/sources/x.txt",
        "https://hydralinks.cloud.mal.com/sources/x.json",
        "http://hydralinks.cloud/sources/x.json",
        "https://exemplo.com/fitgirl.json",
    ] {
        assert!(copia_publica(url).is_none(), "{url}");
    }
}

/// O caminho inteiro da importação, com pastas temporárias: a fonte está
/// protegida, um HTML salvo por engano NÃO vira a fonte, o `.json` salvo
/// pelo navegador (com o ` (1)` que ele acrescenta) vira, a marca de
/// protegida sai e a republicação é pedida.
#[cfg(test)]
#[test]
fn browser_saved_file_becomes_the_protected_source() {
    let base = std::env::temp_dir().join(format!("vitrine-importa-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let downloads = base.join("Downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let catalogue = Catalogue::at(base.join("perfil"));
    let url = "https://hydralinks.cloud/sources/fitgirl.json".to_string();
    let shared = std::sync::Arc::new(Shared {
        version: std::sync::atomic::AtomicU64::new(0),
        snapshot: std::sync::Mutex::new(Snapshot { protected: vec![url.clone()], ..Default::default() }),
    });
    let (resend, mut inbox) = tokio::sync::mpsc::unbounded_channel();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let since = std::time::SystemTime::now();
        let watcher = tokio::spawn(watch_folder(
            shared.clone(), vec![url.clone()], since, resend, downloads.clone(), Catalogue::at(base.join("perfil")),
        ));
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        std::fs::write(downloads.join("fitgirl.json"), b"<html>Just a moment...</html>").unwrap();
        std::fs::write(
            downloads.join("fitgirl (1).json"),
            br#"{"name":"FitGirl","downloads":[{"title":"Jogo","uris":["magnet:?xt=urn:btih:0123456789012345678901234567890123456789"],"fileSize":"1 GB"}]}"#,
        )
        .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(20), watcher).await.unwrap().unwrap();
    });
    let snapshot = shared.snapshot.lock().unwrap().clone();
    assert!(snapshot.protected.is_empty(), "{:?}", snapshot.protected);
    assert!(snapshot.status.contains("FitGirl importada: 1 títulos"), "{}", snapshot.status);
    assert_eq!(catalogue.cached(&url).map(|s| s.name), Some("FitGirl".into()));
    assert!(matches!(inbox.try_recv(), Ok(Command::LoadCached)));
    let _ = std::fs::remove_dir_all(base);
}

/// Um nome curto para a tela quando a fonte nunca baixou: o arquivo do
/// endereço (`fitgirl.json`) ou o próprio endereço.
pub fn short_name(url: &str) -> String {
    let stem = saved_stem(url);
    if stem.is_empty() { url.to_string() } else { format!("{stem}.json") }
}

/// Como o Hydra: só entra na lista o que valida. Fonte válida entra com a
/// cópia e o estado; sem jogos, JSON inválido ou repetida não entram; remover
/// tira a linha, a cópia e o estado sem mexer em comentários nem nas outras.
#[cfg(test)]
#[test]
fn sources_are_validated_before_saving_and_can_be_removed() {
    let base = std::env::temp_dir().join(format!("vitrine-gerencia-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let catalogue = Catalogue::at(base.join("perfil"));
    let shared = std::sync::Arc::new(Shared {
        version: std::sync::atomic::AtomicU64::new(0),
        snapshot: std::sync::Mutex::new(Snapshot::default()),
    });
    let write = |name: &str, body: &[u8]| {
        let path = base.join(name);
        std::fs::write(&path, body).unwrap();
        path.to_string_lossy().into_owned()
    };
    let good = write("boa.json", br#"{"name":"Boa","downloads":[{"title":"Jogo","uris":["magnet:?xt=urn:btih:0123456789012345678901234567890123456789"]}]}"#);
    let empty = write("vazia.json", br#"{"name":"Vazia","downloads":[{"title":"Sem link","uris":[]}]}"#);
    let broken = write("quebrada.json", b"<html>nao e json</html>");
    std::fs::write(catalogue.list_path(), "# minhas fontes\nhttps://outra.example/x.json\n").unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        assert!(add_validated(&shared, &catalogue, &good).await);
        assert!(shared.snapshot.lock().unwrap().status.contains("Boa adicionada: 1 jogos"));
        assert!(!add_validated(&shared, &catalogue, &empty).await);
        assert!(shared.snapshot.lock().unwrap().status.contains("não foi salva"));
        assert!(!add_validated(&shared, &catalogue, &broken).await);
        assert!(!add_validated(&shared, &catalogue, "https://127.0.0.1:9/nao-existe.json").await);
    });
    assert_eq!(catalogue.urls(), vec!["https://outra.example/x.json".to_string(), good.clone()]);
    assert_eq!(catalogue.cached(&good).map(|s| s.name), Some("Boa".into()));
    assert!(!catalogue.states()[&good].updated.is_empty());

    assert!(catalogue.remove_url(&good).unwrap());
    assert!(!catalogue.remove_url(&good).unwrap(), "segunda remoção não acha nada");
    assert!(catalogue.cached(&good).is_none() && !catalogue.states().contains_key(&good));
    let list = std::fs::read_to_string(catalogue.list_path()).unwrap();
    assert_eq!(list, "# minhas fontes\nhttps://outra.example/x.json\n");
    let _ = std::fs::remove_dir_all(base);
}

/// Com dados reais: quantos títulos das fontes casam com a Steam (capa e nome
/// oficiais) e em quantos jogos eles se agrupam. `VITRINE_APPLIST` aponta
/// para a lista da Steam; `VITRINE_SOURCE_AUDIT_DIR`, para os JSON das fontes.
#[cfg(test)]
#[test]
#[ignore = "Lê a lista da Steam e fontes baixadas à parte"]
fn real_catalogue_groups_by_game() {
    let (Some(applist), Some(dir)) = (std::env::var_os("VITRINE_APPLIST"), std::env::var_os("VITRINE_SOURCE_AUDIT_DIR")) else { return };
    let index = crate::steam::Index::parse(&std::fs::read(applist).unwrap()).unwrap();
    let mut sources = Vec::new();
    for name in ["65.json", "07.json", "22.json", "45.json"] {
        sources.push(Source::parse(&std::fs::read(std::path::Path::new(&dir).join(name)).unwrap()).unwrap());
    }
    let repacks: usize = sources.iter().map(|s| s.usable().count()).sum();
    let matched = sources.iter().flat_map(|s| s.usable()).filter(|d| index.find(&d.title).is_some()).count();
    let games = group_by_game(&sources, Some(&index));
    let with_cover = games.iter().filter(|g| !g.cover_url.is_empty()).count();
    let multi = games.iter().filter(|g| g.options.len() > 1).count();
    println!("indice steam: {} nomes", index.len());
    println!("repacks: {repacks}; casados com a Steam: {matched} ({:.1}%)", matched as f32 * 100.0 / repacks as f32);
    println!("jogos depois de agrupar: {}; com capa: {with_cover} ({:.1}%); com mais de uma opcao: {multi}", games.len(), with_cover as f32 * 100.0 / games.len() as f32);
    for g in games.iter().filter(|g| g.options.len() > 2).take(5) {
        println!("  {} -> {} opcoes: {}", g.title, g.options.len(), g.options.iter().map(|o| o.source_name.as_str()).collect::<Vec<_>>().join(", "));
    }
    for g in games.iter().filter(|g| g.cover_url.is_empty()).take(8) {
        println!("  sem casamento: {}", g.options[0].title);
    }
}

/// O catálogo agrupado de uma pasta da Vitrine, como a tela o monta. Só testes.
#[cfg(test)]
pub fn auditoria_titulos(perfil: &std::path::Path) -> Vec<Entry> {
    let mut index = crate::steam::Index::parse(&std::fs::read(crate::steam::Index::cache_path(perfil)).unwrap()).unwrap();
    aprender_buscas(&mut index, perfil);
    let sources: Vec<Source> = std::fs::read_dir(perfil.join("fontes")).unwrap().flatten()
        .filter_map(|e| Source::parse(&std::fs::read(e.path()).ok()?).ok()).collect();
    group_by_game(&sources, Some(&index))
}

/// A AUDITORIA DAS CAPAS: `VITRINE_PERFIL` é uma pasta da Vitrine (`fontes`, `capas`,
/// `steam-applist.json`); escreve em `VITRINE_AUDITORIA` uma linha por jogo do
/// catálogo: appid, se a capa está no cache, nome no cartão, título cru.
#[cfg(test)]
#[test]
#[ignore = "VITRINE_PERFIL e VITRINE_AUDITORIA"]
fn auditoria_das_capas() {
    use std::io::Write;
    let perfil = std::path::PathBuf::from(std::env::var_os("VITRINE_PERFIL").unwrap());
    let mut index = crate::steam::Index::parse(&std::fs::read(crate::steam::Index::cache_path(&perfil)).unwrap()).unwrap();
    aprender_buscas(&mut index, &perfil);
    let mut sources = Vec::new();
    for entrada in std::fs::read_dir(perfil.join("fontes")).unwrap().flatten() {
        if let Ok(fonte) = Source::parse(&std::fs::read(entrada.path()).unwrap()) {
            sources.push(fonte);
        }
    }
    let mut games = group_by_game(&sources, Some(&index));
    // O mesmo caminho da tela: a caixa do LaunchBox para quem a Steam não casou, e o Switch 2.
    let steam_sem: usize = games.iter().filter(|g| g.cover_url.is_empty()).count();
    if let Some(caixas) = crate::launchbox::Index::load(&perfil) {
        for t in games.iter_mut().filter(|t| t.cover_url.is_empty()) {
            if let Some(url) = t.options.first().and_then(|o| caixas.cover(&o.title)).or_else(|| caixas.cover(&t.title)) { t.cover_url = url; }
        }
    }
    aplicar_capas_switch_2(&mut games, &perfil);
    println!("sem capa da Steam {steam_sem} | sem capa depois do LaunchBox {}", games.iter().filter(|g| g.cover_url.is_empty()).count());
    let cache = crate::covers::Cache::at(perfil.join("capas"));
    let mut saida = std::fs::File::create(std::env::var_os("VITRINE_AUDITORIA").unwrap()).unwrap();
    let mut com_capa = 0;
    for g in &games {
        let tem = !g.cover_url.is_empty() && cache.get(&g.cover_url).is_some();
        com_capa += usize::from(tem);
        writeln!(saida, "{}\t{}\t{}\t{}\t{}\t{}\t{}", g.appid, u8::from(tem), g.title, g.options[0].title, g.platform, g.options[0].source_name, u8::from(!g.cover_url.is_empty())).unwrap();
    }
    println!("fontes {} | jogos {} | casados {} | com capa no cache {}", sources.len(), games.len(), games.iter().filter(|g| g.appid != 0).count(), com_capa);
}

/// O retrato dos jogos de console das fontes, com a capa que cada um leva: `VITRINE_PERFIL`
/// (uma pasta da Vitrine, só lida) e `VITRINE_AUDITORIA` (um JSON por linha).
#[cfg(test)]
#[test]
#[ignore = "VITRINE_PERFIL e VITRINE_AUDITORIA"]
fn auditoria_dos_consoles() {
    use std::io::Write;
    let perfil = std::path::PathBuf::from(std::env::var_os("VITRINE_PERFIL").unwrap());
    let mut titulos = auditoria_titulos(&perfil);
    por_as_capas(&mut titulos, &perfil);
    let cache = crate::covers::Cache::at(perfil.join("capas"));
    let mut saida = std::io::BufWriter::new(std::fs::File::create(std::env::var_os("VITRINE_AUDITORIA").unwrap()).unwrap());
    for t in &titulos {
        let opcoes: Vec<_> = t.options.iter().map(|o| serde_json::json!([o.platform, o.title])).collect();
        writeln!(saida, "{}", serde_json::json!({"t": t.title, "p": t.platform, "a": t.appid, "c": t.cover_url, "tem": cache.has(&t.cover_url), "o": opcoes})).unwrap();
    }
}

/// Um jogo, várias fontes: vira UM cartão com o nome e a capa da Steam e uma
/// opção por repack, na ordem das fontes. Sem casamento, o nome limpo agrupa.
#[cfg(test)]
#[test]
fn same_game_from_many_sources_becomes_one_card_with_options() {
    let index = crate::steam::Index::parse(br#"[{"appid":367520,"name":"Hollow Knight"}]"#).unwrap();
    let a = Source::parse(br#"{"name":"FitGirl","downloads":[
        {"title":"Hollow Knight v1.5.78 [FitGirl Repack]","uris":["magnet:?xt=urn:btih:0123456789012345678901234567890123456789"],"fileSize":"1.1 GB","uploadDate":"2024-01-02T00:00:00Z"},
        {"title":"Jogo Indie Sem Steam v2.0","uris":["https://pixeldrain.com/u/abc123"]}]}"#).unwrap();
    let b = Source::parse(br#"{"name":"SteamRIP","downloads":[
        {"title":"Hollow Knight Free Download (Build 9999)","uris":["https://gofile.io/d/x"],"fileSize":"2 GB"},
        {"title":"Jogo Indie Sem Steam - Free Download","uris":["magnet:?xt=urn:btih:9876543210987654321098765432109876543210"]}]}"#).unwrap();
    let games = group_by_game(&[a, b], Some(&index));
    assert_eq!(games.len(), 2, "{:?}", games.iter().map(|g| &g.title).collect::<Vec<_>>());
    let hk = games.iter().find(|g| g.title == "Hollow Knight").unwrap();
    assert_eq!(hk.cover_url, crate::steam::cover_url(367520));
    assert_eq!(hk.options.iter().map(|o| o.source_name.as_str()).collect::<Vec<_>>(), ["FitGirl", "SteamRIP"]);
    assert_eq!(hk.options[0].upload_date, "2024-01-02T00:00:00Z");
    assert_eq!(hk.uri, hk.options[0].uri);
    let indie = games.iter().find(|g| g.title == "Jogo Indie Sem Steam").unwrap();
    assert!(indie.cover_url.is_empty());
    assert_eq!(indie.options.len(), 2);
    assert!(hk.de_pc());
    let console = |de: &str| Source::parse(format!(r#"{{"name":"{de}","downloads":[{{"title":"Hollow Knight","platform":"ns","uris":["https://gofile.io/d/y"]}}]}}"#).as_bytes()).unwrap();
    let so_switch = group_by_game(&[console("A")], Some(&index));
    assert_eq!((so_switch[0].platform.as_str(), so_switch[0].de_pc()), ("ns", false));
    let pc = Source::parse(br#"{"name":"B","downloads":[{"title":"Hollow Knight v1.5","uris":["https://gofile.io/d/z"]}]}"#).unwrap();
    let os_dois = group_by_game(&[console("A"), pc], Some(&index));
    assert_eq!(os_dois.iter().map(|e| (e.platform.as_str(), e.options.len())).collect::<Vec<_>>(), [("ns", 1), ("", 1)], "um cartão para cada, com o download dele");
}

/// O God of War das fontes: o de PC, o de PS2 e o de PS5 são três cartões. Só os de agora
/// levam a capa e o número da Steam; o de PS2 leva a caixa do PS2.
#[cfg(test)]
#[test]
fn cada_console_tem_o_cartao_e_a_capa_dele() {
    let index = crate::steam::Index::parse(br#"[{"appid":1593500,"name":"God of War"}]"#).unwrap();
    let fonte = Source::parse(br#"{"name":"A","downloads":[
        {"title":"God of War","platform":"ps5","uris":["https://gofile.io/d/1"]},
        {"title":"God of War v1.0 [FitGirl Repack]","uris":["https://gofile.io/d/2"]},
        {"title":"God of War [ENG|NTSC]","platform":"ps2","uris":["https://gofile.io/d/3"]},
        {"title":"GOD OF WAR [RUS|PAL]","platform":"PS2","uris":["https://gofile.io/d/4"]},
        {"title":"Aladdin (USA)","platform":"snes","uris":["https://gofile.io/d/5"]},
        {"title":"Aladdin (Asia) (Pirate)","platform":"nes","uris":["https://gofile.io/d/6"]},
        {"title":"Legend of Zelda, The - Majora's Mask (USA)","platform":"n64","uris":["https://gofile.io/d/7"]},
        {"title":"Legend of Zelda, The - Ocarina of Time (USA) (Rev 2)","platform":"n64","uris":["https://gofile.io/d/8"]},
        {"title":"Legend of Zelda, The - Ocarina of Time (Europe)","platform":"n64","uris":["https://gofile.io/d/9"]},
        {"title":"God of War - Ragnarok [NSZ]","platform":"ps4","uris":["https://gofile.io/d/10"]}]}"#).unwrap();
    let mut jogos = group_by_game(&[fonte], Some(&index));
    let de = |jogos: &[Entry], console: &str| jogos.iter().find(|j| j.console() == console).cloned().unwrap();
    assert_eq!(jogos.len(), 8, "{:?}", jogos.iter().map(|j| &j.title).collect::<Vec<_>>());
    let n64: Vec<_> = jogos.iter().filter(|j| j.console() == "Nintendo 64").map(|j| (j.title.as_str(), j.options.len())).collect();
    assert_eq!(n64, [("The Legend of Zelda - Majora's Mask", 1), ("The Legend of Zelda - Ocarina of Time", 2)]);
    assert_eq!((de(&jogos, "PlayStation 4").appid, de(&jogos, "PlayStation 4").title.as_str()), (0, "God of War - Ragnarok"), "o subtítulo é outro jogo");
    assert_eq!((de(&jogos, "").appid, de(&jogos, "PlayStation 5").appid), (1593500, 1593500));
    let ps2 = de(&jogos, "PlayStation 2");
    assert_eq!((ps2.appid, ps2.options.len(), ps2.cover_url.as_str()), (0, 2, ""));
    let raiz = std::env::temp_dir().join(format!("vitrine-capas-console-{}", std::process::id()));
    std::fs::create_dir_all(&raiz).unwrap();
    std::fs::write(crate::launchbox::consoles_path(&raiz), "Sony Playstation 2\tgodofwar\tps2.jpg\nSuper Nintendo Entertainment System\taladdin\tsnes.jpg\n").unwrap();
    std::fs::write(crate::launchbox::index_path(&raiz), "godofwar\tgeral.jpg\naladdin\tmega.jpg\nthelegendofzelda\tserie.jpg\n").unwrap();
    por_as_capas(&mut jogos, &raiz);
    assert!(de(&jogos, "PlayStation 2").cover_url.ends_with("/ps2.jpg"));
    assert!(de(&jogos, "Super Nintendo").cover_url.ends_with("/snes.jpg"));
    assert!(de(&jogos, "PlayStation 5").cover_url.contains("1593500"));
    assert!(de(&jogos, "NES").cover_url.ends_with("/mega.jpg"), "sem caixa no console dele: a do mesmo jogo noutro");
    assert_eq!(de(&jogos, "Nintendo 64").cover_url, "", "a capa da série não é a do jogo");
    let _ = std::fs::remove_dir_all(&raiz);
}

#[cfg(test)]
#[test]
fn best_link_wins_over_first_link() {
    let uris = vec![
        "https://paste.fitgirl-repacks.site/?abc".to_string(),
        "https://1fichier.com/?x".to_string(),
        "magnet:?xt=urn:btih:0123456789012345678901234567890123456789".to_string(),
    ];
    assert!(best_uri(&uris).unwrap().starts_with("magnet:"));
    let hosters = vec!["https://gofile.io/d/x".to_string(), "https://pixeldrain.com/u/abc123".to_string()];
    assert_eq!(best_uri(&hosters).as_deref(), Some("https://pixeldrain.com/u/abc123"));
    assert_eq!(best_uri(&["ftp://x".to_string()]), None);
}

/// O que a ficha mostra de um jogo, vindo da loja Steam: o mesmo tipo de
/// informação que o Hydra exibe (nota, lançamento, estúdio, gêneros).
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GameInfo {
    /// Veio do lote (sem conquistas nem Metacritic): a busca de um em um completa.
    pub parcial: bool,
    pub appid: u32,
    pub name: String,
    pub description: String,
    pub developers: String,
    pub publishers: String,
    /// Como a loja escreve ("24/fev./2017"); vazio se não houver.
    pub release: String,
    /// "2017", tirado da data.
    pub year: String,
    pub genres: String,
    /// 0 quando não há nota do Metacritic.
    pub metacritic: u8,
    /// "Extremamente positivas"; vazio sem avaliações.
    pub reviews: String,
    /// Porcentagem de avaliações positivas e o total.
    pub reviews_pct: u8,
    pub reviews_total: u32,
    /// 0 sem suporte, 1 parcial, 2 total.
    pub controller: u8,
    /// Quantas conquistas a loja lista; 0 sem conquistas.
    pub achievements_total: u32,
    /// As conquistas em destaque na página da loja: (nome, endereço do ícone).
    pub achievements: Vec<(String, String)>,
    /// A arte horizontal (hero) já está no cache `heroes`, pronta para subir.
    #[serde(skip)]
    pub hero: bool,
    /// As capturas de tela da loja (1920×1080), na ordem da página.
    pub screenshots: Vec<String>,
    /// O manifesto DASH (H.264) do trailer em destaque; vazio sem trailer.
    pub trailer: String,
    /// O HowLongToBeat e as notas do Metacritic já foram buscados (ver `buscar_extras`).
    /// A busca ao fundo não os pede: só a ficha aberta.
    pub extras: bool,
    /// Quanto tempo leva para terminar, do HowLongToBeat: (rótulo, duração), até três.
    /// "História", "12½ h".
    pub hltb: Vec<(String, String)>,
    /// O nome do jogo no endereço do Metacritic, tirado do link que a loja dá.
    pub meta_slug: String,
    /// Quantas críticas formam a nota do Metacritic.
    pub meta_criticas: u32,
    /// A nota dos usuários do Metacritic vezes dez (85 = 8,5); 0 sem nota.
    pub meta_usuarios: u8,
    /// Quantas avaliações de usuários.
    pub meta_avaliacoes: u32,
    /// "Aclamação universal", "Geralmente favoráveis"…
    pub meta_frase: String,
    /// O selo "Must-play" do Metacritic.
    pub meta_must: bool,
    /// A arte de fundo quando ela não é a da Steam (ficha do LaunchBox).
    pub fundo: String,
    /// A plataforma, no nome do LaunchBox ("Sony Playstation 2"); vazia nas da Steam.
    pub plataforma: String,
    /// A lista inteira de conquistas que veio de fora da Steam (Exophase): nome, descrição,
    /// ícone e quantos por cento dos jogadores têm.
    pub lista_conquistas: Vec<(String, String, String, f32)>,
    /// O Exophase respondeu. Sem isto, lista vazia é "não deu para saber", e a ficha aberta
    /// depois de uma hora pergunta de novo.
    #[serde(default)]
    pub conquistas_vistas: bool,
    /// De onde vem a nota dos jogadores (`reviews*`): vazio é a Steam; "LaunchBox" nas
    /// fichas dos consoles, com a nota da comunidade de lá.
    #[serde(default)]
    pub fonte_avaliacoes: String,
    /// Até quantos jogam juntos ("1-2"), da ficha do LaunchBox.
    #[serde(default)]
    pub jogadores: String,
    /// A revisão da ficha do LaunchBox guardada (ver `REV_LB`).
    #[serde(default)]
    pub rev_lb: u8,
}

/// Sobe quando a ficha do LaunchBox ganha campos: as guardadas antes são refeitas.
/// 1: nota da comunidade, jogadores e o Metacritic/HLTB dos consoles clássicos.
pub const REV_LB: u8 = 1;

impl GameInfo {
    /// "Steam" ou "LaunchBox": quem dá a nota dos jogadores mostrada na ficha.
    pub fn onde_avaliam(&self) -> &str {
        if self.fonte_avaliacoes.is_empty() { "Steam" } else { &self.fonte_avaliacoes }
    }
}

/// A nota da comunidade do LaunchBox (0 a 5) como as faixas da Steam: (rótulo, %).
pub fn faixa_da_comunidade(nota: f32) -> (&'static str, u8) {
    let pct = (nota.clamp(0.0, 5.0) * 20.0).round() as u8;
    let rotulo = match pct {
        90.. => "Aclamado",
        80..=89 => "Muito positivas",
        70..=79 => "Positivas",
        55..=69 => "Ligeiramente positivas",
        45..=54 => "Neutras",
        30..=44 => "Ligeiramente negativas",
        _ => "Negativas",
    };
    (rotulo, pct)
}

/// A chave que o próprio site do Metacritic usa para ler o servidor dele.
pub(crate) const METACRITIC_CHAVE: &str = "1MOZgmNFxvmljaQR1X9KAij9Mo4xAY3u";

/// O nome do jogo no Metacritic, a partir do link da loja Steam
/// (`https://www.metacritic.com/game/pc/sekiro-shadows-die-twice?ftag=…`).
pub fn metacritic_slug(url: &str) -> String {
    let caminho = url.split(['?', '#']).next().unwrap_or("");
    let slug = caminho.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let ok = caminho.contains("metacritic.com/game/") && !slug.is_empty() && slug != "game"
        && slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '!');
    if ok { slug.to_string() } else { String::new() }
}

/// O nome que o Metacritic daria a um jogo, pelo título: minúsculas, sem apóstrofo, e
/// o que não é letra nem número vira hífen ("Lies of P" → "lies-of-p"). É um palpite,
/// usado quando a loja não traz o link; quem chama confere o título da resposta.
/// "é" → "e", "ç" → "c": o Metacritic e as buscas escrevem sem acento ("Pokemon").
pub fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e', 'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i', 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o', 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u', 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' => 'c', 'Ç' => 'C', 'ñ' => 'n', 'Ñ' => 'N', 'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

pub fn slug_do_titulo(titulo: &str) -> String {
    let mut slug = String::new();
    for ch in titulo.chars().map(sem_acento) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if matches!(ch, '\'' | '’' | '™' | '®' | '©') {
            // some sem deixar hífen: "Baldur's" é "baldurs"
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// Só as letras e os números, em minúsculas: para comparar dois títulos.
fn so_letras(texto: &str) -> String {
    texto.chars().map(sem_acento).filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// "30 Hours" vira "30 h", "10½ Hours" vira "10½ h", "45 Mins" vira "45 min". O que
/// não for duração ("--") vira vazio.
fn duracao_curta(texto: &str) -> String {
    let mut partes = texto.split_whitespace();
    let (Some(numero), Some(unidade)) = (partes.next(), partes.next()) else { return String::new() };
    if !numero.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '½') {
        return String::new();
    }
    let unidade = match unidade.to_ascii_lowercase().as_str() {
        "hours" | "hour" => "h",
        "mins" | "min" | "minutes" => "min",
        _ => return String::new(),
    };
    format!("{numero} {unidade}")
}

/// A resposta do HowLongToBeat (pela API do Hydra, que indexa pelo appid da Steam).
pub fn parse_hltb(corpo: &[u8]) -> Vec<(String, String)> {
    let Ok(serde_json::Value::Array(itens)) = serde_json::from_slice::<serde_json::Value>(corpo) else { return Vec::new() };
    itens.iter().filter_map(|i| {
        let duracao = duracao_curta(i.get("duration")?.as_str()?);
        let rotulo = match i.get("title")?.as_str()? {
            "Main Story" => "História",
            "Main + Sides" | "Main + Extras" => "Com extras",
            "Completionist" => "100%",
            "All Styles" => "Todos os estilos",
            "Co-Op" => "Co-op",
            "Vs." => "Versus",
            "Single-Player" => "Solo",
            outro => outro,
        };
        (!duracao.is_empty()).then(|| (rotulo.to_string(), duracao))
    }).take(3).collect()
}

/// A frase do Metacritic, em português.
fn frase_do_metacritic(frase: &str) -> &str {
    match frase {
        "Universal acclaim" => "Aclamação universal",
        "Generally favorable" => "Geralmente favoráveis",
        "Mixed or average" => "Mistas ou medianas",
        "Generally unfavorable" => "Geralmente desfavoráveis",
        "Overwhelming dislike" => "Rejeição esmagadora",
        outra => outra,
    }
}

/// Põe na ficha a nota da crítica (a da versão de PC, quando existe) e a dos usuários.
/// `jogo` é a resposta de `games/metacritic/<slug>/web`; `usuarios`, a de
/// `reviews/metacritic/user/games/<slug>/stats/web`.
///
/// `conferir`: o endereço foi adivinhado pelo título (a loja não deu o link), então a
/// resposta só vale se for do jogo com este nome. Um nome parecido de outro jogo não
/// empresta a nota.
pub fn aplicar_metacritic(info: &mut GameInfo, jogo: Option<&[u8]>, usuarios: Option<&[u8]>, conferir: Option<&str>) {
    aplicar_metacritic_em(info, jogo, usuarios, conferir, &["PC"]);
}

/// A nota da crítica da primeira plataforma da lista que tiver nota (a de PC nos jogos da
/// Steam; "PlayStation 2" num jogo de PS2), senão a geral.
pub fn aplicar_metacritic_em(info: &mut GameInfo, jogo: Option<&[u8]>, usuarios: Option<&[u8]>, conferir: Option<&str>, plataformas: &[&str]) {
    let ler = |b: &[u8]| serde_json::from_slice::<serde_json::Value>(b).ok().map(|v| v["data"]["item"].clone());
    if let Some(nome) = conferir {
        let titulo = jogo.and_then(ler).and_then(|i| i["title"].as_str().map(so_letras)).unwrap_or_default();
        if titulo.is_empty() || titulo != so_letras(nome) {
            return;
        }
    }
    if let Some(item) = jogo.and_then(ler) {
        let pc = plataformas.iter().find_map(|nome| item["platforms"].as_array()
            .and_then(|l| l.iter().find(|p| p["name"] == *nome && p["criticScoreSummary"]["score"].as_u64().unwrap_or(0) > 0))
            .map(|p| &p["criticScoreSummary"]));
        let resumo = pc.filter(|r| r["score"].as_u64().unwrap_or(0) > 0).unwrap_or(&item["criticScoreSummary"]);
        let nota = resumo["score"].as_u64().unwrap_or(0).min(100) as u8;
        if nota > 0 {
            info.metacritic = nota;
            info.meta_criticas = resumo["reviewCount"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
            info.meta_frase = frase_do_metacritic(resumo["sentiment"].as_str().unwrap_or("")).to_string();
        }
        info.meta_must = item["mustPlay"].as_bool().unwrap_or(false);
    }
    if let Some(item) = usuarios.and_then(ler) {
        let total = item["reviewCount"].as_u64().unwrap_or(0);
        let nota = item["score"].as_f64().unwrap_or(0.0);
        if total > 0 && nota > 0.0 {
            info.meta_usuarios = (nota * 10.0).round().clamp(0.0, 100.0) as u8;
            info.meta_avaliacoes = total.min(u32::MAX as u64) as u32;
        }
    }
}

/// Os extras de um jogo de console (ficha do LaunchBox): Metacritic da plataforma,
/// HowLongToBeat pela busca do nome e as conquistas do Exophase (ver `extras_console`).
pub(crate) async fn extras_de_console(client: &reqwest::Client, info: &mut GameInfo) {
    let nomes = crate::extras_console::nomes(&info.plataforma);
    let nome = info.name.clone();
    let slug = slug_do_titulo(&nome);
    let pedir = |url: String| async move {
        let r = client.get(url).timeout(std::time::Duration::from_secs(6)).send().await.ok()?;
        if !r.status().is_success() { return None; }
        r.bytes().await.ok()
    };
    let jogo = async { if slug.is_empty() { None } else { pedir(format!("https://backend.metacritic.com/games/metacritic/{slug}/web?apiKey={METACRITIC_CHAVE}")).await } };
    let usuarios = async { if slug.is_empty() { None } else { pedir(format!("https://backend.metacritic.com/reviews/metacritic/user/games/{slug}/stats/web?apiKey={METACRITIC_CHAVE}")).await } };
    let (jogo, usuarios, hltb, conquistas) = tokio::join!(
        jogo,
        usuarios,
        crate::extras_console::hltb(client, &nome, nomes.hltb),
        crate::extras_console::conquistas(&nome, nomes.exophase),
    );
    // A nota da plataforma do jogo; sem ela, nada (a de outra plataforma enganaria).
    if !nomes.metacritic.is_empty() {
        aplicar_metacritic_em(info, jogo.as_deref(), usuarios.as_deref(), Some(&nome), nomes.metacritic);
    }
    info.hltb = hltb;
    info.conquistas_vistas = conquistas.is_some();
    let conquistas = conquistas.unwrap_or_default();
    info.achievements_total = conquistas.len() as u32;
    info.achievements = conquistas.iter().take(12).map(|(n, _, i, _)| (n.clone(), i.clone())).collect();
    info.lista_conquistas = conquistas;
    info.extras = true;
}

/// O HowLongToBeat e o Metacritic da ficha ABERTA. Fica fora de `baixar_ficha` de
/// propósito: a busca ao fundo passa pelo catálogo inteiro, e pedir três serviços por
/// jogo seria milhares de pedidos por coisas que ninguém abriu. Cada pedido tem seis
/// segundos; se a rede falhar, `extras` fica desligado e a próxima abertura tenta de novo.
async fn buscar_extras(client: &reqwest::Client, info: &mut GameInfo) {
    // `Some(None)`: o serviço respondeu que não tem. `None`: a rede falhou.
    let pedir = |url: String| async move {
        let r = client.get(url).timeout(std::time::Duration::from_secs(6)).send().await.ok()?;
        if !r.status().is_success() {
            return Some(None);
        }
        Some(r.bytes().await.ok())
    };
    let hltb = pedir(format!("https://hydra-api-us-east-1.losbroxas.org/games/how-long-to-beat?objectId={}&shop=steam", info.appid));
    // Sem o link da loja (o Lies of P não tem), o endereço sai do título e é conferido.
    let adivinhado = info.meta_slug.is_empty();
    let slug = if adivinhado { slug_do_titulo(&info.name) } else { info.meta_slug.clone() };
    let tem_meta = !slug.is_empty();
    let jogo = async {
        if !tem_meta { return Some(None); }
        pedir(format!("https://backend.metacritic.com/games/metacritic/{slug}/web?apiKey={METACRITIC_CHAVE}")).await
    };
    let usuarios = async {
        if !tem_meta { return Some(None); }
        pedir(format!("https://backend.metacritic.com/reviews/metacritic/user/games/{slug}/stats/web?apiKey={METACRITIC_CHAVE}")).await
    };
    let (hltb, jogo, usuarios) = tokio::join!(hltb, jogo, usuarios);
    if let Some(corpo) = hltb.as_ref().and_then(|c| c.as_ref()) {
        info.hltb = parse_hltb(corpo);
    }
    let nome = info.name.clone();
    aplicar_metacritic(info, jogo.as_ref().and_then(|c| c.as_deref()), usuarios.as_ref().and_then(|c| c.as_deref()), adivinhado.then_some(nome.as_str()));
    info.extras = hltb.is_some() && jogo.is_some() && usuarios.is_some();
    /* AS AVALIAÇÕES DOS JOGADORES, quando a ficha veio sem: o `appreviews` da loja passou
     * a responder com um redirecionamento para a página inicial, e quase toda ficha
     * ficou sem a nota dos jogadores. O serviço do lote traz o mesmo resumo. */
    if info.reviews.is_empty() {
        if let Some(lote) = fichas_em_lote(client, &[info.appid], &std::collections::HashMap::new()).await {
            if let Some(l) = lote.into_iter().find(|l| l.appid == info.appid && !l.reviews.is_empty()) {
                info.reviews = l.reviews;
                info.reviews_pct = l.reviews_pct;
                info.reviews_total = l.reviews_total;
            }
        }
    }
}

/// Rótulo em português da faixa de avaliações da Steam (`review_score` 1..9).
pub fn review_label(score: u64) -> &'static str {
    match score {
        9 => "Extremamente positivas",
        8 => "Muito positivas",
        7 => "Positivas",
        6 => "Ligeiramente positivas",
        5 => "Neutras",
        4 => "Ligeiramente negativas",
        3 => "Negativas",
        2 => "Muito negativas",
        1 => "Extremamente negativas",
        _ => "",
    }
}

/// Lê a resposta de `appdetails` e a de `appreviews`. Puro, para testar.
pub fn parse_game_info(appid: u32, details: &[u8], reviews: Option<&[u8]>) -> Option<GameInfo> {
    let root: serde_json::Value = serde_json::from_slice(details).ok()?;
    let entry = root.get(appid.to_string())?;
    if !entry.get("success").and_then(serde_json::Value::as_bool).unwrap_or(false) {
        return None;
    }
    let data = entry.get("data")?;
    let text = |key: &str| data.get(key).and_then(serde_json::Value::as_str).unwrap_or("").trim().to_string();
    let join = |key: &str| {
        data.get(key)
            .and_then(serde_json::Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
            .unwrap_or_default()
    };
    let release = data
        .get("release_date")
        .and_then(|r| r.get("date"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    // O ano é o último grupo de quatro dígitos da data, em qualquer idioma.
    let year = release
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| p.len() == 4)
        .last()
        .unwrap_or("")
        .to_string();
    let genres = data
        .get("genres")
        .and_then(serde_json::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|g| g.get("description").and_then(serde_json::Value::as_str))
                .take(3)
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    let categories: Vec<u64> = data
        .get("categories")
        .and_then(serde_json::Value::as_array)
        .map(|a| a.iter().filter_map(|c| c.get("id").and_then(serde_json::Value::as_u64)).collect())
        .unwrap_or_default();
    let controller = if categories.contains(&28) { 2 } else if categories.contains(&18) { 1 } else { 0 };
    let mut info = GameInfo {
        appid,
        name: text("name"),
        description: decode_entities(&text("short_description")),
        developers: join("developers"),
        publishers: join("publishers"),
        release,
        year,
        genres,
        metacritic: data
            .get("metacritic")
            .and_then(|m| m.get("score"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
            .min(100) as u8,
        controller,
        meta_slug: metacritic_slug(data.get("metacritic").and_then(|m| m.get("url")).and_then(serde_json::Value::as_str).unwrap_or("")),
        achievements_total: data
            .get("achievements")
            .and_then(|a| a.get("total"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
            .min(u32::MAX as u64) as u32,
        achievements: data
            .get("achievements")
            .and_then(|a| a.get("highlighted"))
            .and_then(serde_json::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        let name = a.get("name")?.as_str()?.trim();
                        let icon = a.get("path").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                        (!name.is_empty()).then(|| (decode_entities(name), icon.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        screenshots: data
            .get("screenshots")
            .and_then(serde_json::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|s| s.get("path_full").and_then(serde_json::Value::as_str))
                    .filter(|u| u.starts_with("https://"))
                    .take(16)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        // O trailer em destaque (o primeiro marcado como `highlight`, ou o primeiro).
        trailer: data
            .get("movies")
            .and_then(serde_json::Value::as_array)
            .and_then(|list| {
                let url = |m: &serde_json::Value| m.get("dash_h264").and_then(serde_json::Value::as_str).filter(|u| u.starts_with("https://")).map(str::to_string);
                list.iter().filter(|m| m.get("highlight").and_then(serde_json::Value::as_bool).unwrap_or(false)).find_map(url)
                    .or_else(|| list.iter().find_map(url))
            })
            .unwrap_or_default(),
        ..Default::default()
    };
    if let Some(summary) = reviews
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok())
        .and_then(|v| v.get("query_summary").cloned())
    {
        let total = summary.get("total_reviews").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let positive = summary.get("total_positive").and_then(serde_json::Value::as_u64).unwrap_or(0);
        if total > 0 {
            info.reviews = review_label(summary.get("review_score").and_then(serde_json::Value::as_u64).unwrap_or(0)).to_string();
            info.reviews_pct = ((positive * 100 + total / 2) / total).min(100) as u8;
            info.reviews_total = total.min(u32::MAX as u64) as u32;
        }
    }
    Some(info)
}

/// As entidades que a loja deixa no texto curto.
fn decode_entities(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

/// Detalhes de um jogo: o disco primeiro (uma semana), a loja depois. Falha
/// de rede devolve o que houver no disco, mesmo velho.
/// Todas as fichas guardadas no disco, para a memória (ver `fichas` no laço).
pub fn fichas_guardadas() -> Vec<GameInfo> {
    let Some(raiz) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|p| p.join("Vitrine")) else {
        return Vec::new();
    };
    let artes = hero_cache(&raiz);
    std::fs::read_dir(raiz.join("detalhes-v3"))
        .map(|e| e.flatten().filter_map(|e| std::fs::read(e.path()).ok()).collect::<Vec<_>>())
        .unwrap_or_default()
        .iter()
        .filter_map(|b| serde_json::from_slice::<GameInfo>(b).ok())
        .map(|mut i| {
            i.hero = artes.get_exists(&hero_key(i.appid));
            i
        })
        .collect()
}

/// A ficha guardada no disco, sem rede e sem fila: é o que a tela lê no quadro do
/// clique. Dois kilobytes de JSON, dezenas de microssegundos.
pub fn ficha_guardada(appid: u32) -> Option<GameInfo> {
    if appid == 0 {
        return None;
    }
    let raiz = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?.join("Vitrine");
    let bytes = std::fs::read(raiz.join("detalhes-v3").join(format!("{appid}.json"))).ok()?;
    let mut info: GameInfo = serde_json::from_slice(&bytes).ok()?;
    info.hero = hero_cache(&raiz).get_exists(&hero_key(appid));
    Some(info)
}

/// AS AVALIAÇÕES VÊM DE OUTRO PEDIDO, que a loja recusa bem antes do da ficha. Recusado, a
/// ficha completa era gravada sem elas por cima da do lote, que as tinha: de 53 mil fichas,
/// 358 ficaram com avaliações.
fn manter_avaliacoes(nova: &mut GameInfo, antes: Option<&GameInfo>) {
    if let Some(antes) = antes.filter(|a| nova.reviews_total == 0 && a.reviews_total > 0) {
        nova.reviews.clone_from(&antes.reviews);
        nova.reviews_pct = antes.reviews_pct;
        nova.reviews_total = antes.reviews_total;
    }
}

#[test]
fn a_ficha_completa_nao_apaga_as_avaliacoes_do_lote() {
    let lote = GameInfo { reviews: "Muito positivas".into(), reviews_pct: 93, reviews_total: 835_865, parcial: true, ..Default::default() };
    let mut sem = GameInfo { metacritic: 94, ..Default::default() };
    manter_avaliacoes(&mut sem, Some(&lote));
    assert_eq!((sem.reviews.as_str(), sem.reviews_pct, sem.reviews_total, sem.metacritic, sem.parcial), ("Muito positivas", 93, 835_865, 94, false));
    let mut com = GameInfo { reviews_pct: 95, reviews_total: 9, ..Default::default() };
    manter_avaliacoes(&mut com, Some(&lote));
    assert_eq!(com.reviews_total, 9, "a resposta da loja vale mais");
    manter_avaliacoes(&mut com, None);
}

/// O que a loja respondeu sobre um jogo.
enum Baixada {
    Ficha(GameInfo),
    /// A loja não tem a página (tirado de venda, ou appid de pacote).
    NaoExiste,
    /// Rede caída ou a loja recusou (429): tentar de novo mais tarde.
    Falhou,
}

async fn baixar_ficha(client: &reqwest::Client, appid: u32) -> Baixada {
    let Ok(r) = client
        .get(format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=brazilian&cc=BR"))
        .send()
        .await
    else {
        return Baixada::Falhou;
    };
    if !r.status().is_success() {
        return Baixada::Falhou;
    }
    let Ok(details) = r.bytes().await else { return Baixada::Falhou };
    let reviews = async {
        let r = client
            .get(format!("https://store.steampowered.com/appreviews/{appid}?json=1&language=all&purchase_type=all&num_per_page=0"))
            .send()
            .await
            .ok()?;
        r.bytes().await.ok()
    }
    .await;
    match parse_game_info(appid, &details, reviews.as_deref()) {
        Some(info) => Baixada::Ficha(info),
        None => Baixada::NaoExiste,
    }
}

/// Os nomes das tags da loja, em português (`IStoreService/GetTagList`). Uma vez por
/// sessão: são os gêneros das fichas em lote.
async fn nomes_das_tags(client: &reqwest::Client) -> std::collections::HashMap<u64, String> {
    let resposta = async {
        let r = client
            .get("https://api.steampowered.com/IStoreService/GetTagList/v1/?language=brazilian")
            .send()
            .await
            .ok()?;
        r.bytes().await.ok()
    }
    .await;
    let raiz: serde_json::Value = resposta.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    raiz["response"]["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t["tagid"].as_u64()?, t["name"].as_str()?.trim().to_string())))
        .collect()
}

/// "1/out./2020", como a loja escreve, a partir do instante Unix.
fn data_da_loja(segundos: i64) -> (String, String) {
    let (ano, mes, dia) = dia_civil(segundos.div_euclid(86_400));
    const MESES: [&str; 12] = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];
    (format!("{dia}/{}/{ano}", MESES[(mes - 1) as usize]), ano.to_string())
}

/// Dias desde 1970 para (ano, mês, dia) (algoritmo de Howard Hinnant).
pub(crate) fn dia_civil(dias: i64) -> (i64, i64, i64) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if mes <= 2 { 1 } else { 0 }, mes, dia)
}

/// As fichas de muitos jogos num pedido só (`IStoreBrowseService/GetItems`, até 150 por
/// vez, em português). Sem conquistas nem Metacritic, que só a página de cada jogo traz.
async fn fichas_em_lote(
    client: &reqwest::Client,
    appids: &[u32],
    tags: &std::collections::HashMap<u64, String>,
) -> Option<Vec<GameInfo>> {
    let lista: Vec<_> = appids.iter().map(|id| serde_json::json!({ "appid": id })).collect();
    let pedido = serde_json::json!({
        "ids": lista,
        "context": { "language": "brazilian", "country_code": "BR" },
        "data_request": { "include_basic_info": true, "include_release": true, "include_reviews": true, "include_tag_count": 3 }
    })
    .to_string();
    let r = client
        .get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
        .query(&[("input_json", pedido)])
        .send()
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    let raiz: serde_json::Value = serde_json::from_slice(&r.bytes().await.ok()?).ok()?;
    Some(fichas_do_lote(&raiz, tags))
}

fn fichas_do_lote(raiz: &serde_json::Value, tags: &std::collections::HashMap<u64, String>) -> Vec<GameInfo> {
    let nomes = |v: &serde_json::Value| {
        v.as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect::<Vec<_>>().join(", ")
    };
    let mut saida = Vec::new();
    for item in raiz["response"]["store_items"].as_array().into_iter().flatten() {
        let Some(appid) = item["appid"].as_u64() else { continue };
        if item["success"].as_u64() != Some(1) {
            continue;
        }
        let basico = &item["basic_info"];
        let (release, year) = item["release"]["steam_release_date"].as_i64().map(data_da_loja).unwrap_or_default();
        let resumo = &item["reviews"]["summary_filtered"];
        let controles: Vec<u64> = item["categories"]["controller_categoryids"].as_array().into_iter().flatten().filter_map(|c| c.as_u64()).collect();
        let genres = item["tagids"].as_array().into_iter().flatten().filter_map(|t| tags.get(&t.as_u64()?)).take(3).cloned().collect::<Vec<_>>().join(" · ");
        saida.push(GameInfo {
            parcial: true,
            appid: appid as u32,
            name: item["name"].as_str().unwrap_or_default().to_string(),
            description: decode_entities(basico["short_description"].as_str().unwrap_or_default()),
            developers: nomes(&basico["developers"]),
            publishers: nomes(&basico["publishers"]),
            release,
            year,
            genres,
            reviews: resumo["review_score"].as_u64().filter(|s| *s > 0).map(review_label).unwrap_or_default().to_string(),
            reviews_pct: resumo["percent_positive"].as_u64().unwrap_or(0) as u8,
            reviews_total: resumo["review_count"].as_u64().unwrap_or(0) as u32,
            controller: if controles.contains(&28) { 2 } else if controles.contains(&18) { 1 } else { 0 },
            ..Default::default()
        });
    }
    saida
}

/// Os jogos que estão na tela entram na frente da fila, cada um UMA vez: a tela repete a lista
/// a cada novidade, e atender a repetição gera outra novidade, num círculo sem fim.
fn passar_na_frente(fila: &mut std::collections::VecDeque<(u32, bool)>, lista: Vec<u32>, da_tela: &mut std::collections::HashSet<u32>) {
    let novos: Vec<u32> = lista.into_iter().filter(|id| da_tela.insert(*id)).collect();
    for id in novos.into_iter().rev() {
        fila.push_front((id, true));
    }
}

/// A BUSCA AO FUNDO: a ficha de todo jogo do catálogo vai para o disco antes de alguém
/// abrir, para abrir ser só uma consulta. Primeiro os jogos que estão na tela (e os
/// ícones das conquistas deles), depois o resto. Um jogo a cada 1,2 s, porque a loja
/// da Steam passa a recusar quem pede rápido demais; recusou, espera cinco minutos.
/// O que a loja não tem fica anotado e não é pedido de novo.
fn aquecer(
    shared: std::sync::Arc<Shared>,
    perto: std::sync::mpsc::Receiver<Vec<u32>>,
    prontas: std::sync::mpsc::Sender<GameInfo>,
) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    crate::prioridade::abaixo_da_tela();
    // Os ícones passam pelo WIC, que exige COM nesta thread.
    crate::covers::init_com();
    runtime.block_on(async move {
        let pasta = Catalogue::open().root().join("detalhes-v3");
        let _ = std::fs::create_dir_all(&pasta);
        let anotados = pasta.join("sem-ficha.txt");
        let mut sem_ficha: std::collections::HashSet<u32> = std::fs::read_to_string(&anotados)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        let Ok(client) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
            .build()
        else {
            return;
        };
        let mut fila: std::collections::VecDeque<(u32, bool)> = Default::default();
        let mut feitos: std::collections::HashSet<u32> = Default::default();
        let mut da_tela: std::collections::HashSet<u32> = Default::default();
        let mut falhas = 0u32;
        let mut tags: std::collections::HashMap<u64, String> = Default::default();
        let mut no_lote: std::collections::HashSet<u32> = Default::default();
        /* QUANTOS TÍTULOS O CATÁLOGO TINHA NA ÚLTIMA CONFERÊNCIA DO LOTE. Conferir é
         * copiar o catálogo e perguntar ao disco por milhares de arquivos: só vale de
         * novo quando entrou jogo (fonte nova). Antes, isso rodava a cada volta. */
        let mut conferido = usize::MAX;
        loop {
            crate::prioridade::ceder_async().await;
            /* PRIMEIRO, TODO JOGO DO CATÁLOGO GANHA FICHA, EM LOTE: 150 por pedido, o
             * catálogo inteiro em menos de um minuto. Jogo novo (de uma fonte nova) entra
             * no próximo lote. A busca de um em um, abaixo, só completa. */
            /* OS JOGOS DO XBOX ENTRAM NO MESMO LOTE: o appid de cada um (achado pelo nome,
             * `Command::Resolver`) vira ficha junto com as do catálogo, antes de alguém abrir. */
            let (total, titulos, do_xbox) = {
                let s = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let total = s.titles.len() + s.nomes_steam.len();
                if total != conferido {
                    (total, s.titles.iter().map(|e| e.appid).collect::<Vec<u32>>(), s.nomes_steam.values().copied().collect::<Vec<u32>>())
                } else {
                    (total, Vec::new(), Vec::new())
                }
            };
            let faltam: Vec<u32> = titulos
                .into_iter()
                .chain(do_xbox)
                .filter(|id| *id > 0 && !no_lote.contains(id) && !sem_ficha.contains(id))
                .filter(|id| !pasta.join(format!("{id}.json")).exists())
                .collect();
            if !faltam.is_empty() {
                if tags.is_empty() {
                    tags = nomes_das_tags(&client).await;
                }
                for lote in faltam.chunks(150) {
                    crate::prioridade::ceder_async().await;
                    match fichas_em_lote(&client, lote, &tags).await {
                        Some(fichas) => {
                            for info in fichas {
                                let _ = std::fs::write(pasta.join(format!("{}.json", info.appid)), serde_json::to_vec(&info).unwrap_or_default());
                                let _ = prontas.send(info);
                            }
                            crate::wake::notify();
                            no_lote.extend(lote.iter().copied());
                        }
                        None => {
                            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                            break;
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                continue;
            }
            conferido = total;
            // A tela manda: o que está nela passa na frente.
            for lista in perto.try_iter() {
                passar_na_frente(&mut fila, lista, &mut da_tela);
            }
            fila.truncate(20_000);
            if fila.is_empty() {
                let titulos = shared.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).titles.clone();
                /* SEM OS QUE A LOJA NÃO TEM: eles nunca viram "feitos" pelo caminho normal,
                 * e voltar com eles para a fila era girar sem pausa (um núcleo inteiro, o
                 * tempo todo, enquanto a Vitrine estava aberta). */
                fila.extend(titulos.iter().map(|e| e.appid).filter(|id| *id > 0 && !feitos.contains(id) && !sem_ficha.contains(id)).map(|id| (id, false)));
                if fila.is_empty() {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    continue;
                }
            }
            let Some((id, urgente)) = fila.pop_front() else { continue };
            if sem_ficha.contains(&id) || (!urgente && feitos.contains(&id)) {
                feitos.insert(id);
                continue;
            }
            let arquivo = pasta.join(format!("{id}.json"));
            let lida: Option<GameInfo> = std::fs::read(&arquivo).ok().and_then(|b| serde_json::from_slice::<GameInfo>(&b).ok());
            let (guardada, do_lote) = match lida {
                Some(g) if g.parcial => (None, Some(g)),
                g => (g, None),
            };
            let info = match guardada {
                Some(info) => {
                    // A tela pediu porque não tem: a do disco também vai para ela.
                    if urgente {
                        if let Some(com_arte) = ficha_guardada(id) { let _ = prontas.send(com_arte); }
                        crate::wake::notify();
                    }
                    info
                }
                None => {
                    let resposta = baixar_ficha(&client, id).await;
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                    match resposta {
                        Baixada::Ficha(mut info) => {
                            falhas = 0;
                            manter_avaliacoes(&mut info, do_lote.as_ref());
                            let _ = std::fs::write(&arquivo, serde_json::to_vec(&info).unwrap_or_default());
                            let _ = prontas.send(info.clone());
                            crate::wake::notify();
                            info
                        }
                        Baixada::NaoExiste => {
                            sem_ficha.insert(id);
                            use std::io::Write;
                            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&anotados) {
                                let _ = writeln!(f, "{id}");
                            }
                            continue;
                        }
                        Baixada::Falhou => {
                            falhas += 1;
                            fila.push_back((id, false));
                            if falhas >= 3 {
                                falhas = 0;
                                tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                            }
                            continue;
                        }
                    }
                }
            };
            feitos.insert(id);
            // Os ícones das conquistas só para quem está na tela: 16 KB cada, e o disco
            // não precisa guardar os de seis mil jogos.
            if urgente {
                let icones: Vec<String> = info.achievements.iter().take(10).map(|(_, url)| url.clone()).collect();
                if !icones.is_empty() {
                    fetch_named_icons(&shared, &icones, false).await;
                }
            }
        }
    });
}

async fn game_info(catalogue: &Catalogue, appid: u32) -> Option<GameInfo> {
    if appid == 0 {
        return None;
    }
    if appid == crate::launchbox_fichas::FICHA_GTA6 {
        // Da loja da Microsoft, guardada uma semana como as outras.
        let guardada = catalogue.root().join("detalhes-v3").join(format!("{appid}.json"));
        let idade = std::fs::metadata(&guardada).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(u64::MAX, |i| i.as_secs());
        let velha = std::fs::read(&guardada).ok().and_then(|b| serde_json::from_slice::<GameInfo>(&b).ok());
        if idade < 7 * 24 * 3600 && velha.is_some() {
            return velha;
        }
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().ok()?;
        let nova = async {
            let r = client.get(format!("https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market=BR&languages=pt-BR", crate::conquistas_gta6::PRODUTO_LOJA)).send().await.ok()?;
            let json: serde_json::Value = r.json().await.ok()?;
            ficha_da_loja_ms(appid, &json)
        }.await;
        return match nova {
            Some(info) => {
                let _ = std::fs::create_dir_all(guardada.parent().unwrap_or(catalogue.root()));
                let _ = std::fs::write(&guardada, serde_json::to_vec(&info).unwrap_or_default());
                Some(info)
            }
            // Sem rede: a guardada, mesmo velha.
            None => velha,
        };
    }
    if crate::launchbox_fichas::e_do_launchbox(appid) {
        let raiz = catalogue.root().to_path_buf();
        let id = appid - crate::launchbox_fichas::PRIMEIRO_NUMERO;
        /* GUARDADA COMO A DA STEAM, uma semana: a ficha sai do disco, mas os extras
         * (Metacritic, tempo para zerar, conquistas) vêm da rede. */
        let pasta = catalogue.root().join("detalhes-v3");
        let _ = std::fs::create_dir_all(&pasta);
        let guardada = pasta.join(format!("{appid}.json"));
        let idade = std::fs::metadata(&guardada).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(u64::MAX, |i| i.as_secs());
        if idade < 7 * 24 * 3600 {
            if let Some(info) = std::fs::read(&guardada).ok().and_then(|b| serde_json::from_slice::<GameInfo>(&b).ok()).filter(|i| i.extras && i.rev_lb >= REV_LB)
                .filter(|i| i.conquistas_vistas || i.achievements_total > 0 || idade < 3600 || crate::extras_console::nomes(&i.plataforma).exophase.is_empty()) {
                return Some(info);
            }
        }
        let f = tokio::task::spawn_blocking(move || crate::launchbox_fichas::ficha(&raiz, id)).await.ok().flatten()?;
        let mut info = ficha_do_launchbox(appid, f);
        if let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build() {
            extras_de_console(&client, &mut info).await;
        }
        let _ = std::fs::write(&guardada, serde_json::to_vec(&info).unwrap_or_default());
        return Some(info);
    }
    // "-v2": as fichas guardadas antes das conquistas não têm o campo e
    // ficariam uma semana sem ele.
    let dir = catalogue.root().join("detalhes-v3");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{appid}.json"));
    let cached: Option<GameInfo> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() < 7 * 24 * 3600);
    if fresh && cached.as_ref().is_some_and(|c| !c.parcial && c.extras) {
        return cached;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    /* A FICHA DA LOJA ESTÁ BOA E SÓ FALTAM OS EXTRAS (veio da busca ao fundo): pede só
     * eles, sem voltar à Steam. A guardada antes de o link do Metacritic ser lido tem
     * nota e não tem o nome: essa volta à loja uma vez. */
    if let Some(mut ficha) = cached.clone().filter(|c| fresh && !c.parcial && !c.name.is_empty() && (c.metacritic == 0 || !c.meta_slug.is_empty())) {
        buscar_extras(&client, &mut ficha).await;
        // Sem tocar na data do arquivo quando nada veio: a semana da loja não recomeça.
        if ficha.extras {
            let _ = std::fs::write(&path, serde_json::to_vec(&ficha).unwrap_or_default());
        }
        return Some(ficha);
    }
    match baixar_ficha(&client, appid).await {
        Baixada::Ficha(mut info) => {
            buscar_extras(&client, &mut info).await;
            let _ = std::fs::write(&path, serde_json::to_vec(&info).unwrap_or_default());
            Some(info)
        }
        Baixada::NaoExiste | Baixada::Falhou => cached,
    }
}

#[cfg(test)]
#[test]
fn o_tempo_para_terminar_e_as_notas_do_metacritic() {
    // Corpos reais (encurtados) da API do Hydra e do servidor do Metacritic, 13/11/2026.
    let hltb = r#"[{"title":"Main Story","accuracy":"100","duration":"10½ Hours"},{"title":"Main + Sides","accuracy":"100","duration":"16 Hours"},{"title":"Completionist","accuracy":"100","duration":"28 Hours"}]"#.as_bytes();
    assert_eq!(parse_hltb(hltb), vec![
        ("História".to_string(), "10½ h".to_string()),
        ("Com extras".to_string(), "16 h".to_string()),
        ("100%".to_string(), "28 h".to_string()),
    ]);
    // Jogo sem tempo registrado, e modos que não são campanha.
    assert!(parse_hltb(br#"[{"title":"Main Story","accuracy":"00","duration":"--"}]"#).is_empty());
    assert_eq!(parse_hltb(br#"[{"title":"Co-Op","duration":"16 Hours"},{"title":"Vs.","duration":"45 Mins"}]"#),
        vec![("Co-op".to_string(), "16 h".to_string()), ("Versus".to_string(), "45 min".to_string())]);
    assert!(parse_hltb(b"<html>").is_empty());

    assert_eq!(metacritic_slug("https://www.metacritic.com/game/pc/sekiro-shadows-die-twice?ftag=MCD-06-10aaa1f"), "sekiro-shadows-die-twice");
    assert_eq!(metacritic_slug("https://www.metacritic.com/game/hades/"), "hades");
    assert_eq!(metacritic_slug("https://exemplo.com/game/pc/x"), "");
    assert_eq!(metacritic_slug("https://www.metacritic.com/game/pc/a b/../c"), "c");
    assert_eq!(metacritic_slug(""), "");

    let jogo = br#"{"data":{"item":{"mustPlay":true,"criticScoreSummary":{"score":90,"reviewCount":89,"sentiment":"Universal acclaim"},
        "platforms":[{"name":"PlayStation 4","criticScoreSummary":{"score":90,"reviewCount":89,"sentiment":"Universal acclaim"}},
                     {"name":"PC","criticScoreSummary":{"score":88,"reviewCount":27,"sentiment":"Generally favorable"}}]}}}"#;
    let usuarios = br#"{"data":{"item":{"score":8.6,"reviewCount":7764,"sentiment":"Generally favorable"}}}"#;
    let mut info = GameInfo { metacritic: 87, ..Default::default() };
    aplicar_metacritic(&mut info, Some(jogo), Some(usuarios), None);
    // A nota é a da versão de PC, e não a da plataforma principal.
    assert_eq!((info.metacritic, info.meta_criticas, info.meta_frase.as_str(), info.meta_must), (88, 27, "Geralmente favoráveis", true));
    assert_eq!((info.meta_usuarios, info.meta_avaliacoes), (86, 7764));
    // Sem resposta, a nota da loja fica como estava.
    let mut info = GameInfo { metacritic: 87, ..Default::default() };
    aplicar_metacritic(&mut info, Some(br#"{"errors":[{"code":404}]}"#), None, None);
    assert_eq!((info.metacritic, info.meta_criticas, info.meta_usuarios), (87, 0, 0));

    // Sem o link da loja o endereço sai do título, e a resposta só vale para o mesmo jogo.
    assert_eq!(slug_do_titulo("Lies of P"), "lies-of-p");
    assert_eq!(slug_do_titulo("Baldur's Gate 3"), "baldurs-gate-3");
    assert_eq!(slug_do_titulo("Sekiro™: Shadows Die Twice"), "sekiro-shadows-die-twice");
    assert_eq!(slug_do_titulo("  DRAGON BALL: Sparking! ZERO "), "dragon-ball-sparking-zero");
    let lop = br#"{"data":{"item":{"title":"Lies of P","mustPlay":false,"criticScoreSummary":{"score":80,"reviewCount":60,"sentiment":"Generally favorable"},
        "platforms":[{"name":"PC","criticScoreSummary":{"score":83,"reviewCount":40,"sentiment":"Generally favorable"}}]}}}"#;
    let mut info = GameInfo::default();
    aplicar_metacritic(&mut info, Some(lop), Some(usuarios), Some("Lies of P"));
    assert_eq!((info.metacritic, info.meta_criticas, info.meta_usuarios), (83, 40, 86));
    let mut info = GameInfo::default();
    aplicar_metacritic(&mut info, Some(lop), Some(usuarios), Some("Lies of P: Overture"));
    assert_eq!((info.metacritic, info.meta_usuarios), (0, 0), "nome diferente nao empresta a nota");
}

#[cfg(test)]
#[test]
fn a_ficha_do_lote_sai_em_portugues() {
    let raiz: serde_json::Value = serde_json::from_str(r#"{"response":{"store_items":[
        {"appid":739650,"success":1,"name":"Drake Hollow","tagids":[1695,1662,21,3810],
         "categories":{"controller_categoryids":[28]},
         "reviews":{"summary_filtered":{"review_count":1162,"percent_positive":77,"review_score":6}},
         "basic_info":{"short_description":"Forme equipes &amp; amigos","publishers":[{"name":"CD PROJEKT RED"}],"developers":[{"name":"The Molasses Flood"}]},
         "release":{"steam_release_date":1601571420}},
        {"appid":1,"success":2}]}}"#).unwrap();
    let tags = [(1695, "Mundo Aberto"), (1662, "Sobrevivência"), (21, "Aventura")].map(|(k, v)| (k, v.to_string())).into_iter().collect();
    let f = fichas_do_lote(&raiz, &tags);
    assert_eq!(f.len(), 1, "o que a loja não tem não vira ficha");
    let i = &f[0];
    assert!(i.parcial);
    assert_eq!(i.release, "1/out./2020");
    assert_eq!(i.year, "2020");
    assert_eq!(i.genres, "Mundo Aberto · Sobrevivência · Aventura");
    assert_eq!(i.developers, "The Molasses Flood");
    assert_eq!(i.controller, 2);
    assert_eq!((i.reviews_pct, i.reviews_total), (77, 1162));
    assert_eq!(i.description, "Forme equipes & amigos");
    assert_eq!(data_da_loja(0).0, "1/jan./1970");
    assert_eq!(data_da_loja(951_782_400).0, "29/fev./2000");
}

#[cfg(test)]
#[test]
fn steam_store_details_become_game_info() {
    let details = r#"{"367520":{"success":true,"data":{"name":"Hollow Knight","short_description":"Forje seu caminho em &quot;Hollow Knight&quot;!",
        "developers":["Team Cherry"],"publishers":["Team Cherry"],"release_date":{"coming_soon":false,"date":"24/fev./2017"},
        "genres":[{"id":"1","description":"Ação"},{"id":"25","description":"Aventura"},{"id":"23","description":"Indie"},{"id":"9","description":"Extra"}],
        "metacritic":{"score":87},"categories":[{"id":2},{"id":28}],
        "achievements":{"total":63,"highlighted":[{"name":"Falso Cavaleiro","path":"https://cdn/a.jpg"},{"name":"","path":"x"}]}}}}"#;
    let reviews = br#"{"success":1,"query_summary":{"review_score":9,"total_positive":548367,"total_negative":17475,"total_reviews":565842}}"#;
    let info = parse_game_info(367520, details.as_bytes(), Some(reviews)).unwrap();
    assert_eq!(info.year, "2017");
    assert_eq!(info.genres, "Ação · Aventura · Indie");
    assert_eq!(info.metacritic, 87);
    assert_eq!(info.reviews, "Extremamente positivas");
    assert_eq!(info.reviews_pct, 97);
    assert_eq!(info.controller, 2);
    assert_eq!(info.description, "Forje seu caminho em \"Hollow Knight\"!");
    assert_eq!(info.achievements_total, 63);
    assert_eq!(info.achievements, vec![("Falso Cavaleiro".to_string(), "https://cdn/a.jpg".to_string())]);
    assert!(parse_game_info(1, br#"{"1":{"success":false}}"#, None).is_none());
}

/// O cache da arte horizontal dos jogos (BC7, 1536×496).
pub fn hero_cache(catalogue_root: &std::path::Path) -> crate::covers::Cache {
    crate::covers::Cache::sized(
        catalogue_root.join("heroes"),
        (crate::layout::HERO_W * crate::layout::HERO_H) as usize,
    )
}

/// A chave de um jogo em `Snapshot::nomes_lb`.
pub fn chave_lb(nome: &str, plataforma: &str) -> String {
    format!("{nome}\u{1}{plataforma}")
}

/// A ficha da tela a partir da do LaunchBox: descrição, datas, estúdio, gêneros, capturas
/// e a arte de fundo (a capa de fundo do LaunchBox, senão a primeira captura).
pub fn ficha_do_launchbox(appid: u32, f: crate::launchbox_fichas::FichaLb) -> GameInfo {
    let fundo = if f.fundo.is_empty() { f.capturas.first().cloned().unwrap_or_default() } else { f.fundo.clone() };
    // A nota da comunidade só com votos de verdade: um voto só não diz nada.
    let comunidade = (f.nota > 0.0 && f.votos >= 3).then(|| faixa_da_comunidade(f.nota));
    GameInfo {
        appid,
        name: f.nome,
        description: f.resumo,
        developers: f.desenvolvedora,
        publishers: f.publicadora,
        release: crate::launchbox_fichas::data_por_extenso(&f.lancamento),
        year: f.lancamento.get(..4).unwrap_or("").to_string(),
        genres: f.generos.split(';').map(str::trim).filter(|g| !g.is_empty()).collect::<Vec<_>>().join(", "),
        screenshots: f.capturas,
        plataforma: f.plataforma,
        fundo,
        reviews: comunidade.map_or(String::new(), |c| c.0.to_string()),
        reviews_pct: comunidade.map_or(0, |c| c.1),
        reviews_total: if comunidade.is_some() { f.votos } else { 0 },
        fonte_avaliacoes: if comunidade.is_some() { "LaunchBox".into() } else { String::new() },
        jogadores: f.jogadores.trim().to_string(),
        rev_lb: REV_LB,
        ..Default::default()
    }
}

/// A ficha de um produto da loja da Microsoft (a resposta do `displaycatalog`): a
/// descrição em português, as capturas, o trailer (DASH, como o da Steam) e a arte larga.
pub fn ficha_da_loja_ms(appid: u32, json: &serde_json::Value) -> Option<GameInfo> {
    let p = json["Products"].get(0)?;
    let t = p["LocalizedProperties"].get(0)?;
    let https = |u: &str| if u.starts_with("//") { format!("https:{u}") } else { u.to_string() };
    let imagens = |tipo: &str| -> Vec<String> {
        t["Images"].as_array().into_iter().flatten().filter(|i| i["ImagePurpose"].as_str() == Some(tipo)).filter_map(|i| i["Uri"].as_str()).map(https).collect()
    };
    let videos: Vec<&serde_json::Value> = t["CMSVideos"].as_array().into_iter().flatten().filter(|v| v["DASH"].as_str().is_some_and(|d| d.ends_with(".mpd"))).collect();
    // O curto (HeroTrailer) toca em laço atrás da ficha; senão, o primeiro trailer.
    let trailer = videos.iter().find(|v| v["VideoPurpose"].as_str() == Some("HeroTrailer")).or(videos.first())
        .and_then(|v| v["DASH"].as_str()).unwrap_or_default().to_string();
    let data = p["MarketProperties"].get(0).and_then(|m| m["OriginalReleaseDate"].as_str()).unwrap_or("").get(..10).unwrap_or("").to_string();
    // "9998-12-30" é o "sem data" da loja (o GTA VI vem assim): não vira lançamento.
    let data = if data.starts_with("99") || data.starts_with("17") { String::new() } else { data };
    let generos: Vec<&str> = p["Properties"]["Categories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).collect();
    let nome = t["ProductTitle"].as_str()?.to_string();
    Some(GameInfo {
        appid,
        name: nome,
        description: t["ProductDescription"].as_str().or(t["ShortDescription"].as_str()).unwrap_or("").to_string(),
        developers: t["DeveloperName"].as_str().unwrap_or("").to_string(),
        publishers: t["PublisherName"].as_str().unwrap_or("").to_string(),
        release: if data.is_empty() { String::new() } else { crate::launchbox_fichas::data_por_extenso(&data) },
        year: data.get(..4).unwrap_or("").to_string(),
        genres: generos.join(", "),
        screenshots: imagens("Screenshot"),
        trailer,
        fundo: imagens("SuperHeroArt").into_iter().next().or_else(|| imagens("Screenshot").into_iter().next()).unwrap_or_default(),
        extras: true,
        conquistas_vistas: true,
        ..Default::default()
    })
}

/// A chave da arte de um jogo no cache.
pub fn hero_key(appid: u32) -> String {
    format!("steam-hero:{appid}")
}

/// Garante a arte horizontal do jogo no cache: o `library_hero.jpg` da
/// Steam, sem texto por cima, reduzido e comprimido uma vez. Devolve se ela
/// está pronta.
pub(crate) async fn ensure_hero(raiz: &std::path::Path, appid: u32, fundo: &str) -> bool {
    let cache = hero_cache(raiz);
    let key = hero_key(appid);
    if cache.has(&key) {
        return true;
    }
    // Ficha do LaunchBox: a arte de fundo dela; senão, a da Steam pelo número.
    let url = if crate::launchbox_fichas::fora_da_steam(appid) {
        if fundo.is_empty() { return false; }
        fundo.to_string()
    } else {
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_hero.jpg")
    };
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .build()
    else {
        return false;
    };
    /// `Err(true)`: a loja respondeu que não existe.
    async fn pegar(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, bool> {
        let r = client.get(url).send().await.map_err(|_| false)?;
        if !r.status().is_success() {
            return Err(matches!(r.status().as_u16(), 403 | 404));
        }
        r.bytes().await.map(|b| b.to_vec()).map_err(|_| false)
    }
    let bytes = match pegar(&client, &url).await {
        Ok(bytes) => bytes,
        /* NÃO EXISTE NO ENDEREÇO FIXO: é o jogo novo, que só tem a arte no caminho com hash
         * (ver `steam::artes_da_loja`). Sem isto o Phantom Blade Zero abria a ficha e o
         * Início sem a arte larga. A loja diz onde ela está. */
        Err(true) if !crate::launchbox_fichas::fora_da_steam(appid) => {
            let Ok(achadas) = crate::steam::arte_na_loja(&client, appid, &["library_hero"]).await else { return false };
            let Some(Some(url)) = achadas.into_iter().next() else { return false };
            let Ok(bytes) = pegar(&client, &url).await else { return false };
            bytes
        }
        Err(_) => return false,
    };
    // Reduzir e comprimir custa ~50 ms de processador: fora do laço de
    // desenho, numa thread que só faz isto.
    match crate::covers::prepare_sized(&bytes, crate::layout::HERO_W, crate::layout::HERO_H) {
        Ok(blocks) => cache.put(&key, &blocks).is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod testes_arte_da_ficha {
    /// O Phantom Blade Zero, de verdade: `cargo test arte_da_ficha_do_jogo_novo -- --ignored`.
    #[test]
    #[ignore = "usa a rede"]
    fn arte_da_ficha_do_jogo_novo() {
        crate::covers::init_com();
        let raiz = std::env::temp_dir().join(format!("vitrine-teste-ficha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert!(rt.block_on(super::ensure_hero(&raiz, 4115450, "")), "o fixo é 404; a loja diz onde está");
        assert!(super::hero_cache(&raiz).has(&super::hero_key(4115450)));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}

#[cfg(test)]
mod testes_nome_xbox {
    /// Rede de verdade: `VITRINE_REDE=1`.
    #[test]
    #[ignore = "consulta a loja da Steam e o dbox.tools"]
    fn jogos_do_xbox_acham_ficha_e_titulo_pelo_nome() {
        assert!(std::env::var_os("VITRINE_REDE").is_some());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for nome in ["Saints Row The Third Remastered", "Cuphead", "Forza Horizon 5", "Hollow Knight"] {
            let steam = rt.block_on(super::buscar_na_loja(nome));
            let xbox = rt.block_on(crate::xbox::resolve_title(nome));
            eprintln!("{nome}: steam {steam:?} xbox {xbox:?}");
            assert!(steam.is_some(), "{nome} sem appid");
        }
    }
}

#[cfg(test)]
mod testes_capas_switch_2 {
    use super::*;

    /// As capas dos jogos de Switch 2 das fontes em cache. `-- --ignored capas_switch_2_nas_fontes`.
    #[test]
    #[ignore]
    fn capas_switch_2_nas_fontes() {
        let cat = Catalogue::open();
        let fontes = cat.all_cached();
        let raiz = std::env::temp_dir().join("vitrine-capas-ns2");
        std::fs::create_dir_all(&raiz).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        if crate::launchbox::stale(&raiz) {
            assert!(rt.block_on(crate::launchbox::refresh(&raiz, |m| println!("{m}"))), "launchbox");
        }
        let mut titles = group_by_game(&fontes, None);
        if let Some(caixas) = crate::launchbox::Index::load(&raiz) {
            for t in titles.iter_mut().filter(|t| t.cover_url.is_empty()) {
                if let Some(u) = t.options.first().and_then(|o| caixas.cover(&o.title)).or_else(|| caixas.cover(&t.title)) { t.cover_url = u; }
            }
        }
        // O pedido à Nintendo, como o trabalhador faz.
        let mut mapa = capas_switch_2(&raiz);
        for t in titles.iter().filter(|t| e_switch_2(t)) {
            if !mapa.contains_key(&t.title) {
                let u = rt.block_on(crate::classic_art::capa_switch_2_por_nome(&t.title)).unwrap_or(None);
                mapa.insert(t.title.clone(), u.unwrap_or_default());
            }
        }
        std::fs::write(raiz.join("capas-switch2.json"), serde_json::to_vec(&mapa).unwrap()).unwrap();
        let ns2 = crate::launchbox::Switch2::load(&raiz);
        aplicar_capas_switch_2(&mut titles, &raiz);
        for t in titles.iter().filter(|t| e_switch_2(t)) {
            let origem = if t.options.first().and_then(|o| ns2.cover(&o.title)).or_else(|| ns2.cover(&t.title)).is_some() { "caixa NS2 LaunchBox" }
                else if t.cover_url.contains("nintendo.com") { "Nintendo" } else if t.cover_url.is_empty() { "SEM CAPA" } else { "LaunchBox por nome" };
            println!("{} | {} | {}", t.title, origem, t.cover_url);
        }
    }
}

#[cfg(test)]
mod apelido_ao_vivo {
    /// `cargo test apelido_ao_vivo -- --ignored --nocapture`: usa as fichas do LaunchBox
    /// desta máquina e a loja da Steam de verdade.
    #[test]
    #[ignore = "usa a rede e as fichas do LaunchBox guardadas nesta máquina"]
    fn casa_so_com_prova() {
        let raiz = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Vitrine");
        let lb = crate::launchbox_fichas::Indice::load(&raiz).expect("fichas do LaunchBox");
        let rt = tokio::runtime::Runtime::new().unwrap();
        for (titulo, esperado) in [
            ("Attack on Titan 2", Some(601050)),
            ("Attack on Titan 2 (DODI Repack)", Some(601050)),
            ("Attack on Titan", None),
            ("Attack on Titan: Wings of Freedom", None),
        ] {
            let achado = rt.block_on(super::steam_pelo_apelido(titulo, &lb, &raiz));
            println!("{titulo} -> {achado:?}");
            assert_eq!(achado.map(|(id, _)| id), esperado, "{titulo}");
            std::thread::sleep(std::time::Duration::from_millis(1600));
        }
    }
}

#[cfg(test)]
mod ficha_loja_ms {
    /// A ficha do GTA VI da loja da Microsoft, de verdade: `-- --ignored ficha_do_gta6 --nocapture`.
    #[test]
    #[ignore]
    fn ficha_do_gta6() {
        let url = format!("https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market=BR&languages=pt-BR", crate::conquistas_gta6::PRODUTO_LOJA);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let json: serde_json::Value = rt.block_on(async { reqwest::get(&url).await.unwrap().json().await.unwrap() });
        let f = super::ficha_da_loja_ms(crate::launchbox_fichas::FICHA_GTA6, &json).unwrap();
        println!("{} · {} · {} · {} · {}", f.name, f.developers, f.publishers, f.release, f.genres);
        println!("{} capturas · trailer {} · fundo {}", f.screenshots.len(), f.trailer, f.fundo);
        assert!(f.screenshots.len() >= 5 && f.trailer.ends_with(".mpd") && !f.fundo.is_empty());
        // O trailer tem que dar um plano de download no formato do Xbox.
        let mpd = rt.block_on(async { reqwest::get(&f.trailer).await.unwrap().text().await.unwrap() });
        let plano = crate::midia::plano_para_teste(&mpd, &f.trailer);
        println!("plano: {} endereços, {}", plano.len(), plano.first().cloned().unwrap_or_default());
        assert!(plano.len() > 2);
    }
}

#[test]
fn ficha_do_launchbox_traz_a_nota_da_comunidade_e_os_jogadores() {
    let f = crate::launchbox_fichas::FichaLb { nome: "Streets of Rage 2".into(), plataforma: "Sega Genesis".into(), nota: 4.6, votos: 591, jogadores: " 2 ".into(), ..Default::default() };
    let i = ficha_do_launchbox(crate::launchbox_fichas::PRIMEIRO_NUMERO + 1, f.clone());
    assert_eq!((i.reviews.as_str(), i.reviews_pct, i.reviews_total, i.onde_avaliam(), i.jogadores.as_str(), i.rev_lb), ("Aclamado", 92, 591, "LaunchBox", "2", REV_LB));
    // Com um voto só, nada de nota (e a ficha da Steam continua dizendo "Steam").
    let i = ficha_do_launchbox(1, crate::launchbox_fichas::FichaLb { votos: 1, ..f });
    assert!(i.reviews.is_empty() && i.reviews_total == 0 && i.fonte_avaliacoes.is_empty());
    assert_eq!(GameInfo::default().onde_avaliam(), "Steam");
    assert_eq!(faixa_da_comunidade(3.6), ("Positivas", 72));
    assert_eq!(faixa_da_comunidade(9.0).1, 100);
}

#[test]
fn acento_nao_quebra_o_metacritic() {
    assert_eq!(slug_do_titulo("Pokémon Legends: Z-A"), "pokemon-legends-z-a");
    assert_eq!(so_letras("Pokémon Legends: Z-A"), so_letras("Pokemon Legends: Z-A"));
}

/// Entrar nas Configurações não remonta o catálogo à toa: a marca só muda quando o disco muda.
#[cfg(test)]
#[test]
fn a_marca_do_catalogo_muda_so_com_o_disco() {
    let raiz = std::env::temp_dir().join(format!("vitrine-marca-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let catalogue = Catalogue::at(raiz.clone());
    let vazia = catalogue.marca();
    assert_eq!(vazia, catalogue.marca());
    std::fs::write(catalogue.list_path(), "https://a/fonte.json\n").unwrap();
    let com_endereco = catalogue.marca();
    assert_ne!(vazia, com_endereco);
    catalogue.store("https://a/fonte.json", br#"{"name":"A","downloads":[]}"#).unwrap();
    let com_fonte = catalogue.marca();
    assert_ne!(com_endereco, com_fonte);
    assert_eq!(com_fonte, catalogue.marca());
    let _ = std::fs::remove_dir_all(&raiz);
}
