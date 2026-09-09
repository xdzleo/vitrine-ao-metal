//! Private byte pipe; all pending overlapped operations are cancelled and joined
//! before their stack buffers or events are released.
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*, IO::*},
    },
};
pub struct Pipe {
    handle: HANDLE,
    event: HANDLE,
    pub name: String,
}
unsafe impl Send for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
            let _ = CloseHandle(self.event);
        }
    }
}
impl Pipe {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let name = format!(r"\\.\pipe\Vitrine.Capture.{}.{nonce}", std::process::id());
            let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            let handle = CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_OUTBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                65536,
                0,
                0,
                None,
            );
            if handle == INVALID_HANDLE_VALUE {
                return Err(windows::core::Error::from_win32().to_string());
            }
            let event = match CreateEventW(None, true, false, None) {
                Ok(e) => e,
                Err(e) => {
                    let _ = CloseHandle(handle);
                    return Err(e.to_string());
                }
            };
            Ok(Self {
                handle,
                event,
                name,
            })
        }
    }
    unsafe fn finish(
        &self,
        op: &mut OVERLAPPED,
        done: &AtomicBool,
        timeout: std::time::Duration,
    ) -> Result<u32, String> {
        let start = std::time::Instant::now();
        let mut bytes = 0;
        loop {
            if WaitForSingleObject(self.event, 50) == WAIT_OBJECT_0 {
                return GetOverlappedResult(self.handle, op, &mut bytes, false)
                    .map(|_| bytes)
                    .map_err(|e| e.to_string());
            }
            if done.load(Ordering::Acquire) || start.elapsed() > timeout {
                let _ = CancelIoEx(self.handle, Some(op));
                // Observe completion even on cancellation: op and the buffer stay alive.
                let _ = GetOverlappedResult(self.handle, op, &mut bytes, true);
                return Err("Captura cancelada ou codificador sem resposta.".into());
            }
        }
    }
    pub fn connect(&self, pid: u32, done: &AtomicBool) -> Result<(), String> {
        unsafe {
            let _ = ResetEvent(self.event);
            let mut op = OVERLAPPED {
                hEvent: self.event,
                ..Default::default()
            };
            if let Err(e) = ConnectNamedPipe(self.handle, Some(&mut op)) {
                if e.code() == windows::core::HRESULT::from_win32(ERROR_IO_PENDING.0) {
                    self.finish(&mut op, done, std::time::Duration::from_secs(5))?;
                } else if e.code() != windows::core::HRESULT::from_win32(ERROR_PIPE_CONNECTED.0) {
                    return Err(e.to_string());
                }
            }
            let mut connected = 0;
            GetNamedPipeClientProcessId(self.handle, &mut connected).map_err(|e| e.to_string())?;
            if connected != pid {
                return Err("Cliente de áudio inesperado.".into());
            }
            Ok(())
        }
    }
    pub fn write(&self, data: &[u8], done: &AtomicBool) -> Result<(), String> {
        unsafe {
            let mut offset = 0;
            while offset < data.len() {
                let _ = ResetEvent(self.event);
                let mut op = OVERLAPPED {
                    hEvent: self.event,
                    ..Default::default()
                };
                let mut bytes = 0;
                match WriteFile(
                    self.handle,
                    Some(&data[offset..]),
                    Some(&mut bytes),
                    Some(&mut op),
                ) {
                    Ok(()) => {}
                    Err(e)
                        if e.code() == windows::core::HRESULT::from_win32(ERROR_IO_PENDING.0) =>
                    {
                        bytes = self.finish(&mut op, done, std::time::Duration::from_secs(3))?
                    }
                    Err(e) => return Err(e.to_string()),
                }
                if bytes == 0 {
                    return Err("O codificador encerrou a entrada de áudio.".into());
                }
                offset += bytes as usize;
            }
            Ok(())
        }
    }
}
