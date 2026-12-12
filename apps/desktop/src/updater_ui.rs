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
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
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
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: Rect,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    fn CallWindowProcW(proc: isize, hwnd: Handle, msg: u32, wp: usize, lp: isize) -> isize;
    fn BeginPaint(hwnd: Handle, paint: *mut Paint) -> Handle;
    fn EndPaint(hwnd: Handle, paint: *const Paint) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
    fn InvalidateRect(hwnd: Handle, rect: *const Rect, erase: i32) -> i32;
    fn SetThreadDpiAwarenessContext(context: Handle) -> Handle;
    fn GetDpiForSystem() -> u32;
    fn GetDpiForWindow(hwnd: Handle) -> u32;
    fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, flags: u32)
    -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        output: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
}
struct View {
    version: String,
    stage: Stage,
    tick: usize,
    original: isize,
}
thread_local! { static VIEW: std::cell::RefCell<Option<View>> = const { std::cell::RefCell::new(None) }; }
const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
const BG: u32 = rgb(16, 19, 25);
const PANEL: u32 = rgb(27, 32, 42);
const TEXT: u32 = rgb(243, 244, 246);
const MUTED: u32 = rgb(156, 163, 175);
const PURPLE: u32 = rgb(167, 139, 250);
const GREEN: u32 = rgb(74, 222, 128);
const RED: u32 = rgb(248, 113, 113);
const AMBER: u32 = rgb(251, 191, 36);
fn scale(n: i32, dpi: u32) -> i32 {
    (n as i64 * dpi as i64 / 96) as i32
}
fn fill(dc: Handle, dpi: u32, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let rect = Rect {
        left: scale(x, dpi),
        top: scale(y, dpi),
        right: scale(x + w, dpi),
        bottom: scale(y + h, dpi),
    };
    unsafe {
        let brush = CreateSolidBrush(color);
        if !brush.is_null() {
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
        }
    }
}
fn text(dc: Handle, dpi: u32, x: i32, y: i32, size: i32, bold: bool, color: u32, value: &str) {
    let chars = wide(value);
    unsafe {
        let font = CreateFontW(
            -scale(size, dpi),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old = if font.is_null() {
            null_mut()
        } else {
            SelectObject(dc, font)
        };
        SetBkMode(dc, 1);
        SetTextColor(dc, color);
        TextOutW(
            dc,
            scale(x, dpi),
            scale(y, dpi),
            chars.as_ptr(),
            (chars.len() - 1) as i32,
        );
        if !font.is_null() {
            if !old.is_null() {
                SelectObject(dc, old);
            }
            DeleteObject(font);
        }
    }
}
fn progress(stage: Stage) -> Option<usize> {
    match stage {
        Stage::Preparing => Some(0),
        Stage::WaitingForAuthorization => Some(1),
        Stage::BackingUp => Some(2),
        Stage::Installing => Some(3),
        Stage::Verifying => Some(4),
        Stage::Archiving => Some(5),
        Stage::Restarting => Some(6),
        Stage::Completed => Some(7),
        Stage::Recovering | Stage::Failed => None,
    }
}
fn draw(hwnd: Handle, dc: Handle, v: &View) {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let mut rect = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        GetClientRect(hwnd, &mut rect);
        let brush = CreateSolidBrush(BG);
        if !brush.is_null() {
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
        }
    }
    text(dc, dpi, 24, 18, 30, true, TEXT, "StreamForge");
    text(dc, dpi, 24, 58, 15, false, MUTED, "Software update");
    fill(dc, dpi, 24, 90, 246, 66, PANEL);
    fill(dc, dpi, 286, 90, 246, 66, rgb(37, 30, 54));
    text(dc, dpi, 36, 99, 13, false, MUTED, "Installed version");
    text(dc, dpi, 36, 121, 18, true, TEXT, env!("CARGO_PKG_VERSION"));
    text(dc, dpi, 298, 99, 13, false, PURPLE, "New version");
    text(dc, dpi, 298, 121, 18, true, TEXT, &v.version);
    let steps = [
        "Preparing update",
        "Waiting for authorization",
        "Creating backup",
        "Installing update",
        "Verifying installation",
        "Archiving recovery media",
        "Restarting StreamForge",
    ];
    let current = progress(v.stage);
    for (i, label) in steps.iter().enumerate() {
        let y = 176 + i as i32 * 32;
        let done = current.is_some_and(|n| i < n);
        let active = current == Some(i);
        let color = if done {
            GREEN
        } else if active {
            PURPLE
        } else {
            MUTED
        };
        text(
            dc,
            dpi,
            26,
            y,
            17,
            true,
            color,
            if done {
                "✓"
            } else if active {
                ["◐", "◓", "◑", "◒"][v.tick % 4]
            } else {
                "○"
            },
        );
        text(
            dc,
            dpi,
            55,
            y,
            16,
            active,
            if done || active { TEXT } else { MUTED },
            label,
        );
        if done || active {
            text(
                dc,
                dpi,
                420,
                y,
                14,
                false,
                color,
                if done { "Completed" } else { "In progress" },
            );
        }
        fill(
            dc,
            dpi,
            24 + i as i32 * 73,
            414,
            69,
            5,
            if done {
                PURPLE
            } else if active {
                rgb(89, 70, 138)
            } else {
                PANEL
            },
        );
    }
    let color = match v.stage {
        Stage::Failed => RED,
        Stage::Recovering => AMBER,
        Stage::Completed => GREEN,
        _ => TEXT,
    };
    text(dc, dpi, 24, 438, 16, true, color, stage_text(v.stage));
    text(
        dc,
        dpi,
        24,
        478,
        13,
        false,
        MUTED,
        "Please keep your computer on during installation.",
    );
    text(
        dc,
        dpi,
        24,
        501,
        13,
        false,
        MUTED,
        "Progress reflects stages, not file percentages.",
    );
}
unsafe extern "system" fn wndproc(hwnd: Handle, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == 0x000F {
        let mut paint: Paint = unsafe { std::mem::zeroed() };
        let dc = unsafe { BeginPaint(hwnd, &mut paint) };
        if !dc.is_null() {
            VIEW.with(|v| {
                if let Some(v) = v.borrow().as_ref() {
                    draw(hwnd, dc, v);
                }
            });
        }
        unsafe {
            EndPaint(hwnd, &paint);
        };
        return 0;
    }
    if msg == 0x0014 {
        return 1;
    }
    if msg == 0x0010 {
        return 0;
    }
    if msg == 0x02E0 && lp != 0 {
        let r = unsafe { &*(lp as *const Rect) };
        unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                0x0014,
            );
            InvalidateRect(hwnd, std::ptr::null(), 0);
        };
        return 0;
    }
    let original = VIEW.with(|v| v.borrow().as_ref().map_or(0, |v| v.original));
    unsafe { CallWindowProcW(original, hwnd, msg, wp, lp) }
}
fn window(rx: mpsc::Receiver<Stage>, version: &str) {
    unsafe {
        SetThreadDpiAwarenessContext(-4isize as Handle);
    }
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("StreamForge Updater").as_ptr(),
            0x00C00000,
            i32::MIN,
            i32::MIN,
            scale(570, dpi),
            scale(575, dpi),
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
    let original = unsafe { SetWindowLongPtrW(hwnd, -4, wndproc as *const () as isize) };
    if original == 0 {
        unsafe {
            DestroyWindow(hwnd);
        };
        super::log_event("Updater window subclass failed");
        return;
    }
    VIEW.with(|v| {
        *v.borrow_mut() = Some(View {
            version: version.into(),
            stage: Stage::Preparing,
            tick: 0,
            original,
        })
    });
    unsafe {
        ShowWindow(hwnd, 4);
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    let mut done = false;
    let mut last = std::time::Instant::now();
    while !done {
        loop {
            match rx.try_recv() {
                Ok(stage) => {
                    VIEW.with(|v| {
                        if let Some(v) = v.borrow_mut().as_mut() {
                            v.stage = stage;
                        }
                    });
                    unsafe {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        if last.elapsed() >= Duration::from_millis(250) {
            last = std::time::Instant::now();
            let animate = VIEW.with(|v| {
                let mut v = v.borrow_mut();
                if let Some(v) = v.as_mut() {
                    v.tick = v.tick.wrapping_add(1);
                    progress(v.stage).is_some_and(|n| n < 7)
                } else {
                    false
                }
            });
            if animate {
                unsafe {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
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
        SetWindowLongPtrW(hwnd, -4, original);
        DestroyWindow(hwnd);
    }
    VIEW.with(|v| *v.borrow_mut() = None);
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
