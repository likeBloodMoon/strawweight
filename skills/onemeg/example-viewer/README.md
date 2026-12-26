# Scroll

A viewer for text files of any size. Open a log of a gigabyte or ten and it
is on screen at once, in a couple of megabytes of memory.

It is the onemeg example for the **document class**, and it is here to show
the old discipline at work. One source file, no dependencies.

- `scroll <file>` opens a file. If a Scroll window is already open, the file
  opens there.
- **Ctrl+O** opens a file, **Ctrl+W** closes it, **F5** reloads it.
- Arrows, Page Up, Page Down, Home, End and the mouse wheel move through it.
  Left and Right move sideways.

## How it stays small

Each of these is a section of [`../references/discipline.md`](../references/discipline.md).

- **It holds what is on screen, not what is on disk.** The file is never
  read into memory. Scroll looks at it through a window a few megabytes
  wide and moves the window when you scroll. The system pages the bytes in
  as they are read and is free to drop them again.
- **Small data.** It remembers where every 256th line starts, as one
  number each. Ten million lines cost a few hundred kilobytes. To draw a
  row it starts from the nearest remembered line and walks forward.
- **It never freezes.** Finding the line breaks in a gigabyte takes a
  while. Scroll does it four milliseconds at a time, and handles every
  waiting key press and repaint in between. You can read and scroll while
  the count is still running.
- **It gives memory back.** Closing the file drops the view, the file and
  the list of line starts in one go.
- **It loads on first use.** The system's file dialog is loaded when you
  press Ctrl+O and let go when the dialog closes. Until then it costs
  nothing.

<!-- dialog:start -->
  Measured in CI: with a 1 GB log open Scroll holds 2.07 MB. Open the
  system's file dialog once and close it again, and it holds 6.41 MB. The
  dialog's own libraries stay behind, which is why they are not loaded
  before they are asked for.
<!-- dialog:end -->
- **It knows its limit.** A line longer than 64 KB is shown as several
  lines. Without that rule, a file with no line breaks would have to be
  read to its end to draw one row.

## Build and weigh

```
cargo build --release
node ..\..\..\scripts\make-big-log.mjs big.log 1024
onemeg weigh target\release\scroll.exe --task "powershell -NoProfile -ExecutionPolicy Bypass -File task.ps1 -File big.log"
```

Run it from this folder. `onemeg.json` here puts Scroll in the document
class. `task.ps1` opens the log in the running window, pages through it
while the lines are still being counted, jumps to the end and back, and
closes the file. The scale reports the most memory Scroll held, what it
kept after the file was closed, and the longest its window went without
answering.

## What it leaves out

- It shows text as UTF-8. Other encodings are not detected.
- It does not follow a file that is still growing; F5 reloads.
- No search and no drag and drop. Drag and drop needs the system's shell
  library loaded from the start, for something the command line and Ctrl+O
  already do.
- One window. A second `scroll` hands its file to the first and exits.

Needs Windows 10 version 1703 or newer.
