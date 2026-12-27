//! Scroll: a viewer for text files of any size.
//!
//! The onemeg example for the document class. It shows the old discipline at work
//! (see ../references/discipline.md):
//!
//!   - The file is never read into memory. Scroll looks at it through a window a few
//!     megabytes wide and moves the window when you scroll.
//!   - It remembers where every 256th line starts, not every line, so ten million lines
//!     cost a few hundred kilobytes.
//!   - Counting the lines of a large file takes a while. Scroll does it a few
//!     milliseconds at a time between your key presses, so the window always answers.
//!   - Closing the file gives everything back.
//!   - The file dialog is loaded when you first ask for it, not at startup.
//!
//!   scroll <file>     open a file (in the window that is already open, if there is one)
//!   scroll --close    close the file in the open window
//!
//!   Ctrl+O open · Ctrl+W close · F5 reload
//!   arrows, Page Up, Page Down, Home, End, mouse wheel

#![cfg_attr(windows, windows_subsystem = "windows")]

/// A line longer than this is shown as several lines. Without a limit, a file with no
/// line breaks at all would have to be read to its end to draw one row.
const MAX_LINE: usize = 64 * 1024;
/// Remember the start of every line whose number is a multiple of this.
#[cfg_attr(not(windows), allow(dead_code))]
const STEP: u64 = 256;

/// How many bytes the line at the start of `bytes` takes up, line break included.
fn next_line(bytes: &[u8]) -> usize {
    let limit = bytes.len().min(MAX_LINE);
    match find_newline(&bytes[..limit]) {
        Some(at) => at + 1,
        None => limit,
    }
}

/// Where the first line feed is. Looks at eight bytes at a time.
fn find_newline(bytes: &[u8]) -> Option<usize> {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let word = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap()) ^ (ONES * b'\n' as u64);
        if word.wrapping_sub(ONES) & !word & HIGH != 0 {
            break;
        }
        at += 8;
    }
    bytes[at..].iter().position(|&b| b == b'\n').map(|p| at + p)
}

/// 1234567 -> "1,234,567"
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= KB * KB * KB {
        format!("{:.2} GB", b / (KB * KB * KB))
    } else if b >= KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} bytes")
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Scroll is a Windows app. Build it with a Windows target.");
}

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(windows)]
mod app {
    use super::{grouped, next_line, size_text, MAX_LINE, STEP};
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::time::{Duration, Instant};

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

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct PaintStruct {
        hdc: Handle,
        erase: i32,
        paint: Rect,
        restore: i32,
        inc_update: i32,
        reserved: [u8; 32],
    }

    #[repr(C)]
    #[derive(Default)]
    struct ScrollInfo {
        size: u32,
        mask: u32,
        min: i32,
        max: i32,
        page: u32,
        pos: i32,
        track_pos: i32,
    }

    #[repr(C)]
    struct TextMetricW {
        height: i32,
        ascent: i32,
        descent: i32,
        internal_leading: i32,
        external_leading: i32,
        ave_char_width: i32,
        max_char_width: i32,
        weight: i32,
        overhang: i32,
        digitized_aspect_x: i32,
        digitized_aspect_y: i32,
        first_char: u16,
        last_char: u16,
        default_char: u16,
        break_char: u16,
        italic: u8,
        underlined: u8,
        struck_out: u8,
        pitch_and_family: u8,
        char_set: u8,
    }

    #[repr(C)]
    struct CopyData {
        what: usize,
        bytes: u32,
        data: *const c_void,
    }

