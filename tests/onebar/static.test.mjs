import test from 'node:test';
import assert from 'node:assert/strict';
import { site, gz, noise, DEFAULTS, page, fileOf } from './helpers.mjs';
import { parseSize, extractRefs, extractCssRefs, transferSize, weighDir, findRuntimeLoading } from '../../skills/onebar/scripts/weigh.mjs';

test('parseSize reads bytes, kB and MB (1 kB = 1000 bytes)', () => {
  assert.equal(parseSize('2048'), 2048);
  assert.equal(parseSize('100kb'), 100_000);
  assert.equal(parseSize('100 KB'), 100_000);
  assert.equal(parseSize('1.5MB'), 1_500_000);
  assert.equal(parseSize('14k'), 14_000);
  assert.throws(() => parseSize('heavy'), /size/i);
});

test('transferSize compresses text, leaves compressed formats alone', () => {
  const css = Buffer.from('body{margin:0}'.repeat(200));
  assert.equal(transferSize(css, 'a.css', 'gzip'), gz(css));
  assert.equal(transferSize(css, 'a.css', 'none'), css.length);
  assert.ok(transferSize(css, 'a.css', 'br') < css.length);
  const img = noise(5000);
  assert.equal(transferSize(img, 'a.webp', 'gzip'), 5000);
  // never report more than the raw size for tiny text files
  assert.equal(transferSize(Buffer.from('a'), 'a.js', 'gzip'), 1);
});

test('a page weighs itself plus what it asks for', async () => {
  const html = '<!doctype html><link rel="stylesheet" href="css/site.css"><script src="/js/app.js"></script><img src="img/a.webp" alt="">';
  const css = 'body{color:#111}'.repeat(50);
  const js = 'console.log("hi");'.repeat(50);
  const dir = site({ 'index.html': html, 'css/site.css': css, 'js/app.js': js, 'img/a.webp': noise(3000) });
  const report = await weighDir(dir, DEFAULTS);
  const p = page(report, '/index.html');
  assert.equal(p.bytes, gz(html) + gz(css) + gz(js) + 3000);
  assert.equal(p.requests, 4);
  assert.equal(p.pass, true);
  assert.equal(report.pass, true);
  assert.equal(fileOf(p, '/img/a.webp').kind, 'image');
  assert.equal(fileOf(p, '/css/site.css').kind, 'style');
});

test('the same file referenced twice is one request', async () => {
  const html = '<img src="a.webp"><img src="a.webp"><link rel=stylesheet href=s.css><link rel=stylesheet href="./s.css">';
  const dir = site({ 'index.html': html, 'a.webp': noise(1000), 's.css': 'a{}' });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.equal(p.requests, 3);
});

test('css @import chains and fonts are followed, relative to the css file', async () => {
  const dir = site({
    'index.html': '<link rel="stylesheet" href="css/a.css">',
    'css/a.css': '@import url("b.css"); @import "sub/c.css"; .x{background:url(../img/bg.webp)}',
    'css/b.css': '@font-face{font-family:F;src:url(../fonts/f.woff2) format("woff2"),url(../fonts/f.woff) format("woff")}',
    'css/sub/c.css': 'p{}',
    'img/bg.webp': noise(700),
    'fonts/f.woff2': noise(900),
    'fonts/f.woff': noise(1500),
  });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  const names = p.files.map((f) => f.path).sort();
  assert.deepEqual(names, ['/css/a.css', '/css/b.css', '/css/sub/c.css', '/fonts/f.woff2', '/img/bg.webp', '/index.html']);
  assert.equal(fileOf(p, '/fonts/f.woff2').kind, 'font');
});

test('inline <style> and style="" urls count', async () => {
  const dir = site({
    'index.html': '<style>.h{background:url("/img/h.webp")}</style><div style="background-image:url(img/d.webp)"></div>',
    'img/h.webp': noise(400),
    'img/d.webp': noise(300),
  });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.equal(p.requests, 3);
});

test('lazy images are deferred, not counted', async () => {
  const dir = site({
    'index.html': '<img src="top.webp"><img loading="lazy" src="below.webp">',
    'top.webp': noise(1000),
    'below.webp': noise(50_000),
  });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.equal(p.requests, 2);
  assert.deepEqual(p.deferred.map((d) => d.path), ['/below.webp']);
  assert.equal(p.deferred[0].bytes, 50_000);
});

