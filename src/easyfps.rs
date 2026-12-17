//! EasyFPS na Vitrine: o botão no menu, o ajudante elevado e o mostrador sobre o jogo.
//!
//! A Vitrine continua sem privilégio. Ligar o EasyFPS pela primeira vez abre
//! UM aviso do Windows (UAC), que instala o ajudante numa pasta protegida e a
//! tarefa agendada que o roda elevado; daí em diante ligar é só iniciar a
//! tarefa. O ajudante publica numa memória compartilhada só de leitura (ver
//! `easyfps_shared.rs`), e o mostrador é a mesma superfície DX12 transparente
//! da notificação de conquista: sem foco, sem entrada, nada injetado no jogo.
//!
//! O AVISO DO WINDOWS NUNCA APARECE SOZINHO. Na abertura, com o EasyFPS ligado
//! e o ajudante instalado, a tarefa é só iniciada; se o ajudante instalado for
//! de outra versão (a Vitrine foi atualizada), o estado vira "atualizar" e a
//! pessoa liga de novo quando quiser — nunca um UAC no meio de um jogo.

use crate::easyfps_shared as shared;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Off,
    /// O aviso do Windows está aberto, ou a cópia está acontecendo.
    Installing,
    /// A tarefa foi pedida; esperando o primeiro dado.
    Starting,
    On,
    /// O ajudante instalado é de outra versão: ligar de novo atualiza (com UAC).
    NeedsUpdate,
    Failed(String),
}

pub struct EasyFps {
    pub enabled: bool,
    /// As ventoinhas também precisam do ajudante (ele é quem fala com o chip da placa):
    /// com isto ligado, ele fica rodando mesmo com o mostrador desligado.
    pub fans: bool,
    pub status: Status,
    work: Option<Receiver<Result<(), String>>>,
    view: Option<(HANDLE, *const shared::Snapshot)>,
    started: Instant,
    last: Option<shared::Snapshot>,
}

impl Drop for EasyFps {
    fn drop(&mut self) { self.close_view(); }
}

fn installed_helper() -> PathBuf {
    let root = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).unwrap_or_else(|| "C:\\Program Files".into());
    PathBuf::from(root).join("Vitrine").join("EasyFPS").join("vitrine_sensor.exe")
}

fn bundled_helper() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join("vitrine_sensor.exe");
    path.is_file().then_some(path)
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    use sha2::{Digest, Sha256};
    let (Ok(x), Ok(y)) = (std::fs::read(a), std::fs::read(b)) else { return false };
    x.len() == y.len() && Sha256::digest(&x) == Sha256::digest(&y)
}

/// O ajudante instalado é exatamente o que veio com esta Vitrine.
fn up_to_date() -> Result<bool, String> {
    let bundled = bundled_helper().ok_or("vitrine_sensor.exe não está ao lado do Tungsten")?;
    let installed = installed_helper();
    Ok(installed.is_file() && same_file(&bundled, &installed))
}

fn current_sid() -> Option<String> {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::*;
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut size = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
        let mut buffer = vec![0u8; size as usize];
        let ok = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), size, &mut size).is_ok();
        let _ = CloseHandle(token);
        if !ok { return None; }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut text = windows::core::PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        let _ = LocalFree(HLOCAL(text.0.cast()));
        sid
    }
}

/// `vitrine_sensor.exe --instalar <SID>` com o aviso do Windows; espera terminar.
fn install_with_uac() -> Result<(), String> {
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let helper = bundled_helper().ok_or("vitrine_sensor.exe não está ao lado do Tungsten")?;
    let sid = current_sid().ok_or("não consegui ler a conta do Windows")?;
    let file = HSTRING::from(helper.as_os_str());
    let params = HSTRING::from(format!("--instalar {sid}"));
    let verb = HSTRING::from("runas");
    let mut info = windows::Win32::UI::Shell::SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        crate::foco_trava::liberar();
        if ShellExecuteExW(&mut info).is_err() {
            return Err("o aviso do Windows foi recusado".into());
        }
        if info.hProcess.is_invalid() { return Err("o instalador não abriu".into()); }
        let _ = WaitForSingleObject(info.hProcess, 180_000);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        if code != 0 { return Err(format!("a instalação falhou (código {code}); detalhes em {}", installed_helper().with_file_name("easyfps.log").display())); }
    }
    Ok(())
}

