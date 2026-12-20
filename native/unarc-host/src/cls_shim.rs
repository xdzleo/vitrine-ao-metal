//! Compatibilidade com as pontes CLS dos repacks (`cls-*.dll` → `cls-*_x64.exe`).
//!
//! O PROBLEMA, medido no 9 Monkeys of Shaolin (FitGirl): a ponte de 32 bits de
//! cada descompactador (`cls-magic2.dll`, `CLS-srep.dll`, `cls-lollypop.dll`)
//! lança um executável x64 e conversa com ele por eventos e memória
//! compartilhada com nomes combinados (`IOEvent_`, `Read_MapFile_`...). Os
//! executáveis x64 do repack são todos de uma geração que usa `Global\`; a
//! ponte do `magic2` também, mas as do `srep` e do `lolz` são de uma geração
//! anterior e abrem os nomes SEM o prefixo. Resultado: "Can't open read file
//! mapping!" numa caixa escondida, e tudo parado.
//!
//! A CORREÇÃO MORA AQUI, sem tocar em binário do repack: antes de o `unarc.dll`
//! carregar as pontes, este processo as carrega e troca, na tabela de importação
//! DELAS, as quatro funções de nome (criar/abrir evento e memória compartilhada):
//! - criar: como a ponte pediu (o executável acha esses pelo nome original);
//! - abrir: tenta o nome como veio; se não existe, tenta no outro espaço — é
//!   aqui que a ponte antiga não achava a memória de leitura que o executável
//!   novo cria em `Global\`.
//! A caixa de mensagem delas vira uma linha no registro (ninguém está olhando a
//! tela de um processo elevado e oculto), e cada nome vai para o registro, que é
//! o que permite ver a conversa real em vez de deduzi-la.
//!
//! E UM "JOB" DO WINDOWS: todo executável que as pontes lançam morre junto com
//! este processo. Antes, uma ponte travada deixava um `cls-magic2_x64.exe` com
//! 8 GB de RAM órfão, elevado, que o usuário comum nem consegue encerrar.

use std::ffi::{c_char, c_void, CStr, CString};

type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventA(attributes: *const c_void, manual: i32, initial: i32, name: *const c_char) -> Handle;
    fn OpenEventA(access: u32, inherit: i32, name: *const c_char) -> Handle;
    fn CreateFileMappingA(file: Handle, attributes: *const c_void, protect: u32, high: u32, low: u32, name: *const c_char) -> Handle;
    fn OpenFileMappingA(access: u32, inherit: i32, name: *const c_char) -> Handle;
    fn CreateProcessA(
        application: *const c_char, command: *mut c_char, process_attributes: *const c_void, thread_attributes: *const c_void,
        inherit: i32, flags: u32, environment: *const c_void, directory: *const c_char, startup: *const c_void, info: *mut c_void,
    ) -> i32;
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    fn CreateJobObjectA(attributes: *const c_void, name: *const c_char) -> Handle;
    fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, size: u32) -> i32;
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
}

const PAGE_READWRITE: u32 = 0x04;
const GLOBAL: &str = "Global\\";

fn name_of(name: *const c_char) -> Option<String> {
    (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned())
}

/// O mesmo nome no outro espaço: com `Global\` vira sem, e sem vira com.
fn other_space(name: &str) -> String {
    match name.strip_prefix(GLOBAL) {
        Some(rest) => rest.to_string(),
        None => format!("{GLOBAL}{name}"),
    }
}

fn log(function: &str, asked: &str, used: &str, ok: bool) {
    crate::emit(&format!(
        r#"{{"event":"cls","fn":"{function}","name":"{}","used":"{}","ok":{ok}}}"#,
        crate::json_escape(asked),
        crate::json_escape(used)
    ));
}

/// Criar: com o nome que a ponte pediu, sem mexer. MEDIDO: mover a criação para
/// `Global\` faz o executável x64 não achar o que procura ("Launched application
/// does not respond!"). Só o registro muda.
///
/// O ÚLTIMO ERRO VOLTA COMO A FUNÇÃO DE VERDADE O DEIXOU: escrever o registro mexe
/// nele (a saída padrão confere se é console), e a ponte pode olhar
/// `ERROR_ALREADY_EXISTS` depois de criar ou `ERROR_FILE_NOT_FOUND` para esperar.
fn create_with(function: &str, name: *const c_char, create: impl Fn(*const c_char) -> Handle) -> Handle {
    let Some(asked) = name_of(name) else { return create(name) };
    let handle = create(name);
    let error = unsafe { GetLastError() };
    log(function, &asked, &asked, !handle.is_null());
    unsafe { SetLastError(error) };
    handle
}

