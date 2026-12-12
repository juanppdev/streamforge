//! Lightweight native status window. No GPU context or installer control.
use super::Stage;
use std::{ffi::c_void, ptr::null_mut, sync::mpsc, thread, time::Duration};
type Handle = *mut c_void;
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    lprivate: u32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn ShowWindow(hwnd: Handle, command: i32) -> i32;
    fn SetWindowTextW(hwnd: Handle, text: *const u16) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn SendMessageW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetStockObject(index: i32) -> Handle;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(super) struct Ui {
    tx: mpsc::Sender<Stage>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Ui {
    pub(super) fn start(version: String) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("updater-ui".into())
            .spawn(move || window(rx, &version))?;
        Ok(Self {
            tx,
            thread: Some(thread),
        })
    }
    pub(super) fn stage(&self, stage: Stage) {
        let _ = self.tx.send(stage);
    }
    pub(super) fn finish(mut self) {
        drop(self.tx);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
fn window(rx: mpsc::Receiver<Stage>, version: &str) {
    let class = wide("STATIC");
    // Caption without a system menu: closing this status window cannot cancel installation.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            wide("StreamForge Updater").as_ptr(),
            0x00C00000,
            i32::MIN,
            i32::MIN,
            510,
            300,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    if hwnd.is_null() {
        super::log_event("Native updater window creation failed");
        return;
    }
    let label = |text: &str, y, height| unsafe {
        let child = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(text).as_ptr(),
            0x50000000,
            24,
            y,
            450,
            height,
            hwnd,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if !child.is_null() {
            SendMessageW(child, 0x0030, GetStockObject(17) as usize, 1);
        }
        child
    };
    let _heading = label("StreamForge | Software update", 18, 28);
    let _versions = label(
        &format!("{}  ->  {}", env!("CARGO_PKG_VERSION"), version),
        54,
        28,
    );
    let status = label("Preparing update...", 100, 40);
    let _note = label(
        "Please keep your computer on.\r\nInstallation progress is reported by actual stages.",
        170,
        65,
    );
    if status.is_null() {
        unsafe {
            DestroyWindow(hwnd);
        }
        super::log_event("Native updater status creation failed");
        return;
    }
    unsafe {
        ShowWindow(hwnd, 4);
    }
    let mut done = false;
    while !done {
        loop {
            match rx.try_recv() {
                Ok(stage) => unsafe {
                    SetWindowTextW(status, wide(stage_text(stage)).as_ptr());
                },
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        let mut msg: Msg = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, 1) } != 0 {
            if msg.message == 0x0012 {
                done = true;
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if !done {
            thread::sleep(Duration::from_millis(50));
        }
    }
    unsafe {
        DestroyWindow(hwnd);
    }
}
fn stage_text(stage: Stage) -> &'static str {
    match stage {
        Stage::Preparing => "Preparing and verifying update files...",
        Stage::WaitingForAuthorization => "Waiting for StreamForge to close...",
        Stage::BackingUp => "1 / 5 - Backing up the previous installation...",
        Stage::Installing => "2 / 5 - Installing update. Please wait...",
        Stage::Verifying => "3 / 5 - Verifying installed version...",
        Stage::Archiving => "4 / 5 - Archiving signed recovery media...",
        Stage::Restarting => "5 / 5 - Requesting StreamForge restart...",
        Stage::Recovering => "Update failed. Attempting recovery...",
        Stage::Completed => "Update completed. Restart requested.",
        Stage::Failed => "Update did not complete. See error details.",
    }
}