test('srcset is resolved for a phone: 360 px wide, 2x', () => {
  const refs = extractRefs('<img src="fallback.jpg" srcset="s.jpg 360w, m.jpg 720w, l.jpg 1440w" sizes="100vw">');
  assert.deepEqual(refs.map((r) => r.url), ['m.jpg']);
  const half = extractRefs('<img src="f.jpg" srcset="s.jpg 360w, m.jpg 720w" sizes="(min-width: 900px) 50vw, 50vw">');
  assert.deepEqual(half.map((r) => r.url), ['s.jpg']);
  const dpr = extractRefs('<img src="one.jpg" srcset="two.jpg 2x, three.jpg 3x">');
  assert.deepEqual(dpr.map((r) => r.url), ['two.jpg']);
  const none = extractRefs('<img src="only.jpg">');
  assert.deepEqual(none.map((r) => r.url), ['only.jpg']);
});

test('<picture> picks the first source a phone would use', () => {
  const html = `<picture>
    <source media="(min-width: 800px)" srcset="wide.avif">
    <source type="image/avif" srcset="phone.avif">
    <img src="fallback.jpg" alt="">
  </picture>`;
  assert.deepEqual(extractRefs(html).map((r) => r.url), ['phone.avif']);
  const maxw = '<picture><source media="(max-width: 600px)" srcset="small.webp"><img src="big.jpg"></picture>';
  assert.deepEqual(extractRefs(maxw).map((r) => r.url), ['small.webp']);
});

test('module scripts follow static imports; dynamic imports are deferred', async () => {
  const dir = site({
    'index.html': '<script type="module" src="js/main.js"></script>',
    'js/main.js': 'import { a } from "./a.js";\nimport "./side.js";\nexport * from \'./a.js\';\nconst later = () => import("./lazy.js");',
    'js/a.js': 'export const a = 1;',
    'js/side.js': '1;',
    'js/lazy.js': 'export default 2;',
  });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.deepEqual(p.files.map((f) => f.path).sort(), ['/index.html', '/js/a.js', '/js/main.js', '/js/side.js']);
  assert.deepEqual(p.deferred.map((d) => d.path), ['/js/lazy.js']);
});

test('video without autoplay is deferred but its poster counts', async () => {
  const dir = site({
    'index.html': '<video src="clip.mp4" poster="poster.webp" controls></video><video autoplay muted src="loop.mp4"></video>',
    'clip.mp4': noise(90_000),
    'loop.mp4': noise(20_000),
    'poster.webp': noise(2000),
  });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.deepEqual(p.files.map((f) => f.path).sort(), ['/index.html', '/loop.mp4', '/poster.webp']);
  assert.deepEqual(p.deferred.map((d) => d.path), ['/clip.mp4']);
});

// Review Focus 1
test('messy html: comments, uppercase tags, unquoted attributes', async () => {
  const html = `<!-- <script src="ghost.js"></script> <img src=ghost.png> -->
    <IMG SRC=real.webp ALT=x>
    <LINK REL=stylesheet HREF=s.css>
    <script>const s = '<img src="string.png">';</script>
    <noscript><img src="noscript.png"></noscript>
    <template><img src="template.png"></template>
    <img src = "spaced.webp" >
    <img alt="a > b" src='single.webp'>
    <p>unclosed <img src="tail.webp"`;
  const dir = site({ 'index.html': html, 'real.webp': noise(10), 's.css': 'a{}', 'spaced.webp': noise(10), 'single.webp': noise(10), 'tail.webp': noise(10) });
  const p = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.deepEqual(p.files.map((f) => f.path).sort(), ['/index.html', '/real.webp', '/s.css', '/single.webp', '/spaced.webp']);
  assert.deepEqual(p.problems, []);
});

