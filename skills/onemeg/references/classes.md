# Weight classes

One number can't fit a tray clock and a file manager. A class is a full set
of limits for one kind of program. The human picks the class; you build to
it.

| Class | For | Ships at | At rest | Peak | Kept | Startup |
|---|---|---|---|---|---|---|
| **utility** (default) | tray tools, scratchpads, single-purpose windows | 1 MB | 10 MB | 20 MB | 1 MB | 300 ms |
| **document** | editors, viewers, file managers, search tools | 32 MB | 25 MB | 64 MB | 4 MB | 600 ms |
| **media** | picture, audio and video programs | 96 MB | 25 MB | 150 MB | 8 MB | 600 ms |
| **studio** | large editors: drawing, sound, 3D, code | 750 MB | 300 MB | 750 MB | 32 MB | 1000 ms |

In every class: idle CPU under 0.5 % of one core, and no freeze longer than
100 ms. An idle app must cost nothing and a window that stops answering is
felt the same whatever the app is for.

- **Ships at.** Everything the app needs to run.
- **At rest.** Private memory with the window open and nothing loaded.
- **Peak.** The most it holds at any moment: starting up, working, anything.
- **Kept.** How much more it still holds after its work than before it.
- **Startup.** Launch until the window is ready for input, on a warm
  start: a first start over the limit is tried again and the fastest counts.

`onemeg classes` prints this table.

## Picking one

Choose by what the app has to hold, not by how big you would like it to be.

- It shows a little state and reacts to the user: **utility**.
- It opens files or folders the user chose, of any size: **document**.
- It holds decoded pictures, sound or video: **media**.
- It is a large editor people work in all day, with a whole project open:
  **studio**.

If you're unsure, take the smaller class. Being over it is a useful finding;
passing a class that is too roomy teaches nothing. A roomy class is a choice
all the same, and if the human makes it, it is the right one.

Set it in `onemeg.json`:

```json
{ "class": "document" }
```

A single limit can be changed on purpose and wins over the class:

```json
{ "class": "document", "maxPeak": "128mb" }
```

That is the human's decision. Don't make it for them.

**The peak follows the memory at rest.** Raise `maxMemory` alone and the peak
limit goes up by as much, so the app keeps the same room to work in. Set
`maxPeak` too and yours is used. Nothing else follows: file size, kept
memory, idle CPU, freeze and startup stay those of the class until someone
sets them.

The first line of the scorecard says which class was used, which limits were
set by hand, and `default, nobody chose` when there was no choice at all.

## Where the numbers come from

The limits are not guesses. CI weighs real programs at work, most of them
known for staying small, and each limit is a round number with room above
the heaviest of them in its class. An app that matches the old guard passes.
One that is several times heavier does not.

<!-- oldguard:start -->
Each program open with nothing loaded, then holding a real document:

| Program | Ships at | At rest | Holding the document | Peak | Startup | The document |
|---|---|---|---|---|---|---|
| Notepad, as shipped on that machine | 352 KB | 2.11 MB |  | 2.48 MB | 50 ms |  |
| **utility class limit** | **1 MB** | **10 MB** | | **20 MB** | **300 ms** | |
| 7-Zip File Manager | 5.63 MB | 2.25 MB | 4.12 MB | 4.26 MB | 194 ms | a folder of 5,000 files |
| Notepad++ | 27.24 MB | 13.02 MB | 27.06 MB | 29.28 MB | 226 ms | a 5 MB text file |
| SumatraPDF | 19.35 MB | 3.41 MB | 6.78 MB | 10.39 MB | 117 ms | a 300-page PDF |
| **document class limit** | **32 MB** | **25 MB** | | **64 MB** | **600 ms** | |
| Paint, as shipped on that machine | 856 KB | 7.61 MB | 132 MB | 133 MB | 15 ms | a 12-megapixel picture |
| JPEGView | 10.33 MB |  | 39.97 MB | 39.97 MB | 12 ms | a 12-megapixel picture |
| MPC-HC | 71.39 MB | 5.12 MB |  | 5.16 MB | 50 ms |  |
| **media class limit** | **96 MB** | **25 MB** | | **150 MB** | **600 ms** | |
| Sublime Text | 70.09 MB | 40.41 MB | 52.89 MB | 54.64 MB | 40 ms | a 5 MB text file |
| Krita | 575 MB | 239 MB | 400 MB | 461 MB | 307 ms | a 12-megapixel picture |
| Inkscape | 636 MB | 105 MB | 559 MB | 559 MB | 205 ms | a drawing of 5,000 curves |
| **studio class limit** | **750 MB** | **300 MB** | | **750 MB** | **1000 ms** | |

And at work, where the work could be started and undone from a script:

| Program | The task | At rest | Peak | Kept | Longest freeze |
|---|---|---|---|---|---|
| Notepad | a 100 KB note pasted in, then deleted | 2.05 MB | 2.48 MB | 444 KB | 25 ms |
| **Jot**, this repo's example app | the same note, also saved to disk | 1.21 MB | 1.67 MB | 476 KB | 21 ms |
| **utility class limit** | | **10 MB** | **20 MB** | **1 MB** | **100 ms** |
| Notepad++ | a 5 MB text file opened, then closed | 13.18 MB | 29.08 MB | 2.14 MB | 13 ms |
| **document class limit** | | **25 MB** | **64 MB** | **4 MB** | **100 ms** |

Weighed in [this CI run](https://github.com/likeBloodMoon/strawweight/actions/runs/52172132454) on GitHub's `windows-latest` machine. Versions weighed: 7-Zip 26.06, Notepad++ 8.9.9.1, SumatraPDF 3.6.1, JPEGView 1.3.46, MPC-HC 2.8.7, Sublime Text 4.0.0.421500, Krita 5.3.4.1, Inkscape 1.4.4; all 64-bit.
<!-- oldguard:end -->

Reading the table:

- **At rest** is the program open with nothing loaded. **Holding the
  document** is the same program after opening the document named in the
  last column, and **peak** is the most it held on the way there.
- **Kept** and **freeze** need the program's work to be started and undone
  from a script, without touching its window by hand. That was possible for
  the rows that show them. The kept limits for the media and studio classes
  have no reading behind them yet. Media's is the document class's doubled,
  and studio's is about the same share of its peak as the others'.
- **The studio class** is not about the old guard. Its programs are large by
  any measure, and they are there so that a project of that kind has a limit
  too. An empty Electron window passes it.
- Audacity, REAPER and GIMP were tried for it and left out: each was held up
  by a question it asks on its first start, so no reading showed it at work.
- Everything (the file search tool) was weighed in two earlier runs and
  left out. Its memory is its index of every file on the machine, and it
  read 20.60 MB in [one run](https://github.com/likeBloodMoon/strawweight/actions/runs/51689695523)
  and 26.44 MB in [the next](https://github.com/likeBloodMoon/strawweight/actions/runs/51691116585):
  that says more about the machine than about the program.
- All of it was weighed on GitHub's Windows machine. Memory differs a
  little from one Windows version to the next, so treat each figure as one
  measurement, not a constant.

## A class of your own

If a project needs limits no class has, write the limits into `onemeg.json` one
by one. Weigh a program of the same kind that you consider well made first,
with the same document, and set the limits from what it does. That is the
method used here.