/// Abrir: o nome como veio; se não existe, no outro espaço.
fn open_with(function: &str, name: *const c_char, open: impl Fn(*const c_char) -> Handle) -> Handle {
    let Some(asked) = name_of(name) else { return open(name) };
    let handle = open(name);
    let error = unsafe { GetLastError() };
    if !handle.is_null() {
        log(function, &asked, &asked, true);
        unsafe { SetLastError(error) };
        return handle;
    }
    if let Ok(other) = CString::new(other_space(&asked)) {
        let handle = open(other.as_ptr());
        if !handle.is_null() {
            let achado = unsafe { GetLastError() };
            log(function, &asked, &other_space(&asked), true);
            unsafe { SetLastError(achado) };
            return handle;
        }
    }
    // A falha volta com o erro do nome que a ponte pediu (o "não existe" que ela espera).
    log(function, &asked, &format!("(erro {error})"), false);
    unsafe { SetLastError(error) };
    std::ptr::null_mut()
}

extern "system" fn hook_create_event(attributes: *const c_void, manual: i32, initial: i32, name: *const c_char) -> Handle {
    create_with("CreateEventA", name, |n| unsafe { CreateEventA(attributes, manual, initial, n) })
}

extern "system" fn hook_open_event(access: u32, inherit: i32, name: *const c_char) -> Handle {
    open_with("OpenEventA", name, |n| unsafe { OpenEventA(access, inherit, n) })
}

extern "system" fn hook_create_mapping(file: Handle, attributes: *const c_void, protect: u32, high: u32, low: u32, name: *const c_char) -> Handle {
    create_with("CreateFileMappingA", name, |n| unsafe { CreateFileMappingA(file, attributes, protect, high, low, n) })
}

extern "system" fn hook_open_mapping(access: u32, inherit: i32, name: *const c_char) -> Handle {
    open_with("OpenFileMappingA", name, |n| unsafe { OpenFileMappingA(access, inherit, n) })
}