fn run_task() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let out = std::process::Command::new(PathBuf::from(root).join("System32").join("schtasks.exe"))
        .args(["/Run", "/TN", shared::TASK_NAME])
        .creation_flags(0x0800_0000)
        .output().map_err(|e| format!("schtasks: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("a tarefa não iniciou: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

impl EasyFps {
    /// `enabled` vem das preferências. Na abertura nunca pede UAC.
    pub fn new(enabled: bool, fans: bool) -> Self {
        let mut me = Self { enabled, fans, status: Status::Off, work: None, view: None, started: Instant::now(), last: None };
        if enabled || fans { me.begin(false); }
        me
    }

    /// Alguém precisa do ajudante: o mostrador ou as ventoinhas.
    fn wanted(&self) -> bool { self.enabled || self.fans }

    fn running(&self) -> bool { matches!(self.status, Status::Installing | Status::Starting | Status::On) }

    /// As ventoinhas passaram a precisar do ajudante, ou deixaram de precisar. Ligar pode
    /// abrir o aviso do Windows (instalar ou atualizar): só por um pedido da pessoa.
    pub fn want_fans(&mut self, on: bool) {
        if on == self.fans && (!on || self.running()) { return; }
        self.fans = on;
        if on {
            if !self.running() { self.begin(true); }
        } else if !self.enabled {
            self.stop();
        }
    }

    /// O botão do menu.
    pub fn toggle(&mut self) {
        if self.status == Status::Installing { return; }
        self.enabled = !self.enabled || matches!(self.status, Status::NeedsUpdate | Status::Failed(_));
        if self.enabled {
            if !matches!(self.status, Status::Starting | Status::On) { self.begin(true); }
        } else if self.fans {
            // As ventoinhas continuam precisando do ajudante: só o mostrador some.
        } else {
            self.stop();
        }
    }

    fn begin(&mut self, allow_uac: bool) {
        let (tx, rx) = channel();
        self.status = if allow_uac { Status::Installing } else { Status::Starting };
        self.started = Instant::now();
        std::thread::Builder::new().name("easyfps-inicio".into()).spawn(move || {
            let result = (|| -> Result<(), String> {
                if !up_to_date()? {
                    if !allow_uac { return Err("atualizar".into()); }
                    install_with_uac()?;
                }
                run_task()
            })();
            let _ = tx.send(result);
            crate::wake::notify();
        }).ok();
        self.work = Some(rx);
    }

    fn stop(&mut self) {
        unsafe {
            if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(shared::STOP_EVENT)) {
                let _ = SetEvent(event);
                let _ = CloseHandle(event);
            }
        }
        self.close_view();
        self.last = None;
        self.work = None;
        self.status = Status::Off;
    }

    fn close_view(&mut self) {
        if let Some((handle, view)) = self.view.take() {
            unsafe {
                let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: view as *mut _ });
                let _ = CloseHandle(handle);
            }
        }
    }

    fn open_view(&mut self) {
        if self.view.is_some() { return; }
        unsafe {
            let Ok(handle) = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(shared::MAPPING)) else { return };
            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, shared::SIZE);
            if view.Value.is_null() { let _ = CloseHandle(handle); return; }
            self.view = Some((handle, view.Value as *const shared::Snapshot));
        }
    }

    /// Chamado pelo laço. `true` quando algo que aparece na tela mudou.
    pub fn poll(&mut self) -> bool {
        let before = (self.status.clone(), self.last.map(|s| s.tick_ms));
        if let Some(rx) = &self.work {
            if let Ok(result) = rx.try_recv() {
                self.work = None;
                match result {
                    Ok(()) => { self.status = Status::Starting; self.started = Instant::now(); }
                    Err(e) if e == "atualizar" => self.status = Status::NeedsUpdate,
                    Err(e) => { self.status = Status::Failed(e); self.enabled = false; self.fans = false; }
                }
            }
        }
        if self.wanted() && matches!(self.status, Status::Starting | Status::On) {
            self.open_view();
            let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
            let fresh = self.view.and_then(|(_, view)| unsafe { shared::read(view) }).filter(|s| now.saturating_sub(s.tick_ms) < 3000);
            match fresh {
                Some(s) => { self.last = Some(s); self.status = Status::On; }
                None => {
                    self.last = None;
                    // A memória sobra de um ajudante que caiu: reabrir na próxima.
                    if self.status == Status::On { self.close_view(); self.status = Status::Starting; self.started = Instant::now(); }
                    if self.status == Status::Starting && self.started.elapsed() > Duration::from_secs(10) {
                        self.status = Status::Failed("o ajudante não respondeu".into());
                        self.enabled = false;
                        self.fans = false;
                    }
                }
            }
        }
        before != (self.status.clone(), self.last.map(|s| s.tick_ms))
    }

    /// O que o mostrador usa: só com o EasyFPS ligado.
    pub fn snapshot(&self) -> Option<&shared::Snapshot> { self.last.as_ref().filter(|_| self.status == Status::On && self.enabled) }

    /// A última leitura do ajudante, ligado por quem for (as ventoinhas usam esta).
    pub fn readings(&self) -> Option<&shared::Snapshot> { self.last.as_ref().filter(|_| self.status == Status::On) }

    /// O texto do botão no menu.
    pub fn status_label(&self) -> String {
        match &self.status {
            Status::Off => "Desligado".into(),
            Status::Installing => "Confirme o aviso do Windows…".into(),
            Status::Starting => "Ligando…".into(),
            Status::On => "Ligado".into(),
            Status::NeedsUpdate => "Atualizar (pede o aviso do Windows)".into(),
            Status::Failed(e) => format!("Falhou: {e}"),
        }
    }

    /// Quando o laço precisa acordar para o próximo dado.
    pub fn deadline(&self) -> Option<Instant> {
        (self.wanted() && (matches!(self.status, Status::Starting | Status::On) || self.work.is_some()))
            .then(|| Instant::now() + Duration::from_millis(500))
    }
}

