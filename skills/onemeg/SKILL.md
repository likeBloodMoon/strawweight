---
name: onemeg
description: Build desktop apps the way programs were built when memory was scarce, small at rest, small at work, and never frozen, to limits the user picks. Asks for a weight class (from a 1 MB utility to a large studio editor) or the user's own numbers before building, then weighs the built app with a bundled native scale - file size, memory at rest, peak, memory it fails to give back, idle CPU, startup and window freezes, across its whole process tree - and fails when anything is over. Use when building or reviewing a desktop app, tray tool, editor, viewer or utility, mainly for Windows, where size, memory use, smoothness or startup speed matter, when the user asks for a tiny, lightweight, fast, low-memory or old-school efficient app, or when they mention onemeg, a memory budget or a weight class.
license: MIT
---

# onemeg

Programs used to run in a few megabytes because they had to. Every byte was
planned, memory was handed back the moment a document closed, and the
window always answered. Nothing about that stopped working. This skill
gives you the method, a limit and a scale that proves whether you met it.

**The limits are the human's.** They pick the weight class that fits the app,
or give numbers of their own:

| Class | For | Ships at | At rest | Peak | Kept | Startup |
|---|---|---|---|---|---|---|
| **utility** (default) | tray tools, scratchpads, single-purpose windows | 1 MB | 10 MB | 20 MB | 1 MB | 300 ms |
| **document** | editors, viewers, file managers, search tools | 32 MB | 25 MB | 64 MB | 4 MB | 600 ms |
| **media** | picture, audio and video programs | 96 MB | 25 MB | 150 MB | 8 MB | 600 ms |
| **studio** | large editors: drawing, sound, 3D, code | 750 MB | 300 MB | 750 MB | 32 MB | 1000 ms |
| **their own** | anything else | any | any | follows | any | any |

In every class: idle CPU under 0.5 % of one core, no freeze over 100 ms.

- **At rest:** private memory with nothing loaded, summed over every
  process the app starts.
- **Peak:** the most it holds at any moment while it works.
- **Kept:** what it still holds after the work is undone. Close the
  document and the memory comes back.
- **Freeze:** the longest its window went without answering.

The class limits come from weighing real programs in this project's CI
(`references/classes.md`).

**The scale:** a small native program in `scale/` inside this skill's folder.
Build it once:

```
cargo build --release --manifest-path <this-skill-folder>/scale/Cargo.toml
```

The binary is `scale/target/release/onemeg` (`onemeg.exe` on Windows). It
has no dependencies and weighs under its own 1 MB budget. Then:

```
onemeg weigh path\to\app.exe                 # start it, let it settle, weigh it at rest
onemeg weigh app.exe --task "<command>"      # and at work: peak, kept, freeze
onemeg weigh app.exe --class document        # judge against another class
onemeg weigh app.exe --ship dist\            # the app ships as a folder
onemeg weigh app.exe --file-only             # no display available: size only
onemeg weigh app.exe -- --flag-for-the-app   # arguments after -- go to the app
onemeg weigh app.exe --save last.json        # keep the result, and next time
onemeg weigh app.exe --compare last.json     # see what each reading gained
onemeg classes                               # the table above
```

Exit code 0: under budget. 1: over. 2: it could not measure (the app
exited, the path is wrong).

No Rust toolchain on the machine? Check the strawweight repository's
releases for a prebuilt scale (`onemeg-windows-x64.exe`,
`onemeg-linux-x64`). If there is none, `references/measuring.md` shows how
to take the same numbers by hand on Windows and Linux.

## Ask for the limits first

Settle this before you design anything. It decides the toolkit, and a
toolkit is the one thing you can't change later.

1. **Is it already decided?** An `onemeg.json` in the project holds the
   limits. So does the request itself, if it names a class or a number
   ("under 50 MB of memory"). Then don't ask. Say what you are working to,
   and if it was only in the request, write it down as in step 3.
