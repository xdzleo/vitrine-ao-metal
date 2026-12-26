
use std::ffi::{c_char, c_void, CString};
use std::path::PathBuf;



use windows_sys::Win32::System::Environment::SetEnvironmentVariableA;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, SetDllDirectoryW, LOAD_WITH_ALTERED_SEARCH_PATH,
};

// ---------------------------------------------------------------- vtables
//
// Os indices vem das interfaces do SAM (`SAM.API/Interfaces/*.cs`), que
// descrevem a ORDEM das funcoes na vtable. Errar um indice aqui nao da erro de
// compilacao nem de execucao — chama a funcao errada com os argumentos errados.
// Por isso cada um esta nomeado e comentado com a interface de origem.

/// `ISteamClient018`, de `SAM.API/Interfaces/ISteamClient018.cs`.
mod client_vtable {
    pub const CREATE_STEAM_PIPE: usize = 0;
    pub const RELEASE_STEAM_PIPE: usize = 1;
    pub const CONNECT_TO_GLOBAL_USER: usize = 2;
    pub const RELEASE_USER: usize = 4;
    pub const GET_ISTEAM_UTILS: usize = 9;
    pub const GET_ISTEAM_USER_STATS: usize = 13;
    /// `GetISteamUser(hUser, hPipe, versao)` — usado so pra provar que conectou.
    pub const GET_ISTEAM_USER: usize = 5;
}

/// `ISteamUser`, so pra confirmar que a conexao chegou na Steam de verdade.
mod user_vtable {
    pub const B_LOGGED_ON: usize = 1;
}

/// `ISteamUserStats013`, de `SAM.API/Interfaces/ISteamUserStats013.cs`.
mod stats_vtable {
    pub const GET_ACHIEVEMENT: usize = 5;
    pub const SET_ACHIEVEMENT: usize = 6;
    pub const CLEAR_ACHIEVEMENT: usize = 7;
    pub const GET_ACHIEVEMENT_AND_UNLOCK_TIME: usize = 8;
    pub const STORE_STATS: usize = 9;
    pub const GET_ACHIEVEMENT_DISPLAY_ATTRIBUTE: usize = 11;
    pub const GET_NUM_ACHIEVEMENTS: usize = 13;
    pub const GET_ACHIEVEMENT_NAME: usize = 14;
}

/// `ISteamUtils`, so pra confirmar que o processo pegou o AppID certo.
mod utils_vtable {
    pub const GET_APP_ID: usize = 9;
}
/// Le um ponteiro de funcao da vtable de um objeto no estilo COM.
///
/// No x64 do Windows a convencao `thiscall` do C++ e a mesma do `extern "C"`,
/// com o `this` no primeiro argumento — entao da pra tratar tudo como funcao C.
unsafe fn vtable_fn(object: *mut c_void, index: usize) -> *const c_void {
    let vtable = *(object as *mut *const *const c_void);
    *vtable.add(index)
}
/// Uma conquista, do jeito que o cliente Steam a conhece.
#[derive(serde::Serialize)]
struct Achievement {
    /// O identificador interno (`apiname`), que e o que `SetAchievement` recebe.
    id: String,
    /// O nome exibido, quando o jogo declara um.
    name: String,
    description: String,
    unlocked: bool,
    /// Segundos desde a epoca, ou `null` se o jogo nao guardou a hora.
    unlock_time: Option<u32>,
}
/// O que sai no stdout, sempre uma linha de JSON.
#[derive(serde::Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Output {
    Ok {
        app_id: u32,
        achievements: Vec<Achievement>,
    },
    Applied {
        app_id: u32,
        unlocked: Vec<String>,
        locked: Vec<String>,
        /// Nomes que o cliente Steam recusou — quase sempre id inexistente.
        refused: Vec<String>,
    },
    Error {
        message: String,
    },
}

fn fail(message: impl Into<String>) -> ! {
    let output = Output::Error {
        message: message.into(),
    };
    println!("{}", serde_json::to_string(&output).unwrap_or_default());
    std::process::exit(1);
}

/// Onde o cliente Steam esta instalado.
///
/// O SAM le `HKLM\Software\Valve\Steam\InstallPath`. Aqui o caminho vem por
/// argumento: quem chama (o Hydra) ja descobriu isso pra outras coisas, e passar
/// evita ter duas fontes de verdade que podem discordar.
fn steamclient_path(steam_path: &str) -> PathBuf {
    // A pasta da Steam tem AS DUAS: `steamclient.dll` de 32 bits e
    // `steamclient64.dll` de 64. Carregar a de arquitetura errada falha com
    // "não consegui carregar", sem dizer o porquê — foi exatamente o que
    // aconteceu na primeira tentativa. O SAM pega a de 32 porque ele mesmo é um
    // programa de 32 bits; aqui a escolha acompanha a nossa.
    let name = if cfg!(target_pointer_width = "64") {
        "steamclient64.dll"
    } else {
        "steamclient.dll"
    };

    PathBuf::from(steam_path).join(name)
}


struct SteamClient {
    client: *mut c_void,
    pipe: i32,
    user: i32,
    stats: *mut c_void,
}

