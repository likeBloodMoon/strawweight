# Jot

The onemeg example app: a scratchpad that saves itself.

One window, one text box. Whatever you type is written to
`%APPDATA%\Jot\jot.txt` shortly after you stop typing and again when you
close the window.

- **Ctrl+T** keeps the window on top of others. Again to release it.
- **Ctrl+A** selects everything.

## Why it is small

- It uses the text control Windows already has loaded for every program.
  There is no UI toolkit, no web view and no dependency in `Cargo.toml`.
- The message loop sleeps until there is something to do. The only timer is
  the save delay, and it is removed as soon as it fires.
- The release profile is tuned for size: `opt-level = "z"`, link-time
  optimisation, one codegen unit, `panic = "abort"`, symbols stripped.

## Build and weigh

```
cargo build --release
onemeg weigh target\release\jot.exe
```

Needs Windows 10 version 1703 or newer.
