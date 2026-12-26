//! O Matrix cuidando do serviço do celular (`bin/matrix_celular.rs`): registrar para abrir com
//! o Windows, abrir agora, trocar pelo da versão nova e desligar.
//!
//! NÃO É UM SERVIÇO DO WINDOWS (`services.msc`): esses rodam fora da área de trabalho da pessoa
//! e não enxergam as telas, o som nem a música dela. É uma tarefa agendada no login, como a do
//! "Iniciar com o Windows", só que SEM administrador: um programa que atende a rede o dia
//! todo não pode ter mais direito do que precisa. O que exige administrador ele pede ao Matrix
//! aberto, ou abre o Matrix pela tarefa que já existe para isso (ver `elevacao`).
//!
//! QUEM REGISTRA É O MATRIX, a cada abertura, e não o instalador: a atualização pelo menu não
//! roda o instalador e troca a pasta do programa.

use crate::celular_base::{raiz_vitrine, titulo_do_servico, CLASSE_DO_SERVICO};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Para qual programa a tarefa foi registrada por último.
const MARCA: &str = "celular-servico.txt";

/// O serviço desta versão: ao lado do Matrix instalado, ou na pasta em que ele foi compilado.
///
/// EM `media\`, E NÃO SOLTO AO LADO DO `vitrine.exe`: as versões até a 3.1 só aceitam, numa
/// atualização pelo menu, os programas que conhecem pelo nome e o que está em `media\`.
fn programa() -> Option<PathBuf> {
    let pasta = std::env::current_exe().ok()?.parent()?.to_owned();
    [pasta.join("media/celular/matrix_celular.exe"), pasta.join("matrix_celular.exe")].into_iter().find(|p| p.is_file())
        .map(|p| PathBuf::from(p.to_string_lossy().replace('/', "\\")))
}

fn janela() -> Option<HWND> {
    unsafe { FindWindowW(&HSTRING::from(CLASSE_DO_SERVICO), PCWSTR::null()).ok().filter(|h| !h.0.is_null()) }
}
fn titulo(h: HWND) -> String {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}
fn esperar(quanto: Duration, parar: &AtomicBool, mut pronto: impl FnMut() -> bool) -> bool {
    let fim = Instant::now() + quanto;
    loop {
        if pronto() { return true; }
        if Instant::now() >= fim || parar.load(Ordering::SeqCst) { return false; }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// O serviço desta versão no ar, e registrado para o próximo login.
pub fn garantir(parar: &AtomicBool) -> Result<(), String> {
    let exe = programa().ok_or("o matrix_celular.exe não veio junto")?;
    let instalado = crate::elevacao::em_program_files(&exe);
    let certo = titulo_do_servico(&exe);
    if let Some(h) = janela() {
        // O Matrix da pasta de desenvolvimento não derruba o serviço do instalado.
        if titulo(h) == certo || !instalado { return Ok(()); }
        fechar(parar);
    }
    let shell = crate::update_store::helper();
    let registrado = instalado && registrar(&exe, &shell).map_err(|e| eprintln!("celular: tarefa: {e}")).is_ok();
    if parar.load(Ordering::SeqCst) { return Err("desligado".into()); }
    if !(registrado && crate::elevacao::rodar_celular().is_ok()) { abrir_direto(&exe, &shell)?; }
    // Desligado no meio: quem desligou já fechou o que havia, e este pode ter nascido depois.
    let no_ar = esperar(Duration::from_secs(10), parar, || janela().is_some());
    if parar.load(Ordering::SeqCst) && !crate::settings::load().celular { fechar(&AtomicBool::new(false)); return Err("desligado".into()); }
    if no_ar { eprintln!("celular: serviço no ar"); Ok(()) } else { Err("ele não abriu".into()) }
}

/// Registra a tarefa do login quando falta, ou quando a versão mudou de pasta.
fn registrar(exe: &Path, shell: &Path) -> Result<(), String> {
    let marca = raiz_vitrine().join(MARCA);
    let certa = format!("{}\n{}", exe.display(), shell.display());
    if crate::elevacao::tem_celular() && std::fs::read_to_string(&marca).is_ok_and(|t| t == certa) { return Ok(()); }
    crate::elevacao::registrar_celular(exe, shell)?;
    let _ = std::fs::write(marca, certa);
    Ok(())
}

/// Sem a tarefa (o Matrix sem administrador): abre daqui, com os direitos comuns da pessoa.
fn abrir_direto(exe: &Path, shell: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let pasta = exe.parent().unwrap_or(Path::new("."));
    if crate::elevacao::elevado() {
        let args = ["--shell".into(), shell.as_os_str().to_owned()];
        let h = crate::elevacao::abrir_comum(exe, &args, pasta).ok_or("não consegui abrir sem administrador")?;
        unsafe { let _ = windows::Win32::Foundation::CloseHandle(h); }
        return Ok(());
    }
    std::process::Command::new(exe).arg("--shell").arg(shell).current_dir(pasta).creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn fechar(parar: &AtomicBool) {
    if let Some(h) = janela() {
        unsafe { let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0)); }
        esperar(Duration::from_secs(5), parar, || janela().is_none());
    }
}

/// Desligado nas Configurações: fecha o serviço e tira do login.
pub fn desligar() {
    let _ = std::thread::Builder::new().name("matrix-celular-desligar".into()).spawn(|| {
        fechar(&AtomicBool::new(false));
        // Ligado de novo enquanto isto fechava: quem ligou já registrou outra vez.
        if crate::settings::load().celular { return; }
        let _ = std::fs::remove_file(raiz_vitrine().join(MARCA));
        crate::elevacao::remover_celular();
    });
}