/// O que o mostrador e a página de desempenho escrevem, já formatado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    pub fps: String,
    pub fps_value: f32,
    pub detail: String,
    pub gpu: String,
    pub cpu: String,
}

fn temp(v: f32) -> String { if v.is_finite() { format!("{v:.0}°C") } else { "—".into() } }
fn pct(v: f32) -> String { if v.is_finite() { format!("{v:.0}%") } else { "—".into() } }
/// O consumo da placa (NVML), com espaço antes; nada quando o driver não informa.
fn watts(v: f32) -> String { if v.is_finite() && v > 0.0 { format!(" {v:.0} W") } else { String::new() } }

/// Escolhe o processo do jogo: o da janela em primeiro plano, senão o processo
/// da sessão que mais apresenta. A própria Vitrine nunca conta.
pub fn readout(s: &shared::Snapshot, foreground_pid: u32, session_pids: &[u32]) -> Readout {
    let own = std::process::id();
    let game = s.fps_of(foreground_pid).filter(|_| foreground_pid != own).or_else(|| {
        session_pids.iter().filter(|p| **p != own).filter_map(|p| s.fps_of(*p)).max_by(|a, b| a.fps.total_cmp(&b.fps))
    });
    let (fps, fps_value, detail) = match game {
        Some(g) => (format!("{:.0}", g.fps), g.fps,
            format!("1% {} · {}", if g.low1.is_finite() { format!("{:.0}", g.low1) } else { "—".into() },
                if g.frame_ms.is_finite() { format!("{:.1} ms", g.frame_ms).replace('.', ",") } else { "—".into() })),
        None if s.flags & shared::FLAG_ETW == 0 => ("—".into(), f32::NAN, "FPS indisponível".into()),
        None => ("—".into(), f32::NAN, "sem quadros".into()),
    };
    Readout {
        fps, fps_value, detail,
        gpu: format!("GPU {} {}{}", temp(s.gpu_temp), pct(s.gpu_usage), watts(s.gpu_power_w)),
        cpu: format!("CPU {} {}", temp(s.cpu_temp), pct(s.cpu_usage)),
    }
}

/* ============================== mostrador ============================== */

use crate::layout::{Fonts, Quad, QuadList};
use crate::text::Atlas;
use crate::theme::{alpha, rgb};
use windows::Win32::Graphics::{Direct3D::*, Direct3D12::*, DirectComposition::*, Dxgi::{Common::*, *}};
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn hud_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