impl SteamClient {
    unsafe fn connect(steam_path: &str, app_id: u32) -> Result<Self, String> {
        // ANTES de carregar a DLL: ela le esta variavel no proprio carregamento.
        // Depois nao adianta mais.
        let name = CString::new("SteamAppId").unwrap();
        let value = CString::new(app_id.to_string()).unwrap();
        SetEnvironmentVariableA(name.as_ptr() as *const u8, value.as_ptr() as *const u8);

        // A `steamclient.dll` depende de outras DLLs que vivem ao lado dela e em
        // `bin/`. Sem apontar o diretorio, o carregamento falha com "modulo nao
        // encontrado" mesmo com o caminho certo.
        let dirs: Vec<u16> = format!("{steam_path};{steam_path}\\bin")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        SetDllDirectoryW(dirs.as_ptr());

        let dll = steamclient_path(steam_path);
        if !dll.exists() {
            return Err(format!("{} não encontrada em {steam_path}", dll.display()));
        }

        let wide: Vec<u16> = dll
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        let module = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if module.is_null() {
            return Err(format!("não consegui carregar {}", dll.display()));
        }

        let create_interface = GetProcAddress(module, c"CreateInterface".as_ptr() as *const u8)
            .ok_or("a steamclient.dll não exporta CreateInterface")?;
        let create_interface: unsafe extern "C" fn(*const c_char, *mut c_void) -> *mut c_void =
            std::mem::transmute(create_interface);

        let version = CString::new("SteamClient018").unwrap();
        let client = create_interface(version.as_ptr(), std::ptr::null_mut());
        if client.is_null() {
            return Err("não consegui criar o SteamClient018".into());
        }

        let create_pipe: unsafe extern "C" fn(*mut c_void) -> i32 =
            std::mem::transmute(vtable_fn(client, client_vtable::CREATE_STEAM_PIPE));
        let pipe = create_pipe(client);
        if pipe == 0 {
            return Err("o cliente Steam não abriu o canal. Ele está aberto e logado?".into());
        }

        let connect_user: unsafe extern "C" fn(*mut c_void, i32) -> i32 =
            std::mem::transmute(vtable_fn(client, client_vtable::CONNECT_TO_GLOBAL_USER));
        let user = connect_user(client, pipe);
        if user == 0 {
            return Err("não há usuário logado no cliente Steam".into());
        }

        // Confere que o processo REALMENTE pegou o AppID pedido. Se a variavel
        // de ambiente nao tiver valido, tudo daqui pra frente leria as
        // conquistas de outro jogo — silenciosamente.
        let get_utils: unsafe extern "C" fn(
            *mut c_void,
            i32,
            *const c_char,
        ) -> *mut c_void = std::mem::transmute(vtable_fn(client, client_vtable::GET_ISTEAM_UTILS));
        // A string de versão é a mesma do SAM (`GetSteamUtils004` pede
        // "SteamUtils005"). O nome do método e o da interface divergem no
        // original; o que vale é a string.
        let utils_version = CString::new("SteamUtils005").unwrap();
        let utils = get_utils(client, pipe, utils_version.as_ptr());

        if !utils.is_null() {
            let get_app_id: unsafe extern "C" fn(*mut c_void) -> u32 =
                std::mem::transmute(vtable_fn(utils, utils_vtable::GET_APP_ID));
            let actual = get_app_id(utils);

            if actual != app_id {
                return Err(format!(
                    "o cliente Steam respondeu pelo AppID {actual}, não pelo {app_id}"
                ));
            }
        }

        let get_stats: unsafe extern "C" fn(
            *mut c_void,
            i32,
            i32,
            *const c_char,
        ) -> *mut c_void =
            std::mem::transmute(vtable_fn(client, client_vtable::GET_ISTEAM_USER_STATS));
        let stats_version = CString::new("STEAMUSERSTATS_INTERFACE_VERSION013").unwrap();
        let stats = get_stats(client, user, pipe, stats_version.as_ptr());

        if stats.is_null() {
            return Err("não consegui abrir o ISteamUserStats".into());
        }

        Ok(Self {
            client,
            pipe,
            user,
            stats,
        })
    }

    unsafe fn achievement_count(&self) -> u32 {
        let call: unsafe extern "C" fn(*mut c_void) -> u32 =
            std::mem::transmute(vtable_fn(self.stats, stats_vtable::GET_NUM_ACHIEVEMENTS));
        call(self.stats)
    }

    unsafe fn achievement_id(&self, index: u32) -> Option<String> {
        let call: unsafe extern "C" fn(*mut c_void, u32) -> *const c_char =
            std::mem::transmute(vtable_fn(self.stats, stats_vtable::GET_ACHIEVEMENT_NAME));
        let raw = call(self.stats, index);

        if raw.is_null() {
            return None;
        }

        std::ffi::CStr::from_ptr(raw)
            .to_str()
            .ok()
            .map(str::to_owned)
    }

    unsafe fn display_attribute(&self, id: &str, key: &str) -> String {
        let call: unsafe extern "C" fn(
            *mut c_void,
            *const c_char,
            *const c_char,
        ) -> *const c_char = std::mem::transmute(vtable_fn(
            self.stats,
            stats_vtable::GET_ACHIEVEMENT_DISPLAY_ATTRIBUTE,
        ));

        let (Ok(id), Ok(key)) = (CString::new(id), CString::new(key)) else {
            return String::new();
        };

        let raw = call(self.stats, id.as_ptr(), key.as_ptr());
        if raw.is_null() {
            return String::new();
        }

        std::ffi::CStr::from_ptr(raw)
            .to_str()
            .unwrap_or_default()
            .to_owned()
    }

    unsafe fn achievement_state(&self, id: &str) -> Option<(bool, Option<u32>)> {
        let call: unsafe extern "C" fn(
            *mut c_void,
            *const c_char,
            *mut bool,
            *mut u32,
        ) -> bool = std::mem::transmute(vtable_fn(
            self.stats,
            stats_vtable::GET_ACHIEVEMENT_AND_UNLOCK_TIME,
        ));

        let Ok(id) = CString::new(id) else {
            return None;
        };

        let mut achieved = false;
        let mut unlock_time: u32 = 0;

        if !call(self.stats, id.as_ptr(), &mut achieved, &mut unlock_time) {
            return None;
        }

        Some((achieved, if unlock_time > 0 { Some(unlock_time) } else { None }))
    }