// Review Focus 2
test('a missing file is a problem and fails the page', async () => {
  const dir = site({ 'index.html': '<img src="nope.webp"><link rel="stylesheet" href="s.css">', 's.css': '.a{background:url(gone.png)}' });
  const report = await weighDir(dir, DEFAULTS);
  const p = page(report, '/index.html');
  assert.equal(p.pass, false);
  assert.equal(report.pass, false);
  const missing = p.problems.filter((x) => x.type === 'missing').map((x) => x.detail).sort();
  assert.equal(missing.length, 2);
  assert.match(missing[0], /gone\.png/);
  assert.match(missing[1], /nope\.webp/);
});

// Review Focus 3
test('paths: root-absolute, query and hash, encoded names, <base href>, nested pages', async () => {
  const dir = site({
    'index.html': '<img src="/img/a.webp?v=3#x"><img src="img/my%20photo.webp"><a href="mailto:x@y.z">m</a><img src="data:image/gif;base64,R0lGOD">',
    'blog/post.html': '<base href="/assets/"><img src="b.webp"><link rel="stylesheet" href="../blog/p.css">',
    'blog/deep/x.html': '<img src="../../img/a.webp"><img src="../../../escape.webp">',
    'img/a.webp': noise(100),
    'img/my photo.webp': noise(200),
    'assets/b.webp': noise(300),
    'blog/p.css': 'a{}',
  });
  const report = await weighDir(dir, DEFAULTS);
  assert.deepEqual(page(report, '/index.html').files.map((f) => f.path).sort(), ['/img/a.webp', '/img/my photo.webp', '/index.html']);
  assert.deepEqual(page(report, '/blog/post.html').files.map((f) => f.path).sort(), ['/assets/b.webp', '/blog/p.css', '/blog/post.html']);
  const deep = page(report, '/blog/deep/x.html');
  assert.deepEqual(deep.files.map((f) => f.path).sort(), ['/blog/deep/x.html', '/img/a.webp']);
  assert.equal(deep.problems.length, 1);
  assert.equal(deep.problems[0].type, 'missing');
});

test('external requests fail by default and only warn when allowed', async () => {
  const html = '<script src="https://cdn.example.com/lib.js"></script><link rel="stylesheet" href="//fonts.example.com/css"><link rel="preconnect" href="https://cdn.example.com">';
  const dir = site({ 'index.html': html });
  const strict = page(await weighDir(dir, DEFAULTS), '/index.html');
  assert.equal(strict.pass, false);
  assert.equal(strict.problems.filter((x) => x.type === 'external').length, 2);
  const lax = page(await weighDir(dir, { ...DEFAULTS, external: 'warn' }), '/index.html');
  assert.equal(lax.pass, true);
  assert.equal(lax.problems.filter((x) => x.type === 'external').length, 2);
  assert.equal(lax.requests, 3);
});

test('over budget and too many requests fail the page', async () => {
  const imgs = Array.from({ length: 11 }, (_, i) => `<img src="i${i}.webp">`).join('');
  const files = { 'heavy.html': '<img src="big.webp">', 'big.webp': noise(120_000), 'many.html': imgs };
  for (let i = 0; i < 11; i++) files[`i${i}.webp`] = noise(100, i + 1);
  const report = await weighDir(site(files), DEFAULTS);
  const heavy = page(report, '/heavy.html');
  assert.equal(heavy.pass, false);
  assert.equal(heavy.problems[0].type, 'over-budget');
  const many = page(report, '/many.html');
  assert.equal(many.requests, 12);
  assert.equal(many.pass, false);
  assert.equal(many.problems[0].type, 'too-many-requests');
});

test('ignore globs and per-page overrides', async () => {
  const dir = site({
    'index.html': '<p>hi</p>',
    'drafts/wip.html': '<img src="x.webp">',
    'gallery.html': '<img src="big.webp">',
    'big.webp': noise(150_000),
  });
  const report = await weighDir(dir, { ...DEFAULTS, ignore: ['drafts/**'], overrides: { '/gallery.html': { budget: 200_000 } } });
  assert.deepEqual(report.pages.map((p) => p.page).sort(), ['/gallery.html', '/index.html']);
  assert.equal(page(report, '/gallery.html').pass, true);
  assert.equal(page(report, '/gallery.html').budget, 200_000);
});