const QUADS: usize = 512;

/// A plaquinha no canto do jogo. Desenha só quando o texto muda (2 vezes por segundo, no máximo).
/// É uma `Camada` (janela em camadas): a swap chain de composição derrubava a placa
/// neste Windows assim que a Vitrine já tinha apresentado um quadro (ver `camada.rs`).
pub struct Hud {
    camada: crate::camada::Camada,
    scale: f32, shown: Option<Readout>, raised: Instant,
}

impl Hud {
    pub unsafe fn new(device: &ID3D12Device, queue: &ID3D12CommandQueue, pipeline: &ID3D12PipelineState,
        root: &ID3D12RootSignature, heap: &ID3D12DescriptorHeap, scale: f32) -> windows::core::Result<Self> {
        // 320 e não 250: a GPU ganhou o consumo em watts e precisa de mais espaço.
        let width = (HUD_W * scale).round() as u32;
        let height = (64.0 * scale).round() as u32;
        let camada = crate::camada::Camada::new(device, queue, pipeline, root, heap,
            windows::core::w!("Vitrine.EasyFPS"), windows::core::w!("EasyFPS"), width, height, QUADS)?;
        Ok(Self { camada, scale, shown: None, raised: Instant::now() })
    }

    /// `readout` `None` esconde. Só redesenha quando o texto muda.
    pub unsafe fn tick(&mut self, atlas: &Atlas, fonts: &Fonts, readout: Option<&Readout>) -> windows::core::Result<()> {
        let Some(readout) = readout else {
            self.camada.esconder();
            self.shown = None;
            return Ok(());
        };
        // Um jogo que também é "sempre por cima" pode passar à frente: redesenhar e
        // reafirmar de vez em quando, sem roubar foco.
        if self.shown.as_ref() != Some(readout) || !self.camada.visivel || self.raised.elapsed() > Duration::from_secs(2) {
            let mut quads = vec![Quad::default(); QUADS];
            let mut list = QuadList::new(&mut quads);
            draw(&mut list, atlas, fonts, readout, self.scale);
            let n = list.len();
            let (x, y) = self.camada.canto(false, (16.0 * self.scale) as i32);
            self.camada.mostrar(&quads[..n], x, y)?;
            self.camada.reafirmar();
            self.shown = Some(readout.clone());
            self.raised = Instant::now();
        }
        Ok(())
    }
}

/// Verde a partir de 60, amarelo de 30 a 60, vermelho abaixo.
pub fn fps_color(fps: f32) -> crate::theme::Color {
    if !fps.is_finite() { rgb(0xd0d1d7) } else if fps >= 60.0 { rgb(0x5ee38a) } else if fps >= 30.0 { rgb(0xf2c94c) } else { rgb(0xff6b6b) }
}

/// A largura do mostrador sobre o jogo (a cápsula precisa de respiro nas pontas).
const HUD_W: f32 = 344.0;

/* O MOSTRADOR EM VIDRO LÍQUIDO, como o da Apple: uma cápsula de vidro escuro, o aro
 * de luz forte em cima que some embaixo, um segundo reflexo fino por dentro (a borda
 * dupla do Liquid Glass) e a cor do FPS acesa por trás do número, como luz passando
 * pelo vidro. Sem desfoque de verdade: a janela fica por cima do jogo e não enxerga a
 * imagem dele; o corpo é escuro o bastante para ler sobre qualquer cena. */
