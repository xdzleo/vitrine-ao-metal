//! Core Audio runs on one MTA worker. Callbacks only set an atomic flag and
//! signal an event; no COM calls, locks or allocations inside callbacks.
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc, Arc, Mutex,
};
use windows::{
    core::*,
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::*,
        Media::Audio::{Endpoints::*, *},
        System::{Com::*, Threading::*},
        UI::{Shell::PropertiesSystem::PROPERTYKEY, WindowsAndMessaging::*},
    },
};
const DEVICE: u32 = 1;
const VOLUME: u32 = 2;
const STOP: u32 = 4;
pub const WM_AUDIO: u32 = WM_APP + 30;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub device: String,
    pub percent: u8,
    pub muted: bool,
    pub available: bool,
    pub message: String,
}
#[derive(Clone, Copy)]
pub enum Command {
    Refresh,
    Adjust(i8),
    Mute,
}
struct Signal {
    event: HANDLE,
    flags: AtomicU32,
}
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Signal {
    fn set(&self, flag: u32) {
        self.flags.fetch_or(flag, Ordering::Release);
        unsafe {
            let _ = SetEvent(self.event);
        }
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}
#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Notify(Arc<Signal>);
impl IAudioEndpointVolumeCallback_Impl for Notify_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.0.set(VOLUME);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Notify_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.0.set(DEVICE);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.0.set(DEVICE);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.0.set(DEVICE);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            self.0.set(DEVICE);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        self.0.set(DEVICE);
        Ok(())
    }
}
struct Client {
    enumerator: IMMDeviceEnumerator,
    notify: IMMNotificationClient,
    volume_notify: IAudioEndpointVolumeCallback,
    volume: Option<IAudioEndpointVolume>,
    name: String,
}
impl Client {
    unsafe fn new(signal: Arc<Signal>) -> Result<Self> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let notify: IMMNotificationClient = Notify(signal).into();
        let volume_notify = notify.cast()?;
        enumerator.RegisterEndpointNotificationCallback(&notify)?;
        Ok(Self {
            enumerator,
            notify,
            volume_notify,
            volume: None,
            name: String::new(),
        })
    }
    unsafe fn bind(&mut self) -> Result<()> {
        if let Some(volume) = self.volume.take() {
            let _ = volume.UnregisterControlChangeNotify(&self.volume_notify);
        }
        self.name.clear();
        let device = self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        self.name = device
            .OpenPropertyStore(STGM_READ)
            .and_then(|p| p.GetValue(&PKEY_Device_FriendlyName))
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "Saída de áudio".into());
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        volume.RegisterControlChangeNotify(&self.volume_notify)?;
        self.volume = Some(volume);
        Ok(())
    }
    unsafe fn read(&self) -> Result<Snapshot> {
        let Some(volume) = &self.volume else {
            return Ok(Snapshot {
                message: "Nenhuma saída de áudio conectada".into(),
                ..Default::default()
            });
        };
        let scalar = volume.GetMasterVolumeLevelScalar()?;
        Ok(Snapshot {
            device: self.name.clone(),
            percent: ((scalar.clamp(0., 1.) * 100.).round()) as u8,
            muted: volume.GetMute()?.as_bool(),
            available: true,
            message: String::new(),
        })
    }
    unsafe fn apply(&self, command: Command) -> Result<()> {
        let Some(volume) = &self.volume else {
            return Ok(());
        };
        match command {
            Command::Refresh => {}
            Command::Adjust(delta) => {
                let current = volume.GetMasterVolumeLevelScalar()?;
                volume.SetMasterVolumeLevelScalar(
                    (current + delta as f32 / 100.).clamp(0., 1.),
                    std::ptr::null(),
                )?;
            }
            Command::Mute => volume.SetMute(!volume.GetMute()?.as_bool(), std::ptr::null())?,
        }
        Ok(())
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            if let Some(volume) = self.volume.take() {
                let _ = volume.UnregisterControlChangeNotify(&self.volume_notify);
            }
            let _ = self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.notify);
        }
    }
}
struct Latest {
    ready: AtomicBool,
    value: Mutex<Option<Snapshot>>,
}
pub struct Service {
    signal: Arc<Signal>,
    tx: mpsc::SyncSender<Command>,
    latest: Arc<Latest>,
}
impl Service {
    pub fn start(window: HWND, fixture: bool) -> Result<Self> {
        let signal = Arc::new(Signal {
            event: unsafe { CreateEventW(None, false, false, None)? },
            flags: AtomicU32::new(DEVICE),
        });
        let (tx, rx) = mpsc::sync_channel(32);
        let latest = Arc::new(Latest {
            ready: AtomicBool::new(false),
            value: Mutex::new(None),
        });
        let worker = signal.clone();
        let result = latest.clone();
        let hwnd = window.0 as usize;
        std::thread::Builder::new()
            .name("console-audio".into())
            .spawn(move || unsafe {
                let initialized = !fixture && CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let mut client = if initialized {
                    Client::new(worker.clone()).ok()
                } else {
                    None
                };
                let mut fake = Snapshot {
                    device: "TV · áudio de teste".into(),
                    percent: 42,
                    available: true,
                    ..Default::default()
                };
                let mut previous = None;
                loop {
                    let flags = worker.flags.swap(0, Ordering::AcqRel);
                    if flags & STOP != 0 {
                        break;
                    }
                    let mut error = None;
                    if flags & DEVICE != 0 {
                        if let Some(client) = client.as_mut() {
                            if client.bind().is_err() {
                                error = Some("Nenhuma saída de áudio disponível".into());
                            }
                        }
                    }
                    while let Ok(command) = rx.try_recv() {
                        if fixture {
                            match command {
                                Command::Adjust(d) => {
                                    fake.percent =
                                        (fake.percent as i16 + d as i16).clamp(0, 100) as u8
                                }
                                Command::Mute => fake.muted = !fake.muted,
                                Command::Refresh => {}
                            }
                        } else if let Some(client) = &client {
                            if let Err(e) = client.apply(command) {
                                error = Some(format!(
                                    "Não foi possível ajustar o áudio ({})",
                                    e.code()
                                ));
                            }
                        }
                    }
                    let mut snapshot = if fixture {
                        fake.clone()
                    } else {
                        client
                            .as_ref()
                            .and_then(|c| c.read().ok())
                            .unwrap_or_else(|| Snapshot {
                                message: "Saída de áudio indisponível".into(),
                                ..Default::default()
                            })
                    };
                    if let Some(error) = error {
                        snapshot.message = error;
                    }
                    if previous.as_ref() != Some(&snapshot) {
                        previous = Some(snapshot.clone());
                        *result.value.lock().unwrap_or_else(|p| p.into_inner()) = Some(snapshot);
                        result.ready.store(true, Ordering::Release);
                        if hwnd != 0 {
                            let _ =
                                PostMessageW(HWND(hwnd as *mut _), WM_AUDIO, WPARAM(0), LPARAM(0));
                        }
                    }
                    WaitForSingleObject(worker.event, INFINITE);
                }
                drop(client);
                if initialized {
                    CoUninitialize();
                }
            })
            .map_err(|_| Error::from_win32())?;
        Ok(Self { signal, tx, latest })
    }
    pub fn send(&self, command: Command) -> bool {
        if self.tx.try_send(command).is_err() {
            return false;
        }
        self.signal.set(if matches!(command, Command::Refresh) {
            DEVICE
        } else {
            VOLUME
        });
        true
    }
    pub fn take(&self) -> Option<Snapshot> {
        if !self.latest.ready.swap(false, Ordering::AcqRel) {
            return None;
        }
        self.latest
            .value
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        self.signal.set(STOP);
    }
}

