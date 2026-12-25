# Jot

The onemeg example app: a scratchpad that saves itself.

One window, one text box. Whatever you type is written to
`%APPDATA%\Jot\jot.txt` shortly after you stop typing and again when you
close the window.

- **Ctrl+T** keeps the window on top of others. Again to release it.
- **Ctrl+A** selects everything.
- `jot notes.txt` keeps the note in that file instead.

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
onemeg weigh target\release\jot.exe -- scratch.txt
```

Run it from this folder. `onemeg.json` here puts Jot in the utility class
and names `task.ps1` as its work: a 100 KB note is pasted in, Jot saves it,
and the note is deleted again. The scale then reports the most memory Jot
held, what it kept afterwards and the longest its window stopped answering.

Give it a scratch file as above. The task replaces whatever is in the box,
and Jot saves what is in the box.

## Where it runs out

Jot is a scratchpad, and its class is sized for that. Paste in ten times
the load (`task.ps1 -Kilobytes 1000`) and it goes over on two readings: the
system text box it is built on re-wraps the whole note on its window's
thread, and it keeps a copy of deleted text for undo. An editor for large
files needs a different design: its own text storage, and only the visible
lines laid out (`../references/discipline.md`).

Needs Windows 10 version 1703 or newer.
