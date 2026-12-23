# The diet

Fixes, ordered by how much weight they usually remove. Work from the top of
the scorecard down: the heaviest file first.

## Images

Usually most of the page.

- **Right format.** Photos: AVIF, or WebP if you need the wider support.
  Flat art, logos, icons, diagrams: SVG. Never PNG for a photo.
- **Right size.** Export at the size the image is displayed, times two for
  sharp phone screens, and no larger. A 360 px wide phone showing a full-width
  image needs 720 px, not the 4000 px original.
- **Give the phone its own file.** `srcset` with widths and a `sizes`
  attribute. The scale picks what a 360 px wide, 2x phone would download.

  ```html
  <img src="hero-720.avif"
       srcset="hero-720.avif 720w, hero-1440.avif 1440w"
       sizes="100vw" width="1440" height="810" alt="…">
  ```

- **Compress harder than feels safe**, then look at it on a phone. AVIF
  quality 40 to 50 and WebP quality 60 to 70 are normal for photos.

  ```
  magick hero.jpg -resize 720x -quality 45 hero-720.avif
  cwebp -q 65 -resize 720 0 hero.jpg -o hero-720.webp
  ```

- **Below the fold: `loading="lazy"`.** Only below the fold.
- **Always set `width` and `height`** so the page doesn't jump when the
  image arrives late, which on a weak link it will.
- **Clean SVG.** Editor exports carry metadata and absurd precision.
  `npx svgo file.svg` strips them. Small SVGs can go inline in the
  HTML and save a request.
- **Ask whether it's a picture at all.** Gradients, stripes, dots, blobs and
  noise are a few lines of CSS.

## Fonts

- **Start with none.** A good system stack is free and instant:

  ```css
  font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  font-family: ui-serif, Georgia, "Times New Roman", serif;
  ```

- **One web font, where it shows.** Use it for headings and leave body text
  on the system stack. One `woff2` file, one weight.
- **Self-host it.** A font from another server is an extra connection and
  the scale will refuse it.
- **Subset it.** A Latin-only file is often under 20 kB. If the site uses a
  known set of characters you can go much lower:

  ```
  pip install fonttools brotli
  pyftsubset Font.ttf --unicodes="U+0020-007E,U+00A0-00FF" \
    --flavor=woff2 --output-file=font.woff2
  ```

- **Declare only what you use.** The scale counts one file for every
  `@font-face` block in the CSS.
- `font-display: swap` so text shows immediately in the fallback.

## JavaScript

- **Delete it.** Navigation, accordions (`<details>`), dialogs
  (`<dialog>`), smooth scroll, sticky headers, carousels (scroll snap), form
  validation and dark mode all work without script.
- **No framework for a content site.** Ship HTML. If the project uses a
  framework to build, make sure it outputs static HTML with no client
  runtime for pages that don't need one.
- **If you need behaviour, write the 30 lines.** A dependency that saves
  them usually costs a hundred times their weight.
- **Analytics and tag managers** are other servers, scripts and requests.
  Server logs or a self-hosted, script-free counter if the human wants
  numbers.

## CSS

- One file. Hand-written, or generated and purged down to what the pages use.
- A utility framework is fine if the build strips it. Check the output: an
  unpurged framework is hundreds of kilobytes.
- No CSS loaded from a CDN.
- Modern CSS replaces whole libraries: grid, `clamp()`, container queries,
  `:has()`, scroll snap, view transitions.

## HTML

- Rarely the problem. When it is, it's inlined data: a giant JSON blob, a
  base64 image, or the same SVG icon pasted fifty times (use one `<symbol>`
  and `<use>`).

## Requests

Each request is a round trip on a link where round trips are slow.

- Merge stylesheets into one. Don't `@import`.
- Inline small SVGs and critical icons.
- One font file.
- Give the page a favicon as an inline data URI or a tiny SVG, or the
  browser will go looking for `/favicon.ico` anyway.

## Embeds

Maps, video players and social posts each pull hundreds of kilobytes from
other servers.

- **Map:** a static image or a drawn SVG, linked to the map app.
- **Video:** a poster image with a play button that links to the video or
  swaps in the player on click. For your own short clips, `<video>` without
  `autoplay` costs only the poster.
- **Social post:** quote it as text and link to it.

## Hosting

The scale assumes text is served gzipped. Check that the host actually
compresses HTML, CSS, JavaScript and SVG, and weigh the live page to see
what really arrives:

```
node scripts/weigh.mjs https://your-site.example/
```
