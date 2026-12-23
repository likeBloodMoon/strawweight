# Roadmap

## 0.1 — now

- onebar skill, page-weight scale (folder and live URL), example site.
- onemeg skill, app scale (Windows and Linux), example app.
- CI on Linux and Windows.

## 0.2 — proof

The claims need public numbers behind them.

- **Jot's numbers, in public.** Publish Jot's size, memory and startup time
  from the Windows CI run, next to the same reading for programs that come
  with Windows.
- **Toolkit baselines.** An empty window in each common desktop toolkit,
  weighed in CI, as a table in `toolkits.md`. Replace the provisional 10 MB
  memory default with one backed by that table.
- **With and without.** The same prompt given to an agent with and without
  each skill, both results weighed, both scorecards published.
- **Prebuilt scale.** onemeg binaries attached to releases, so the scale
  doesn't need a Rust toolchain.
- **`npx onebar`.** Publish the page-weight scale to npm.

## 0.3 — reach

- **Browser mode for onebar.** Optionally weigh with a real headless
  browser, which also sees what JavaScript loads at run time.
- **GitHub Action.** `uses: likeBloodMoon/strawweight` to fail a pull request
  that puts a page or an app over budget, with the scorecard as a comment.
- **Badge.** A README badge showing a site's heaviest page or an app's idle
  memory.
- **macOS** memory measurement for onemeg.
- **More recipes:** a tray app, a list-and-detail app, C and Zig versions.

## Later

- onebar: say where the weight could come off (an image that would be a
  third the size as AVIF, a font that could be subset).
- onemeg: weigh an app under use, by replaying a short script of input.
- A third skill on the same rule, if there is a budget worth enforcing:
  command-line tools (file size and startup time) is the likely one.

## Not planned

- Scores, grades or weighted indexes. The numbers are bytes, megabytes and
  percent, and they pass or fail.
- A hosted service. Everything runs on your machine or in your CI.