    unsafe fn set_achievement(&self, id: &str, unlocked: bool) -> bool {
        let index = if unlocked {
            stats_vtable::SET_ACHIEVEMENT
        } else {
            stats_vtable::CLEAR_ACHIEVEMENT
        };

        let call: unsafe extern "C" fn(*mut c_void, *const c_char) -> bool =
            std::mem::transmute(vtable_fn(self.stats, index));

        let Ok(id) = CString::new(id) else {
            return false;
        };

        call(self.stats, id.as_ptr())
    }

    /// Manda pro servidor. Sem isto, nada do que foi marcado sai da memoria.
    unsafe fn store(&self) -> bool {
        let call: unsafe extern "C" fn(*mut c_void) -> bool =
            std::mem::transmute(vtable_fn(self.stats, stats_vtable::STORE_STATS));
        call(self.stats)
    }

    unsafe fn list(&self) -> Option<Vec<Achievement>> {
        let count = self.achievement_count();
        let mut achievements = Vec::with_capacity(count as usize);

        for index in 0..count {
            let Some(id) = self.achievement_id(index) else {
                continue;
            };

            let (unlocked, unlock_time) = self.achievement_state(&id)?;
            let name = self.display_attribute(&id, "name");
            let description = self.display_attribute(&id, "desc");

            achievements.push(Achievement {
                name: if name.is_empty() { id.clone() } else { name },
                description,
                unlocked,
                unlock_time,
                id,
            });
        }

        Some(achievements)
    }
}

impl Drop for SteamClient {
    fn drop(&mut self) {
        unsafe {
            if self.user != 0 {
                let call: unsafe extern "C" fn(*mut c_void, i32, i32) =
                    std::mem::transmute(vtable_fn(self.client, client_vtable::RELEASE_USER));
                call(self.client, self.pipe, self.user);
            }

            if self.pipe != 0 {
                let call: unsafe extern "C" fn(*mut c_void, i32) -> bool =
                    std::mem::transmute(vtable_fn(self.client, client_vtable::RELEASE_STEAM_PIPE));
                call(self.client, self.pipe);
            }
        }
    }
}


// ---------------------------------------------------------------- instalar pela Steam
//
// Trazido do auxiliar do Hydra-xbox-steam (`native/hydra-steam-achievements`),
// onde os indices foram medidos neste build do cliente. Comentarios completos la.

/// `IClientEngine`, a interface INTERNA do cliente. O AppManager e o 43 (achado por
/// RTTI: `.?AVIClientAppManagerMap@@`).
mod engine_vtable {
    pub const GET_ICLIENT_APP_MANAGER: usize = 43;
}

/// `IClientAppManager`, o que a propria Steam usa quando voce clica "Instalar".
///
/// O NUMERO E SO O PALPITE; quem decide e o NOME (`Metodo::achar`). Cada atualizacao da
/// Steam pode mudar a ordem, e um numero errado chamaria outra funcao em cima do jogo de
/// alguem. Conferidos no cliente de 21/12/2026.
mod app_manager_vtable {
    pub const INSTALL_APP: (&str, usize) = ("InstallApp", 0);
    pub const UNINSTALL_APP: (&str, usize) = ("UninstallApp", 1);
    pub const LAUNCH_APP: (&str, usize) = ("LaunchApp", 2);
    pub const GET_APP_INSTALL_STATE: (&str, usize) = ("GetAppInstallState", 4);
    pub const GET_UPDATE_INFO: (&str, usize) = ("GetUpdateInfo", 20);
    pub const SET_DOWNLOADING_ENABLED: (&str, usize) = ("SetDownloadingEnabled", 39);
    pub const IS_DOWNLOADING_ENABLED: (&str, usize) = ("BIsDownloadingEnabled", 40);
    pub const GET_DOWNLOADING_APP_ID: (&str, usize) = ("GetDownloadingAppID", 42);
    pub const CHANGE_QUEUE_PLACEMENT: (&str, usize) = ("ChangeAppDownloadQueuePlacement", 56);
}

/// `ELaunchSource`: a pagina do jogo na biblioteca.
const LAUNCH_FROM_LIBRARY: u32 = 100;

/// `EAppDownloadQueuePlacement`: o lugar de UM app na fila da Steam (os outros nao mudam).
mod queue_placement {
    /// "Priority First": anda agora.
    pub const FIRST: u32 = 1;
    /// "Priority Paused": sai da fila e guarda o que ja baixou.
    pub const PAUSED: u32 = 6;
}

/// Onde ficam os bytes dentro dos 248 que `GetUpdateInfo` preenche: o registro
/// em 0x78 e o download (rede, comprimido) e o em 0x90 o staging (disco).
mod update_info {
    pub const SIZE: usize = 248;
    pub const BYTES_DOWNLOADED: usize = 0x80;
    pub const BYTES_TO_DOWNLOAD: usize = 0x88;
    pub const BYTES_STAGED: usize = 0x98;
    pub const BYTES_TO_STAGE: usize = 0xA0;
    /// Sentinela depois do buffer: se a struct crescer, vira aviso e nao memoria corrompida.
    pub const GUARD: u64 = 0xDEAD_BEEF_CAFE_BABE;
    pub const GUARD_QWORDS: usize = 8;
    /// Acima disto (2 PiB) o numero so pode ser layout mudado.
    pub const SANE_MAX: u64 = 1 << 51;
}

