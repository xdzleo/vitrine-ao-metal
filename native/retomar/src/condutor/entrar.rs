//! Põe a peça dentro de um jogo que acabou de abrir. As mesmas recusas do jogar sem foco
//! (`native/background/policy.h`): nada com proteção contra trapaça, nem na pasta nem carregado.
use crate::{erro, falta, ponte::*, R};
use std::{os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::atomic::Ordering::*, time::Duration};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Diagnostics::{Debug::WriteProcessMemory, ToolHelp::*}, LibraryLoader::*, Memory::*, Threading::*}};

/// A mesma lista das outras peças.
const PROTEGIDOS: &str = include_str!("../../../background/protected.txt");
fn protegido(nome: &str) -> bool {
    let nome = nome.to_lowercase();
    PROTEGIDOS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).any(|m| nome.contains(m))
}
/// Na dúvida, não: pasta que não dá para ler inteira, atalho para fora ou fundo demais.
fn pasta_limpa(raiz: &Path) -> bool {
    fn ver(p: &Path, fundo: usize, conta: &mut usize) -> bool {
        let Ok(d) = std::fs::read_dir(p) else { return false };
        for e in d {
            let Ok(e) = e else { return false };
            *conta += 1;
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { return false };
            let atalho = std::os::windows::fs::MetadataExt::file_attributes(&m) & FILE_ATTRIBUTE_REPARSE_POINT != 0;
            if *conta > 30_000 || fundo > 10 || atalho || protegido(&e.file_name().to_string_lossy()) { return false; }
            if m.is_dir() && !ver(&e.path(), fundo + 1, conta) { return false; }
        }
        true
    }
    raiz.is_absolute() && raiz.parent().is_some() && !protegido(&raiz.to_string_lossy())
        && std::fs::symlink_metadata(raiz).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        && ver(raiz, 0, &mut 0)
}
fn texto(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }
/// Os módulos do jogo: nome, caminho e onde. Vazio enquanto ele nasce.
fn modulos(pid: u32) -> Vec<(String, String, usize)> {
    unsafe {
        let mut f = INVALID_HANDLE_VALUE;
        for _ in 0..4 {
            f = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
            if f != INVALID_HANDLE_VALUE || GetLastError() != ERROR_BAD_LENGTH { break; }
        }
        if f == INVALID_HANDLE_VALUE { return Vec::new(); }
        let (mut m, mut v): (MODULEENTRY32W, _) = (std::mem::zeroed(), Vec::new());
        m.dwSize = std::mem::size_of_val(&m) as u32;
        let mut ok = Module32FirstW(f, &mut m);
        while ok != 0 {
            v.push((texto(&m.szModule).to_lowercase(), texto(&m.szExePath), m.modBaseAddr as usize));
            ok = Module32NextW(f, &mut m);
        }
        let inteira = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(f);
        if inteira { v } else { Vec::new() }
    }
}