    #[repr(C)]
    struct OpenFileNameW {
        size: u32,
        owner: Handle,
        instance: Handle,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        default_ext: *const u16,
        custom_data: isize,
        hook: *const c_void,
        template_name: *const u16,
        reserved_ptr: *mut c_void,
        reserved: u32,
        flags_ex: u32,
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
        fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn SendMessageW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
        fn SetWindowTextW(hwnd: Handle, text: *const u16) -> i32;
        fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
        fn GetKeyState(key: i32) -> i16;
        fn GetDpiForWindow(hwnd: Handle) -> u32;
        fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        fn InvalidateRect(hwnd: Handle, rect: *const Rect, erase: i32) -> i32;
        fn BeginPaint(hwnd: Handle, paint: *mut PaintStruct) -> Handle;
        fn EndPaint(hwnd: Handle, paint: *const PaintStruct) -> i32;
        fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
        fn GetDC(hwnd: Handle) -> Handle;
        fn ReleaseDC(hwnd: Handle, hdc: Handle) -> i32;
        fn GetSysColor(index: i32) -> u32;
        fn SetScrollInfo(hwnd: Handle, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
        fn GetScrollInfo(hwnd: Handle, bar: i32, info: *mut ScrollInfo) -> i32;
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
        fn SelectObject(hdc: Handle, object: Handle) -> Handle;
        fn GetTextMetricsW(hdc: Handle, metrics: *mut TextMetricW) -> i32;
        fn ExtTextOutW(hdc: Handle, x: i32, y: i32, options: u32, rect: *const Rect, text: *const u16, count: u32, dx: *const i32) -> i32;
        fn SetBkColor(hdc: Handle, color: u32) -> u32;
        fn SetTextColor(hdc: Handle, color: u32) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn CreateFileMappingW(file: Handle, attributes: *const c_void, protect: u32, size_high: u32, size_low: u32, name: *const u16) -> Handle;
        fn MapViewOfFile(mapping: Handle, access: u32, offset_high: u32, offset_low: u32, bytes: usize) -> *mut c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn LoadLibraryW(name: *const u16) -> Handle;
        fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
        fn FreeLibrary(module: Handle) -> i32;
    }

    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const CW_USEDEFAULT: i32 = i32::MIN;
    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_SIZE: u32 = 0x0005;
    const WM_PAINT: u32 = 0x000F;
    const WM_QUIT: u32 = 0x0012;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_COPYDATA: u32 = 0x004A;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_COMMAND: u32 = 0x0111;
    const WM_VSCROLL: u32 = 0x0115;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    const PM_REMOVE: u32 = 1;
    const SB_VERT: i32 = 1;
    const SIF_RANGE_PAGE_POS: u32 = 0x0001 | 0x0002 | 0x0004;
    const SIF_DISABLENOSCROLL: u32 = 0x0008;
    const SIF_TRACKPOS: u32 = 0x0010;
    const ETO_OPAQUE_CLIPPED: u32 = 0x0002 | 0x0004;
    const COLOR_WINDOW: i32 = 5;
    const COLOR_WINDOWTEXT: i32 = 8;
    const COLOR_GRAYTEXT: i32 = 17;
    const IDC_ARROW: usize = 32512;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12; // Alt
    const DPI_PER_MONITOR_V2: isize = -4;
    const PAGE_READONLY: u32 = 0x02;
    const FILE_MAP_READ: u32 = 0x0004;
    const OFN_FLAGS: u32 = 0x0000_0004 | 0x0000_0008 | 0x0000_1000 | 0x0008_0000; // hide read-only, keep the folder, file must exist, explorer style

    /// What another Scroll may ask of the one that owns the window.
    const ASK_OPEN: usize = 1;
    const ASK_CLOSE: usize = 2;
    /// Commands the window takes as WM_COMMAND, for scripts and tests.
    const CMD_OPEN_DIALOG: usize = 1;
    const CMD_CLOSE_FILE: usize = 2;

    const CLASS: &str = "ScrollWindow";
    /// Bytes looked at in one go while counting lines.
    const COUNT_SPAN: u64 = 16 * 1024 * 1024;
    /// Bytes mapped for drawing: enough for the longest possible run from a remembered
    /// line to the bottom of a tall window. Only the pages that are read cost anything.
    const DRAW_SPAN: u64 = 24 * 1024 * 1024;
    /// Count lines for this long, then go back to the messages.
    const SLICE: Duration = Duration::from_millis(4);
    /// Windows places views at multiples of this.
    const GRAIN: u64 = 64 * 1024;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A stretch of the file made readable. Nothing is copied: the system pages the
    /// bytes in when they are read and may drop them again whenever it needs the room.
    struct View {
        base: *const u8,
        start: u64,
        len: usize,
    }

    impl View {
        const fn empty() -> Self {
            View { base: null(), start: 0, len: 0 }
        }

        fn drop_view(&mut self) {
            if !self.base.is_null() {
                unsafe { UnmapViewOfFile(self.base.cast()) };
            }
            *self = View::empty();
        }

