---
name: onebar
description: Build websites that load on one bar of signal. Sets a hard page-weight budget (100 kB and 10 requests per page by default) and weighs the built site with a bundled script that fails when any page is over. Use when building, redesigning or reviewing a website or landing page that has to be fast on slow or patchy mobile connections, when the user asks for a lightweight, fast, small or low-bandwidth site, or when they mention onebar or a page-weight budget.
license: MIT
---

# onebar

A page either loads on one bar of signal or it doesn't. This skill gives you a
budget and a scale, and the scale has the last word.

**The budget:** every page costs at most **100 kB on the wire** and **10
requests** on first load, with no requests to other servers. The human can
change it in `onebar.json`. You can't.

**The scale:** `scripts/weigh.mjs` in this skill's folder. It needs Node 18+
and nothing else.

```
node <this-skill-folder>/scripts/weigh.mjs <built-site-folder>
node <this-skill-folder>/scripts/weigh.mjs https://example.com/      # a live page
```

Exit code 0 means every page fits. 1 means at least one doesn't. 2 means it
couldn't measure.

## The loop

1. **Read the budget before you write anything.** Check for `onebar.json` in
   the project. If there is none, the defaults apply. Say the budget out loud
   in your plan.
2. **Spend it on paper first.** A split that usually works for 100 kB:
   HTML 10, CSS 10, JavaScript 15, one font 20, images 45. Decide what the
   page's one heavy thing is (usually a photo) and give it most of the room.
3. **Build.**
4. **Weigh the built output**, never the source folder. Run the scale on
   `dist/`, `_site/`, `out/`, `public/` or wherever the build lands.
5. **Over? Fix the heaviest file first.** The scorecard lists them in order.
   `references/diet.md` has the fix for each kind of weight.
6. **Repeat until the scale exits 0.** Then show the human the scorecard.

Weigh again after every change that adds an image, a font, a script or a
dependency. Finding out at the end is how budgets get abandoned.

## Rules

These are the difference between a real budget and a number in a README.

- **The budget is the human's.** Never raise it, add a page override, add an
  ignore pattern, or switch `--external warn` on your own. If a page can't
  fit, stop and show the scorecard, say what it would have to lose, and ask.
- **Don't hide weight from the scale.** Lazy loading is for things the
  visitor may never scroll to. Marking the hero image `loading="lazy"`, or
  injecting content with JavaScript so the scale can't see it, is cheating,
  and the page is just as slow.
- **No other servers.** Fonts, scripts, styles and embeds from someone
  else's domain can't be weighed and cost an extra connection where
  connections are expensive. Host the file yourself or drop it.
- **Quote the scorecard.** Never state a page weight you didn't measure.
- **A `!` line is unweighed weight.** When the scorecard says scripts ask
  for more while the page runs, the number is a lower bound. Say so, and
  either put that content in the HTML or have the human check the page in
  a browser's network panel. Don't report the page as weighed in full.
- **The page works before JavaScript arrives.** Content and navigation are
  in the HTML.

## What fits in 100 kB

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
  give it. Then one small module, no framework.
- **Embeds** (maps, video, social posts): a static image that links out or
  loads the embed on click.

`references/diet.md` has the detail and the commands. `example-site/` in
this skill's folder is a three-page site built to these rules, with a web
font, illustration and a little script, that passes with room to spare.

## When it really doesn't fit

Some pages are legitimately heavier: a photo gallery, a product configurator.
Don't quietly blow the budget and don't quietly gut the page. Tell the human:

- what the page weighs now and what the heaviest items are,
- what it would look like at budget,
- that they can give this one page its own number in `onebar.json`:
  `{ "pages": { "/gallery.html": { "budget": "250kb" } } }`.

Then do what they choose.

## How the scale counts

It reads each built HTML page, follows what the page asks for at first load
(styles, their imports and fonts, scripts, module imports, images, posters,
icons) and adds up the bytes a server would send. Text is counted gzipped,
images and fonts as they are. `srcset`, `<picture>` and media queries are
resolved for a 360 px wide, 2x phone. Read
`references/how-weight-is-counted.md` before arguing with a number.
