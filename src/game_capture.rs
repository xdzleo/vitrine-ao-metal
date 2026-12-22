//! Graphics Capture/encoding lives in a child process and wakes no idle worker.
use crate::bridge_model::Target;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Screenshot,
    Record,
}
pub enum Command {
    Start(Target, Kind),
    Stop,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub recording: bool,
    pub busy: bool,
    pub message: String,
}
pub struct Service {
    tx: Option<mpsc::SyncSender<Command>>,
    rx: mpsc::Receiver<Snapshot>,
    shutdown: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
struct Recording {
    child: Process,
    target: Target,
    path: PathBuf,
    started: Instant,
    audio: Option<crate::capture_audio::Stream>,
}
pub const WM_UPDATE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 36;
fn current(target: &Target) -> bool {
    unsafe { crate::bridge_win::check(target).is_ok() }
}
fn binary() -> Result<PathBuf, String> {
    let path = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("media")
        .join("ffmpeg.exe");
    if path.is_file() {
        Ok(path)
    } else {
        Err("O componente de captura não está instalado. Repare o Tungsten pelo Setup.".into())
    }
}
/// A pasta das capturas de imagem, exista ou não.
pub fn pasta_das_fotos() -> Option<PathBuf> { pasta(Kind::Screenshot).ok() }
fn pasta(kind: Kind) -> Result<PathBuf, String> {
    Ok(if let Some(test) = std::env::var_os("VITRINE_CAPTURE_TEST_DIR") {
        PathBuf::from(test)
    } else {
        use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
        let id = if matches!(kind, Kind::Screenshot) {
            FOLDERID_Pictures
        } else {
            FOLDERID_Videos
        };
        unsafe {
            let value =
                SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).map_err(|e| e.to_string())?;
            let path = value.to_string().map_err(|e| e.to_string());
            CoTaskMemFree(Some(value.0.cast()));
            PathBuf::from(path?).join("Vitrine")
        }
    })
}
fn path(kind: Kind) -> Result<PathBuf, String> {
    let root = pasta(kind)?;
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Ok(root.join(format!(
        "Tungsten-{time}.{}",
        if matches!(kind, Kind::Screenshot) {
            "png"
        } else {
            "mkv"
        }
    )))
}
fn start(
    target: &Target,
    kind: Kind,
    encoder: Encoder,
) -> Result<(Process, PathBuf, Option<crate::capture_pipe::Pipe>), String> {
    if !current(target) {
        return Err("A janela do jogo mudou ou está protegida.".into());
    }
    let path = path(kind)?;
    let mut command = std::process::Command::new(binary()?);
    let pipe = if matches!(kind, Kind::Record) {
        Some(crate::capture_pipe::Pipe::new()?)
    } else {
        None
    };
    if matches!(kind, Kind::Record) {
        command.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-copyts",
            "-probesize",
            "32",
            "-analyzeduration",
            "0",
            "-use_wallclock_as_timestamps",
            "1",
            "-f",
            "s16le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-i",
            &pipe.as_ref().unwrap().name,
        ]);
    }
    let filter = format!(
        "gfxcapture=hwnd={}:capture_cursor=0:max_framerate=60{}",
        target.hwnd,
        if matches!(kind, Kind::Screenshot) {
            ",hwdownload,format=bgra"
        } else {
            ",setpts='PTS+if(eq(N,0),st(0,RTCTIME/(TB*1000000)),ld(0))'"
        }
    );
    let filter =
        if matches!(kind, Kind::Record) && matches!(encoder, Encoder::Qsv | Encoder::Software) {
            format!("{filter},hwdownload,format=bgra,format=nv12")
        } else {
            filter
        };
    command.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-n",
        "-filter_complex",
        &filter,
    ]);
    if matches!(kind, Kind::Screenshot) {
        command.args(["-frames:v", "1", "-update", "1"]);
    } else {
        command.args(encoder.args());
        command.args([
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-af",
            "asetpts='N/SR/TB+if(eq(N,0),st(0,RTCTIME/(TB*1000000)),ld(0))'",
            "-fps_mode:v",
            "vfr",
            "-shortest",
            "-avoid_negative_ts",
            "make_zero",
            "-f",
            "matroska",
        ]);
    }
    let log =
        std::fs::File::create(path.with_extension("capture.log")).map_err(|e| e.to_string())?;
    command
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(log);
    let child = Process::spawn(&mut command)?;
    Ok((child, path, pipe))
}
/// O log do ffmpeg ao lado da captura só fica se ele escreveu alguma coisa (um erro): vazio,
/// era um `Tungsten-….capture.log` a mais em Imagens\Vitrine a cada foto.
fn sem_log_vazio(captura: &std::path::Path) {
    let log = captura.with_extension("capture.log");
    if log.metadata().is_ok_and(|m| m.len() == 0) {
        let _ = std::fs::remove_file(log);
    }
}
fn stop(recording: &mut Recording) -> Result<(), String> {
    let feito = stop_inner(recording);
    sem_log_vazio(&recording.path);
    feito
}
fn stop_inner(recording: &mut Recording) -> Result<(), String> {
    if let Some(audio) = &recording.audio {
        audio.stop();
    }
    if let Some(mut pipe) = recording.child.stdin.take() {
        let _ = pipe.write_all(b"q\n");
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(status) = recording.child.try_wait().map_err(|e| e.to_string())? {
            if let Some(audio) = &mut recording.audio {
                audio.join()?;
            }
            eprintln!("capture encoder exit={status}");
            return if (status.success() || status.code() == Some(255))
                && recording.path.metadata().is_ok_and(|m| m.len() > 0)
            {
                Ok(())
            } else {
                Err("A gravação não pôde ser finalizada. Verifique o arquivo antes de apagar qualquer cópia.".into())
            };
        }
        if Instant::now() >= deadline {
            let _ = recording.child.kill();
            let _ = recording.child.wait();
            return Err("O codificador não respondeu. O arquivo parcial foi preservado.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
impl Service {
    pub fn start(window: windows::Win32::Foundation::HWND) -> Self {
        let hwnd = window.0 as usize;
        let (tx, commands) = mpsc::sync_channel(4);
        let (events, rx) = mpsc::channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let stop_flag = shutdown.clone();
        let worker = std::thread::spawn(move || {
            use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
            let publish = |snapshot: Snapshot| {
                let _ = events.send(snapshot);
                unsafe {
                    let _ = PostMessageW(HWND(hwnd as *mut _), WM_UPDATE, WPARAM(0), LPARAM(0));
                }
            };
            let mut recording: Option<Recording> = None;
            let mut encoder: Option<Encoder> = None;
            loop {
                if stop_flag.load(Ordering::Acquire) {
                    break;
                }
                let message = if recording.is_some() {
                    match commands.recv_timeout(Duration::from_millis(100)) {
                        Ok(c) => Some(c),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    }
                } else {
                    match commands.recv() {
                        Ok(c) => Some(c),
                        Err(_) => break,
                    }
                };
                match message {
                    Some(Command::Stop) => {
                        if let Some(mut r) = recording.take() {
                            let result = stop(&mut r);
                            publish(Snapshot {
                                message: result
                                    .map(|_| format!("Vídeo salvo: {}", r.path.display()))
                                    .unwrap_or_else(|e| e),
                                ..Default::default()
                            });
                        }
                    }
                    Some(Command::Start(target, Kind::Screenshot)) => {
                        publish(Snapshot {
                            busy: true,
                            recording: recording.is_some(),
                            message: "Capturando o jogo…".into(),
                        });
                        let mut capturada = None;
                        let result = (|| {
                            let (mut child, path, _) =
                                start(&target, Kind::Screenshot, Encoder::Nvenc)?;
                            capturada = Some(path.clone());
                            let deadline = Instant::now() + Duration::from_secs(8);
                            loop {
                                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                                    if status.success()
                                        && current(&target)
                                        && path.metadata().is_ok_and(|m| m.len() > 0)
                                    {
                                        return Ok(format!("Captura salva: {}", path.display()));
                                    }
                                    return Err("Não foi possível capturar esta janela. O jogo pode estar fechado ou protegido.".into());
                                }
                                if Instant::now() > deadline
                                    || !current(&target)
                                    || stop_flag.load(Ordering::Acquire)
                                {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    return Err("O jogo não forneceu uma imagem a tempo. Retome o jogo e tente novamente.".into());
                                }
                                std::thread::sleep(Duration::from_millis(25));
                            }
                        })();
                        if let Some(p) = &capturada {
                            sem_log_vazio(p);
                        }
                        publish(Snapshot {
                            recording: recording.is_some(),
                            message: result.unwrap_or_else(|e: String| e),
                            ..Default::default()
                        });
                    }
                    Some(Command::Start(target, Kind::Record)) => {
                        if recording.is_none() {
                            publish(Snapshot {
                                busy: true,
                                message: "Preparando a gravação…".into(),
                                ..Default::default()
                            });
                            if encoder.is_none() {
                                encoder = Encoder::probe(&stop_flag).ok();
                            }
                            let Some(selected) = encoder else {
                                publish(Snapshot{message:"Nenhum codificador pôde ser iniciado. Confira a instalação e o driver da GPU.".into(),..Default::default()});
                                continue;
                            };
                            match start(&target, Kind::Record, selected) {
                                Ok((child, path, pipe)) => {
                                    let audio = pipe.map(|pipe| {
                                        crate::capture_audio::Stream::start(
                                            target.pid,
                                            child.id(),
                                            pipe,
                                        )
                                    });
                                    recording = Some(Recording {
                                        child,
                                        target,
                                        path,
                                        started: Instant::now(),
                                        audio,
                                    });
                                    publish(Snapshot {
                                        recording: true,
                                        message: format!(
                                            "Gravando jogo e áudio · até 60 FPS · {}",
                                            selected.label()
                                        ),
                                        ..Default::default()
                                    });
                                }
                                Err(e) => publish(Snapshot {
                                    message: e,
                                    ..Default::default()
                                }),
                            }
                        }
                    }
                    None => {}
                }
                if let Some(r) = recording.as_mut() {
                    if r.child.try_wait().ok().flatten().is_some() {
                        let mut r = recording.take().unwrap();
                        let audio_error = r.audio.as_mut().and_then(|a| a.join().err());
                        sem_log_vazio(&r.path);
                        publish(Snapshot{message:audio_error.unwrap_or("O codificador encerrou. Confira o suporte da GPU e o espaço no destino.".into()),..Default::default()});
                    } else if !current(&r.target)
                        || r.started.elapsed() > Duration::from_secs(4 * 60 * 60)
                    {
                        let mut r = recording.take().unwrap();
                        let message = stop(&mut r)
                            .map(|_| format!("Vídeo salvo: {}", r.path.display()))
                            .unwrap_or_else(|e| e);
                        publish(Snapshot {
                            message,
                            ..Default::default()
                        });
                    }
                }
            }
            if let Some(mut r) = recording {
                let _ = stop(&mut r);
            }
        });
        Self {
            tx: Some(tx),
            rx,
            shutdown,
            worker: Some(worker),
        }
    }
    pub fn send(&self, c: Command) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.try_send(c).is_ok())
    }
    pub fn poll(&self) -> Option<Snapshot> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Only the encoder belongs to this job. Games/launchers are never assigned here.
// Spawn suspended so even startup errors cannot leave an orphan encoder running.
struct Process {
    child: Child,
    job: windows::Win32::Foundation::HANDLE,
}
impl std::ops::Deref for Process {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.child
    }
}
impl std::ops::DerefMut for Process {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.job);
        }
    }
}
impl Process {
    fn spawn(command: &mut std::process::Command) -> Result<Self, String> {
        unsafe {
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::{
                Foundation::*,
                System::{Diagnostics::ToolHelp::*, JobObjects::*, Threading::*},
            };
            let job = CreateJobObjectW(None, None).map_err(|e| e.to_string())?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if let Err(e) = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                std::mem::size_of_val(&limits) as u32,
            ) {
                let _ = CloseHandle(job);
                return Err(e.to_string());
            }
            let child = match command
                .creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0)
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = CloseHandle(job);
                    return Err(e.to_string());
                }
            };
            let mut owned = Self { child, job };
            let setup = (|| -> windows::core::Result<()> {
                AssignProcessToJobObject(job, HANDLE(owned.child.as_raw_handle()))?;
                let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
                let mut t = THREADENTRY32 {
                    dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
                    ..Default::default()
                };
                let mut more = Thread32First(snapshot, &mut t).is_ok();
                let mut resumed = false;
                while more {
                    if t.th32OwnerProcessID == owned.child.id() {
                        if let Ok(thread) = OpenThread(THREAD_SUSPEND_RESUME, false, t.th32ThreadID)
                        {
                            resumed = ResumeThread(thread) != u32::MAX;
                            let _ = CloseHandle(thread);
                        }
                        break;
                    }
                    more = Thread32Next(snapshot, &mut t).is_ok();
                }
                let _ = CloseHandle(snapshot);
                if !resumed {
                    return Err(windows::core::Error::from_win32());
                }
                Ok(())
            })();
            if let Err(e) = setup {
                let _ = owned.kill();
                let _ = owned.wait();
                return Err(format!("Não foi possível isolar o gravador: {e}"));
            }
            Ok(owned)
        }
    }
}