/// Bits de `EAppState`.
mod app_state {
    pub const UNINSTALLED: u32 = 1;
    pub const FULLY_INSTALLED: u32 = 4;
    pub const UPDATE_RUNNING: u32 = 256;
    pub const UPDATE_PAUSED: u32 = 512;
    pub const UPDATE_STARTED: u32 = 1024;
}

/// Progresso por byte, do jeito que o cliente Steam ve AGORA (o `appmanifest` e
/// so um ponto de checagem gravado de tempos em tempos).
#[derive(serde::Serialize, Clone, Copy, Default)]
struct Progress {
    live: bool,
    bytes_downloaded: u64,
    bytes_to_download: u64,
    bytes_staged: u64,
    bytes_to_stage: u64,
    overflow: bool,
    /// `false` manda quem chamou ignorar os numeros e cair no disco.
    trusted: bool,
}

#[derive(serde::Serialize)]
struct WatchedApp {
    app_id: u32,
    state: u32,
    installed: bool,
    downloading: bool,
    paused: bool,
    progress: Progress,
}

#[derive(serde::Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum AppOutput {
    /// Resultado de `install` / `uninstall` / `pause` / `resume` / `cancel` / `state`.
    App {
        app_id: u32,
        /// `EAppUpdateError` cru (0 = deu certo; em `pause` e `resume`, 1 = a Steam recusou).
        /// `null` no `state`.
        result: Option<i32>,
        state: u32,
        installed: bool,
        downloading: bool,
        paused: bool,
        progress: Progress,
        downloading_app_id: u32,
        downloads_enabled: bool,
    },
    /// Uma amostra do modo `watch`.
    Tick {
        at: u64,
        downloading_app_id: u32,
        /// `false`: a fila inteira esta parada (pausada na tela da Steam, ou por um jogo aberto).
        downloads_enabled: bool,
        apps: Vec<WatchedApp>,
    },
}

