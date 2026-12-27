<p align="center">
  <img src="assets/hero.svg" width="100%" alt="strawweight: software the way it was built when every byte counted. Skills teach your coding agent how. A scale checks.">
</p>

<p align="center">
  <a href="https://github.com/likeBloodMoon/strawweight/actions/workflows/ci.yml"><img src="https://github.com/likeBloodMoon/strawweight/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-blue" alt="MIT licence"></a>
  <img src="https://img.shields.io/badge/dependencies-none-brightgreen" alt="No dependencies">
</p>

Programs once ran in a few megabytes because they had to. Every byte was
planned, memory went back the moment a document closed, and the window
always answered. Then memory got cheap and the habits went. Coding agents
learned from what came after, so ask one for a small desktop tool and you
tend to get a browser wrapped in a window.

**strawweight gives your agent the old habits, and a scale that checks the
result.** It is two [agent skills](https://github.com/agentskills/agentskills).
Each teaches the agent how software was built when resources were scarce,
asks you how big the result may be, and comes with a real program that weighs
what was built and fails the build when it is over.

<!-- headline:start -->
Jot, the example app in this repo, idles at **1.21 MB**. An empty Electron window idles at **60.25 MB**.
<!-- headline:end -->

<!-- scroll:start -->
Scroll, the other example, opens a 1 GB log of 10.7 million lines and never holds more than **2.09 MB**. While it counts those lines its window never takes longer than 4 ms to answer.
<!-- scroll:end -->

<p align="center">
  <img src="assets/memory-comparison.svg" width="760" alt="Bar chart of idle memory: Jot is the smallest bar, Notepad, Windows Forms and Paint are small, Electron and WebView2 are about fifty times longer.">
</p>

## You pick the limit

Small is the default, not the rule. Before it designs anything, the agent asks
you one question: how heavy may this get? You pick a range or give any number,
and it writes your answer into the project.

**Websites** (onebar), per page on first load:

| Range | Per page | Requests | Download on slow 4G | For |
|---|---|---|---|---|
| **1 bar** (default) | 100 kB | 10 | 0.5 s | text, drawings, a photo or two: shops, menus, landing pages |
| **2 bars** | 300 kB | 20 | 1.5 s | several photos: portfolios, blogs, product pages |
| **3 bars** | 1 MB | 40 | 5 s | many photos or real behaviour: galleries, stores, small web apps |
| **4 bars** | 2.5 MB | 75 | 12.5 s | large web apps, maps, video; about what a home page weighs today |

**Desktop apps** (onemeg):

| Class | For | Ships at | At rest | Peak | Kept | Startup |
|---|---|---|---|---|---|---|
| **utility** (default) | tray tools, scratchpads, single-purpose windows | 1 MB | 10 MB | 20 MB | 1 MB | 300 ms |
| **document** | editors, viewers, file managers, search tools | 32 MB | 25 MB | 64 MB | 4 MB | 600 ms |
| **media** | picture, audio and video programs | 96 MB | 25 MB | 150 MB | 8 MB | 600 ms |
| **studio** | large editors: drawing, sound, 3D, code | 750 MB | 300 MB | 750 MB | 32 MB | 1000 ms |

**Or your own number**, in `onebar.json` or `onemeg.json`:

```json
{ "budget": "450kb" }
```

```json
{ "class": "document", "maxMemory": "100mb" }
```

What belongs to the number moves with it. A page allowed 450 kB also gets 40
requests, and an app allowed more memory at rest gets as much more at its
peak. One heavy page can have its own limit while the rest stay light.

When something is over, the scorecard says which range would hold it as it is,
so the agent comes back to you with a real choice instead of a dead end.
[How the ranges were set](skills/onebar/references/ranges.md) ·
[How the classes were set](skills/onemeg/references/classes.md)

## What the agent is taught

The method is older than most of the tools we build with. The skill writes
it down for the agent as a chapter,
[The old discipline](skills/onemeg/references/discipline.md):

| Habit | In practice |
|---|---|
| **Budget first, design second** | Settle the limit and write down what each part may hold before the first line |
| **Hold what is on screen, not what is on disk** | Draw forty rows of a million; look at a file through a window instead of reading it in |
| **Stream, don't slurp** | Work through a file in fixed-size pieces, so peak memory doesn't depend on its size |
| **One copy of everything** | Count the copies of the user's data and keep one |
| **Load on first use** | A dialog nobody opened costs nothing |
| **Give it back** | Closing a document returns the memory; every cache and history has a limit |
| **Never freeze** | Long work in slices of a few milliseconds, so the window always answers |
| **Idle is idle** | No polling, no timer that runs while nothing moves |

Then the scale checks each of them with a number.

## The two skills

| | For | Limits | Scale |
|---|---|---|---|
| **onemeg** | Desktop apps | Size on disk, memory at rest, peak memory at work, what it keeps afterwards, idle CPU, startup, and how long its window may stall | A small native program, no dependencies |
| **onebar** | Web pages | Weight and requests on first load, and nothing from other servers | Plain Node, no dependencies. It can also open the page in the Chrome or Edge you already have |

## How it works

1. **You own the limit.** The agent asks for it once, before it designs
   anything, and writes down what you say. After that it is told it may never
   raise it, add exceptions or look for a way round. If nobody chose, the
   defaults apply and the scorecard says so.
2. **The agent builds to it.** Each skill is a short set of instructions,
   the techniques and worked examples: plan the weight before writing
   code, weigh after every change that could add some, fix the heaviest
   thing first.
3. **The scale has the last word.** It exits 0 when everything fits, 1 when
   something is over and 2 when it could not measure, so it drops straight
   into CI.

## What the scale says

<p align="center"><img src="assets/scorecards/onemeg-scroll.svg" width="780" alt="onemeg scorecard for Scroll on Windows, weighed while it opens and reads a 1 GB log: every reading passes the document class."></p>

<p align="center"><img src="assets/scorecards/onemeg-jot.svg" width="780" alt="onemeg scorecard for Jot on Windows, weighed at rest and at work: file, memory, peak, kept, idle CPU, freeze and startup all pass the utility class."></p>

<p align="center"><img src="assets/scorecards/onemeg-jot-overload.svg" width="780" alt="onemeg scorecard for Jot given ten times the note it is built for: over the utility class on kept memory and on freeze."></p>

<p align="center"><img src="assets/scorecards/onemeg-electron.svg" width="780" alt="onemeg scorecard for an empty Electron window on Windows, judged against the utility class."></p>

<p align="center"><img src="assets/scorecards/onebar-pass.svg" width="780" alt="onebar scorecard for the example site: three pages at about 22 kB each, all under the 100 kB budget."></p>

<p align="center"><img src="assets/scorecards/onebar-over.svg" width="780" alt="onebar scorecard for a test page with a 412 kB image, a 96 kB script and a 48 kB stylesheet: 556 kB, over the 100 kB budget."></p>

The first four are programs weighed on GitHub's Windows machine: the two
example apps in this repository at work, one of them again with ten times
the load it is built for, and an empty Electron window. The last two are
the example site and a test page that carries a 412 kB image, a 96 kB
script and a 48 kB stylesheet.

In a terminal the same scorecard prints as plain text:

```
onebar · 1 bar · budget 100.0 kB per page · 10 requests · text as gzip

  PASS  /find-us.html    22.2 kB  [####................]   4 req
  PASS  /index.html      22.9 kB  [#####...............]   4 req
  PASS  /menu.html       22.1 kB  [####................]   4 req

3 pages, all under budget
```

## Jot next to the same window built other ways

Jot is the example app that ships with the onemeg skill: a scratchpad that
loads, edits and saves text. The other rows are an empty window in common
toolkits and two programs that come with Windows. Nothing here was measured
on a developer's PC.

<!-- comparison:start -->
| Program | Shipped size | Idle memory | Processes |
|---|---|---|---|
| **Jot (native controls)** | **136 KB** | **1.21 MB** | 1 |
| Notepad, as shipped on that machine | 352 KB | 2.03 MB | 1 |
| Empty Windows Forms window (.NET, runtime not counted) | 177 KB | 5.02 MB | 1 |
| Paint, as shipped on that machine | 856 KB | 7.77 MB | 1 |
| Empty window hosting the system web view (WebView2) | 2.32 MB | 59.68 MB | 7 |
| Empty Electron window | 358 MB | 60.25 MB | 4 |

An empty Electron window uses about 50 times the memory of Jot and ships at
about 2,700 times the size. The web view shell is 2.32 MB on disk and
59.68 MB in memory across 7 processes, because those processes are a
browser. onemeg counts every process an app starts, so that can't hide.

Measured in [this CI run](https://github.com/likeBloodMoon/strawweight/actions/runs/52172132454) on GitHub's `windows-latest` machine.
<!-- comparison:end -->

The two browser-based rows trade places from run to run; both stay near
60 MB. The baselines are in [`baselines/`](baselines) and are rebuilt and
weighed on every change.

## Small at work, not only at rest

An empty window that is small proves little. Programs written when a whole
computer had a few megabytes stayed small while they worked, handed memory
back when a document closed, and never left you looking at a frozen window.
onemeg weighs for that. Give it a task, a script that makes the app do its
real work and then undo it, and it adds three readings:

| Reading | What it is | What going over means |
|---|---|---|
| **peak** | the most memory the app held at any moment | it holds more than it shows |
| **kept** | what it still holds after the work is undone | something isn't freed, or a cache has no limit |
| **freeze** | the longest its window went without answering | slow work on the window's own thread |

<!-- atwork:start -->
Pasting in a 100 KB note, saving it and deleting it again takes Jot from 1.21 MB to a peak of **1.67 MB**. Afterwards it holds 476 KB more than before, and its window never took longer than 21 ms to answer. Given ten times that note, it keeps 4.05 MB and its window stalls for 171 ms: over its class on both, and the scale says so.
<!-- atwork:end -->

The skill teaches the agent the techniques that keep those three low: hold
what is on screen and not what is on disk, stream instead of loading whole
files, one copy of everything, load on first use, cap every cache, slice
long work so the window always answers.
[The old discipline](skills/onemeg/references/discipline.md) is the chapter.

## Where the class limits come from

They are not guesses. CI weighs real programs at work, most of them known for
staying small, and each limit is a round number with room above the heaviest
of them in its class. In every class, idle CPU stays under 0.5 % of one core
and no freeze lasts over 100 ms.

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

Kept and freeze need a program's work to be driven from a script without
touching its window, which was possible for the rows that show them. The
kept limits of the media and studio classes have no reading behind them yet.
[How the classes were set](skills/onemeg/references/classes.md).

## With and without the skill

One brief for a small café website went to two agents. One used onebar, the
other was told nothing about weight. Measured in a real browser on a phone
screen:

| Page | With onebar | Without |
|---|---:|---:|
| Home | 80.9 kB | 269.3 kB |
| Menu | 21.5 kB | 185.1 kB |
| Gallery | 82.5 kB | 282.7 kB |
| Visit | 22.2 kB | 134.6 kB |

The two sites look alike and took about the same time to build. It is one
run of each, so an example and not a statistic.
[Pictures, both scorecards, the brief and the caveats](comparisons/onebar-cafe/README.md).

## Install

**Claude Code**

```
/plugin marketplace add likeBloodMoon/strawweight
/plugin install strawweight@strawweight
```

**Any agent that reads `SKILL.md`** (Codex, Cursor, Gemini CLI, Copilot and others)

```
npx skills add likeBloodMoon/strawweight --skill onebar
npx skills add likeBloodMoon/strawweight --skill onemeg
```

**By hand:** copy `skills/onebar` or `skills/onemeg` into your agent's
skills folder.

Then ask for what you want: "make a tray clock for Windows, use onemeg", or
"build me a site for my bike shop, use onebar".

## Use the scales on their own

You don't need an agent to weigh things.

```
# every page of a built site
node skills/onebar/scripts/weigh.mjs dist/

# held to 2 bars, or to a number of your own
node skills/onebar/scripts/weigh.mjs dist/ --bars 2
node skills/onebar/scripts/weigh.mjs dist/ --budget 450kb

# opened in a real browser, so what scripts load is counted too
node skills/onebar/scripts/weigh.mjs dist/ --browser

# one live page, by the bytes the server really sends
node skills/onebar/scripts/weigh.mjs https://example.com/

# a desktop app: start it, let it settle, weigh it and everything it starts
cargo build --release --manifest-path skills/onemeg/scale/Cargo.toml
skills/onemeg/scale/target/release/onemeg weigh path/to/app.exe

# the same app at work, judged as a document app
skills/onemeg/scale/target/release/onemeg weigh path/to/app.exe --class document --task "powershell -File open-and-close.ps1"
```

On either one, `--save last.json` keeps the result and `--compare last.json`
shows what each page or reading gained since. Under a roomy limit that is how
you notice something growing before it is over. `--json` gives a
machine-readable report and `--help` lists the rest.

The limits can live in a file next to the project, so nobody has to type
them. `onebar.json`, with one heavier page:

```json
{ "bars": 1, "pages": { "/gallery.html": { "bars": 3 } } }
```

`onemeg.json`, with the work the app is weighed at and one limit of its own:

```json
{ "class": "document", "task": "powershell -File open-and-close.ps1", "maxPeak": "128mb" }
```

## What gets counted

**onebar** reads each built HTML page and follows what a browser would
request on first load: stylesheets, their imports and fonts, scripts and
module imports, images, posters, icons. Text is counted gzipped, images and
fonts as they are. `srcset`, `<picture>` and media queries are resolved for
a 360 px wide, 2x phone. Lazy-loaded images are listed but not counted.
Requests to other servers fail the page by default. With `--browser` it opens
the page in Chrome or Edge on a phone-sized screen and counts everything that
arrives before anyone touches it.
[Full detail](skills/onebar/references/how-weight-is-counted.md).

**onemeg** starts the app, waits until it has gone quiet, then samples for
a few seconds while nobody touches it. Memory is private memory in RAM, the
number Task Manager shows, summed over every process the app started, so a
web view or helper process can't hide. Given a task, it runs it while
watching the app, waits for quiet again and weighs what is left; on Windows
it also times how long each window takes to answer. It runs on Windows and
Linux.
[Full detail](skills/onemeg/references/measuring.md).

### What the scales don't see

Neither scale passes a thing it didn't look at. Each one says so on the
scorecard instead.

- **Reading files is not running a page.** Without `--browser`, onebar can't
  see what a script fetches once it runs. It reads every script for the ways
  it can ask for more and marks such a page with a warning, so its weight is
  known to be a lower bound. `--browser` weighs those pages in full.
- **Nobody clicks.** With or without a browser, what loads after a tap or a
  scroll is not in the number.
- **onemeg times windows on Windows only.** On Linux it measures file,
  memory, peak, kept and idle CPU; the freeze and startup limits are listed
  as `not checked` on every run.
- **Memory is counted by the system it runs on.** Windows and Linux both
  report the memory that is the app's alone, but not by the same rules.
  Compare an app with itself or with others weighed on the same system.
  [The table](skills/onemeg/references/measuring.md#what-each-system-measures)
  has both.

## The examples

Each skill carries worked examples the agent can study.

<p align="center"><img src="assets/scroll.png" width="780" alt="Scroll showing the last lines of a 1 GB log file; the title bar reads big.log, 1.00 GB, 10,726,589 lines."></p>

- [`skills/onemeg/example-viewer`](skills/onemeg/example-viewer): Scroll,
  a viewer for text files of any size. It looks at the file through a
  moving window instead of reading it in, remembers where every 256th line
  starts, and counts lines a few milliseconds at a time so the window
  always answers. The picture above was taken on the CI machine with a
  1 GB log open.
- [`skills/onemeg/example-app`](skills/onemeg/example-app): Jot, a
  scratchpad that saves itself, written against the controls Windows
  already has loaded.
- [`skills/onebar/example-site`](skills/onebar/example-site): three pages
  for a made-up espresso bar, with a web font, illustration, dark mode and a
  little script. Each page weighs about 22 kB and makes 4 requests. The
  screenshot below is heavier than the page it shows.

Both apps are one source file with no dependencies, and each comes with the
task script that weighs it at work.

<p align="center"><img src="assets/example-site.jpg" width="780" alt="The example site: a page for a made-up espresso bar with a large serif headline and an illustrated mountain valley at dusk."></p>

## Why "strawweight"

It is the lightest weight class in boxing, and to fight in it you have to
make weight. The weigh-in is not a suggestion.

The name was chosen before the weight classes were. It fits better now.

## Status

Version 0.1. Both scales are tested on Linux and Windows on every change. On
Windows a stand-in window that stalls or spins on purpose proves the freeze
and idle CPU readings, and both example apps are weighed at work. Every weight,
size, time and memory figure for a program or page here was measured in this
repository's own tests and CI runs. The download times beside the ranges are
arithmetic, and what a home page weighs today is the HTTP Archive's figure.

What's next is in [ROADMAP.md](ROADMAP.md). How to help is in
[CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT. The example site includes the Fraunces typeface under the SIL Open Font
License; see `skills/onebar/example-site/fonts/OFL.txt`.
