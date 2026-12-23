# strawweight

**Give your coding agent a hard budget and a scale. Over budget, the build fails.**

Coding agents build heavy by default. Ask for a landing page and you tend to get a
framework, three fonts and a megabyte of JavaScript. Ask for a small desktop
tool and you tend to get a browser wrapped in a window. Nothing stops them, because
nothing is measuring.

Strawweight is the lightest weight class in boxing, and to fight in it you
have to make weight. This repository is two
[agent skills](https://github.com/agentskills/agentskills) that hold your
agent to the same rule, each with a real scale behind it:

| Skill | Budget | Scale |
|---|---|---|
| **onebar** | Web pages that load on one bar of signal: **100 kB and 10 requests per page**, nothing from other servers | One Node file, no dependencies |
| **onemeg** | Desktop apps that are shockingly small: **1 MB on disk, a few MB of memory when idle, no idle CPU** | A small native program, no dependencies |

The skill tells the agent how to work to a budget. The scale decides whether
it did. The budget belongs to you: the agent is told it may never raise it.

## What it looks like

onebar weighing the example site in this repository:

```
onebar · budget 100.0 kB per page · 10 requests · text as gzip

  PASS  /find-us.html    22.2 kB  ████░░░░░░░░░░░░░░░░    4 req
  PASS  /index.html      22.9 kB  █████░░░░░░░░░░░░░░░    4 req
  PASS  /menu.html       22.1 kB  ████░░░░░░░░░░░░░░░░    4 req

3 pages, all under budget
```

And a page that didn't make it:

```
  OVER  /index.html   150.0 kB  ████████████████████▶   2 req
           150.0 kB  /big.webp
               20 B  /index.html
        ✗ 150.0 kB is 50.0 kB over the 100.0 kB budget

1 of 1 page over budget
```

onemeg weighing a test program that holds 20 MB of memory and does nothing:

```
onemeg · budget: file 1.00 MB · memory 10.00 MB · idle CPU 0.5 %

  PASS  file          16 KB  ░░░░░░░░░░░░░░░░░░░░   of 1.00 MB
  OVER  memory     20.14 MB  ████████████████████▶  of 10.00 MB
  PASS  idle CPU      0.0 %  ░░░░░░░░░░░░░░░░░░░░   of 0.5 %

        1 process · 21.48 MB in RAM counting shared libraries · peak 21.48 MB

over budget: memory
```

Both scales exit 0 when everything fits, 1 when something is over, and 2
when they could not measure, so they drop straight into CI.

## Numbers from CI

These come from this repository's
[first CI run](https://github.com/likeBloodMoon/strawweight/actions/runs/51428480624)
on GitHub's `windows-latest` machine, weighed by onemeg. Nothing here was
measured on a developer's PC.

| Program | Shipped size | Idle memory | Idle CPU | Time to first idle |
|---|---|---|---|---|
| **Jot**, the example app in this repo | 133 KB | **1.24 MB** | 0.0 % | 54 ms |
| Notepad, as shipped on that machine | 352 KB | 2.06 MB | 0.0 % | 82 ms |
| Paint, as shipped on that machine | 856 KB | 7.81 MB | 2.5 % | 188 ms |

Jot is the example app that ships with the onemeg skill. An empty Electron
window is weighed in the same run from the next push on; its row will be
added when that number exists.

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

Then ask for what you want: "build me a site for my bike shop, use onebar",
or "make a tray clock for Windows, use onemeg".

## Use the scales on their own

You don't need an agent to weigh things.

```
# every page of a built site
node skills/onebar/scripts/weigh.mjs dist/

# one live page, by the bytes the server really sends
node skills/onebar/scripts/weigh.mjs https://example.com/

# a desktop app: start it, let it settle, weigh it and everything it starts
cargo build --release --manifest-path skills/onemeg/scale/Cargo.toml
skills/onemeg/scale/target/release/onemeg weigh path/to/app.exe
```

`--json` on either gives a machine-readable report. `--help` lists the rest.

## Setting the budget

The defaults are a starting point. Put your own numbers in a file the agent
is told not to touch:

`onebar.json`

```json
{ "budget": "100kb", "requests": 10, "pages": { "/gallery.html": { "budget": "250kb" } } }
```

`onemeg.json`

```json
{ "maxFile": "1mb", "maxMemory": "10mb", "maxCpu": 0.5 }
```

## How the numbers are taken

**onebar** reads each built HTML page and follows what a browser would
request on first load: stylesheets, their imports and fonts, scripts and
module imports, images, posters, icons. Text is counted gzipped, images and
fonts as they are. `srcset`, `<picture>` and media queries are resolved for
a 360 px wide, 2x phone. Lazy-loaded images are listed but not counted.
Requests to other servers fail the page by default.
[Full detail](skills/onebar/references/how-weight-is-counted.md).

**onemeg** starts the app, waits for it to settle, then samples for a few
seconds while nobody touches it. Memory is private memory in RAM, the number
Task Manager shows, summed over every process the app started, so a web view
or helper process can't hide. It runs on Windows and Linux.
[Full detail](skills/onemeg/references/measuring.md).

## The examples

Each skill carries a worked example the agent can study.

- [`skills/onebar/example-site`](skills/onebar/example-site): a three-page
  site for a made-up espresso bar, with a web font, illustration, dark mode
  and a little script. Each page weighs about 22 kB and makes 4 requests.
- [`skills/onemeg/example-app`](skills/onemeg/example-app): Jot, a scratchpad
  that saves itself, written against the controls Windows already has
  loaded. No dependencies. In CI the Windows build is 133 KB and idles at
  1.24 MB.

## Status

Version 0.1. What has been checked and what hasn't:

- onebar: 32 tests pass, covering folder mode, live-URL mode and the
  command line.
- onemeg scale on Linux: 37 tests pass, including end-to-end runs against
  programs that hold memory, burn CPU, start children, warm up slowly and
  exit early.
- onemeg scale on Windows: its tests pass on Windows 11, and they run in CI
  on a Windows machine.
- Jot: runs on Windows 11 and passes the default budget. Its numbers above
  are from CI.
- The default memory budget (10 MB) is provisional until toolkit baselines
  from CI are in. The first one, an empty Electron window, is in
  [`baselines/`](baselines/electron-empty).

Numbers in this README were measured in this repository's own tests and CI
runs. Nothing here is estimated.

See [ROADMAP.md](ROADMAP.md) for what's next.

## Licence

MIT. The example site includes the Fraunces typeface under the SIL Open Font
License; see `skills/onebar/example-site/fonts/OFL.txt`.