/// Exercise the real endpoint setters without changing the user's volume/mute.
pub fn check_native() -> Result<Snapshot> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = (|| {
            let signal = Arc::new(Signal {
                event: CreateEventW(None, false, false, None)?,
                flags: AtomicU32::new(0),
            });
            let mut client = Client::new(signal)?;
            client.bind()?;
            let before = client.read()?;
            client.apply(Command::Adjust(0))?;
            if let Some(volume) = &client.volume {
                volume.SetMute(volume.GetMute()?, std::ptr::null())?;
            }
            let after = client.read()?;
            if before != after {
                return Err(Error::new(
                    HRESULT(0x80004005u32 as i32),
                    "A saída mudou durante a verificação",
                ));
            }
            Ok(after)
        })();
        CoUninitialize();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn next(audio: &Service) -> Snapshot {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            if let Some(snapshot) = audio.take() {
                return snapshot;
            }
            assert!(std::time::Instant::now() < end);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    fn commands_are_ordered_clamped_and_can_return_to_unmuted() {
        let audio = Service::start(HWND::default(), true).unwrap();
        assert_eq!(next(&audio).percent, 42);
        assert!(audio.send(Command::Adjust(100)));
        assert_eq!(next(&audio).percent, 100);
        assert!(audio.send(Command::Adjust(-100)));
        assert_eq!(next(&audio).percent, 0);
        assert!(audio.send(Command::Mute));
        assert!(next(&audio).muted);
        assert!(audio.send(Command::Mute));
        assert!(!next(&audio).muted);
        assert!(audio.take().is_none());
    }
}