fn print_app(output: &AppOutput) {
    use std::io::Write;
    println!("{}", serde_json::to_string(output).unwrap_or_default());
    let _ = std::io::stdout().flush();
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Um modulo carregado: de onde ate onde a memoria dele vai.
#[derive(Clone, Copy)]
struct Module {
    base: usize,
    size: usize,
}

impl Module {
    unsafe fn of(handle: *mut c_void) -> Option<Self> {
        let base = handle as usize;
        // `e_lfanew` em 0x3C; `SizeOfImage` em 0x18 + 56 depois da assinatura.
        let pe = *((base + 0x3C) as *const u32) as usize;
        (pe != 0 && pe < 0x1000).then(|| Self { base, size: *((base + pe + 0x18 + 56) as *const u32) as usize })
    }

    fn has(&self, at: usize, bytes: usize) -> bool {
        at >= self.base && at.saturating_add(bytes) <= self.base + self.size
    }
}

/// O nome que uma funcao de interface da `steamclient64.dll` diz ter.
///
/// Cada uma delas so empacota os argumentos e manda para a Steam, junto com o proprio nome
/// ("InstallApp") para o registro dela. O nome e o PRIMEIRO texto que o codigo cita: um
/// `lea reg, [rip+x]`. Quem nao cita nome nenhum (as que so valem dentro da Steam) cita
/// antes outro texto, e por isso nao passa por outra.
fn cited_name(code: &[u8], at: usize, text_at: impl Fn(usize) -> Option<String>) -> Option<String> {
    code.windows(7).enumerate().find_map(|(i, w)| {
        // REX.W (48 ou 4C), 8D, ModRM com mod=00 e rm=101.
        if !matches!(w[0], 0x48 | 0x4C) || w[1] != 0x8D || w[2] & 0xC7 != 0x05 {
            return None;
        }
        let offset = i32::from_le_bytes([w[3], w[4], w[5], w[6]]) as isize;
        text_at((at + i + 7).wrapping_add_signed(offset))
    })
}

/// Quanto do codigo de uma funcao olhar atras do nome (nesta versao ele aparece antes de 0xE0).
const NAME_WITHIN: usize = 0x200;
/// Ate onde procurar um metodo que mudou de lugar. A interface tem 116.
const METHODS_MAX: usize = 200;

/// O nome do metodo `index` de um objeto, ou `None` se ali nao ha um metodo com nome.
unsafe fn method_name(module: Module, object: *mut c_void, index: usize) -> Option<String> {
    let vtable = *(object as *const usize);
    if !module.has(vtable + index * 8, 8) {
        return None;
    }
    let at = *((vtable + index * 8) as *const usize);
    if !module.has(at, NAME_WITHIN) {
        return None;
    }
    let code = std::slice::from_raw_parts(at as *const u8, NAME_WITHIN);
    cited_name(code, at, |text| {
        let bytes = module.has(text, 64).then(|| std::slice::from_raw_parts(text as *const u8, 64))?;
        let end = bytes.iter().position(|b| *b == 0).filter(|n| *n >= 3)?;
        bytes[..end].iter().all(|b| b.is_ascii_graphic()).then(|| String::from_utf8_lossy(&bytes[..end]).into_owned())
    })
}

/// Onde esta o metodo pedido: no numero conhecido, ou onde a Steam o pos. `None` se nao
/// ha nenhum com esse nome, ou se ha mais de um.
fn locate(wanted: (&str, usize), name_at: impl Fn(usize) -> Option<String>) -> Option<usize> {
    let is = |i: &usize| name_at(*i).as_deref() == Some(wanted.0);
    if is(&wanted.1) {
        return Some(wanted.1);
    }
    let mut found = (0..METHODS_MAX).filter(is);
    found.next().filter(|_| found.next().is_none())
}

/// Instalar sem abrir a janela da Steam: a MESMA funcao que o botao "Instalar" chama.
///
/// `SteamClientLaunch=1` e obrigatorio: sem ele o processo tenta virar servidor de
/// IPC e o `ConnectToGlobalUser` devolve um handle morto.
struct SteamAppManager {
    module: Module,
    manager: *mut c_void,
    client: *mut c_void,
    pipe: i32,
    user: i32,
}

/// Devolve o canal: a Steam tem teto de canais e nao recolhe os de processo morto.
impl Drop for SteamAppManager {
    fn drop(&mut self) {
        unsafe {
            if !self.client.is_null() {
                if self.user != 0 {
                    let release_user: unsafe extern "C" fn(*mut c_void, i32, i32) =
                        std::mem::transmute(vtable_fn(self.client, client_vtable::RELEASE_USER));
                    release_user(self.client, self.pipe, self.user);
                }
                if self.pipe != 0 {
                    let release_pipe: unsafe extern "C" fn(*mut c_void, i32) -> bool =
                        std::mem::transmute(vtable_fn(self.client, client_vtable::RELEASE_STEAM_PIPE));
                    release_pipe(self.client, self.pipe);
                }
            }
        }
    }
}

impl SteamAppManager {
    /// SEM `SteamAppId`: com ele a Steam trata este processo como O JOGO ABERTO, e ela
    /// não baixa enquanto um jogo está aberto (a opção dela vem desligada). Acompanhar o
    /// download parava o download: a barra congelava e a velocidade ficava em zero até o
    /// auxiliar fechar. Instalar e ler o progresso não precisam de jogo nenhum.
    unsafe fn connect(steam_path: &str, _app_id: u32) -> Result<Self, String> {
        let app = CString::new("SteamAppId").unwrap();
        SetEnvironmentVariableA(app.as_ptr() as *const u8, std::ptr::null());
        let launch = CString::new("SteamClientLaunch").unwrap();
        let launch_value = CString::new("1").unwrap();
        SetEnvironmentVariableA(launch.as_ptr() as *const u8, launch_value.as_ptr() as *const u8);

        let dirs: Vec<u16> = format!("{steam_path};{steam_path}\\bin").encode_utf16().chain(std::iter::once(0)).collect();
        SetDllDirectoryW(dirs.as_ptr());

        let dll = steamclient_path(steam_path);
        if !dll.exists() {
            return Err(format!("{} nao encontrada em {steam_path}", dll.display()));
        }
        let wide: Vec<u16> = dll.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let module = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if module.is_null() {
            return Err(format!("nao consegui carregar {}", dll.display()));
        }
        let create_interface = GetProcAddress(module, c"CreateInterface".as_ptr() as *const u8)
            .ok_or("a steamclient.dll nao exporta CreateInterface")?;
        let create_interface: unsafe extern "C" fn(*const c_char, *mut c_void) -> *mut c_void =
            std::mem::transmute(create_interface);

        let client_version = CString::new("SteamClient021").unwrap();
        let client = create_interface(client_version.as_ptr(), std::ptr::null_mut());
        if client.is_null() {
            return Err("nao consegui criar o SteamClient021".into());
        }
        let create_pipe: unsafe extern "C" fn(*mut c_void) -> i32 =
            std::mem::transmute(vtable_fn(client, client_vtable::CREATE_STEAM_PIPE));
        let pipe = create_pipe(client);
        if pipe == 0 {
            return Err("o cliente Steam nao abriu o canal. Ele esta aberto e logado?".into());
        }
        let connect_user: unsafe extern "C" fn(*mut c_void, i32) -> i32 =
            std::mem::transmute(vtable_fn(client, client_vtable::CONNECT_TO_GLOBAL_USER));
        let user = connect_user(client, pipe);
        if user == 0 {
            return Err("nao ha usuario logado no cliente Steam".into());
        }
        let Some(image) = Module::of(module as *mut c_void) else {
            return Err("a steamclient64.dll nao tem o formato esperado".into());
        };
        let mut this = Self { module: image, manager: std::ptr::null_mut(), client, pipe, user };

        // A PROVA de que conectou na Steam de verdade.
        let get_user: unsafe extern "C" fn(*mut c_void, i32, i32, *const c_char) -> *mut c_void =
            std::mem::transmute(vtable_fn(client, client_vtable::GET_ISTEAM_USER));
        let user_version = CString::new("SteamUser023").unwrap();
        let steam_user = get_user(client, user, pipe, user_version.as_ptr());
        if steam_user.is_null() {
            return Err("nao consegui abrir o ISteamUser".into());
        }
        let logged_on: unsafe extern "C" fn(*mut c_void) -> bool =
            std::mem::transmute(vtable_fn(steam_user, user_vtable::B_LOGGED_ON));
        if !logged_on(steam_user) {
            return Err("o cliente Steam nao esta logado".into());
        }

        let engine_version = CString::new("CLIENTENGINE_INTERFACE_VERSION005").unwrap();
        let engine = create_interface(engine_version.as_ptr(), std::ptr::null_mut());
        if engine.is_null() {
            return Err("nao consegui criar o IClientEngine".into());
        }
        let get_manager: unsafe extern "C" fn(*mut c_void, i32, i32, *const c_char) -> *mut c_void =
            std::mem::transmute(vtable_fn(engine, engine_vtable::GET_ICLIENT_APP_MANAGER));
        let manager_version = CString::new("IClientAppManager").unwrap();
        let manager = get_manager(engine, user, pipe, manager_version.as_ptr());
        if manager.is_null() {
            return Err("nao consegui abrir o IClientAppManager".into());
        }
        this.manager = manager;
        Ok(this)
    }

    /// A funcao com este nome, ou o erro que diz que a Steam mudou. Nada e chamado pelo
    /// numero sem o nome conferir.
    unsafe fn method(&self, wanted: (&str, usize)) -> Result<*const c_void, String> {
        locate(wanted, |i| method_name(self.module, self.manager, i))
            .map(|i| vtable_fn(self.manager, i))
            .ok_or_else(|| format!("esta versao da Steam nao tem mais {}", wanted.0))
    }

    unsafe fn state(&self, app_id: u32) -> Result<u32, String> {
        let get_state: unsafe extern "C" fn(*mut c_void, u32) -> u32 =
            std::mem::transmute(self.method(app_manager_vtable::GET_APP_INSTALL_STATE)?);
        Ok(get_state(self.manager, app_id))
    }

    /// `folder = -1` = pasta padrao da Steam.
    unsafe fn install(&self, app_id: u32, folder: i32) -> Result<i32, String> {
        let install: unsafe extern "C" fn(*mut c_void, u32, i32, bool) -> i32 =
            std::mem::transmute(self.method(app_manager_vtable::INSTALL_APP)?);
        Ok(install(self.manager, app_id, folder, false))
    }

    /// Abre o jogo pelo jeito `option` (o numero dele na ficha), sem a pergunta da Steam: e o que
    /// a janela dela manda depois do clique. Conferida na `steamclient64.dll` de 12/2026: o jogo
    /// vai por PONTEIRO, e o que volta e o numero do pedido.
    unsafe fn launch(&self, app_id: u32, option: u32, args: &str) -> Result<i32, String> {
        let launch: unsafe extern "C" fn(*mut c_void, *const u64, u32, u32, *const c_char) -> u64 =
            std::mem::transmute(self.method(app_manager_vtable::LAUNCH_APP)?);
        let args = CString::new(args).map_err(|_| "parametros invalidos".to_string())?;
        let game = app_id as u64;
        launch(self.manager, &game, option, LAUNCH_FROM_LIBRARY, args.as_ptr());
        Ok(0)
    }

    unsafe fn uninstall(&self, app_id: u32) -> Result<i32, String> {
        let uninstall: unsafe extern "C" fn(*mut c_void, u32) -> i32 =
            std::mem::transmute(self.method(app_manager_vtable::UNINSTALL_APP)?);
        Ok(uninstall(self.manager, app_id))
    }

    /// Muda o lugar de UM app na fila. `false`: a Steam recusou.
    unsafe fn place(&self, app_id: u32, placement: u32) -> Result<bool, String> {
        let change: unsafe extern "C" fn(*mut c_void, u32, u32) -> bool =
            std::mem::transmute(self.method(app_manager_vtable::CHANGE_QUEUE_PLACEMENT)?);
        Ok(change(self.manager, app_id, placement))
    }

    /// Os downloads estao ligados na Steam? O "pausar" da tela dela desliga todos de uma vez, e um
    /// jogo aberto tambem.
    unsafe fn downloads_enabled(&self) -> Result<bool, String> {
        let enabled: unsafe extern "C" fn(*mut c_void) -> bool =
            std::mem::transmute(self.method(app_manager_vtable::IS_DOWNLOADING_ENABLED)?);
        Ok(enabled(self.manager))
    }

    /// Poe o app na frente da fila. Com a fila inteira pausada na tela da Steam, ela volta a andar:
    /// sem isso o app iria para a frente de uma fila parada.
    unsafe fn resume(&self, app_id: u32) -> Result<i32, String> {
        if !self.downloads_enabled()? {
            let enable: unsafe extern "C" fn(*mut c_void, bool) -> bool =
                std::mem::transmute(self.method(app_manager_vtable::SET_DOWNLOADING_ENABLED)?);
            enable(self.manager, true);
        }
        Ok(!self.place(app_id, queue_placement::FIRST)? as i32)
    }

    /// Desiste de um download NOVO: a Steam para e apaga o que veio (e a mesma funcao que
    /// desinstala). O JOGO JA INSTALADO E RECUSADO AQUI, com o estado lido na hora: cancelar
    /// a atualizacao de um jogo nunca pode apagar o jogo.
    unsafe fn cancel(&self, app_id: u32) -> Result<i32, String> {
        let state = self.state(app_id)?;
        if !cancelable(state) {
            return Err(format!("o app {app_id} nao e um download novo (estado {state})"));
        }
        self.uninstall(app_id)
    }

    unsafe fn downloading_app_id(&self) -> Result<u32, String> {
        let call: unsafe extern "C" fn(*mut c_void) -> u32 =
            std::mem::transmute(self.method(app_manager_vtable::GET_DOWNLOADING_APP_ID)?);
        Ok(call(self.manager))
    }

    unsafe fn progress(&self, app_id: u32) -> Result<Progress, String> {
        const QWORDS: usize = update_info::SIZE / 8;
        let mut buffer = [0u64; QWORDS + update_info::GUARD_QWORDS];
        for slot in buffer.iter_mut().skip(QWORDS) {
            *slot = update_info::GUARD;
        }
        let call: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) -> bool =
            std::mem::transmute(self.method(app_manager_vtable::GET_UPDATE_INFO)?);
        let live = call(self.manager, app_id, buffer.as_mut_ptr() as *mut c_void);
        let overflow = buffer[QWORDS..].iter().any(|slot| *slot != update_info::GUARD);
        let bytes = |offset: usize| buffer[offset / 8];
        let bytes_downloaded = bytes(update_info::BYTES_DOWNLOADED);
        let bytes_to_download = bytes(update_info::BYTES_TO_DOWNLOAD);
        let bytes_staged = bytes(update_info::BYTES_STAGED);
        let bytes_to_stage = bytes(update_info::BYTES_TO_STAGE);
        let sane = |done: u64, total: u64| done <= update_info::SANE_MAX && total <= update_info::SANE_MAX && done <= total;
        let trusted = live && !overflow && sane(bytes_downloaded, bytes_to_download) && sane(bytes_staged, bytes_to_stage);
        Ok(Progress { live, bytes_downloaded, bytes_to_download, bytes_staged, bytes_to_stage, overflow, trusted })
    }

    unsafe fn watched(&self, app_id: u32) -> Result<WatchedApp, String> {
        let state = self.state(app_id)?;
        Ok(WatchedApp {
            app_id,
            state,
            installed: state & app_state::FULLY_INSTALLED != 0,
            downloading: state & (app_state::UPDATE_RUNNING | app_state::UPDATE_STARTED) != 0,
            paused: state & app_state::UPDATE_PAUSED != 0,
            progress: self.progress(app_id)?,
        })
    }

    unsafe fn report(&self, app_id: u32, result: Option<i32>) -> Result<AppOutput, String> {
        let app = self.watched(app_id)?;
        Ok(AppOutput::App {
            app_id,
            result,
            state: app.state,
            installed: app.installed,
            downloading: app.downloading,
            paused: app.paused,
            progress: app.progress,
            downloading_app_id: self.downloading_app_id()?,
            downloads_enabled: self.downloads_enabled()?,
        })
    }

    unsafe fn tick(&self, apps: &std::collections::BTreeSet<u32>) -> Result<AppOutput, String> {
        Ok(AppOutput::Tick {
            at: now_ms(),
            downloading_app_id: self.downloading_app_id()?,
            downloads_enabled: self.downloads_enabled()?,
            apps: apps.iter().map(|id| self.watched(*id)).collect::<Result<_, _>>()?,
        })
    }
}

