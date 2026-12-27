---
name: onebar
description: Build websites to a page-weight limit the user picks, from pages that load on one bar of signal (100 kB) to full web apps, or any number of their own. Asks for the limit before building, then weighs the built site with a bundled script that fails when a page is over. Use when building, redesigning or reviewing a website, landing page or web app that has to be fast on slow or patchy mobile connections, when the user asks for a lightweight, fast, small or low-bandwidth site, or when they mention onebar, page size or a page-weight budget.
license: MIT
---

# onebar

A page either loads on the signal its visitors have or it doesn't. This skill
gives you a limit and a scale, and the scale has the last word.

**The limit is the human's.** Each page may weigh so much on first load and
make so many requests, with none to other servers. They pick a range, or any
number of their own:

| Range | Per page | Requests | Download on slow 4G | For |
|---|---|---|---|---|
| **1 bar** | 100 kB | 10 | 0.5 s | text, drawings, a photo or two: shops, menus, landing pages |
| **2 bars** | 300 kB | 20 | 1.5 s | several photos: portfolios, blogs, product pages |
| **3 bars** | 1 MB | 40 | 5 s | many photos or real behaviour: galleries, stores, small web apps |
| **4 bars** | 2.5 MB | 75 | 12.5 s | large web apps, maps, video; about what a home page weighs today |
| **their own** | any size | follows the size | | anything else |

**The scale:** `scripts/weigh.mjs` in this skill's folder. It needs Node 18+.

```
node <this-skill-folder>/scripts/weigh.mjs <built-site-folder>
node <this-skill-folder>/scripts/weigh.mjs https://example.com/      # a live page
node <this-skill-folder>/scripts/weigh.mjs dist/ --browser           # opened in Chrome or Edge
node <this-skill-folder>/scripts/weigh.mjs ranges                    # the table above
```

Exit code 0 means every page fits. 1 means at least one doesn't. 2 means it
couldn't measure.

## Ask for the limit first

Settle this before you design anything.

1. **Is it already decided?** An `onebar.json` in the project holds the
   limits. So does the request itself, if it names a size, a range or a
   speed. Then don't ask. Say which limit you are working to, and if it was
   only in the request, write it down as in step 3.
2. **If not, ask one question.** Use your question tool if you have one.
   Offer the ranges that suit this site, put the one you would pick first
   and say why, and say that any number of their own is fine. Put it in
   terms of what they get, for example:

   > How heavy may a page get? A smaller limit loads faster on bad signal,
   > a bigger one leaves room for more photos and features.
   > - **2 bars, 300 kB** (I'd pick this: you want photos of the rooms)
   > - **1 bar, 100 kB**: loads almost anywhere, room for one or two photos
   > - **3 bars, 1 MB**: a full gallery on the page
   > - Or give me any limit you like

   Recommend what fits the site, not the smallest number. A gallery held to
   100 kB is a bad gallery.
3. **Write the answer to `onebar.json`** in the project folder:

   ```json
   { "bars": 2 }
   ```

   or `{ "budget": "450kb" }` for a number of their own. The request limit
   follows the weight, so only set `"requests"` if they gave one. If they
   named a span ("300 to 500 kB"), the upper number is the limit and the
   lower one is what you aim for. A single heavy page can have its own:
   `{ "bars": 1, "pages": { "/gallery.html": { "bars": 3 } } }`.
4. **Nobody there to ask?** Work to 1 bar and say in your report that you
   chose it. The scorecard says `default, nobody chose` until someone does.

From then on the file changes only when they say so.

## The loop

1. **Say the limit out loud in your plan.**
2. **Spend it on paper first.** A split that usually works for 100 kB:
   HTML 10, CSS 10, JavaScript 15, one font 20, images 45. With a bigger
   limit the first four grow little; the rest is for whatever the human
   wanted the room for. Decide what the page's one heavy thing is (usually a
   photo) and give it most of the room.
3. **Build.**
4. **Weigh the built output**, never the source folder. Run the scale on
   `dist/`, `_site/`, `out/`, `public/` or wherever the build lands.
