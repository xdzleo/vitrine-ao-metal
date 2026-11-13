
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
mod app_manager_vtable {
    pub const INSTALL_APP: usize = 0;
    pub const UNINSTALL_APP: usize = 1;
    pub const GET_APP_INSTALL_STATE: usize = 4;
    pub const GET_UPDATE_INFO: usize = 20;
    pub const GET_DOWNLOADING_APP_ID: usize = 42;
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
    /// Resultado de `install` / `uninstall` / `state`.
    App {
        app_id: u32,
        /// `EAppUpdateError` cru (0 = deu certo). `null` no `state`.
        result: Option<i32>,
        state: u32,
        installed: bool,
        downloading: bool,
        paused: bool,
        progress: Progress,
        downloading_app_id: u32,
    },
    /// Uma amostra do modo `watch`.
    Tick {
        at: u64,
        downloading_app_id: u32,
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

/// Instalar sem abrir a janela da Steam: a MESMA funcao que o botao "Instalar" chama.
///
/// `SteamClientLaunch=1` e obrigatorio: sem ele o processo tenta virar servidor de
/// IPC e o `ConnectToGlobalUser` devolve um handle morto.
struct SteamAppManager {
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
        let mut this = Self { manager: std::ptr::null_mut(), client, pipe, user };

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

    unsafe fn state(&self, app_id: u32) -> u32 {
        let get_state: unsafe extern "C" fn(*mut c_void, u32) -> u32 =
            std::mem::transmute(vtable_fn(self.manager, app_manager_vtable::GET_APP_INSTALL_STATE));
        get_state(self.manager, app_id)
    }

    /// `folder = -1` = pasta padrao da Steam.
    unsafe fn install(&self, app_id: u32, folder: i32) -> i32 {
        let install: unsafe extern "C" fn(*mut c_void, u32, i32, bool) -> i32 =
            std::mem::transmute(vtable_fn(self.manager, app_manager_vtable::INSTALL_APP));
        install(self.manager, app_id, folder, false)
    }

    unsafe fn uninstall(&self, app_id: u32) -> i32 {
        let uninstall: unsafe extern "C" fn(*mut c_void, u32, bool) -> i32 =
            std::mem::transmute(vtable_fn(self.manager, app_manager_vtable::UNINSTALL_APP));
        uninstall(self.manager, app_id, false)
    }

    unsafe fn downloading_app_id(&self) -> u32 {
        let call: unsafe extern "C" fn(*mut c_void) -> u32 =
            std::mem::transmute(vtable_fn(self.manager, app_manager_vtable::GET_DOWNLOADING_APP_ID));
        call(self.manager)
    }

    unsafe fn progress(&self, app_id: u32) -> Progress {
        const QWORDS: usize = update_info::SIZE / 8;
        let mut buffer = [0u64; QWORDS + update_info::GUARD_QWORDS];
        for slot in buffer.iter_mut().skip(QWORDS) {
            *slot = update_info::GUARD;
        }
        let call: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) -> bool =
            std::mem::transmute(vtable_fn(self.manager, app_manager_vtable::GET_UPDATE_INFO));
        let live = call(self.manager, app_id, buffer.as_mut_ptr() as *mut c_void);
        let overflow = buffer[QWORDS..].iter().any(|slot| *slot != update_info::GUARD);
        let bytes = |offset: usize| buffer[offset / 8];
        let bytes_downloaded = bytes(update_info::BYTES_DOWNLOADED);
        let bytes_to_download = bytes(update_info::BYTES_TO_DOWNLOAD);
        let bytes_staged = bytes(update_info::BYTES_STAGED);
        let bytes_to_stage = bytes(update_info::BYTES_TO_STAGE);
        let sane = |done: u64, total: u64| done <= update_info::SANE_MAX && total <= update_info::SANE_MAX && done <= total;
        let trusted = live && !overflow && sane(bytes_downloaded, bytes_to_download) && sane(bytes_staged, bytes_to_stage);
        Progress { live, bytes_downloaded, bytes_to_download, bytes_staged, bytes_to_stage, overflow, trusted }
    }

    unsafe fn watched(&self, app_id: u32) -> WatchedApp {
        let state = self.state(app_id);
        WatchedApp {
            app_id,
            state,
            installed: state & app_state::FULLY_INSTALLED != 0,
            downloading: state & (app_state::UPDATE_RUNNING | app_state::UPDATE_STARTED) != 0,
            paused: state & app_state::UPDATE_PAUSED != 0,
            progress: self.progress(app_id),
        }
    }

    unsafe fn report(&self, app_id: u32, result: Option<i32>) -> AppOutput {
        let app = self.watched(app_id);
        AppOutput::App {
            app_id,
            result,
            state: app.state,
            installed: app.installed,
            downloading: app.downloading,
            paused: app.paused,
            progress: app.progress,
            downloading_app_id: self.downloading_app_id(),
        }
    }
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
            print_app(&AppOutput::Tick {
                at: now_ms(),
                downloading_app_id: manager.downloading_app_id(),
                apps: apps.iter().map(|id| manager.watched(*id)).collect(),
            });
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
    if matches!(command.as_str(), "install" | "uninstall" | "state" | "progress" | "watch-install") {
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
                "install" => Some(manager.install(app_id, args.get(3).and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1))),
                "uninstall" => Some(manager.uninstall(app_id)),
                _ => None,
            }
        };
        print_app(&unsafe { manager.report(app_id, result) });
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