pub fn draw(list: &mut QuadList, atlas: &Atlas, fonts: &Fonts, r: &Readout, scale: f32) {
    let s = |v: f32| v * scale;
    let (w, h) = (s(HUD_W), s(64.0));
    let raio = h * 0.5;
    let cor = fps_color(r.fps_value);
    // O corpo: vidro escuro, aro claro.
    list.glass(0.0, 0.0, w, h, alpha(rgb(0x0b0c10), 0.58), alpha(rgb(0xffffff), 0.55), s(1.4), raio);
    // A cor do FPS por trás do número.
    list.glow(s(46.0), h * 0.5, s(70.0), h * 0.9, alpha(cor, 0.22));
    // O segundo reflexo, por dentro da borda.
    list.glass(s(3.0), s(3.0), w - s(6.0), h - s(6.0), alpha(rgb(0xffffff), 0.0), alpha(rgb(0xffffff), 0.22), s(1.0), raio - s(3.0));
    let big = atlas.font(fonts.chip_bold);
    let bold = atlas.font(fonts.notification_bold);
    let body = atlas.font(fonts.notification);
    let big_scale = s(24.0) / big.px as f32;
    let bold_scale = s(11.0) / bold.px as f32;
    let body_scale = s(13.0) / body.px as f32;
    let esquerda = s(24.0);
    list.text_scaled(big, esquerda, s(5.0), &r.fps, cor, big_scale);
    let fps_w = big.measure(&r.fps) * big_scale;
    list.text_scaled(bold, esquerda + s(4.0) + fps_w, s(15.0), "FPS", alpha(rgb(0xffffff), 0.62), bold_scale);
    list.text_scaled(body, s(118.0), s(11.0), &r.detail, rgb(0xd6d7de), body_scale);
    list.text_scaled(body, esquerda, s(38.0), &r.gpu, rgb(0xf4f5fa), body_scale);
    list.text_scaled(body, s(206.0), s(38.0), &r.cpu, rgb(0xf4f5fa), body_scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap() -> shared::Snapshot {
        let mut s = shared::Snapshot::default();
        s.flags = shared::FLAG_ETW | shared::FLAG_GPU | shared::FLAG_CPU_TEMP;
        s.gpu_temp = 62.0; s.gpu_usage = 87.0; s.cpu_temp = 71.4; s.cpu_usage = 34.0;
        s.proc_count = 2;
        s.procs[0] = shared::ProcFps { pid: 100, fps: 144.2, low1: 121.0, frame_ms: 6.93 };
        s.procs[1] = shared::ProcFps { pid: 200, fps: 30.0, low1: f32::NAN, frame_ms: 33.3 };
        s
    }

    #[test]
    fn primeiro_plano_vence() {
        let r = readout(&snap(), 200, &[100]);
        assert_eq!(r.fps, "30");
        assert_eq!(r.detail, "1% — · 33,3 ms");
    }

    #[test]
    fn sessao_quando_o_primeiro_plano_nao_apresenta() {
        let r = readout(&snap(), 999, &[100, 200]);
        assert_eq!(r.fps, "144");
        assert_eq!(r.detail, "1% 121 · 6,9 ms");
        assert_eq!(r.gpu, "GPU 62°C 87%", "sem consumo informado, sem watts");
        assert_eq!(r.cpu, "CPU 71°C 34%");
        let mut com_energia = snap();
        com_energia.gpu_power_w = 412.4;
        assert_eq!(readout(&com_energia, 999, &[100]).gpu, "GPU 62°C 87% 412 W");
    }

    #[test]
    fn sem_sensor_mostra_traco() {
        let mut s = shared::Snapshot::default();
        s.flags = 0;
        let r = readout(&s, 1, &[]);
        assert_eq!(r.fps, "—");
        assert_eq!(r.detail, "FPS indisponível");
        assert_eq!(r.cpu, "CPU — —");
    }
}

#[cfg(test)]
mod integration {
    use super::*;

    /// Com `vitrine_sensor.exe` rodando (sem argumento), lê pelo caminho real da
    /// Vitrine e depois pede para ele parar. `cargo test -- --ignored ajudante_de_verdade`.
    #[test]
    #[ignore]
    fn ajudante_de_verdade() {
        let mut easy = EasyFps { enabled: true, fans: false, status: Status::Starting, work: None, view: None, started: Instant::now(), last: None };
        let deadline = Instant::now() + Duration::from_secs(5);
        while easy.snapshot().is_none() && Instant::now() < deadline {
            easy.poll();
            std::thread::sleep(Duration::from_millis(100));
        }
        let s = *easy.snapshot().expect("o ajudante não publicou");
        assert_eq!(easy.status, Status::On);
        println!("flags={} gpu={}°C {}% cpu={}% processos={}", s.flags, s.gpu_temp, s.gpu_usage, s.cpu_usage, s.proc_count);
        assert!(s.flags & shared::FLAG_ETW != 0, "ETW deveria estar ligado");
        assert!(s.gpu_temp.is_finite(), "NVML deveria responder nesta máquina");
        easy.stop();
        assert_eq!(easy.status, Status::Off);
    }
}