5. **Over? Fix the heaviest file first.** The scorecard lists them in order.
   `references/diet.md` has the fix for each kind of weight.
6. **Repeat until the scale exits 0.** Then show the human the scorecard.

Weigh again after every change that adds an image, a font, a script or a
dependency. Finding out at the end is how budgets get abandoned. Weigh with
`--save .onebar-last.json --compare .onebar-last.json` (without `--compare`
the first time) to see what each change cost. That matters most under a
roomy limit, where a page can double and still pass. Keep that file out of
the site and out of version control.

**Pages whose scripts load things:** finish with `--browser`. It opens each
page in Chrome or Edge on a phone-sized screen and counts what is really
fetched, which reading the files can't do. Use it for every web app and for
every page the scorecard marks with `!`.

## Rules

These are the difference between a real budget and a number in a README.

- **The limit is the human's.** Never raise it, add a page override, add an
  ignore pattern, or switch `--external warn` on your own. If a page can't
  fit, stop and show the scorecard, say what it would have to lose, and ask.
- **A limit is not a target.** Given 1 MB, a page that needs 200 kB should
  weigh 200 kB.
- **Don't hide weight from the scale.** Lazy loading is for things the
  visitor may never scroll to. Marking the hero image `loading="lazy"`, or
  injecting content with JavaScript so the scale can't see it, is cheating,
  and the page is just as slow.
- **No other servers.** Fonts, scripts, styles and embeds from someone
  else's domain can't be weighed and cost an extra connection where
  connections are expensive. Host the file yourself or drop it.
- **Quote the scorecard.** Never state a page weight you didn't measure.
- **A `!` line is unweighed weight.** When the scorecard says scripts ask
  for more while the page runs, the number is a lower bound. Weigh the page
  again with `--browser`, or put that content in the HTML. With no browser
  on the machine, say the page was not weighed in full.
- **The page works before JavaScript arrives.** Content and navigation are
  in the HTML. The exception is an application the human asked for that has
  nothing to show without script. Then only `--browser` gives its real
  weight.

## What fits in a small limit

More than people expect. Layout, colour, typography, SVG illustration and
CSS animation cost almost nothing. A page can look expensive and weigh 40 kB.

Defaults to reach for:

- **Fonts:** the system font stack for text. At most one web font file,
  `woff2`, self-hosted, with `font-display: swap`.
- **Images:** AVIF or WebP, exported at the size they're shown, with
  `srcset` so a phone gets the phone-sized file. SVG for logos, icons and
  illustration. CSS for gradients, patterns and shapes.
- **CSS:** one stylesheet, hand-written or purged. No runtime framework.
- **JavaScript:** none unless the page needs behaviour HTML and CSS can't
  give it. Then one small module, no framework. At 3 or 4 bars there is room
  for a framework if the job needs one, and the human chose that room.
- **Embeds** (maps, video, social posts): a static image that links out or
  loads the embed on click.

`references/diet.md` has the detail and the commands. `example-site/` in
this skill's folder is a three-page site built to these rules, with a web
font, illustration and a little script, that passes with room to spare.

## When it really doesn't fit

Some pages are legitimately heavier: a photo gallery, a product configurator.
Don't quietly blow the budget and don't quietly gut the page. Tell the human:

- what the page weighs now and what the heaviest items are,
- what it would look like inside the limit,
- which range it would fit as it is. The scorecard's `fits:` line says so.
  They can give this one page that range and leave the others alone:
  `{ "bars": 1, "pages": { "/gallery.html": { "bars": 3 } } }`.

Then do what they choose.

## How the scale counts

It reads each built HTML page, follows what the page asks for at first load
(styles, their imports and fonts, scripts, module imports, images, posters,
icons) and adds up the bytes a server would send. Text is counted gzipped,
images and fonts as they are. `srcset`, `<picture>` and media queries are
resolved for a 360 px wide, 2x phone. With `--browser` it opens the page
instead and counts what arrives before anyone touches it.
`references/how-weight-is-counted.md` has the details; read it before arguing
with a number. `references/ranges.md` says where the ranges come from.
