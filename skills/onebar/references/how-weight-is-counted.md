# How weight is counted

The scale answers one question: how many bytes does a phone have to pull
down before this page is all there?

## Folder mode

Point it at the built site. Every `.html` file is a page.

For each page it reads the HTML and follows what a browser would request on
first load:

| In the page | Counted |
|---|---|
| `<link rel="stylesheet">` | the file, its `@import`s, and what its `url()`s point to |
| `@font-face` | one file per block: the `woff2` source if there is one, else the first |
| `<script src>` | the file |
| `<script type="module">` | the file and its static `import`s, recursively |
| `<img>`, `<picture>`, `srcset` | the one file a 360 px wide, 2x phone picks |
| `<video poster>` | the poster |
| `<video autoplay>`, `<audio autoplay>` | the media file |
| `<link rel="preload">`, `modulepreload` | the file |
| `<link rel="icon">` | the first one |
| `<iframe>`, `<embed>`, `<object>` | the file it points at |
| inline `<style>` and `style=""` | their `url()`s |

Deferred, listed with `--verbose` but not counted:

- images and iframes with `loading="lazy"`,
- video and audio without `autoplay`,
- `import()` in modules.

Not seen at all: anything JavaScript fetches or injects at run time. That is
a limit of reading files instead of running a browser, and what
[browser mode](#browser-mode) is for. It is also why the skill forbids moving
content behind script to pass.

Reading files can't weigh that, but it can tell when it is likely. It reads
every script a page loads, and the scripts written into the page, for the
ways a script asks for more: `fetch`, `XMLHttpRequest`, `import()` of a
path worked out at run time, `new Image`, `createElement` of a script,
image, frame or stylesheet, workers, `WebSocket`, `EventSource` and
`sendBeacon`. A page that has any of them gets a line marked `!`:

```
  PASS  /index.html   22.9 kB  [#####...............]   4 req
        ! scripts ask for more while the page runs (fetch in /js/app.js).
          That weight is not counted here: weigh this page with --browser
```

It is a warning, not a failure: the scale has no number to hold against the
budget, and a mention in a comment sets it off too. A `fetch` that only
sends something, with `method: "POST"` and the like, is not counted as
loading. In `--json` it is a
problem of type `runtime`. Treat the page's weight as a lower bound until
the same page has been weighed with `--browser`.

A file used twice on a page is counted once. A file shared by ten pages is
counted on each of them: every page is weighed as a first visit with an
empty cache.

## Bytes

- Text (`html css js mjs json svg xml txt webmanifest map ttf otf wasm`) is
  counted **gzipped at level 9**, the way nearly every host serves it.
  `--encoding br` counts Brotli instead; `--encoding none` counts raw size.
- Everything else (`avif webp jpg png gif woff2 woff mp4` …) is already
  compressed and counted as is.
- Response headers are not counted.
- 1 kB is 1000 bytes, as in browser DevTools.

Gzip is the conservative choice: a host that serves Brotli will send a
little less than the scorecard says, never more.

## The phone

`srcset`, `sizes`, `<picture>` and `media` attributes are resolved for a
viewport 360 CSS pixels wide at 2x density, portrait, light colour scheme.
A width-based `srcset` picks the smallest candidate at least
`slot width × 2` wide.

## Other servers

A reference to another origin (`https://…`, `//…`) can't be weighed from a
folder. By default it fails the page. `--external warn` lists it and lets
the page pass; the weight shown then excludes it.

## Problems that fail a page

- over the byte budget,
- over the request limit,
- a referenced file that doesn't exist,
- a request to another server (unless set to warn).

## URL mode

Give it a URL and it fetches that one page and everything it asks for,
asking for Brotli or gzip like a browser would, and counts the bytes each
response actually carried. Files from other servers are fetched, counted and
marked as third party. Redirects are followed. A file that fails to load or
takes longer than 15 seconds is reported as a problem.

URL mode weighs what the server really sends, so it catches a host that
forgot to turn compression on. Use folder mode while building and URL mode
after deploying.

## Browser mode

`--browser` opens each page of the folder, or the one live page, in Chrome,
Edge or Chromium and counts what it fetches. It needs one of them on the
machine (`CHROME_PATH` names one that isn't found by itself) and nothing else.
The browser gets a fresh, empty profile that is deleted afterwards.

- **The visit.** A 360 × 780 px, 2x touch screen with an empty cache for every
  page. The scale waits for the page to load and the network to be quiet for
  three quarters of a second, and never scrolls, clicks or types. What a
  script loads after a tap is not in the number.
- **Counted.** Every answer that came over the network, whoever asked for it:
  the page, its scripts, workers and frames. A file fetched twice counts
  twice, and every redirect is a request.
- **Lazy pictures** count if the browser loads them right away, which it does
  for those on or near the first screen. This is the main reason a page
  without much script can still weigh more here than from its files.
- **A folder** is served from this machine, with text packed as `--encoding`
  says, so the two modes agree byte for byte on a page that loads nothing
  else. `/about` finds `about.html` and `/menu/` finds `menu/index.html`, as
  most static hosts do.
- **Other servers** are weighed too, since the page is really open. In a
  folder they still fail the page unless set to warn.
- **A page that never goes quiet** is stopped after 30 seconds and fails: what
  could not be weighed in full does not pass.

Media sent in pieces is counted for the pieces the browser took. Browsers ask
for `/favicon.ico` on their own; a site without one is not marked for it.

## Comparing with last time

`--save last.json` writes the report to a file. `--compare last.json` puts
next to every page what it gained or lost since then, and which files did it.
It only informs; the limits alone decide. Reports weighed in different ways
(files, browser, live, or another `--encoding`) are not compared.

## Configuration

`onebar.json`, next to the site or in the folder you run from:

```json
{
  "bars": 2,
  "encoding": "gzip",
  "external": "fail",
  "ignore": ["drafts/**"],
  "pages": {
    "/gallery.html": { "budget": "800kb", "requests": 30 }
  }
}
```

Command-line flags win over the file. Page overrides apply either way.
`ranges.md` says how a range, a number of your own and a page's own limit work
together.

A file that is there but can't be read, isn't valid JSON, or has a setting
the scale doesn't know (a misspelt `budget`, say) or a value that makes no
sense is an error, exit 2. The
scale never falls back to the defaults quietly.
