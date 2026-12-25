# The diet

What to do when the file, the memory at rest, the idle CPU or the startup
time is over. Find what changed since the last pass first; these are the
usual causes. For peak, kept and freeze, which are about the app at work,
see `discipline.md`.

## File size

**Release profile (Rust).** In `Cargo.toml`:

```toml
[profile.release]
opt-level = "z"      # optimise for size
lto = true           # drop everything unused across crates
codegen-units = 1
panic = "abort"      # no unwinding tables
strip = true         # no symbols
```

**Dependencies.** Each one is code in your file. Before adding a crate, ask
what you need from it. Argument parsing, a little JSON, a date format, a
config file: for a small app these are tens of lines by hand and tens or
hundreds of kilobytes as a dependency. Find where the bytes are:

```
cargo install cargo-bloat
cargo bloat --release --crates
```

**Formatting and panics.** In very small Rust programs the formatting
machinery and panic messages are a visible share. `panic = "abort"` removes
most of it. Avoid `format!` in hot paths you could write as plain pushes
only if the scorecard says you need the bytes.

**Assets.** Don't embed fonts or images. Use the system font, system icons
and system cursors. If the app needs an icon, a small `.ico` with the sizes
Windows really uses is enough.

**C and C++.** `/O1` or `-Os`, link-time optimisation, strip symbols, and
check whether the C runtime is linked statically (larger file) or
dynamically (needs the runtime on the machine).

**Count everything that ships.** If the app needs DLLs, data files or a
runtime folder beside it, they are part of the size: `--ship <folder>`.

## Idle memory

**Use what is already loaded.** System controls and system DLLs are shared
by every process; they barely count as your private memory. Your own
renderer does.

**Don't hold data you aren't showing.** Read files as streams. Don't keep
the file's bytes and a decoded copy and a display copy. Free what the
current view doesn't need.

**No caches by default.** A cache is memory spent on a guess. Add one when a
measurement shows the need.

**Load late.** Anything used by one feature loads when that feature is
first used: a dialog, a parser, a lookup table.

**Threads.** Each thread reserves a stack and commits part of it. A small
app needs one thread, and a second only for work that would freeze the
window. No thread pools, no async runtime, for something that reads a file
now and then.

**Window size and pixel buffers.** If you draw into your own bitmap, it is
width × height × 4 bytes, per buffer. A maximised window on a large screen
is tens of megabytes. Let the system paint where it can.

## Idle CPU

**Block, don't poll.** The event loop should sleep in `GetMessage` (or the
toolkit's equivalent) until the system has something for it.

**Timers.** A timer that fires while nothing is happening is a failure.
Start it when it is needed, stop it when it fires. To notice a file
changing, ask the system to tell you (`ReadDirectoryChangesW`, `inotify`)
instead of looking every second.

**Animation.** Run it while something moves, then stop the clock.

**Redraw on change.** Never repaint on a fixed frame rate. Toolkits that do
so by default have a setting for it; find it first.

## Startup

**Show the window, then work.** Create and show the window before reading
files, scanning folders or touching the network. Fill it in afterwards.

**No work before `main`.** Large static tables, global constructors and
eager initialisation all run before the first pixel.

## When the floor is too high

If the empty window is already over its class, nothing above will fix it.
The toolkit is the problem. Go back to `toolkits.md`.
