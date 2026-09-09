//! Output discovery uses MMDeviceAPI. Default routing uses the non-SDK
//! IPolicyConfig ABI also used by EarTrumpet; availability is checked at runtime.
//! No role, microphone, volume or endpoint property changes happen during listing.
use windows::{
    core::*,
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Media::Audio::*, System::Com::*,
    },
};
type Outcome<T> = std::result::Result<T, String>;
#[derive(Clone, Debug)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub console: bool,
    pub media: bool,
}
#[repr(transparent)]
#[derive(Clone)]
struct Policy(IUnknown);
#[repr(C)]
struct PolicyTable {
    base: IUnknown_Vtbl,
    // Unused ABI slots: GetMixFormat through SetPropertyValue. Never called.
    unused: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
unsafe impl Interface for Policy {
    type Vtable = PolicyTable;
    const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
}
fn policy() -> Outcome<Policy> {
    unsafe {
        CoCreateInstance(
            &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
            None,
            CLSCTX_ALL,
        )
    }
    .map_err(|_| "A troca nativa de saída não está disponível nesta versão do Windows".into())
}
fn enumerator() -> Outcome<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(|e| format!("Saídas de áudio indisponíveis ({})", e.code()))
}
fn id(device: &IMMDevice) -> Outcome<String> {
    unsafe {
        let wide = device.GetId().map_err(|e| e.to_string())?;
        let result = wide
            .to_string()
            .map_err(|_| "Identificador de áudio inválido".into());
        CoTaskMemFree(Some(wide.0.cast()));
        result
    }
}
fn current(e: &IMMDeviceEnumerator, role: ERole) -> Outcome<String> {
    unsafe {
        id(&e
            .GetDefaultAudioEndpoint(eRender, role)
            .map_err(|_| "Nenhuma saída padrão disponível")?)
    }
}
fn set(p: &Policy, id: &str, role: ERole) -> Outcome<()> {
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    unsafe { (p.vtable().set_default)(p.as_raw(), PCWSTR(wide.as_ptr()), role).ok() }
        .map_err(|e| format!("O Windows recusou a troca de saída ({})", e.code()))
}
pub fn list() -> Outcome<(Vec<Output>, bool)> {
    let e = enumerator()?;
    let can_switch = policy().is_ok();
    let console = current(&e, eConsole).ok();
    let media = current(&e, eMultimedia).ok();
    unsafe {
        let devices = e
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(|e| e.to_string())?;
        let count = devices.GetCount().map_err(|e| e.to_string())?;
        if count > 256 {
            return Err("Número de saídas de áudio inesperado".into());
        }
        let mut output = Vec::with_capacity(count as usize);
        for index in 0..count {
            let device = devices.Item(index).map_err(|e| e.to_string())?;
            let key = id(&device)?;
            let name = device
                .OpenPropertyStore(STGM_READ)
                .and_then(|p| p.GetValue(&PKEY_Device_FriendlyName))
                .map(|v| v.to_string())
                .unwrap_or_else(|_| "Saída de áudio".into());
            output.push(Output {
                console: console.as_deref() == Some(&key),
                media: media.as_deref() == Some(&key),
                id: key,
                name,
            });
        }
        output.sort_by(|a, b| b.console.cmp(&a.console).then(a.name.cmp(&b.name)));
        Ok((output, can_switch))
    }
}
// Tests inject state changes, including a concurrent choice made outside Vitrine.
fn roles(
    selected: &str,
    mut get: impl FnMut(usize) -> Outcome<String>,
    mut set: impl FnMut(usize, &str) -> Outcome<()>,
) -> Outcome<()> {
    let before = [get(0)?, get(1)?];
    for index in 0..2 {
        let result = if before[index] == selected {
            Ok(())
        } else {
            set(index, selected)
        }
        .and_then(|_| {
            if get(index)? == selected {
                Ok(())
            } else {
                Err("A saída escolhida não ficou disponível".into())
            }
        });
        if let Err(error) = result {
            let mut restored = true;
            for undo in (0..=index).rev() {
                // Never overwrite a different choice made by Windows or another app.
                if before[undo] != selected && get(undo).is_ok_and(|v| v == selected) {
                    restored &= set(undo, &before[undo]).is_ok();
                }
            }
            return Err(if restored {
                error
            } else {
                format!("{error}. Confira a saída atual; a restauração foi parcial.")
            });
        }
    }
    Ok(())
}
pub fn select(selected: &str) -> Outcome<String> {
    if selected.is_empty() || selected.len() > 4096 || selected.contains('\0') {
        return Err("Identificador de áudio inválido".into());
    }
    let e = enumerator()?;
    let p = policy()?;
    let device = unsafe { e.GetDevice(&HSTRING::from(selected)) }
        .map_err(|_| "Esta saída não está mais conectada")?;
    if unsafe { device.cast::<IMMEndpoint>().and_then(|e| e.GetDataFlow()) }
        .map_err(|e| e.to_string())?
        != eRender
    {
        return Err("O dispositivo selecionado não é uma saída de áudio".into());
    }
    if unsafe { device.GetState() }.map_err(|e| e.to_string())? != DEVICE_STATE_ACTIVE {
        return Err("Esta saída não está mais disponível".into());
    }
    roles(
        selected,
        |i| current(&e, [eConsole, eMultimedia][i]),
        |i, key| set(&p, key, [eConsole, eMultimedia][i]),
    )?;
    Ok(
        "Saída selecionada para jogos e mídia. Alguns jogos exigem reabrir para mudar o áudio."
            .into(),
    )
}
/// Idempotent real ABI validation: set each role to its own current endpoint.
pub fn check_unchanged() -> Outcome<usize> {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let result = (|| {
        let e = enumerator()?;
        let p = policy()?;
        let before = [
            current(&e, eConsole)?,
            current(&e, eMultimedia)?,
            current(&e, eCommunications)?,
        ];
        for (i, role) in [eConsole, eMultimedia].iter().enumerate() {
            set(&p, &before[i], *role)?;
            if current(&e, *role)? != before[i] {
                return Err("A saída mudou durante o teste".into());
            }
        }
        if current(&e, eCommunications)? != before[2] {
            return Err("A saída de chamadas mudou durante o teste".into());
        }
        Ok(list()?.0.len())
    })();
    if initialized {
        unsafe {
            CoUninitialize();
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[test]
    fn routing_changes_only_console_and_media() {
        let state = RefCell::new(["tv".to_owned(), "speakers".to_owned(), "headset".to_owned()]);
        roles(
            "hdmi",
            |i| Ok(state.borrow()[i].clone()),
            |i, id| {
                state.borrow_mut()[i] = id.into();
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(*state.borrow(), ["hdmi", "hdmi", "headset"]);
    }
    #[test]
    fn partial_failure_restores_previous_routing() {
        let state = RefCell::new(["tv".to_owned(), "speakers".to_owned()]);
        let result = roles(
            "hdmi",
            |i| Ok(state.borrow()[i].clone()),
            |i, id| {
                if i == 1 && id == "hdmi" {
                    return Err("disconnected".into());
                }
                state.borrow_mut()[i] = id.into();
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(*state.borrow(), ["tv", "speakers"]);
    }
    #[test]
    fn rollback_preserves_a_concurrent_external_choice() {
        let state = RefCell::new(["tv".to_owned(), "speakers".to_owned()]);
        let result = roles(
            "hdmi",
            |i| Ok(state.borrow()[i].clone()),
            |i, id| {
                if i == 1 && id == "hdmi" {
                    state.borrow_mut()[0] = "external".into();
                    return Err("disconnected".into());
                }
                state.borrow_mut()[i] = id.into();
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(*state.borrow(), ["external", "speakers"]);
    }
}
