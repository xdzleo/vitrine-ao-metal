//! Monitores presentes no cabo, inclusive os desativados por Win+P / "Somente 1".
use crate::monitors::Monitor;
use windows::Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*};

fn text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len())])
}
fn query() -> Result<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>), String> {
    unsafe {
        for _ in 0..4 {
            let (mut pc, mut mc) = (0, 0);
            let result = GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut pc, &mut mc);
            if result != ERROR_SUCCESS { return Err(format!("Não foi possível consultar as saídas de vídeo ({})", result.0)); }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); pc as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mc as usize];
            let result = QueryDisplayConfig(QDC_ALL_PATHS, &mut pc, paths.as_mut_ptr(), &mut mc, modes.as_mut_ptr(), None);
            if result == ERROR_INSUFFICIENT_BUFFER { continue; }
            if result != ERROR_SUCCESS { return Err(format!("Não foi possível ler as saídas de vídeo ({})", result.0)); }
            paths.truncate(pc as usize); modes.truncate(mc as usize);
            return Ok((paths, modes));
        }
    }
    Err("As telas mudaram durante a consulta; tente novamente".into())
}
fn name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String)> {
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = std::mem::size_of_val(&target) as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 { return None; }
    let id = text(&target.monitorDevicePath);
    (!id.is_empty()).then(|| (id, text(&target.monitorFriendlyDeviceName)))
}

/// Lista para Configurações > Tela. As telas ativas vêm primeiro; as inativas
/// têm área zero e só passam a integrar a lista de aparelhos depois de ativadas.
pub fn available(active: &[Monitor]) -> Vec<Monitor> {
    let mut out = active.to_vec();
    if let Ok((paths, _)) = query() {
        for path in paths.iter().filter(|p| p.targetInfo.targetAvailable.as_bool()) {
            if let Some((id, name)) = name(path) {
                if !out.iter().any(|m| m.id.eq_ignore_ascii_case(&id)) {
                    out.push(Monitor { name: if name.is_empty() { "Tela conectada".into() } else { name }, id, ..Default::default() });
                }
            }
        }
    }
    out
}
fn source_key(path: &DISPLAYCONFIG_PATH_INFO) -> (i32, u32, u32) {
    (path.sourceInfo.adapterId.HighPart, path.sourceInfo.adapterId.LowPart, path.sourceInfo.id)
}
fn free_source<'a>(paths: &'a [DISPLAYCONFIG_PATH_INFO], id: &str) -> Option<&'a DISPLAYCONFIG_PATH_INFO> {
    let used: Vec<_> = paths.iter().filter(|p| p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0).map(source_key).collect();
    paths.iter().find(|p| p.targetInfo.targetAvailable.as_bool() && !used.contains(&source_key(p))
        && name(p).is_some_and(|(target, _)| target.eq_ignore_ascii_case(id)))
}

/// Ativa apenas a saída escolhida, acrescentando-a à direita da área atual.
/// Preserva todas as telas ativas, suas posições, seus modos e a principal.
/// `validate_only` pergunta ao driver sem alterar nenhuma tela.
pub fn enable(id: &str, validate_only: bool) -> Result<bool, String> {
    if id.is_empty() { return Ok(false); }
    let active = crate::monitors::list();
    if active.iter().any(|m| m.id.eq_ignore_ascii_case(id)) { return Ok(false); }
    let (paths, mut modes) = query()?;
    let mut added = *free_source(&paths, id).ok_or("A tela escolhida não está disponível em uma saída de vídeo livre")?;
    let mut preferred = DISPLAYCONFIG_TARGET_PREFERRED_MODE::default();
    preferred.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE;
    preferred.header.size = std::mem::size_of_val(&preferred) as u32;
    preferred.header.adapterId = added.targetInfo.adapterId;
    preferred.header.id = added.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut preferred.header) } != 0 || preferred.width == 0 || preferred.height == 0 {
        return Err("A tela conectada não informou um modo de vídeo disponível".into());
    }
    let mut source = DISPLAYCONFIG_MODE_INFO::default();
    source.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
    source.id = added.sourceInfo.id;
    source.adapterId = added.sourceInfo.adapterId;
    unsafe {
        source.Anonymous.sourceMode.width = preferred.width;
        source.Anonymous.sourceMode.height = preferred.height;
        source.Anonymous.sourceMode.pixelFormat = DISPLAYCONFIG_PIXELFORMAT_32BPP;
        source.Anonymous.sourceMode.position.x = active.iter().map(|m| m.rect.right).max().unwrap_or(0);
        source.Anonymous.sourceMode.position.y = active.iter().map(|m| m.rect.top).min().unwrap_or(0);
        added.sourceInfo.Anonymous.modeInfoIdx = modes.len() as u32;
        added.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
    }
    modes.push(source);
    added.flags = DISPLAYCONFIG_PATH_ACTIVE;
    let mut selected: Vec<_> = paths.into_iter().filter(|p| p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0).collect();
    selected.push(added);
    let flags = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_VALIDATE) };
    if result != 0 { return Err(format!("O Windows recusou ativar a tela escolhida (código {result})")); }
    if validate_only { return Ok(true); }
    let result = unsafe { SetDisplayConfig(Some(&selected), Some(&modes), flags | SDC_APPLY | SDC_SAVE_TO_DATABASE) };
    if result != 0 { return Err(format!("Não foi possível ativar a tela escolhida (código {result})")); }
    for _ in 0..30 {
        if crate::monitors::list().iter().any(|m| m.id.eq_ignore_ascii_case(id)) { return Ok(true); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("A tela não respondeu. Se for uma TV em repouso, ligue no controle dela e tente de novo".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventario_preserva_telas_ativas_sem_duplicar_identidade() {
        let active = crate::monitors::list();
        let available = available(&active);
        assert!(available.len() >= active.len());
        assert_eq!(&available[..active.len()], &active);
        let mut ids = std::collections::HashSet::new();
        for m in &available { assert!(ids.insert(m.id.to_ascii_lowercase())); }
        assert_eq!(enable("", true), Ok(false));
        if let Some(m) = active.first() { assert_eq!(enable(&m.id, true), Ok(false)); }
    }
}
