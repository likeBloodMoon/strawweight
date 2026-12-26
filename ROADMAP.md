# Roadmap

## 0.1 — now

- onebar skill, page-weight scale (folder and live URL), example site.
- onemeg skill, app scale (Windows and Linux), example app.
- onemeg weighs an app at work: a task, then peak memory, memory kept and
  the longest freeze.
- Weight classes (utility, document, media), set from lean classic programs
  weighed in CI.
- Two example apps weighed at work in CI: Jot (utility class) and Scroll,
  a viewer that opens a 1 GB file in a couple of megabytes (document class).
- Idle CPU on Windows read from the processor's cycle counter.
- Both scales say what they did not check: onemeg lists every limit nothing
  was held against, onebar warns when a page's scripts load more at run
  time.
- CI on Linux and Windows.

## 0.2 — proof

The claims need public numbers behind them.

- **Browser mode for onebar.** Weigh a page with a real headless browser,
  which sees what JavaScript loads at run time. Reading files can only warn
  about that weight; this measures it. The biggest gap in what the scales
  see today.
- **More baselines.** Electron, a WebView2 shell and Windows Forms are
  weighed in CI now. Next: Tauri, Qt, Flutter, WPF and a self-contained
  .NET build, each as an empty window.
- **A media-class example.** A picture viewer that decodes at the size it
  draws, with its task and scorecard. Jot covers the utility class and
  Scroll the document class.
- **More of the old guard at work.** Kept and freeze readings for more
  document programs and for the media class, which has none yet.
- **With and without.** The same prompt given to an agent with and without
  each skill, both results weighed, both scorecards published. Done once
  for onebar ([a café website](comparisons/onebar-cafe/README.md)); onemeg
  is next, and both want more than one run.
- **First release.** The release workflow is in place: tagging `v0.1.0`
  attaches the onemeg scale for Windows and Linux, so it can be used
  without a Rust toolchain.
- **`npx onebar`.** Publish the page-weight scale to npm.

## 0.3 — reach

- **Freeze and startup on Linux** for onemeg, so every class limit is
  checked on both systems.
- **GitHub Action.** `uses: likeBloodMoon/strawweight` to fail a pull request
  that puts a page or an app over budget, with the scorecard as a comment.
- **Badge.** A README badge showing a site's heaviest page or an app's idle
  memory.
- **macOS** memory measurement for onemeg.
- **More recipes:** a tray app, a list-and-detail app, C and Zig versions.

## Later

- onebar: say where the weight could come off (an image that would be a
  third the size as AVIF, a font that could be subset).
- onemeg: a ready-made task for apps that can only be driven by keyboard
  and mouse.
- A third skill on the same rule, if there is a budget worth enforcing:
  command-line tools (file size and startup time) is the likely one.

## Not planned

- Scores, grades or weighted indexes. The numbers are bytes, megabytes and
  percent, and they pass or fail.
- A hosted service. Everything runs on your machine or in your CI.