2. **If not, ask one question.** Use your question tool if you have one.
   Offer the classes that suit this app, put the one you would pick first
   and say why, and say that numbers of their own are fine. Put it in terms
   of what they get, for example:

   > How big may this app get?
   > - **Document class** (I'd pick this, it opens large files): up to
   >   32 MB to download and 25 MB of memory
   > - **Utility class**: 1 MB to download, 10 MB of memory. It would have
   >   to do without previews
   > - **Studio class**: 750 MB and 300 MB, room for a heavy toolkit
   > - Or give me your own limit, for example "at most 100 MB of memory"

   Recommend what fits the app, not the smallest class. If a class rules
   something out that they asked for, such as a browser-based window, say
   so in the question.
3. **Write the answer to `onemeg.json`** in the project folder:

   ```json
   { "class": "document" }
   ```

   Their own numbers go beside the class that comes closest and win over it:
   `{ "class": "document", "maxMemory": "100mb" }`. The peak limit rises with
   the memory unless they set it. The other limits stay those of the class,
   so read them back to the human if one of them will be in the way. If
   they named a span, the upper number is the limit.
4. **Nobody there to ask?** Work to the smallest class that suits the app
   and say in your report that you chose it. The scorecard says `default,
   nobody chose` until there is an `onemeg.json`.

From then on the limits change only when they say so.

## The loop

1. **State the class and any limits of their own in your plan.**
2. **Spend the budget on paper.** Write down what each part of the app may
   hold at rest and at its busiest, and what happens to that memory when
   the work is undone. `references/discipline.md` is the method. A part
   with no line in that table has nothing to spend.
3. **Choose the toolkit against the budget, before any code.** This
   decision is most of the result. Read `references/toolkits.md`. Anything
   that brings a browser engine is over the utility, document and media
   classes before the first line is written.
4. **Build the smallest thing that shows a window, then weigh it.** That
   number is your floor. If the empty window is already over, change the
   toolkit now, not after the features are in.
5. **Write the task.** A script that makes the app do the heaviest thing it
   is built for and then undo it: open the big file and close it, fill the
   list and clear it. Save it beside the app and name it in `onemeg.json`.
   `references/measuring.md` has the rules; `example-app/task.ps1` is one
   that works. Without a task the scale can only see the app doing nothing.
6. **Add one feature, build a release build, weigh with the task.** Debug
   builds are much larger and tell you nothing.
7. **Over? Find what moved.** Weigh with `--save` and `--compare` from the
   start, and each scorecard shows what the last change cost. Under a roomy
   class that is the only sign an app is growing. Then go to the
   matching part of `references/discipline.md`: peak means the app holds
   more than it shows, kept means something isn't freed or a cache has no
   limit, freeze means slow work on the window's thread. For file size and
   memory at rest, `references/diet.md`.
8. **Finish with the scale at exit 0 and show the human the scorecard,**
   including what the task did and how big its load was.

## Rules

- **A limit is not a target.** In the studio class, an app that needs 40 MB
  should hold 40 MB.
- **The limits are the human's.** Never change the class, raise a limit or
  pass a `--max-…` flag to get a pass. If the app can't fit, stop, show the
  scorecard, say what it would have to lose, and ask.
- **Weigh it at work.** A pass at rest alone is half a result. If you can't
  script a task, say so and say which readings are missing.
- **Size the task honestly.** The load should be what the app is for, at
  the large end. Don't shrink it until the scorecard turns green. Say the
  size in your report.
- **Don't game the scale.** It counts every process the app starts, so
  moving work into a helper process hides nothing. Trimming the working set
  before a reading is cheating: the memory comes straight back the moment
  the app is used. So is doing the work after the task has ended.
- **Give memory back.** When a document closes, everything it brought goes
  with it. Every cache and every history has a size limit.
- **The window always answers.** No slow work on the thread that owns the
  window. Slice it or move it to a worker.
- **Idle means idle.** No polling loops, no animation timers, no "check
  every second". Block in the event loop and let the system wake you.
- **Weigh what ships.** A release build, stripped, with every file it needs
  beside it (`--ship`). Not the debug binary.
- **Quote the scorecard.** Never state a size, a memory number or a time
  you didn't measure.
- **Not checked is not passed.** A line that says `not checked` names a
  limit nothing was held against, with the reason. Pass it on in your
  report. On Linux that is always freeze and startup.
- **A task cleans up after itself.** If the scorecard says the task left a
  process running, fix the task so it waits for what it starts.
- **Small is not an excuse for broken.** Keyboard access, high-DPI scaling,
  undo and saving the user's work safely are not optional.

## When it doesn't fit

Some apps need more than their class. Don't blow the budget quietly and
don't cut the feature quietly. Tell the human:

- what the app weighs and which reading is over,
- what was added since the last pass,
- the options: drop it, load it only on demand, move up a class (the
  scorecard's `fits:` line names the lightest one that would hold the app as
  it is), or set one higher limit in `onemeg.json` on purpose:
  `{ "class": "document", "maxPeak": "128mb" }`.

Then do what they choose.

## What the scale measures

At rest: file size on disk; private memory in RAM, the number Task Manager
shows, as the median over a few seconds of doing nothing, for the whole
process tree; CPU time used in those seconds; and on Windows the time from
launch until the window is waiting for input.

At work, when given a task: the highest that memory reached, how much more
the app holds once it has gone quiet again, and on Windows the longest any
of its windows took to answer a message.

Details and caveats in `references/measuring.md`. Read it before arguing
with a number.

## Two worked examples

Both are in this skill's folder: native Windows calls, no dependencies, one
source file each, with the task that weighs them at work.

- `example-app/` is **Jot**, a scratchpad that saves itself, in the utility
  class. Its task pastes in a long note, lets Jot save it and deletes it.
  `references/recipe-rust-win32.md` walks through how it is put together.
  Start from it when the human hasn't chosen a toolkit.
- `example-viewer/` is **Scroll**, a viewer for text files of any size, in
  the document class. Its task opens a 1 GB log, reads it from end to end
  and closes it. Read its source when the app has to handle something
  larger than its memory budget: it shows a moving view onto a file, a
  sparse index, work done in slices between messages, and a dialog loaded
  on first use.