pub fn entrar(pid: u32, nasc: u64, exe: &Path, raiz: &Path, dll: &Path) -> R<()> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_CREATE_THREAD | PROCESS_VM_OPERATION | PROCESS_VM_WRITE | PROCESS_VM_READ | PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() || nasceu(h) != nasc || WaitForSingleObject(h, 0) != WAIT_TIMEOUT { return falta(erro::IDENTIDADE, "o jogo não é mais o mesmo"); }
        let (mut b, mut n) = (vec![0u16; 32768], 32768u32);
        if QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) == 0 { return falta(erro::IDENTIDADE, "não sei que jogo é"); }
        let real = PathBuf::from(std::ffi::OsString::from_wide(&b[..n as usize]));
        let igual = |a: &Path, b: &Path| a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase();
        if !igual(&real, exe) { return falta(erro::IDENTIDADE, "o executável é outro"); }
        let mut wow = 0;
        if IsWow64Process(h, &mut wow) == 0 || wow != 0 { return falta(erro::ARQUITETURA, "jogo de 32 bits"); }
        let dentro = real.to_string_lossy().to_lowercase().starts_with(&format!("{}\\", raiz.to_string_lossy().trim_end_matches('\\').to_lowercase()));
        if !dentro || protegido(&real.to_string_lossy()) || !pasta_limpa(raiz) { return falta(erro::PROTEGIDO, "a pasta do jogo não passou na conferência"); }

        // Um processo que está nascendo ainda não tem a lista de módulos: espero por ela aqui.
        let kernel = GetModuleHandleW("kernel32.dll\0".encode_utf16().collect::<Vec<_>>().as_ptr());
        let Some(carrega) = GetProcAddress(kernel, c"LoadLibraryW".as_ptr().cast()) else { return falta(erro::RECUSOU, "sem LoadLibraryW") };
        let mut dono = null_mut();
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, carrega as *const u16, &mut dono);
        let mut c = [0u16; 1024];
        GetModuleFileNameW(dono, c.as_mut_ptr(), 1024);
        let nome_dono = texto(&c).rsplit('\\').next().unwrap_or_default().to_lowercase();
        let mut la = 0;
        for _ in 0..200 {
            let m = modulos(pid);
            if m.iter().any(|m| protegido(&m.1)) { return falta(erro::PROTEGIDO, "o jogo carregou uma proteção"); }
            if let Some(k) = m.iter().find(|m| m.0 == nome_dono) { la = k.2; break; }
            if WaitForSingleObject(h, 5) != WAIT_TIMEOUT { return falta(erro::IDENTIDADE, "o jogo fechou"); }
        }
        if la == 0 { return falta(erro::RECUSOU, "o jogo não ficou pronto para receber a peça"); }

        if pronta(pid, nasc) == 1 { return Ok(()); }
        if !dll.is_absolute() || !dll.is_file() { return falta(erro::RECUSOU, "sem o arquivo da peça"); }
        let w: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
        let bytes = w.len() * 2;
        let onde = VirtualAllocEx(h, null(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if onde.is_null() || WriteProcessMemory(h, onde, w.as_ptr().cast(), bytes, null_mut()) == 0 { return falta(erro::RECUSOU, "o jogo recusou a peça"); }
        let rotina: LPTHREAD_START_ROUTINE = Some(std::mem::transmute::<usize, unsafe extern "system" fn(*mut std::ffi::c_void) -> u32>(la + carrega as usize - dono as usize));
        let t = CreateRemoteThread(h, null(), 0, rotina, onde, 0, null_mut());
        if t.is_null() { return falta(erro::RECUSOU, "o jogo recusou a peça"); }
        // Se demorar, o carregador ainda pode estar lendo o caminho: a memória fica lá.
        if WaitForSingleObject(t, 5000) == WAIT_OBJECT_0 { VirtualFreeEx(h, onde, 0, MEM_RELEASE); }
        CloseHandle(t);
        for _ in 0..500 {
            match pronta(pid, nasc) {
                1 => return Ok(()),
                -1 => break,
                _ => if WaitForSingleObject(h, 0) != WAIT_TIMEOUT { return falta(erro::IDENTIDADE, "o jogo fechou"); }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        falta(erro::RECUSOU, "a peça entrou e não ficou pronta")
    }
}
/// 1: a peça está ouvindo; -1: desistiu; 0: ainda não.
fn pronta(pid: u32, nasc: u64) -> i32 {
    unsafe {
        let m = OpenFileMappingW(FILE_MAP_READ, 0, nome(pid, nasc, "").as_ptr());
        if m.is_null() { return 0; }
        let v = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(m);
        if v.Value.is_null() { return 0; }
        let r = (*(v.Value as *const Ponte)).pronta.load(Acquire);
        UnmapViewOfFile(v);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jogo_com_protecao_nao_entra() {
        assert!(protegido("C:\\Jogos\\X\\EasyAntiCheat\\a.dll") && protegido("BEService.exe") && !protegido("Cyberpunk2077.exe"));
        let d = std::env::temp_dir().join(format!("retomar-politica-{}", std::process::id()));
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin/jogo.exe"), "x").unwrap();
        assert!(pasta_limpa(&d) && !pasta_limpa(Path::new("C:\\")) && !pasta_limpa(&d.join("nada")));
        std::fs::write(d.join("bin/EasyAntiCheat_x64.dll"), "x").unwrap();
        assert!(!pasta_limpa(&d));
        std::fs::remove_dir_all(d).unwrap();
    }
}
