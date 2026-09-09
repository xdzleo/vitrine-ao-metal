//! One-shot process completion, without polling or per-frame process scans.
use std::{ffi::c_void, sync::mpsc};
use windows::Win32::{Foundation::*, System::Threading::*};

pub struct Watch {
    wait: HANDLE,
    context: Box<mpsc::Sender<(u64, crate::game_session::Command)>>,
}
impl Watch {
    pub fn new(
        process: HANDLE,
        tx: mpsc::Sender<(u64, crate::game_session::Command)>,
    ) -> Option<Self> {
        let context = Box::new(tx);
        let mut wait = HANDLE::default();
        unsafe {
            RegisterWaitForSingleObject(
                &mut wait,
                process,
                Some(completed),
                Some((&*context as *const mpsc::Sender<_>).cast()),
                INFINITE,
                WT_EXECUTEONLYONCE,
            )
            .ok()?;
        }
        Some(Self { wait, context })
    }
}
unsafe extern "system" fn completed(context: *mut c_void, _: BOOLEAN) {
    let tx = &*context.cast::<mpsc::Sender<(u64, crate::game_session::Command)>>();
    let _ = tx.send((0, crate::game_session::Command::ProcessExited));
}
impl Drop for Watch {
    fn drop(&mut self) {
        // The callback never waits on the actor. Join it before releasing its
        // boxed sender or closing the process handle in Process::drop.
        unsafe {
            let _ = UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE);
        }
        let _ = &self.context;
    }
}