/// Um download que ainda nao virou jogo instalado: a Steam o conhece (1 e "desinstalado",
/// o que ela diz de um app que nao esta aqui) e ele nao tem o bit "instalado por inteiro".
fn cancelable(state: u32) -> bool {
    state & !app_state::UNINSTALLED != 0 && state & app_state::FULLY_INSTALLED == 0
}

/// Um processo vivo com UM canal, sondando os apps pedidos. Linhas na entrada:
/// `watch <appid>`, `unwatch <appid>`, `quit`. O fim da entrada encerra (e o `Drop`
/// devolve o canal). Sem nada para olhar por 2 minutos, sai sozinho.
unsafe fn watch(manager: &SteamAppManager, first: u32, interval_ms: u64) {
    use std::collections::BTreeSet;
    use std::io::BufRead;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    let pending: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let closed = Arc::new(AtomicBool::new(false));
    {
        let pending = Arc::clone(&pending);
        let closed = Arc::clone(&closed);
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                match line {
                    Ok(line) => pending.lock().unwrap_or_else(|e| e.into_inner()).push(line),
                    Err(_) => break,
                }
            }
            closed.store(true, Ordering::SeqCst);
        });
    }
    let mut apps: BTreeSet<u32> = BTreeSet::new();
    if first != 0 {
        apps.insert(first);
    }
    let idle_limit = std::time::Duration::from_secs(120);
    let mut idle_since = std::time::Instant::now();
    loop {
        for line in pending.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some("watch"), Some(id)) => { if let Ok(id) = id.parse::<u32>() { apps.insert(id); } }
                (Some("unwatch"), Some(id)) => { if let Ok(id) = id.parse::<u32>() { apps.remove(&id); } }
                (Some("quit"), _) => return,
                _ => {}
            }
        }
        if closed.load(Ordering::SeqCst) {
            return;
        }
        if apps.is_empty() {
            if idle_since.elapsed() > idle_limit {
                return;
            }
        } else {
            idle_since = std::time::Instant::now();
            match manager.tick(&apps) {
                Ok(tick) => print_app(&tick),
                // Quem chamou ve a saida acabar; voltar daqui devolve o canal.
                Err(message) => return print(&Output::Error { message }),
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(interval_ms));
    }
}