#[allow(clippy::too_many_arguments)]
extern "system" fn hook_create_process(
    application: *const c_char, command: *mut c_char, process_attributes: *const c_void, thread_attributes: *const c_void,
    inherit: i32, flags: u32, environment: *const c_void, directory: *const c_char, startup: *const c_void, info: *mut c_void,
) -> i32 {
    let line = name_of(command).or_else(|| name_of(application)).unwrap_or_default();
    let ok = unsafe { CreateProcessA(application, command, process_attributes, thread_attributes, inherit, flags, environment, directory, startup, info) };
    let error = unsafe { GetLastError() };
    crate::emit(&format!(r#"{{"event":"cls_process","command":"{}","ok":{}}}"#, crate::json_escape(&line), ok != 0));
    unsafe { SetLastError(error) };
    ok
}

/// A caixa de erro da ponte vira linha no registro e "OK" na hora: num processo
/// elevado e escondido, uma caixa esperando clique é um travamento.
extern "system" fn hook_message_box(_window: *mut c_void, text: *const c_char, caption: *const c_char, _kind: u32) -> i32 {
    crate::emit(&format!(
        r#"{{"event":"cls_box","caption":"{}","text":"{}"}}"#,
        crate::json_escape(&name_of(caption).unwrap_or_default()),
        crate::json_escape(&name_of(text).unwrap_or_default())
    ));
    1
}

/// Troca, na tabela de importação do módulo, as funções pelo nome.
unsafe fn patch_imports(module: *mut c_void, replacements: &[(&str, usize)]) -> usize {
    let base = module as usize;
    let read32 = |offset: usize| std::ptr::read_unaligned((base + offset) as *const u32) as usize;
    if std::ptr::read_unaligned(base as *const u16) != 0x5a4d { return 0; }
    let nt = read32(0x3c);
    if std::ptr::read_unaligned((base + nt) as *const u32) != 0x0000_4550 { return 0; }
    let optional = nt + 24;
    // PE32 (este processo e as pontes são de 32 bits): diretório de importação em +104.
    if std::ptr::read_unaligned((base + optional) as *const u16) != 0x10b { return 0; }
    let imports = read32(optional + 104);
    if imports == 0 { return 0; }
    let mut patched = 0;
    let mut descriptor = imports;
    loop {
        let names = read32(descriptor);
        let name = read32(descriptor + 12);
        let thunks = read32(descriptor + 16);
        if name == 0 { break; }
        /* SEM TABELA DE NOMES (DLL do Delphi, `CLS-MSC.dll` da DODI antiga): o
         * carregador já trocou cada entrada pelo endereço da função, e ler aquilo
         * como nome derruba o processo (medido no Attack on Titan 2: morria logo
         * depois de ajustar o `cls-lolz.dll`). Aí a função é reconhecida pelo
         * endereço que o próprio sistema dá para ela. */
        if names == 0 {
            if thunks != 0 {
                let library = GetModuleHandleA((base + name) as *const c_char);
                if !library.is_null() {
                    for (function, target) in replacements {
                        let Ok(function) = CString::new(*function) else { continue };
                        let original = GetProcAddress(library, function.as_ptr()) as usize;
                        if original == 0 { continue; }
                        let mut index = 0;
                        loop {
                            let slot = (base + thunks + index * 4) as *mut usize;
                            let value = std::ptr::read_unaligned(slot);
                            if value == 0 { break; }
                            if value == original {
                                let mut old = 0u32;
                                if VirtualProtect(slot.cast(), 4, PAGE_READWRITE, &mut old) != 0 {
                                    std::ptr::write_unaligned(slot, *target);
                                    let mut ignored = 0u32;
                                    VirtualProtect(slot.cast(), 4, old, &mut ignored);
                                    patched += 1;
                                }
                            }
                            index += 1;
                        }
                    }
                }
            }
            descriptor += 20;
            continue;
        }
        let lookup = names;
        let mut index = 0;
        loop {
            let entry = read32(lookup + index * 4);
            if entry == 0 { break; }
            if entry & 0x8000_0000 == 0 {
                let function = CStr::from_ptr((base + entry + 2) as *const c_char).to_string_lossy();
                if let Some((_, target)) = replacements.iter().find(|(n, _)| *n == function) {
                    let slot = (base + thunks + index * 4) as *mut usize;
                    let mut old = 0u32;
                    if VirtualProtect(slot.cast(), 4, PAGE_READWRITE, &mut old) != 0 {
                        std::ptr::write_unaligned(slot, *target);
                        let mut ignored = 0u32;
                        VirtualProtect(slot.cast(), 4, old, &mut ignored);
                        patched += 1;
                    }
                }
            }
            index += 1;
        }
        descriptor += 20;
    }
    patched
}

/// Carrega cada `cls-*.dll` da pasta e troca as funções de nome delas. O
/// `unarc.dll` depois as carrega pelo nome e recebe o mesmo módulo já ajustado.
pub fn prepare(folder: &std::path::Path) {
    let replacements: [(&str, usize); 6] = [
        ("CreateEventA", hook_create_event as *const () as usize),
        ("OpenEventA", hook_open_event as *const () as usize),
        ("CreateFileMappingA", hook_create_mapping as *const () as usize),
        ("OpenFileMappingA", hook_open_mapping as *const () as usize),
        ("CreateProcessA", hook_create_process as *const () as usize),
        ("MessageBoxA", hook_message_box as *const () as usize),
    ];
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let file = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        if !(file.starts_with("cls-") && file.ends_with(".dll")) { continue; }
        let module = crate::carregar(&path);
        if module.is_null() { continue; }
        let patched = unsafe { patch_imports(module, &replacements) };
        crate::emit(&format!(r#"{{"event":"cls_bridge","dll":"{}","patched":{patched}}}"#, crate::json_escape(&file)));
    }
}

#[repr(C)]
struct BasicLimit {
    per_process_time: i64,
    per_job_time: i64,
    flags: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[repr(C)]
struct ExtendedLimit {
    basic: BasicLimit,
    io: [u64; 6],
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory: usize,
    peak_job_memory: usize,
}

/// Todo processo filho morre quando este termina (inclusive morto à força).
pub fn kill_children_on_exit() {
    unsafe {
        let job = CreateJobObjectA(std::ptr::null(), std::ptr::null());
        if job.is_null() { return; }
        let mut info: ExtendedLimit = std::mem::zeroed();
        info.basic.flags = 0x2000; // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if SetInformationJobObject(job, 9, (&info as *const ExtendedLimit).cast(), std::mem::size_of::<ExtendedLimit>() as u32) != 0 {
            AssignProcessToJobObject(job, GetCurrentProcess());
        }
        // O handle fica aberto até o processo acabar: é o fechamento dele que encerra os filhos.
    }
}

#[cfg(test)]
mod tests {
    use super::other_space;

    #[test]
    fn o_outro_espaco() {
        assert_eq!(other_space("Read_MapFile_12"), "Global\\Read_MapFile_12");
        assert_eq!(other_space("Global\\IOEvent_3"), "IOEvent_3");
    }
}
