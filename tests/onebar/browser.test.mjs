import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import path from 'node:path';
import { spawnSync, spawn } from 'node:child_process';
import { site, noise, gz, page, fileOf, REPO, SCALE } from './helpers.mjs';
import { weighDir, weighInBrowser } from '../../skills/onebar/scripts/weigh.mjs';
import { findBrowser } from '../../skills/onebar/scripts/browser.mjs';

let missing = false;
try { findBrowser(); } catch (err) {
  // On a build machine a missing browser is a failure: skipping there would hide it.
  if (process.env.CI) throw err;
  missing = err.message;
}
const options = { skip: missing, timeout: 120_000 };

test('a page without scripts that load more weighs the same as its files', options, async () => {
  const dir = path.join(REPO, 'skills/onebar/example-site');
  const [files, opened] = [await weighDir(dir), await weighInBrowser(dir)];
  assert.deepEqual(opened.pages.map((p) => [p.page, p.bytes, p.requests]), files.pages.map((p) => [p.page, p.bytes, p.requests]));
  assert.equal(opened.pass, true);
});

test('what scripts fetch is weighed, not warned about', options, async () => {
  const data = JSON.stringify(Array.from({ length: 4000 }, (_, i) => i * 7919));
  const dir = site({
    'index.html': '<!doctype html><title>x</title><script src="app.js"></script>',
    'app.js': 'fetch("/more.json").then((r) => r.json()).then(() => { const i = new Image(); i.src = "/late.webp"; document.body.append(i); });',
    'more.json': data,
    'late.webp': noise(120_000),
  });
  const report = await weighInBrowser(dir);
  const p = page(report, '/index.html');
  assert.equal(fileOf(p, '/more.json').bytes, gz(data));
  assert.equal(fileOf(p, '/late.webp').bytes, 120_000);
  assert.deepEqual(p.problems.map((x) => x.type), ['over-budget']);
  assert.equal(p.fits, 2);
});

test('lazy pictures count when the browser loads them at once, and not when they are far below', options, async () => {
  const dir = site({
    'index.html': '<!doctype html><img loading="lazy" src="near.webp" width="300" height="200"><div style="height:20000px"></div><img loading="lazy" src="far.webp" width="300" height="200">',
    'near.webp': noise(5000),
    'far.webp': noise(6000, 2),
  });
  const p = (await weighInBrowser(dir)).pages[0];
  assert.equal(fileOf(p, '/near.webp').bytes, 5000);
  assert.equal(fileOf(p, '/far.webp'), undefined);
});

test('missing files, other servers and repeated files are told apart', options, async () => {
  const other = http.createServer((req, res) => { res.setHeader('access-control-allow-origin', '*'); res.end(noise(900)); });
  await new Promise((r) => other.listen(0, '127.0.0.1', r));
  const away = `http://localhost:${other.address().port}/a.webp`;
  try {
    const dir = site({
      'index.html': `<!doctype html><img src="gone.webp"><img src="${away}"><img src="a.webp"><img src="a.webp">`,
      'a.webp': noise(700),
    });
    const p = (await weighInBrowser(dir)).pages[0];
    assert.deepEqual(p.problems.map((x) => x.type).sort(), ['external', 'missing']);
    assert.equal(p.requests, 4);
    assert.equal(fileOf(p, '/a.webp').bytes, 700);
    assert.equal(fileOf(p, away).bytes, 900);
    assert.equal(p.pass, false);
    assert.equal((await weighInBrowser(dir, { external: 'warn', overrides: {} })).pages[0].problems.length, 2);
  } finally { other.closeAllConnections(); other.close(); }
});

test('links without .html and folders open the way a static host serves them', options, async () => {
  const dir = site({
    'index.html': '<!doctype html><iframe src="/about"></iframe><iframe src="/menu/"></iframe><iframe src="/..%2f..%2fetc/passwd"></iframe>',
    'about.html': '<p>about</p>',
    'menu/index.html': '<p>menu</p>',
  });
  const p = page(await weighInBrowser(dir), '/index.html');
  assert.ok(fileOf(p, '/about').bytes > 0);
  assert.ok(fileOf(p, '/menu/').bytes > 0);
  assert.deepEqual(p.problems.map((x) => x.type), ['missing'], 'nothing outside the folder is served');
});

test('a page that never stops loading is reported, not waited for', options, async () => {
  const dir = site({ 'index.html': '<!doctype html><p>x</p><script>setInterval(() => fetch("/tick.json?" + Math.random()), 100)</script>', 'tick.json': '{}' });
  const p = (await weighInBrowser(dir, { timeout: 2500 })).pages[0];
  assert.ok(p.problems.some((x) => x.type === 'busy'), JSON.stringify(p.problems));
  assert.equal(p.pass, false, 'what could not be weighed in full does not pass');
});

test('a live page in a browser: redirects are trips, other hosts are marked', options, async () => {
  const server = http.createServer((req, res) => {
    if (req.url === '/') { res.setHeader('content-type', 'text/html'); res.end('<!doctype html><script src="/old.js"></script>'); }
    else if (req.url === '/old.js') { res.writeHead(302, { location: '/new.js' }); res.end(); }
    else if (req.url === '/new.js') { res.setHeader('content-type', 'text/javascript'); res.end('var a = 1;'); }
    else { res.writeHead(404); res.end(); }
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const origin = `http://127.0.0.1:${server.address().port}`;
  try {
    const run = await new Promise((resolve) => {
      const child = spawn(process.execPath, [SCALE, `${origin}/`, '--browser', '--json']);
      let out = ''; child.stdout.on('data', (c) => { out += c; });
      child.on('close', (code) => resolve({ code, out }));
    });
    assert.equal(run.code, 0, run.out);
    const report = JSON.parse(run.out);
    assert.equal(report.mode, 'browser');
    assert.equal(report.pages[0].requests, 3);
    assert.equal(fileOf(report.pages[0], `${origin}/new.js`).bytes, 10);
    await assert.rejects(weighInBrowser(`${origin}/nope`), /could not load/);
  } finally { server.closeAllConnections(); server.close(); }
});

test('no browser is exit 2 with the way out, not a pass', () => {
  const dir = site({ 'index.html': '<p>x</p>' });
  const r = spawnSync(process.execPath, [SCALE, dir, '--browser'], { encoding: 'utf8', env: { ...process.env, CHROME_PATH: '/no/such/browser' } });
  assert.equal(r.status, 2);
  assert.match(r.stderr, /CHROME_PATH/);
});
