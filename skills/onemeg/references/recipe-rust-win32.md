# Recipe: Rust and the Windows controls

The route that fits the default budget with room to spare. The full working
source is `example-app/src/main.rs` in this skill's folder.

## Project

No dependencies and a release profile tuned for size:

```toml
[dependencies]

[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

Hide the console window for a windowed app:

```rust
#![windows_subsystem = "windows"]
```

## Calling Windows

Declare only the functions you call. It is a few lines each and adds
nothing to the file:

```rust
#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16,
        style: u32, x: i32, y: i32, w: i32, h: i32,
        parent: Handle, menu: Handle, instance: Handle, param: *mut c_void) -> Handle;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
    // ...
}
```

If the list grows long, the `windows-sys` crate provides the same
declarations ready-made. It is declarations only, so it costs build time,
not file size. Avoid the higher-level `windows` crate for a small app.

Windows wants UTF-16 strings ending in zero:

```rust
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
```

## Shape of the program

1. Register a window class with your window procedure.
2. Create the main window.
3. In `WM_CREATE`, create child controls by class name: `EDIT`, `BUTTON`,
   `LISTBOX`, `STATIC`, `SysListView32`, `SysTreeView32`. Windows draws and
   runs them.
4. In `WM_SIZE`, move the controls to fit.
5. Run the message loop.

```rust
while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
    TranslateMessage(&msg);
    DispatchMessageW(&msg);
}
```

`GetMessageW` sleeps until there is a message. That one call is why an idle
app built this way uses no CPU.

## Things that are easy to forget

- **High DPI.** Call `SetProcessDpiAwarenessContext(-4)` first thing, then
  scale fonts and margins by `GetDpiForWindow(hwnd) / 96`. Without it the
  app is blurry on modern screens.
- **Font.** Controls start with an old bitmap font. Create Segoe UI with
  `CreateFontW` and send it with `WM_SETFONT`.
- **Focus and keyboard.** Forward `WM_SETFOCUS` to the main control. Check
  that Tab, Enter and Escape do what a user expects.
- **AltGr.** On many keyboards AltGr is Ctrl+Alt and types characters. A
  Ctrl shortcut must check that Alt is not held.
- **Saving.** Write to a temporary file and rename it over the old one, so
  a crash never leaves half a file. Save on a short delay after the last
  change and again on close.
- **Copies.** Asking a control for its text gives you a second copy of it,
  and converting that gives you a third. Jot reads the text where the text
  box already holds it (`EM_GETHANDLE`, `LocalLock`) and writes it out in
  16 KB pieces, so saving costs the same however long the note is.
- **Timers.** `SetTimer` when needed, `KillTimer` when it fires.
- **State.** The window procedure is a plain function. Keep handles in
  atomics or behind `SetWindowLongPtrW(GWLP_USERDATA)`, not in `static mut`.

## Then weigh it

```
cargo build --release
onemeg weigh target\release\yourapp.exe
```

That weighs it at rest. Then write the task that makes it work and undo the
work, name it in `onemeg.json`, and weigh again (`measuring.md`). Jot's is
`example-app/task.ps1`: it finds the window from `ONEMEG_PID` and sends
text straight to the text box, so it needs no keyboard, no mouse and no
focus, and runs the same in CI as on a desk.
