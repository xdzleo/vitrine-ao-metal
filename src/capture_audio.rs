//! Audio runs only during an explicit recording. The pipe applies bounded backpressure.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
};
unsafe extern "C" {
    fn vitrine_audio_open(pid: u32, output: *mut *mut std::ffi::c_void) -> i32;
    fn vitrine_audio_read(
        audio: *mut std::ffi::c_void,
        out: *mut u8,
        capacity: u32,
        bytes: *mut u32,
    ) -> i32;
    fn vitrine_audio_close(audio: *mut std::ffi::c_void);
}
struct Audio(*mut std::ffi::c_void);
impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            vitrine_audio_close(self.0);
        }
    }
}
pub struct Stream {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<(), String>>>,
}
impl Stream {
    pub fn start(pid: u32, encoder: u32, pipe: crate::capture_pipe::Pipe) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = std::thread::spawn(move || {
            pipe.connect(encoder, &done)?;
            let mut pointer = std::ptr::null_mut();
            let hr = unsafe { vitrine_audio_open(pid, &mut pointer) };
            if hr < 0 {
                return Err(format!(
                    "O Windows não disponibilizou o áudio deste jogo (0x{:08x}).",
                    hr as u32
                ));
            }
            let audio = Audio(pointer);
            let mut buffer = [0u8; 65536];
            while !done.load(Ordering::Acquire) {
                let mut len = 0;
                let hr = unsafe {
                    vitrine_audio_read(audio.0, buffer.as_mut_ptr(), buffer.len() as u32, &mut len)
                };
                if hr < 0 {
                    return Err(format!(
                        "A captura de áudio foi interrompida (0x{:08x}).",
                        hr as u32
                    ));
                }
                if len > 0 {
                    if let Err(e) = pipe.write(&buffer[..len as usize], &done) {
                        if done.load(Ordering::Acquire) {
                            break;
                        }
                        return Err(e);
                    }
                }
            }
            Ok(())
        });
        Self {
            stop,
            worker: Some(worker),
        }
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
    pub fn finished(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }
    pub fn join(&mut self) -> Result<(), String> {
        self.stop();
        self.worker.take().map_or(Ok(()), |w| {
            w.join()
                .unwrap_or_else(|_| Err("A captura de áudio encerrou inesperadamente.".into()))
        })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.join();
    }
}