test('extractCssRefs: imports, urls, one file per @font-face', () => {
  const refs = extractCssRefs(`
    /* @import "ghost.css"; url(ghost.png) */
    @import url(a.css) screen;
    @import 'b.css';
    @font-face { font-family: A; src: url(a.woff) format("woff"), url(a.woff2) format("woff2"); }
    @font-face { font-family: B; src: local("B"), url("b.ttf"); }
    .x { background: url( 'x.png' ) no-repeat, url(data:image/png;base64,AAAA); }
  `);
  assert.deepEqual(refs.map((r) => `${r.kind}:${r.url}`), ['style:a.css', 'style:b.css', 'font:a.woff2', 'font:b.ttf', 'image:x.png']);
});

test('a directory with no html is an error', async () => {
  await assert.rejects(weighDir(site({ 'readme.txt': 'x' }), DEFAULTS), /no html/i);
});

test('a script that loads more while it runs is pointed out, and does not fail the page', async () => {
  const dir = site({
    'index.html': '<script src="app.js"></script><script>new Image().src = "/pixel.gif";</script>',
    'app.js': 'fetch("/api/menu.json").then((r) => r.json()).then(show);',
    'quiet.html': '<script src="quiet.js"></script><script>document.title = "hi";</script>',
    'quiet.js': 'document.body.className = "ready";',
  });
  const report = await weighDir(dir, DEFAULTS);
  const p = page(report, '/index.html');
  const seen = p.problems.filter((x) => x.type === 'runtime');
  assert.equal(seen.length, 1, JSON.stringify(p.problems));
  assert.match(seen[0].detail, /fetch in \/app\.js/);
  assert.match(seen[0].detail, /new Image in the page itself/);
  assert.match(seen[0].detail, /not counted/);
  assert.equal(p.pass, true);
  assert.equal(page(report, '/quiet.html').problems.length, 0);
  assert.equal(report.pass, true);
});

test('findRuntimeLoading names the ways a script can ask for more', () => {
  const names = (js) => findRuntimeLoading(js);
  assert.deepEqual(names('const x = 1; el.textContent = "fetch the menu";'), []);
  assert.deepEqual(names('window.fetch(url)'), ['fetch']);
  assert.deepEqual(names('cache.prefetch(url); refetch()'), []);
  assert.deepEqual(names('const r = new XMLHttpRequest()'), ['XMLHttpRequest']);
  assert.deepEqual(names('const s = document.createElement("script"); s.src = u'), ['createElement("script")']);
  assert.deepEqual(names('document.createElement("div")'), []);
  assert.deepEqual(names('import(`./pages/${name}.js`)'), ['import() of a computed path']);
  assert.deepEqual(names('import("./known.js")'), []);
  assert.deepEqual(names('new Worker("w.js"); new WebSocket(u)'), ['new Worker', 'new WebSocket']);
});

test('a fetch that sends a form is not taken for loading more', () => {
  const send = 'fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(data) })';
  assert.deepEqual(findRuntimeLoading(send), []);
  assert.deepEqual(findRuntimeLoading("fetch('/subscribe', {method:'post', body})"), []);
  // one that sends and one that loads: the loading one still counts
  assert.deepEqual(findRuntimeLoading(`${send}; fetch("/menu.json")`), ['fetch']);
  // a GET with options is still loading
  assert.deepEqual(findRuntimeLoading('fetch(url, { method: "GET", cache: "no-store" })'), ['fetch']);
});

test('whether a fetch sends is read from its own brackets, not from the call after it', () => {
  // no semicolons: the second call's POST must not excuse the first, which loads
  assert.deepEqual(findRuntimeLoading("fetch('/menu.json')\nfetch('/subscribe', {method:'POST'})"), ['fetch']);
  assert.deepEqual(findRuntimeLoading("fetch('/menu.json').then(r => fetch('/log', { method: 'POST', body: r }))"), ['fetch']);
  // brackets and a quoted bracket inside the options do not end the call early
  assert.deepEqual(findRuntimeLoading("fetch(api('/send'), { headers: h(), body: JSON.stringify({ note: ')' }), method: 'POST' })"), []);
  // the word in the address is not the method
  assert.deepEqual(findRuntimeLoading("fetch('/items?method=post')"), ['fetch']);
});