#[derive(Clone, Copy)]
enum Encoder {
    Nvenc,
    Amf,
    Qsv,
    Software,
}
impl Encoder {
    fn label(self) -> &'static str {
        match self {
            Self::Software => "CPU",
            _ => "GPU",
        }
    }
    fn args(self) -> &'static [&'static str] {
        match self {
            // No future-frame queue: the combined audio/video scheduler can otherwise
            // stall before the first encoded frame. Covered by the capture smoke test.
            Self::Nvenc => &[
                "-c:v",
                "h264_nvenc",
                "-preset",
                "p4",
                "-tune",
                "ll",
                "-bf",
                "0",
                "-rc-lookahead",
                "0",
                "-delay",
                "0",
                "-cq",
                "23",
            ],
            Self::Amf => &[
                "-c:v",
                "h264_amf",
                "-usage",
                "lowlatency",
                "-bf",
                "0",
                "-b:v",
                "16M",
            ],
            Self::Qsv => &[
                "-c:v",
                "h264_qsv",
                "-bf",
                "0",
                "-look_ahead",
                "0",
                "-b:v",
                "16M",
            ],
            Self::Software => &["-c:v", "libopenh264", "-b:v", "16M"],
        }
    }
    fn probe(shutdown: &AtomicBool) -> Result<Self, String> {
        for encoder in [Self::Nvenc, Self::Amf, Self::Qsv, Self::Software] {
            if shutdown.load(Ordering::Acquire) {
                break;
            }
            let mut command = std::process::Command::new(binary()?);
            command
                .args([
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=black:s=256x256:r=1,format=nv12",
                    "-frames:v",
                    "1",
                ])
                .args(encoder.args())
                .args(["-f", "null", "NUL"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let Ok(mut child) = Process::spawn(&mut command) else {
                continue;
            };
            let start = Instant::now();
            loop {
                if let Ok(Some(code)) = child.try_wait() {
                    if code.success() {
                        return Ok(encoder);
                    }
                    break;
                }
                if start.elapsed() > Duration::from_secs(4) || shutdown.load(Ordering::Acquire) {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Err("Nenhum codificador disponível".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O log vazio do ffmpeg some; o que tem um erro escrito fica ao lado da captura.
    #[test]
    fn o_log_vazio_da_captura_nao_fica_na_pasta() {
        let dir = std::env::temp_dir().join(format!("vitrine-captura-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (foto, video) = (dir.join("Tungsten-1.png"), dir.join("Tungsten-2.mkv"));
        std::fs::write(dir.join("Tungsten-1.capture.log"), b"").unwrap();
        std::fs::write(dir.join("Tungsten-2.capture.log"), b"[gfxcapture] erro").unwrap();
        sem_log_vazio(&foto);
        sem_log_vazio(&video);
        assert!(!dir.join("Tungsten-1.capture.log").exists());
        assert!(dir.join("Tungsten-2.capture.log").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
