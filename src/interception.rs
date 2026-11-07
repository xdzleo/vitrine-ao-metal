//! O DRIVER DE TECLADO E MOUSE (Interception): o que deixa um teclado e um mouse irem
//! só para a tela do console, sem mexer no cursor do Windows nem digitar nas janelas da
//! outra tela. Sem ele, todo teclado e mouse são do Windows.
//!
//! O driver se registra como filtro das classes de teclado e de mouse
//! (`UpperFilters` = `keyboard` / `mouse` nas classes do Windows).

/// O driver está instalado e ativo?
pub fn pronto() -> bool {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;
    // Os serviços do driver: `keyboard` e `mouse` em Services, com o binário instalado.
    unsafe {
        ["keyboard", "mouse"].iter().all(|s| {
            let mut tipo = REG_VALUE_TYPE(0);
            let mut buf = [0u16; 260];
            let mut bytes = (buf.len() * 2) as u32;
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(format!(r"SYSTEM\CurrentControlSet\Services\{s}")),
                &HSTRING::from("ImagePath"),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
                Some(&mut tipo),
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut bytes),
            )
            .is_ok()
        })
    }
}