fn print(output: &Output) {
    println!("{}", serde_json::to_string(output).unwrap_or_default());
}


fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        fail(
            "uso: steam_achievements <caminho-da-steam> <appid> list\n       \
             steam_achievements <caminho-da-steam> <appid> unlock <id> [id...]\n       \
             steam_achievements <caminho-da-steam> <appid> lock <id> [id...]",
        );
    }

    let steam_path = args[0].clone();
    let Ok(app_id) = args[1].parse::<u32>() else {
        fail("appid invalido");
    };
    let command = args[2].clone();

    // Instalar, desinstalar e o progresso usam uma conexao PROPRIA (IClientAppManager)
    // e precisam funcionar para jogo que ainda nem esta instalado.
    if matches!(command.as_str(), "install" | "uninstall" | "launch" | "pause" | "resume" | "cancel" | "state" | "progress" | "watch-install") {
        let manager = match unsafe { SteamAppManager::connect(&steam_path, app_id) } {
            Ok(manager) => manager,
            Err(message) => fail(message),
        };
        if command == "watch-install" {
            let interval = args.get(3).and_then(|v| v.parse::<u64>().ok()).unwrap_or(1000).clamp(250, 10_000);
            unsafe { watch(&manager, app_id, interval) };
            return;
        }
        let result = unsafe {
            match command.as_str() {
                "install" => manager.install(app_id, args.get(3).and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1)).map(Some),
                "launch" => match args.get(3).and_then(|v| v.parse::<u32>().ok()) {
                    Some(option) => manager.launch(app_id, option, args.get(4).map_or("", String::as_str)).map(Some),
                    None => Err("diga o numero do jeito de abrir".into()),
                },
                "uninstall" => manager.uninstall(app_id).map(Some),
                "pause" => manager.place(app_id, queue_placement::PAUSED).map(|ok| Some(!ok as i32)),
                "resume" => manager.resume(app_id).map(Some),
                "cancel" => manager.cancel(app_id).map(Some),
                _ => Ok(None),
            }
        };
        match result.and_then(|result| unsafe { manager.report(app_id, result) }) {
            Ok(output) => print_app(&output),
            Err(message) => {
                drop(manager); // `fail` sai do processo sem passar pelo `Drop`, que devolve o canal
                fail(message)
            }
        }
        return;
    }

    let client = match unsafe { SteamClient::connect(&steam_path, app_id) } {
        Ok(client) => client,
        Err(message) => fail(message),
    };


    match command.as_str() {
        "list" => {
            let achievements = unsafe { client.list() }.unwrap_or_else(|| fail("A Steam ainda nao forneceu os estados das conquistas"));
            print(&Output::Ok {
                app_id,
                achievements,
            });
        }

        "watch" => {
            use std::io::Write;
            let mut previous = String::new();
            loop {
                if let Some(achievements) = unsafe { client.list() } {
                    let json = serde_json::to_string(&Output::Ok { app_id, achievements }).unwrap_or_default();
                    if json != previous { println!("{json}"); previous = json; }
                    else { println!("{{\"status\":\"heartbeat\"}}"); }
                } else { println!("{{\"status\":\"waiting\"}}"); }
                if std::io::stdout().flush().is_err() { break; }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        "unlock" | "lock" => {
            let unlocking = command == "unlock";
            let ids = &args[3..];
            if ids.is_empty() {
                fail("informe pelo menos uma conquista");
            }

            let mut applied = Vec::new();
            let mut refused = Vec::new();
            for id in ids {
                if unsafe { client.set_achievement(id, unlocking) } {
                    applied.push(id.clone());
                } else {
                    refused.push(id.clone());
                }
            }

            /* UMA GRAVACAO SO NO FIM: `StoreStats` e uma ida ao servidor, e
             * chamar por conquista transformaria trinta mudancas em trinta
             * viagens. */
            if !applied.is_empty() && !unsafe { client.store() } {
                fail("o cliente Steam recusou salvar as conquistas");
            }

            print(&Output::Applied {
                app_id,
                unlocked: if unlocking { applied.clone() } else { Vec::new() },
                locked: if unlocking { Vec::new() } else { applied },
                refused,
            });
        }

        other => fail(format!("comando desconhecido: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lea reg, [rip+x]` para um texto que esta `ahead` bytes depois do fim da instrucao.
    fn lea(rex: u8, modrm: u8, ahead: i32) -> Vec<u8> {
        [&[rex, 0x8D, modrm][..], &ahead.to_le_bytes()].concat()
    }

    #[test]
    fn o_nome_do_metodo_e_o_primeiro_texto_que_ele_cita() {
        // `lea rcx,[rsp+30]` nao e texto; depois o nome e, por ultimo, o da interface.
        let mut code = vec![0x48, 0x8D, 0x4C, 0x24, 0x30];
        let name_at = 0x1000 + code.len() + 7 + 0x50;
        code.extend(lea(0x48, 0x3D, 0x50));
        code.extend(lea(0x4C, 0x0D, 0x90));
        let text = |at: usize| Some(if at == name_at { "InstallApp" } else { "IClientAppManager" }.to_string());
        assert_eq!(cited_name(&code, 0x1000, text).as_deref(), Some("InstallApp"));
        // Endereco que nao e texto: segue procurando em vez de aceitar qualquer coisa.
        assert_eq!(cited_name(&code, 0x1000, |at| (at != name_at).then(|| "IClientAppManager".to_string())).as_deref(), Some("IClientAppManager"));
        assert_eq!(cited_name(&[0x90; 64], 0x1000, |_| Some("InstallApp".into())), None);
    }

    #[test]
    fn a_steam_que_muda_a_ordem_nao_leva_a_outra_funcao() {
        let table = |names: &'static [&'static str]| move |i: usize| names.get(i).filter(|n| !n.is_empty()).map(|n| n.to_string());
        let wanted = ("ChangeAppDownloadQueuePlacement", 2);
        assert_eq!(locate(wanted, table(&["InstallApp", "UninstallApp", "ChangeAppDownloadQueuePlacement"])), Some(2));
        // Entrou uma funcao no meio: vale o nome, nao o numero.
        assert_eq!(locate(wanted, table(&["InstallApp", "", "UninstallApp", "ChangeAppDownloadQueuePlacement"])), Some(3));
        // Sumiu, ou o nome aparece duas vezes: nao chama nada.
        assert_eq!(locate(wanted, table(&["InstallApp", "UninstallApp", "GetUpdateInfo"])), None);
        assert_eq!(locate(wanted, table(&["ChangeAppDownloadQueuePlacement", "ChangeAppDownloadQueuePlacement"])), None);
    }

    #[test]
    fn cancelar_nunca_alcanca_um_jogo_instalado() {
        // Baixando, na fila, pausado e recem-pedido.
        for state in [1306, 1050, 1026, 1538, 2, 18] {
            assert!(cancelable(state), "{state}");
        }
        // Instalado, atualizando, com atualizacao pausada por erro, e o que nao existe.
        for state in [4, 6, 1286, 1542, 1030, 8196, 1, 0] {
            assert!(!cancelable(state), "{state}");
        }
    }
}
