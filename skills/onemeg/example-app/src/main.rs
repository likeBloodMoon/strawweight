//! Jot: one window, one text box, saves itself.
//!
//! The onemeg example app. It uses the text control Windows already has loaded for
//! every program, so it brings no UI toolkit, no web view and no dependencies.
//!
//!   Ctrl+T  keep the window on top (again to release)
//!   Ctrl+A  select everything
//!
//! Notes are kept in %APPDATA%\Jot\jot.txt, or in the file named on the command line
//! (`jot notes.txt`).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Jot is a Windows app. Build it with a Windows target.");
}

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(windows)]
mod app {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

    type Handle = *mut c_void;
    type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WndClassExW {
        size: u32,
        style: u32,
        wnd_proc: Option<WndProc>,
        cls_extra: i32,
        wnd_extra: i32,
        instance: Handle,
        icon: Handle,
        cursor: Handle,
        background: Handle,
        menu_name: *const u16,
        class_name: *const u16,
        icon_small: Handle,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Handle,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(class: *const WndClassExW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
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
            param: *mut c_void,
        ) -> Handle;
        fn DefWindowProcW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn DestroyWindow(hwnd: Handle) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn SendMessageW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn MoveWindow(hwnd: Handle, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
        fn SetFocus(hwnd: Handle) -> Handle;
        fn SetTimer(hwnd: Handle, id: usize, ms: u32, callback: *const c_void) -> usize;
        fn KillTimer(hwnd: Handle, id: usize) -> i32;
        fn GetWindowTextLengthW(hwnd: Handle) -> i32;
        fn GetWindowTextW(hwnd: Handle, text: *mut u16, max: i32) -> i32;
        fn SetWindowTextW(hwnd: Handle, text: *const u16) -> i32;
        fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
        fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
        fn GetKeyState(key: i32) -> i16;
        fn GetDpiForWindow(hwnd: Handle) -> u32;
        fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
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
            out_precision: u32,
            clip_precision: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> Handle;
        fn DeleteObject(object: Handle) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn LocalLock(memory: Handle) -> *mut c_void;
        fn LocalUnlock(memory: Handle) -> i32;
    }

    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_NOHIDESEL: u32 = 0x0100;
    const ES_WANTRETURN: u32 = 0x1000;
    const CW_USEDEFAULT: i32 = i32::MIN;
    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_SIZE: u32 = 0x0005;
    const WM_SETFOCUS: u32 = 0x0007;
    const WM_CLOSE: u32 = 0x0010;
    const WM_SETFONT: u32 = 0x0030;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_COMMAND: u32 = 0x0111;
    const WM_TIMER: u32 = 0x0113;
    const EN_CHANGE: usize = 0x0300;
    const EM_SETSEL: u32 = 0x00B1;
    const EM_GETHANDLE: u32 = 0x00BD;
    const EM_SETLIMITTEXT: u32 = 0x00C5;
    const EM_SETMARGINS: u32 = 0x00D3;
    const EC_BOTH_MARGINS: usize = 0x0003;
    const COLOR_WINDOW: usize = 5;
    const IDC_ARROW: usize = 32512;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12; // Alt
    const SWP_NOSIZE_NOMOVE: u32 = 0x0003;
    const HWND_TOPMOST: isize = -1;
    const HWND_NOTOPMOST: isize = -2;
    const DPI_PER_MONITOR_V2: isize = -4;
    const SAVE_TIMER: usize = 1;
    const SAVE_DELAY_MS: u32 = 800;

    static EDIT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
    static FONT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
    static ON_TOP: AtomicBool = AtomicBool::new(false);
    static DIRTY: AtomicBool = AtomicBool::new(false);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn notes_file() -> PathBuf {
        if let Some(named) = std::env::args_os().nth(1) {
            return PathBuf::from(named);
        }
        let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from))).unwrap_or_default();
        base.join("Jot").join("jot.txt")
    }

    /// The saved note as the text box wants it: UTF-16 with Windows line ends, built in
    /// one pass so the note is never held in more copies than it has to be.
    fn load() -> Vec<u16> {
        let bytes = std::fs::read(notes_file()).unwrap_or_default();
        let mut wide = Vec::with_capacity(bytes.len() + bytes.len() / 32 + 1);
        let mut unit = [0u16; 2];
        for c in String::from_utf8_lossy(&bytes).chars() {
            match c {
                '\r' => {}
                '\n' => wide.extend_from_slice(&[13, 10]),
                c => wide.extend_from_slice(c.encode_utf16(&mut unit)),
            }
        }
        wide.push(0);
        wide
    }

    /// Write text to a file as UTF-8 with plain line ends, a small piece at a time.
    fn write_note(path: &std::path::Path, text: &[u16]) -> std::io::Result<()> {
        use std::io::Write;
        let mut out = std::io::BufWriter::with_capacity(16 * 1024, std::fs::File::create(path)?);
        let mut utf8 = [0u8; 4];
        for c in char::decode_utf16(text.iter().copied()) {
            let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
            if c != '\r' {
                out.write_all(c.encode_utf8(&mut utf8).as_bytes())?;
            }
        }
        out.flush()
    }

    /// Write the text box to disk. Writes a new file and swaps it in, so a crash
    /// half way through never leaves a truncated note.
    unsafe fn save() {
        if !DIRTY.swap(false, Ordering::Relaxed) {
            return;
        }
        let edit = EDIT.load(Ordering::Relaxed);
        if edit.is_null() {
            return;
        }
        let file = notes_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = file.with_extension("tmp");
        let len = GetWindowTextLengthW(edit).max(0) as usize;
        // Read the note where it already is, in the text box's own memory, instead of
        // asking for a copy: saving then costs the same however long the note is.
        let memory = SendMessageW(edit, EM_GETHANDLE, 0, 0) as Handle;
        let text = if memory.is_null() { null_mut() } else { LocalLock(memory) as *const u16 };
        let written = if text.is_null() {
            // No direct access on this system: fall back to a copy.
            let mut buf = vec![0u16; len + 1];
            let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
            write_note(&tmp, &buf[..got.min(len)])
        } else {
            let result = write_note(&tmp, std::slice::from_raw_parts(text, len));
            LocalUnlock(memory);
            result
        };
        if written.is_err() || std::fs::rename(&tmp, &file).is_err() {
            let _ = std::fs::remove_file(&tmp);
            DIRTY.store(true, Ordering::Relaxed); // try again on the next change or on close
        }
    }

    unsafe fn set_title(hwnd: Handle) {
        let title = if ON_TOP.load(Ordering::Relaxed) { "Jot (on top)" } else { "Jot" };
        SetWindowTextW(hwnd, wide(title).as_ptr());
    }

    unsafe extern "system" fn wnd_proc(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            WM_CREATE => {
                let style = WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | ES_NOHIDESEL;
                let edit = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), style, 0, 0, 0, 0, hwnd, 1 as Handle, GetModuleHandleW(null()), null_mut());
                if edit.is_null() {
                    return -1;
                }
                EDIT.store(edit, Ordering::Relaxed);
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                let font = CreateFontW(-(11 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
                FONT.store(font, Ordering::Relaxed);
                SendMessageW(edit, WM_SETFONT, font as usize, 1);
                SendMessageW(edit, EM_SETLIMITTEXT, 0, 0); // no 32 KB limit
                let margin = (12 * dpi / 96) as isize;
                SendMessageW(edit, EM_SETMARGINS, EC_BOTH_MARGINS, margin | (margin << 16));
                SetWindowTextW(edit, load().as_ptr());
                DIRTY.store(false, Ordering::Relaxed);
                0
            }
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as i32;
                let h = ((lparam >> 16) & 0xFFFF) as i32;
                MoveWindow(EDIT.load(Ordering::Relaxed), 0, 0, w, h, 1);
                0
            }
            WM_SETFOCUS => {
                SetFocus(EDIT.load(Ordering::Relaxed));
                0
            }
            WM_COMMAND if (wparam >> 16) & 0xFFFF == EN_CHANGE => {
                DIRTY.store(true, Ordering::Relaxed);
                SetTimer(hwnd, SAVE_TIMER, SAVE_DELAY_MS, null()); // restarts while typing continues
                0
            }
            WM_TIMER if wparam == SAVE_TIMER => {
                KillTimer(hwnd, SAVE_TIMER); // no timer runs while nothing is happening
                save();
                0
            }
            WM_CLOSE => {
                save();
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                DeleteObject(FONT.swap(null_mut(), Ordering::Relaxed));
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_PER_MONITOR_V2);
            let instance = GetModuleHandleW(null());
            let class_name = wide("JotWindow");
            let class = WndClassExW {
                size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                wnd_proc: Some(wnd_proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                background: (COLOR_WINDOW + 1) as Handle,
                menu_name: null(),
                class_name: class_name.as_ptr(),
                icon_small: null_mut(),
            };
            if RegisterClassExW(&class) == 0 {
                return;
            }
            let hwnd =
                CreateWindowExW(0, class_name.as_ptr(), wide("Jot").as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, 560, 640, null_mut(), null_mut(), instance, null_mut());
            if hwnd.is_null() {
                return;
            }
            let mut msg: Msg = std::mem::zeroed();
            // GetMessage sleeps until there is something to do, so an idle Jot uses no CPU.
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                // Ctrl without Alt: AltGr (Ctrl+Alt) types characters on many keyboards.
                if msg.message == WM_KEYDOWN && GetKeyState(VK_CONTROL) < 0 && GetKeyState(VK_MENU) >= 0 {
                    if msg.wparam == b'T' as usize {
                        let on = !ON_TOP.fetch_xor(true, Ordering::Relaxed);
                        SetWindowPos(hwnd, (if on { HWND_TOPMOST } else { HWND_NOTOPMOST }) as Handle, 0, 0, 0, 0, SWP_NOSIZE_NOMOVE);
                        set_title(hwnd);
                        continue;
                    }
                    if msg.wparam == b'A' as usize {
                        SendMessageW(EDIT.load(Ordering::Relaxed), EM_SETSEL, 0, -1);
                        continue;
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
