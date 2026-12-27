//! A stand-in app for the scale's Windows tests: a plain window that, once a second,
//! stops answering for as many milliseconds as it is told to. With `spin` it also
//! keeps one processor core busy the whole time.
//!
//!     stall <milliseconds> [spin]
//!     stall <milliseconds> slowfirst <marker file>
//!
//! With `slowfirst` it takes most of a second to show its window the first time it is
//! started with that marker file, and no time after that: the way a freshly built
//! program starts slowly once while the system checks the new file.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if std::env::args().nth(2).as_deref() == Some("slowfirst") {
        if let Some(marker) = std::env::args().nth(3) {
            if std::fs::metadata(&marker).is_err() {
                let _ = std::fs::write(&marker, b"started once");
                std::thread::sleep(std::time::Duration::from_millis(800));
            }
        }
    }
    if std::env::args().nth(2).as_deref() == Some("spin") {
        std::thread::spawn(|| loop {
            std::hint::spin_loop();
        });
    }
    win::run(std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0));
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    type Handle = *mut c_void;

    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
        cls_extra: i32,
        wnd_extra: i32,
        instance: Handle,
        icon: Handle,
        cursor: Handle,
        background: Handle,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        window: Handle,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, param: Handle) -> Handle;
        fn DefWindowProcW(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, window: Handle, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn SetTimer(window: Handle, id: usize, milliseconds: u32, callback: Handle) -> usize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn Sleep(milliseconds: u32);
    }

    const WM_DESTROY: u32 = 0x0002;
    const WM_TIMER: u32 = 0x0113;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;

    static STALL: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn wnd_proc(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize {
        match message {
            WM_TIMER => {
                // The mistake being stood in for: slow work done on the thread that owns the window.
                Sleep(STALL.load(Ordering::Relaxed));
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn run(stall: u32) {
        STALL.store(stall, Ordering::Relaxed);
        let name = wide("onemeg-stall");
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WndClassW {
                style: 0,
                wnd_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: std::ptr::null_mut(),
                cursor: std::ptr::null_mut(),
                background: 6 as Handle, // COLOR_WINDOW + 1
                menu_name: std::ptr::null(),
                class_name: name.as_ptr(),
            };
            RegisterClassW(&class);
            let window =
                CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 320, 200, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null_mut());
            if window.is_null() {
                std::process::exit(70);
            }
            if stall > 0 {
                SetTimer(window, 1, 1000, std::ptr::null_mut());
            }
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
