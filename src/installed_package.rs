//! Consulta de instalação local por identidade exata do pacote, fora do desenho.
//! A biblioteca da conta não comprova instalação e o AUMID não é sempre `!App`.

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::*;

/// Retorna somente um aplicativo registrado para este usuário, com pasta presente.
pub fn launch_target(family: &str) -> Option<String> {
    instalado(family).map(|(alvo, _)| alvo)
}

/// O alvo de abrir (`shell:appsFolder\...`) e a pasta do pacote instalado, quando há.
pub fn instalado(family: &str) -> Option<(String, std::path::PathBuf)> {
    if family.is_empty() || family.contains('\0') { return None; }
    unsafe { query(family) }
}

/// Só a pasta do pacote, sem exigir um aplicativo único nele (o do app Xbox tem vários).
pub fn pasta(family: &str) -> Option<std::path::PathBuf> {
    if family.is_empty() || family.contains('\0') { return None; }
    unsafe { percorrer(family, |_, pasta| Some(pasta)) }
}

unsafe fn query(family: &str) -> Option<(String, std::path::PathBuf)> {
    percorrer(family, |name, pasta| {
        let mut info = std::ptr::null_mut();
        if OpenPackageInfoByFullName(name, 0, &mut info) != ERROR_SUCCESS { return None; }
        let result = application_id(info, family);
        let _ = ClosePackageInfo(info);
        result.map(|id| (format!("shell:appsFolder\\{id}"), pasta))
    })
}

/// O primeiro pacote da família, com a pasta no disco, que serve a quem pergunta.
unsafe fn percorrer<T>(family: &str, serve: impl Fn(PCWSTR, std::path::PathBuf) -> Option<T>) -> Option<T> {
    let family_w = HSTRING::from(family);
    let (mut count, mut length) = (0, 0);
    let result = GetPackagesByPackageFamily(&family_w, &mut count, None, &mut length, PWSTR::null());
    if result != ERROR_INSUFFICIENT_BUFFER || count == 0 || count > 128 || length > 65536 { return None; }
    let mut names = vec![PWSTR::null(); count as usize];
    let mut buffer = vec![0u16; length as usize];
    if GetPackagesByPackageFamily(&family_w, &mut count, Some(names.as_mut_ptr()), &mut length, PWSTR(buffer.as_mut_ptr())) != ERROR_SUCCESS { return None; }
    for name in names.into_iter().take(count as usize).filter(|n| !n.is_null()) {
        let name = PCWSTR(name.0);
        let mut path_length = 0;
        if GetPackagePathByFullName(name, &mut path_length, PWSTR::null()) != ERROR_INSUFFICIENT_BUFFER
            || path_length == 0 || path_length > 32768 { continue; }
        let mut path = vec![0u16; path_length as usize];
        if GetPackagePathByFullName(name, &mut path_length, PWSTR(path.as_mut_ptr())) != ERROR_SUCCESS { continue; }
        let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
        let pasta = std::path::PathBuf::from(String::from_utf16_lossy(&path[..end]));
        if !pasta.is_dir() { continue; }
        if let Some(achado) = serve(name, pasta) { return Some(achado); }
    }
    None
}

unsafe fn application_id(info: *const _PACKAGE_INFO_REFERENCE, family: &str) -> Option<String> {
    let (mut bytes, mut count) = (0, 0);
    if GetPackageApplicationIds(info, &mut bytes, None, Some(&mut count)) != ERROR_INSUFFICIENT_BUFFER
        || bytes == 0 || bytes > 1024 * 1024 { return None; }
    // O buffer começa com uma tabela de ponteiros. `usize` garante alinhamento.
    let mut storage = vec![0usize; (bytes as usize).div_ceil(std::mem::size_of::<usize>())];
    if GetPackageApplicationIds(info, &mut bytes, Some(storage.as_mut_ptr().cast()), Some(&mut count)) != ERROR_SUCCESS
        || count as usize > storage.len() { return None; }
    let mut ids = Vec::new();
    let base = storage.as_ptr() as usize;
    let limit = base + storage.len() * std::mem::size_of::<usize>();
    for &pointer in storage.iter().take(count as usize) {
        if pointer < base || pointer >= limit || pointer % 2 != 0 { continue; }
        let chars = std::slice::from_raw_parts(pointer as *const u16, (limit-pointer)/2);
        let Some(end) = chars.iter().position(|c| *c == 0) else { continue; };
        let id = String::from_utf16_lossy(&chars[..end]);
        if id.split_once('!').is_some_and(|(p, app)| p.eq_ignore_ascii_case(family) && !app.is_empty()) { ids.push(id); }
    }
    if ids.len() == 1 { ids.pop() }
    else { ids.into_iter().find(|id| id.ends_with("!App")) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn historico_sem_pacote_registrado_nao_tem_alvo() {
        assert!(super::launch_target("").is_none());
        assert!(super::launch_target("Invalid\0Family").is_none());
        assert!(super::launch_target("Vitrine.NotInstalledRegression_0000000000000").is_none());
    }
}
