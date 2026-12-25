# Weight classes

One number can't fit a tray clock and a file manager. A class is a full set
of limits for one kind of program. The human picks the class; you build to
it.

| Class | For | Ships at | At rest | Peak | Kept | Startup |
|---|---|---|---|---|---|---|
| **utility** (default) | tray tools, scratchpads, single-purpose windows | 1 MB | 10 MB | 20 MB | 1 MB | 300 ms |
| **document** | editors, viewers, file managers, search tools | 32 MB | 25 MB | 64 MB | 4 MB | 600 ms |
| **media** | picture, audio and video programs | 96 MB | 25 MB | 150 MB | 8 MB | 600 ms |

In every class: idle CPU under 0.5 % of one core, and no freeze longer than
100 ms. An idle app must cost nothing and a window that stops answering is
felt the same whatever the app is for.

- **Ships at.** Everything the app needs to run.
- **At rest.** Private memory with the window open and nothing loaded.
- **Peak.** The most it holds at any moment: starting up, working, anything.
- **Kept.** How much more it still holds after its work than before it.
- **Startup.** Launch until the window is ready for input.

`onemeg classes` prints this table.

## Picking one

Choose by what the app has to hold, not by how big you would like it to be.

- It shows a little state and reacts to the user: **utility**.
- It opens files or folders the user chose, of any size: **document**.
- It holds decoded pictures, sound or video: **media**.

If you're unsure, take the smaller class. Being over it is a useful finding;
passing a class that is too roomy teaches nothing.

Set it in `onemeg.json`:

```json
{ "class": "document" }
```

A single limit can be changed on purpose and wins over the class:

```json
{ "class": "document", "maxPeak": "128mb" }
```

That is the human's decision. Don't make it for them.

## Where the numbers come from

The limits are not guesses. CI weighs programs that are known for staying
small while doing real work, and each limit is a round number with room
above the heaviest of them in its class. An app that matches the old guard
passes. One that is several times heavier does not.

<!-- oldguard:start -->
The readings are filled in from CI by `scripts/update-readme.mjs`.
<!-- oldguard:end -->

Reading the table:

- **At rest** is the program open with nothing loaded. **Holding the
  document** is the same program after opening the document named in the
  last column, and **peak** is the most it held on the way there.
- **Kept** and **freeze** need the program's work to be started and undone
  from a script, without touching its window by hand. That was possible for
  the rows that show them. The kept limits for the media class have no
  reading behind them yet; they are the document class's figure doubled.
- Everything was weighed on GitHub's Windows machine. Memory differs a
  little from one Windows version to the next, so treat each figure as one
  measurement, not a constant.

## Changing a class for a project

If a project needs its own class, write the limits into `onemeg.json` one
by one. Weigh a program of the same kind that you consider well made first,
with the same document, and set the limits from what it does. That is the
method used here.
