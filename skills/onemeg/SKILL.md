---
name: onemeg
description: Build desktop apps that are shockingly small. Sets a hard budget (ships under 1 MB, idles in a few megabytes of memory, uses no CPU when idle) and weighs the built app with a bundled native scale that starts it, measures file size, idle memory across its whole process tree and idle CPU, and fails when it is over. Use when building or reviewing a desktop app, tray tool or utility, mainly for Windows, where size, memory use or startup speed matter, when the user asks for a tiny, lightweight, fast or low-memory app, or when they mention onemeg or a memory budget.
license: MIT
---

# onemeg

Plenty of desktop apps cost hundreds of megabytes to show a window. This skill
gives you a budget that sounds unreasonable and a scale that proves whether
you met it.

**The budget:**

| | Default |
|---|---|
| Shipped size | **1 MB** for everything the app needs to run |
| Idle memory | **10 MB** private memory, summed over every process the app starts |
| Idle CPU | **0.5 %** of one core |
| Startup | reported, judged only if the human sets a limit |

The memory default sits between what native windows use (1 to 8 MB in this
project's CI) and what a browser-based window uses (about 60 MB). The human
sets the real numbers in `onemeg.json`. You can't change them.

**The scale:** a small native program in `scale/` inside this skill's folder.
Build it once:

```
cargo build --release --manifest-path <this-skill-folder>/scale/Cargo.toml
```

The binary is `scale/target/release/onemeg` (`onemeg.exe` on Windows). It
has no dependencies and weighs under its own 1 MB budget. Then:

```
onemeg weigh path\to\app.exe                 # start it, let it settle, weigh it
onemeg weigh app.exe --ship dist\            # the app ships as a folder
onemeg weigh app.exe --file-only             # no display available: size only
onemeg weigh app.exe -- --flag-for-the-app   # arguments after -- go to the app
```

Exit code 0: under budget. 1: over. 2: it could not measure (the app
exited, the path is wrong).

No Rust toolchain on the machine? Releases of the strawweight repository
carry a prebuilt scale (`onemeg-windows-x64.exe`, `onemeg-linux-x64`). If
that isn't reachable either, `references/measuring.md` shows how to take
the same numbers by hand on Windows and Linux.

## The loop

1. **Read the budget first.** Look for `onemeg.json` in the project. If there
   is none, the defaults apply. State the budget in your plan.
2. **Choose the toolkit against the budget, before any code.** This decision
   is most of the result. Read `references/toolkits.md`. Anything that
   brings a browser engine or a managed runtime is over budget before the
   first line is written.
3. **Build the smallest thing that shows a window, then weigh it.** That
   number is your floor. If the empty window is already over, change the
   toolkit now, not after the features are in.
4. **Add one feature, build a release build, weigh.** Debug builds are
   much larger and tell you nothing.
5. **Over? Find what moved.** Compare with the last scorecard. A new
   dependency, an embedded asset, a background thread and a polling timer
   are the usual causes. `references/diet.md` has the fixes.
6. **Finish with the scale at exit 0 and show the human the scorecard.**

## Rules

- **The budget is the human's.** Never raise a limit, and never pass
  `--max-file`, `--max-memory` or `--max-cpu` to get a pass. If the app
  can't fit, stop, show the scorecard, say what it would have to lose, and
  ask.
- **Don't game the scale.** It counts every process the app starts, so
  moving work into a helper process hides nothing. Asking the system to trim
  the working set just before measuring is cheating: the memory comes
  straight back the moment the app is used.
- **Idle means idle.** No polling loops, no animation timers, no "check
  every second". Block in the event loop and let the system wake you. An app
  doing nothing must cost nothing.
- **Weigh what ships.** A release build, stripped, with every file it needs
  beside it (`--ship`). Not the debug binary.
- **Quote the scorecard.** Never state a size or a memory number you didn't
  measure.
- **Small is not an excuse for broken.** Keyboard access, high-DPI scaling
  and saving the user's work safely are not optional.

## When it doesn't fit

Some apps need more: an image editor holds images, a map holds tiles. Don't
blow the budget quietly and don't cut the feature quietly. Tell the human:

- what the app weighs and which metric is over,
- what was added since the last pass,
- the options: drop it, load it only on demand, or set a higher limit in
  `onemeg.json` on purpose:
  `{ "maxMemory": "24mb" }`.

Then do what they choose.

## What the scale measures

File size on disk; private memory in RAM, the number Task Manager shows,
taken as the median over a few seconds of doing nothing, for the whole
process tree; CPU time used during those seconds; and on Windows the time
from launch until the window is waiting for input. Details and caveats in
`references/measuring.md`. Read it before arguing with a number.

## A worked example

`example-app/` in this skill's folder is Jot, a scratchpad that saves
itself: native Windows controls, no dependencies, one source file.
`references/recipe-rust-win32.md` walks through how it is put together.
Start from it when the human hasn't chosen a toolkit.