        /// The file's bytes from `offset` on, at least `need` of them unless the file
        /// ends first. Moves the view when it does not reach that far.
        fn bytes(&mut self, mapping: Handle, size: u64, offset: u64, need: u64, span: u64) -> &[u8] {
            let need = need.min(size - offset);
            let covered = !self.base.is_null() && offset >= self.start && offset + need <= self.start + self.len as u64;
            if !covered {
                self.drop_view();
                let start = offset - offset % GRAIN;
                let len = (size - start).min(span + (offset - start)) as usize;
                let base = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, (start >> 32) as u32, start as u32, len) };
                if base.is_null() {
                    return &[];
                }
                *self = View { base: base.cast(), start, len };
            }
            let skip = (offset - self.start) as usize;
            // SAFETY: the view is `len` readable bytes and `skip` is inside it.
            unsafe { std::slice::from_raw_parts(self.base.add(skip), self.len - skip) }
        }
    }

    /// The open file.
    struct Doc {
        path: PathBuf,
        _file: std::fs::File,
        mapping: Handle,
        size: u64,
        /// Where line 0, line 256, line 512 ... start.
        starts: Vec<u64>,
        /// Lines counted so far.
        lines: u64,
        /// How far into the file the count has got.
        counted_to: u64,
        counting: View,
        drawing: View,
    }

    impl Doc {
        fn open(path: &Path) -> Option<Doc> {
            let file = std::fs::File::open(path).ok()?;
            let size = file.metadata().ok()?.len();
            let mapping = if size == 0 { null_mut() } else { unsafe { CreateFileMappingW(file.as_raw_handle().cast(), null(), PAGE_READONLY, 0, 0, null()) } };
            if size > 0 && mapping.is_null() {
                return None;
            }
            Some(Doc { path: path.to_path_buf(), _file: file, mapping, size, starts: vec![0], lines: 0, counted_to: 0, counting: View::empty(), drawing: View::empty() })
        }

        fn counted(&self) -> bool {
            self.counted_to >= self.size
        }

        /// Count lines for a few milliseconds.
        fn count_some(&mut self) {
            let began = Instant::now();
            while !self.counted() {
                let data = self.counting.bytes(self.mapping, self.size, self.counted_to, MAX_LINE as u64, COUNT_SPAN);
                if data.is_empty() {
                    self.counted_to = self.size; // unreadable: stop here and show what there is
                    break;
                }
                let to_end = data.len() as u64 == self.size - self.counted_to;
                let mut at = 0;
                let mut out_of_time = false;
                // A line is only counted once all of it is in view.
                while at < data.len() && (to_end || data.len() - at >= MAX_LINE) {
                    at += next_line(&data[at..]);
                    self.lines += 1;
                    if self.lines.is_multiple_of(STEP) {
                        self.starts.push(self.counted_to + at as u64);
                        if began.elapsed() >= SLICE {
                            out_of_time = true;
                            break;
                        }
                    }
                }
                self.counted_to += at as u64;
                if out_of_time {
                    return;
                }
            }
            if self.counted() {
                self.counting.drop_view();
                self.starts.shrink_to_fit();
            }
        }

        /// The bytes of the file from the start of line `line` on.
        fn text_at(&mut self, line: u64) -> &[u8] {
            let known = (line / STEP) as usize;
            let offset = self.starts[known.min(self.starts.len() - 1)];
            if offset >= self.size {
                return &[];
            }
            let data = self.drawing.bytes(self.mapping, self.size, offset, DRAW_SPAN, DRAW_SPAN);
            let mut at = 0;
            for _ in 0..line % STEP {
                if at >= data.len() {
                    break;
                }
                at += next_line(&data[at..]);
            }
            &data[at..]
        }
    }

    impl Drop for Doc {
        /// Closing a file gives back everything it brought.
        fn drop(&mut self) {
            self.counting.drop_view();
            self.drawing.drop_view();
            if !self.mapping.is_null() {
                unsafe { CloseHandle(self.mapping) };
            }
        }
    }

    struct App {
        hwnd: Handle,
        font: Handle,
        line_height: i32,
        char_width: i32,
        client: Rect,
        doc: Option<Doc>,
        /// The first line shown, and the first column.
        top: u64,
        left: usize,
        message: Option<String>,
        /// Reused for every row that is drawn.
        row: Vec<u16>,
        last_report: Option<Instant>,
    }

    static APP: AtomicPtr<App> = AtomicPtr::new(null_mut());

    /// The one App. Everything happens on the thread that owns the window.
    unsafe fn app() -> Option<&'static mut App> {
        APP.load(Ordering::Relaxed).as_mut()
    }

    impl App {
        fn rows(&self) -> u64 {
            ((self.client.bottom - self.client.top) / self.line_height.max(1)).max(1) as u64
        }

        fn lines(&self) -> u64 {
            self.doc.as_ref().map_or(0, |d| d.lines)
        }

        fn last_top(&self) -> u64 {
            self.lines().saturating_sub(self.rows())
        }

        fn counting(&self) -> bool {
            self.doc.as_ref().is_some_and(|d| !d.counted())
        }

        unsafe fn open(&mut self, path: &Path) {
            self.doc = None; // give the old file back before taking a new one
            self.top = 0;
            self.left = 0;
            self.message = None;
            self.doc = Doc::open(path);
            if self.doc.is_none() {
                self.message = Some(format!("Could not open {}", path.display()));
            }
            self.last_report = None;
            self.report();
        }

        unsafe fn close(&mut self) {
            self.doc = None;
            self.top = 0;
            self.left = 0;
            self.message = None;
            self.report();
        }

        /// Bring the title and the scroll bar up to date and ask for a repaint.
        unsafe fn report(&mut self) {
            let title = match &self.doc {
                None => "Scroll".to_string(),
                Some(d) => {
                    let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if d.counted() {
                        format!("{name} · {} · {} lines", size_text(d.size), grouped(d.lines))
                    } else {
                        format!("{name} · {} · indexing {} %", size_text(d.size), d.counted_to * 100 / d.size.max(1))
                    }
                }
            };
            SetWindowTextW(self.hwnd, wide(&title).as_ptr());
            // The bar counts in whole lines until there are too many for it.
            let unit = self.lines() / (1 << 30) + 1;
            let info = ScrollInfo {
                size: std::mem::size_of::<ScrollInfo>() as u32,
                mask: SIF_RANGE_PAGE_POS | SIF_DISABLENOSCROLL,
                min: 0,
                max: (self.lines().saturating_sub(1) / unit) as i32,
                page: (self.rows() / unit).max(1) as u32,
                pos: (self.top / unit) as i32,
                track_pos: 0,
            };
            SetScrollInfo(self.hwnd, SB_VERT, &info, 1);
            InvalidateRect(self.hwnd, null(), 0);
        }

        unsafe fn go_to(&mut self, top: u64) {
            let top = top.min(self.last_top());
            if top != self.top {
                self.top = top;
                self.report();
            }
        }

        unsafe fn move_by(&mut self, lines: i64) {
            let top = if lines < 0 { self.top.saturating_sub(lines.unsigned_abs()) } else { self.top.saturating_add(lines as u64) };
            self.go_to(top);
        }

        /// One step of counting, with the title and bar refreshed a few times a second.
        unsafe fn count_some(&mut self) {
            let Some(doc) = self.doc.as_mut() else { return };
            doc.count_some();
            let done = doc.counted();
            if done || self.last_report.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) {
                self.last_report = Some(Instant::now());
                self.report();
            }
        }

        /// Put one line of the file into `row` as it should appear: tabs widened, control
        /// characters dropped, and the columns left of the view skipped.
        fn fill_row(row: &mut Vec<u16>, number: u64, digits: usize, line: &[u8], left: usize, columns: usize) {
            row.clear();
            row.extend(format!("{:>digits$}  ", grouped(number)).encode_utf16());
            let text = line.strip_suffix(b"\n").unwrap_or(line);
            let text = text.strip_suffix(b"\r").unwrap_or(text);
            // No need to decode what cannot be seen.
            let seen = &text[..text.len().min((left + columns) * 4)];
            let mut column = 0;
            for c in String::from_utf8_lossy(seen).chars() {
                let (c, repeat) = match c {
                    '\t' => (' ', 4 - column % 4),
                    c if c.is_control() => continue,
                    c => (c, 1),
                };
                for _ in 0..repeat {
                    if column >= left && column < left + columns {
                        let mut units = [0u16; 2];
                        row.extend_from_slice(c.encode_utf16(&mut units));
                    }
                    column += 1;
                }
            }
        }

        unsafe fn paint(&mut self, hdc: Handle) {
            let old = SelectObject(hdc, self.font);
            SetBkColor(hdc, GetSysColor(COLOR_WINDOW));
            let pad = self.char_width;
            let rows = self.rows() as i32 + 1;
            let columns = ((self.client.right - self.client.left) / self.char_width.max(1)).max(1) as usize;
            let digits = grouped(self.lines().max(1)).len();
            let (top, left, lines) = (self.top, self.left, self.lines());
            let mut row = std::mem::take(&mut self.row);

            let hints: [&str; 7] = ["Scroll  ·  a viewer for text files of any size", "", "Ctrl+O    open a file", "Ctrl+W    close it", "F5        reload", "", "or run    scroll <file>"];
            let has_doc = self.doc.is_some();
            let mut data: &[u8] = match self.doc.as_mut() {
                Some(doc) if lines > 0 => doc.text_at(top),
                _ => &[],
            };
            for r in 0..rows {
                let area = Rect { left: self.client.left, top: r * self.line_height, right: self.client.right, bottom: (r + 1) * self.line_height };
                let number = top + r as u64;
                row.clear();
                let mut colour = COLOR_WINDOWTEXT;
                if has_doc && number < lines && !data.is_empty() {
                    let len = next_line(data);
                    Self::fill_row(&mut row, number + 1, digits, &data[..len], left, columns);
                    data = &data[len..];
                } else if !has_doc {
                    colour = COLOR_GRAYTEXT;
                    let text = match (&self.message, r) {
                        (Some(message), 1) => message.as_str(),
                        (Some(_), _) => "",
                        (None, r) => hints.get((r - 1).max(0) as usize).copied().filter(|_| r >= 1).unwrap_or(""),
                    };
                    row.extend(text.encode_utf16());
                }
                SetTextColor(hdc, GetSysColor(colour));
                ExtTextOutW(hdc, pad, area.top, ETO_OPAQUE_CLIPPED, &area, row.as_ptr(), row.len() as u32, null());
            }
            self.row = row;
            SelectObject(hdc, old);
        }
    }

    /// What came of asking for a file.
    enum Picked {
        File(PathBuf),
        Nothing,
        Failed(u32),
    }

    /// The system's file dialog, loaded when it is first asked for and let go afterwards.
    /// Linking it the usual way would load it, and what it brings, at every start.
    unsafe fn pick_file(owner: Handle) -> Picked {
        let library = LoadLibraryW(wide("comdlg32.dll").as_ptr());
        if library.is_null() {
            return Picked::Failed(0);
        }
        let entry = GetProcAddress(library, c"GetOpenFileNameW".as_ptr().cast());
        let why = GetProcAddress(library, c"CommDlgExtendedError".as_ptr().cast());
        let mut picked = Picked::Failed(0);
        if !entry.is_null() && !why.is_null() {
            let get_open_file_name: unsafe extern "system" fn(*mut OpenFileNameW) -> i32 = std::mem::transmute(entry);
            let extended_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(why);
            let mut name = vec![0u16; 2048];
            let mut ask: OpenFileNameW = std::mem::zeroed();
            ask.size = std::mem::size_of::<OpenFileNameW>() as u32;
            ask.owner = owner;
            ask.file = name.as_mut_ptr();
            ask.max_file = name.len() as u32;
            ask.flags = OFN_FLAGS;
            picked = if get_open_file_name(&mut ask) != 0 {
                let len = name.iter().position(|&u| u == 0).unwrap_or(0);
                Picked::File(PathBuf::from(std::ffi::OsString::from_wide(&name[..len])))
            } else {
                // Zero means the person closed the dialog; anything else is a fault.
                match extended_error() {
                    0 => Picked::Nothing,
                    code => Picked::Failed(code),
                }
            };
        }
        FreeLibrary(library);
        picked
    }

    unsafe extern "system" fn wnd_proc(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            WM_CREATE => {
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                let font = CreateFontW(-(10 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 1, wide("Consolas").as_ptr());
                let hdc = GetDC(hwnd);
                let old = SelectObject(hdc, font);
                let mut metrics: TextMetricW = std::mem::zeroed();
                GetTextMetricsW(hdc, &mut metrics);
                SelectObject(hdc, old);
                ReleaseDC(hwnd, hdc);
                let app = Box::new(App {
                    hwnd,
                    font,
                    line_height: (metrics.height + metrics.external_leading).max(8),
                    char_width: metrics.ave_char_width.max(4),
                    client: Rect::default(),
                    doc: None,
                    top: 0,
                    left: 0,
                    message: None,
                    row: Vec::with_capacity(512),
                    last_report: None,
                });
                APP.store(Box::into_raw(app), Ordering::Relaxed);
                0
            }
            WM_SIZE => {
                if let Some(app) = app() {
                    GetClientRect(hwnd, &mut app.client);
                    app.top = app.top.min(app.last_top());
                    app.report();
                }
                0
            }
            WM_ERASEBKGND => 1, // every row paints its own background, so nothing flickers
            WM_PAINT => {
                let mut paint: PaintStruct = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut paint);
                if let Some(app) = app() {
                    app.paint(hdc);
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_VSCROLL => {
                if let Some(app) = app() {
                    let page = app.rows().saturating_sub(1).max(1) as i64;
                    match wparam & 0xFFFF {
                        0 => app.move_by(-1),
                        1 => app.move_by(1),
                        2 => app.move_by(-page),
                        3 => app.move_by(page),
                        4 | 5 => {
                            let mut info = ScrollInfo { size: std::mem::size_of::<ScrollInfo>() as u32, mask: SIF_TRACKPOS, ..Default::default() };
                            GetScrollInfo(hwnd, SB_VERT, &mut info);
                            let unit = app.lines() / (1 << 30) + 1;
                            app.go_to(info.track_pos.max(0) as u64 * unit);
                        }
                        6 => app.go_to(0),
                        7 => app.go_to(u64::MAX),
                        _ => {}
                    }
                }
                0
            }
            WM_MOUSEWHEEL => {
                if let Some(app) = app() {
                    let notches = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i64 / 120;
                    app.move_by(-notches * 3);
                }
                0
            }
            WM_KEYDOWN => {
                let Some(app) = app() else { return 0 };
                let page = app.rows().saturating_sub(1).max(1) as i64;
                // Ctrl without Alt: AltGr (Ctrl+Alt) types characters on many keyboards.
                let ctrl = GetKeyState(VK_CONTROL) < 0 && GetKeyState(VK_MENU) >= 0;
                match wparam {
                    0x26 => app.move_by(-1),
                    0x28 => app.move_by(1),
                    0x21 => app.move_by(-page),
                    0x22 => app.move_by(page),
                    0x24 => app.go_to(0),
                    0x23 => app.go_to(u64::MAX),
                    0x25 => {
                        app.left = app.left.saturating_sub(8);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    0x27 => {
                        app.left = (app.left + 8).min(MAX_LINE);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    0x74 => {
                        if let Some(path) = app.doc.as_ref().map(|d| d.path.clone()) {
                            app.open(&path);
                        }
                    }
                    0x4F if ctrl => {
                        SendMessageW(hwnd, WM_COMMAND, CMD_OPEN_DIALOG, 0);
                    }
                    0x57 if ctrl => app.close(),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match wparam & 0xFFFF {
                    CMD_OPEN_DIALOG => {
                        // The dialog runs its own message loop, so nothing of the app is held here.
                        let picked = pick_file(hwnd);
                        if let Some(app) = app() {
                            match picked {
                                Picked::File(path) => app.open(&path),
                                Picked::Nothing => {}
                                Picked::Failed(code) => {
                                    app.close();
                                    app.message = Some(format!("The file dialog could not be opened (error {code}). Run: scroll <file>"));
                                    app.report();
                                }
                            }
                        }
                    }
                    CMD_CLOSE_FILE => {
                        if let Some(app) = app() {
                            app.close();
                        }
                    }
                    _ => {}
                }
                0
            }
            WM_COPYDATA => {
                let ask = &*(lparam as *const CopyData);
                let Some(app) = app() else { return 0 };
                match ask.what {
                    ASK_OPEN if !ask.data.is_null() => {
                        let units = std::slice::from_raw_parts(ask.data.cast::<u16>(), ask.bytes as usize / 2);
                        app.open(&PathBuf::from(std::ffi::OsString::from_wide(units)));
                    }
                    ASK_CLOSE => app.close(),
                    _ => return 0,
                }
                1
            }
            WM_DESTROY => {
                let app = APP.swap(null_mut(), Ordering::Relaxed);
                if !app.is_null() {
                    let app = Box::from_raw(app);
                    DeleteObject(app.font);
                }
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run() {
        let argument = std::env::args_os().nth(1);
        let closing = argument.as_deref() == Some(std::ffi::OsStr::new("--close"));
        let path = argument.filter(|_| !closing).map(|a| std::path::absolute(&a).unwrap_or_else(|_| PathBuf::from(a)));
        unsafe {
            let class_name = wide(CLASS);
            // One window. A second Scroll passes its request to the first and leaves.
            let open_window = FindWindowW(class_name.as_ptr(), null());
            if !open_window.is_null() {
                let units: Vec<u16> = path.as_ref().map(|p| p.as_os_str().encode_wide().collect()).unwrap_or_default();
                let ask = CopyData { what: if closing { ASK_CLOSE } else { ASK_OPEN }, bytes: (units.len() * 2) as u32, data: units.as_ptr().cast() };
                if closing || path.is_some() {
                    SendMessageW(open_window, WM_COPYDATA, 0, &ask as *const CopyData as isize);
                }
                return;
            }
            if closing {
                return;
            }

            SetProcessDpiAwarenessContext(DPI_PER_MONITOR_V2);
            let instance = GetModuleHandleW(null());
            let class = WndClassExW {
                size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                wnd_proc: Some(wnd_proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                background: null_mut(),
                menu_name: null(),
                class_name: class_name.as_ptr(),
                icon_small: null_mut(),
            };
            if RegisterClassExW(&class) == 0 {
                return;
            }
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                wide("Scroll").as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_VSCROLL,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                900,
                640,
                null_mut(),
                null_mut(),
                instance,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            if let (Some(path), Some(app)) = (path, app()) {
                app.open(&path);
            }

            let mut msg: Msg = std::mem::zeroed();
            loop {
                if app().is_some_and(|a| a.counting()) {
                    // Work to do: answer everything that is waiting first, then count a
                    // little, and come straight back. The window never goes quiet.
                    while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                        if msg.message == WM_QUIT {
                            return;
                        }
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    if let Some(app) = app() {
                        app.count_some();
                    }
                } else {
                    // Nothing to do: sleep until the system has something for us.
                    if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                        return;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ends_after_its_line_feed() {
        assert_eq!(next_line(b"one\ntwo\n"), 4);
        assert_eq!(next_line(b"\nrest"), 1);
        assert_eq!(next_line(b"no break"), 8);
        assert_eq!(next_line(b""), 0);
    }

    #[test]
    fn the_line_feed_is_found_wherever_it_sits() {
        for at in 0..40 {
            let mut bytes = vec![b'x'; 40];
            bytes[at] = b'\n';
            assert_eq!(find_newline(&bytes), Some(at));
        }
        assert_eq!(find_newline(&[b'x'; 40]), None);
        // bytes that only look close to a line feed must not match
        assert_eq!(find_newline(&[0x0B, 0x09, 0x8A, 0x1A, 0x0B, 0x09, 0x8A, 0x1A, 0x0B]), None);
    }

    #[test]
    fn a_line_with_no_break_is_cut_at_the_limit() {
        let long = vec![b'x'; MAX_LINE * 2 + 10];
        assert_eq!(next_line(&long), MAX_LINE);
        assert_eq!(next_line(&long[MAX_LINE * 2..]), 10);
    }

    #[test]
    fn counting_by_lines_adds_up_to_the_file() {
        let mut text = Vec::new();
        for n in 0..1000u32 {
            text.extend(format!("line {n} of the file\r\n").bytes());
        }
        text.extend(b"last line without a break");
        let (mut at, mut lines) = (0, 0);
        while at < text.len() {
            at += next_line(&text[at..]);
            lines += 1;
        }
        assert_eq!((at, lines), (text.len(), 1001));
    }

    #[test]
    fn numbers_and_sizes_read_well() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(10_737_418), "10,737,418");
        assert_eq!(size_text(1024 * 1024 * 1024), "1.00 GB");
        assert_eq!(size_text(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(size_text(700), "700 bytes");
    }
}
